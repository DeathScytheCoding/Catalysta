//! The working-context view (`CX-1`, `CX-2`, `CX-5b`, `CX-7`, `CX-9`, `PR-7`).
//!
//! The view is computed, never stored: every ledger item gets a state from its
//! kind, then the conversation's context operations are applied in order.
//! `live` and `pinned` items are sent as they are, `truncated` items as a stub,
//! and summary items in place of the items they replaced.
//!
//! * User messages and system items are **pinned** (`CX-9`). No operation
//!   removes, truncates, or compacts a pinned item, and only those kinds can be
//!   pinned (`PI-7`).
//! * Usage reports are never sent.
//! * Reasoning goes with its step's reply while the turn lasts, within a share
//!   of the budget, and is dropped by a recorded operation afterwards
//!   (`PR-7`); see [`super::reasoning`]. It is never sent without that reply.
//! * Tool calls and results (from the agent loop, PB-024) are sent as an
//!   assistant message's `tool_calls` and `role: "tool"` messages; a call
//!   without a recorded result, or a result without its call, is left out so a
//!   request never carries an unpaired call. A truncated result stays a tool
//!   message whose content is the stub; a truncated call keeps its id and name
//!   and elides only its long argument values, so pairs survive truncation.
//! * A summary item (`compact`, `CX-7`) is placed where the first item it
//!   replaced was, and sent as a user message: chat templates such as Qwen's
//!   refuse a system message after the first.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::{estimate, handle_for, ContextOperation, ItemKind, LedgerItem, OperationKind};
use crate::conversation::models::{Role, ToolCall};
use crate::conversation::Message;

/// Argument strings longer than this are elided in a truncated tool call.
pub const ELIDED_ARGUMENT_CHARS: usize = 200;

/// An item's state in the view (`CX-2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemState {
    Live,
    Pinned,
    Dropped,
    /// Sent as a `CX-5b` stub; the original is in the ledger behind a handle.
    Truncated,
    /// Replaced by a summary item (`CX-7`).
    Compacted,
    /// Command output sent as exit code, error lines, and tail (`CX-5` (g)).
    Reduced,
    /// Part of a folded branch, replaced by the branch's summary item (`CX-4`).
    Folded,
}

/// A ledger item with its view state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewItem {
    pub item: LedgerItem,
    pub state: ItemState,
    /// What is sent instead of the content while the item is truncated or
    /// reduced.
    pub stub: Option<String>,
}

fn default_state(kind: ItemKind) -> ItemState {
    match kind {
        ItemKind::UserMessage | ItemKind::System => ItemState::Pinned,
        ItemKind::UsageReport => ItemState::Dropped,
        ItemKind::AssistantMessage
        | ItemKind::Reasoning
        | ItemKind::ToolCall
        | ItemKind::ToolResult
        | ItemKind::Summary
        | ItemKind::Note => ItemState::Live,
    }
}

/// User messages keep at most this many tokens pinned (`CX-9`); the rest of a
/// larger one is an attachment that can be truncated and recalled (D-050).
pub const USER_PIN_CAP_TOKENS: u32 = 2_000;

/// Whether `item` is a user message larger than the pinned cap, so its
/// attachment (everything after the head) may be truncated.
pub fn has_attachment(item: &LedgerItem) -> bool {
    item.kind == ItemKind::UserMessage && item.token_estimate > USER_PIN_CAP_TOKENS + 100
}

