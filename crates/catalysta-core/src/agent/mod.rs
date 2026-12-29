//! The headless agent loop (PB-024, `PM-7`).
//!
//! [`run_loop`] works a task through tool calls: it sends the prompt through
//! [`pipeline::run_step`] (the queue and the preflight guard, so the loop adds
//! no second request path, `ARCH-7`), runs each requested tool through a
//! [`ToolExecutor`] (confinement, caps, lifecycle records), sends the results
//! back, and repeats until the model finishes: with `attempt_final` when it is
//! offered, or by answering without tool calls ([`finish`]).
//!
//! It always stops for a recorded [`StopReason`]: done, a run limit reached
//! (steps, total tokens, wall-clock time; `PM-7`), the guard refusing the
//! next request (expected until truncation and folding exist), a provider or
//! storage failure, or cancellation. Reaching a limit is reported, never
//! silent.
//!
//! Whether a tool call may run is decided by a [`ToolPolicy`]. The core ships
//! only [`ReadOnlyPolicy`]; the experiment's auto-approve lives in
//! `catalysta-exp` and never ships in the app (D-041). The loop is headless:
//! nothing in the desktop app calls it until the policy engine exists (PB-016).

use std::time::{Duration, Instant};

pub mod baseline;
pub mod context_tools;
pub mod finish;
pub mod goal;
pub mod own_changes;
pub mod repeat_guard;
pub mod review;

use serde::Serialize;

use crate::context::pipeline::{
    self, GuardRefusal, NewToolResult, StepInput, TurnDeps, TurnError, TurnEvent,
};
use crate::context::view::ItemState;
use crate::context::{ItemKind, OperationKind};
use crate::conversation::models::ToolCall;
use crate::request_queue::{CancellationHandle, Priority};
use crate::tools::blob::BlobStore;
use crate::tools::cap::IngestionCap;
use crate::tools::lifecycle::{ExecutionLog, ExecutionTransition, ToolExecutor};
use crate::tools::{ErrorKind, PermissionClass, ToolContext, ToolRegistry, ToolResult, ToolSpec};
use crate::workspace::Workspace;

/// Run limits (`PM-7`). Defaults are the W1 values from D-041.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunLimits {
    /// Model requests (steps) per run.
    pub max_steps: u32,
    /// Prompt plus completion tokens over the run, as reported by the server
    /// (or estimated when it reports none).
    pub max_total_tokens: u64,
    /// Wall-clock time per run.
    #[serde(with = "duration_secs")]
    pub max_wall_clock: Duration,
    /// Time limit of one tool call (a `run_command` call may ask for less).
    #[serde(with = "duration_secs")]
    pub tool_timeout: Duration,
}

impl Default for RunLimits {
    fn default() -> Self {
        Self {
            max_steps: 200,
            max_total_tokens: 20_000_000,
            max_wall_clock: Duration::from_secs(4 * 3600),
            tool_timeout: Duration::from_secs(30 * 60),
        }
    }
}

mod duration_secs {
    pub fn serialize<S: serde::Serializer>(
        d: &std::time::Duration,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.serialize_f64(d.as_secs_f64())
    }
}

/// Which run limit was reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Limit {
    Steps,
    TotalTokens,
    WallClock,
}

/// Empty replies (no text, no tool calls) re-asked in a row before the run
/// fails.
pub const MAX_EMPTY_REPLIES: u32 = 2;

/// Who decided to hide an empty reply, as recorded on the operation.
pub const EMPTY_REPLY_DECIDER: &str = "harness:empty-reply";

/// Why a run ended.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StopReason {
    /// The model finished: `attempt_final`, or an answer without tool calls.
    /// [`RunReport::finish`] says which, and how the goal stood.
    Completed,
    /// A `PM-7` limit was reached.
    LimitReached { limit: Limit },
    /// The preflight guard refused the next request; nothing was sent.
    BudgetRefused { refusal: GuardRefusal },
    /// The provider or storage failed.
    Failed { error: String },
    /// The run was cancelled.
    Cancelled,
}

/// Whether a tool call may run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny(String),
}

/// Decides each tool call before it runs (`PM-1`, in code only).
pub trait ToolPolicy: Send + Sync {
    fn decide(&self, spec: &ToolSpec, call: &ToolCall) -> Decision;
}

/// Allows read tools only. The safe default until the policy engine (PB-016).
pub struct ReadOnlyPolicy;

impl ToolPolicy for ReadOnlyPolicy {
    fn decide(&self, spec: &ToolSpec, _call: &ToolCall) -> Decision {
        if spec.permission == PermissionClass::Read {
            Decision::Allow
        } else {
            Decision::Deny(format!("{} is not allowed in read-only mode", spec.name))
        }
    }
}

/// What a run uses besides the pipeline's dependencies.
pub struct AgentDeps<'a> {
    pub turn: TurnDeps<'a>,
    pub blobs: &'a dyn BlobStore,
    pub executions: &'a dyn ExecutionLog,
    pub registry: &'a ToolRegistry,
    pub policy: &'a dyn ToolPolicy,
    pub workspace: &'a Workspace,
}

/// A run's task.
#[derive(Clone, Debug)]
pub struct RunConfig<'a> {
    pub conversation_id: &'a str,
    /// Recorded as a pinned system item when the conversation is empty.
    pub system_prompt: Option<&'a str>,
    pub prompt: &'a str,
    pub limits: RunLimits,
    /// A sampling seed sent with every request (EXP-1 block seed, K-024).
    pub seed: Option<u64>,
    /// The context machinery the run uses (truncation, ladder, compaction,
    /// context tools; the sliding window for EXP-1 Arm D).
    pub policy: crate::context::policy::ContextPolicy,
    /// Remind the model to check its work against the request every this many
    /// steps, and once before it finishes ([`review`]). `None`: never.
    pub review_every: Option<u32>,
    /// The todo list, `attempt_final` and the goal ([`finish`]).
    pub finish: finish::FinishOptions,
}

/// Progress reported while a run works.
#[derive(Clone, Debug)]
pub enum AgentEvent {
    /// A step's pipeline progress (`step` counts from 1).
    Step { step: u32, event: TurnEvent },
    /// A tool execution changed state.
    Tool(ExecutionTransition),
    /// A tool call finished (or was denied) with this result.
    ToolResult { call: ToolCall, result: ToolResult },
}

