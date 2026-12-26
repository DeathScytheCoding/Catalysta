//! Tier-1 truncation (`CX-5` (b)–(g), `CX-5a`, `CX-10`), PB-020.
//!
//! [`plan`] looks at the view after a step and returns one batch of context
//! operations, recorded together at the step's end so the prefix changes at
//! a natural boundary rather than item by item (`CX-10`). No rule calls a
//! model, and every operation keeps the original in the ledger behind a
//! handle.
//!
//! Steps, not user turns, are the unit (D-046(4)): a step is one model
//! request and its reply, the ledger's `run_id`. In chat every step is a turn.
//!
//! Never touched: pinned items, the recency window (items recorded in the
//! last `recency_steps` steps), items held after a recall (`CX-5c`, PB-058),
//! items that are not live, and items too small for a stub to save anything.
//!
//! | Rule | Item | Trigger | Operation |
//! |---|---|---|---|
//! | (b) superseded | a `read_file` result | the same path is later edited, written, deleted, or read again in full (or with the same range) | truncate |
//! | (c) duplicate | a tool result | a later live result has the same content | truncate |
//! | (d) stale | a tool result or call of `stale_min_tokens`+ | not referenced for `stale_steps` steps | truncate |
//! | (e) reasoning | reasoning | the turn completed, or its share is full | drop or shorten (done in [`super::reasoning`]) |
//! | (f) retry noise | a failed tool result | a later success of the same tool on the same target | truncate |
//! | (g) command output | a `run_command` result of `reduce_min_tokens`+ | outside the recency window | reduce (exit code, error lines, tail) |
//! | (h) pasted attachment | a user message over `USER_PIN_CAP_TOKENS` (`CX-9`) | not referenced for `stale_steps` steps | truncate the part after its pinned head (D-050) |

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::store::NewOperation;
use super::view::{ItemState, ViewItem};
use super::{handle_for, ItemKind, LedgerItem, OperationKind};
use crate::conversation::models::ToolCall;

/// Items at or below this estimate are never truncated: a stub would not
/// save enough to be worth hiding them.
pub const MIN_TRUNCATE_TOKENS: u32 = 80;

/// Tier-1 settings (`CX-5`, D-046(5)); per profile, frozen with EXP-1's
/// subjects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TruncationSettings {
    /// Items recorded in the last this many steps are never truncated.
    pub recency_steps: u32,
    /// A large item unreferenced for this many steps is stale (rule (d)).
    pub stale_steps: u32,
    /// Rule (d) applies to items of at least this many tokens.
    pub stale_min_tokens: u32,
    /// Rule (g) reduces command output of at least this many tokens.
    pub reduce_min_tokens: u32,
    /// Steps a recall's result is held against truncation (`CX-5c`).
    pub recall_hold_steps: u32,
}

impl Default for TruncationSettings {
    fn default() -> Self {
        Self {
            recency_steps: 3,
            stale_steps: 8,
            stale_min_tokens: 1_000,
            reduce_min_tokens: 300,
            recall_hold_steps: 5,
        }
    }
}

/// Who decided each rule's operations, as recorded.
pub mod decider {
    pub const SUPERSEDED: &str = "harness:CX-5b-superseded";
    pub const DUPLICATE: &str = "harness:CX-5c-duplicate";
    pub const STALE: &str = "harness:CX-5d-stale";
    pub const RETRY: &str = "harness:CX-5f-retry";
    pub const COMMAND: &str = "harness:CX-5g-command";
    pub const ATTACHMENT: &str = "harness:CX-9-attachment";
}

/// Tools whose call rewrites or removes the file at `path`.
const FILE_CHANGE_TOOLS: &[&str] = &["edit_file", "write_file", "delete_file"];

/// One tool result with what is known about its call.
struct Result_<'a> {
    item: &'a LedgerItem,
    tool: String,
    call: Option<&'a ToolCall>,
}

/// `\` to `/`, no leading `./`, lower case: paths compare as the file system
/// on Windows would.
fn normalize_path(path: &str) -> String {
    let p = path.trim().replace('\\', "/").to_lowercase();
    p.trim_start_matches("./").to_string()
}