/// The first `USER_PIN_CAP_TOKENS` tokens of a user message (the pinned head),
/// cut at a char boundary by binary search on the estimator.
pub fn pinned_head(content: &str) -> &str {
    if estimate::text_tokens(content) <= USER_PIN_CAP_TOKENS {
        return content;
    }
    let (mut low, mut high) = (0usize, content.len());
    while low < high {
        let mid = (low + high).div_ceil(2);
        let mut at = mid;
        while !content.is_char_boundary(at) {
            at -= 1;
        }
        if estimate::text_tokens(&content[..at]) <= USER_PIN_CAP_TOKENS {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut at = low;
    while !content.is_char_boundary(at) {
        at -= 1;
    }
    &content[..at]
}

fn next_state(kind: OperationKind, item: &LedgerItem, state: ItemState) -> ItemState {
    match (kind, state) {
        // Opening or closing a branch changes no item's state (`CX-3`).
        (OperationKind::BranchOpen | OperationKind::BranchClose, state) => state,
        // A large user message's attachment may be truncated; its head stays
        // pinned (`CX-9`). Restoring makes the whole message pinned again.
        (OperationKind::Truncate, ItemState::Pinned) if has_attachment(item) => {
            ItemState::Truncated
        }
        (OperationKind::Restore, ItemState::Truncated) if item.kind == ItemKind::UserMessage => {
            ItemState::Pinned
        }
        // The head of a truncated user message is still pinned: nothing but a
        // restore changes it.
        (_, ItemState::Truncated) if item.kind == ItemKind::UserMessage => ItemState::Truncated,
        (_, ItemState::Pinned) => ItemState::Pinned,
        (OperationKind::Pin, state) => {
            if matches!(item.kind, ItemKind::UserMessage | ItemKind::System) {
                ItemState::Pinned
            } else {
                state
            }
        }
        (OperationKind::Drop, _) => ItemState::Dropped,
        // Only what is shown can be truncated; a stub of nothing is nothing.
        (OperationKind::Truncate, ItemState::Live | ItemState::Reduced) => ItemState::Truncated,
        (OperationKind::Truncate, state) => state,
        (OperationKind::Reduce, ItemState::Live) => ItemState::Reduced,
        (OperationKind::Reduce, state) => state,
        (OperationKind::Restore, ItemState::Truncated | ItemState::Reduced) => ItemState::Live,
        (OperationKind::Restore, state) => state,
        (OperationKind::Compact, ItemState::Live | ItemState::Truncated | ItemState::Reduced) => {
            ItemState::Compacted
        }
        (OperationKind::Compact, state) => state,
        (OperationKind::Fold, ItemState::Live | ItemState::Truncated | ItemState::Reduced) => {
            ItemState::Folded
        }
        (OperationKind::Fold, state) => state,
    }
}

/// Compute the view of `items` after applying `operations` in order.
pub fn compute(items: &[LedgerItem], operations: &[ContextOperation]) -> Vec<ViewItem> {
    let index: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .map(|(i, item)| (item.id.as_str(), i))
        .collect();
    let mut states: Vec<ItemState> = items.iter().map(|i| default_state(i.kind)).collect();
    for operation in operations {
        for id in &operation.item_ids {
            if let Some(&i) = index.get(id.as_str()) {
                states[i] = next_state(operation.kind, &items[i], states[i]);
            }
        }
    }

    let calls = calls_by_id(items);
    let mut view: Vec<ViewItem> = Vec::with_capacity(items.len());
    // Summaries go where the first item they replaced was; a summary that
    // replaced an earlier summary goes where that one went (D-065).
    fn anchor(i: usize, items: &[LedgerItem], index: &HashMap<&str, usize>, depth: u32) -> usize {
        items[i]
            .refs
            .iter()
            .filter_map(|id| index.get(id.as_str()).copied())
            .map(|r| {
                if items[r].kind == ItemKind::Summary && r != i && depth < 16 {
                    anchor(r, items, index, depth + 1)
                } else {
                    r
                }
            })
            .min()
            .unwrap_or(i)
    }
    let mut summaries_at: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        if item.kind == ItemKind::Summary {
            summaries_at
                .entry(anchor(i, items, &index, 0))
                .or_default()
                .push(i);
        }
    }
    let push = |view: &mut Vec<ViewItem>, i: usize| {
        let item = &items[i];
        let state = states[i];
        let stub = match state {
            ItemState::Truncated => Some(stub(item, &calls)),
            ItemState::Reduced => Some(super::truncation::reduce_command_output(
                &item.content,
                &handle_for(&item.id),
                item.token_estimate,
            )),
            _ => None,
        };
        view.push(ViewItem {
            item: item.clone(),
            state,
            stub,
        });
    };
    for (i, item) in items.iter().enumerate() {
        if let Some(summaries) = summaries_at.get(&i) {
            for &s in summaries {
                push(&mut view, s);
            }
        }
        if item.kind != ItemKind::Summary {
            push(&mut view, i);
        }
    }
    view
}

/// Each tool call in the ledger by id: (tool name, arguments).
pub(crate) fn calls_by_id(items: &[LedgerItem]) -> HashMap<String, ToolCall> {
    items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolCall)
        .flat_map(|i| serde_json::from_str::<Vec<ToolCall>>(&i.content).unwrap_or_default())
        .map(|c| (c.id.clone(), c))
        .collect()
}

/// `4812` → `4,812`.
fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// What a tool call was about, for a stub: its `path`, else a short `command`.
fn call_subject(call: &ToolCall) -> Option<String> {
    let args = &call.arguments;
    if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
        return Some(path.to_string());
    }
    args.get("command").and_then(|v| v.as_str()).map(|c| {
        let short: String = c.chars().take(60).collect();
        if short.len() < c.len() {
            format!("{short}…")
        } else {
            short
        }
    })
}

