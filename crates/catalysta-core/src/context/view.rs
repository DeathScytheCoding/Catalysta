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
//! * Tool calls and results are not produced until PB-015 and are not sent yet.

use serde::{Deserialize, Serialize};

use super::{estimate, ContextOperation, ItemKind, LedgerItem, OperationKind};
use crate::conversation::models::Role;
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
        ItemKind::UsageReport | ItemKind::ToolCall | ItemKind::ToolResult => ItemState::Dropped,
        ItemKind::AssistantMessage | ItemKind::Reasoning => ItemState::Live,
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
                ItemKind::UserMessage | ItemKind::AssistantMessage | ItemKind::System
            )
        })
        .collect()
}

/// The chat messages for the sent items.
pub fn to_messages(items: &[&LedgerItem]) -> Vec<Message> {
    items
        .iter()
        .map(|item| Message {
            role: match item.kind {
                ItemKind::UserMessage => Role::User,
                ItemKind::System => Role::System,
                _ => Role::Assistant,
            },
            content: item.content.clone(),
        })
        .collect()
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
