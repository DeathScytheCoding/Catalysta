//! One chat turn through the request pipeline (`ARCH-7`, `CX-8`).
//!
//! [`run_turn`] is the only path from a user message to a model request:
//!
//! 1. wait for the turn's own queue entry to reach the in-flight slot;
//! 2. compute the budget, then the view of the ledger plus the new message;
//! 3. **preflight guard:** if `estimate > InputBudget`, stop. Nothing is sent and
//!    nothing is appended, so the conversation stays usable;
//! 4. append the user message and send the request with `max_tokens = R` and a
//!    request for streamed usage;
//! 5. append the reply, its reasoning, and the usage report; once the
//!    model answers without a tool call, drop the turn's reasoning from later
//!    views (`PR-7`, see [`super::reasoning`]); fold the usage into calibration (`PR-10`) and
//!    warn about missing usage or suspected truncation (`PR-11`).
//!
//! The escalation ladder (truncation, folding, compaction) has no rungs until
//! Sprints 6–7, so a guard failure aborts the turn with an actionable error.

use std::collections::HashSet;

use serde::Serialize;

use super::budget::{self, Budget, BudgetError};
use super::calibration::{Calibration, CalibrationStore, UsageObservation};
use super::compaction::{self, CompactionSettings};
use super::folding::{self, FoldSettings};
use super::policy::{SlidingWindowSettings, SLIDING_WINDOW_DECIDER};
use super::pressure::{self, LadderSettings, Level};
use super::reasoning;
use super::segmentation::{self, SegmentationSettings};
use super::store::{next_turn, LedgerStore};
use super::todo;
use super::truncation::{self, TruncationSettings};
use super::view;
use super::{estimate, new_id, ContextOperation, ItemKind, LedgerItem, NewItem, OperationKind};
use crate::conversation::{Message, NormalizedResponse};
use crate::provider::errors::ProviderError;
use crate::provider::traits::{ChatOptions, Provider};
use crate::request_queue::{CancellationHandle, QueueEntryId, RequestQueue};
use crate::settings::ProviderProfile;

/// Who decided the reasoning drop, as recorded on the operation.
pub const REASONING_DROP_DECIDER: &str = super::reasoning::DECIDER;

/// Per-step request options that are not part of the profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepOptions<'a> {
    /// A hint for the model, recorded after the step's tool results
    /// ([`ItemKind::Note`]).
    pub note: Option<&'a str>,
    /// Show the saved todo list with the request ([`super::todo::attach`]).
    pub todo_list: bool,
    /// A line to stand below that list.
    pub todo_hint: Option<&'a str>,
    /// What the last check of the goal left open, shown below the list, or in
    /// its place when there is none. Like the list it is never an item.
    pub open_findings: Option<&'a str>,
    /// Tool definitions offered to the model (the OpenAI `tools` array). They
    /// count toward the guard's estimate.
    pub tools: &'a [serde_json::Value],
    /// A sampling seed to send (K-024); dropped once the server rejects it.
    pub seed: Option<u64>,
    /// Tier-1 truncation applied after the step's reply (`CX-5`), or `None`
    /// for none (EXP-1 Arms R, A, D).
    pub truncation: Option<&'a TruncationSettings>,
    /// Items a recall protects from truncation (`CX-5c`).
    pub held: Option<&'a HashSet<String>>,
    /// The pressure ladder (`CX-6`): with `truncation`, the step-end batch
    /// uses the current level's settings, and levels 1–2 run before the guard
    /// refuses. `None` for no ladder (EXP-1 Arms R, A, D).
    pub ladder: Option<&'a LadderSettings>,
    /// Last-resort compaction (`CX-7`) when the request is still over the
    /// level-3 threshold or the guard would refuse; `None` for none (EXP-1
    /// Arms R and D).
    pub compaction: Option<&'a CompactionSettings>,
    /// The experiment-only sliding window (EXP-1 Arm D); see
    /// [`super::policy::SlidingWindowSettings`].
    pub sliding_window: Option<&'a SlidingWindowSettings>,
    /// Harness segmentation (`CX-3`): branch operations in the step-end
    /// batch. `None` for none (every arm but C, and the chat until the gate,
    /// D-064(6)).
    pub segmentation: Option<&'a SegmentationSettings>,
    /// Folding of closed branches (`CX-4`) after the step-end batch; `None`
    /// for none. Used with `segmentation`.
    pub folding: Option<&'a FoldSettings>,
}

/// What a turn needs.
pub struct TurnDeps<'a> {
    pub ledger: &'a dyn LedgerStore,
    pub calibration: &'a dyn CalibrationStore,
    pub queue: &'a RequestQueue,
    pub provider: &'a dyn Provider,
    pub profile: &'a ProviderProfile,
}

/// What a step adds to the conversation before its request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepInput<'a> {
    /// A user message: starts a new turn.
    User(&'a str),
    /// The results of the previous reply's tool calls: continues the turn.
    ToolResults(Vec<NewToolResult>),
}

/// One tool result to record (the agent loop, PB-024).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewToolResult {
    /// The id of the call it answers.
    pub call_id: String,
    pub tool: String,
    /// The text the model sees.
    pub text: String,
}

/// Progress reported while a turn runs.
#[derive(Clone, Debug)]
pub enum TurnEvent {
    /// The guard passed and the user message was recorded.
    Started {
        user_item: LedgerItem,
        estimate: u32,
        budget: Budget,
    },
    /// The guard passed and the tool results were recorded.
    ToolResultsRecorded {
        items: Vec<LedgerItem>,
        estimate: u32,
        budget: Budget,
    },
    /// A streamed snapshot of the reply.
    Delta(NormalizedResponse),
    /// Something the user should know about the endpoint.
    Warning(TurnWarning),
    /// Context operations recorded after the reply (Tier-1 truncation).
    ContextOperations(Vec<ContextOperation>),
    /// The view was compacted before the request (`CX-7`): a notable event.
    Compacted {
        summary: LedgerItem,
        report: CompactionReport,
    },
    /// A closed branch was folded after the reply (`CX-4`).
    Folded {
        summary: LedgerItem,
        report: FoldReport,
    },
}

/// A non-fatal finding about the endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TurnWarning {
    /// The response carried no usage; the guard uses the uncalibrated estimate.
    NoUsage,
    /// The endpoint rejected `stream_options`; usage is no longer requested.
    UsageOptionRejected,
    /// The endpoint rejected `reasoning_effort`; it is no longer sent.
    ReasoningOptionRejected,
    /// The endpoint rejected the thinking switch; it is no longer sent.
    ThinkingOptionRejected,
    /// Reported prompt tokens are far below the estimate (`PR-11`).
    SuspectedTruncation { reported: u32, estimated: u32 },
    /// The server rejected a request the guard had passed as too long; the
    /// view was shrunk and the request sent once more (`CX-8`, K-020).
    ServerOverflowRetried { limit: Option<u32> },
}

impl TurnWarning {
    /// A sentence for the user.
    pub fn message(&self) -> String {
        match self {
            TurnWarning::NoUsage => "The model server did not report token usage, so Catalysta \
                cannot calibrate its estimates and is relying on its safety margin."
                .to_string(),
            TurnWarning::ReasoningOptionRejected => "The model server does not accept a \
                reasoning level, so Catalysta stopped sending it. The setting still keeps room \
                free in the context window for the model's thinking."
                .to_string(),
            TurnWarning::ThinkingOptionRejected => "The model server does not accept the \
                thinking switch, so Catalysta stopped sending it and the model may still think. \
                Its thinking is still kept out of later requests."
                .to_string(),
            TurnWarning::UsageOptionRejected => "The model server rejected the request for \
                streamed usage; Catalysta will stop asking for it."
                .to_string(),
            TurnWarning::SuspectedTruncation {
                reported,
                estimated,
            } => format!(
                "The server counted {reported} prompt tokens where about {estimated} were sent. It \
                 may be truncating or shifting the context; check its context-length setting \
                 (for example LM Studio's context length or llama.cpp's --ctx-size) and disable \
                 context shifting."
            ),
            TurnWarning::ServerOverflowRetried { limit } => match limit {
                Some(limit) => format!(
                    "The model server rejected a request as longer than its {limit}-token context, \
                     although Catalysta estimated it would fit. Catalysta shrank the context and \
                     sent it again. Check that the profile's context window matches the server."
                ),
                None => "The model server rejected a request as too long, although Catalysta \
                    estimated it would fit. Catalysta shrank the context and sent it again."
                    .to_string(),
            },
        }
    }
}

/// The guard refused a request (`CX-8`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardRefusal {
    pub estimate: u32,
    pub input_budget: u32,
    pub window: u32,
    pub reserve: u32,
    /// The safety margin `M`, in percent.
    pub margin_percent: u32,
}

impl std::fmt::Display for GuardRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Not sent: this request needs about {} tokens, but the input budget is {} \
             ({}-token window, {} reserved for the reply, {}% safety margin). Start a new \
             conversation, send a shorter message, or lower the reply reserve. Automatic \
             shrinking of long conversations arrives in a later sprint.",
            self.estimate, self.input_budget, self.window, self.reserve, self.margin_percent
        )
    }
}

/// Why a turn did not complete.
#[derive(Clone, Debug, PartialEq)]
pub enum TurnError {
    /// Cancelled while waiting or streaming.
    Cancelled,
    /// No budget could be computed for the profile.
    Budget(BudgetError),
    /// The provider profile could not be loaded when the turn reached the
    /// front of the queue (deleted or made unusable while queued). Nothing was
    /// sent or recorded.
    Profile(String),
    /// The guard refused the request; nothing was sent.
    Guard(GuardRefusal),
    /// The provider failed.
    Provider(ProviderError),
    /// The ledger or calibration store failed.
    Storage(String),
}

impl std::fmt::Display for TurnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TurnError::Cancelled => write!(f, "cancelled"),
            TurnError::Budget(e) => write!(f, "{e}"),
            TurnError::Profile(e) => write!(f, "{e}"),
            TurnError::Guard(e) => write!(f, "{e}"),
            TurnError::Provider(ProviderError::ContextOverflow(message)) => write!(
                f,
                "The model server rejected the request as longer than its context window, \
                 although Catalysta's estimate fitted. Your message is kept in this \
                 conversation, so sending again here will fail the same way: start a new \
                 conversation. Automatic shrinking of long conversations arrives in a later \
                 sprint. The server said: {message}"
            ),
            TurnError::Provider(e) => write!(f, "{e}"),
            TurnError::Storage(e) => write!(f, "storage error: {e}"),
        }
    }
}

impl std::error::Error for TurnError {}

fn storage(e: anyhow::Error) -> TurnError {
    TurnError::Storage(e.to_string())
}

/// A finished turn.
#[derive(Clone, Debug)]
pub struct TurnOutcome {
    pub response: NormalizedResponse,
    /// Items appended by the turn, in order (the input items first).
    pub items: Vec<LedgerItem>,
    /// The conversation's context usage after the turn.
    pub usage: ContextUsage,
    /// The compaction this step ran before its request, if any (`CX-7`).
    pub compaction: Option<CompactionReport>,
    /// The folds this step tried after its reply (`CX-4`), committed or not.
    pub folds: Vec<FoldReport>,
}

/// What a fold attempt did (EXP-1 M6 and M3; first-pass validity for
/// AC-EX-6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoldReport {
    pub branch_id: String,
    /// Items replaced by the summary (0 when not committed).
    pub replaced: usize,
    /// The branch's members as originals, and as the view showed them.
    pub original_tokens: u32,
    pub view_tokens: u32,
    /// The summary item's raw token estimate.
    pub summary_tokens: u32,
    /// Summarizer requests: chunks (1 unless the branch was too large for
    /// one request) and attempts in all.
    pub chunks: u32,
    pub attempts: u32,
    /// Whether every chunk's first reply passed validation within its cap.
    pub first_pass_valid: bool,
    /// Replies slightly over the cap that were trimmed instead of asked for
    /// again (K-040); such a fold is not `first_pass_valid`.
    pub trimmed: u32,
    /// Whether the deterministic digest was used for any chunk.
    pub fallback: bool,
    /// Whether the fold was worthwhile and committed.
    pub committed: bool,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    /// Whether the server rejected a summarizer request as too long.
    pub summarizer_overflow: bool,
    /// The time the fold took, its requests included, in milliseconds.
    pub millis: u64,
}

/// What a compaction did (EXP-1 M5 and M3; first-pass validity for AC-EX-6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionReport {
    /// Items replaced by the summary.
    pub replaced: usize,
    /// Whether the deterministic fallback digest was used.
    pub fallback: bool,
    /// Summarizer requests made (0 when the transcript could not fit).
    pub attempts: u32,
    /// Whether the first summarizer reply passed validation within its cap.
    pub first_pass_valid: bool,
    /// Whether the reply used was slightly over the cap and trimmed (K-040).
    pub trimmed: bool,
    /// Tokens the summarizer requests used.
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    /// The summary item's raw token estimate.
    pub summary_tokens: u32,
    /// Whether a summarizer request was rejected as too long by the server
    /// (counted as a server overflow, AC-CX-1).
    pub summarizer_overflow: bool,
    /// The time the compaction took, its requests included, in milliseconds.
    pub millis: u64,
}

/// How full a conversation's context is, for the context meter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextUsage {
    /// Calibrated estimate of the current view as a request.
    pub estimate: u32,
    /// The input budget, if the profile has a window.
    pub input_budget: Option<u32>,
    /// The context window, if known.
    pub window: Option<u32>,
}

/// The key calibration is stored under: the profile *and* the endpoint and
/// model it points at. A factor learned for one model's tokenizer must not be
/// applied to another, so editing a profile's base URL or model id starts a
/// fresh calibration (with the pre-calibration allowance) instead of reusing a
/// stale factor or `stream_options` rejection.
pub fn calibration_key(profile: &ProviderProfile) -> String {
    format!(
        "{}\u{1f}{}\u{1f}{}",
        profile.id,
        profile.base_url.trim().trim_end_matches('/'),
        profile.model.model_id.trim()
    )
}

/// What a profile's thinking settings mean for a request (D-035, D-036).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThinkingPlan {
    /// The level whose allowance is reserved, or `None` to reserve nothing.
    pub reserve: Option<budget::ReasoningLevel>,
    /// The `reasoning_effort` to send, before any server rejection.
    pub reasoning_effort: Option<&'static str>,
    /// Whether to ask the server not to think, before any server rejection.
    pub disable_thinking: bool,
}

/// Combine the thinking switch, the reasoning level, and the model's
/// capabilities:
///
/// * A model known not to think gets nothing: no reserve, no fields.
/// * Thinking on reserves the level's allowance, or Medium's when the model has
///   no reasoning levels (it still thinks), and sends `reasoning_effort` only
///   when the model has levels.
/// * Thinking off asks the server not to think and reserves nothing.
pub fn thinking_plan(profile: &ProviderProfile) -> ThinkingPlan {
    let caps = &profile.capabilities;
    if caps.can_think == Some(false) {
        return ThinkingPlan {
            reserve: None,
            reasoning_effort: None,
            disable_thinking: false,
        };
    }
    if !profile.model.thinking_enabled {
        return ThinkingPlan {
            reserve: None,
            reasoning_effort: None,
            disable_thinking: true,
        };
    }
    if caps.has_reasoning_levels {
        ThinkingPlan {
            reserve: Some(profile.model.reasoning_level),
            reasoning_effort: Some(profile.model.reasoning_level.effort()),
            disable_thinking: false,
        }
    } else {
        ThinkingPlan {
            reserve: Some(budget::ReasoningLevel::Medium),
            reasoning_effort: None,
            disable_thinking: false,
        }
    }
}

/// The thinking budget to send: the reasoning reserve whenever the model
/// thinks, so the server stops thinking there and the reply keeps its share of
/// `max_tokens` (D-058). `None` when nothing is reserved for thinking.
pub fn thinking_budget(thinking: &ThinkingPlan, budget: &Budget) -> Option<u32> {
    (thinking.reserve.is_some() && budget.reasoning_reserve > 0).then_some(budget.reasoning_reserve)
}

/// The profile's budget.
pub fn profile_budget(profile: &ProviderProfile) -> Result<Budget, BudgetError> {
    budget::compute_with_thinking(
        profile.model.context_window,
        profile.model.max_output_tokens,
        thinking_plan(profile).reserve,
        profile.model.thinking_budget_tokens,
        f64::from(profile.model.safety_margin_percent.min(100)) / 100.0,
    )
}

/// Warnings for a profile's settings, for the settings screen: the budget
/// warnings (`CX-8`), or why no budget can be computed, plus a note when the
/// safety margin (D-032) or the uncalibrated allowance (D-031) is below its
/// default.
pub fn profile_warnings(profile: &ProviderProfile) -> Vec<String> {
    let mut warnings = match profile_budget(profile) {
        Ok(budget) => budget::profile_warnings(&budget, estimate::REQUEST_OVERHEAD),
        Err(e) => vec![e.to_string()],
    };
    let safety = profile.model.safety_margin_percent;
    let safety_default = budget::DEFAULT_SAFETY_MARGIN_PERCENT;
    if safety < safety_default {
        warnings.push(format!(
            "the {safety}% context safety margin is below the default {safety_default}%; token \
             estimates are approximate, so requests may exceed the context window"
        ));
    }
    let margin = profile.model.uncalibrated_margin_percent;
    let default = super::calibration::DEFAULT_UNCALIBRATED_MARGIN_PERCENT;
    if margin < default {
        warnings.push(format!(
            "the {margin}% allowance before calibration is below the default {default}%; until the \
             server reports token usage, requests can exceed the context window if its tokenizer \
             counts more tokens than Catalysta's"
        ));
    }
    warnings
}

/// The calibrated estimate of the conversation's current view.
pub fn context_usage(
    ledger: &dyn LedgerStore,
    calibration: &dyn CalibrationStore,
    profile: &ProviderProfile,
    conversation_id: &str,
) -> anyhow::Result<ContextUsage> {
    let items = ledger.items(conversation_id)?;
    let operations = ledger.operations(conversation_id)?;
    let view = view::compute(&items, &operations);
    let raw = view::raw_estimate(&view::sent_items(&view));
    let calibration = calibration.load_calibration(&calibration_key(profile))?;
    let budget = profile_budget(profile).ok();
    Ok(ContextUsage {
        estimate: calibration.apply(raw, profile.model.uncalibrated_margin_percent),
        input_budget: budget.map(|b| b.input_budget),
        window: budget.map(|b| b.window),
    })
}

/// The guard's check: the calibrated estimate of the current view plus the new
/// message, against the input budget.
pub fn preflight(
    items: &[LedgerItem],
    operations: &[super::ContextOperation],
    new_message_tokens: u32,
    calibration: &Calibration,
    uncalibrated_margin_percent: u32,
    budget: &Budget,
) -> Result<(u32, u32), GuardRefusal> {
    let view = view::compute(items, operations);
    let raw = view::raw_estimate(&view::sent_items(&view)) + new_message_tokens;
    let estimate = calibration.apply(raw, uncalibrated_margin_percent);
    if estimate > budget.input_budget {
        return Err(GuardRefusal {
            estimate,
            input_budget: budget.input_budget,
            window: budget.window,
            reserve: budget.reserve,
            margin_percent: (budget.margin * 100.0).round() as u32,
        });
    }
    Ok((raw, estimate))
}

/// The queue's in-flight slot, held by a turn whose entry reached it. Dropping
/// it releases the slot however the turn ends.
pub struct TurnSlot<'a>(&'a RequestQueue);

impl Drop for TurnSlot<'_> {
    fn drop(&mut self) {
        self.0.end_in_flight();
    }
}

/// Wait until the entry `entry_id` (from enqueuing on `queue`) reaches the
/// in-flight slot. A caller that loads the profile only now, rather than when
/// the message was queued, sends with the settings current when the request
/// actually goes out.
pub fn wait_for_slot<'a>(
    queue: &'a RequestQueue,
    entry_id: QueueEntryId,
    cancel: &CancellationHandle,
) -> Result<TurnSlot<'a>, TurnError> {
    if queue.wait_for_turn(entry_id).is_err() {
        return Err(TurnError::Cancelled);
    }
    let slot = TurnSlot(queue);
    if cancel.is_cancelled() {
        return Err(TurnError::Cancelled);
    }
    Ok(slot)
}

/// Give every tool call in `calls` an id that no earlier call in the
/// conversation (`items`) or in the same reply uses. Some servers leave the id
/// out or number calls from `call_0` in every reply; a tool result is paired
/// with its call by id, so a repeated id could pair a result with the wrong
/// call. Ids the server made unique are kept.
fn unique_call_ids(calls: &mut [crate::conversation::models::ToolCall], items: &[LedgerItem]) {
    let mut seen: std::collections::HashSet<String> = items
        .iter()
        .filter(|item| item.kind == ItemKind::ToolCall)
        .flat_map(|item| item.refs.iter().cloned())
        .collect();
    for call in calls {
        if call.id.trim().is_empty() || seen.contains(&call.id) {
            call.id = new_id("call");
        }
        seen.insert(call.id.clone());
    }
}