/// The `CX-5b` stub for a truncated item.
pub fn stub(item: &LedgerItem, calls: &HashMap<String, ToolCall>) -> String {
    let handle = handle_for(&item.id);
    let tokens = thousands(item.token_estimate);
    match item.kind {
        ItemKind::ToolCall => elided_calls(item, &handle),
        ItemKind::Reasoning => {
            super::reasoning::tail(&item.content, super::reasoning::TAIL_TOKENS).to_string()
        }
        ItemKind::UserMessage => {
            let head = pinned_head(&item.content);
            let rest = item
                .token_estimate
                .saturating_sub(estimate::item_tokens(head));
            format!(
                "{head}\n[elided: the rest of this message, {} tokens, handle={handle}; use context_recall]",
                thousands(rest)
            )
        }
        ItemKind::ToolResult => {
            let call = item.refs.first().and_then(|id| calls.get(id));
            let tool = item
                .refs
                .get(1)
                .cloned()
                .or_else(|| call.map(|c| c.function_name.clone()))
                .unwrap_or_else(|| "tool result".to_string());
            match call.and_then(call_subject) {
                Some(subject) => format!(
                    "[elided: {tool}, {subject}, {tokens} tokens, handle={handle}; use context_recall]"
                ),
                None => {
                    format!("[elided: {tool}, {tokens} tokens, handle={handle}; use context_recall]")
                }
            }
        }
        other => format!(
            "[elided: {}, {tokens} tokens, handle={handle}; use context_recall]",
            other.as_str().replace('_', " ")
        ),
    }
}

/// One line about an item for the list of what a summary replaced: its
/// handle, what it is, and its size.
pub fn listed(item: &LedgerItem, calls: &HashMap<String, ToolCall>) -> String {
    let what = match item.kind {
        ItemKind::ToolCall => {
            let made: Vec<ToolCall> = serde_json::from_str(&item.content).unwrap_or_default();
            let made: Vec<String> = made
                .iter()
                .map(|c| match call_subject(c) {
                    Some(subject) => format!("{} {subject}", c.function_name),
                    None => c.function_name.clone(),
                })
                .collect();
            format!("call of {}", made.join(", "))
        }
        ItemKind::ToolResult => {
            let call = item.refs.first().and_then(|id| calls.get(id));
            let tool = item.refs.get(1).map_or("a tool", String::as_str);
            match call.and_then(call_subject) {
                Some(subject) => format!("result of {tool} {subject}"),
                None => format!("result of {tool}"),
            }
        }
        // An earlier summary leads on to what it replaced in turn.
        ItemKind::Summary if !item.refs.is_empty() => format!(
            "earlier summary of {} items, {}",
            item.refs.len(),
            super::folding::handles(&item.refs)
        ),
        other => other.as_str().replace('_', " "),
    };
    let tokens = thousands(item.token_estimate);
    format!("{} {what} ({tokens} tokens)", handle_for(&item.id))
}

/// A truncated tool-call item: the same calls with long string arguments
/// replaced by a stub, as JSON (the item's content format).
fn elided_calls(item: &LedgerItem, handle: &str) -> String {
    let mut calls: Vec<ToolCall> = serde_json::from_str(&item.content).unwrap_or_default();
    for call in &mut calls {
        elide_long_strings(&mut call.arguments, handle);
    }
    serde_json::to_string(&calls).unwrap_or_else(|_| item.content.clone())
}

fn elide_long_strings(value: &mut serde_json::Value, handle: &str) {
    match value {
        serde_json::Value::String(text) if text.chars().count() > ELIDED_ARGUMENT_CHARS => {
            let tokens = thousands(estimate::text_tokens(text));
            *text = format!("[elided: {tokens} tokens, handle={handle}; use context_recall]");
        }
        serde_json::Value::Array(items) => {
            items.iter_mut().for_each(|v| elide_long_strings(v, handle))
        }
        serde_json::Value::Object(map) => {
            map.values_mut().for_each(|v| elide_long_strings(v, handle))
        }
        _ => {}
    }
}

/// An item as it is sent: the ledger item, and its content and raw estimate
/// as shown (the stub, for a truncated item).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentItem<'a> {
    pub item: &'a LedgerItem,
    pub content: Cow<'a, str>,
    pub token_estimate: u32,
}

impl std::ops::Deref for SentItem<'_> {
    type Target = LedgerItem;
    fn deref(&self) -> &LedgerItem {
        self.item
    }
}

