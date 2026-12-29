//! Executing one scheduled run (`TI-10`).
//!
//! For each run: make a fresh disposable copy, open a per-run database, build
//! the provider for the arm's window, run the agent loop with auto-approve,
//! record what happened, and write the run record as JSON next to its
//! database. Scoring against the hidden suite is added by [`crate::score`].

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use catalysta_core::agent::finish::{FinishOptions, NUDGE_AFTER, RESERVE_PERCENT};
use catalysta_core::agent::{run_loop, AgentDeps, AgentEvent, RunConfig, RunReport};
use catalysta_core::context::pipeline::{TurnDeps, TurnEvent, TurnWarning};
use catalysta_core::context::{LedgerStore, SqliteLedgerStore};
use catalysta_core::credentials::Secret;
use catalysta_core::prompts::{self, ToolEnvironment};
use catalysta_core::provider::openai::OpenAiCompatibleProvider;
use catalysta_core::provider::traits::Provider;
use catalysta_core::request_queue::{CancellationHandle, RequestQueue};
use catalysta_core::settings::ProviderProfile;
use catalysta_core::tools::builtin_registry;
use catalysta_core::tools::command::Shell;
use catalysta_core::workspace::Workspace;
use serde::Serialize;

use crate::copy::{DisposableCopy, WorkingCopies};
use crate::hidden::{HiddenMaterial, HiddenMaterialFlag};
use crate::plan::{Arm, Plan, Subject, Workload};
use crate::policy::AutoApprove;
use crate::schedule::ScheduledRun;

/// Tools whose success means the working copy changed (M13 stalls).
const FILE_CHANGE_TOOLS: &[&str] = &["edit_file", "write_file", "delete_file"];

/// The shell experiment runs use: PowerShell with a process-scoped
/// `-ExecutionPolicy Bypass`, so suites and agent-written scripts run the
/// same on every machine whatever its execution policy. The app's own default
/// shell is unchanged; elsewhere this is `sh`.
pub fn experiment_shell() -> Shell {
    if cfg!(windows) {
        let mut shell = Shell::powershell();
        shell.args = [
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
        ]
        .map(String::from)
        .to_vec();
        shell
    } else {
        Shell::sh()
    }
}

/// What the system prompt calls a run's working copy.
const NEUTRAL_WORKSPACE: &str = "the current folder";

/// How the runner runs.
#[derive(Clone, Debug)]
pub struct RunnerOptions {
    /// Run records and databases go here.
    pub out_dir: PathBuf,
    /// Working copies are made here.
    pub copies_root: PathBuf,
    /// Point every run at the mock with the subject's dry-run script.
    pub dry_run: bool,
    /// Keep working copies after scoring (for inspection).
    pub keep_copies: bool,
    pub mock_binary: Option<PathBuf>,
    pub shell: Shell,
}

/// Everything recorded about one run.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRecord {
    pub experiment: String,
    pub run: ScheduledRun,
    pub workload: Workload,
    pub arm: Arm,
    pub model: String,
    pub dry_run: bool,
    pub started_at_ms: i64,
    pub report: RunReport,
    /// The guard-approved estimate of each step's request (M4).
    pub step_estimates: Vec<u32>,
    /// Silent-truncation warnings (M2).
    pub truncation_warnings: u32,
    /// Server context-overflow errors (M2; must be 0).
    pub server_overflow_errors: u32,
    /// Steps at which a file-changing tool succeeded (M13).
    pub file_change_steps: Vec<u32>,
    /// Steps at which the runnable check was run, and the first it passed (M11).
    pub runnable_checks: Vec<u32>,
    pub first_runnable_step: Option<u32>,
    /// `git diff --shortstat` of the final copy against the snapshot.
    pub diff_stat: String,
    /// Ledger items whose content no longer matches their hash (M10).
    pub ledger_integrity_failures: u32,
    pub ledger_db: String,
    /// The working copy, when kept.
    pub copy_path: Option<String>,
    /// Tool calls whose arguments mentioned hidden material (K-028). A run
    /// with any is reviewed before its score is used.
    #[serde(default)]
    pub hidden_material_flags: Vec<HiddenMaterialFlag>,
    /// Whether the server rejected `seed`, so the block seed was not sent
    /// after the first rejection (K-024).
    #[serde(default)]
    pub seed_rejected: bool,
    /// The hidden suite's verdict (see [`crate::score`]).
    pub score: Option<crate::score::Score>,
    /// M1–M13 for this run (see [`crate::metrics`]).
    pub metrics: Option<crate::metrics::RunMetrics>,
}