/// Run one step of the agent loop: record `input`, offer the tools in
/// `options`, and send. Like [`run_turn`], but for any [`StepInput`].
pub fn run_step(
    deps: &TurnDeps<'_>,
    conversation_id: &str,
    input: StepInput<'_>,
    options: StepOptions<'_>,
    entry_id: QueueEntryId,
    cancel: CancellationHandle,
    on_event: &mut dyn FnMut(TurnEvent),
) -> Result<TurnOutcome, TurnError> {
    let slot = wait_for_slot(deps.queue, entry_id, &cancel)?;
    run_step_in_slot(
        deps,
        slot,
        conversation_id,
        input,
        options,
        cancel,
        on_event,
    )
}

/// The reply to a request made with [`ask_apart`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApartReply {
    pub text: String,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
}

/// Whether [`ask_apart`] would send `messages`: their calibrated estimate is
/// within the input budget.
///
/// # Errors
/// When the budget or the calibration cannot be had.
pub fn fits_apart(deps: &TurnDeps<'_>, messages: &[Message]) -> Result<bool, TurnError> {
    let (estimate, budget) = apart_estimate(deps, messages)?;
    Ok(estimate <= budget.input_budget)
}

fn apart_estimate(deps: &TurnDeps<'_>, messages: &[Message]) -> Result<(u32, Budget), TurnError> {
    let budget = profile_budget(deps.profile).map_err(TurnError::Budget)?;
    let calibration = deps
        .calibration
        .load_calibration(&calibration_key(deps.profile))
        .map_err(storage)?;
    let raw = estimate::request_tokens(messages.iter().map(|m| estimate::item_tokens(&m.content)));
    let margin = deps.profile.model.uncalibrated_margin_percent;
    Ok((calibration.apply(raw, margin), budget))
}

/// Ask the model something apart from the conversation: a request of its own,
/// without tools, that nothing in the working context changes for. It takes
/// its turn in the queue and passes the guard like every other request
/// (`ARCH-7`, `CX-13`), and its usage is recorded under `purpose`.
///
/// # Errors
/// When the request does not fit, is cancelled or fails.
pub fn ask_apart(
    deps: &TurnDeps<'_>,
    conversation_id: &str,
    purpose: &str,
    messages: Vec<Message>,
    cancel: &CancellationHandle,
) -> Result<ApartReply, TurnError> {
    let (estimate, budget) = apart_estimate(deps, &messages)?;
    if estimate > budget.input_budget {
        return Err(TurnError::Provider(ProviderError::ContextOverflow(
            format!(
                "the {purpose} request needs {estimate} tokens and {} are free",
                budget.input_budget
            ),
        )));
    }
    let (entry, _) = deps
        .queue
        .enqueue(crate::request_queue::Priority::Foreground, purpose)
        .map_err(|e| storage(anyhow::anyhow!(e.to_string())))?;
    let _slot = wait_for_slot(deps.queue, entry.id, cancel)?;
    let thinking = thinking_plan(deps.profile);
    let options = ChatOptions {
        max_tokens: Some(budget.reserve),
        include_usage: true,
        reasoning_effort: thinking.reasoning_effort.map(str::to_string),
        disable_thinking: thinking.disable_thinking,
        tools: Vec::new(),
        seed: None,
        reasoning_budget: thinking_budget(&thinking, &budget),
    };
    let reply = deps
        .provider
        .chat_with_options(messages, &options, Some(cancel.clone()), &mut |_| Ok(()))
        .map_err(|e| {
            if cancel.is_cancelled() {
                TurnError::Cancelled
            } else {
                TurnError::Provider(e)
            }
        })?;
    let (prompt_tokens, completion_tokens) = if reply.usage_reported {
        (
            u64::from(reply.usage.prompt_tokens),
            u64::from(reply.usage.completion_tokens),
        )
    } else {
        let written = estimate::text_tokens(&reply.message.content)
            .saturating_add(estimate::text_tokens(&reply.reasoning));
        (u64::from(estimate), u64::from(written))
    };
    // Recorded with the latest step: a run id of its own would count as a step.
    let items = deps.ledger.items(conversation_id).map_err(storage)?;
    let run_id = items
        .last()
        .map_or_else(|| new_id("run"), |i| i.run_id.clone());
    deps.ledger
        .append_item(NewItem::new(
            conversation_id,
            &run_id,
            next_turn(&items).saturating_sub(1).max(1),
            ItemKind::UsageReport,
            serde_json::json!({
                "purpose": purpose,
                "reported": reply.usage_reported,
                "prompt_tokens": prompt_tokens,
                "completion_tokens": completion_tokens,
                "reply": reply.message.content,
            })
            .to_string(),
        ))
        .map_err(storage)?;
    Ok(ApartReply {
        text: reply.message.content,
        prompt_tokens,
        completion_tokens,
    })
}

/// Run one chat turn. See the module documentation for the steps.
///
/// `entry_id` and `cancel` come from enqueuing the turn on `deps.queue`.
pub fn run_turn(
    deps: &TurnDeps<'_>,
    conversation_id: &str,
    text: &str,
    entry_id: QueueEntryId,
    cancel: CancellationHandle,
    on_event: &mut dyn FnMut(TurnEvent),
) -> Result<TurnOutcome, TurnError> {
    let slot = wait_for_slot(deps.queue, entry_id, &cancel)?;
    run_turn_in_slot(deps, slot, conversation_id, text, cancel, on_event)
}

/// Run one chat turn whose queue entry already holds the in-flight slot (from
/// [`wait_for_slot`]). Steps 2–5 of the module documentation.
pub fn run_turn_in_slot(
    deps: &TurnDeps<'_>,
    slot: TurnSlot<'_>,
    conversation_id: &str,
    text: &str,
    cancel: CancellationHandle,
    on_event: &mut dyn FnMut(TurnEvent),
) -> Result<TurnOutcome, TurnError> {
    run_step_in_slot(
        deps,
        slot,
        conversation_id,
        StepInput::User(text),
        StepOptions::default(),
        cancel,
        on_event,
    )
}

/// [`run_turn_in_slot`] with step options, for a conversation that runs a
/// [`super::policy::ContextPolicy`] (the desktop chat, D-046(7)).
pub fn run_turn_in_slot_with(
    deps: &TurnDeps<'_>,
    slot: TurnSlot<'_>,
    conversation_id: &str,
    text: &str,
    options: StepOptions<'_>,
    cancel: CancellationHandle,
    on_event: &mut dyn FnMut(TurnEvent),
) -> Result<TurnOutcome, TurnError> {
    run_step_in_slot(
        deps,
        slot,
        conversation_id,
        StepInput::User(text),
        options,
        cancel,
        on_event,
    )
}

/// Run one step whose queue entry already holds the in-flight slot. The tool
/// definitions count toward the guard's estimate, since the server reads them
/// as part of the prompt.
pub fn run_step_in_slot(
    deps: &TurnDeps<'_>,
    slot: TurnSlot<'_>,
    conversation_id: &str,
    input: StepInput<'_>,
    options: StepOptions<'_>,
    cancel: CancellationHandle,
    on_event: &mut dyn FnMut(TurnEvent),
) -> Result<TurnOutcome, TurnError> {
    let _slot = slot;
    let tools = options.tools;

    let budget = profile_budget(deps.profile).map_err(TurnError::Budget)?;
    let mut calibration = deps
        .calibration
        .load_calibration(&calibration_key(deps.profile))
        .map_err(storage)?;
    let mut items = deps.ledger.items(conversation_id).map_err(storage)?;
    let mut operations = deps.ledger.operations(conversation_id).map_err(storage)?;
    if matches!(input, StepInput::User(_)) {
        // A new message ends a turn that was stopped before it completed.
        if let Some(ended) = reasoning::end_turn(&items, &operations) {
            deps.ledger
                .append_operations(conversation_id, &[ended])
                .map_err(storage)?;
            operations = deps.ledger.operations(conversation_id).map_err(storage)?;
        }
    }
    let none_held = HashSet::new();
    let held = options.held.unwrap_or(&none_held);

    let run_id = new_id("run");
    let (turn, new_items) = match &input {
        StepInput::User(text) => {
            let turn = next_turn(&items);
            let user = NewItem::new(conversation_id, &run_id, turn, ItemKind::UserMessage, *text);
            (turn, vec![user])
        }
        StepInput::ToolResults(results) => {
            let turn = next_turn(&items).saturating_sub(1).max(1);
            let new_items = results
                .iter()
                .map(|result| {
                    let mut item = NewItem::new(
                        conversation_id,
                        &run_id,
                        turn,
                        ItemKind::ToolResult,
                        result.text.clone(),
                    );
                    item.refs = vec![result.call_id.clone(), result.tool.clone()];
                    item
                })
                .collect();
            (turn, new_items)
        }
    };
    let new_items: Vec<NewItem> = new_items
        .into_iter()
        .chain(
            options
                .note
                .map(|note| NewItem::new(conversation_id, &run_id, turn, ItemKind::Note, note)),
        )
        .collect();
    // What every request carries beside the conversation's items: the tool
    // definitions and the saved todo list.
    let todo_block = if options.todo_list {
        let list = todo::block(&deps.ledger.todo_list(conversation_id).map_err(storage)?);
        list.map(|list| match options.todo_hint {
            Some(hint) => format!("{list}\n{hint}"),
            None => list,
        })
    } else {
        None
    };
    let todo_block = match (todo_block, options.open_findings) {
        (Some(list), Some(open)) => Some(format!("{list}\n\n{open}")),
        (list, open) => list.or(open.map(str::to_string)),
    };
    let fixed_tokens = estimate::tools_tokens(tools)
        .saturating_add(todo_block.as_deref().map_or(0, estimate::item_tokens));
    let new_tokens = new_items
        .iter()
        .map(|item| item.token_estimate)
        .fold(fixed_tokens, u32::saturating_add);
    let margin = deps.profile.model.uncalibrated_margin_percent;
    let mut guarded = preflight(
        &items,
        &operations,
        new_tokens,
        &calibration,
        margin,
        &budget,
    );
    let relief = Relief {
        deps,
        conversation_id,
        run_id: &run_id,
        turn,
        options: &options,
        held,
        calibration: calibration.clone(),
        margin,
        cancel: &cancel,
    };
    // The request loop below reloads the items, so only the operations
    // and the guard's result are kept here.
    let (_, relieved_ops, relieved, mut compaction_report, mut folds) = relieve(
        &relief, items, operations, new_tokens, &budget, guarded, false, on_event,
    )?;
    operations = relieved_ops;
    guarded = relieved;
    let (mut raw_estimate, mut estimate) = guarded.map_err(|refusal| {
        tracing::info!(
            estimate = refusal.estimate,
            input_budget = refusal.input_budget,
            "preflight guard refused a request"
        );
        TurnError::Guard(refusal)
    })?;
    let sent_level = options
        .ladder
        .map(|l| l.level(pressure::utilization(estimate, budget.input_budget)));

    let mut appended = Vec::with_capacity(new_items.len());
    for item in new_items {
        appended.push(deps.ledger.append_item(item).map_err(storage)?);
    }
    match input {
        StepInput::User(_) => on_event(TurnEvent::Started {
            user_item: appended[0].clone(),
            estimate,
            budget,
        }),
        StepInput::ToolResults(_) => on_event(TurnEvent::ToolResultsRecorded {
            items: appended.clone(),
            estimate,
            budget,
        }),
    }

    let mut overflow_retried = false;
    // How many ledger items and operations the sent request was built from
    // (both prefixes of the ledger's), recorded in the usage report so the
    // request can be rebuilt exactly afterwards (EXP-1 retention probes).
    let mut sent_from: (usize, usize);
    let mut response = loop {
        items = deps.ledger.items(conversation_id).map_err(storage)?;
        sent_from = (items.len(), operations.len());
        let view = view::compute(&items, &operations);
        let mut messages = view::to_messages(&view::sent_items(&view));
        if let Some(block) = &todo_block {
            todo::attach(&mut messages, block);
        }
        let thinking = thinking_plan(deps.profile);
        let chat_options = ChatOptions {
            max_tokens: Some(budget.reserve),
            include_usage: !calibration.usage_option_rejected,
            reasoning_effort: thinking
                .reasoning_effort
                .filter(|_| !calibration.reasoning_option_rejected)
                .map(str::to_string),
            disable_thinking: thinking.disable_thinking && !calibration.thinking_option_rejected,
            tools: tools.to_vec(),
            seed: options.seed,
            reasoning_budget: thinking_budget(&thinking, &budget),
        };
        let result = deps.provider.chat_with_options(
            messages,
            &chat_options,
            Some(cancel.clone()),
            &mut |delta| {
                on_event(TurnEvent::Delta(delta));
                Ok(())
            },
        );

        if deps.provider.usage_option_rejected() && !calibration.usage_option_rejected {
            calibration.usage_option_rejected = true;
            on_event(TurnEvent::Warning(TurnWarning::UsageOptionRejected));
        }
        if deps.provider.reasoning_option_rejected() && !calibration.reasoning_option_rejected {
            calibration.reasoning_option_rejected = true;
            on_event(TurnEvent::Warning(TurnWarning::ReasoningOptionRejected));
        }
        if deps.provider.thinking_option_rejected() && !calibration.thinking_option_rejected {
            calibration.thinking_option_rejected = true;
            on_event(TurnEvent::Warning(TurnWarning::ThinkingOptionRejected));
        }

        match result {
            Ok(response) => break response,
            Err(ProviderError::ContextOverflow(message))
                if !overflow_retried && !cancel.is_cancelled() =>
            {
                tracing::error!(
                    target: "catalysta::defect",
                    estimate,
                    input_budget = budget.input_budget,
                    "server reported a context overflow after the guard passed: {message}"
                );
                overflow_retried = true;
                let limit = overflow_limit(&message);
                let target = overflow_target(limit, &budget, estimate);
                let operations_now = deps.ledger.operations(conversation_id).map_err(storage)?;
                // The step's input items are already in the ledger; the tool
                // definitions are not, and they are sent again.
                let tools_cost = fixed_tokens;
                let check = preflight(
                    &items,
                    &operations_now,
                    tools_cost,
                    &calibration,
                    margin,
                    &target,
                );
                let (_, relieved_ops, relieved, report, more_folds) = relieve(
                    &relief,
                    items.clone(),
                    operations_now,
                    tools_cost,
                    &target,
                    check,
                    true,
                    on_event,
                )?;
                operations = relieved_ops;
                if report.is_some() {
                    compaction_report = report;
                }
                folds.extend(more_folds);
                // The retry is a new, smaller request: its estimates replace
                // the rejected one's for calibration and the usage record.
                match relieved {
                    Ok((raw, relieved_estimate)) => {
                        raw_estimate = raw;
                        estimate = relieved_estimate;
                    }
                    Err(_) => {
                        tracing::warn!("the view could not be shrunk below the server's limit");
                        return Err(TurnError::Provider(ProviderError::ContextOverflow(message)));
                    }
                }
                on_event(TurnEvent::Warning(TurnWarning::ServerOverflowRetried {
                    limit,
                }));
                continue;
            }
            Err(e) => {
                // Usage-option state may have changed even on failure.
                let _ = deps
                    .calibration
                    .save_calibration(&calibration_key(deps.profile), &calibration);
                if cancel.is_cancelled() {
                    return Err(TurnError::Cancelled);
                }
                if let ProviderError::ContextOverflow(message) = &e {
                    // The guard should make this impossible: record it as a defect.
                    tracing::error!(
                        target: "catalysta::defect",
                        estimate,
                        input_budget = budget.input_budget,
                        "server reported a context overflow after the guard passed: {message}"
                    );
                }
                return Err(TurnError::Provider(e));
            }
        }
    };

    unique_call_ids(&mut response.tool_calls, &items);

    let mut append =
        |kind: ItemKind, content: String, refs: Vec<String>| -> Result<LedgerItem, TurnError> {
            let mut item = NewItem::new(conversation_id, &run_id, turn, kind, content);
            item.refs = refs;
            let item = deps.ledger.append_item(item).map_err(storage)?;
            appended.push(item.clone());
            Ok(item)
        };
    if !response.reasoning.is_empty() {
        append(ItemKind::Reasoning, response.reasoning.clone(), Vec::new())?;
    }
    append(
        ItemKind::AssistantMessage,
        response.message.content.clone(),
        Vec::new(),
    )?;
    if !response.tool_calls.is_empty() {
        append(
            ItemKind::ToolCall,
            serde_json::to_string(&response.tool_calls).map_err(|e| storage(e.into()))?,
            response.tool_calls.iter().map(|c| c.id.clone()).collect(),
        )?;
    }
    let reported = response
        .usage_reported
        .then_some(response.usage.prompt_tokens);
    append(
        ItemKind::UsageReport,
        serde_json::json!({
            "reported": response.usage_reported,
            "prompt_tokens": response.usage.prompt_tokens,
            "completion_tokens": response.usage.completion_tokens,
            "total_tokens": response.usage.total_tokens,
            "raw_estimate": raw_estimate,
            "estimate": estimate,
            "utilization": (pressure::utilization(estimate, budget.input_budget) * 10_000.0).round() / 10_000.0,
            "pressure_level": sent_level.map(Level::number),
            "sent_items": sent_from.0,
            "sent_operations": sent_from.1,
            "todo_list": todo_block,
        })
        .to_string(),
        Vec::new(),
    )?;

    // The turn is complete once the model answers without calling a tool; until
    // then its reasoning stays, within its share of the budget (`PR-7`).
    let complete = response.tool_calls.is_empty() && !response.message.content.trim().is_empty();
    let items_now = deps.ledger.items(conversation_id).map_err(storage)?;
    let record = |batch: Vec<super::NewOperation>| -> Result<(), TurnError> {
        if !batch.is_empty() {
            deps.ledger
                .append_operations(conversation_id, &batch)
                .map_err(storage)?;
        }
        Ok(())
    };
    let operations_now = || deps.ledger.operations(conversation_id).map_err(storage);
    if complete {
        record(
            reasoning::end_turn(&items_now, &operations_now()?)
                .into_iter()
                .collect(),
        )?;
    } else {
        if !response.reasoning.is_empty() {
            record(reasoning::unrepeat(&items_now, &operations_now()?))?;
        }
        record(reasoning::plan(
            &items_now,
            &operations_now()?,
            budget.input_budget,
        ))?;
    }

    if options.truncation.is_some() || options.segmentation.is_some() {
        // One batch at the step's end (`CX-10`): branch operations, then
        // Tier-1 truncation at the current level.
        let items = deps.ledger.items(conversation_id).map_err(storage)?;
        let operations = deps.ledger.operations(conversation_id).map_err(storage)?;
        let mut batch = match options.segmentation {
            Some(settings) => segmentation::plan(&items, &operations, settings),
            None => Vec::new(),
        };
        if let Some(base) = options.truncation {
            let current = view::compute(&items, &operations);
            let settings = match options.ladder {
                Some(ladder) => {
                    let raw = view::raw_estimate(&view::sent_items(&current))
                        .saturating_add(fixed_tokens);
                    let level = ladder.level(pressure::utilization(
                        calibration.apply(raw, margin),
                        budget.input_budget,
                    ));
                    pressure::adjusted(base, level)
                }
                None => *base,
            };
            batch.extend(truncation::plan(&items, &current, &settings, held));
        }
        if !batch.is_empty() {
            let recorded = deps
                .ledger
                .append_operations(conversation_id, &batch)
                .map_err(storage)?;
            on_event(TurnEvent::ContextOperations(recorded));
        }
    }

    if let Some(settings) = options.folding {
        let ctx = CompactionContext {
            deps,
            conversation_id,
            run_id: &run_id,
            turn,
            budget: &budget,
            calibration: &calibration,
            margin,
            new_tokens: 0,
            cancel: &cancel,
            can_recall: offers_recall(tools),
        };
        let items = deps.ledger.items(conversation_id).map_err(storage)?;
        let operations = deps.ledger.operations(conversation_id).map_err(storage)?;
        let current = view::compute(&items, &operations);
        let raw = view::raw_estimate(&view::sent_items(&current)).saturating_add(fixed_tokens);
        let utilization =
            pressure::utilization(calibration.apply(raw, margin), budget.input_budget);
        let level = options.ladder.map_or(0, |l| l.level(utilization).number());
        if settings.should_fold(utilization, level) {
            if level >= 2 && options.segmentation.is_some() {
                close_stale_branches(deps, conversation_id, settings, on_event)?;
            }
            folds.extend(fold_branches(
                &ctx,
                settings,
                folding::min_savings(settings, level),
                on_event,
            )?);
        }
    }

    match calibration.observe(raw_estimate, reported) {
        UsageObservation::Recorded { .. } => {}
        UsageObservation::NoUsage => on_event(TurnEvent::Warning(TurnWarning::NoUsage)),
        UsageObservation::SuspectedTruncation {
            reported,
            estimated,
        } => on_event(TurnEvent::Warning(TurnWarning::SuspectedTruncation {
            reported,
            estimated,
        })),
    }
    deps.calibration
        .save_calibration(&calibration_key(deps.profile), &calibration)
        .map_err(storage)?;

    let usage = context_usage(deps.ledger, deps.calibration, deps.profile, conversation_id)
        .map_err(storage)?;
    Ok(TurnOutcome {
        response,
        items: appended,
        usage,
        compaction: compaction_report,
        folds,
    })
}