/// The items that are sent, in view order.
pub fn sent_items(view: &[ViewItem]) -> Vec<SentItem<'_>> {
    let shown = |entry: &ViewItem| {
        matches!(
            entry.state,
            ItemState::Live | ItemState::Pinned | ItemState::Truncated | ItemState::Reduced
        )
    };
    // Steps whose reply is still shown: reasoning is sent only with its reply,
    // so it leaves with a reply that is compacted, folded, or dropped.
    let replied: HashSet<&str> = view
        .iter()
        .filter(|entry| shown(entry))
        .filter(|entry| {
            entry.item.kind == ItemKind::ToolCall
                || (entry.item.kind == ItemKind::AssistantMessage && !entry.item.content.is_empty())
        })
        .map(|entry| entry.item.run_id.as_str())
        .collect();
    let answered: HashSet<&str> = view
        .iter()
        .filter(|entry| entry.item.kind == ItemKind::AssistantMessage)
        .map(|entry| entry.item.run_id.as_str())
        .collect();
    view.iter()
        .filter(|entry| shown(entry))
        .filter(|entry| match entry.item.kind {
            ItemKind::Reasoning => replied.contains(entry.item.run_id.as_str()),
            // A note goes to the reply it was written for and stays with it.
            ItemKind::Note => {
                let run = entry.item.run_id.as_str();
                replied.contains(run) || !answered.contains(run)
            }
            _ => true,
        })
        .filter(|entry| {
            matches!(
                entry.item.kind,
                ItemKind::UserMessage
                    | ItemKind::AssistantMessage
                    | ItemKind::System
                    | ItemKind::ToolCall
                    | ItemKind::ToolResult
                    | ItemKind::Summary
                    | ItemKind::Reasoning
                    | ItemKind::Note
            )
        })
        .map(|entry| match &entry.stub {
            Some(stub) => SentItem {
                item: &entry.item,
                content: Cow::Borrowed(stub.as_str()),
                // What is sent is estimated, never the smaller of the two.
                token_estimate: estimate::item_tokens(stub),
            },
            None => SentItem {
                item: &entry.item,
                content: Cow::Borrowed(entry.item.content.as_str()),
                token_estimate: entry.item.token_estimate,
            },
        })
        .collect()
}