/// The record of a finished run.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunReport {
    /// Groups the run's tool execution records.
    pub run_id: String,
    pub conversation_id: String,
    pub stop: StopReason,
    pub steps: u32,
    pub tool_calls: u32,
    /// Calls with invalid JSON, unknown tools, or arguments that failed the
    /// schema (EXP-1 M9).
    pub malformed_tool_calls: u32,
    /// Calls that ran and failed for any other reason.
    pub failed_tool_calls: u32,
    pub denied_tool_calls: u32,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    /// Steps whose response carried no usage (their tokens are estimated).
    pub steps_without_usage: u32,
    /// The largest calibrated estimate the guard approved (EXP-1 M4 input).
    pub peak_estimate: u32,
    pub input_budget: Option<u32>,
    #[serde(with = "duration_secs")]
    pub wall_clock: Duration,
    /// The last reply's text.
    pub final_text: String,
    /// Replies with neither text nor tool calls (re-asked, see
    /// [`MAX_EMPTY_REPLIES`]).
    pub empty_replies: u32,
    /// Successful `context_recall` calls (EXP-1 M8).
    pub recalls: u32,
    /// Full compactions (EXP-1 M5), those that used the fallback digest, and
    /// those whose first summary passed validation (AC-EX-6).
    pub compactions: u32,
    pub compaction_fallbacks: u32,
    pub compaction_first_pass_valid: u32,
    /// Compactions whose summary was slightly over its cap and trimmed; not
    /// counted as valid on the first reply (K-040).
    pub compactions_trimmed: u32,
    /// Folds committed (EXP-1 M6), fold attempts in all, those that used the
    /// deterministic digest, and those whose every chunk passed validation
    /// on the first reply (AC-EX-6).
    pub folds: u32,
    pub fold_attempts: u32,
    pub fold_fallbacks: u32,
    pub fold_first_pass_valid: u32,
    /// Fold summaries slightly over their cap and trimmed; those folds are
    /// not counted as valid on the first reply (K-040).
    pub fold_summaries_trimmed: u32,
    /// Original and summary tokens of committed folds (M6's compression).
    pub fold_original_tokens: u64,
    pub fold_summary_tokens: u64,
    /// `read_file` calls on a path whose earlier read was truncated (M8).
    pub rereads_of_elided: u32,
    /// Those recalls and repeated reads that went after folded content.
    pub recalls_of_folded: u32,
    pub rereads_of_folded: u32,
    /// The time compactions and folds took, their requests included.
    #[serde(with = "duration_secs")]
    pub summary_time: Duration,
    /// Successful `write_file` calls in append mode, and `write_file` calls
    /// cut off at the output limit (K-042).
    pub append_writes: u32,
    pub cut_off_writes: u32,
    /// Notes added because the run went in circles (K-064).
    pub repeat_notes: u32,
    /// Reminders to check the work against the request (K-066).
    pub review_notes: u32,
    /// Changes accepted although their version was from before the run's own
    /// last change (K-065).
    pub versions_updated: u32,
    /// The todo list, the goal and how the run was finished.
    pub finish: finish::FinishReport,
    /// Whether the run ended because the server rejected a request as longer
    /// than its context window (`ProviderError::ContextOverflow`, EXP-1 M2).
    pub server_overflow: bool,
    /// Compaction and fold summarizer requests the server rejected as longer
    /// than its context window. The step goes on with the deterministic
    /// digest, but each one is a request the guard passed and the server
    /// refused, so it counts as a server overflow (M2, AC-EX-1).
    pub summarizer_overflows: u32,
}

/// How a run ended, in one word (D-116).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// It finished and its goal was found met.
    Verified,
    /// It finished, and nothing shows that the goal is met, or it has none.
    Unverified,
    /// It finished although its goal was found not met.
    GoalUnmet,
    /// Its time, steps, tokens or context ran out.
    OutOfResources,
    /// A failure or a cancellation ended it.
    Failed,
}

impl RunReport {
    pub fn ending(&self) -> Ending {
        use goal::GoalStatus;
        match &self.stop {
            StopReason::Completed => match self.finish.goal {
                Some(GoalStatus::Met) => Ending::Verified,
                Some(GoalStatus::Unmet) => Ending::GoalUnmet,
                _ => Ending::Unverified,
            },
            StopReason::LimitReached { .. } | StopReason::BudgetRefused { .. } => {
                Ending::OutOfResources
            }
            StopReason::Failed { .. } | StopReason::Cancelled => Ending::Failed,
        }
    }

    pub fn total_tokens(&self) -> u64 {
        self.prompt_tokens + self.completion_tokens
    }
}

/// Run the agent loop. Storage failures end the run as `Failed`; everything
/// else the model or the tools do is part of the run.
pub fn run_loop(
    deps: &AgentDeps<'_>,
    config: &RunConfig<'_>,
    cancel: &CancellationHandle,
    on_event: &mut dyn FnMut(AgentEvent),
) -> RunReport {
    let mut finishing = finish::Finish::new(&config.finish, config.prompt);
    finishing.begin(deps);
    let mut report = run_steps(deps, config, &mut finishing, cancel, on_event);
    finishing.end(deps);
    report.finish.goal = finishing.report.goal;
    report
}