/// What the relief steps need from their step.
struct Relief<'a, 'd> {
    deps: &'a TurnDeps<'d>,
    conversation_id: &'a str,
    run_id: &'a str,
    turn: u32,
    options: &'a StepOptions<'a>,
    held: &'a HashSet<String>,
    calibration: Calibration,
    margin: u32,
    cancel: &'a CancellationHandle,
}

/// What relief leaves: items, operations, the guard's result, the
/// compaction report if one ran, and the folds it tried.
type Relieved = (
    Vec<LedgerItem>,
    Vec<ContextOperation>,
    Result<(u32, u32), GuardRefusal>,
    Option<CompactionReport>,
    Vec<FoldReport>,
);

/// Bring a request within `budget` if it is not (`CX-6`, `CX-7`, `CX-8`):
/// levels 1 and 2 of the ladder, then compaction above its threshold or on a
/// refusal. `force` treats the request as over budget (after a server
/// overflow). Returns the items, operations, and guard result afterwards,
/// and the compaction report if one ran.
#[allow(clippy::too_many_arguments)]
fn relieve(
    r: &Relief<'_, '_>,
    items: Vec<LedgerItem>,
    mut operations: Vec<ContextOperation>,
    new_tokens: u32,
    budget: &Budget,
    mut guarded: Result<(u32, u32), GuardRefusal>,
    force: bool,
    on_event: &mut dyn FnMut(TurnEvent),
) -> Result<Relieved, TurnError> {
    let deps = r.deps;
    let mut items = items;
    let mut folds = Vec::new();
    if guarded.is_err() || force {
        if let (Some(base), Some(_)) = (r.options.truncation, r.options.ladder) {
            for level in [Level::L1, Level::L2] {
                let batch = truncation::plan(
                    &items,
                    &view::compute(&items, &operations),
                    &pressure::adjusted(base, level),
                    r.held,
                );
                if !batch.is_empty() {
                    let recorded = deps
                        .ledger
                        .append_operations(r.conversation_id, &batch)
                        .map_err(storage)?;
                    on_event(TurnEvent::ContextOperations(recorded));
                    operations = deps.ledger.operations(r.conversation_id).map_err(storage)?;
                }
                // Folding's actions at this level (`CX-6`), before the guard
                // is asked again: smaller folds at level 1, stale open
                // branches closed and folded at level 2.
                if let (Some(fold), Some(_)) = (r.options.folding, r.options.segmentation) {
                    if level == Level::L2 {
                        close_stale_branches(deps, r.conversation_id, fold, on_event)?;
                    }
                    let ctx = CompactionContext {
                        deps,
                        conversation_id: r.conversation_id,
                        run_id: r.run_id,
                        turn: r.turn,
                        budget,
                        calibration: &r.calibration,
                        margin: r.margin,
                        new_tokens,
                        cancel: r.cancel,
                        can_recall: offers_recall(r.options.tools),
                    };
                    folds.extend(fold_branches(
                        &ctx,
                        fold,
                        folding::min_savings(fold, level.number()),
                        on_event,
                    )?);
                    if r.cancel.is_cancelled() {
                        return Err(TurnError::Cancelled);
                    }
                    items = deps.ledger.items(r.conversation_id).map_err(storage)?;
                    operations = deps.ledger.operations(r.conversation_id).map_err(storage)?;
                }
                guarded = preflight(
                    &items,
                    &operations,
                    new_tokens,
                    &r.calibration,
                    r.margin,
                    budget,
                );
                if guarded.is_ok() {
                    break;
                }
            }
        }
    }
    if let Some(window) = r.options.sliding_window {
        let over = force
            || match &guarded {
                Err(_) => true,
                Ok((_, est)) => {
                    pressure::utilization(*est, budget.input_budget) * 100.0
                        > f64::from(window.trigger_percent)
                }
            };
        if over {
            let current = view::compute(&items, &operations);
            let steps = items
                .iter()
                .map(|i| i.run_id.as_str())
                .collect::<HashSet<_>>()
                .len() as u32;
            // Keep as many recent steps as possible, at least one.
            let mut chosen: Option<Vec<String>> = None;
            for keep in (1..steps).rev() {
                let ids = compaction::select(&items, &current, keep);
                if ids.is_empty() {
                    continue;
                }
                let mut trial = operations.clone();
                trial.push(ContextOperation {
                    id: new_id("op"),
                    seq: operations.last().map_or(1, |o| o.seq + 1),
                    conversation_id: r.conversation_id.to_string(),
                    kind: OperationKind::Drop,
                    item_ids: ids.clone(),
                    reason: String::new(),
                    decided_by: SLIDING_WINDOW_DECIDER.into(),
                    branch_id: None,
                    created_at: 0,
                });
                let fits = matches!(
                    preflight(&items, &trial, new_tokens, &r.calibration, r.margin, budget),
                    Ok((_, est)) if pressure::utilization(est, budget.input_budget) * 100.0
                        <= f64::from(window.target_percent)
                );
                chosen = Some(ids);
                if fits {
                    break;
                }
            }
            if let Some(ids) = chosen {
                let recorded = deps
                    .ledger
                    .append_operations(
                        r.conversation_id,
                        &[super::NewOperation::new(
                            OperationKind::Drop,
                            ids,
                            "sliding window: oldest steps dropped",
                            SLIDING_WINDOW_DECIDER,
                        )],
                    )
                    .map_err(storage)?;
                on_event(TurnEvent::ContextOperations(recorded));
                operations = deps.ledger.operations(r.conversation_id).map_err(storage)?;
                guarded = preflight(
                    &items,
                    &operations,
                    new_tokens,
                    &r.calibration,
                    r.margin,
                    budget,
                );
            }
        }
    }
    let mut report = None;
    if let Some(settings) = r.options.compaction {
        let over = match &guarded {
            Err(_) => true,
            Ok((_, est)) => {
                pressure::utilization(*est, budget.input_budget) * 100.0
                    > f64::from(settings.trigger_percent)
            }
        };
        if over {
            let ctx = CompactionContext {
                deps,
                conversation_id: r.conversation_id,
                run_id: r.run_id,
                turn: r.turn,
                budget,
                calibration: &r.calibration,
                margin: r.margin,
                new_tokens,
                cancel: r.cancel,
                can_recall: offers_recall(r.options.tools),
            };
            if let Some(done) = compact_now(&ctx, &items, &operations, settings, on_event)? {
                items = deps.ledger.items(r.conversation_id).map_err(storage)?;
                operations = deps.ledger.operations(r.conversation_id).map_err(storage)?;
                guarded = preflight(
                    &items,
                    &operations,
                    new_tokens,
                    &r.calibration,
                    r.margin,
                    budget,
                );
                report = Some(done);
            }
        }
    }
    Ok((items, operations, guarded, report, folds))
}

/// The context limit a server's overflow error reports, if it names one
/// (OpenAI, vLLM, and llama.cpp wordings).
pub fn overflow_limit(message: &str) -> Option<u32> {
    let lower = message.to_lowercase();
    let number_after = |marker: &str| -> Option<u32> {
        let at = lower.find(marker)? + marker.len();
        let digits: String = lower[at..]
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        digits.parse().ok().filter(|n| *n > 0)
    };
    number_after("maximum context length is")
        .or_else(|| number_after("context size ("))
        .or_else(|| number_after("n_ctx"))
        .or_else(|| number_after("context window of"))
        .or_else(|| number_after("context length of"))
}

/// The budget to shrink to after a server overflow: the reported limit's
/// budget when known, and never more than 90% of the rejected request's
/// estimate (75% when no limit is known), so the retry always sends less.
pub fn overflow_target(limit: Option<u32>, budget: &Budget, rejected_estimate: u32) -> Budget {
    let mut target = *budget;
    let from_limit = limit.map(|window| {
        let usable = window.saturating_sub(budget.reserve);
        (f64::from(usable) * (1.0 - budget.margin)).floor() as u32
    });
    let ceiling = match from_limit {
        Some(_) => (u64::from(rejected_estimate) * 9 / 10) as u32,
        None => (u64::from(rejected_estimate) * 3 / 4) as u32,
    };
    target.input_budget = from_limit
        .map_or(ceiling, |b| b.min(ceiling))
        .min(budget.input_budget);
    if let Some(window) = limit {
        target.window = target.window.min(window);
    }
    target
}

/// What a compaction needs from its step.
struct CompactionContext<'a, 'd> {
    deps: &'a TurnDeps<'d>,
    conversation_id: &'a str,
    run_id: &'a str,
    turn: u32,
    budget: &'a Budget,
    calibration: &'a Calibration,
    margin: u32,
    new_tokens: u32,
    cancel: &'a CancellationHandle,
    /// Whether the model has `context_recall`, so summaries may point to it.
    can_recall: bool,
}

impl CompactionContext<'_, '_> {
    /// The handle a summary names for the items it replaced, or nothing when
    /// the model could not use it.
    fn handles(&self, ids: &[String]) -> String {
        if self.can_recall {
            folding::handles(ids)
        } else {
            String::new()
        }
    }
}

/// Whether `tools` offers `context_recall`.
fn offers_recall(tools: &[serde_json::Value]) -> bool {
    tools
        .iter()
        .any(|t| t["function"]["name"] == crate::agent::context_tools::RECALL)
}

/// The calibrated estimate of a summarizer request.
fn summarizer_estimate(ctx: &CompactionContext<'_, '_>, messages: &[Message]) -> u32 {
    let raw = estimate::request_tokens(messages.iter().map(|m| estimate::item_tokens(&m.content)));
    ctx.calibration.apply(raw, ctx.margin)
}

/// How many recent steps a compaction keeps whole, and the items it replaces.
/// The most steps that reach `target` beside a summary at its cap, but at
/// least [`compaction::TARGET_KEEP_STEPS`]; when none does, the fewest of
/// those that fit the budget, which leaves the most room. When even those do
/// not fit, the newest step alone (D-060), and the real summary's size
/// decides later. A tail longer than the conversation replaces nothing, so
/// shorter ones are tried.
fn choose_tail(
    ctx: &CompactionContext<'_, '_>,
    items: &[LedgerItem],
    operations: &[ContextOperation],
    current: &[view::ViewItem],
    settings: &CompactionSettings,
    cap: u32,
    target: u32,
) -> (u32, Vec<String>) {
    let most = settings.keep_steps.max(1);
    let mut fitting = None;
    for keep in (compaction::TARGET_KEEP_STEPS.min(most)..=most).rev() {
        let replaced = compaction::select(items, current, keep);
        if replaced.is_empty() {
            continue;
        }
        match trial_estimate(ctx, items, operations, &replaced, "", cap) {
            Some(tokens) if tokens <= target => return (keep, replaced),
            Some(_) => fitting = Some((keep, replaced)),
            None => {}
        }
    }
    fitting.unwrap_or_else(|| (1, compaction::select(items, current, 1)))
}

/// Compact the oldest part of the view (`CX-7`). Returns `None`, with
/// nothing committed, when there is nothing to compact or the result would
/// still not fit: the caller then refuses (or sends, if the request already
/// fit). Summarizer failures fall back to the deterministic digest (`AC-CX-9`).
fn compact_now(
    ctx: &CompactionContext<'_, '_>,
    items: &[LedgerItem],
    operations: &[ContextOperation],
    settings: &CompactionSettings,
    on_event: &mut dyn FnMut(TurnEvent),
) -> Result<Option<CompactionReport>, TurnError> {
    let started = std::time::Instant::now();
    let deps = ctx.deps;
    let current = view::compute(items, operations);
    let cap = (u64::from(ctx.budget.input_budget) * u64::from(settings.summary_cap_percent) / 100)
        .max(64) as u32;
    let target =
        (u64::from(ctx.budget.input_budget) * u64::from(settings.target_percent) / 100) as u32;
    let (keep, replaced) = choose_tail(ctx, items, operations, &current, settings, cap, target);
    if keep < settings.keep_steps {
        tracing::info!(
            kept_steps = keep,
            configured = settings.keep_steps,
            "compaction keeps fewer recent steps to leave room"
        );
    }
    if replaced.is_empty() {
        return Ok(None);
    }
    // The model summarizes only the newly replaced items; absorbed summaries
    // are merged in mechanically afterwards (D-065).
    let fresh = compaction::fresh_items(items, &replaced);
    let modified = compaction::modified_files(items, &fresh);

    // The summarizer request is fresh and minimal, and the guard applies to
    // it too (`CX-13`): shrink each item until the transcript fits.
    let mut messages = compaction::largest_fitting(
        |item_cap| compaction::request(items, &current, &replaced, cap, item_cap),
        |messages| summarizer_estimate(ctx, messages) <= ctx.budget.input_budget,
    );
    let mut report = CompactionReport {
        replaced: replaced.len(),
        fallback: true,
        attempts: 0,
        first_pass_valid: false,
        trimmed: false,
        prompt_tokens: 0,
        completion_tokens: 0,
        summary_tokens: 0,
        summarizer_overflow: false,
        millis: 0,
    };
    let thinking = thinking_plan(deps.profile);
    let options = ChatOptions {
        max_tokens: Some(ctx.budget.reserve),
        include_usage: true,
        reasoning_effort: thinking.reasoning_effort.map(str::to_string),
        disable_thinking: thinking.disable_thinking,
        tools: Vec::new(),
        seed: None,
        reasoning_budget: thinking_budget(&thinking, ctx.budget),
    };
    let mut digest = None;
    // Only summaries to merge: nothing for the model to summarize.
    let attempts = if fresh.is_empty() { 0 } else { 2 };
    for attempt in 0..attempts {
        if summarizer_estimate(ctx, &messages) > ctx.budget.input_budget {
            tracing::warn!(
                "the summarizer request does not fit the budget; using the fallback digest"
            );
            break;
        }
        report.attempts += 1;
        let reply = match deps.provider.chat_with_options(
            messages.clone(),
            &options,
            Some(ctx.cancel.clone()),
            &mut |_| Ok(()),
        ) {
            Ok(reply) => reply,
            Err(e) => {
                if ctx.cancel.is_cancelled() {
                    return Err(TurnError::Cancelled);
                }
                if matches!(e, ProviderError::ContextOverflow(_)) {
                    report.summarizer_overflow = true;
                    tracing::error!(
                        target: "catalysta::defect",
                        "server reported a context overflow for a summarizer request the guard passed: {e}"
                    );
                }
                tracing::warn!("the summarizer request failed ({e}); using the fallback digest");
                break;
            }
        };
        if reply.usage_reported {
            report.prompt_tokens += u64::from(reply.usage.prompt_tokens);
            report.completion_tokens += u64::from(reply.usage.completion_tokens);
        } else {
            report.prompt_tokens += u64::from(summarizer_estimate(ctx, &messages));
            report.completion_tokens += u64::from(estimate::text_tokens(&reply.message.content));
        }
        match compaction::validate(&reply.message.content, &modified, cap) {
            Ok(valid) => {
                report.first_pass_valid = attempt == 0 && !valid.trimmed;
                report.trimmed = valid.trimmed;
                digest = Some(valid.digest);
                break;
            }
            Err(problem) => {
                tracing::info!(
                    "summary failed validation ({problem}); attempt {}",
                    attempt + 1
                );
                messages.push(Message::assistant(reply.message.content.clone()));
                messages.push(Message::user(format!(
                    "That digest is invalid: {problem}. Reply with the corrected JSON object only."
                )));
            }
        }
    }
    report.fallback = digest.is_none() && !fresh.is_empty();
    let digest = compaction::fit(
        compaction::absorb(
            items,
            &replaced,
            digest.unwrap_or_else(|| compaction::fallback(items, &fresh)),
        ),
        cap,
    );
    let handles = ctx.handles(&replaced);
    let build = |digest: &compaction::Digest| {
        let mut summary = NewItem::new(
            ctx.conversation_id,
            ctx.run_id,
            ctx.turn,
            ItemKind::Summary,
            compaction::render(digest, &handles, replaced.len()),
        );
        summary.refs = replaced.clone();
        summary
    };
    let mut summary = build(&digest);
    // Still over the target with the shortest tail: trim the summary, if that
    // is enough to reach it, but never below a third of its cap. The excess is
    // in calibrated tokens and the summary's size in raw ones, so the request
    // is estimated again after each cut.
    let estimate_with = |summary: &NewItem| {
        trial_estimate(
            ctx,
            items,
            operations,
            &replaced,
            &summary.content,
            summary.token_estimate,
        )
    };
    let mut room = estimate::text_tokens(&compaction::render(&digest, "", 0));
    let mut tokens = estimate_with(&summary);
    while let Some(excess) = tokens
        .and_then(|t| t.checked_sub(target))
        .filter(|e| *e > 0)
    {
        if room <= cap / 3 {
            break;
        }
        room = room.saturating_sub(excess).max(cap / 3);
        let trimmed = build(&compaction::fit(digest.clone(), room));
        tokens = estimate_with(&trimmed);
        if tokens.is_some_and(|t| t <= target) {
            summary = trimmed;
        }
    }
    report.millis = started.elapsed().as_millis() as u64;
    report.summary_tokens = summary.token_estimate;
    let operation = super::NewOperation::new(
        OperationKind::Compact,
        replaced.clone(),
        "the request was over budget after levels 0-2",
        compaction::DECIDER,
    );

    // Commit only a compaction that makes the request fit (`CX-7`, `CX-11`).
    let fits = estimate_with(&summary).is_some();

    // The summarizer's usage is recorded whatever happens next (M3).
    if report.attempts > 0 {
        deps.ledger
            .append_item(NewItem::new(
                ctx.conversation_id,
                ctx.run_id,
                ctx.turn,
                ItemKind::UsageReport,
                serde_json::json!({
                    "purpose": "compaction",
                    "reported": true,
                    "prompt_tokens": report.prompt_tokens,
                    "completion_tokens": report.completion_tokens,
                    "fallback": report.fallback,
                    "attempts": report.attempts,
                    "committed": fits,
                })
                .to_string(),
            ))
            .map_err(storage)?;
    }
    if !fits {
        tracing::warn!("compaction would not bring the request within budget; nothing committed");
        return Ok(None);
    }
    let (summary, _) = deps
        .ledger
        .append_compaction(summary, operation)
        .map_err(storage)?;
    on_event(TurnEvent::Compacted {
        summary,
        report: report.clone(),
    });
    Ok(Some(report))
}

/// Ladder level 2's branch action (`CX-6`): close stale open branches so
/// they can be folded.
fn close_stale_branches(
    deps: &TurnDeps<'_>,
    conversation_id: &str,
    settings: &FoldSettings,
    on_event: &mut dyn FnMut(TurnEvent),
) -> Result<(), TurnError> {
    let items = deps.ledger.items(conversation_id).map_err(storage)?;
    let operations = deps.ledger.operations(conversation_id).map_err(storage)?;
    let batch = segmentation::close_stale(&items, &operations, settings.recency_steps);
    if !batch.is_empty() {
        let recorded = deps
            .ledger
            .append_operations(conversation_id, &batch)
            .map_err(storage)?;
        on_event(TurnEvent::ContextOperations(recorded));
    }
    Ok(())
}

/// Fold every candidate branch that saves at least `min_savings` tokens
/// (`CX-4`, `CX-4b`, `CX-4c`), oldest first. Each attempt records a
/// `purpose: fold` usage report naming its branch, so a branch is tried once;
/// each fold commits with its summary in one transaction (`CX-11`). A
/// cancellation stops folding without recording the attempt in progress.
fn fold_branches(
    ctx: &CompactionContext<'_, '_>,
    settings: &FoldSettings,
    min_savings: u32,
    on_event: &mut dyn FnMut(TurnEvent),
) -> Result<Vec<FoldReport>, TurnError> {
    let deps = ctx.deps;
    let mut reports = Vec::new();
    loop {
        let items = deps.ledger.items(ctx.conversation_id).map_err(storage)?;
        let operations = deps
            .ledger
            .operations(ctx.conversation_id)
            .map_err(storage)?;
        let current = view::compute(&items, &operations);
        let Some(candidate) =
            folding::candidates(&items, &operations, &current, settings, min_savings)
                .into_iter()
                .next()
        else {
            return Ok(reports);
        };
        match fold_one(
            ctx,
            settings,
            min_savings,
            &items,
            &current,
            candidate,
            on_event,
        )? {
            Some(report) => reports.push(report),
            None => return Ok(reports),
        }
    }
}