/// The plan's own system prompt, or else the one that the app sends (D-095).
///
/// The workspace gets a neutral name, because a copy's folder names the
/// subject and the arm, and the date is the plan's: every run of a block sends
/// the same text.
fn system_prompt_for(
    own: Option<&str>,
    date: Option<&str>,
    shell: &Shell,
    finish_tools: bool,
) -> String {
    let environment = ToolEnvironment {
        workspace: NEUTRAL_WORKSPACE,
        shell,
        finish_tools,
    };
    own.map_or_else(
        || prompts::system_prompt(Some(environment), date),
        str::to_string,
    )
}

/// Runs scheduled runs for a plan.
pub struct Runner<'a> {
    plan: &'a Plan,
    options: RunnerOptions,
    copies: WorkingCopies,
    /// The plan's own system prompt, when it names one.
    system_prompt: Option<String>,
}

impl<'a> Runner<'a> {
    pub fn new(plan: &'a Plan, options: RunnerOptions) -> Result<Self> {
        std::fs::create_dir_all(options.out_dir.join("runs"))?;
        let copies = WorkingCopies::new(&options.copies_root)?;
        let system_prompt = match &plan.system_prompt_file {
            Some(file) => Some(
                std::fs::read_to_string(plan.path(file))
                    .with_context(|| format!("reading {}", file.display()))?,
            ),
            None => None,
        };
        Ok(Self {
            plan,
            options,
            copies,
            system_prompt,
        })
    }

    /// Entries already in the copy root, which this run's `run_command`
    /// could reach (kept copies, or copies of a runner that was killed).
    pub fn leftover_copies(&self) -> Result<Vec<PathBuf>> {
        self.copies.leftovers()
    }

    /// What this run's tool calls are checked against (K-028): the source
    /// repository, the plan directory, and the output directory.
    fn hidden_material(&self, subject: &Subject, workspace: &Path) -> HiddenMaterial {
        let repo = subject.repo.as_deref().map(|r| self.plan.path(r));
        let suite_dir = subject
            .suite
            .as_ref()
            .and_then(|s| s.dir.as_deref())
            .map(|d| self.plan.path(d));
        let mut paths: Vec<(&str, &Path)> = vec![
            ("plan directory", self.plan.base_dir.as_path()),
            ("run output directory", self.options.out_dir.as_path()),
        ];
        if let Some(repo) = &repo {
            paths.push(("source repository", repo.as_path()));
        }
        if let Some(suite_dir) = &suite_dir {
            paths.push(("hidden suite source", suite_dir.as_path()));
        }
        HiddenMaterial::new(&paths, workspace)
    }

    fn subject(&self, id: &str) -> Result<&Subject> {
        self.plan
            .subjects
            .iter()
            .find(|s| s.id == id)
            .with_context(|| format!("no subject {id}"))
    }

    fn make_copy(&self, subject: &Subject, name: &str) -> Result<DisposableCopy> {
        match subject.workload {
            Workload::W1 => {
                let repo = self
                    .plan
                    .path(subject.repo.as_deref().context("W1 needs a repo")?);
                let commit = subject.commit.as_deref().context("W1 needs a commit")?;
                self.copies
                    .create_snapshot(name, &repo, commit, &subject.exclude)
            }
            Workload::W2 => match &subject.start {
                Some(folder) => self.copies.create_from(name, &self.plan.path(folder)),
                None => self.copies.create_empty(name),
            },
        }
    }

    fn profile(&self, arm: &Arm, base_url: &str) -> ProviderProfile {
        profile_for(&self.plan.endpoint, arm, base_url)
    }

    /// The file name stem for a run's record and database.
    pub fn run_name(run: &ScheduledRun) -> String {
        format!(
            "{:04}-{}-r{}-{}",
            run.index, run.subject, run.repeat, run.arm
        )
    }