fn run_steps(
    deps: &AgentDeps<'_>,
    config: &RunConfig<'_>,
    finishing: &mut finish::Finish<'_>,
    cancel: &CancellationHandle,
    on_event: &mut dyn FnMut(AgentEvent),
) -> RunReport {
    let started = Instant::now();
    let limits = config.limits;
    let mut report = RunReport {
        run_id: crate::context::new_id("agr"),
        conversation_id: config.conversation_id.to_string(),
        stop: StopReason::Completed,
        steps: 0,
        tool_calls: 0,
        malformed_tool_calls: 0,
        failed_tool_calls: 0,
        denied_tool_calls: 0,
        prompt_tokens: 0,
        completion_tokens: 0,
        steps_without_usage: 0,
        peak_estimate: 0,
        input_budget: pipeline::profile_budget(deps.turn.profile)
            .ok()
            .map(|b| b.input_budget),
        wall_clock: Duration::ZERO,
        final_text: String::new(),
        server_overflow: false,
        summarizer_overflows: 0,
        empty_replies: 0,
        recalls: 0,
        compactions: 0,
        compaction_fallbacks: 0,
        compaction_first_pass_valid: 0,
        compactions_trimmed: 0,
        folds: 0,
        fold_attempts: 0,
        fold_fallbacks: 0,
        fold_first_pass_valid: 0,
        fold_summaries_trimmed: 0,
        fold_original_tokens: 0,
        fold_summary_tokens: 0,
        rereads_of_elided: 0,
        recalls_of_folded: 0,
        rereads_of_folded: 0,
        summary_time: Duration::ZERO,
        append_writes: 0,
        cut_off_writes: 0,
        repeat_notes: 0,
        review_notes: 0,
        versions_updated: 0,
        finish: finishing.report.clone(),
    };
    let finish = |mut report: RunReport, stop: StopReason| {
        report.stop = stop;
        report.wall_clock = started.elapsed();
        report
    };

    if let Some(system) = config.system_prompt {
        let opened = crate::prompts::open_conversation(
            deps.turn.ledger,
            config.conversation_id,
            &report.run_id,
            system,
        );
        if let Err(e) = opened {
            return finish(
                report,
                StopReason::Failed {
                    error: e.to_string(),
                },
            );
        }
    }

    let mut tools = deps.registry.openai_tools();
    if config.policy.context_tools {
        tools.extend(context_tools::tool_definitions());
    }
    if config.finish.tools {
        tools.extend(finish::tool_definitions());
    }
    let hold_steps = config
        .policy
        .truncation
        .map(|t| t.recall_hold_steps)
        .unwrap_or(crate::context::truncation::TruncationSettings::default().recall_hold_steps);
    // Recall results held against truncation: (call id, last step held).
    let mut holds: Vec<(String, u32)> = Vec::new();
    let cap = report
        .input_budget
        .map(IngestionCap::for_budget)
        .unwrap_or(IngestionCap {
            max_tokens: crate::tools::cap::MIN_CAP_TOKENS,
        });
    let executor = ToolExecutor {
        registry: deps.registry,
        blobs: deps.blobs,
        log: deps.executions,
        cap,
    };
    let run_deadline = started + limits.max_wall_clock;
    // Model requests and tools run under `step_cancel`, which the watchdog
    // cancels when the caller cancels or the wall-clock limit passes, so an
    // in-flight request cannot run past the run's deadline.
    let watchdog = Watchdog::start(cancel.clone(), run_deadline);
    let step_cancel = watchdog.handle.clone();
    let interrupted = || {
        if cancel.is_cancelled() {
            StopReason::Cancelled
        } else {
            StopReason::LimitReached {
                limit: Limit::WallClock,
            }
        }
    };
    // What the next request says beside the todo list.
    let mut todo_hint: Option<String> = None;
    // From here on the goal is checked although the model still works.
    let reserve = limits.max_wall_clock * config.finish.reserve_percent.min(100) / 100;
    let mut low_time_at = (reserve > Duration::ZERO).then(|| run_deadline - reserve);
    let prompt = config
        .finish
        .goal
        .as_ref()
        .filter(|goal| !goal.is_empty())
        .map_or_else(
            || config.prompt.to_string(),
            |goal| goal.with_request(config.prompt),
        );
    let mut input = StepInput::User(&prompt);
    let mut empty_in_a_row = 0u32;
    // What the repeat guard has to say with the next request.
    let mut note: Option<String> = None;
    let mut repeats = repeat_guard::RepeatGuard::default();
    let mut own_changes = own_changes::OwnChanges::default();
    let mut review = config
        .review_every
        .map(|every| review::Review::new(every, config.prompt));

    loop {
        if cancel.is_cancelled() {
            return finish(report, StopReason::Cancelled);
        }
        let limit = if report.steps >= limits.max_steps {
            Some(Limit::Steps)
        } else if report.total_tokens() >= limits.max_total_tokens {
            Some(Limit::TotalTokens)
        } else if Instant::now() >= run_deadline {
            Some(Limit::WallClock)
        } else {
            None
        };
        if let Some(limit) = limit {
            return finish(report, StopReason::LimitReached { limit });
        }
        if low_time_at.is_some_and(|at| Instant::now() >= at) {
            low_time_at = None;
            let left = run_deadline.saturating_duration_since(Instant::now());
            let told = finishing.low_time(deps, config.conversation_id, left, &step_cancel);
            take_finish(finishing, &mut report);
            match told {
                Ok(Some(told)) => {
                    note = Some(match note.take() {
                        Some(note) => format!("{note}\n\n{told}"),
                        None => told,
                    });
                }
                Ok(None) => {}
                Err(TurnError::Cancelled) => return finish(report, interrupted()),
                Err(e) => {
                    return finish(
                        report,
                        StopReason::Failed {
                            error: e.to_string(),
                        },
                    )
                }
            }
        }

        let entry = match deps.turn.queue.enqueue(Priority::Foreground, "agent step") {
            Ok((entry, _)) => entry,
            Err(e) => {
                return finish(
                    report,
                    StopReason::Failed {
                        error: e.to_string(),
                    },
                )
            }
        };
        let step = report.steps + 1;
        holds.retain(|(_, until)| *until >= step);
        let held = match held_items(deps.turn.ledger, config.conversation_id, &holds) {
            Ok(held) => held,
            Err(e) => {
                return finish(
                    report,
                    StopReason::Failed {
                        error: e.to_string(),
                    },
                )
            }
        };
        let mut approved = 0;
        let findings = finishing.open_findings();
        let outcome = pipeline::run_step(
            &deps.turn,
            config.conversation_id,
            std::mem::replace(&mut input, StepInput::ToolResults(Vec::new())),
            pipeline::StepOptions {
                note: note.take().as_deref(),
                todo_list: config.finish.tools,
                todo_hint: todo_hint.take().as_deref(),
                open_findings: findings.as_deref(),
                tools: &tools,
                seed: config.seed,
                truncation: config.policy.truncation.as_ref(),
                held: Some(&held),
                ladder: config.policy.ladder.as_ref(),
                compaction: config.policy.compaction.as_ref(),
                sliding_window: config.policy.sliding_window.as_ref(),
                segmentation: config.policy.segmentation.as_ref(),
                folding: config.policy.folding.as_ref(),
            },
            entry.id,
            step_cancel.clone(),
            &mut |event| {
                match &event {
                    TurnEvent::Started { estimate, .. }
                    | TurnEvent::ToolResultsRecorded { estimate, .. } => approved = *estimate,
                    _ => {}
                }
                on_event(AgentEvent::Step { step, event })
            },
        );
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(TurnError::Guard(refusal)) => {
                return finish(report, StopReason::BudgetRefused { refusal })
            }
            Err(TurnError::Cancelled) => return finish(report, interrupted()),
            Err(e) => {
                report.server_overflow = matches!(
                    e,
                    TurnError::Provider(crate::provider::errors::ProviderError::ContextOverflow(_))
                );
                return finish(
                    report,
                    StopReason::Failed {
                        error: e.to_string(),
                    },
                );
            }
        };
        report.steps = step;
        report.peak_estimate = report.peak_estimate.max(approved);
        if let Some(c) = &outcome.compaction {
            report.compactions += 1;
            report.summary_time += Duration::from_millis(c.millis);
            report.compaction_fallbacks += u32::from(c.fallback);
            report.compaction_first_pass_valid += u32::from(c.first_pass_valid);
            report.compactions_trimmed += u32::from(c.trimmed);
            report.summarizer_overflows += u32::from(c.summarizer_overflow);
            // Summarizer tokens count toward the run's total (M3).
            report.prompt_tokens += c.prompt_tokens;
            report.completion_tokens += c.completion_tokens;
        }
        for f in &outcome.folds {
            report.fold_attempts += 1;
            report.summary_time += Duration::from_millis(f.millis);
            report.fold_fallbacks += u32::from(f.fallback);
            report.fold_first_pass_valid += u32::from(f.first_pass_valid);
            report.fold_summaries_trimmed += f.trimmed;
            report.summarizer_overflows += u32::from(f.summarizer_overflow);
            if f.committed {
                report.folds += 1;
                report.fold_original_tokens += u64::from(f.original_tokens);
                report.fold_summary_tokens += u64::from(f.summary_tokens);
            }
            // Fold summarizer tokens count toward the run's total (M3).
            report.prompt_tokens += f.prompt_tokens;
            report.completion_tokens += f.completion_tokens;
        }
        let response = &outcome.response;
        if response.usage_reported {
            report.prompt_tokens += u64::from(response.usage.prompt_tokens);
            report.completion_tokens += u64::from(response.usage.completion_tokens);
        } else {
            report.steps_without_usage += 1;
            report.prompt_tokens += u64::from(approved);
            report.completion_tokens += u64::from(estimated_completion_tokens(response));
        }
        if response.tool_calls.is_empty() && response.message.content.trim().is_empty() {
            // Neither an answer nor a call: not the model declaring itself
            // done (seen live as a stream with no content and no usage). Hide
            // the empty reply and ask again with the same context.
            report.empty_replies += 1;
            empty_in_a_row += 1;
            let empty: Vec<String> = outcome
                .items
                .iter()
                .filter(|i| i.kind == ItemKind::AssistantMessage)
                .map(|i| i.id.clone())
                .collect();
            if let Err(e) = deps.turn.ledger.append_operation(
                config.conversation_id,
                OperationKind::Drop,
                &empty,
                "empty reply",
                EMPTY_REPLY_DECIDER,
            ) {
                return finish(
                    report,
                    StopReason::Failed {
                        error: e.to_string(),
                    },
                );
            }
            if empty_in_a_row > MAX_EMPTY_REPLIES {
                return finish(
                    report,
                    StopReason::Failed {
                        error: format!(
                            "the model sent {empty_in_a_row} empty replies in a row \
                             (no text and no tool calls)"
                        ),
                    },
                );
            }
            input = StepInput::ToolResults(Vec::new());
            continue;
        }
        empty_in_a_row = 0;
        report.final_text = response.message.content.clone();
        if response.tool_calls.is_empty() {
            note = review.as_mut().and_then(|r| r.at_end(step));
            if note.is_some() {
                report.review_notes += 1;
                input = StepInput::ToolResults(Vec::new());
                continue;
            }
            let message = response.message.content.as_str();
            match judge(
                finishing,
                &mut report,
                deps,
                config,
                message,
                true,
                &step_cancel,
            ) {
                Ok(finish::Judgement::Accept) => return finish(report, StopReason::Completed),
                Ok(finish::Judgement::GoOn(why)) => note = Some(why),
                Err(TurnError::Cancelled) => return finish(report, interrupted()),
                Err(e) => {
                    return finish(
                        report,
                        StopReason::Failed {
                            error: e.to_string(),
                        },
                    )
                }
            }
            input = StepInput::ToolResults(Vec::new());
            continue;
        }

        note = repeats.observe_thought(&response.reasoning);
        let mut results = Vec::with_capacity(response.tool_calls.len());
        let mixed = config
            .finish
            .tools
            .then(|| finish::mixed_final(&response.tool_calls))
            .flatten();
        // The message of an `attempt_final`, judged once every call of the
        // turn has run.
        let mut submitted: Option<String> = None;
        for call in &response.tool_calls {
            if step_cancel.is_cancelled() {
                return finish(report, interrupted());
            }
            report.tool_calls += 1;
            let name = call.function_name.as_str();
            if name == "read_file" {
                let earlier = elided_read(deps.turn.ledger, config.conversation_id, call);
                report.rereads_of_elided += u32::from(earlier.is_some());
                report.rereads_of_folded += u32::from(earlier == Some(ItemState::Folded));
            }
            let context_tool = config.policy.context_tools
                && matches!(name, context_tools::RELEASE | context_tools::RECALL);
            let finish_tool = config.finish.tools && finish::is_finish_tool(name);
            let result = if let Some(refused) = &mixed {
                report.denied_tool_calls += 1;
                refused.clone()
            } else if context_tool {
                run_context_tool(deps, config.conversation_id, call, cap)
            } else if finish_tool && name == finish::ATTEMPT_FINAL {
                match finish::final_message(call) {
                    Ok(message) => {
                        submitted = Some(message);
                        ToolResult::ok(SUBMITTED)
                    }
                    Err(problem) => problem,
                }
            } else if finish_tool {
                finish::todo_write(deps.turn.ledger, config.conversation_id, call)
            } else {
                match deps.registry.get(&call.function_name) {
                    Some(spec) => match deps.policy.decide(spec, call) {
                        Decision::Allow => {
                            // The run's deadline reaches the tool only through the
                            // watchdog's cancel, so a tool stopped by the
                            // wall-clock limit always ends `interrupted`; a second
                            // deadline here would race the cancel and sometimes
                            // record a timeout (a failed call) instead.
                            let deadline = Instant::now() + limits.tool_timeout;
                            let ctx = ToolContext {
                                workspace: deps.workspace,
                                cancel: &step_cancel,
                                deadline,
                            };
                            let updated = own_changes.current(call, deps.workspace);
                            report.versions_updated += u32::from(updated.is_some());
                            let before = own_changes.before(call, deps.workspace);
                            let sent = updated.as_ref().unwrap_or(call);
                            match executor.execute(&report.run_id, sent, &ctx, &mut |t| {
                                on_event(AgentEvent::Tool(t.clone()))
                            }) {
                                Ok(result) => {
                                    own_changes.done(call, before, &result, deps.workspace);
                                    result
                                }
                                Err(e) => {
                                    return finish(
                                        report,
                                        StopReason::Failed {
                                            error: e.to_string(),
                                        },
                                    )
                                }
                            }
                        }
                        Decision::Deny(reason) => {
                            report.denied_tool_calls += 1;
                            ToolResult::error(ErrorKind::Denied, reason)
                        }
                    },
                    // Unknown tools are reported by the registry with the list.
                    None => executor.registry.call(
                        call,
                        &ToolContext::new(deps.workspace, cancel, Duration::from_secs(1)),
                    ),
                }
            };
            // A call whose arguments were cut off by the reply limit reads as
            // invalid JSON; say what happened so the model writes in parts
            // instead of guessing (K-036).
            let result =
                if response.cut_off && result.error_kind == Some(ErrorKind::InvalidArguments) {
                    report.cut_off_writes += u32::from(name == "write_file");
                    ToolResult::error(ErrorKind::InvalidArguments, cut_off_message(deps))
                } else {
                    result
                };
            let appends = call.arguments.get("mode").and_then(|v| v.as_str()) == Some("append");
            if name == "write_file" && appends && result.error_kind.is_none() {
                report.append_writes += 1;
            }
            if context_tool && name == context_tools::RECALL && result.error_kind.is_none() {
                report.recalls += 1;
                let folded = recalls_folded(deps.turn.ledger, config.conversation_id, call);
                report.recalls_of_folded += u32::from(folded);
                holds.push((call.id.clone(), step + hold_steps));
            }
            match result.error_kind {
                Some(ErrorKind::InvalidArguments | ErrorKind::UnknownTool) => {
                    report.malformed_tool_calls += 1
                }
                Some(ErrorKind::Denied) | None => {}
                Some(ErrorKind::Cancelled) => {
                    on_event(AgentEvent::ToolResult {
                        call: call.clone(),
                        result,
                    });
                    return finish(report, interrupted());
                }
                Some(_) => report.failed_tool_calls += 1,
            }
            note = repeats.observe(call, &result).or(note);
            if let Some(review) = &mut review {
                review.observe(call, &result, step);
            }
            finishing.observe(deps, call, &result);
            results.push(NewToolResult {
                call_id: call.id.clone(),
                tool: call.function_name.clone(),
                text: result.to_model_text(),
            });
            on_event(AgentEvent::ToolResult {
                call: call.clone(),
                result,
            });
        }
        todo_hint = finishing.end_step();
        report
            .finish
            .todo_updates
            .clone_from(&finishing.report.todo_updates);
        report.finish.todo_nudges = finishing.report.todo_nudges;
        if let Some(message) = submitted {
            report.final_text = message.clone();
            match judge(
                finishing,
                &mut report,
                deps,
                config,
                &message,
                false,
                &step_cancel,
            ) {
                Ok(finish::Judgement::Accept) => {
                    let recorded = record_results(deps, config.conversation_id, results);
                    let stop = match recorded {
                        Ok(()) => StopReason::Completed,
                        Err(e) => StopReason::Failed {
                            error: e.to_string(),
                        },
                    };
                    return finish(report, stop);
                }
                Ok(finish::Judgement::GoOn(why)) => {
                    // Why goes into a note of its own: guidance in a tool
                    // result is followed less often.
                    for result in &mut results {
                        if result.tool == finish::ATTEMPT_FINAL {
                            result.text = NOT_ACCEPTED.to_string();
                        }
                    }
                    note = Some(why);
                    input = StepInput::ToolResults(results);
                    continue;
                }
                Err(TurnError::Cancelled) => return finish(report, interrupted()),
                Err(e) => {
                    return finish(
                        report,
                        StopReason::Failed {
                            error: e.to_string(),
                        },
                    )
                }
            }
        }
        report.repeat_notes += u32::from(note.is_some());
        if note.is_none() {
            note = review.as_mut().and_then(|r| r.after_step(step));
            report.review_notes += u32::from(note.is_some());
        }
        input = StepInput::ToolResults(results);
    }
}