/// Summarize and, if worthwhile, fold one branch. `None` when cancelled.
#[allow(clippy::too_many_arguments)]
fn fold_one(
    ctx: &CompactionContext<'_, '_>,
    settings: &FoldSettings,
    min_savings: u32,
    items: &[LedgerItem],
    current: &[view::ViewItem],
    candidate: folding::Candidate,
    on_event: &mut dyn FnMut(TurnEvent),
) -> Result<Option<FoldReport>, TurnError> {
    let started = std::time::Instant::now();
    let deps = ctx.deps;
    let ids = &candidate.shown;
    let branch = &candidate.branch;
    let cap = folding::cap_tokens(settings, ctx.budget.input_budget, candidate.original_tokens);
    let mut report = FoldReport {
        branch_id: branch.id.clone(),
        replaced: 0,
        original_tokens: candidate.original_tokens,
        view_tokens: candidate.view_tokens,
        summary_tokens: 0,
        chunks: 0,
        attempts: 0,
        first_pass_valid: true,
        trimmed: 0,
        fallback: false,
        committed: false,
        prompt_tokens: 0,
        completion_tokens: 0,
        summarizer_overflow: false,
        millis: 0,
    };

    // The summarizer reads the originals (D-064(4)); a branch that does not
    // fit one request at a 1,500-token item cap is summarized in chunks
    // (`CX-4b`), each chunk's item cap shrinking until it fits.
    const ITEM_CAP: u32 = compaction::ITEM_CAP_TOKENS;
    let fits = |messages: &[Message]| summarizer_estimate(ctx, messages) <= ctx.budget.input_budget;
    let request =
        |chunk: &[String], item_cap| folding::request(items, current, chunk, cap, item_cap);
    let parts = if fits(&request(ids, ITEM_CAP)) {
        vec![ids.clone()]
    } else {
        let room = ctx
            .budget
            .input_budget
            .saturating_sub(summarizer_estimate(ctx, &request(&[], ITEM_CAP)))
            * 3
            / 4;
        folding::chunks(items, current, ids, ITEM_CAP, room)
    };
    report.chunks = parts.len() as u32;

    let thinking = thinking_plan(deps.profile);
    let options = ChatOptions {
        max_tokens: Some(ctx.budget.reserve),
        include_usage: true,
        reasoning_effort: thinking.reasoning_effort.map(str::to_string),
        disable_thinking: thinking.disable_thinking,
        tools: Vec::new(),
        seed: None,
        reasoning_budget: thinking_budget(&thinking, ctx.budget),
    };
    let mut digests = Vec::with_capacity(parts.len());
    for part in &parts {
        let modified = compaction::modified_files(items, part);
        let unresolved = folding::unresolved_failures(items, part);
        let mut messages = compaction::largest_fitting(|item_cap| request(part, item_cap), fits);
        let mut digest = None;
        for attempt in 0..2 {
            if !fits(&messages) {
                tracing::warn!(
                    "a fold summarizer request does not fit the budget; using the fallback"
                );
                break;
            }
            report.attempts += 1;
            let reply = match deps.provider.chat_with_options(
                messages.clone(),
                &options,
                Some(ctx.cancel.clone()),
                &mut |_| Ok(()),
            ) {
                Ok(reply) => reply,
                Err(e) => {
                    if ctx.cancel.is_cancelled() {
                        return Ok(None);
                    }
                    if matches!(e, ProviderError::ContextOverflow(_)) {
                        report.summarizer_overflow = true;
                        tracing::error!(
                            target: "catalysta::defect",
                            "server reported a context overflow for a fold summarizer request the guard passed: {e}"
                        );
                    }
                    tracing::warn!("a fold summarizer request failed ({e}); using the fallback");
                    break;
                }
            };
            if reply.usage_reported {
                report.prompt_tokens += u64::from(reply.usage.prompt_tokens);
                report.completion_tokens += u64::from(reply.usage.completion_tokens);
            } else {
                report.prompt_tokens += u64::from(summarizer_estimate(ctx, &messages));
                report.completion_tokens +=
                    u64::from(estimate::text_tokens(&reply.message.content));
            }
            match folding::validate(&reply.message.content, &modified, &unresolved, cap) {
                Ok(valid) => {
                    if attempt > 0 || valid.trimmed {
                        report.first_pass_valid = false;
                    }
                    report.trimmed += u32::from(valid.trimmed);
                    digest = Some(valid.digest);
                    break;
                }
                Err(problem) => {
                    tracing::info!(
                        "branch summary failed validation ({problem}); attempt {}",
                        attempt + 1
                    );
                    messages.push(Message::assistant(reply.message.content.clone()));
                    messages.push(Message::user(format!(
                        "That summary is invalid: {problem}. Reply with the corrected JSON object only."
                    )));
                }
            }
        }
        if digest.is_none() {
            report.fallback = true;
            report.first_pass_valid = false;
        }
        digests.push(digest.unwrap_or_else(|| folding::fallback(items, part, branch)));
    }
    if report.attempts == 0 {
        report.first_pass_valid = false;
    }
    let mut digest = folding::merge(digests);
    if digest.goal.is_empty() {
        digest.goal = branch.label.clone();
    }
    let digest = folding::fit(digest, cap);
    let outcome = branch.status.outcome().map_or("closed", |o| o.as_str());
    let text = folding::render(
        &digest,
        &branch.label,
        outcome,
        &ctx.handles(ids),
        ids.len(),
    );
    let mut summary = NewItem::new(
        ctx.conversation_id,
        ctx.run_id,
        ctx.turn,
        ItemKind::Summary,
        text,
    );
    summary.refs = ids.clone();
    report.millis = started.elapsed().as_millis() as u64;
    report.summary_tokens = summary.token_estimate;
    // Worthwhile (`CX-4`): enough saved, and small against the original.
    let saved = candidate.view_tokens.saturating_sub(summary.token_estimate);
    let ratio_ok = u64::from(summary.token_estimate) * 100
        <= u64::from(candidate.original_tokens) * u64::from(settings.max_summary_ratio_percent);
    report.committed = saved >= min_savings && ratio_ok;

    // The attempt is recorded whatever happens next: it is M3's count of
    // summarizer tokens and what keeps the branch from being tried again.
    deps.ledger
        .append_item(NewItem::new(
            ctx.conversation_id,
            ctx.run_id,
            ctx.turn,
            ItemKind::UsageReport,
            serde_json::json!({
                "purpose": "fold",
                "branch": branch.id,
                "reported": true,
                "prompt_tokens": report.prompt_tokens,
                "completion_tokens": report.completion_tokens,
                "fallback": report.fallback,
                "attempts": report.attempts,
                "chunks": report.chunks,
                "committed": report.committed,
            })
            .to_string(),
        ))
        .map_err(storage)?;
    if !report.committed {
        tracing::info!(
            branch = %branch.id,
            saved,
            summary_tokens = report.summary_tokens,
            "fold not worthwhile; nothing committed"
        );
        return Ok(Some(report));
    }
    let operation = super::branch::fold(
        branch,
        ids.clone(),
        &format!("branch closed {outcome}; saves about {saved} tokens"),
        folding::DECIDER,
    )
    .map_err(storage)?;
    let (summary, _) = deps
        .ledger
        .append_compaction(summary, operation)
        .map_err(storage)?;
    report.replaced = ids.len();
    on_event(TurnEvent::Folded {
        summary,
        report: report.clone(),
    });
    Ok(Some(report))
}

/// The request's estimate with `replaced` compacted into a summary of
/// `summary_tokens` tokens (`summary_content` only feeds its hash), or `None`
/// when it would not fit the budget.
fn trial_estimate(
    ctx: &CompactionContext<'_, '_>,
    items: &[LedgerItem],
    operations: &[ContextOperation],
    replaced: &[String],
    summary_content: &str,
    summary_tokens: u32,
) -> Option<u32> {
    let mut trial_items = items.to_vec();
    trial_items.push(LedgerItem {
        id: new_id("itm"),
        seq: items.last().map_or(1, |i| i.seq + 1),
        conversation_id: ctx.conversation_id.to_string(),
        run_id: ctx.run_id.to_string(),
        turn: ctx.turn,
        kind: ItemKind::Summary,
        content: summary_content.to_string(),
        token_estimate: summary_tokens,
        provenance: super::Provenance::Untrusted,
        refs: replaced.to_vec(),
        branch_id: None,
        content_hash: super::content_hash(ItemKind::Summary, summary_content),
        created_at: 0,
    });
    let mut trial_ops = operations.to_vec();
    trial_ops.push(ContextOperation {
        id: new_id("op"),
        seq: operations.last().map_or(1, |o| o.seq + 1),
        conversation_id: ctx.conversation_id.to_string(),
        kind: OperationKind::Compact,
        item_ids: replaced.to_vec(),
        reason: String::new(),
        decided_by: compaction::DECIDER.into(),
        branch_id: None,
        created_at: 0,
    });
    preflight(
        &trial_items,
        &trial_ops,
        ctx.new_tokens,
        ctx.calibration,
        ctx.margin,
        ctx.budget,
    )
    .ok()
    .map(|(_, tokens)| tokens)
}

