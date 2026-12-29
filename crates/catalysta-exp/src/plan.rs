//! The run plan: what EXP-1 runs (spec §6.10).
//!
//! A plan is a JSON file. Paths inside it are relative to the plan file's
//! directory. Every subject is run `repeats` times under every arm; each
//! (subject, repeat) is a *block*, and the analysis is paired within blocks.

use catalysta_core::context::compaction::CompactionSettings;
use catalysta_core::context::folding::FoldSettings;
use catalysta_core::context::policy::{ContextPolicy, SlidingWindowSettings};
use catalysta_core::context::pressure::LadderSettings;
use catalysta_core::context::segmentation::SegmentationSettings;
use catalysta_core::context::truncation::TruncationSettings;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use catalysta_core::agent::goal::Goal;
use catalysta_core::agent::RunLimits;
use serde::{Deserialize, Serialize};

/// A run plan.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Plan {
    pub experiment: String,
    /// Seeds the run order and each block's seed.
    pub seed: u64,
    pub repeats: u32,
    /// Arm ids, for example `["R"]`.
    pub arms: Vec<String>,
    pub endpoint: Endpoint,
    /// A system prompt to send instead of the app's own, the same for every
    /// arm. Only EXP-1's plans and those of the re-run's first pilot rounds
    /// name one; without it every arm sends what the app sends (D-095).
    #[serde(default)]
    pub system_prompt_file: Option<PathBuf>,
    /// The date that the app's system prompt states in every run, fixed so
    /// that runs on different days send the same text. Absent: no date.
    #[serde(default)]
    pub prompt_date: Option<String>,
    /// Remind the model to check its work against the request every this many
    /// steps, in every arm (D-102). Absent: never.
    #[serde(default)]
    pub review_every: Option<u32>,
    /// The window of every arm but R, in place of [`SMALL_WINDOW`].
    #[serde(default)]
    pub small_window: Option<u32>,
    /// Offer `todo_write` and `attempt_final`, in every arm (D-104, D-105).
    /// Absent: on, as in the app's agent, unless the plan names a system prompt of
    /// its own, which knows nothing of them. Read it with
    /// [`Self::offers_finish_tools`].
    #[serde(default)]
    pub finish_tools: Option<bool>,
    /// Steps with changed files before the agent is asked to update its todo
    /// list; 0 for never. Absent: as in the app's agent.
    #[serde(default)]
    pub todo_nudge_after: Option<u32>,
    /// The share of a run's time, in percent, that is kept for a last check of
    /// the goal and repairs, in every arm (D-115); 0 for none. Absent: as in
    /// the app's agent.
    #[serde(default)]
    pub reserve_percent: Option<u32>,
    /// What finished work is checked against, in every arm (D-106). Absent: no
    /// check. The agent sees it, so it says nothing of the hidden suites.
    #[serde(default)]
    pub goal: Option<Goal>,
    pub subjects: Vec<Subject>,
    /// The directory the plan was loaded from; paths resolve against it.
    #[serde(skip)]
    pub base_dir: PathBuf,
}

/// The model server.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Endpoint {
    pub base_url: String,
    pub model: String,
    /// Name of an environment variable holding the API key, if one is needed.
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default = "default_max_output")]
    pub max_output_tokens: u32,
    /// Whether the model thinks (sampling settings are identical in every arm).
    /// On, the model is marked as able to think; off, the request asks it not to.
    #[serde(default)]
    pub thinking: bool,
    /// The reasoning level to send as `reasoning_effort` (`low`, `medium`,
    /// `high`) for a model that has reasoning levels. Absent: the model is
    /// treated as having none, and the medium allowance is reserved when it
    /// thinks (D-035, D-036).
    #[serde(default)]
    pub reasoning_level: Option<catalysta_core::context::budget::ReasoningLevel>,
    /// A fixed thinking budget for every arm, in place of the window-scaled
    /// share, so arms differ only in context (D-059). Absent: scaled.
    #[serde(default)]
    pub thinking_budget_tokens: Option<u32>,
    #[serde(default = "default_start_timeout")]
    pub response_start_timeout_secs: u32,
}

fn default_max_output() -> u32 {
    4_096
}

fn default_start_timeout() -> u32 {
    600
}

/// W1 (existing large project) or W2 (build an app from one prompt).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Workload {
    W1,
    W2,
}