    /// What [`crate::progress`] needs to know about `run`.
    pub fn planned(&self, run: &ScheduledRun) -> Result<crate::progress::PlannedRun> {
        let subject = self.subject(&run.subject)?;
        let limits = subject.limits();
        Ok(crate::progress::PlannedRun {
            index: run.index,
            subject: run.subject.clone(),
            arm: run.arm.clone(),
            workload: subject.workload,
            max_steps: limits.max_steps,
            max_wall_clock: limits.max_wall_clock,
        })
    }

    /// Execute `run` and write its record. Returns the record.
    pub fn execute(&self, run: &ScheduledRun) -> Result<RunRecord> {
        self.execute_with_progress(run, &mut |_| {})
    }

    /// [`Self::execute`], calling `on_step` with each new step number.
    pub fn execute_with_progress(
        &self,
        run: &ScheduledRun,
        on_step: &mut dyn FnMut(u32),
    ) -> Result<RunRecord> {
        let subject = self.subject(&run.subject)?;
        let arm = self.plan.arm(&run.arm)?;
        let name = Self::run_name(run);
        let prompt = std::fs::read_to_string(self.plan.path(&subject.task_file))
            .with_context(|| format!("reading {}", subject.task_file.display()))?;

        let _mock;
        let base_url = if self.options.dry_run {
            let script = subject
                .dry_run_script
                .as_ref()
                .with_context(|| format!("subject {} has no dry_run_script", subject.id))?;
            let binary = match &self.options.mock_binary {
                Some(path) => path.clone(),
                None => crate::mock::default_mock_binary()?,
            };
            let mock = crate::mock::start(&binary, &self.plan.path(script), arm.window)?;
            let url = mock.base_url.clone();
            _mock = Some(mock);
            url
        } else {
            _mock = None;
            self.plan.endpoint.base_url.clone()
        };
        let api_key = match &self.plan.endpoint.api_key_env {
            Some(var) if !self.options.dry_run => Some(Secret::new(
                std::env::var(var).with_context(|| format!("environment variable {var}"))?,
            )),
            _ => None,
        };

        let copy = self.make_copy(subject, &name)?;
        let workspace = Workspace::new(copy.path())?;
        let policy = AutoApprove::for_copy(&self.copies, &copy, &workspace)?;
        let hidden = self.hidden_material(subject, copy.path());
        let mut hidden_material_flags = Vec::new();
        let db_path = self
            .options
            .out_dir
            .join("runs")
            .join(format!("{name}.sqlite"));
        if db_path.exists() {
            bail!(
                "{} already exists; use a fresh output directory",
                db_path.display()
            );
        }
        let ledger = SqliteLedgerStore::open(&db_path)?;
        let queue = RequestQueue::default();
        let profile = self.profile(&arm, &base_url);
        let provider = OpenAiCompatibleProvider::with_api_key(profile.clone(), api_key);
        let registry = builtin_registry(self.options.shell.clone());
        let conversation = ledger.create_conversation(&name)?;
        let system_prompt = system_prompt_for(
            self.system_prompt.as_deref(),
            self.plan.prompt_date.as_deref(),
            &self.options.shell,
            self.plan.offers_finish_tools(),
        );
        let deps = AgentDeps {
            turn: TurnDeps {
                ledger: &ledger,
                calibration: &ledger,
                queue: &queue,
                provider: &provider,
                profile: &profile,
            },
            blobs: &ledger,
            executions: &ledger,
            registry: &registry,
            policy: &policy,
            workspace: &workspace,
        };
        let config = RunConfig {
            review_every: self.plan.review_every,
            finish: FinishOptions {
                tools: self.plan.offers_finish_tools(),
                nudge_after: self.plan.todo_nudge_after.unwrap_or(NUDGE_AFTER),
                reserve_percent: self.plan.reserve_percent.unwrap_or(RESERVE_PERCENT),
                goal: subject.goal.clone().or_else(|| self.plan.goal.clone()),
            },
            conversation_id: &conversation.id,
            system_prompt: Some(&system_prompt),
            prompt: &prompt,
            limits: subject.limits(),
            seed: Some(run.block_seed),
            policy: arm.policy,
        };

        let started_at_ms = catalysta_core::event::Event::now_ms();
        let mut step_estimates = Vec::new();
        let mut truncation_warnings = 0;
        let mut file_change_steps = Vec::new();
        let mut runnable_checks = Vec::new();
        let mut first_runnable_step = None;
        let mut current_step = 0;
        let runnable = subject.suite.as_ref().and_then(|s| {
            s.runnable_check
                .clone()
                .map(|c| (c, s.runnable_every.max(1)))
        });
        let cancel = CancellationHandle::new();
        let report = run_loop(&deps, &config, &cancel, &mut |event| match event {
            AgentEvent::Step { step, event } => {
                if step != current_step {
                    on_step(step);
                }
                current_step = step;
                match event {
                    TurnEvent::Started { estimate, .. } => step_estimates.push(estimate),
                    TurnEvent::ToolResultsRecorded { estimate, .. } => {
                        step_estimates.push(estimate);
                        // The previous step's tools are done: probe M11.
                        let done = step - 1;
                        if let Some((command, every)) = &runnable {
                            if first_runnable_step.is_none() && done % every == 0 {
                                runnable_checks.push(done);
                                if crate::score::command_succeeds(
                                    &self.options.shell,
                                    copy.path(),
                                    command,
                                    300,
                                ) {
                                    first_runnable_step = Some(done);
                                }
                            }
                        }
                    }
                    TurnEvent::Warning(TurnWarning::SuspectedTruncation { .. }) => {
                        truncation_warnings += 1
                    }
                    _ => {}
                }
            }
            AgentEvent::ToolResult { call, result } => {
                if let Some(flag) = hidden.check(current_step, &call) {
                    hidden_material_flags.push(flag);
                }
                if result.error_kind.is_none()
                    && FILE_CHANGE_TOOLS.contains(&call.function_name.as_str())
                    && file_change_steps.last() != Some(&current_step)
                {
                    file_change_steps.push(current_step);
                }
            }
            AgentEvent::Tool(_) => {}
        });
        // The provider's normalized error, whatever the server's wording: the
        // request that ended the run, plus summarizer requests the server
        // rejected while the run went on with a fallback digest.
        let server_overflow_errors =
            u32::from(report.server_overflow) + report.summarizer_overflows;

        let ledger_integrity_failures = ledger
            .items(&conversation.id)?
            .iter()
            .filter(|item| {
                item.content_hash != catalysta_core::context::content_hash(item.kind, &item.content)
            })
            .count() as u32;
        let diff_stat = copy
            .snapshot_commit()
            .and_then(|snapshot| crate::score::diff_stat(copy.path(), snapshot).ok())
            .unwrap_or_default();

        let mut record = RunRecord {
            experiment: self.plan.experiment.clone(),
            run: run.clone(),
            workload: subject.workload,
            arm,
            model: self.plan.endpoint.model.clone(),
            dry_run: self.options.dry_run,
            started_at_ms,
            report,
            seed_rejected: provider.seed_option_rejected(),
            step_estimates,
            truncation_warnings,
            server_overflow_errors,
            file_change_steps,
            runnable_checks,
            first_runnable_step,
            diff_stat,
            ledger_integrity_failures,
            ledger_db: db_path.display().to_string(),
            copy_path: None,
            hidden_material_flags,
            score: None,
            metrics: None,
        };
        if let Some(suite) = &subject.suite {
            record.score = Some(crate::score::score(
                self.plan,
                subject,
                suite,
                copy.path(),
                &self.options.shell,
            )?);
            if record.first_runnable_step.is_none() {
                if let Some(command) = &suite.runnable_check {
                    record.runnable_checks.push(record.report.steps);
                    if crate::score::command_succeeds(
                        &self.options.shell,
                        copy.path(),
                        command,
                        300,
                    ) {
                        record.first_runnable_step = Some(record.report.steps);
                    }
                }
            }
        }
        record.metrics = Some(crate::metrics::RunMetrics::from_record(&record));
        // On any earlier error the copy is deleted when dropped.
        if self.options.keep_copies {
            record.copy_path = Some(copy.keep().display().to_string());
        } else {
            copy.remove()?;
        }
        write_record(&self.options.out_dir, &name, &record)?;
        Ok(record)
    }
}