/// The result of an accepted `attempt_final`. Nobody is there to review a
/// headless run, so it is accepted automatically (`TL-7`).
const SUBMITTED: &str = "Submitted; accepted automatically (auto).";

/// The result of an `attempt_final` that sends the model back.
const NOT_ACCEPTED: &str = "Not finished yet. The next message says what is missing.";

/// Judge the model's wish to finish, and take what it cost into the report.
fn judge(
    finishing: &mut finish::Finish<'_>,
    report: &mut RunReport,
    deps: &AgentDeps<'_>,
    config: &RunConfig<'_>,
    message: &str,
    bare: bool,
    cancel: &CancellationHandle,
) -> Result<finish::Judgement, TurnError> {
    let judged = finishing.judge(
        deps,
        config.conversation_id,
        message,
        bare,
        config.limits.tool_timeout,
        cancel,
    );
    take_finish(finishing, report);
    judged
}

/// Take what the finish knows into the report.
fn take_finish(finishing: &finish::Finish<'_>, report: &mut RunReport) {
    // The check's tokens count toward the run's total (M3).
    report.prompt_tokens +=
        finishing.report.review_prompt_tokens - report.finish.review_prompt_tokens;
    report.completion_tokens +=
        finishing.report.review_completion_tokens - report.finish.review_completion_tokens;
    report.finish = finishing.report.clone();
}