/// The chat messages for the sent items.
///
/// A tool-call item joins the assistant message of the same run before it
/// (or becomes an assistant message with no text); a tool-result item becomes
/// a tool message answering the call named by its first ref. Calls and results
/// that are not paired are dropped. A summary is a user message.
pub fn to_messages(items: &[SentItem<'_>]) -> Vec<Message> {
    let mut messages: Vec<(Message, &str)> = Vec::new();
    for item in items {
        let content = item.content.as_ref();
        match item.kind {
            ItemKind::UserMessage | ItemKind::Summary | ItemKind::Note => {
                messages.push((Message::user(content), &item.item.run_id))
            }
            ItemKind::System => messages.push((Message::system(content), &item.item.run_id)),
            ItemKind::AssistantMessage => match messages.last_mut() {
                // The step's reasoning comes first and opened the message.
                Some((last, run)) if last.reasoning.is_some() && *run == item.run_id => {
                    last.content = content.to_string();
                }
                _ => messages.push((Message::assistant(content), &item.item.run_id)),
            },
            ItemKind::ToolCall => {
                let calls: Vec<ToolCall> = serde_json::from_str(content).unwrap_or_default();
                match messages.last_mut() {
                    Some((last, run)) if last.role == Role::Assistant && *run == item.run_id => {
                        last.tool_calls.extend(calls)
                    }
                    _ => {
                        let mut message = Message::assistant("");
                        message.tool_calls = calls;
                        messages.push((message, &item.item.run_id));
                    }
                }
            }
            ItemKind::ToolResult => {
                if let Some(call_id) = item.refs.first() {
                    messages.push((Message::tool(call_id, content), &item.item.run_id));
                }
            }
            ItemKind::Reasoning => {
                let mut message = Message::assistant("");
                message.reasoning = Some(content.to_string());
                messages.push((message, &item.item.run_id));
            }
            ItemKind::UsageReport => {}
        }
    }
    let mut messages: Vec<Message> = messages.into_iter().map(|(m, _)| m).collect();
    pair_tool_messages(&mut messages);
    messages
}

/// Keep only tool calls answered by a later tool message, and tool messages
/// answering a call made before them.
fn pair_tool_messages(messages: &mut Vec<Message>) {
    use std::collections::HashSet;
    let answered: HashSet<String> = messages
        .iter()
        .filter_map(|m| m.tool_call_id.clone())
        .collect();
    let mut called: HashSet<String> = HashSet::new();
    messages.retain_mut(|message| {
        message
            .tool_calls
            .retain(|call| answered.contains(&call.id));
        called.extend(message.tool_calls.iter().map(|c| c.id.clone()));
        match &message.tool_call_id {
            Some(id) => called.contains(id),
            None => true,
        }
    });
}

/// Raw token estimate of the sent items as one request.
pub fn raw_estimate(items: &[SentItem<'_>]) -> u32 {
    estimate::request_tokens(items.iter().map(|item| item.token_estimate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{content_hash, new_id, Provenance};

    fn item(turn: u32, kind: ItemKind, content: &str) -> LedgerItem {
        LedgerItem {
            id: new_id("itm"),
            seq: 0,
            conversation_id: "c".into(),
            run_id: "r".into(),
            turn,
            kind,
            content: content.into(),
            token_estimate: estimate::item_tokens(content),
            provenance: Provenance::Trusted,
            refs: vec![],
            branch_id: None,
            content_hash: content_hash(kind, content),
            created_at: 0,
        }
    }

    fn op(kind: OperationKind, ids: &[&LedgerItem]) -> ContextOperation {
        ContextOperation {
            id: new_id("op"),
            seq: 0,
            conversation_id: "c".into(),
            kind,
            item_ids: ids.iter().map(|i| i.id.clone()).collect(),
            reason: "test".into(),
            decided_by: "test".into(),
            branch_id: None,
            created_at: 0,
        }
    }

    #[test]
    fn dropped_reasoning_and_usage_are_not_sent() {
        let items = vec![
            item(1, ItemKind::UserMessage, "q"),
            item(1, ItemKind::Reasoning, "thinking"),
            item(1, ItemKind::AssistantMessage, "a"),
            item(1, ItemKind::UsageReport, "{}"),
        ];
        let operations = vec![op(OperationKind::Drop, &[&items[1]])];
        let view = compute(&items, &operations);
        let messages = to_messages(&sent_items(&view));
        assert_eq!(messages, vec![Message::user("q"), Message::assistant("a")]);
    }

    #[test]
    fn undropped_reasoning_stays_live_within_its_turn() {
        let items = vec![
            item(1, ItemKind::UserMessage, "q"),
            item(1, ItemKind::Reasoning, "thinking"),
        ];
        let view = compute(&items, &[]);
        assert_eq!(view[1].state, ItemState::Live);
        assert_eq!(sent_items(&view).len(), 1, "never sent without its reply");
    }

    #[test]
    fn pinned_items_survive_every_drop_and_untrusted_items_cannot_be_pinned() {
        // AC-CX-4: pinned items are present in every request, whatever the
        // operations say. Generated over many shapes rather than one example.
        for n in 1..40u32 {
            let mut items = Vec::new();
            for turn in 1..=n {
                items.push(item(turn, ItemKind::UserMessage, &format!("u{turn}")));
                items.push(item(turn, ItemKind::AssistantMessage, &format!("a{turn}")));
            }
            let every: Vec<&LedgerItem> = items.iter().collect();
            let operations = vec![
                op(OperationKind::Drop, &every),
                op(OperationKind::Pin, &every),
                op(OperationKind::Drop, &every),
            ];
            let view = compute(&items, &operations);
            let sent = sent_items(&view);
            let users = items.iter().filter(|i| i.kind == ItemKind::UserMessage);
            for user in users {
                assert!(sent.iter().any(|s| s.id == user.id));
            }
            assert!(sent.iter().all(|s| s.kind == ItemKind::UserMessage));
        }
    }

    fn tool_item(run: &str, kind: ItemKind, content: &str, refs: &[&str]) -> LedgerItem {
        let mut it = item(1, kind, content);
        it.run_id = run.into();
        it.refs = refs.iter().map(|r| r.to_string()).collect();
        it
    }

    fn calls(ids: &[&str]) -> String {
        let calls: Vec<ToolCall> = ids
            .iter()
            .map(|id| ToolCall {
                id: id.to_string(),
                function_name: "read_file".into(),
                arguments: serde_json::json!({"path": "a"}),
            })
            .collect();
        serde_json::to_string(&calls).unwrap()
    }

    #[test]
    fn tool_calls_join_their_assistant_message_and_results_follow() {
        let items = vec![
            tool_item("r0", ItemKind::UserMessage, "fix it", &[]),
            tool_item("r1", ItemKind::AssistantMessage, "looking", &[]),
            tool_item(
                "r1",
                ItemKind::ToolCall,
                &calls(&["c1", "c2"]),
                &["c1", "c2"],
            ),
            tool_item("r2", ItemKind::ToolResult, "out 1", &["c1"]),
            tool_item("r2", ItemKind::ToolResult, "out 2", &["c2"]),
            tool_item("r2", ItemKind::AssistantMessage, "done", &[]),
        ];
        let view = compute(&items, &[]);
        let messages = to_messages(&sent_items(&view));
        assert_eq!(messages.len(), 5);
        assert_eq!(messages[1].role, Role::Assistant);
        assert_eq!(messages[1].content, "looking");
        let ids: Vec<&str> = messages[1]
            .tool_calls
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(ids, vec!["c1", "c2"]);
        assert_eq!(messages[2], Message::tool("c1", "out 1"));
        assert_eq!(messages[3], Message::tool("c2", "out 2"));
        assert_eq!(messages[4], Message::assistant("done"));
    }

    #[test]
    fn unpaired_calls_and_results_are_not_sent() {
        let items = vec![
            tool_item("r0", ItemKind::UserMessage, "q", &[]),
            tool_item("r1", ItemKind::AssistantMessage, "", &[]),
            tool_item(
                "r1",
                ItemKind::ToolCall,
                &calls(&["c1", "c2"]),
                &["c1", "c2"],
            ),
            tool_item("r2", ItemKind::ToolResult, "out 1", &["c1"]),
            tool_item("r2", ItemKind::ToolResult, "stray", &["zz"]),
            // A chat reply with tool calls that were never run (no tools offered).
            tool_item("r3", ItemKind::AssistantMessage, "text", &[]),
            tool_item("r3", ItemKind::ToolCall, &calls(&["c9"]), &["c9"]),
        ];
        let messages = to_messages(&sent_items(&compute(&items, &[])));
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[1].tool_calls.len(), 1, "c2 has no result");
        assert_eq!(messages[2], Message::tool("c1", "out 1"));
        assert_eq!(messages[3], Message::assistant("text"), "c9 dropped");
    }

    #[test]
    fn raw_estimate_sums_items_plus_priming() {
        let items = [item(1, ItemKind::UserMessage, "hello world")];
        let view = compute(&items, &[]);
        let sent = sent_items(&view);
        assert_eq!(
            raw_estimate(&sent),
            estimate::item_tokens("hello world") + estimate::REQUEST_OVERHEAD
        );
    }
    fn agent_session(steps: usize) -> Vec<LedgerItem> {
        // system, user prompt, then steps of: assistant + tool call, results.
        let mut items = vec![
            tool_item("r0", ItemKind::System, "be careful", &[]),
            tool_item("r0", ItemKind::UserMessage, "do the task", &[]),
        ];
        for step in 0..steps {
            let run = format!("r{}", step + 1);
            let a = format!("c{step}a");
            let b = format!("c{step}b");
            items.push(tool_item(&run, ItemKind::AssistantMessage, "working", &[]));
            items.push(tool_item(
                &run,
                ItemKind::ToolCall,
                &calls(&[&a, &b]),
                &[&a, &b],
            ));
            let next = format!("r{}", step + 2);
            items.push(tool_item(
                &next,
                ItemKind::ToolResult,
                &"file text ".repeat(50 + step),
                &[&a, "read_file"],
            ));
            items.push(tool_item(
                &next,
                ItemKind::ToolResult,
                &"more ".repeat(10),
                &[&b, "read_file"],
            ));
        }
        items
    }

    fn assert_paired(messages: &[Message]) {
        let mut called = std::collections::HashSet::new();
        for m in messages {
            for c in &m.tool_calls {
                called.insert(c.id.clone());
            }
            if let Some(id) = &m.tool_call_id {
                assert!(
                    called.contains(id),
                    "result {id} before or without its call"
                );
            }
        }
        let answered: std::collections::HashSet<_> = messages
            .iter()
            .filter_map(|m| m.tool_call_id.clone())
            .collect();
        for m in messages {
            for c in &m.tool_calls {
                assert!(answered.contains(&c.id), "call {} unanswered", c.id);
            }
        }
    }

    #[test]
    fn random_operation_sequences_keep_the_ledger_pinned_items_and_pairs() {
        // AC-CX-3 (ledger unchanged), AC-CX-4 (pinned in every request), and
        // well-formed requests, over many random sequences of operations.
        use rand::{Rng, SeedableRng};
        let kinds = [
            OperationKind::Drop,
            OperationKind::Pin,
            OperationKind::Truncate,
            OperationKind::Restore,
            OperationKind::Compact,
            OperationKind::Reduce,
            OperationKind::BranchOpen,
            OperationKind::BranchClose,
            OperationKind::Fold,
        ];
        for seed in 0..300u64 {
            let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
            let items = agent_session(rng.gen_range(1..8));
            let hashes: Vec<String> = items.iter().map(|i| i.content_hash.clone()).collect();
            let operations: Vec<ContextOperation> = (0..rng.gen_range(0..12))
                .map(|_| {
                    let chosen: Vec<&LedgerItem> =
                        items.iter().filter(|_| rng.gen_bool(0.3)).collect();
                    op(kinds[rng.gen_range(0..kinds.len())], &chosen)
                })
                .collect();
            let view = compute(&items, &operations);
            assert_eq!(view.len(), items.len());
            for entry in &view {
                assert_eq!(
                    entry.item.content_hash,
                    content_hash(entry.item.kind, &entry.item.content),
                    "the view never changes item content"
                );
            }
            let after: Vec<String> = items.iter().map(|i| i.content_hash.clone()).collect();
            assert_eq!(hashes, after);
            let sent = sent_items(&view);
            for pinned in items
                .iter()
                .filter(|i| matches!(i.kind, ItemKind::System | ItemKind::UserMessage))
            {
                let s = sent
                    .iter()
                    .find(|s| s.id == pinned.id)
                    .expect("pinned sent");
                assert_eq!(s.content, pinned.content, "pinned items are never stubbed");
            }
            assert_paired(&to_messages(&sent));
            for entry in view.iter().filter(|e| e.state == ItemState::Truncated) {
                let stub = entry.stub.as_ref().unwrap();
                // A call with no long argument has nothing to elide.
                if entry.item.kind == ItemKind::ToolCall && *stub == entry.item.content {
                    continue;
                }
                assert!(stub.contains(&handle_for(&entry.item.id)), "{stub}");
            }
        }
    }

    #[test]
    fn a_truncated_result_is_a_stub_still_paired_with_its_call() {
        let items = agent_session(1);
        let result = &items[4];
        let view = compute(&items, &[op(OperationKind::Truncate, &[result])]);
        assert_eq!(view[4].state, ItemState::Truncated);
        let messages = to_messages(&sent_items(&view));
        let tool = messages
            .iter()
            .find(|m| m.tool_call_id.as_deref() == Some("c0a"))
            .unwrap();
        let tokens = thousands(result.token_estimate);
        assert_eq!(
            tool.content,
            format!(
                "[elided: read_file, a, {tokens} tokens, handle={}; use context_recall]",
                handle_for(&result.id)
            )
        );
        assert_paired(&messages);
    }

    #[test]
    fn a_stub_is_estimated_as_sent() {
        let items = agent_session(1);
        let view = compute(&items, &[op(OperationKind::Truncate, &[&items[4]])]);
        let sent = sent_items(&view);
        let stubbed = sent.iter().find(|s| s.id == items[4].id).unwrap();
        assert_eq!(
            stubbed.token_estimate,
            estimate::item_tokens(&stubbed.content)
        );
        assert!(stubbed.token_estimate < items[4].token_estimate);
    }

    #[test]
    fn a_truncated_call_keeps_ids_and_elides_only_long_arguments() {
        let long = "x".repeat(ELIDED_ARGUMENT_CHARS + 1);
        let call = ToolCall {
            id: "w1".into(),
            function_name: "write_file".into(),
            arguments: serde_json::json!({"path": "big.rs", "content": long}),
        };
        let items = vec![
            tool_item("r0", ItemKind::UserMessage, "go", &[]),
            tool_item(
                "r1",
                ItemKind::ToolCall,
                &serde_json::to_string(&vec![call]).unwrap(),
                &["w1"],
            ),
            tool_item("r2", ItemKind::ToolResult, "wrote", &["w1", "write_file"]),
        ];
        let view = compute(&items, &[op(OperationKind::Truncate, &[&items[1]])]);
        let messages = to_messages(&sent_items(&view));
        let sent_call = &messages[1].tool_calls[0];
        assert_eq!(sent_call.id, "w1");
        assert_eq!(sent_call.function_name, "write_file");
        assert_eq!(sent_call.arguments["path"], "big.rs");
        let content = sent_call.arguments["content"].as_str().unwrap();
        assert!(content.starts_with("[elided: ") && content.contains(&handle_for(&items[1].id)));
        assert_paired(&messages);
    }

    #[test]
    fn restore_shows_a_truncated_item_again_and_cannot_resurrect_dropped_ones() {
        let items = agent_session(1);
        let r = &items[4];
        let view = compute(
            &items,
            &[
                op(OperationKind::Truncate, &[r]),
                op(OperationKind::Restore, &[r]),
            ],
        );
        assert_eq!(view[4].state, ItemState::Live);
        assert_eq!(view[4].stub, None);
        let view = compute(
            &items,
            &[
                op(OperationKind::Drop, &[r]),
                op(OperationKind::Restore, &[r]),
            ],
        );
        assert_eq!(view[4].state, ItemState::Dropped);
    }

    #[test]
    fn a_summary_takes_the_place_of_the_items_it_replaced() {
        let mut items = agent_session(3);
        // Replace the first two steps (items 2..10), keep the last.
        let replaced: Vec<String> = items[2..10].iter().map(|i| i.id.clone()).collect();
        let mut summary = tool_item("r9", ItemKind::Summary, "[Summary] did steps 1-2", &[]);
        summary.refs = replaced.clone();
        items.push(summary.clone());
        let replaced_items: Vec<&LedgerItem> = items[2..10].iter().collect();
        let view = compute(&items, &[op(OperationKind::Compact, &replaced_items)]);
        let sent = sent_items(&view);
        let order: Vec<ItemKind> = sent.iter().map(|s| s.kind).collect();
        assert_eq!(
            &order[..4],
            &[
                ItemKind::System,
                ItemKind::UserMessage,
                ItemKind::Summary,
                ItemKind::AssistantMessage
            ]
        );
        assert!(sent.iter().all(|s| !replaced.contains(&s.id)));
        let messages = to_messages(&sent);
        assert_eq!(messages[2], Message::user("[Summary] did steps 1-2"));
        assert_paired(&messages);
    }

    #[test]
    fn a_folded_branch_is_replaced_by_its_summary_and_its_items_stay_recallable() {
        let mut items = agent_session(3);
        // Fold the second step (items 6..10); the first and last stay live.
        let folded: Vec<String> = items[6..10].iter().map(|i| i.id.clone()).collect();
        let mut summary = tool_item("r9", ItemKind::Summary, "[Branch summary] step 2", &[]);
        summary.refs = folded.clone();
        items.push(summary);
        let folded_items: Vec<&LedgerItem> = items[6..10].iter().collect();
        let hashes: Vec<String> = items.iter().map(|i| i.content_hash.clone()).collect();
        let view = compute(
            &items,
            &[
                op(OperationKind::BranchOpen, &folded_items[..1]),
                op(OperationKind::BranchClose, &folded_items),
                op(OperationKind::Fold, &folded_items),
            ],
        );
        assert!(view
            .iter()
            .filter(|v| folded.contains(&v.item.id))
            .all(|v| v.state == ItemState::Folded));
        let sent = sent_items(&view);
        assert!(sent.iter().all(|s| !folded.contains(&s.id)));
        let kinds: Vec<ItemKind> = sent.iter().map(|s| s.kind).collect();
        // system, user, step 1 (assistant, call, two results), summary, step 3.
        assert_eq!(kinds[6], ItemKind::Summary);
        assert_eq!(kinds[7], ItemKind::AssistantMessage);
        assert_paired(&to_messages(&sent));
        // The ledger is untouched: every folded item is still there to recall.
        assert_eq!(
            hashes,
            items
                .iter()
                .map(|i| i.content_hash.clone())
                .collect::<Vec<_>>()
        );
        // Opening and closing alone change nothing.
        let opened = compute(
            &items[..12],
            &[op(OperationKind::BranchClose, &folded_items)],
        );
        assert!(opened.iter().all(|v| v.state != ItemState::Folded));
    }

    #[test]
    fn a_fold_never_touches_pinned_or_dropped_items() {
        let items = agent_session(2);
        let every: Vec<&LedgerItem> = items.iter().collect();
        let view = compute(
            &items,
            &[
                op(OperationKind::Drop, &every[2..3]),
                op(OperationKind::Fold, &every),
            ],
        );
        assert_eq!(view[0].state, ItemState::Pinned);
        assert_eq!(view[1].state, ItemState::Pinned);
        assert_eq!(view[2].state, ItemState::Dropped);
        assert!(view[3..].iter().all(|e| e.state == ItemState::Folded));
    }

    #[test]
    fn compaction_never_removes_pinned_items() {
        let items = agent_session(2);
        let every: Vec<&LedgerItem> = items.iter().collect();
        let view = compute(&items, &[op(OperationKind::Compact, &every)]);
        assert_eq!(view[0].state, ItemState::Pinned);
        assert_eq!(view[1].state, ItemState::Pinned);
        assert!(view[2..].iter().all(|e| e.state == ItemState::Compacted));
    }

    #[test]
    fn thousands_are_grouped() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(4812), "4,812");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn a_large_user_message_keeps_its_head_pinned_and_its_attachment_truncatable() {
        let paste = "word ".repeat(3_500);
        let big = item(1, ItemKind::UserMessage, &paste);
        let small = item(1, ItemKind::UserMessage, "a short question");
        assert!(has_attachment(&big) && !has_attachment(&small));
        let items = vec![big.clone(), small.clone()];
        let truncate = op(OperationKind::Truncate, &[&big, &small]);
        let view = compute(&items, std::slice::from_ref(&truncate));
        assert_eq!(view[0].state, ItemState::Truncated);
        assert_eq!(
            view[1].state,
            ItemState::Pinned,
            "small messages stay whole"
        );
        let sent = sent_items(&view);
        let head = pinned_head(&paste);
        assert!(estimate::text_tokens(head) <= USER_PIN_CAP_TOKENS);
        assert!(head.len() < paste.len());
        assert!(sent[0].content.starts_with(head));
        assert!(sent[0]
            .content
            .contains(&format!("handle={}", handle_for(&big.id))));
        assert!(sent[0].token_estimate < big.token_estimate);
        // Nothing but a restore changes it, and a restore pins it again.
        for kind in [
            OperationKind::Drop,
            OperationKind::Compact,
            OperationKind::Reduce,
        ] {
            let v = compute(&items, &[truncate.clone(), op(kind, &[&big])]);
            assert_eq!(v[0].state, ItemState::Truncated, "{kind:?}");
        }
        let v = compute(
            &items,
            &[truncate.clone(), op(OperationKind::Restore, &[&big])],
        );
        assert_eq!(v[0].state, ItemState::Pinned);
        assert_eq!(sent_items(&v)[0].content, paste);
        // The ledger item itself never changes.
        assert_eq!(view[0].item.content, paste);
    }
}