/// The provider profile a run uses: the plan's endpoint at the arm's window.
/// Thinking and reasoning levels are set explicitly rather than detected, so
/// every run of every arm sends the same request options from its first step.
pub fn profile_for(endpoint: &crate::plan::Endpoint, arm: &Arm, base_url: &str) -> ProviderProfile {
    use catalysta_core::settings::models::CapabilitySource;
    let mut profile = ProviderProfile::with_id(format!("exp-{}", arm.id));
    profile.base_url = base_url.to_string();
    profile.model.model_id = endpoint.model.clone();
    profile.model.context_window = Some(arm.window);
    profile.model.max_output_tokens = Some(endpoint.max_output_tokens);
    profile.model.thinking_enabled = endpoint.thinking;
    profile.model.thinking_budget_tokens = endpoint.thinking_budget_tokens;
    profile.model.response_start_timeout_ms = endpoint.response_start_timeout_secs * 1000;
    if endpoint.thinking {
        profile.capabilities.can_think = Some(true);
        profile.capabilities.can_think_source = CapabilitySource::UserConfigured;
    }
    if let Some(level) = endpoint.reasoning_level {
        profile.capabilities.has_reasoning_levels = true;
        profile.model.reasoning_level = level;
    }
    profile
}

fn write_record(out_dir: &Path, name: &str, record: &RunRecord) -> Result<()> {
    let path = out_dir.join("runs").join(format!("{name}.json"));
    std::fs::write(&path, serde_json::to_string_pretty(record)?)
        .with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use catalysta_core::context::budget::ReasoningLevel;
    use catalysta_core::context::pipeline::thinking_plan;

    fn endpoint(thinking: bool, level: Option<ReasoningLevel>) -> crate::plan::Endpoint {
        serde_json::from_value(serde_json::json!({
            "base_url": "http://127.0.0.1:8080",
            "model": "m",
            "thinking": thinking,
            "reasoning_level": level,
        }))
        .unwrap()
    }

    #[test]
    fn a_plan_without_its_own_prompt_sends_the_apps() {
        let shell = experiment_shell();
        let environment = ToolEnvironment {
            workspace: NEUTRAL_WORKSPACE,
            shell: &shell,
            finish_tools: true,
        };
        let date = Some("2026-12-26");
        assert_eq!(
            system_prompt_for(None, date, &shell, true),
            prompts::system_prompt(Some(environment), date)
        );
        assert_eq!(system_prompt_for(Some("own"), date, &shell, true), "own");
    }

    #[test]
    fn thinking_with_a_level_sends_reasoning_effort_and_reserves_its_allowance() {
        let arm = crate::plan::arm("R").unwrap();
        let profile = profile_for(&endpoint(true, Some(ReasoningLevel::High)), &arm, "u");
        let plan = thinking_plan(&profile);
        assert_eq!(plan.reasoning_effort, Some("high"));
        assert_eq!(plan.reserve, Some(ReasoningLevel::High));
        assert!(!plan.disable_thinking);
        assert_eq!(profile.model.context_window, Some(131_072));
    }

    #[test]
    fn a_fixed_thinking_budget_gives_every_arm_the_same_reply_budget() {
        // D-059: R at 128k and the 32k arms reserve the same 8,192 tokens.
        let mut endpoint = endpoint(true, Some(ReasoningLevel::High));
        endpoint.thinking_budget_tokens = Some(4_096);
        let budgets: Vec<_> = ["R", "A", "B", "D"]
            .iter()
            .map(|id| {
                let arm = crate::plan::arm(id).unwrap();
                catalysta_core::context::pipeline::profile_budget(&profile_for(
                    &endpoint, &arm, "u",
                ))
                .unwrap()
            })
            .collect();
        assert!(budgets
            .iter()
            .all(|b| b.reserve == 8_192 && b.reasoning_reserve == 4_096));
        assert_eq!(budgets[0].input_budget, 110_592);
        assert_eq!(budgets[1].input_budget, 22_118);
    }

    #[test]
    fn thinking_off_asks_the_model_not_to_think() {
        let arm = crate::plan::arm("R").unwrap();
        let plan = thinking_plan(&profile_for(
            &endpoint(false, Some(ReasoningLevel::Low)),
            &arm,
            "u",
        ));
        assert!(plan.disable_thinking);
        assert_eq!(plan.reserve, None);
        assert_eq!(plan.reasoning_effort, None);
    }

    #[test]
    fn thinking_without_levels_reserves_medium_and_sends_no_effort() {
        let arm = crate::plan::arm("R").unwrap();
        let plan = thinking_plan(&profile_for(&endpoint(true, None), &arm, "u"));
        assert_eq!(plan.reasoning_effort, None);
        assert_eq!(plan.reserve, Some(ReasoningLevel::Medium));
    }
}