fn call_path(call: &ToolCall) -> Option<String> {
    call.arguments
        .get("path")
        .and_then(|v| v.as_str())
        .map(normalize_path)
}

/// What a call acted on: its path, else its command.
fn call_target(call: &ToolCall) -> Option<String> {
    call_path(call).or_else(|| {
        call.arguments
            .get("command")
            .and_then(|v| v.as_str())
            .map(|c| c.trim().to_string())
    })
}

fn has_range(call: &ToolCall) -> bool {
    call.arguments.get("start_line").is_some() || call.arguments.get("end_line").is_some()
}

/// Whether a tool result reports a failure: a tool error, or a command with
/// a non-zero exit code.
pub fn is_failure(content: &str) -> bool {
    if content.starts_with("error (") {
        return true;
    }
    match content
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("exit code "))
    {
        Some(code) => code.trim() != "0",
        None => false,
    }
}

/// Rule (g)'s reduced form of command output: the exit-code line, lines that
/// look like errors (at most 20), and the last 20 lines.
pub fn reduce_command_output(content: &str, handle: &str, tokens: u32) -> String {
    const ERROR_LINES: usize = 20;
    const TAIL_LINES: usize = 20;
    let lines: Vec<&str> = content.lines().collect();
    let (head, body) = match lines.first() {
        Some(first) if first.starts_with("exit code ") => (*first, &lines[1..]),
        _ => ("", &lines[..]),
    };
    let tail_from = body.len().saturating_sub(TAIL_LINES);
    let error_words = ["error", "failed", "panicked", "exception", "fatal"];
    let errors: Vec<&str> = body[..tail_from]
        .iter()
        .filter(|l| {
            let lower = l.to_lowercase();
            error_words.iter().any(|w| lower.contains(w))
        })
        .take(ERROR_LINES)
        .copied()
        .collect();
    let mut out = String::new();
    if !head.is_empty() {
        out.push_str(head);
        out.push('\n');
    }
    out.push_str(&format!(
        "[reduced command output: {tokens} tokens; error lines and the last {TAIL_LINES} lines shown, handle={handle}; use context_recall]\n"
    ));
    if !errors.is_empty() {
        out.push_str(&errors.join("\n"));
        out.push_str("\n...\n");
    }
    out.push_str(&body[tail_from..].join("\n"));
    out
}