/// One task (W1) or app prompt (W2).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Subject {
    pub id: String,
    pub workload: Workload,
    /// W1: the repository the working copy is made from.
    #[serde(default)]
    pub repo: Option<PathBuf>,
    /// W1: the pinned commit.
    #[serde(default)]
    pub commit: Option<String>,
    /// Paths left out of the working copy (`experiments` is always left out).
    #[serde(default)]
    pub exclude: Vec<String>,
    /// W2: a folder whose files the app's repository starts with, instead of
    /// starting empty: notes that hold needles (B-014).
    #[serde(default)]
    pub start: Option<PathBuf>,
    /// The prompt the agent gets.
    pub task_file: PathBuf,
    #[serde(default)]
    pub suite: Option<Suite>,
    /// Mock script for `--dry-run`.
    #[serde(default)]
    pub dry_run_script: Option<PathBuf>,
    #[serde(default)]
    pub limits: Option<LimitsSpec>,
    /// This subject's goal, in place of the plan's.
    #[serde(default)]
    pub goal: Option<Goal>,
    /// Repeats of this subject, overriding the plan's `repeats` (the pilot
    /// runs W1 tasks twice and W2 apps once, D-046(8)).
    #[serde(default)]
    pub repeats: Option<u32>,
}

/// The hidden acceptance suite, run on the final working copy.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Suite {
    /// Copied into the working copy (as `.exp-suite/`) only after the run.
    #[serde(default)]
    pub dir: Option<PathBuf>,
    /// The command, run in the working copy's root with the run's shell.
    pub command: String,
    #[serde(default = "default_suite_timeout")]
    pub timeout_secs: u64,
    /// W2: the number of numbered requirements (the suite prints
    /// `REQ-nn: PASS` or `REQ-nn: FAIL` per requirement).
    #[serde(default)]
    pub requirements: u32,
    /// W2: requirements stated only in the opening prompt (M12).
    #[serde(default)]
    pub early: Vec<String>,
    /// W2: a command that succeeds once the app builds and starts (M11).
    #[serde(default)]
    pub runnable_check: Option<String>,
    /// Run the runnable check every this many steps.
    #[serde(default = "default_runnable_every")]
    pub runnable_every: u32,
}

fn default_suite_timeout() -> u64 {
    1_800
}

fn default_runnable_every() -> u32 {
    10
}

/// Run-limit overrides (`PM-7`).
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct LimitsSpec {
    pub max_steps: Option<u32>,
    pub max_total_tokens: Option<u64>,
    pub max_wall_clock_secs: Option<u64>,
    pub tool_timeout_secs: Option<u64>,
}

impl Workload {
    /// The default limits for the workload (D-041).
    pub fn default_limits(self) -> RunLimits {
        match self {
            Workload::W1 => RunLimits::default(),
            Workload::W2 => RunLimits {
                max_steps: 400,
                max_wall_clock: Duration::from_secs(8 * 3600),
                ..RunLimits::default()
            },
        }
    }
}

impl Subject {
    /// The subject's limits: the workload default with overrides applied.
    pub fn limits(&self) -> RunLimits {
        let mut limits = self.workload.default_limits();
        if let Some(spec) = self.limits {
            if let Some(v) = spec.max_steps {
                limits.max_steps = v;
            }
            if let Some(v) = spec.max_total_tokens {
                limits.max_total_tokens = v;
            }
            if let Some(v) = spec.max_wall_clock_secs {
                limits.max_wall_clock = Duration::from_secs(v);
            }
            if let Some(v) = spec.tool_timeout_secs {
                limits.tool_timeout = Duration::from_secs(v);
            }
        }
        limits
    }
}

/// An arm's configuration (spec §6.10 Arms). Model, prompts, tools, and caps
/// are the same in every arm; only the window and the context policy differ.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Arm {
    pub id: String,
    /// The context window the arm runs with.
    pub window: u32,
    /// The context machinery the arm runs.
    pub policy: ContextPolicy,
}

/// The large-window reference's window (Arm R).
pub const LARGE_WINDOW: u32 = 131_072;
/// The small window W of every other arm (§6.10).
pub const SMALL_WINDOW: u32 = 32_768;