/// Record the results of a run's last calls, so that every call in the ledger
/// has its answer.
fn record_results(
    deps: &AgentDeps<'_>,
    conversation_id: &str,
    results: Vec<NewToolResult>,
) -> anyhow::Result<()> {
    let ledger = deps.turn.ledger;
    let turn = crate::context::store::next_turn(&ledger.items(conversation_id)?)
        .saturating_sub(1)
        .max(1);
    let run_id = crate::context::new_id("run");
    for result in results {
        let mut item = crate::context::NewItem::new(
            conversation_id,
            &run_id,
            turn,
            ItemKind::ToolResult,
            result.text,
        );
        item.refs = vec![result.call_id, result.tool];
        ledger.append_item(item)?;
    }
    Ok(())
}

/// What a call whose arguments the reply limit cut off is told (K-036).
pub fn cut_off_message(deps: &AgentDeps<'_>) -> String {
    let limit = crate::context::pipeline::profile_budget(deps.turn.profile)
        .map(|budget| format!("{} tokens", budget.reserve))
        .unwrap_or_else(|_| "its limit".to_string());
    format!(
        "your reply reached the output limit ({limit}, thinking included) and was cut off, so \
         this call's arguments are incomplete and nothing was done. Write large files in parts: \
         create the file with a first part of at most about 300 lines, then add each further \
         part with write_file and mode \"append\""
    )
}

/// Run a context tool for `call`: validate, execute, and cap a recall.
fn run_context_tool(
    deps: &AgentDeps<'_>,
    conversation_id: &str,
    call: &ToolCall,
    cap: IngestionCap,
) -> ToolResult {
    let name = call.function_name.as_str();
    let schema = context_tools::parameters(name).expect("a context tool");
    if let Err(e) = crate::tools::schema::validate(&schema, &call.arguments) {
        return ToolResult::error(ErrorKind::InvalidArguments, e);
    }
    if name == context_tools::RELEASE {
        return context_tools::release(deps.turn.ledger, conversation_id, &call.arguments);
    }
    let result = context_tools::recall(
        deps.turn.ledger,
        deps.blobs,
        conversation_id,
        &call.arguments,
    );
    match crate::tools::cap::apply(result.clone(), name, cap, deps.blobs) {
        Ok(capped) => capped,
        Err(_) => result,
    }
}

/// The ledger ids of the results of held recall calls.
fn held_items(
    ledger: &dyn crate::context::LedgerStore,
    conversation_id: &str,
    holds: &[(String, u32)],
) -> anyhow::Result<std::collections::HashSet<String>> {
    if holds.is_empty() {
        return Ok(Default::default());
    }
    Ok(ledger
        .items(conversation_id)?
        .into_iter()
        .filter(|i| i.kind == ItemKind::ToolResult)
        .filter(|i| {
            i.refs
                .first()
                .is_some_and(|id| holds.iter().any(|(held, _)| held == id))
        })
        .map(|i| i.id)
        .collect())
}

/// Whether a `context_recall` call names something that a fold replaced.
fn recalls_folded(
    ledger: &dyn crate::context::LedgerStore,
    conversation_id: &str,
    call: &ToolCall,
) -> bool {
    let handle = call.arguments["handle"].as_str().unwrap_or_default().trim();
    let first = handle.split_once("..").map_or(handle, |(first, _)| first);
    let (Some(id), Ok(items), Ok(ops)) = (
        crate::context::item_id_for_handle(first),
        ledger.items(conversation_id),
        ledger.operations(conversation_id),
    ) else {
        return false;
    };
    crate::context::view::compute(&items, &ops)
        .iter()
        .any(|v| v.item.id == id && v.state == ItemState::Folded)
}

/// What became of the earlier read of the path that a `read_file` call names,
/// when it is no longer whole in the current view (EXP-1 M8, a re-read of
/// elided content). A folded one counts before others.
fn elided_read(
    ledger: &dyn crate::context::LedgerStore,
    conversation_id: &str,
    call: &ToolCall,
) -> Option<ItemState> {
    let norm = |p: &str| {
        p.trim()
            .replace('\\', "/")
            .trim_start_matches("./")
            .to_lowercase()
    };
    let path = call
        .arguments
        .get("path")
        .and_then(|p| p.as_str())
        .map(norm)?;
    let (Ok(items), Ok(ops)) = (
        ledger.items(conversation_id),
        ledger.operations(conversation_id),
    ) else {
        return None;
    };
    let reads: std::collections::HashMap<String, String> = items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolCall)
        .flat_map(|i| serde_json::from_str::<Vec<ToolCall>>(&i.content).unwrap_or_default())
        .filter(|c| c.function_name == "read_file")
        .filter_map(|c| {
            let p = c.arguments.get("path")?.as_str()?.to_string();
            Some((c.id, norm(&p)))
        })
        .collect();
    crate::context::view::compute(&items, &ops)
        .iter()
        .filter(|v| {
            matches!(
                v.state,
                ItemState::Truncated | ItemState::Compacted | ItemState::Folded
            ) && v.item.kind == ItemKind::ToolResult
                && v.item
                    .refs
                    .first()
                    .and_then(|id| reads.get(id))
                    .is_some_and(|p| *p == path)
        })
        .map(|v| v.state)
        .max_by_key(|state| *state == ItemState::Folded)
}