/// The operations Tier-1 truncation applies after a step, as one batch.
///
/// `items` and `view` are the conversation's ledger and its current view;
/// `held` are items a recall protects (`CX-5c`).
pub fn plan(
    items: &[LedgerItem],
    view: &[ViewItem],
    settings: &TruncationSettings,
    held: &HashSet<String>,
) -> Vec<NewOperation> {
    // Steps in ledger order.
    let mut step_of_run: HashMap<&str, usize> = HashMap::new();
    for item in items {
        let next = step_of_run.len();
        step_of_run.entry(item.run_id.as_str()).or_insert(next);
    }
    let step = |item: &LedgerItem| step_of_run[item.run_id.as_str()];
    let last_step = step_of_run.len().saturating_sub(1);
    let recent = |s: usize| s + settings.recency_steps as usize > last_step;

    let state: HashMap<&str, ItemState> =
        view.iter().map(|v| (v.item.id.as_str(), v.state)).collect();
    let eligible = |item: &LedgerItem| {
        state.get(item.id.as_str()) == Some(&ItemState::Live)
            && !recent(step(item))
            && !held.contains(&item.id)
            && item.token_estimate > MIN_TRUNCATE_TOKENS
    };

    // Calls by id, and every call in ledger order with its step.
    let mut calls: HashMap<&str, &ToolCall> = HashMap::new();
    let mut parsed: Vec<(usize, u64, Vec<ToolCall>)> = Vec::new();
    for item in items.iter().filter(|i| i.kind == ItemKind::ToolCall) {
        let list: Vec<ToolCall> = serde_json::from_str(&item.content).unwrap_or_default();
        parsed.push((step(item), item.seq, list));
    }
    for (_, _, list) in &parsed {
        for call in list {
            calls.insert(call.id.as_str(), call);
        }
    }
    let results: Vec<Result_> = items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolResult)
        .map(|item| {
            let call = item
                .refs
                .first()
                .and_then(|id| calls.get(id.as_str()).copied());
            Result_ {
                item,
                tool: item
                    .refs
                    .get(1)
                    .cloned()
                    .or_else(|| call.map(|c| c.function_name.clone()))
                    .unwrap_or_default(),
                call,
            }
        })
        .collect();

    let mut chosen: HashSet<String> = HashSet::new();
    let mut batches: Vec<(OperationKind, &'static str, &'static str, Vec<String>)> = Vec::new();
    let mut take = |kind: OperationKind,
                    decider: &'static str,
                    reason: &'static str,
                    ids: Vec<&LedgerItem>,
                    chosen: &mut HashSet<String>| {
        let ids: Vec<String> = ids
            .into_iter()
            .filter(|i| chosen.insert(i.id.clone()))
            .map(|i| i.id.clone())
            .collect();
        if !ids.is_empty() {
            batches.push((kind, decider, reason, ids));
        }
    };

    // (b) Superseded file reads.
    let superseded: Vec<&LedgerItem> = results
        .iter()
        .filter(|r| r.tool == "read_file" && eligible(r.item))
        .filter(|r| {
            let Some(call) = r.call else { return false };
            let Some(path) = call_path(call) else {
                return false;
            };
            parsed
                .iter()
                .filter(|(_, seq, _)| *seq > r.item.seq)
                .flat_map(|(_, _, list)| list)
                .any(|later| {
                    call_path(later).as_deref() == Some(path.as_str())
                        && (FILE_CHANGE_TOOLS.contains(&later.function_name.as_str())
                            || (later.function_name == "read_file"
                                && (!has_range(later) || later.arguments == call.arguments)))
                })
        })
        .map(|r| r.item)
        .collect();
    take(
        OperationKind::Truncate,
        decider::SUPERSEDED,
        "file read superseded by a later edit or re-read",
        superseded,
        &mut chosen,
    );

    // (c) Duplicate results: an earlier copy of a later live result.
    let duplicates: Vec<&LedgerItem> = results
        .iter()
        .filter(|r| eligible(r.item))
        .filter(|r| {
            results.iter().any(|later| {
                later.item.seq > r.item.seq
                    && later.item.content_hash == r.item.content_hash
                    && later.item.content == r.item.content
                    && state.get(later.item.id.as_str()) == Some(&ItemState::Live)
            })
        })
        .map(|r| r.item)
        .collect();
    take(
        OperationKind::Truncate,
        decider::DUPLICATE,
        "identical to a later tool result",
        duplicates,
        &mut chosen,
    );

    // (f) Retry noise: failures followed by a success on the same target.
    let retries: Vec<&LedgerItem> = results
        .iter()
        .filter(|r| eligible(r.item) && is_failure(&r.item.content))
        .filter(|r| {
            let target = r.call.and_then(call_target);
            target.is_some()
                && results.iter().any(|later| {
                    later.item.seq > r.item.seq
                        && later.tool == r.tool
                        && later.call.and_then(call_target) == target
                        && !is_failure(&later.item.content)
                })
        })
        .map(|r| r.item)
        .collect();
    take(
        OperationKind::Truncate,
        decider::RETRY,
        "failed attempt followed by a later success",
        retries,
        &mut chosen,
    );

    // (d) Stale large items: results and calls not referenced lately.
    let references = references_by_step(items, &step_of_run);
    let last_referenced = |item: &LedgerItem, keys: &[String]| -> usize {
        references
            .iter()
            .filter(|(s, _)| *s > step(item))
            .filter(|(_, text)| keys.iter().any(|k| text.contains(k.as_str())))
            .map(|(s, _)| *s)
            .max()
            .unwrap_or(step(item))
    };
    let stale: Vec<&LedgerItem> = items
        .iter()
        .filter(|i| matches!(i.kind, ItemKind::ToolResult | ItemKind::ToolCall))
        .filter(|i| eligible(i) && i.token_estimate >= settings.stale_min_tokens)
        .filter(|i| !chosen.contains(i.id.as_str()))
        .filter(|i| {
            let mut keys = vec![handle_for(&i.id)];
            if i.kind == ItemKind::ToolResult {
                if let Some(path) = i
                    .refs
                    .first()
                    .and_then(|id| calls.get(id.as_str()))
                    .and_then(|c| call_path(c))
                    .filter(|p| p.len() >= 3)
                {
                    keys.push(path);
                }
            }
            // Hysteresis (`CX-5c`): a recalled copy goes stale only after twice
            // as long, so recall and truncation do not alternate.
            let recalled = i.refs.get(1).map(String::as_str) == Some("context_recall");
            let threshold = settings.stale_steps as usize * if recalled { 2 } else { 1 };
            last_step.saturating_sub(last_referenced(i, &keys)) >= threshold
        })
        .collect();
    take(
        OperationKind::Truncate,
        decider::STALE,
        "large and not referenced recently",
        stale,
        &mut chosen,
    );

    // (h) The attachment of a large user message (`CX-9`): its pinned head
    // stays; the rest goes once the message is old and unreferenced.
    let attachments: Vec<&LedgerItem> = items
        .iter()
        .filter(|i| super::view::has_attachment(i))
        .filter(|i| state.get(i.id.as_str()) == Some(&ItemState::Pinned))
        .filter(|i| !recent(step(i)) && !held.contains(&i.id))
        .filter(|i| {
            let keys = vec![handle_for(&i.id)];
            last_step.saturating_sub(last_referenced(i, &keys)) >= settings.stale_steps as usize
        })
        .collect();
    take(
        OperationKind::Truncate,
        decider::ATTACHMENT,
        "large user message: the part after its pinned head",
        attachments,
        &mut chosen,
    );

    // (g) Command output outside the recency window.
    let commands: Vec<&LedgerItem> = results
        .iter()
        .filter(|r| r.tool == "run_command" && eligible(r.item))
        .filter(|r| r.item.token_estimate >= settings.reduce_min_tokens)
        .map(|r| r.item)
        .collect();
    take(
        OperationKind::Reduce,
        decider::COMMAND,
        "command output reduced to exit code, error lines, and tail",
        commands,
        &mut chosen,
    );

    batches
        .into_iter()
        .map(|(kind, decider, reason, ids)| NewOperation::new(kind, ids, reason, decider))
        .collect()
}