/// The arm with id `id` (§6.10 Arms).
///
/// | Arm | Window | Context handling |
/// |---|---|---|
/// | R | 128k | ledger, guard, and caps only |
/// | A | 32k | + last-resort compaction |
/// | D | 32k | + sliding window (oldest steps dropped, no summary) |
/// | B | 32k | + Tier-1 truncation, release and recall, the ladder, compaction |
/// | C | 32k | B + segmentation and eager folding, with the ladder's fold actions (D-064(5)) |
pub fn arm(id: &str) -> Result<Arm> {
    let (window, policy) = match id {
        "R" => (LARGE_WINDOW, ContextPolicy::none()),
        "A" => (
            SMALL_WINDOW,
            ContextPolicy {
                compaction: Some(CompactionSettings::default()),
                ..ContextPolicy::none()
            },
        ),
        "D" => (
            SMALL_WINDOW,
            ContextPolicy {
                sliding_window: Some(SlidingWindowSettings::default()),
                ..ContextPolicy::none()
            },
        ),
        "B" => (
            SMALL_WINDOW,
            ContextPolicy {
                truncation: Some(TruncationSettings::default()),
                ladder: Some(LadderSettings::default()),
                compaction: Some(CompactionSettings::default()),
                context_tools: true,
                sliding_window: None,
                segmentation: None,
                folding: None,
            },
        ),
        "C" => {
            let mut policy = arm("B")?.policy;
            policy.segmentation = Some(SegmentationSettings::default());
            policy.folding = Some(FoldSettings::default());
            (SMALL_WINDOW, policy)
        }
        other => bail!("unknown arm {other}"),
    };
    Ok(Arm {
        id: id.to_string(),
        window,
        policy,
    })
}