/// Cancels its handle when the outer handle is cancelled or the deadline
/// passes; stops watching when dropped.
struct Watchdog {
    handle: CancellationHandle,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Watchdog {
    fn start(outer: CancellationHandle, deadline: Instant) -> Self {
        use std::sync::atomic::{AtomicBool, Ordering};
        let handle = CancellationHandle::new();
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let (inner, stopping) = (handle.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            while !stopping.load(Ordering::SeqCst) {
                if outer.is_cancelled() || Instant::now() >= deadline {
                    inner.cancel();
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        Self {
            handle,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The completion tokens of a response whose server reported no usage: its
/// text, its reasoning, and the tool calls it generated (a `write_file` call
/// can carry a whole file in its arguments).
fn estimated_completion_tokens(response: &crate::conversation::NormalizedResponse) -> u32 {
    use crate::context::estimate::text_tokens;
    let calls = if response.tool_calls.is_empty() {
        0
    } else {
        let wire: Vec<serde_json::Value> = response
            .tool_calls
            .iter()
            .map(|c| serde_json::json!({ "name": c.function_name, "arguments": c.arguments }))
            .collect();
        text_tokens(&serde_json::Value::Array(wire).to_string())
    };
    text_tokens(&response.message.content)
        .saturating_add(text_tokens(&response.reasoning))
        .saturating_add(calls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec(name: &'static str, permission: PermissionClass) -> ToolSpec {
        ToolSpec {
            name,
            description: "",
            parameters: json!({}),
            permission,
        }
    }

    #[test]
    fn estimated_completion_counts_tool_call_payloads() {
        use crate::conversation::NormalizedResponse;
        let text_only = NormalizedResponse::text("ok");
        let mut tool_only = NormalizedResponse::text("");
        tool_only.tool_calls = vec![ToolCall {
            id: "c".into(),
            function_name: "write_file".into(),
            arguments: json!({"path": "a.rs", "content": "fn main() { println!(\"hi\"); }\n".repeat(200)}),
        }];
        let file_tokens = crate::context::estimate::text_tokens(
            tool_only.tool_calls[0].arguments["content"]
                .as_str()
                .unwrap(),
        );
        assert!(estimated_completion_tokens(&tool_only) >= file_tokens);
        assert_eq!(
            estimated_completion_tokens(&text_only),
            crate::context::estimate::text_tokens("ok")
        );
    }

    #[test]
    fn the_read_only_policy_allows_reads_only() {
        let call = ToolCall {
            id: "c".into(),
            function_name: "x".into(),
            arguments: json!({}),
        };
        assert_eq!(
            ReadOnlyPolicy.decide(&spec("read_file", PermissionClass::Read), &call),
            Decision::Allow
        );
        for class in [
            PermissionClass::Write,
            PermissionClass::Destructive,
            PermissionClass::Execute,
        ] {
            assert!(matches!(
                ReadOnlyPolicy.decide(&spec("w", class), &call),
                Decision::Deny(_)
            ));
        }
    }

    #[test]
    fn stop_reasons_serialize_with_a_kind_tag() {
        let stop = StopReason::LimitReached {
            limit: Limit::WallClock,
        };
        assert_eq!(
            serde_json::to_value(stop).unwrap(),
            json!({"kind": "limit_reached", "limit": "wall_clock"})
        );
        assert_eq!(
            serde_json::to_value(StopReason::Completed).unwrap(),
            json!({"kind": "completed"})
        );
    }

    #[test]
    fn default_limits_are_the_w1_values() {
        let limits = RunLimits::default();
        assert_eq!(limits.max_steps, 200);
        assert_eq!(limits.max_total_tokens, 20_000_000);
        assert_eq!(limits.max_wall_clock, Duration::from_secs(14_400));
    }
    /// Replies in order, then repeats the last one.
    #[derive(Debug)]
    struct Replies(std::sync::Mutex<Vec<crate::conversation::NormalizedResponse>>);

    impl crate::provider::traits::Provider for Replies {
        fn id(&self) -> &str {
            "replies"
        }
        fn display_name(&self) -> &str {
            "Replies"
        }
        fn check_connectivity(&self) -> crate::provider::openai::ProviderConnectivity {
            crate::provider::openai::ProviderConnectivity::Connected {
                message: "ok".into(),
            }
        }
        fn discover_models(&self) -> Vec<crate::provider::openai::ModelInfo> {
            Vec::new()
        }
        fn probe_capabilities(&self) -> crate::provider::capabilities::ModelCapabilities {
            Default::default()
        }
        fn chat(
            &self,
            _messages: Vec<crate::conversation::Message>,
            _cancel: Option<CancellationHandle>,
            _on_event: &mut dyn FnMut(
                crate::conversation::NormalizedResponse,
            )
                -> Result<(), crate::provider::errors::ProviderError>,
        ) -> Result<crate::conversation::NormalizedResponse, crate::provider::errors::ProviderError>
        {
            let mut replies = self.0.lock().unwrap();
            let reply = if replies.len() > 1 {
                replies.remove(0)
            } else {
                replies[0].clone()
            };
            Ok(reply)
        }
    }

    fn run_replies(texts: &[&str]) -> (RunReport, crate::context::MemoryLedgerStore, String) {
        use crate::context::LedgerStore;
        let replies = Replies(std::sync::Mutex::new(
            texts
                .iter()
                .map(|t| {
                    let mut r = crate::conversation::NormalizedResponse::text(*t);
                    r.usage_reported = true;
                    r.usage.prompt_tokens = 50;
                    r
                })
                .collect(),
        ));
        let ledger = crate::context::MemoryLedgerStore::default();
        let queue = crate::request_queue::RequestQueue::default();
        let mut profile = crate::settings::ProviderProfile::with_id("p");
        profile.model.context_window = Some(16_384);
        profile.model.max_output_tokens = Some(256);
        profile.model.thinking_enabled = false;
        let registry = ToolRegistry::default();
        let dir = std::env::temp_dir().join(crate::context::new_id("agent-empty"));
        std::fs::create_dir_all(&dir).unwrap();
        let workspace = Workspace::new(&dir).unwrap();
        let conversation = ledger.create_conversation("c").unwrap();
        let deps = AgentDeps {
            turn: TurnDeps {
                ledger: &ledger,
                calibration: &ledger,
                queue: &queue,
                provider: &replies,
                profile: &profile,
            },
            blobs: &ledger,
            executions: &ledger,
            registry: &registry,
            policy: &AllowAll,
            workspace: &workspace,
        };
        let config = RunConfig {
            review_every: None,
            finish: Default::default(),
            conversation_id: &conversation.id,
            system_prompt: None,
            prompt: "do it",
            limits: RunLimits {
                max_steps: 20,
                max_total_tokens: 1_000_000,
                max_wall_clock: Duration::from_secs(60),
                tool_timeout: Duration::from_secs(10),
            },
            seed: None,
            policy: crate::context::policy::ContextPolicy::none(),
        };
        let report = run_loop(&deps, &config, &CancellationHandle::new(), &mut |_| {});
        let _ = std::fs::remove_dir_all(&dir);
        (report, ledger, conversation.id)
    }

    #[test]
    fn an_empty_reply_is_asked_again_not_taken_as_done() {
        use crate::context::{view, LedgerStore};
        let (report, ledger, conversation) = run_replies(&["", "  ", "all done"]);
        assert_eq!(report.stop, StopReason::Completed);
        assert_eq!(report.final_text, "all done");
        assert_eq!(report.empty_replies, 2);
        assert_eq!(report.steps, 3);
        // The empty replies are in the ledger but not in the view.
        let items = ledger.items(&conversation).unwrap();
        let ops = ledger.operations(&conversation).unwrap();
        let v = view::compute(&items, &ops);
        let sent: Vec<String> = view::sent_items(&v)
            .iter()
            .filter(|s| s.kind == ItemKind::AssistantMessage)
            .map(|s| s.content.to_string())
            .collect();
        assert_eq!(sent, vec!["all done".to_string()]);
        assert!(ops.iter().any(|o| o.decided_by == EMPTY_REPLY_DECIDER));
    }

    #[test]
    fn too_many_empty_replies_in_a_row_fail_the_run() {
        let (report, _, _) = run_replies(&[""]);
        assert!(
            matches!(&report.stop, StopReason::Failed { error } if error.contains("empty replies")),
            "{:?}",
            report.stop
        );
        assert_eq!(report.empty_replies, MAX_EMPTY_REPLIES + 1);
    }
    /// Decides a reply from the messages sent.
    type Decide = dyn Fn(&[crate::conversation::Message]) -> crate::conversation::NormalizedResponse
        + Send
        + Sync;

    /// A provider that decides each reply from the messages it is sent.
    struct Reactive(Box<Decide>);

    impl std::fmt::Debug for Reactive {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("Reactive")
        }
    }

    impl crate::provider::traits::Provider for Reactive {
        fn id(&self) -> &str {
            "reactive"
        }
        fn display_name(&self) -> &str {
            "Reactive"
        }
        fn check_connectivity(&self) -> crate::provider::openai::ProviderConnectivity {
            crate::provider::openai::ProviderConnectivity::Connected {
                message: "ok".into(),
            }
        }
        fn discover_models(&self) -> Vec<crate::provider::openai::ModelInfo> {
            Vec::new()
        }
        fn probe_capabilities(&self) -> crate::provider::capabilities::ModelCapabilities {
            Default::default()
        }
        fn chat(
            &self,
            messages: Vec<crate::conversation::Message>,
            _cancel: Option<CancellationHandle>,
            _on_event: &mut dyn FnMut(
                crate::conversation::NormalizedResponse,
            )
                -> Result<(), crate::provider::errors::ProviderError>,
        ) -> Result<crate::conversation::NormalizedResponse, crate::provider::errors::ProviderError>
        {
            let mut r = (self.0)(&messages);
            r.usage_reported = true;
            r.usage.prompt_tokens = 100;
            Ok(r)
        }
    }

    fn call_reply(name: &str, args: serde_json::Value) -> crate::conversation::NormalizedResponse {
        let mut r = crate::conversation::NormalizedResponse::text("");
        r.tool_calls = vec![ToolCall {
            id: String::new(),
            function_name: name.into(),
            arguments: args,
        }];
        r
    }

    #[derive(Debug)]
    struct AllowAll;
    impl ToolPolicy for AllowAll {
        fn decide(&self, _spec: &ToolSpec, _call: &ToolCall) -> Decision {
            Decision::Allow
        }
    }

    /// Run a loop that sends `replies` in turn and then finishes; return the
    /// first call's result text and the run's report.
    fn run_calls(replies: Vec<crate::conversation::NormalizedResponse>) -> (String, RunReport) {
        let provider = Reactive(Box::new(move |messages| {
            let steps = messages
                .iter()
                .filter(|m| m.role == crate::conversation::models::Role::Assistant)
                .count();
            replies
                .get(steps)
                .cloned()
                .unwrap_or_else(|| crate::conversation::NormalizedResponse::text("done"))
        }));
        run_with(provider)
    }

    fn run_with(provider: Reactive) -> (String, RunReport) {
        run_reviewed(provider, None)
    }

    fn run_reviewed(provider: Reactive, review_every: Option<u32>) -> (String, RunReport) {
        use crate::context::LedgerStore;
        let dir = std::env::temp_dir().join(crate::context::new_id("agent-cutoff"));
        std::fs::create_dir_all(&dir).unwrap();
        let ledger = crate::context::MemoryLedgerStore::default();
        let queue = crate::request_queue::RequestQueue::default();
        let mut profile = crate::settings::ProviderProfile::with_id("p");
        profile.model.context_window = Some(32_768);
        profile.model.max_output_tokens = Some(256);
        profile.model.thinking_enabled = false;
        let registry =
            crate::tools::builtin_registry(crate::tools::command::Shell::platform_default());
        let workspace = Workspace::new(&dir).unwrap();
        let conversation = ledger.create_conversation("c").unwrap();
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
            policy: &AllowAll,
            workspace: &workspace,
        };
        let config = RunConfig {
            review_every,
            finish: Default::default(),
            conversation_id: &conversation.id,
            system_prompt: None,
            prompt: "do it",
            limits: RunLimits {
                max_steps: 5,
                max_total_tokens: 10_000_000,
                max_wall_clock: Duration::from_secs(60),
                tool_timeout: Duration::from_secs(10),
            },
            seed: None,
            policy: crate::context::policy::ContextPolicy::none(),
        };
        let report = run_loop(&deps, &config, &CancellationHandle::new(), &mut |_| {});
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(report.stop, StopReason::Completed, "{:?}", report.stop);
        let result = ledger
            .items(&conversation.id)
            .unwrap()
            .into_iter()
            .find(|i| i.kind == ItemKind::ToolResult)
            .expect("the call was answered")
            .content;
        (result, report)
    }

    /// The result text of a read call with unparseable arguments, cut off or
    /// not.
    fn malformed_call_result(cut_off: bool) -> String {
        let raw = serde_json::Value::String(r#"{"path": "a.txt", "start_li"#.into());
        let mut reply = call_reply("read_file", raw);
        reply.cut_off = cut_off;
        let (result, report) = run_calls(vec![reply]);
        assert_eq!(report.malformed_tool_calls, 1, "still counted as malformed");
        assert_eq!(report.cut_off_writes, 0, "not a write");
        result
    }

    #[test]
    fn a_repeating_run_gets_a_note_as_a_user_message_and_keeps_its_reasoning() {
        use std::sync::{Arc, Mutex};
        let sent: Arc<Mutex<Vec<Vec<crate::conversation::Message>>>> = Arc::default();
        let seen = sent.clone();
        let provider = Reactive(Box::new(move |messages| {
            let mut sent = seen.lock().unwrap();
            sent.push(messages.to_vec());
            if sent.len() > 3 {
                return crate::conversation::NormalizedResponse::text("done");
            }
            let mut reply = call_reply("list_dir", json!({"path": "."}));
            reply.reasoning = format!("thought {}", sent.len());
            reply
        }));
        let (_, report) = run_with(provider);
        assert_eq!(report.repeat_notes, 1);
        let sent = sent.lock().unwrap();
        let last = &sent[3];
        let thoughts: Vec<_> = last.iter().filter_map(|m| m.reasoning.as_deref()).collect();
        assert_eq!(thoughts, vec!["thought 1", "thought 2", "thought 3"]);
        let end = last.last().unwrap();
        assert_eq!(end.role, crate::conversation::models::Role::User);
        assert!(end.content.contains("3 times"), "{}", end.content);
        assert_eq!(
            last[last.len() - 2].role,
            crate::conversation::models::Role::Tool
        );
        assert!(!sent[2].iter().any(|m| m.content.contains("Automatic note")));
    }

    #[test]
    fn an_edit_with_the_version_from_before_the_runs_own_edit_goes_through() {
        let edit = |old: &str, new: &str| {
            let version = crate::tools::fs::version_of(b"a b\n");
            let arguments =
                json!({"path": "f.txt", "old_text": old, "new_text": new, "version": version});
            call_reply("edit_file", arguments)
        };
        let write = call_reply("write_file", json!({"path": "f.txt", "content": "a b\n"}));
        let (_, report) = run_calls(vec![write, edit("a", "x"), edit("b", "y")]);
        assert_eq!((report.versions_updated, report.failed_tool_calls), (1, 0));
    }

    #[test]
    fn a_model_that_finishes_after_changes_is_asked_once_to_check() {
        let provider = Reactive(Box::new(|messages| {
            let replies = messages
                .iter()
                .filter(|m| m.role == crate::conversation::models::Role::Assistant)
                .count();
            match replies {
                0 => call_reply("write_file", json!({"path": "f.txt", "content": "a"})),
                1 => crate::conversation::NormalizedResponse::text("done"),
                _ => {
                    let last = messages.last().unwrap();
                    assert!(last.content.contains("Before you finish"), "{last:?}");
                    crate::conversation::NormalizedResponse::text("done, checked")
                }
            }
        }));
        let (_, report) = run_reviewed(provider, Some(40));
        assert_eq!((report.review_notes, report.steps), (1, 3));
        assert_eq!(report.final_text, "done, checked");
    }

    #[test]
    fn appends_and_cut_off_writes_are_counted() {
        let write = |mode: &str| {
            let arguments = json!({"path": "big.py", "content": "x = 1\n", "mode": mode});
            call_reply("write_file", arguments)
        };
        let raw = serde_json::Value::String(r#"{"path": "big.py", "content": "x ="#.into());
        let mut cut = call_reply("write_file", raw);
        cut.cut_off = true;
        // The second append names no version, so it is refused.
        let replies = vec![cut, write("append"), write("append"), write("replace")];
        let (_, report) = run_calls(replies);
        assert_eq!((report.append_writes, report.cut_off_writes), (1, 1));
    }

    #[test]
    fn a_call_cut_off_by_the_reply_limit_is_told_so() {
        // K-036: the model hears that its reply was cut off and how to write
        // instead, not only that the arguments are not valid JSON.
        let cut = malformed_call_result(true);
        assert!(
            cut.contains("reached the output limit (256 tokens"),
            "{cut}"
        );
        assert!(cut.contains("Write large files in parts"), "{cut}");
        assert!(cut.contains("mode \"append\""), "{cut}");
        let plain = malformed_call_result(false);
        assert!(plain.contains("not valid JSON"), "{plain}");
        assert!(!plain.contains("output limit"), "{plain}");
    }

    #[test]
    fn a_recalled_item_is_held_and_counted() {
        use crate::context::{view, LedgerStore};
        // Reads a big file, idles until the read is elided, recalls it from
        // the stub's handle, then idles and finishes.
        let provider = Reactive(Box::new(|messages| {
            let all: String = messages
                .iter()
                .map(|m| m.content.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let recalled = messages.iter().any(|m| {
                m.tool_calls
                    .iter()
                    .any(|c| c.function_name == context_tools::RECALL)
            });
            let steps = messages
                .iter()
                .filter(|m| m.role == crate::conversation::models::Role::Assistant)
                .count();
            if steps == 0 {
                return call_reply("read_file", json!({"path": "big.txt"}));
            }
            if !recalled {
                if let Some(at) = all.find("handle=ctx_") {
                    let handle: String = all[at + 7..]
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    return call_reply(context_tools::RECALL, json!({"handle": handle}));
                }
            }
            if steps < 30 {
                return call_reply("list_dir", json!({}));
            }
            crate::conversation::NormalizedResponse::text("done")
        }));
        let dir = std::env::temp_dir().join(crate::context::new_id("agent-recall"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("big.txt"), "some file content here\n".repeat(150)).unwrap();
        let ledger = crate::context::MemoryLedgerStore::default();
        let queue = crate::request_queue::RequestQueue::default();
        let mut profile = crate::settings::ProviderProfile::with_id("p");
        profile.model.context_window = Some(32_768);
        profile.model.max_output_tokens = Some(256);
        profile.model.thinking_enabled = false;
        let registry =
            crate::tools::builtin_registry(crate::tools::command::Shell::platform_default());
        let workspace = Workspace::new(&dir).unwrap();
        let conversation = ledger.create_conversation("c").unwrap();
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
            policy: &ReadOnlyPolicy,
            workspace: &workspace,
        };
        let settings = crate::context::truncation::TruncationSettings {
            recency_steps: 1,
            stale_steps: 2,
            stale_min_tokens: 100,
            reduce_min_tokens: 300,
            recall_hold_steps: 5,
        };
        let config = RunConfig {
            review_every: None,
            finish: Default::default(),
            conversation_id: &conversation.id,
            system_prompt: None,
            prompt: "do it",
            limits: RunLimits {
                max_steps: 40,
                max_total_tokens: 10_000_000,
                max_wall_clock: Duration::from_secs(60),
                tool_timeout: Duration::from_secs(10),
            },
            seed: None,
            policy: crate::context::policy::ContextPolicy {
                truncation: Some(settings),
                context_tools: true,
                ..crate::context::policy::ContextPolicy::none()
            },
        };
        // The step at which each item was first truncated.
        let mut truncated_at: std::collections::HashMap<String, u32> = Default::default();
        let report = run_loop(&deps, &config, &CancellationHandle::new(), &mut |e| {
            if let AgentEvent::Step {
                step,
                event: crate::context::pipeline::TurnEvent::ContextOperations(ops),
            } = e
            {
                for op in ops.iter().filter(|o| o.kind == OperationKind::Truncate) {
                    for id in &op.item_ids {
                        truncated_at.entry(id.clone()).or_insert(step);
                    }
                }
            }
        });
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(report.stop, StopReason::Completed, "{:?}", report.stop);
        assert_eq!(report.recalls, 1);
        let items = ledger.items(&conversation.id).unwrap();
        let ops = ledger.operations(&conversation.id).unwrap();
        let recall_result = items
            .iter()
            .find(|i| {
                i.kind == ItemKind::ToolResult
                    && i.refs.get(1).map(String::as_str) == Some(context_tools::RECALL)
            })
            .expect("a recall result");
        assert!(recall_result
            .content
            .starts_with("recalled tool result ctx_"));
        // The recall's call is in step `recall_step`; its result is held
        // through step recall_step + 5, then the doubled stale threshold
        // (2 x 2) applies.
        let mut runs: Vec<&str> = Vec::new();
        for it in &items {
            if !runs.contains(&it.run_id.as_str()) {
                runs.push(it.run_id.as_str());
            }
        }
        let recall_call = items
            .iter()
            .find(|i| i.kind == ItemKind::ToolCall && i.content.contains(context_tools::RECALL))
            .unwrap();
        let recall_step = runs.iter().position(|r| *r == recall_call.run_id).unwrap() as u32;
        if let Some(at) = truncated_at.get(&recall_result.id) {
            assert!(
                *at > recall_step + 5,
                "truncated at step {at} during the hold (recall at {recall_step})"
            );
        }
        let truncations_of_recall = ops
            .iter()
            .filter(|o| o.kind == OperationKind::Truncate && o.item_ids.contains(&recall_result.id))
            .count();
        assert!(truncations_of_recall <= 1, "no oscillation");
        let v = view::compute(&items, &ops);
        let _ = view::to_messages(&view::sent_items(&v));
    }

    #[test]
    fn context_tools_are_offered_only_when_enabled() {
        let (report, _, _) = run_replies(&["done"]);
        assert_eq!(report.recalls, 0);
        let defs = context_tools::tool_definitions();
        assert_eq!(defs.len(), 2);
    }
}
