//! The working-context view (`CX-1`, `CX-2`, `CX-9`, `PR-7`).
//!
//! The view is computed, never stored: every ledger item gets a state from its
//! kind, then the conversation's context operations are applied in order. Only
//! `live` and `pinned` items are sent.
//!
//! * User messages and system items are **pinned** (`CX-9`). A drop never removes
//!   a pinned item, and only those kinds can be pinned (`PI-7`).
//! * Usage reports are never sent.
//! * Reasoning is dropped by a recorded operation once its turn completes
//!   (`PR-7`); see [`super::pipeline`].
//! * Tool calls and results (from the agent loop, PB-024) are live. They are
//!   sent as an assistant message's `tool_calls` and `role: "tool"` messages;
//!   a call without a recorded result, or a result without its call, is left
//!   out so a request never carries an unpaired call.

use serde::{Deserialize, Serialize};

use super::{estimate, ContextOperation, ItemKind, LedgerItem, OperationKind};
use crate::conversation::models::{Role, ToolCall};
use crate::conversation::Message;

/// An item's state in the view (`CX-2`). Truncated and folded arrive with
/// PB-020 and PB-021.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemState {
    Live,
    Pinned,
    Dropped,
}

/// A ledger item with its view state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewItem {
    pub item: LedgerItem,
    pub state: ItemState,
}

fn default_state(kind: ItemKind) -> ItemState {
    match kind {
        ItemKind::UserMessage | ItemKind::System => ItemState::Pinned,
        ItemKind::UsageReport => ItemState::Dropped,
        ItemKind::AssistantMessage
        | ItemKind::Reasoning
        | ItemKind::ToolCall
        | ItemKind::ToolResult => ItemState::Live,
    }
}

/// Compute the view of `items` after applying `operations` in order.
pub fn compute(items: &[LedgerItem], operations: &[ContextOperation]) -> Vec<ViewItem> {
    let mut view: Vec<ViewItem> = items
        .iter()
        .map(|item| ViewItem {
            state: default_state(item.kind),
            item: item.clone(),
        })
        .collect();
    for operation in operations {
        for entry in view
            .iter_mut()
            .filter(|entry| operation.item_ids.contains(&entry.item.id))
        {
            entry.state = match (operation.kind, entry.state) {
                (_, ItemState::Pinned) => ItemState::Pinned,
                (OperationKind::Drop, _) => ItemState::Dropped,
                (OperationKind::Pin, state) => {
                    if matches!(entry.item.kind, ItemKind::UserMessage | ItemKind::System) {
                        ItemState::Pinned
                    } else {
                        state
                    }
                }
            };
        }
    }
    view
}

/// The items that are sent, in ledger order.
pub fn sent_items(view: &[ViewItem]) -> Vec<&LedgerItem> {
    view.iter()
        .filter(|entry| matches!(entry.state, ItemState::Live | ItemState::Pinned))
        .map(|entry| &entry.item)
        .filter(|item| {
            matches!(
                item.kind,
                ItemKind::UserMessage
                    | ItemKind::AssistantMessage
                    | ItemKind::System
                    | ItemKind::ToolCall
                    | ItemKind::ToolResult
            )
        })
        .collect()
}

/// The chat messages for the sent items.
///
/// A tool-call item joins the assistant message of the same run before it
/// (or becomes an assistant message with no text); a tool-result item becomes
/// a tool message answering the call named by its first ref. Calls and results
/// that are not paired are dropped.
pub fn to_messages(items: &[&LedgerItem]) -> Vec<Message> {
    let mut messages: Vec<(Message, &str)> = Vec::new();
    for item in items {
        match item.kind {
            ItemKind::UserMessage => messages.push((Message::user(&item.content), &item.run_id)),
            ItemKind::System => messages.push((Message::system(&item.content), &item.run_id)),
            ItemKind::AssistantMessage => {
                messages.push((Message::assistant(&item.content), &item.run_id))
            }
            ItemKind::ToolCall => {
                let calls: Vec<ToolCall> = serde_json::from_str(&item.content).unwrap_or_default();
                match messages.last_mut() {
                    Some((last, run)) if last.role == Role::Assistant && *run == item.run_id => {
                        last.tool_calls.extend(calls)
                    }
                    _ => {
                        let mut message = Message::assistant("");
                        message.tool_calls = calls;
                        messages.push((message, &item.run_id));
                    }
                }
            }
            ItemKind::ToolResult => {
                if let Some(call_id) = item.refs.first() {
                    messages.push((Message::tool(call_id, &item.content), &item.run_id));
                }
            }
            ItemKind::Reasoning | ItemKind::UsageReport => {}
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
pub fn raw_estimate(items: &[&LedgerItem]) -> u32 {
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
        let sent: Vec<&LedgerItem> = items.iter().collect();
        assert_eq!(
            raw_estimate(&sent),
            estimate::item_tokens("hello world") + estimate::REQUEST_OVERHEAD
        );
    }
}