impl Plan {
    /// Load and check a plan file.
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading plan {}", path.display()))?;
        let mut plan: Plan = serde_json::from_str(&text)
            .with_context(|| format!("parsing plan {}", path.display()))?;
        plan.base_dir = path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        plan.check()?;
        Ok(plan)
    }

    /// The arm with id `id`, with this plan's small window.
    pub fn arm(&self, id: &str) -> Result<Arm> {
        let mut arm = arm(id)?;
        if let Some(window) = self.small_window.filter(|_| arm.window == SMALL_WINDOW) {
            arm.window = window;
        }
        Ok(arm)
    }

    /// Whether the runs offer `todo_write` and `attempt_final`.
    pub fn offers_finish_tools(&self) -> bool {
        self.finish_tools
            .unwrap_or(self.system_prompt_file.is_none())
    }

    /// Resolve a plan-relative path.
    pub fn path(&self, relative: &Path) -> PathBuf {
        if relative.is_absolute() {
            relative.to_path_buf()
        } else {
            self.base_dir.join(relative)
        }
    }

    fn check(&self) -> Result<()> {
        if self.repeats == 0 {
            bail!("repeats must be at least 1");
        }
        if self.subjects.iter().any(|s| s.repeats == Some(0)) {
            bail!("a subject's repeats must be at least 1");
        }
        if let Some(subject) = self
            .subjects
            .iter()
            .find(|s| s.workload == Workload::W1 && s.start.is_some())
        {
            bail!("{}: only an app (w2) has a starting folder", subject.id);
        }
        let goals = self.subjects.iter().map(|s| &s.goal).chain([&self.goal]);
        if goals
            .flatten()
            .any(|goal| goal.checks.iter().any(|c| c.contains(".exp-suite")))
        {
            bail!("a goal's commands may not use the hidden suite");
        }
        if self.reserve_percent.is_some_and(|share| share > 50) {
            bail!("reserve_percent may be at most 50");
        }
        if self.arms.is_empty() {
            bail!("the plan names no arms");
        }
        if let Some(window) = self.small_window {
            if !(SMALL_WINDOW..LARGE_WINDOW).contains(&window) {
                bail!("small_window {window} is not between {SMALL_WINDOW} and {LARGE_WINDOW}");
            }
        }
        for id in &self.arms {
            arm(id)?;
        }
        let mut ids = std::collections::HashSet::new();
        for subject in &self.subjects {
            if !ids.insert(&subject.id) {
                bail!("subject id {} appears twice", subject.id);
            }
            if subject.workload == Workload::W1
                && (subject.repo.is_none() || subject.commit.is_none())
            {
                bail!("W1 subject {} needs a repo and a pinned commit", subject.id);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan_json() -> serde_json::Value {
        serde_json::json!({
            "experiment": "exp-1",
            "seed": 7,
            "repeats": 2,
            "arms": ["R"],
            "endpoint": {"base_url": "http://127.0.0.1:1", "model": "m"},
            "subjects": [
                {"id": "w1-a", "workload": "w1", "repo": ".", "commit": "HEAD", "task_file": "a.md"},
                {"id": "w2-a", "workload": "w2", "task_file": "b.md",
                 "limits": {"max_steps": 5},
                 "suite": {"command": "x", "requirements": 20, "early": ["REQ-01"]}}
            ]
        })
    }

    fn parse(value: serde_json::Value) -> Result<Plan> {
        let mut plan: Plan = serde_json::from_value(value)?;
        plan.base_dir = PathBuf::from("plans");
        plan.check()?;
        Ok(plan)
    }

    #[test]
    fn a_plan_parses_with_defaults() {
        let plan = parse(plan_json()).unwrap();
        assert_eq!(plan.endpoint.max_output_tokens, 4_096);
        let w2 = &plan.subjects[1];
        assert_eq!(w2.limits().max_steps, 5);
        assert_eq!(w2.limits().max_wall_clock, Duration::from_secs(8 * 3600));
        assert_eq!(plan.subjects[0].limits().max_steps, 200);
        assert_eq!(w2.suite.as_ref().unwrap().runnable_every, 10);
        assert_eq!(
            plan.path(Path::new("a.md")),
            PathBuf::from("plans").join("a.md")
        );
    }

    #[test]
    fn the_small_window_changes_every_arm_but_r() {
        let mut value = plan_json();
        assert_eq!(
            parse(value.clone()).unwrap().arm("C").unwrap().window,
            SMALL_WINDOW
        );
        value["small_window"] = serde_json::json!(65_536);
        let plan = parse(value.clone()).unwrap();
        for id in ["A", "B", "C", "D"] {
            let changed = plan.arm(id).unwrap();
            assert_eq!(changed.window, 65_536, "{id}");
            assert_eq!(changed.policy, arm(id).unwrap().policy, "{id}");
        }
        assert_eq!(plan.arm("R").unwrap().window, LARGE_WINDOW);
        value["small_window"] = serde_json::json!(200_000);
        assert!(parse(value).is_err());
    }

    #[test]
    fn bad_plans_are_refused() {
        let mut no_commit = plan_json();
        no_commit["subjects"][0]["commit"] = serde_json::Value::Null;
        assert!(parse(no_commit).is_err());
        let mut unknown_arm = plan_json();
        unknown_arm["arms"] = serde_json::json!(["R", "E"]);
        assert!(parse(unknown_arm)
            .unwrap_err()
            .to_string()
            .contains("unknown arm"));
        let mut duplicate = plan_json();
        duplicate["subjects"][1]["id"] = serde_json::json!("w1-a");
        assert!(parse(duplicate).is_err());
    }

    #[test]
    fn arm_r_runs_at_128k() {
        assert_eq!(arm("R").unwrap().window, 131_072);
    }

    #[test]
    fn arm_c_is_b_plus_segmentation_and_folding() {
        // D-064(5): the same tool set and machinery as B, plus folding.
        let b = arm("B").unwrap();
        let c = arm("C").unwrap();
        assert_eq!(c.window, b.window);
        assert_eq!(
            ContextPolicy {
                segmentation: None,
                folding: None,
                ..c.policy
            },
            b.policy
        );
        assert_eq!(c.policy.segmentation, Some(SegmentationSettings::default()));
        assert_eq!(c.policy.folding, Some(FoldSettings::default()));
        // No other arm folds.
        for id in ["R", "A", "B", "D"] {
            let p = arm(id).unwrap().policy;
            assert!(p.segmentation.is_none() && p.folding.is_none(), "{id}");
        }
    }

    #[test]
    fn the_finish_tools_are_on_unless_the_plan_brings_its_own_prompt() {
        let plan = |extra: serde_json::Value| {
            let mut plan = serde_json::json!({
                "experiment": "x", "seed": 1, "repeats": 1, "arms": ["A", "C"],
                "endpoint": {"base_url": "u", "model": "m"},
                "subjects": [{"id": "a", "workload": "w2", "task_file": "t.md"}]
            });
            for (key, value) in extra.as_object().unwrap() {
                plan[key] = value.clone();
            }
            serde_json::from_value::<Plan>(plan).unwrap()
        };
        assert!(plan(serde_json::json!({})).offers_finish_tools());
        assert!(!plan(serde_json::json!({"finish_tools": false})).offers_finish_tools());
        let own = serde_json::json!({"system_prompt_file": "system.md"});
        assert!(!plan(own).offers_finish_tools());
        let goal = serde_json::json!({"goal": {"text": "It works.", "checks": ["python t.py"]}});
        plan(goal).check().unwrap();
        let hidden = serde_json::json!({"goal": {"checks": ["& ./.exp-suite/run.ps1"]}});
        assert!(plan(hidden).check().is_err());
        assert!(plan(serde_json::json!({"reserve_percent": 90}))
            .check()
            .is_err());
    }
}