/// Raw token estimate of a message, for callers that check before enqueuing.
pub fn message_tokens(text: &str) -> u32 {
    estimate::item_tokens(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::calibration::Calibration;
    use crate::context::MemoryLedgerStore;
    use crate::conversation::{Message, Usage};
    use crate::provider::capabilities::ModelCapabilities;
    use crate::provider::openai::{ModelInfo, ProviderConnectivity};
    use crate::request_queue::Priority;
    use std::sync::Mutex;

    /// A provider that records what it was sent and answers from a script.
    #[derive(Debug, Default)]
    struct ScriptedProvider {
        sent: Mutex<Vec<(Vec<Message>, ChatOptions)>>,
        reply: String,
        reasoning: String,
        usage: Option<u32>,
        fail: Option<ProviderError>,
        /// Behave like a server that rejects `reasoning_effort` (the real
        /// provider retries without it and reports the rejection).
        reject_reasoning: bool,
        reasoning_rejected: std::sync::atomic::AtomicBool,
        reject_thinking: bool,
        thinking_rejected: std::sync::atomic::AtomicBool,
        /// Tool calls the first reply makes; later replies make none.
        tool_calls: Vec<crate::conversation::models::ToolCall>,
    }

    impl Provider for ScriptedProvider {
        fn id(&self) -> &str {
            "scripted"
        }
        fn display_name(&self) -> &str {
            "Scripted"
        }
        fn check_connectivity(&self) -> ProviderConnectivity {
            ProviderConnectivity::Connected {
                message: String::new(),
            }
        }
        fn discover_models(&self) -> Vec<ModelInfo> {
            Vec::new()
        }
        fn probe_capabilities(&self) -> ModelCapabilities {
            ModelCapabilities::unknown()
        }
        fn reasoning_option_rejected(&self) -> bool {
            self.reasoning_rejected
                .load(std::sync::atomic::Ordering::SeqCst)
        }
        fn thinking_option_rejected(&self) -> bool {
            self.thinking_rejected
                .load(std::sync::atomic::Ordering::SeqCst)
        }
        fn chat(
            &self,
            messages: Vec<Message>,
            cancel: Option<CancellationHandle>,
            on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
        ) -> Result<NormalizedResponse, ProviderError> {
            self.chat_with_options(messages, &ChatOptions::default(), cancel, on_event)
        }
        fn chat_with_options(
            &self,
            messages: Vec<Message>,
            options: &ChatOptions,
            _cancel: Option<CancellationHandle>,
            on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
        ) -> Result<NormalizedResponse, ProviderError> {
            if self.reject_reasoning && options.reasoning_effort.is_some() {
                self.reasoning_rejected
                    .store(true, std::sync::atomic::Ordering::SeqCst);
            }
            if self.reject_thinking && options.disable_thinking {
                self.thinking_rejected
                    .store(true, std::sync::atomic::Ordering::SeqCst);
            }
            self.sent.lock().unwrap().push((messages, options.clone()));
            if let Some(error) = &self.fail {
                return Err(error.clone());
            }
            let mut response = NormalizedResponse::text(self.reply.clone());
            if self.sent.lock().unwrap().len() == 1 {
                response.tool_calls = self.tool_calls.clone();
            }
            response.reasoning = self.reasoning.clone();
            if let Some(prompt) = self.usage {
                response.usage = Usage {
                    prompt_tokens: prompt,
                    completion_tokens: 5,
                    total_tokens: prompt + 5,
                };
                response.usage_reported = true;
            }
            on_event(response.clone())?;
            Ok(response)
        }
    }

    fn profile(window: Option<u32>) -> ProviderProfile {
        let mut profile = ProviderProfile::with_id("p");
        profile.model.context_window = window;
        profile.model.max_output_tokens = Some(256);
        profile.model.thinking_enabled = false;
        profile
    }

    fn send(
        deps: &TurnDeps<'_>,
        conversation: &str,
        text: &str,
    ) -> (Result<TurnOutcome, TurnError>, Vec<TurnEvent>) {
        let (entry, _) = deps.queue.enqueue(Priority::Foreground, "t").unwrap();
        let mut events = Vec::new();
        let result = run_turn(deps, conversation, text, entry.id, entry.cancel, &mut |e| {
            events.push(e)
        });
        (result, events)
    }

    fn step(
        deps: &TurnDeps<'_>,
        conversation: &str,
        input: StepInput<'_>,
        tools: &[serde_json::Value],
    ) -> Result<TurnOutcome, TurnError> {
        let (entry, _) = deps.queue.enqueue(Priority::Foreground, "t").unwrap();
        run_step(
            deps,
            conversation,
            input,
            StepOptions {
                tools,
                ..Default::default()
            },
            entry.id,
            entry.cancel,
            &mut |_| {},
        )
    }

    fn read_call(id: &str) -> crate::conversation::models::ToolCall {
        crate::conversation::models::ToolCall {
            id: id.into(),
            function_name: "read_file".into(),
            arguments: serde_json::json!({"path": "a.rs"}),
        }
    }

    fn a_tool() -> serde_json::Value {
        serde_json::json!({"type": "function", "function": {"name": "read_file", "parameters": {}}})
    }

    /// A conversation whose step 2 read `a.rs` (big) and whose step 3 edited
    /// it, so the read is superseded but inside a 3-step recency window.
    fn superseded_history(ledger: &MemoryLedgerStore) -> String {
        let c = ledger.create_conversation("ladder").unwrap();
        let add = |run: &str, kind: ItemKind, text: &str, refs: &[&str]| {
            let mut item = NewItem::new(&c.id, run, 1, kind, text);
            item.refs = refs.iter().map(|r| r.to_string()).collect();
            ledger.append_item(item).unwrap();
        };
        let call = |id: &str, name: &str| {
            serde_json::to_string(&vec![crate::conversation::models::ToolCall {
                id: id.into(),
                function_name: name.into(),
                arguments: serde_json::json!({"path": "a.rs"}),
            }])
            .unwrap()
        };
        add("r0", ItemKind::System, "be careful", &[]);
        add("r0", ItemKind::UserMessage, "fix a.rs", &[]);
        add("r1", ItemKind::AssistantMessage, "", &[]);
        add("r1", ItemKind::ToolCall, &call("c1", "read_file"), &["c1"]);
        add(
            "r2",
            ItemKind::ToolResult,
            &"fn body() { let x = 1; }\n".repeat(400),
            &["c1", "read_file"],
        );
        add("r2", ItemKind::AssistantMessage, "", &[]);
        add("r2", ItemKind::ToolCall, &call("c2", "edit_file"), &["c2"]);
        add("r3", ItemKind::ToolResult, "ok", &["c2", "edit_file"]);
        add("r3", ItemKind::AssistantMessage, "", &[]);
        add("r3", ItemKind::ToolCall, &call("c3", "list_dir"), &["c3"]);
        c.id
    }

    fn ladder_step(
        deps: &TurnDeps<'_>,
        conversation: &str,
        ladder: Option<&LadderSettings>,
    ) -> (Result<TurnOutcome, TurnError>, Vec<TurnEvent>) {
        let (entry, _) = deps.queue.enqueue(Priority::Foreground, "t").unwrap();
        let settings = TruncationSettings::default();
        let mut events = Vec::new();
        let result = run_step(
            deps,
            conversation,
            StepInput::ToolResults(vec![NewToolResult {
                call_id: "c3".into(),
                tool: "list_dir".into(),
                text: "a.rs".into(),
            }]),
            StepOptions {
                truncation: Some(&settings),
                ladder,
                ..Default::default()
            },
            entry.id,
            entry.cancel,
            &mut |e| events.push(e),
        );
        (result, events)
    }

    /// The smallest window whose budget refuses the full view but admits
    /// the view with the superseded read truncated.
    fn tight_window() -> u32 {
        let ledger = MemoryLedgerStore::default();
        let conv = superseded_history(&ledger);
        let items = ledger.items(&conv).unwrap();
        let read = items
            .iter()
            .find(|i| i.kind == ItemKind::ToolResult)
            .unwrap();
        let truncate = super::super::ContextOperation {
            id: "op".into(),
            seq: 1,
            conversation_id: conv.clone(),
            kind: OperationKind::Truncate,
            item_ids: vec![read.id.clone()],
            reason: "r".into(),
            decided_by: "t".into(),
            branch_id: None,
            created_at: 0,
        };
        let calibration = Calibration::default();
        let new_tokens = estimate::item_tokens("a.rs");
        for window in (1_000..20_000).step_by(50) {
            let budget = profile_budget(&profile(Some(window))).unwrap();
            let full = preflight(&items, &[], new_tokens, &calibration, 0, &budget);
            let cut = preflight(
                &items,
                std::slice::from_ref(&truncate),
                new_tokens,
                &calibration,
                0,
                &budget,
            );
            if full.is_err() && cut.is_ok() {
                return window;
            }
        }
        panic!("no window separates the two views");
    }

    #[test]
    fn levels_one_and_two_run_before_the_guard_refuses() {
        let window = tight_window();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: Some(40),
            ..Default::default()
        };
        let queue = RequestQueue::default();
        let mut profile = profile(Some(window));
        profile.model.uncalibrated_margin_percent = 0;

        // Without the ladder the guard refuses.
        let ledger = MemoryLedgerStore::default();
        let conv = superseded_history(&ledger);
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let (result, _) = ladder_step(&deps, &conv, None);
        assert!(matches!(result, Err(TurnError::Guard(_))), "{result:?}");

        // With it, level 2 shrinks the recency window, the superseded read is
        // truncated, and the request is sent with its stub.
        let ledger = MemoryLedgerStore::default();
        let conv = superseded_history(&ledger);
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let ladder = LadderSettings::default();
        let (result, events) = ladder_step(&deps, &conv, Some(&ladder));
        let outcome = result.expect("relieved before refusing");
        let read = ledger
            .items(&conv)
            .unwrap()
            .into_iter()
            .find(|i| i.kind == ItemKind::ToolResult)
            .unwrap();
        let ops = ledger.operations(&conv).unwrap();
        assert!(ops.iter().any(|o| o.kind == OperationKind::Truncate
            && o.item_ids.contains(&read.id)
            && o.decided_by == truncation::decider::SUPERSEDED));
        assert!(events
            .iter()
            .any(|e| matches!(e, TurnEvent::ContextOperations(_))));
        let sent = provider.sent.lock().unwrap();
        let tool_messages: Vec<&Message> = sent[0]
            .0
            .iter()
            .filter(|m| m.tool_call_id.as_deref() == Some("c1"))
            .collect();
        assert!(
            tool_messages[0]
                .content
                .starts_with("[elided: read_file, a.rs"),
            "{}",
            tool_messages[0].content
        );
        let report: serde_json::Value = serde_json::from_str(
            &outcome
                .items
                .iter()
                .find(|i| i.kind == ItemKind::UsageReport)
                .unwrap()
                .content,
        )
        .unwrap();
        assert!(report["utilization"].as_f64().unwrap() > 0.0);
        assert!(report["pressure_level"].as_u64().is_some());
    }

    #[test]
    fn without_a_ladder_the_usage_report_has_no_level() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: Some(40),
            ..Default::default()
        };
        let profile = profile(Some(8_192));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let (result, _) = send(&deps, &conversation.id, "hi");
        let outcome = result.unwrap();
        let report: serde_json::Value = serde_json::from_str(
            &outcome
                .items
                .iter()
                .find(|i| i.kind == ItemKind::UsageReport)
                .unwrap()
                .content,
        )
        .unwrap();
        assert!(report["pressure_level"].is_null());
        assert!(report["utilization"].as_f64().unwrap() > 0.0);
    }

    /// Plays back replies (or failures) in order and records what it is sent.
    #[derive(Debug, Default)]
    struct Sequence {
        replies: Mutex<Vec<Result<NormalizedResponse, ProviderError>>>,
        sent: Mutex<Vec<Vec<Message>>>,
        /// Answers every compaction request, when set, instead of `replies`.
        digest: Option<String>,
    }

    impl Sequence {
        fn new(replies: Vec<Result<&str, ProviderError>>) -> Self {
            Self {
                replies: Mutex::new(
                    replies
                        .into_iter()
                        .map(|r| {
                            r.map(|text| {
                                let mut response = NormalizedResponse::text(text);
                                response.usage_reported = true;
                                response.usage.prompt_tokens = 100;
                                response.usage.completion_tokens = 20;
                                response
                            })
                        })
                        .collect(),
                ),
                sent: Mutex::new(Vec::new()),
                digest: None,
            }
        }
    }

    impl Provider for Sequence {
        fn id(&self) -> &str {
            "sequence"
        }
        fn display_name(&self) -> &str {
            "Sequence"
        }
        fn check_connectivity(&self) -> crate::provider::openai::ProviderConnectivity {
            crate::provider::openai::ProviderConnectivity::Connected {
                message: String::new(),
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
            messages: Vec<Message>,
            _cancel: Option<CancellationHandle>,
            _on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
        ) -> Result<NormalizedResponse, ProviderError> {
            let summarize = messages[0]
                .content
                .starts_with("You write the handoff notes");
            self.sent.lock().unwrap().push(messages);
            if let (true, Some(digest)) = (summarize, &self.digest) {
                return Ok(NormalizedResponse::text(digest));
            }
            let mut replies = self.replies.lock().unwrap();
            assert!(!replies.is_empty(), "an unexpected request was sent");
            replies.remove(0)
        }
    }

    /// Eight steps; the first four write and read files with big results.
    fn long_history(ledger: &MemoryLedgerStore) -> String {
        let c = ledger.create_conversation("compaction").unwrap();
        let add = |run: &str, kind: ItemKind, text: &str, refs: &[&str]| {
            let mut item = NewItem::new(&c.id, run, 1, kind, text);
            item.refs = refs.iter().map(|r| r.to_string()).collect();
            ledger.append_item(item).unwrap();
        };
        add("r0", ItemKind::System, "be careful", &[]);
        add("r0", ItemKind::UserMessage, "refactor the parser", &[]);
        let big = "fn body() { let x = 1; }\n".repeat(120);
        for step in 1..=8 {
            let run = format!("r{step}");
            let id = format!("c{step}");
            let (name, args) = if step == 2 {
                (
                    "write_file",
                    serde_json::json!({"path": "src/new.rs", "content": "x"}),
                )
            } else {
                (
                    "read_file",
                    serde_json::json!({"path": format!("src/f{step}.rs")}),
                )
            };
            let call = serde_json::to_string(&vec![crate::conversation::models::ToolCall {
                id: id.clone(),
                function_name: name.into(),
                arguments: args,
            }])
            .unwrap();
            add(
                &run,
                ItemKind::AssistantMessage,
                &format!("step {step}"),
                &[],
            );
            add(&run, ItemKind::ToolCall, &call, &[&id]);
            let next = format!("r{}", step + 1);
            let result = if name == "write_file" {
                "wrote src/new.rs".to_string()
            } else {
                big.clone()
            };
            add(&next, ItemKind::ToolResult, &result, &[&id, name]);
        }
        c.id
    }

    /// A window whose budget refuses the whole history but admits it with
    /// the old steps replaced by a summary within the cap.
    fn compaction_window() -> u32 {
        let ledger = MemoryLedgerStore::default();
        let conv = long_history(&ledger);
        let items = ledger.items(&conv).unwrap();
        let ops = ledger.operations(&conv).unwrap();
        let replaced = compaction::select(&items, &view::compute(&items, &ops), 4);
        let new_tokens = estimate::item_tokens("ok");
        let calibration = Calibration::default();
        for window in (1_000..40_000).step_by(100) {
            let budget = profile_budget(&profile(Some(window))).unwrap();
            let cap = budget.input_budget * 15 / 100;
            let mut trial = items.clone();
            let mut summary = trial[0].clone();
            summary.id = "itm_summary".into();
            summary.kind = ItemKind::Summary;
            summary.token_estimate = cap;
            summary.refs = replaced.clone();
            trial.push(summary);
            let compact = super::super::ContextOperation {
                id: "op".into(),
                seq: 1,
                conversation_id: conv.clone(),
                kind: OperationKind::Compact,
                item_ids: replaced.clone(),
                reason: String::new(),
                decided_by: String::new(),
                branch_id: None,
                created_at: 0,
            };
            let full = preflight(&items, &[], new_tokens, &calibration, 0, &budget);
            let cut = preflight(
                &trial,
                std::slice::from_ref(&compact),
                new_tokens,
                &calibration,
                0,
                &budget,
            );
            if full.is_err() && cut.is_ok() {
                return window;
            }
        }
        panic!("no window separates the views");
    }

    fn compaction_step(
        provider: &Sequence,
        window: u32,
        result_text: &str,
    ) -> (
        MemoryLedgerStore,
        String,
        Result<TurnOutcome, TurnError>,
        Vec<TurnEvent>,
    ) {
        let ledger = MemoryLedgerStore::default();
        let conv = long_history(&ledger);
        let queue = RequestQueue::default();
        let mut profile = profile(Some(window));
        profile.model.uncalibrated_margin_percent = 0;
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider,
            profile: &profile,
        };
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        let settings = CompactionSettings::default();
        let mut events = Vec::new();
        let result = run_step(
            &deps,
            &conv,
            StepInput::ToolResults(vec![NewToolResult {
                call_id: "c8".into(),
                tool: "read_file".into(),
                text: result_text.into(),
            }]),
            StepOptions {
                compaction: Some(&settings),
                ..Default::default()
            },
            entry.id,
            entry.cancel,
            &mut |e| events.push(e),
        );
        (ledger, conv, result, events)
    }

    fn valid_digest() -> String {
        serde_json::json!({
            "next_steps": ["refactor the parser"], "decisions": [], "files_read": ["src/f1.rs"],
            "files_modified": ["src/new.rs"], "commands": [], "errors": [],
            "open_issues": [], "facts": [{"fact": "f1 read", "label": "confirmed"}]
        })
        .to_string()
    }

    fn assert_hashes_kept(ledger: &MemoryLedgerStore, conv: &str) {
        for item in ledger.items(conv).unwrap() {
            assert_eq!(
                item.content_hash,
                super::super::content_hash(item.kind, &item.content)
            );
        }
    }

    #[test]
    fn a_valid_summary_is_committed_and_the_request_sent() {
        let window = compaction_window();
        let provider = Sequence::new(vec![Ok(&valid_digest()), Ok("done")]);
        let (ledger, conv, result, events) = compaction_step(&provider, window, "ok");
        let outcome = result.expect("compacted, then sent");
        let report = outcome.compaction.expect("a compaction");
        assert!(!report.fallback && report.first_pass_valid && report.attempts == 1);
        assert_eq!((report.prompt_tokens, report.completion_tokens), (100, 20));
        assert!(events
            .iter()
            .any(|e| matches!(e, TurnEvent::Compacted { .. })));
        let ops = ledger.operations(&conv).unwrap();
        let compact = ops
            .iter()
            .find(|o| o.kind == OperationKind::Compact)
            .unwrap();
        assert_eq!(compact.decided_by, compaction::DECIDER);
        let items = ledger.items(&conv).unwrap();
        let summary = items.iter().find(|i| i.kind == ItemKind::Summary).unwrap();
        assert_eq!(summary.refs, compact.item_ids);
        assert_eq!(summary.provenance, super::super::Provenance::Untrusted);
        assert!(summary.content.contains("Files modified:\n- src/new.rs"));
        // The main request carries the summary as a user message after the
        // pinned prompt, and no pair is split.
        let sent = provider.sent.lock().unwrap();
        assert_eq!(sent.len(), 2);
        let main = &sent[1];
        assert!(
            main[2]
                .content
                .starts_with("[Summary of your own earlier work"),
            "{:?}",
            main[2]
        );
        // This request offers no context tools, so none is named (D-094).
        assert!(!main[2].content.contains("context_recall"), "{:?}", main[2]);
        assert_hashes_kept(&ledger, &conv);
        let usage: Vec<serde_json::Value> = items
            .iter()
            .filter(|i| i.kind == ItemKind::UsageReport)
            .map(|i| serde_json::from_str(&i.content).unwrap())
            .collect();
        assert!(usage
            .iter()
            .any(|u| u["purpose"] == "compaction" && u["committed"] == true));
    }

    /// Seven finished steps: three that read big files (an exploration),
    /// an edit, a passing test run, and two listings. The next step answers
    /// the last listing, so the exploration is closed and outside the
    /// recency window when that step ends. With `stub_reads`, the reads are
    /// truncated in the view while their originals stay large.
    fn fold_history(ledger: &MemoryLedgerStore, stub_reads: bool) -> String {
        let c = ledger.create_conversation("folding").unwrap();
        let add = |run: &str, kind: ItemKind, text: &str, refs: &[&str]| {
            let mut item = NewItem::new(&c.id, run, 1, kind, text);
            item.refs = refs.iter().map(|r| r.to_string()).collect();
            ledger.append_item(item).unwrap()
        };
        add("r0", ItemKind::System, "be careful", &[]);
        add("r0", ItemKind::UserMessage, "fix the parser", &[]);
        let big = "fn parse() { let token = next(); }\n".repeat(150);
        let steps: [(&str, serde_json::Value, String); 7] = [
            (
                "read_file",
                serde_json::json!({"path": "src/a.rs"}),
                big.clone(),
            ),
            (
                "read_file",
                serde_json::json!({"path": "src/b.rs"}),
                big.clone(),
            ),
            (
                "read_file",
                serde_json::json!({"path": "src/c.rs"}),
                big.clone(),
            ),
            (
                "edit_file",
                serde_json::json!({"path": "src/a.rs", "old_text": "x", "new_text": "y"}),
                "edited src/a.rs".into(),
            ),
            (
                "run_command",
                serde_json::json!({"command": "cargo test"}),
                "exit code 0\ntest result: ok".into(),
            ),
            ("list_dir", serde_json::json!({}), "src/".into()),
            ("list_dir", serde_json::json!({}), "src/".into()),
        ];
        let mut reads = Vec::new();
        for (n, (name, args, result)) in steps.iter().enumerate() {
            let step = n + 1;
            let run = format!("r{step}");
            let id = format!("c{step}");
            let call = serde_json::to_string(&vec![crate::conversation::models::ToolCall {
                id: id.clone(),
                function_name: name.to_string(),
                arguments: args.clone(),
            }])
            .unwrap();
            add(
                &run,
                ItemKind::AssistantMessage,
                &format!("step {step}"),
                &[],
            );
            add(&run, ItemKind::ToolCall, &call, &[&id]);
            if step < 7 {
                let r = add(
                    &format!("r{}", step + 1),
                    ItemKind::ToolResult,
                    result,
                    &[&id, name],
                );
                if *name == "read_file" {
                    reads.push(r.id);
                }
            }
        }
        if stub_reads {
            ledger
                .append_operation(&c.id, OperationKind::Truncate, &reads, "test", "test")
                .unwrap();
        }
        c.id
    }

    fn fold_step(
        provider: &Sequence,
        window: u32,
        stub_reads: bool,
        settings: FoldSettings,
    ) -> (
        MemoryLedgerStore,
        String,
        Result<TurnOutcome, TurnError>,
        Vec<TurnEvent>,
    ) {
        let ledger = MemoryLedgerStore::default();
        let conv = fold_history(&ledger, stub_reads);
        let queue = RequestQueue::default();
        let mut profile = profile(Some(window));
        profile.model.uncalibrated_margin_percent = 0;
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider,
            profile: &profile,
        };
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        let segmentation = SegmentationSettings::default();
        let mut events = Vec::new();
        let result = run_step(
            &deps,
            &conv,
            StepInput::ToolResults(vec![NewToolResult {
                call_id: "c7".into(),
                tool: "list_dir".into(),
                text: "src/".into(),
            }]),
            StepOptions {
                segmentation: Some(&segmentation),
                folding: Some(&settings),
                ..Default::default()
            },
            entry.id,
            entry.cancel,
            &mut |e| events.push(e),
        );
        (ledger, conv, result, events)
    }

    fn valid_branch_summary() -> String {
        serde_json::json!({
            "goal": "find the parser", "outcome": "found it in src/a.rs",
            "key_findings": ["parse() lives in src/a.rs"], "decisions": ["edit src/a.rs"],
            "files_read": ["src/a.rs", "src/b.rs", "src/c.rs"], "files_modified": [],
            "commands": [], "errors": [], "open_issues": [],
            "facts": [{"fact": "next() yields tokens", "label": "confirmed"}]
        })
        .to_string()
    }

    fn fold_ops(ledger: &MemoryLedgerStore, conv: &str) -> Vec<ContextOperation> {
        ledger
            .operations(conv)
            .unwrap()
            .into_iter()
            .filter(|o| o.kind == OperationKind::Fold)
            .collect()
    }

    #[test]
    fn a_closed_exploration_is_folded_at_the_step_end() {
        let provider = Sequence::new(vec![Ok("done"), Ok(&valid_branch_summary())]);
        let (ledger, conv, result, events) =
            fold_step(&provider, 32_768, false, FoldSettings::default());
        let outcome = result.expect("the step succeeds");
        assert_eq!(outcome.folds.len(), 1);
        let report = &outcome.folds[0];
        assert!(report.committed && report.first_pass_valid && !report.fallback);
        assert_eq!((report.chunks, report.attempts), (1, 1));
        assert_eq!(
            report.replaced, 9,
            "three steps: assistant, call, result each"
        );
        assert!(report.summary_tokens * 4 <= report.original_tokens);
        assert!(events.iter().any(|e| matches!(e, TurnEvent::Folded { .. })));
        // The summarizer request was fresh and minimal: its prompt and the
        // branch's original items only.
        let sent = provider.sent.lock().unwrap();
        assert_eq!(sent.len(), 2);
        assert!(sent[1][0]
            .content
            .starts_with("You summarize one finished part"));
        assert!(sent[1][0].content.contains("must stay under"));
        assert!(sent[1][1].content.contains("fn parse()"));
        assert!(
            !sent[1][1].content.contains("cargo test"),
            "only the branch"
        );
        drop(sent);
        let folds = fold_ops(&ledger, &conv);
        assert_eq!(folds.len(), 1);
        assert_eq!(folds[0].decided_by, folding::DECIDER);
        let items = ledger.items(&conv).unwrap();
        let ops = ledger.operations(&conv).unwrap();
        let summary = items.iter().find(|i| i.kind == ItemKind::Summary).unwrap();
        assert_eq!(summary.refs, folds[0].item_ids);
        assert!(summary.content.starts_with(
            "[Summary of a finished part of your own work, \"exploration over 3 steps\" (resolved)"
        ));
        assert!(summary
            .content
            .contains("Key findings:\n- parse() lives in src/a.rs"));
        // The next request shows the summary in the branch's place.
        let view = view::compute(&items, &ops);
        let sent = view::sent_items(&view);
        assert!(sent.iter().all(|s| !folds[0].item_ids.contains(&s.id)));
        assert_eq!(sent[2].kind, ItemKind::Summary);
        assert_hashes_kept(&ledger, &conv);
        let branches = super::super::branch::branches(&ops);
        assert!(matches!(
            branches[0].status,
            super::super::branch::Status::Folded(_)
        ));
    }

    #[test]
    fn a_failing_fold_summarizer_falls_back_and_the_step_succeeds() {
        let provider = Sequence::new(vec![Ok("done"), Err(ProviderError::Server("down".into()))]);
        let (ledger, conv, result, _) =
            fold_step(&provider, 32_768, false, FoldSettings::default());
        let report = result.expect("the step succeeds").folds.remove(0);
        assert!(report.fallback && report.committed && !report.first_pass_valid);
        let summary = ledger
            .items(&conv)
            .unwrap()
            .into_iter()
            .find(|i| i.kind == ItemKind::Summary)
            .unwrap();
        assert!(
            summary.content.contains("src/b.rs"),
            "the fallback lists files read"
        );
    }

    #[test]
    fn an_invalid_branch_summary_is_retried_once_then_replaced() {
        let lost_field = valid_branch_summary().replace("\"key_findings\"", "\"findings\"");
        let provider = Sequence::new(vec![Ok("done"), Ok("not json"), Ok(&lost_field)]);
        let (_, _, result, _) = fold_step(&provider, 32_768, false, FoldSettings::default());
        let report = result.expect("sent").folds.remove(0);
        assert!(report.fallback && report.attempts == 2 && !report.first_pass_valid);
        let sent = provider.sent.lock().unwrap();
        assert!(sent[2]
            .last()
            .unwrap()
            .content
            .starts_with("That summary is invalid"));
    }

    #[test]
    fn a_branch_summary_slightly_over_its_cap_is_trimmed_without_a_second_request() {
        // The cap is a share of the branch: find what makes the summary a
        // little too long.
        let mut value: serde_json::Value = serde_json::from_str(&valid_branch_summary()).unwrap();
        value["commands"] = serde_json::json!(vec!["ran the parser tests -> exit code 0"; 40]);
        let summary = value.to_string();
        let trims = |percent| {
            let settings = FoldSettings {
                max_summary_ratio_percent: percent,
                ..FoldSettings::default()
            };
            let provider = Sequence::new(vec![Ok("done"), Ok(&summary), Ok(&summary)]);
            let (ledger, conv, result, _) = fold_step(&provider, 32_768, false, settings);
            let report = result.expect("sent").folds.remove(0);
            let items = ledger.items(&conv).unwrap();
            let text = items.iter().rfind(|i| i.kind == ItemKind::Summary);
            (report, text.map(|i| i.content.clone()).unwrap_or_default())
        };
        let (report, text) = (1..25)
            .rev()
            .map(trims)
            .find(|(report, _)| report.trimmed > 0)
            .expect("a cap the summary is slightly over");
        assert_eq!(report.attempts, 1, "no second request");
        assert!(report.committed && !report.fallback, "{report:?}");
        assert!(!report.first_pass_valid, "AC-EX-6 counts strictly");
        assert!(text.contains("parse() lives in src/a.rs") && text.contains("edit src/a.rs"));
        // Far over the cap, the one retry is still made.
        let (report, _) = trims(1);
        assert_eq!((report.attempts, report.trimmed), (2, 0));
    }

    #[test]
    fn a_fold_that_is_not_worthwhile_commits_nothing_and_is_not_retried() {
        // A 1% ratio cap cannot hold any summary.
        let settings = FoldSettings {
            max_summary_ratio_percent: 1,
            ..FoldSettings::default()
        };
        // Slightly over the cap (at least 64 tokens), the summary is trimmed
        // to fit and is still too large against the original.
        let summary = valid_branch_summary();
        let provider = Sequence::new(vec![Ok("done"), Ok(&summary)]);
        let (ledger, conv, result, events) = fold_step(&provider, 32_768, false, settings);
        let report = result.expect("sent").folds.remove(0);
        assert_eq!((report.attempts, report.trimmed), (1, 1));
        assert!(!report.committed && report.replaced == 0);
        assert!(fold_ops(&ledger, &conv).is_empty());
        assert!(!events.iter().any(|e| matches!(e, TurnEvent::Folded { .. })));
        assert!(ledger
            .items(&conv)
            .unwrap()
            .iter()
            .all(|i| i.kind != ItemKind::Summary));
        // The attempt is recorded, so the branch is not tried again.
        let items = ledger.items(&conv).unwrap();
        let ops = ledger.operations(&conv).unwrap();
        let view = view::compute(&items, &ops);
        assert!(folding::candidates(&items, &ops, &view, &settings, 0).is_empty());
    }

    #[test]
    fn a_branch_too_large_for_one_request_is_summarized_in_chunks() {
        // The view shows the reads as stubs, so the step fits a small
        // window; the summarizer reads the originals, which do not.
        let window = 4_096;
        let summary = valid_branch_summary();
        let provider = Sequence::new(vec![
            Ok("done"),
            Ok(&summary),
            Ok(&summary),
            Ok(&summary),
            Ok(&summary),
        ]);
        let (ledger, conv, result, _) = fold_step(
            &provider,
            window,
            true,
            FoldSettings {
                min_fold_savings: 50,
                ..FoldSettings::default()
            },
        );
        let report = result.expect("sent").folds.remove(0);
        assert!(report.chunks >= 2, "{report:?}");
        assert_eq!(report.attempts, report.chunks);
        let budget = profile_budget(&{
            let mut p = profile(Some(window));
            p.model.uncalibrated_margin_percent = 0;
            p
        })
        .unwrap();
        let sent = provider.sent.lock().unwrap();
        for request in &sent[1..] {
            let raw =
                estimate::request_tokens(request.iter().map(|m| estimate::item_tokens(&m.content)));
            assert!(raw <= budget.input_budget, "every chunk request fits");
            assert!(request[0]
                .content
                .starts_with("You summarize one finished part"));
        }
        // Every read's original went to some chunk.
        let all: String = sent[1..].iter().map(|r| r[1].content.clone()).collect();
        assert_eq!(all.matches("result of read_file").count(), 3);
        drop(sent);
        assert_hashes_kept(&ledger, &conv);
    }

    #[test]
    fn without_folding_nothing_is_folded_or_summarized() {
        let provider = Sequence::new(vec![Ok("done")]);
        let ledger = MemoryLedgerStore::default();
        let conv = fold_history(&ledger, false);
        let queue = RequestQueue::default();
        let profile = profile(Some(32_768));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let outcome = step(
            &deps,
            &conv,
            StepInput::ToolResults(vec![NewToolResult {
                call_id: "c7".into(),
                tool: "list_dir".into(),
                text: "src/".into(),
            }]),
            &[],
        )
        .unwrap();
        assert!(outcome.folds.is_empty());
        assert!(ledger.operations(&conv).unwrap().is_empty());
    }

    /// Like `fold_history`, with `lines` lines per read, the edit on another
    /// file (so rule (b) leaves the reads alone), and with `fail_first` a
    /// failing test run as step 1 that is never fixed (an open H2 branch).
    /// With `presegment` the earlier step ends' branch operations are
    /// recorded, as the pipeline would have.
    fn ladder_history(
        ledger: &MemoryLedgerStore,
        lines: usize,
        fail_first: bool,
        presegment: bool,
    ) -> String {
        let c = ledger.create_conversation("ladder").unwrap();
        let add = |run: &str, kind: ItemKind, text: &str, refs: &[&str]| {
            let mut item = NewItem::new(&c.id, run, 1, kind, text);
            item.refs = refs.iter().map(|r| r.to_string()).collect();
            ledger.append_item(item).unwrap();
        };
        add("r0", ItemKind::System, "be careful", &[]);
        add("r0", ItemKind::UserMessage, "fix the parser", &[]);
        let big = "fn parse() { let token = next(); }\n".repeat(lines);
        let mut steps: Vec<(&str, serde_json::Value, String)> = Vec::new();
        if fail_first {
            steps.push((
                "run_command",
                serde_json::json!({"command": "cargo test"}),
                format!("exit code 101\n{big}"),
            ));
        } else {
            for f in ["src/a.rs", "src/b.rs", "src/c.rs"] {
                steps.push(("read_file", serde_json::json!({ "path": f }), big.clone()));
            }
            steps.push((
                "edit_file",
                serde_json::json!({"path": "src/z.rs", "old_text": "x", "new_text": "y"}),
                "edited src/z.rs".into(),
            ));
        }
        while steps.len() < 7 {
            steps.push(("list_dir", serde_json::json!({}), "src/".into()));
        }
        for (n, (name, args, result)) in steps.iter().enumerate() {
            let step = n + 1;
            let id = format!("c{step}");
            let call = serde_json::to_string(&vec![crate::conversation::models::ToolCall {
                id: id.clone(),
                function_name: name.to_string(),
                arguments: args.clone(),
            }])
            .unwrap();
            add(
                &format!("r{step}"),
                ItemKind::AssistantMessage,
                &format!("step {step}"),
                &[],
            );
            add(&format!("r{step}"), ItemKind::ToolCall, &call, &[&id]);
            if step < 7 {
                add(
                    &format!("r{}", step + 1),
                    ItemKind::ToolResult,
                    result,
                    &[&id, name],
                );
            }
        }
        if presegment {
            let items = ledger.items(&c.id).unwrap();
            let batch = segmentation::plan(&items, &[], &SegmentationSettings::default());
            ledger.append_operations(&c.id, &batch).unwrap();
        }
        c.id
    }

    fn fold_ladder_step(
        provider: &Sequence,
        conv: &str,
        ledger: &MemoryLedgerStore,
        window: u32,
        options: StepOptions<'_>,
    ) -> Result<TurnOutcome, TurnError> {
        let queue = RequestQueue::default();
        let mut profile = profile(Some(window));
        profile.model.uncalibrated_margin_percent = 0;
        let deps = TurnDeps {
            ledger,
            calibration: ledger,
            queue: &queue,
            provider,
            profile: &profile,
        };
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        run_step(
            &deps,
            conv,
            StepInput::ToolResults(vec![NewToolResult {
                call_id: "c7".into(),
                tool: "list_dir".into(),
                text: "src/".into(),
            }]),
            options,
            entry.id,
            entry.cancel,
            &mut |_| {},
        )
    }

    /// A ladder at level 1 from 1% (level 2 out of reach), or at level 2
    /// from 1%.
    fn ladder_at(level: u8) -> LadderSettings {
        LadderSettings {
            level1_percent: 1,
            level2_percent: if level >= 2 { 1 } else { 99 },
            level3_percent: 99,
        }
    }

    #[test]
    fn level_one_folds_a_branch_too_small_for_level_zero() {
        // The exploration shows about 700 tokens: below the 800 eager
        // folding needs, above level 1's 400, and large enough that the
        // summary (whose header names two random `ctx_` handles, so its size
        // varies by a few tokens) stays well inside the 25% ratio.
        let segmentation = SegmentationSettings::default();
        let folding = FoldSettings::default();
        for (ladder, expect_fold) in [(LadderSettings::default(), false), (ladder_at(1), true)] {
            let ledger = MemoryLedgerStore::default();
            let conv = ladder_history(&ledger, 20, false, false);
            let replies = if expect_fold {
                vec![Ok("done"), Ok(valid_branch_summary().leak() as &str)]
            } else {
                vec![Ok("done")]
            };
            let provider = Sequence::new(replies);
            let outcome = fold_ladder_step(
                &provider,
                &conv,
                &ledger,
                32_768,
                StepOptions {
                    ladder: Some(&ladder),
                    segmentation: Some(&segmentation),
                    folding: Some(&folding),
                    ..Default::default()
                },
            )
            .unwrap();
            let committed = outcome.folds.iter().filter(|f| f.committed).count();
            assert_eq!(
                committed,
                usize::from(expect_fold),
                "{ladder:?}: {:?}",
                outcome.folds
            );
            if expect_fold {
                let f = &outcome.folds[0];
                assert!(f.view_tokens >= 400 && f.view_tokens < 800, "{f:?}");
                assert!(
                    f.summary_tokens * 100 <= f.original_tokens * 20,
                    "margin: {f:?}"
                );
            }
        }
    }

    #[test]
    fn level_two_closes_a_stale_open_branch_and_folds_it() {
        let segmentation = SegmentationSettings::default();
        let folding = FoldSettings::default();
        let summary = serde_json::json!({
            "goal": "make the tests pass", "outcome": "not yet",
            "key_findings": [], "decisions": [], "files_read": [], "files_modified": [],
            "commands": ["cargo test -> exit 101"],
            "errors": [{"error": "tests fail", "status": "unresolved"}],
            "open_issues": ["tests still fail"], "facts": []
        })
        .to_string();
        // Level 1 only: the fix cycle stays open and nothing is folded.
        let ledger = MemoryLedgerStore::default();
        let conv = ladder_history(&ledger, 60, true, true);
        let provider = Sequence::new(vec![Ok("done")]);
        let ladder = ladder_at(1);
        let outcome = fold_ladder_step(
            &provider,
            &conv,
            &ledger,
            32_768,
            StepOptions {
                ladder: Some(&ladder),
                segmentation: Some(&segmentation),
                folding: Some(&folding),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(outcome.folds.is_empty());
        // Level 2: closed as superseded, then folded.
        let ledger = MemoryLedgerStore::default();
        let conv = ladder_history(&ledger, 60, true, true);
        let provider = Sequence::new(vec![Ok("done"), Ok(&summary)]);
        let ladder = ladder_at(2);
        let outcome = fold_ladder_step(
            &provider,
            &conv,
            &ledger,
            32_768,
            StepOptions {
                ladder: Some(&ladder),
                segmentation: Some(&segmentation),
                folding: Some(&folding),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            outcome.folds.iter().filter(|f| f.committed).count(),
            1,
            "{:?}",
            outcome.folds
        );
        let ops = ledger.operations(&conv).unwrap();
        assert!(ops.iter().any(|o| o.kind == OperationKind::BranchClose
            && o.decided_by == segmentation::decider::LADDER));
        let branches = super::super::branch::branches(&ops);
        assert_eq!(
            branches[0].status,
            super::super::branch::Status::Folded(super::super::branch::Outcome::Superseded)
        );
    }

    #[test]
    fn a_request_that_fits_after_folding_is_not_compacted() {
        // Truncation is configured to do nothing, so folding alone must
        // bring the request within budget before compaction is considered.
        let truncation = TruncationSettings {
            stale_min_tokens: 1_000_000,
            reduce_min_tokens: 1_000_000,
            ..TruncationSettings::default()
        };
        let ladder = LadderSettings::default();
        let compaction = CompactionSettings::default();
        let segmentation = SegmentationSettings::default();
        let folding = FoldSettings::default();
        let options = || StepOptions {
            truncation: Some(&truncation),
            ladder: Some(&ladder),
            compaction: Some(&compaction),
            segmentation: Some(&segmentation),
            folding: Some(&folding),
            ..Default::default()
        };
        // The largest window the whole view does not fit; a folded view does.
        let probe = MemoryLedgerStore::default();
        let pconv = ladder_history(&probe, 150, false, true);
        let items = probe.items(&pconv).unwrap();
        let ops = probe.operations(&pconv).unwrap();
        let reads: u32 = items
            .iter()
            .filter(|i| i.kind == ItemKind::ToolResult && i.content.contains("fn parse"))
            .map(|i| i.token_estimate)
            .sum();
        let calibration = Calibration::default();
        let new_tokens = estimate::item_tokens("src/");
        let full = match preflight(
            &items,
            &ops,
            new_tokens,
            &calibration,
            0,
            &profile_budget(&profile(Some(1_000_000))).unwrap(),
        ) {
            Ok((_, est)) => est,
            Err(r) => r.estimate,
        };
        let window = (1_024u32..200_000)
            .step_by(64)
            .rev()
            .find(|w| {
                let b = profile_budget(&{
                    let mut p = profile(Some(*w));
                    p.model.uncalibrated_margin_percent = 0;
                    p
                })
                .unwrap();
                b.input_budget < full && b.input_budget > full - reads + 1_000
            })
            .expect("a window between");
        let ledger = MemoryLedgerStore::default();
        let conv = ladder_history(&ledger, 150, false, true);
        let summary = valid_branch_summary();
        // The branch's originals may need more than one summarizer request
        // here; the main request takes whichever reply is left.
        let mut replies: Vec<Result<&str, ProviderError>> = vec![Ok(&summary); 6];
        replies.push(Ok("done"));
        let provider = Sequence::new(replies);
        let outcome = fold_ladder_step(&provider, &conv, &ledger, window, options()).unwrap();
        assert!(outcome.compaction.is_none(), "folding was enough");
        assert!(outcome.folds[0].first_pass_valid);
        assert_eq!(outcome.folds.iter().filter(|f| f.committed).count(), 1);
        assert!(provider.sent.lock().unwrap()[0][0]
            .content
            .starts_with("You summarize one finished part"));
        assert_hashes_kept(&ledger, &conv);
    }

    #[test]
    fn a_compaction_absorbs_an_earlier_summary_without_sending_it_to_the_model() {
        // D-065: the earlier summary is replaced and merged in mechanically;
        // the summarizer sees only the newly replaced items.
        let window = compaction_window();
        let ledger = MemoryLedgerStore::default();
        let conv = long_history(&ledger);
        let items = ledger.items(&conv).unwrap();
        let step1: Vec<String> = items
            .iter()
            .filter(|i| {
                i.run_id == "r1" && i.kind != ItemKind::System && i.kind != ItemKind::UserMessage
            })
            .map(|i| i.id.clone())
            .collect();
        let earlier = compaction::Digest {
            next_steps: vec!["refactor the parser".into()],
            decisions: vec!["keep the lexer separate, because tests mock it".into()],
            files_read: vec!["src/f1.rs".into()],
            ..Default::default()
        };
        let mut summary = NewItem::new(
            &conv,
            "r1",
            1,
            ItemKind::Summary,
            compaction::render(&earlier, "ctx_a", step1.len()),
        );
        summary.refs = step1.clone();
        ledger
            .append_compaction(
                summary,
                super::super::NewOperation::new(
                    OperationKind::Compact,
                    step1,
                    "earlier",
                    compaction::DECIDER,
                ),
            )
            .unwrap();
        let provider = Sequence::new(vec![Ok(&valid_digest()), Ok("done")]);
        let queue = RequestQueue::default();
        let mut profile = profile(Some(window));
        profile.model.uncalibrated_margin_percent = 0;
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        let settings = CompactionSettings::default();
        let outcome = run_step(
            &deps,
            &conv,
            StepInput::ToolResults(vec![NewToolResult {
                call_id: "c8".into(),
                tool: "read_file".into(),
                text: "ok".into(),
            }]),
            StepOptions {
                compaction: Some(&settings),
                ..Default::default()
            },
            entry.id,
            entry.cancel,
            &mut |_| {},
        )
        .expect("compacted, then sent");
        assert!(outcome.compaction.is_some());
        let sent = provider.sent.lock().unwrap();
        assert!(
            !sent[0][1].content.contains("keep the lexer separate"),
            "the model never sees it"
        );
        drop(sent);
        let items = ledger.items(&conv).unwrap();
        let summaries: Vec<_> = items
            .iter()
            .filter(|i| i.kind == ItemKind::Summary)
            .collect();
        assert_eq!(summaries.len(), 2);
        let newest = summaries[1];
        assert!(
            newest.refs.contains(&summaries[0].id),
            "the earlier summary is absorbed"
        );
        assert!(newest
            .content
            .contains("keep the lexer separate, because tests mock it"));
        assert!(newest.content.contains("src/new.rs"));
        let ops = ledger.operations(&conv).unwrap();
        let shown = view::compute(&items, &ops)
            .iter()
            .filter(|v| v.item.kind == ItemKind::Summary && v.state == view::ItemState::Live)
            .count();
        assert_eq!(shown, 1);
        assert_hashes_kept(&ledger, &conv);
    }

    #[test]
    fn a_failing_summarizer_falls_back_and_the_session_continues() {
        let window = compaction_window();
        let provider = Sequence::new(vec![Err(ProviderError::Server("down".into())), Ok("done")]);
        let (ledger, conv, result, _) = compaction_step(&provider, window, "ok");
        let report = result.expect("sent").compaction.unwrap();
        assert!(report.fallback);
        let summary = ledger
            .items(&conv)
            .unwrap()
            .into_iter()
            .find(|i| i.kind == ItemKind::Summary)
            .unwrap();
        assert!(
            summary.content.contains("src/new.rs"),
            "the fallback lists changed files"
        );
    }

    #[test]
    fn the_request_after_a_fallback_names_the_drafts_and_the_file_they_rebuild() {
        // ledgerly r0 (K-041): one file rebuilt from two large drafts, then a
        // compaction whose summarizer fails.
        let ledger = MemoryLedgerStore::default();
        let conv = ledger.create_conversation("rebuild").unwrap().id;
        let add = |run: &str, kind: ItemKind, text: &str, refs: &[&str]| {
            let mut item = NewItem::new(&conv, run, 1, kind, text);
            item.refs = refs.iter().map(|r| r.to_string()).collect();
            ledger.append_item(item).unwrap();
        };
        add("r0", ItemKind::UserMessage, "build ledgerly", &[]);
        let body = "    parser.add_argument('--type', required=True)\n".repeat(300);
        let steps = [
            ("write_file", "_part_a.py"),
            ("write_file", "_part_b.py"),
            ("read_file", "notes_1.md"),
            ("read_file", "notes_2.md"),
            ("read_file", "notes_3.md"),
            ("read_file", "notes_4.md"),
        ];
        for (k, (tool, path)) in steps.into_iter().enumerate() {
            let (run, id) = (format!("r{}", k + 1), format!("c{k}"));
            if k == 0 {
                let text = "Next I join the drafts into ledgerly.py.";
                add(&run, ItemKind::AssistantMessage, text, &[]);
            }
            let content = if tool == "write_file" { &body } else { "" };
            let call = serde_json::to_string(&vec![crate::conversation::models::ToolCall {
                id: id.clone(),
                function_name: tool.into(),
                arguments: serde_json::json!({"path": path, "content": content}),
            }])
            .unwrap();
            add(&run, ItemKind::ToolCall, &call, &[&id]);
            if k + 1 < steps.len() {
                add(&run, ItemKind::ToolResult, "done", &[&id, tool]);
            }
        }
        let mut profile = profile(Some(8_000));
        profile.model.uncalibrated_margin_percent = 0;
        let provider = Sequence::new(vec![Err(ProviderError::Server("down".into())), Ok("done")]);
        let queue = RequestQueue::default();
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        let settings = CompactionSettings::default();
        let outcome = run_step(
            &deps,
            &conv,
            StepInput::ToolResults(vec![NewToolResult {
                call_id: "c5".into(),
                tool: "read_file".into(),
                text: "note".into(),
            }]),
            StepOptions {
                compaction: Some(&settings),
                ..Default::default()
            },
            entry.id,
            entry.cancel,
            &mut |_| {},
        )
        .expect("sent");
        let report = outcome.compaction.unwrap();
        assert!(report.fallback && report.attempts == 1, "{report:?}");
        let sent = provider.sent.lock().unwrap();
        let next: String = sent[1].iter().map(|m| m.content.as_str()).collect();
        for name in ["_part_a.py", "_part_b.py", "ledgerly.py"] {
            assert!(next.contains(name), "{name} is missing:\n{next}");
        }
    }

    #[test]
    fn an_invalid_digest_is_retried_once_then_replaced_by_the_fallback() {
        let window = compaction_window();
        let bad_label = valid_digest().replace("confirmed", "probably");
        let provider = Sequence::new(vec![Ok("not json"), Ok(&bad_label), Ok("done")]);
        let (_, _, result, _) = compaction_step(&provider, window, "ok");
        let report = result.expect("sent").compaction.unwrap();
        assert!(report.fallback && report.attempts == 2 && !report.first_pass_valid);
        let sent = provider.sent.lock().unwrap();
        assert!(sent[1]
            .last()
            .unwrap()
            .content
            .starts_with("That digest is invalid"));
    }

    #[test]
    fn a_second_attempt_can_pass() {
        let window = compaction_window();
        let provider = Sequence::new(vec![Ok("oops"), Ok(&valid_digest()), Ok("done")]);
        let (_, _, result, _) = compaction_step(&provider, window, "ok");
        let report = result.expect("sent").compaction.unwrap();
        assert!(!report.fallback && report.attempts == 2 && !report.first_pass_valid);
    }

    #[test]
    fn a_compaction_that_still_does_not_fit_commits_nothing_and_refuses() {
        let window = compaction_window();
        // New input far larger than the budget: nothing can make it fit.
        let huge = "x ".repeat(60_000);
        let provider = Sequence::new(vec![Ok(&valid_digest())]);
        let (ledger, conv, result, events) = compaction_step(&provider, window, &huge);
        assert!(matches!(result, Err(TurnError::Guard(_))), "{result:?}");
        let ops = ledger.operations(&conv).unwrap();
        assert!(
            ops.iter().all(|o| o.kind != OperationKind::Compact),
            "rolled back"
        );
        assert!(ledger
            .items(&conv)
            .unwrap()
            .iter()
            .all(|i| i.kind != ItemKind::Summary));
        assert!(!events
            .iter()
            .any(|e| matches!(e, TurnEvent::Compacted { .. })));
        // Only the summarizer request went out; the over-limit one never did.
        assert_eq!(provider.sent.lock().unwrap().len(), 1);
        assert_hashes_kept(&ledger, &conv);
    }

    /// A window where the whole history does not fit, keeping the last four
    /// steps next to a summary at its cap does not fit either, but keeping
    /// only the newest step does.
    fn tight_tail_window() -> u32 {
        let ledger = MemoryLedgerStore::default();
        let conv = long_history(&ledger);
        let items = ledger.items(&conv).unwrap();
        let current = view::compute(&items, &[]);
        let new_tokens = estimate::item_tokens("ok");
        let calibration = Calibration::default();
        let trial = |keep: u32, budget: &Budget| {
            let replaced = compaction::select(&items, &current, keep);
            let mut trial = items.clone();
            let mut summary = trial[0].clone();
            summary.id = "itm_summary".into();
            summary.kind = ItemKind::Summary;
            summary.token_estimate = budget.input_budget * 15 / 100;
            summary.refs = replaced.clone();
            trial.push(summary);
            let compact = super::super::ContextOperation {
                id: "op".into(),
                seq: 1,
                conversation_id: conv.clone(),
                kind: OperationKind::Compact,
                item_ids: replaced,
                reason: String::new(),
                decided_by: String::new(),
                branch_id: None,
                created_at: 0,
            };
            preflight(
                &trial,
                std::slice::from_ref(&compact),
                new_tokens,
                &calibration,
                0,
                budget,
            )
            .is_ok()
        };
        for window in (1_000..40_000).step_by(100) {
            let budget = profile_budget(&profile(Some(window))).unwrap();
            let full = preflight(&items, &[], new_tokens, &calibration, 0, &budget).is_ok();
            if !full && !trial(4, &budget) && trial(1, &budget) {
                return window;
            }
        }
        panic!("no window separates a four-step tail from a one-step tail");
    }

    #[test]
    fn a_short_conversation_with_no_step_older_than_the_tail_still_compacts() {
        // Codex review on PR 8: with keep_steps at least the number of steps,
        // the first selection is empty; compaction must still try a shorter
        // tail instead of refusing.
        let window = tight_tail_window();
        let provider = Sequence::new(vec![Ok(&valid_digest()), Ok("done")]);
        let ledger = MemoryLedgerStore::default();
        let conv = long_history(&ledger);
        let queue = RequestQueue::default();
        let mut profile = profile(Some(window));
        profile.model.uncalibrated_margin_percent = 0;
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        // long_history has 8 steps (plus the opening run): keep them all.
        let settings = CompactionSettings {
            keep_steps: 12,
            ..CompactionSettings::default()
        };
        let result = run_step(
            &deps,
            &conv,
            StepInput::ToolResults(vec![NewToolResult {
                call_id: "c8".into(),
                tool: "read_file".into(),
                text: "ok".into(),
            }]),
            StepOptions {
                compaction: Some(&settings),
                ..Default::default()
            },
            entry.id,
            entry.cancel,
            &mut |_| {},
        );
        let outcome = result.expect("compacted with a shorter tail, then sent");
        assert!(outcome.compaction.is_some());
    }

    #[test]
    fn compaction_keeps_fewer_steps_when_the_tail_alone_does_not_fit() {
        // D-060: re-pilot 3's Arm A refused at step 76 because the fixed
        // four-step tail no longer fit beside a summary in a 32k window.
        let window = tight_tail_window();
        let provider = Sequence::new(vec![Ok(&valid_digest()), Ok("done")]);
        let (ledger, conv, result, _) = compaction_step(&provider, window, "ok");
        let outcome = result.expect("compacted with a shorter tail, then sent");
        assert!(outcome.compaction.is_some());
        let items = ledger.items(&conv).unwrap();
        let compact = ledger
            .operations(&conv)
            .unwrap()
            .into_iter()
            .find(|o| o.kind == OperationKind::Compact)
            .unwrap();
        // Step 7's result is older than the newest step, so it was compacted
        // too; a four-step tail would have kept it.
        let step7 = items
            .iter()
            .find(|i| {
                i.kind == ItemKind::ToolResult && i.refs.first().map(String::as_str) == Some("c7")
            })
            .unwrap();
        assert!(compact.item_ids.contains(&step7.id), "{compact:?}");
        assert_hashes_kept(&ledger, &conv);
    }

    /// The steps at which a session of large tool results is compacted, and
    /// the share of the budget the request sent right after each takes: a
    /// prompt of `prompt` tokens, then results of `result` tokens, with
    /// `factor` server tokens to one of ours.
    fn compacted_steps(
        target_percent: u32,
        prompt: u32,
        result: u32,
        factor: f64,
    ) -> (Vec<usize>, Vec<f64>) {
        const STEPS: usize = 16;
        let ledger = MemoryLedgerStore::default();
        let conv = ledger.create_conversation("large steps").unwrap().id;
        let add = |run: &str, kind: ItemKind, text: &str, refs: &[&str]| {
            let mut item = NewItem::new(&conv, run, 1, kind, text);
            item.refs = refs.iter().map(|r| r.to_string()).collect();
            ledger.append_item(item).unwrap();
        };
        let call = |k: usize| {
            serde_json::to_string(&vec![crate::conversation::models::ToolCall {
                id: format!("c{k}"),
                function_name: "read_file".into(),
                arguments: serde_json::json!({"path": format!("src/f{k}.rs")}),
            }])
            .unwrap()
        };
        let line = "fn body() { let x = 1; }\n";
        let text = |tokens: u32| {
            let mut text = line.repeat(tokens as usize / 12);
            while estimate::text_tokens(&text) < tokens {
                text.push_str(&line.repeat(20));
            }
            text
        };
        add("r0", ItemKind::UserMessage, &text(prompt), &[]);
        let result = text(result);
        add("r0", ItemKind::ToolCall, &call(0), &["c0"]);
        // A digest near its cap, as in ledgerly r0.
        let decisions: Vec<String> = (0..280)
            .map(|i| format!("decision {i}: keep module {i} apart from the others"))
            .collect();
        let mut digest: serde_json::Value = serde_json::from_str(&valid_digest()).unwrap();
        digest["decisions"] = serde_json::json!(decisions);
        let mut provider = Sequence::new(vec![Ok("next"); STEPS]);
        provider.digest = Some(digest.to_string());
        // The canned usage would teach the calibration a wrong token count.
        for reply in provider.replies.lock().unwrap().iter_mut().flatten() {
            reply.usage_reported = false;
        }
        let mut profile = profile(Some(32_768));
        profile.model.uncalibrated_margin_percent = 0;
        let budget = profile_budget(&profile).unwrap().input_budget;
        ledger
            .save_calibration(
                &calibration_key(&profile),
                &Calibration {
                    factor,
                    samples: 1,
                    ..Calibration::default()
                },
            )
            .unwrap();
        let settings = CompactionSettings {
            target_percent,
            ..CompactionSettings::default()
        };
        let queue = RequestQueue::default();
        let (mut steps, mut shares) = (Vec::new(), Vec::new());
        for k in 0..STEPS {
            let deps = TurnDeps {
                ledger: &ledger,
                calibration: &ledger,
                queue: &queue,
                provider: &provider,
                profile: &profile,
            };
            let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
            let mut share = 0.0;
            let outcome = run_step(
                &deps,
                &conv,
                StepInput::ToolResults(vec![NewToolResult {
                    call_id: format!("c{k}"),
                    tool: "read_file".into(),
                    text: result.clone(),
                }]),
                StepOptions {
                    compaction: Some(&settings),
                    ..Default::default()
                },
                entry.id,
                entry.cancel,
                &mut |event| {
                    if let TurnEvent::ToolResultsRecorded { estimate, .. } = event {
                        share = f64::from(estimate) / f64::from(budget);
                    }
                },
            )
            .expect("sent");
            if outcome.compaction.is_some() {
                steps.push(k);
                shares.push(share);
            }
            let run = outcome.items.last().unwrap().run_id.clone();
            let id = format!("c{}", k + 1);
            add(&run, ItemKind::ToolCall, &call(k + 1), &[&id]);
        }
        (steps, shares)
    }

    #[test]
    fn a_compaction_leaves_room_for_the_next_steps() {
        let gaps =
            |steps: &[usize]| -> Vec<usize> { steps.windows(2).map(|w| w[1] - w[0]).collect() };
        // Without a target, as before K-041's fix, every step compacts.
        let (before, _) = compacted_steps(100, 6_500, 3_250, 1.0);
        let target = CompactionSettings::default().target_percent;
        let (after, shares) = compacted_steps(target, 6_500, 3_250, 1.0);
        assert!(gaps(&before).iter().all(|g| *g == 1), "{before:?}");
        assert!(after.len() > 2, "{after:?}");
        assert!(gaps(&after).iter().all(|g| *g >= 3), "{after:?}");
        assert!(shares.iter().all(|s| *s <= 0.70), "{shares:?}");
    }

    #[test]
    fn trimming_reaches_the_target_when_the_server_counts_fewer_tokens() {
        // The excess is in the server's tokens, half as many as ours, so the
        // summary has to lose twice that many of ours.
        let target = CompactionSettings::default().target_percent;
        let (steps, shares) = compacted_steps(target, 29_000, 3_500, 0.5);
        assert!(!steps.is_empty());
        assert!(
            shares.iter().all(|s| (0.65..=0.70).contains(s)),
            "trimmed to just under the target: {shares:?}"
        );
    }

    #[test]
    fn nothing_is_compacted_below_the_threshold() {
        let provider = Sequence::new(vec![Ok("done")]);
        let (ledger, conv, result, _) = compaction_step(&provider, 200_000, "ok");
        assert!(result.unwrap().compaction.is_none());
        assert!(ledger
            .operations(&conv)
            .unwrap()
            .iter()
            .all(|o| o.kind != OperationKind::Compact));
    }

    #[test]
    fn overflow_limits_are_read_from_common_server_wordings() {
        assert_eq!(overflow_limit("This model's maximum context length is 8192 tokens. However, you requested 9000 tokens."), Some(8192));
        assert_eq!(overflow_limit("request (9000 tokens) exceeds the available context size (4096 tokens), try increasing it"), Some(4096));
        assert_eq!(
            overflow_limit("prompt is too long: n_ctx = 2048, n_tokens = 3000"),
            Some(2048)
        );
        assert_eq!(
            overflow_limit("exceeds the context window of 32768 tokens"),
            Some(32768)
        );
        assert_eq!(overflow_limit("the prompt is too long"), None);
    }

    #[test]
    fn the_overflow_target_is_always_below_the_rejected_request() {
        let budget = profile_budget(&profile(Some(32_768))).unwrap();
        let no_limit = overflow_target(None, &budget, 20_000);
        assert_eq!(no_limit.input_budget, 15_000);
        let with_limit = overflow_target(Some(16_384), &budget, 20_000);
        let expected = ((16_384 - budget.reserve) as f64 * (1.0 - budget.margin)).floor() as u32;
        assert_eq!(with_limit.input_budget, expected.min(18_000));
        assert_eq!(with_limit.window, 16_384);
        // A limit above the rejected request still shrinks it by 10%.
        let loose = overflow_target(Some(1_000_000), &budget, 10_000);
        assert_eq!(loose.input_budget, 9_000);
    }

    fn overflow_step(
        provider: &Sequence,
        window: u32,
        compaction_on: bool,
    ) -> (
        MemoryLedgerStore,
        String,
        Result<TurnOutcome, TurnError>,
        Vec<TurnEvent>,
    ) {
        overflow_step_with_tools(provider, window, compaction_on, &[])
    }

    fn overflow_step_with_tools(
        provider: &Sequence,
        window: u32,
        compaction_on: bool,
        tools: &[serde_json::Value],
    ) -> (
        MemoryLedgerStore,
        String,
        Result<TurnOutcome, TurnError>,
        Vec<TurnEvent>,
    ) {
        let ledger = MemoryLedgerStore::default();
        let conv = long_history(&ledger);
        let queue = RequestQueue::default();
        let mut profile = profile(Some(window));
        profile.model.uncalibrated_margin_percent = 0;
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider,
            profile: &profile,
        };
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        let settings = CompactionSettings::default();
        let mut events = Vec::new();
        let result = run_step(
            &deps,
            &conv,
            StepInput::ToolResults(vec![NewToolResult {
                call_id: "c8".into(),
                tool: "read_file".into(),
                text: "ok".into(),
            }]),
            StepOptions {
                tools,
                compaction: compaction_on.then_some(&settings),
                ..Default::default()
            },
            entry.id,
            entry.cancel,
            &mut |e| events.push(e),
        );
        (ledger, conv, result, events)
    }

    fn overflow_error(limit: u32) -> ProviderError {
        ProviderError::ContextOverflow(format!(
            "This model's maximum context length is {limit} tokens. However, you requested more."
        ))
    }

    #[test]
    fn a_server_overflow_shrinks_the_view_and_retries_once() {
        // The profile's window is three times the server's real one, so the
        // guard passes; the server's limit forces a compaction on retry.
        let limit = compaction_window();
        let provider = Sequence::new(vec![
            Err(overflow_error(limit)),
            Ok(&valid_digest()),
            Ok("done"),
        ]);
        let (ledger, conv, result, events) = overflow_step(&provider, limit * 3, true);
        let outcome = result.expect("retried after shrinking");
        assert!(outcome.compaction.is_some());
        assert!(events.iter().any(|e| matches!(
            e,
            TurnEvent::Warning(TurnWarning::ServerOverflowRetried { limit: Some(l) }) if *l == limit
        )));
        let sent = provider.sent.lock().unwrap();
        assert_eq!(sent.len(), 3, "request, summarizer, retry");
        // The usage record carries the retried request's estimate, not the
        // rejected one's (Codex review on PR 8).
        let rejected = events
            .iter()
            .find_map(|e| match e {
                TurnEvent::ToolResultsRecorded { estimate, .. } => Some(*estimate),
                _ => None,
            })
            .unwrap();
        let recorded: serde_json::Value = ledger
            .items(&conv)
            .unwrap()
            .into_iter()
            .filter(|i| i.kind == ItemKind::UsageReport)
            .map(|i| serde_json::from_str::<serde_json::Value>(&i.content).unwrap())
            .find(|u| u.get("purpose").is_none())
            .expect("the main request's usage");
        assert!(
            recorded["estimate"].as_u64().unwrap() < u64::from(rejected),
            "{recorded} vs rejected {rejected}"
        );
        let size = |m: &[Message]| m.iter().map(|x| x.content.len()).sum::<usize>();
        assert!(
            size(&sent[2]) < size(&sent[0]) / 2,
            "the retry is much smaller"
        );
        assert!(ledger
            .items(&conv)
            .unwrap()
            .iter()
            .any(|i| i.kind == ItemKind::Summary));
        // The input was recorded once, not again for the retry.
        let results = ledger
            .items(&conv)
            .unwrap()
            .into_iter()
            .filter(|i| i.kind == ItemKind::ToolResult && i.content == "ok")
            .count();
        assert_eq!(results, 1);
    }

    #[test]
    fn the_retry_counts_the_tool_definitions_it_sends_again() {
        // Tool definitions are sent with the retry but are not ledger items;
        // here they alone exceed the server's limit, so no retry may be sent
        // (Codex review on PR 8). Without counting them, relief shrank the
        // view and sent a retry that could not fit.
        let limit = compaction_window();
        let target = profile_budget(&profile(Some(limit))).unwrap().input_budget;
        let description = "word ".repeat(target as usize);
        let tools = vec![serde_json::json!({
            "type": "function",
            "function": {"name": "big", "description": description, "parameters": {}}
        })];
        assert!(estimate::tools_tokens(&tools) > target);
        let provider = Sequence::new(vec![
            Err(overflow_error(limit)),
            Ok(&valid_digest()),
            Ok("done"),
        ]);
        let (_, _, result, _) = overflow_step_with_tools(&provider, limit * 6, true, &tools);
        assert!(
            matches!(
                result,
                Err(TurnError::Provider(ProviderError::ContextOverflow(_)))
            ),
            "{result:?}"
        );
        let sent = provider.sent.lock().unwrap();
        assert!(
            sent.len() <= 2,
            "no retry was sent (at most the summarizer ran): {} requests",
            sent.len()
        );
    }

    #[test]
    fn a_second_overflow_is_surfaced() {
        let limit = compaction_window();
        let provider = Sequence::new(vec![
            Err(overflow_error(limit)),
            Ok(&valid_digest()),
            Err(overflow_error(limit)),
        ]);
        let (_, _, result, _) = overflow_step(&provider, limit * 3, true);
        assert!(
            matches!(
                result,
                Err(TurnError::Provider(ProviderError::ContextOverflow(_)))
            ),
            "{result:?}"
        );
        assert_eq!(provider.sent.lock().unwrap().len(), 3);
    }

    #[test]
    fn without_relief_an_overflow_is_not_retried() {
        let limit = compaction_window();
        let provider = Sequence::new(vec![Err(overflow_error(limit))]);
        let (_, _, result, _) = overflow_step(&provider, limit * 3, false);
        assert!(matches!(
            result,
            Err(TurnError::Provider(ProviderError::ContextOverflow(_)))
        ));
        assert_eq!(provider.sent.lock().unwrap().len(), 1);
    }

    #[test]
    fn an_overflow_without_a_limit_still_shrinks() {
        let limit = compaction_window();
        let provider = Sequence::new(vec![
            Err(ProviderError::ContextOverflow(
                "the prompt is too long".into(),
            )),
            Ok(&valid_digest()),
            Ok("done"),
        ]);
        let (_, _, result, events) = overflow_step(&provider, limit * 3, true);
        assert!(result.is_ok(), "{result:?}");
        assert!(events.iter().any(|e| matches!(
            e,
            TurnEvent::Warning(TurnWarning::ServerOverflowRetried { limit: None })
        )));
    }

    #[test]
    fn a_chat_turn_with_the_product_policy_compacts_instead_of_refusing() {
        use super::super::policy::ContextPolicy;
        // Twelve chat turns with long replies; the window fits the recent
        // turns but not the whole conversation.
        let build = |ledger: &MemoryLedgerStore| {
            let c = ledger.create_conversation("chat").unwrap();
            for turn in 1..=12u32 {
                let run = format!("r{turn}");
                ledger
                    .append_item(NewItem::new(
                        &c.id,
                        &run,
                        turn,
                        ItemKind::UserMessage,
                        format!("question {turn}"),
                    ))
                    .unwrap();
                ledger
                    .append_item(NewItem::new(
                        &c.id,
                        &run,
                        turn,
                        ItemKind::AssistantMessage,
                        format!("answer {turn}: {}", "a long explanation. ".repeat(60)),
                    ))
                    .unwrap();
            }
            c.id
        };
        let probe = MemoryLedgerStore::default();
        let conv = build(&probe);
        let items = probe.items(&conv).unwrap();
        let full = view::raw_estimate(&view::sent_items(&view::compute(&items, &[])));
        // A window whose budget is about half the conversation.
        let window = (1_000..60_000)
            .step_by(100)
            .find(|w| profile_budget(&profile(Some(*w))).unwrap().input_budget >= full / 2)
            .unwrap();
        let ledger = MemoryLedgerStore::default();
        let conv = build(&ledger);
        let queue = RequestQueue::default();
        let digest = serde_json::json!({
            "next_steps": ["answer questions"], "decisions": [], "files_read": [], "files_modified": [],
            "commands": [], "errors": [], "open_issues": [], "facts": []
        })
        .to_string();
        let provider = Sequence::new(vec![Ok(&digest), Ok("answer 13")]);
        let mut profile = profile(Some(window));
        profile.model.uncalibrated_margin_percent = 0;
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let policy = ContextPolicy::product();
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        let slot = wait_for_slot(&queue, entry.id, &entry.cancel).unwrap();
        let mut events = Vec::new();
        let outcome = run_turn_in_slot_with(
            &deps,
            slot,
            &conv,
            "question 13",
            policy.step_options(&[]),
            entry.cancel,
            &mut |e| events.push(e),
        )
        .expect("compacted, then answered");
        assert!(outcome.compaction.is_some());
        assert!(events
            .iter()
            .any(|e| matches!(e, TurnEvent::Compacted { .. })));
        // Every user message is still sent (pinned); old answers are not.
        let sent = provider.sent.lock().unwrap();
        let main = &sent[1];
        for turn in 1..=13 {
            assert!(
                main.iter().any(|m| m.content == format!("question {turn}")),
                "question {turn} missing"
            );
        }
        assert!(!main.iter().any(|m| m.content.starts_with("answer 1:")));
    }

    #[test]
    fn the_sliding_window_drops_the_oldest_steps_without_a_summary() {
        let window = compaction_window();
        let ledger = MemoryLedgerStore::default();
        let conv = long_history(&ledger);
        let queue = RequestQueue::default();
        let provider = Sequence::new(vec![Ok("done")]);
        let mut profile = profile(Some(window));
        profile.model.uncalibrated_margin_percent = 0;
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let settings = SlidingWindowSettings::default();
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        let mut events = Vec::new();
        let outcome = run_step(
            &deps,
            &conv,
            StepInput::ToolResults(vec![NewToolResult {
                call_id: "c8".into(),
                tool: "read_file".into(),
                text: "ok".into(),
            }]),
            StepOptions {
                sliding_window: Some(&settings),
                ..Default::default()
            },
            entry.id,
            entry.cancel,
            &mut |e| events.push(e),
        )
        .expect("the oldest steps were dropped and the request sent");
        assert!(outcome.compaction.is_none());
        let items = ledger.items(&conv).unwrap();
        assert!(
            items.iter().all(|i| i.kind != ItemKind::Summary),
            "no summary"
        );
        let ops = ledger.operations(&conv).unwrap();
        let drop = ops
            .iter()
            .find(|o| o.decided_by == SLIDING_WINDOW_DECIDER)
            .expect("a sliding-window drop");
        assert_eq!(drop.kind, OperationKind::Drop);
        // Pinned items stay; the request is at or below the target.
        let sent = provider.sent.lock().unwrap();
        assert!(sent[0].iter().any(|m| m.content == "refactor the parser"));
        assert!(sent[0].iter().any(|m| m.content == "be careful"));
        let report: serde_json::Value = serde_json::from_str(
            &outcome
                .items
                .iter()
                .find(|i| i.kind == ItemKind::UsageReport)
                .unwrap()
                .content,
        )
        .unwrap();
        assert!(
            report["utilization"].as_f64().unwrap() <= 0.70 + 1e-9,
            "{report}"
        );
        assert!(events
            .iter()
            .any(|e| matches!(e, TurnEvent::ContextOperations(_))));
    }

    #[test]
    fn a_step_sends_its_seed() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: Some(40),
            ..Default::default()
        };
        let profile = profile(Some(8_192));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        run_step(
            &deps,
            &conversation.id,
            StepInput::User("hi"),
            StepOptions {
                seed: Some(7),
                ..Default::default()
            },
            entry.id,
            entry.cancel,
            &mut |_| {},
        )
        .unwrap();
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        run_turn(
            &deps,
            &conversation.id,
            "again",
            entry.id,
            entry.cancel,
            &mut |_| {},
        )
        .unwrap();
        let sent = provider.sent.lock().unwrap();
        assert_eq!(sent[0].1.seed, Some(7));
        assert_eq!(sent[1].1.seed, None, "chat turns send no seed");
    }

    #[test]
    fn a_tool_result_step_continues_the_turn_and_is_sent_paired() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: Some(40),
            tool_calls: vec![read_call("c1")],
            ..Default::default()
        };
        let profile = profile(Some(8_192));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let tools = [a_tool()];
        let first = step(&deps, &conversation.id, StepInput::User("fix a.rs"), &tools).unwrap();
        assert_eq!(first.response.tool_calls.len(), 1);
        let call_item = first
            .items
            .iter()
            .find(|i| i.kind == ItemKind::ToolCall)
            .unwrap();
        assert_eq!(call_item.refs, vec!["c1".to_string()]);

        let results = vec![NewToolResult {
            call_id: "c1".into(),
            tool: "read_file".into(),
            text: "fn a() {}".into(),
        }];
        let second = step(
            &deps,
            &conversation.id,
            StepInput::ToolResults(results),
            &tools,
        )
        .unwrap();
        assert_eq!(second.items[0].kind, ItemKind::ToolResult);
        assert_eq!(second.items[0].turn, first.items[0].turn, "same turn");
        assert_eq!(
            second.items[0].refs,
            vec!["c1".to_string(), "read_file".to_string()]
        );

        let sent = provider.sent.lock().unwrap();
        assert_eq!(sent[0].1.tools, tools.to_vec());
        let messages = &sent[1].0;
        assert_eq!(messages[0], Message::user("fix a.rs"));
        assert_eq!(messages[1].tool_calls, vec![read_call("c1")]);
        assert_eq!(messages[2], Message::tool("c1", "fn a() {}"));
    }

    #[test]
    fn missing_and_repeated_call_ids_are_replaced_with_unique_ones() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: Some(40),
            tool_calls: vec![read_call("call_0"), read_call(""), read_call("call_0")],
            ..Default::default()
        };
        let profile = profile(Some(8_192));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let outcome = step(&deps, &conversation.id, StepInput::User("go"), &[a_tool()]).unwrap();
        let ids: Vec<&str> = outcome
            .response
            .tool_calls
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(ids[0], "call_0", "a unique server id is kept");
        assert!(!ids[1].is_empty() && ids[1] != "call_0");
        assert!(ids[2] != "call_0" && ids[2] != ids[1]);
        let recorded = outcome
            .items
            .iter()
            .find(|i| i.kind == ItemKind::ToolCall)
            .unwrap();
        assert_eq!(recorded.refs, ids);

        // A later reply that reuses `call_0` gets a fresh id too.
        let items = ledger.items(&conversation.id).unwrap();
        let mut later = vec![read_call("call_0"), read_call("call_new")];
        unique_call_ids(&mut later, &items);
        assert_ne!(later[0].id, "call_0");
        assert_eq!(later[1].id, "call_new");
    }

    #[test]
    fn the_guard_refuses_tool_output_that_does_not_fit() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: Some(40),
            tool_calls: vec![read_call("c1")],
            ..Default::default()
        };
        let profile = profile(Some(2_048));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        step(&deps, &conversation.id, StepInput::User("go"), &[a_tool()]).unwrap();
        let before = ledger.items(&conversation.id).unwrap().len();
        let huge = NewToolResult {
            call_id: "c1".into(),
            tool: "read_file".into(),
            text: "word ".repeat(5_000),
        };
        let refused = step(
            &deps,
            &conversation.id,
            StepInput::ToolResults(vec![huge]),
            &[a_tool()],
        );
        assert!(matches!(refused, Err(TurnError::Guard(_))), "{refused:?}");
        assert_eq!(ledger.items(&conversation.id).unwrap().len(), before);
        assert_eq!(provider.sent.lock().unwrap().len(), 1, "nothing sent");
    }

    #[test]
    fn tool_definitions_count_toward_the_guard() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            ..Default::default()
        };
        let profile = profile(Some(2_048));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let bloated = serde_json::json!({
            "type": "function",
            "function": {"name": "x", "description": "word ".repeat(3_000)}
        });
        let refused = step(&deps, &conversation.id, StepInput::User("hi"), &[bloated]);
        assert!(matches!(refused, Err(TurnError::Guard(_))), "{refused:?}");
        assert!(step(&deps, &conversation.id, StepInput::User("hi"), &[a_tool()]).is_ok());
    }

    #[test]
    fn reasoning_is_sent_back_until_the_turn_is_complete() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            reasoning: "the bug is in a.rs".into(),
            tool_calls: vec![read_call("c1")],
            ..Default::default()
        };
        let profile = profile(Some(8_192));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let tools = [a_tool()];
        step(&deps, &conversation.id, StepInput::User("fix"), &tools).unwrap();
        let results = vec![NewToolResult {
            call_id: "c1".into(),
            tool: "read_file".into(),
            text: "fn a() {}".into(),
        }];
        step(
            &deps,
            &conversation.id,
            StepInput::ToolResults(results),
            &tools,
        )
        .unwrap();
        step(&deps, &conversation.id, StepInput::User("next"), &tools).unwrap();

        let sent = provider.sent.lock().unwrap();
        let during = &sent[1].0;
        assert_eq!(during[1].reasoning.as_deref(), Some("the bug is in a.rs"));
        assert_eq!(during[1].content, "ok");
        assert_eq!(during[1].tool_calls, vec![read_call("c1")]);
        assert!(
            sent[2].0.iter().all(|m| m.reasoning.is_none()),
            "the turn is over"
        );
        let kept = ledger.items(&conversation.id).unwrap();
        assert!(kept.iter().any(|i| i.kind == ItemKind::Reasoning));
    }

    #[test]
    fn a_turn_records_both_sides_and_drops_reasoning_from_the_next_request() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "answer".into(),
            reasoning: "let me think".into(),
            usage: Some(40),
            ..Default::default()
        };
        let profile = profile(Some(8_192));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let (first, _) = send(&deps, &conversation.id, "question one");
        let first = first.unwrap();
        let kinds: Vec<ItemKind> = first.items.iter().map(|i| i.kind).collect();
        assert_eq!(
            kinds,
            vec![
                ItemKind::UserMessage,
                ItemKind::Reasoning,
                ItemKind::AssistantMessage,
                ItemKind::UsageReport
            ]
        );
        send(&deps, &conversation.id, "question two").0.unwrap();

        let sent = provider.sent.lock().unwrap();
        assert_eq!(
            sent[1].0,
            vec![
                Message::user("question one"),
                Message::assistant("answer"),
                Message::user("question two"),
            ],
            "reasoning stays in the ledger but not in the next request"
        );
        assert_eq!(sent[1].1.max_tokens, Some(256));
        assert!(sent[1].1.include_usage);
        assert_eq!(queue.in_flight(), 0, "the slot is released");
        assert_eq!(
            ledger
                .load_calibration(&calibration_key(&profile))
                .unwrap()
                .samples,
            2
        );
    }

    #[test]
    fn the_guard_refuses_without_sending_or_recording() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider::default();
        let mut profile = profile(Some(1_024));
        profile.model.max_output_tokens = Some(512);
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let long = "word ".repeat(2_000);
        let (result, events) = send(&deps, &conversation.id, &long);
        let Err(TurnError::Guard(refusal)) = result else {
            panic!("expected a guard refusal, got {result:?}");
        };
        assert!(refusal.estimate > refusal.input_budget);
        assert!(refusal.to_string().contains("Not sent"));
        assert!(events.is_empty());
        assert!(provider.sent.lock().unwrap().is_empty(), "nothing was sent");
        assert!(ledger.items(&conversation.id).unwrap().is_empty());
        assert_eq!(queue.in_flight(), 0);
    }

    #[test]
    fn the_uncalibrated_allowance_is_the_users_setting() {
        // A message that fits with no allowance is refused with a large one,
        // until usage has been reported.
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            ..Default::default()
        };
        let mut generous = profile(Some(2_048));
        generous.model.uncalibrated_margin_percent = 0;
        let budget = profile_budget(&generous).unwrap();
        // Words that are one token each, sized to sit between budget/2 and budget.
        let text = "word ".repeat((budget.input_budget as usize * 3) / 4);
        let mut strict = generous.clone();
        strict.model.uncalibrated_margin_percent = 100;

        for (profile, fits) in [(&strict, false), (&generous, true)] {
            let deps = TurnDeps {
                ledger: &ledger,
                calibration: &ledger,
                queue: &queue,
                provider: &provider,
                profile,
            };
            let conversation = ledger.create_conversation("c").unwrap();
            let (result, _) = send(&deps, &conversation.id, &text);
            assert_eq!(
                result.is_ok(),
                fits,
                "allowance {}%",
                profile.model.uncalibrated_margin_percent
            );
        }
        assert!(profile_warnings(&generous)
            .iter()
            .any(|w| w.contains("below the default 25%")));
        assert!(!profile_warnings(&profile(Some(32_768)))
            .iter()
            .any(|w| w.contains("allowance")));
    }

    #[test]
    fn the_safety_margin_is_the_users_setting() {
        let mut profile = profile(Some(10_256));
        assert_eq!(profile_budget(&profile).unwrap().input_budget, 9_000);
        profile.model.safety_margin_percent = 50;
        assert_eq!(profile_budget(&profile).unwrap().input_budget, 5_000);
        profile.model.safety_margin_percent = 0;
        assert_eq!(profile_budget(&profile).unwrap().input_budget, 10_000);
        assert!(profile_warnings(&profile)
            .iter()
            .any(|w| w.contains("safety margin is below the default 10%")));
        profile.model.safety_margin_percent = 100;
        assert_eq!(
            profile_budget(&profile),
            Err(BudgetError::MarginLeavesNoRoom {
                margin_percent: 100
            })
        );
    }

    #[test]
    fn changing_the_model_or_endpoint_starts_a_fresh_calibration() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: Some(400),
            ..Default::default()
        };
        let mut profile = profile(Some(8_192));
        profile.base_url = "http://a/".into();
        profile.model.model_id = "m1".into();
        let first_key = calibration_key(&profile);
        {
            let deps = TurnDeps {
                ledger: &ledger,
                calibration: &ledger,
                queue: &queue,
                provider: &provider,
                profile: &profile,
            };
            let conversation = ledger.create_conversation("c").unwrap();
            send(&deps, &conversation.id, "hello").0.unwrap();
        }
        assert!(ledger.load_calibration(&first_key).unwrap().is_calibrated());

        let mut other_model = profile.clone();
        other_model.model.model_id = "m2".into();
        let mut other_endpoint = profile.clone();
        other_endpoint.base_url = "http://b".into();
        for changed in [&other_model, &other_endpoint] {
            assert_ne!(calibration_key(changed), first_key);
            assert!(!ledger
                .load_calibration(&calibration_key(changed))
                .unwrap()
                .is_calibrated());
        }
        // A trailing slash is not a different endpoint.
        let mut same = profile.clone();
        same.base_url = "http://a".into();
        assert_eq!(calibration_key(&same), first_key);
    }

    #[test]
    fn the_reasoning_level_is_sent_as_reasoning_effort_until_rejected() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: Some(50),
            reject_reasoning: true,
            ..Default::default()
        };
        let mut profile = profile(Some(32_768));
        profile.capabilities.has_reasoning_levels = true;
        let conversation = ledger.create_conversation("c").unwrap();
        let mut warnings = Vec::new();
        for (thinking, level) in [
            (false, budget::ReasoningLevel::Medium),
            (true, budget::ReasoningLevel::High),
            (true, budget::ReasoningLevel::Low),
        ] {
            profile.model.thinking_enabled = thinking;
            profile.model.reasoning_level = level;
            let deps = TurnDeps {
                ledger: &ledger,
                calibration: &ledger,
                queue: &queue,
                provider: &provider,
                profile: &profile,
            };
            let (result, events) = send(&deps, &conversation.id, "hi");
            result.unwrap();
            warnings.extend(events.into_iter().filter_map(|e| match e {
                TurnEvent::Warning(w) => Some(w),
                _ => None,
            }));
        }
        let sent: Vec<Option<String>> = provider
            .sent
            .lock()
            .unwrap()
            .iter()
            .map(|(_, options)| options.reasoning_effort.clone())
            .collect();
        // Thinking off sends no effort; High is sent and rejected; afterwards
        // nothing is sent.
        assert_eq!(sent, vec![None, Some("high".into()), None]);
        assert_eq!(warnings, vec![TurnWarning::ReasoningOptionRejected]);
        assert!(
            ledger
                .load_calibration(&calibration_key(&profile))
                .unwrap()
                .reasoning_option_rejected
        );
    }

    #[test]
    fn the_scaled_thinking_reserve_is_sent_as_the_thinking_budget() {
        // D-058: the server is told the same thinking budget the reserve
        // holds, so thinking cannot use up the reply's share of max_tokens.
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: Some(50),
            ..Default::default()
        };
        let mut profile = profile(Some(32_768));
        profile.capabilities.has_reasoning_levels = true;
        let conversation = ledger.create_conversation("c").unwrap();
        for (thinking, level) in [
            (false, budget::ReasoningLevel::High),
            (true, budget::ReasoningLevel::High),
            (true, budget::ReasoningLevel::Low),
        ] {
            profile.model.thinking_enabled = thinking;
            profile.model.reasoning_level = level;
            let deps = TurnDeps {
                ledger: &ledger,
                calibration: &ledger,
                queue: &queue,
                provider: &provider,
                profile: &profile,
            };
            send(&deps, &conversation.id, "hi").0.unwrap();
        }
        let sent: Vec<(Option<u32>, Option<u32>)> = provider
            .sent
            .lock()
            .unwrap()
            .iter()
            .map(|(_, options)| (options.reasoning_budget, options.max_tokens))
            .collect();
        // 32k: High thinks at most 4,096, Low 512; the reply keeps its 256.
        assert_eq!(
            sent,
            vec![
                (None, Some(256)),
                (Some(4_096), Some(4_352)),
                (Some(512), Some(768))
            ]
        );
    }

    #[test]
    fn thinking_off_asks_the_server_not_to_think_and_reserves_nothing() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: Some(50),
            reject_thinking: true,
            ..Default::default()
        };
        let mut profile = profile(Some(32_768));
        profile.model.reasoning_level = budget::ReasoningLevel::High;
        let off_budget = profile_budget(&profile).unwrap();
        assert_eq!(
            off_budget.reasoning_reserve, 0,
            "thinking off reserves nothing"
        );
        profile.model.thinking_enabled = true;
        profile.capabilities.has_reasoning_levels = true;
        // High thinks at most 1/8 of a 32k window (D-058).
        assert_eq!(profile_budget(&profile).unwrap().reasoning_reserve, 4_096);
        profile.capabilities.has_reasoning_levels = false;
        profile.model.thinking_enabled = false;

        let conversation = ledger.create_conversation("c").unwrap();
        let mut warnings = Vec::new();
        for _ in 0..2 {
            let deps = TurnDeps {
                ledger: &ledger,
                calibration: &ledger,
                queue: &queue,
                provider: &provider,
                profile: &profile,
            };
            let (result, events) = send(&deps, &conversation.id, "hi");
            result.unwrap();
            warnings.extend(events.into_iter().filter_map(|e| match e {
                TurnEvent::Warning(w) => Some(w),
                _ => None,
            }));
        }
        let sent: Vec<(bool, Option<String>, Option<u32>)> = provider
            .sent
            .lock()
            .unwrap()
            .iter()
            .map(|(_, o)| (o.disable_thinking, o.reasoning_effort.clone(), o.max_tokens))
            .collect();
        // Sent once, rejected, then no longer sent; never with an effort.
        assert_eq!(
            sent,
            vec![
                (true, None, Some(off_budget.reserve)),
                (false, None, Some(off_budget.reserve))
            ]
        );
        assert_eq!(warnings, vec![TurnWarning::ThinkingOptionRejected]);
    }

    #[test]
    fn the_thinking_plan_follows_the_switch_level_and_capabilities() {
        use budget::ReasoningLevel::{High, Medium};
        let mut p = profile(Some(32_768));
        p.model.reasoning_level = High;
        let plan = |p: &ProviderProfile| {
            let t = thinking_plan(p);
            (t.reserve, t.reasoning_effort, t.disable_thinking)
        };

        // Unknown capability, thinking on, no levels: reserve Medium, send nothing.
        p.model.thinking_enabled = true;
        assert_eq!(plan(&p), (Some(Medium), None, false));
        // With levels: reserve and send the chosen level.
        p.capabilities.has_reasoning_levels = true;
        assert_eq!(plan(&p), (Some(High), Some("high"), false));
        // Thinking off: ask not to think, reserve nothing.
        p.model.thinking_enabled = false;
        assert_eq!(plan(&p), (None, None, true));
        // A model that cannot think: nothing at all, whatever the switches say.
        p.capabilities.can_think = Some(false);
        p.model.thinking_enabled = true;
        assert_eq!(plan(&p), (None, None, false));
        assert_eq!(profile_budget(&p).unwrap().reasoning_reserve, 0);
    }

    #[test]
    fn no_context_window_refuses_to_send() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider::default();
        let profile = profile(None);
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let (result, _) = send(&deps, &conversation.id, "hi");
        assert_eq!(
            result.unwrap_err(),
            TurnError::Budget(BudgetError::NoContextWindow)
        );
        assert!(provider.sent.lock().unwrap().is_empty());
    }

    #[test]
    fn missing_usage_warns_and_keeps_the_factor() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            reply: "ok".into(),
            usage: None,
            ..Default::default()
        };
        let profile = profile(Some(8_192));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let (result, events) = send(&deps, &conversation.id, "hi");
        result.unwrap();
        assert!(events
            .iter()
            .any(|e| matches!(e, TurnEvent::Warning(TurnWarning::NoUsage))));
        let calibration = ledger.load_calibration(&calibration_key(&profile)).unwrap();
        assert_eq!(calibration.factor, Calibration::default().factor);
        assert_eq!(calibration.no_usage_responses, 1);
    }

    #[test]
    fn a_failed_request_keeps_the_user_message_and_releases_the_slot() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider {
            fail: Some(ProviderError::Server("down".into())),
            ..Default::default()
        };
        let profile = profile(Some(8_192));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let (result, _) = send(&deps, &conversation.id, "hi");
        assert!(matches!(result, Err(TurnError::Provider(_))));
        let items = ledger.items(&conversation.id).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, ItemKind::UserMessage);
        assert_eq!(queue.in_flight(), 0);
    }

    #[test]
    fn a_server_overflow_tells_the_user_to_start_a_new_conversation() {
        let error = TurnError::Provider(ProviderError::ContextOverflow("too long".into()));
        let text = error.to_string();
        assert!(text.contains("start a new conversation"), "{text}");
        assert!(text.contains("too long"), "{text}");
    }

    #[test]
    fn cancelled_while_waiting_sends_nothing() {
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = ScriptedProvider::default();
        let profile = profile(Some(8_192));
        let deps = TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        let conversation = ledger.create_conversation("c").unwrap();
        let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
        queue.cancel_entry(entry.id);
        let result = run_turn(
            &deps,
            &conversation.id,
            "hi",
            entry.id,
            entry.cancel,
            &mut |_| {},
        );
        assert_eq!(result.unwrap_err(), TurnError::Cancelled);
        assert!(provider.sent.lock().unwrap().is_empty());
        assert_eq!(queue.in_flight(), 0);
    }
}