/// For each step, the lower-cased text that can refer to earlier items: its
/// tool calls' arguments and its assistant text.
fn references_by_step(
    items: &[LedgerItem],
    step_of_run: &HashMap<&str, usize>,
) -> Vec<(usize, String)> {
    let mut by_step: HashMap<usize, String> = HashMap::new();
    for item in items
        .iter()
        .filter(|i| matches!(i.kind, ItemKind::ToolCall | ItemKind::AssistantMessage))
    {
        let text = by_step
            .entry(step_of_run[item.run_id.as_str()])
            .or_default();
        text.push_str(
            &item
                .content
                .replace("\\\\", "/")
                .replace('\\', "/")
                .to_lowercase(),
        );
        text.push('\n');
    }
    by_step.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::view::compute;
    use crate::context::{content_hash, estimate, new_id, ContextOperation, Provenance};
    use serde_json::json;

    /// Builds a ledger step by step: each step's calls are recorded in one
    /// run and their results in the next, as the agent loop does.
    #[derive(Default)]
    struct Session {
        items: Vec<LedgerItem>,
        run: usize,
        pending: Vec<(String, String, String)>, // (call id, tool, result text)
    }

    impl Session {
        fn new() -> Self {
            let mut s = Session::default();
            s.push(ItemKind::System, "system", vec![]);
            s.push(ItemKind::UserMessage, "do the task", vec![]);
            s
        }

        fn push(&mut self, kind: ItemKind, content: &str, refs: Vec<String>) -> LedgerItem {
            let item = LedgerItem {
                id: new_id("itm"),
                seq: self.items.len() as u64 + 1,
                conversation_id: "c".into(),
                run_id: format!("run{}", self.run),
                turn: 1,
                kind,
                content: content.into(),
                token_estimate: estimate::item_tokens(content),
                provenance: Provenance::Untrusted,
                refs,
                branch_id: None,
                content_hash: content_hash(kind, content),
                created_at: 0,
            };
            self.items.push(item.clone());
            item
        }

        /// One step: record the previous step's results, then this step's
        /// reply and calls `(tool, args, result text)`. Returns the result
        /// items recorded so far for these calls (filled by the next step).
        fn step(&mut self, calls: &[(&str, serde_json::Value, &str)]) {
            self.run += 1;
            for (id, tool, text) in std::mem::take(&mut self.pending) {
                self.push(ItemKind::ToolResult, &text, vec![id, tool]);
            }
            self.push(ItemKind::AssistantMessage, "working", vec![]);
            if !calls.is_empty() {
                let list: Vec<ToolCall> = calls
                    .iter()
                    .map(|(tool, args, _)| ToolCall {
                        id: new_id("call"),
                        function_name: tool.to_string(),
                        arguments: args.clone(),
                    })
                    .collect();
                let ids = list.iter().map(|c| c.id.clone()).collect();
                self.push(
                    ItemKind::ToolCall,
                    &serde_json::to_string(&list).unwrap(),
                    ids,
                );
                for (call, (_, _, text)) in list.iter().zip(calls) {
                    self.pending.push((
                        call.id.clone(),
                        call.function_name.clone(),
                        text.to_string(),
                    ));
                }
            }
        }

        /// Several steps that do nothing worth truncating, to age items.
        fn idle(&mut self, n: usize) {
            for _ in 0..n {
                self.step(&[("list_dir", json!({}), "a\nb")]);
            }
        }

        fn result_for(&self, text: &str) -> &LedgerItem {
            self.items
                .iter()
                .find(|i| i.kind == ItemKind::ToolResult && i.content == text)
                .unwrap_or_else(|| panic!("no result {text:?}"))
        }

        fn plan(
            &self,
            settings: &TruncationSettings,
            ops: &[ContextOperation],
        ) -> Vec<NewOperation> {
            plan(
                &self.items,
                &compute(&self.items, ops),
                settings,
                &HashSet::new(),
            )
        }
    }

    fn big(label: &str) -> String {
        format!("{label}\n{}", "fn body() { let x = 1; }\n".repeat(60))
    }

    fn truncated_by(ops: &[NewOperation], decider: &str) -> Vec<String> {
        ops.iter()
            .filter(|o| o.decided_by == decider)
            .flat_map(|o| o.item_ids.clone())
            .collect()
    }

    #[test]
    fn a_read_superseded_by_an_edit_or_full_reread_is_truncated() {
        let mut s = Session::new();
        let a = big("A v1");
        let b = big("B v1");
        let c = big("C v1");
        s.step(&[
            ("read_file", json!({"path": "src/a.rs"}), &a),
            ("read_file", json!({"path": "src/b.rs"}), &b),
            ("read_file", json!({"path": "src/c.rs"}), &c),
        ]);
        s.step(&[
            (
                "edit_file",
                json!({"path": "src\\A.rs", "search": "x", "replace": "y"}),
                "ok",
            ),
            ("read_file", json!({"path": "src/b.rs"}), "B v2"),
            (
                "read_file",
                json!({"path": "src/c.rs", "start_line": 5}),
                "C part",
            ),
        ]);
        s.idle(4);
        let ops = s.plan(&TruncationSettings::default(), &[]);
        let superseded = truncated_by(&ops, decider::SUPERSEDED);
        assert!(
            superseded.contains(&s.result_for(&a).id),
            "edited (path compared normalized)"
        );
        assert!(superseded.contains(&s.result_for(&b).id), "re-read in full");
        assert!(
            !superseded.contains(&s.result_for(&c).id),
            "a partial re-read keeps the full read"
        );
    }

    #[test]
    fn the_recency_window_and_pinned_items_are_never_truncated() {
        let mut s = Session::new();
        let a = big("A");
        s.step(&[("read_file", json!({"path": "a.rs"}), &a)]);
        s.step(&[(
            "write_file",
            json!({"path": "a.rs", "content": "new"}),
            "ok",
        )]);
        // The read's result is recorded with the next step's input, so it
        // is inside a 3-step window until three more steps have started.
        let ops = s.plan(&TruncationSettings::default(), &[]);
        assert!(ops.is_empty(), "{ops:?}");
        s.idle(2);
        assert!(s.plan(&TruncationSettings::default(), &[]).is_empty());
        s.idle(1);
        let ops = s.plan(&TruncationSettings::default(), &[]);
        assert_eq!(
            truncated_by(&ops, decider::SUPERSEDED),
            vec![s.result_for(&a).id.clone()]
        );
        let every: Vec<String> = ops.iter().flat_map(|o| o.item_ids.clone()).collect();
        assert!(!every.contains(&s.items[0].id) && !every.contains(&s.items[1].id));
    }

    #[test]
    fn an_earlier_copy_of_a_later_result_is_truncated() {
        let mut s = Session::new();
        let out = big("same listing");
        s.step(&[("search_text", json!({"pattern": "x"}), &out)]);
        s.step(&[("search_text", json!({"pattern": "x"}), &out)]);
        s.idle(4);
        let ops = s.plan(&TruncationSettings::default(), &[]);
        let dup = truncated_by(&ops, decider::DUPLICATE);
        let copies: Vec<&LedgerItem> = s
            .items
            .iter()
            .filter(|i| i.kind == ItemKind::ToolResult && i.content == out)
            .collect();
        assert_eq!(dup, vec![copies[0].id.clone()], "the newest copy stays");
    }

    #[test]
    fn failed_attempts_are_truncated_once_a_later_one_succeeds() {
        let mut s = Session::new();
        let fail = format!("exit code 101\n{}", big("error[E0425]: cannot find value"));
        let other = format!("exit code 1\n{}", big("other failure"));
        s.step(&[
            ("run_command", json!({"command": "cargo test"}), &fail),
            (
                "run_command",
                json!({"command": "cargo fmt --check"}),
                &other,
            ),
        ]);
        s.step(&[(
            "run_command",
            json!({"command": "cargo test"}),
            "exit code 0\nok",
        )]);
        s.idle(4);
        let ops = s.plan(&TruncationSettings::default(), &[]);
        let retries = truncated_by(&ops, decider::RETRY);
        assert_eq!(retries, vec![s.result_for(&fail).id.clone()]);
        // The unrelated failure is not retry noise; its output is reduced.
        let reduced = truncated_by(&ops, decider::COMMAND);
        assert!(reduced.contains(&s.result_for(&other).id));
        assert!(ops
            .iter()
            .any(|o| o.decided_by == decider::COMMAND && o.kind == OperationKind::Reduce));
    }

    #[test]
    fn large_unreferenced_items_go_stale_and_references_keep_them() {
        let mut s = Session::new();
        let kept = big("kept file").repeat(4);
        let old = big("old file").repeat(4);
        s.step(&[
            (
                "read_file",
                json!({"path": "src/kept.rs", "start_line": 1, "end_line": 900}),
                &kept,
            ),
            (
                "read_file",
                json!({"path": "src/old.rs", "start_line": 1, "end_line": 900}),
                &old,
            ),
        ]);
        let settings = TruncationSettings::default();
        s.idle(5);
        // A later step mentions kept.rs in its call arguments.
        s.step(&[(
            "search_text",
            json!({"pattern": "fn", "path": "src/kept.rs"}),
            "1 match",
        )]);
        s.idle(3);
        let ops = s.plan(&settings, &[]);
        let stale = truncated_by(&ops, decider::STALE);
        assert!(stale.contains(&s.result_for(&old).id));
        assert!(
            !stale.contains(&s.result_for(&kept).id),
            "referenced 4 steps ago"
        );
    }

    #[test]
    fn held_small_and_already_truncated_items_are_left_alone() {
        let mut s = Session::new();
        let a = big("A");
        s.step(&[
            ("read_file", json!({"path": "a.rs"}), &a),
            ("read_file", json!({"path": "tiny.rs"}), "x"),
        ]);
        s.step(&[
            ("edit_file", json!({"path": "a.rs"}), "ok"),
            ("edit_file", json!({"path": "tiny.rs"}), "ok"),
        ]);
        s.idle(4);
        let read = s.result_for(&a).clone();
        let held: HashSet<String> = [read.id.clone()].into();
        let ops = plan(
            &s.items,
            &compute(&s.items, &[]),
            &TruncationSettings::default(),
            &held,
        );
        assert!(
            ops.is_empty(),
            "held, and the tiny read is too small: {ops:?}"
        );
        let truncate = ContextOperation {
            id: "op".into(),
            seq: 1,
            conversation_id: "c".into(),
            kind: OperationKind::Truncate,
            item_ids: vec![read.id.clone()],
            reason: "r".into(),
            decided_by: "t".into(),
            branch_id: None,
            created_at: 0,
        };
        assert!(s
            .plan(&TruncationSettings::default(), &[truncate])
            .is_empty());
    }

    #[test]
    fn each_item_is_named_by_one_rule_only() {
        let mut s = Session::new();
        let a = big("A");
        s.step(&[("read_file", json!({"path": "a.rs"}), &a)]);
        s.step(&[("read_file", json!({"path": "a.rs"}), &a)]); // superseded and duplicate
        s.idle(12);
        let ops = s.plan(&TruncationSettings::default(), &[]);
        let all: Vec<String> = ops.iter().flat_map(|o| o.item_ids.clone()).collect();
        let unique: HashSet<&String> = all.iter().collect();
        assert_eq!(all.len(), unique.len(), "{ops:?}");
    }

    #[test]
    fn command_output_reduces_to_exit_code_errors_and_tail() {
        let mut body = String::from("exit code 101\n");
        for i in 0..200 {
            body.push_str(&format!("   Compiling crate{i}\n"));
        }
        body.push_str("error[E0425]: cannot find value `x`\n");
        for i in 0..30 {
            body.push_str(&format!("note {i}\n"));
        }
        let reduced = reduce_command_output(&body, "ctx_1", 900);
        assert!(reduced.starts_with("exit code 101\n[reduced command output: 900 tokens"));
        assert!(reduced.contains("error[E0425]"));
        assert!(reduced.contains("note 29") && !reduced.contains("note 9\n"));
        assert!(!reduced.contains("Compiling crate5\n"));
        assert!(reduced.contains("handle=ctx_1"));
    }

    #[test]
    fn failures_are_recognized() {
        assert!(is_failure("error (io): no such file"));
        assert!(is_failure("exit code 2\nboom"));
        assert!(!is_failure("exit code 0\nfine"));
        assert!(!is_failure("file text"));
    }

    #[test]
    fn an_old_unreferenced_paste_loses_its_attachment_but_not_its_head() {
        let mut s = Session::new();
        let paste = "token ".repeat(3_000);
        // A second user message carrying a large paste, then idle steps.
        s.run += 1;
        let big = s.push(ItemKind::UserMessage, &paste, vec![]);
        s.push(ItemKind::UserMessage, "small follow-up", vec![]);
        s.idle(4);
        let ops = s.plan(&TruncationSettings::default(), &[]);
        assert!(
            truncated_by(&ops, decider::ATTACHMENT).is_empty(),
            "too recent to go"
        );
        s.idle(6);
        let ops = s.plan(&TruncationSettings::default(), &[]);
        assert_eq!(
            truncated_by(&ops, decider::ATTACHMENT),
            vec![big.id.clone()]
        );
        let all: Vec<String> = ops.iter().flat_map(|o| o.item_ids.clone()).collect();
        assert!(
            !all.contains(&s.items[1].id),
            "the original small prompt stays"
        );
        // Once truncated, it is not named again.
        let truncate = ContextOperation {
            id: "op".into(),
            seq: 1,
            conversation_id: "c".into(),
            kind: OperationKind::Truncate,
            item_ids: vec![big.id.clone()],
            reason: "r".into(),
            decided_by: "t".into(),
            branch_id: None,
            created_at: 0,
        };
        let again = s.plan(&TruncationSettings::default(), &[truncate]);
        assert!(truncated_by(&again, decider::ATTACHMENT).is_empty());
    }
}
