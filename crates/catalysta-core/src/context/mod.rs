//! The context ledger, the working-context view, and the request budget.
//!
//! * [`LedgerItem`] / [`LedgerStore`]: the append-only, immutable record of every
//!   item in a conversation (`CX-1`). Stores have no update or delete, and the
//!   SQLite tables reject both with triggers.
//! * [`view`]: the working context computed from the ledger and its context
//!   operations (`CX-2`, `CX-9`, `PR-7`).
//! * [`estimate`], [`budget`], [`calibration`]: token estimation, the input
//!   budget, and the per-profile calibration factor (`CX-6`, `CX-8`, `PR-10`).
//! * [`pipeline`]: one chat turn through the request queue and the preflight
//!   guard (`ARCH-7`, `CX-8`).
//!
//! The ledger is separate from the application event log (decision D-029): the
//! event log records application events; the ledger records conversation
//! content and is what requests are built from.

pub mod branch;
pub mod budget;
pub mod calibration;
pub mod compaction;
pub mod estimate;
pub mod folding;
pub mod pipeline;
pub mod policy;
pub mod pressure;
pub mod reasoning;
pub mod segmentation;
pub mod store;
pub mod todo;
pub mod truncation;
pub mod view;

use serde::{Deserialize, Serialize};

pub use store::{LedgerStore, MemoryLedgerStore, NewOperation, SqliteLedgerStore};

/// What a ledger item records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    /// A message the user sent.
    UserMessage,
    /// The assistant's reply text.
    AssistantMessage,
    /// The assistant's reasoning ("thinking") text, kept apart from the reply.
    Reasoning,
    /// A system or mode instruction.
    System,
    /// Tool calls the assistant requested (produced from PB-015).
    ToolCall,
    /// A tool's result (produced from PB-015).
    ToolResult,
    /// Token usage the endpoint reported for a request (`PR-10`). Never sent.
    UsageReport,
    /// A digest that replaces earlier items in the view: a compaction
    /// (`CX-7`) or a folded branch (`CX-4`). Its refs are the ids of the items
    /// it replaced.
    Summary,
    /// A short hint from the harness to the agent, such as that it is going in
    /// circles (D-100). Sent as a user message after the tool results it is
    /// about, and never pinned.
    Note,
}

impl ItemKind {
    /// The stored spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            ItemKind::UserMessage => "user_message",
            ItemKind::AssistantMessage => "assistant_message",
            ItemKind::Reasoning => "reasoning",
            ItemKind::System => "system",
            ItemKind::ToolCall => "tool_call",
            ItemKind::ToolResult => "tool_result",
            ItemKind::UsageReport => "usage_report",
            ItemKind::Summary => "summary",
            ItemKind::Note => "note",
        }
    }

    /// Parse the stored spelling.
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "user_message" => ItemKind::UserMessage,
            "assistant_message" => ItemKind::AssistantMessage,
            "reasoning" => ItemKind::Reasoning,
            "system" => ItemKind::System,
            "tool_call" => ItemKind::ToolCall,
            "tool_result" => ItemKind::ToolResult,
            "usage_report" => ItemKind::UsageReport,
            "summary" => ItemKind::Summary,
            "note" => ItemKind::Note,
            _ => return None,
        })
    }
}

/// Whether an item's content came from a trusted source (`CX-1`, `PI-7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    /// The user, the app, or a trusted instruction file.
    Trusted,
    /// Model output or tool output.
    Untrusted,
}

/// One immutable ledger item. Serialized in camelCase for the frontend.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerItem {
    /// Stable identifier (`itm_…`).
    pub id: String,
    /// Position in the ledger; assigned by the store, strictly increasing.
    pub seq: u64,
    /// The conversation the item belongs to.
    pub conversation_id: String,
    /// The run (one request/response cycle) that produced the item.
    pub run_id: String,
    /// The turn number: each user message starts a new turn.
    pub turn: u32,
    /// What the item records.
    pub kind: ItemKind,
    /// The text content (JSON text for tool calls and usage reports).
    pub content: String,
    /// Raw (uncalibrated) token estimate of the item as a request message.
    pub token_estimate: u32,
    /// Trust of the content.
    pub provenance: Provenance,
    /// References such as a tool call id or a file path.
    #[serde(default)]
    pub refs: Vec<String>,
    /// Unused: branch membership is recorded by `branch_open`/`branch_close`
    /// operations, because harness segmentation (`CX-3`) decides it after
    /// the items are appended (D-064). Kept for model-declared branches.
    #[serde(default)]
    pub branch_id: Option<String>,
    /// Hash of kind and content, to prove items never change (AC-CX-3).
    pub content_hash: String,
    /// Creation time, milliseconds since the Unix epoch.
    pub created_at: i64,
}

/// A new item, before the store assigns `id`, `seq`, hash, and time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewItem {
    pub conversation_id: String,
    pub run_id: String,
    pub turn: u32,
    pub kind: ItemKind,
    pub content: String,
    pub token_estimate: u32,
    pub provenance: Provenance,
    pub refs: Vec<String>,
}

impl NewItem {
    /// A new item with the given kind and content; the estimate is computed
    /// with [`estimate::item_tokens`].
    pub fn new(
        conversation_id: &str,
        run_id: &str,
        turn: u32,
        kind: ItemKind,
        content: impl Into<String>,
    ) -> Self {
        let content = content.into();
        let provenance = match kind {
            ItemKind::UserMessage | ItemKind::System | ItemKind::UsageReport | ItemKind::Note => {
                Provenance::Trusted
            }
            _ => Provenance::Untrusted,
        };
        Self {
            conversation_id: conversation_id.to_string(),
            run_id: run_id.to_string(),
            turn,
            kind,
            token_estimate: estimate::item_tokens(&content),
            content,
            provenance,
            refs: Vec::new(),
        }
    }
}

/// A conversation: the unit a ledger belongs to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub created_at: i64,
}

/// The kind of a context operation (`CX-2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    /// Exclude items from the view; they stay in the ledger.
    Drop,
    /// Protect items from removal.
    Pin,
    /// Show items as a `CX-5b` stub with a handle (`CX-5`).
    Truncate,
    /// Show truncated or reduced items in full again (the recall hold,
    /// `CX-5c`).
    Restore,
    /// Show command output as its exit code, error lines, and tail, with a
    /// handle (`CX-5` (g)).
    Reduce,
    /// Replace items with a summary item (`CX-7`); recorded together with the
    /// summary by [`LedgerStore::append_compaction`].
    Compact,
    /// Open a branch (`CX-3`) over its first items; the operation's
    /// `branch_id` names the branch. Changes no item's state.
    BranchOpen,
    /// Close a branch with its outcome and full membership (`CX-3`). Changes
    /// no item's state.
    BranchClose,
    /// Replace a closed branch's items with a summary item (`CX-4`); recorded
    /// together with the summary by [`LedgerStore::append_compaction`].
    Fold,
}

impl OperationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            OperationKind::Drop => "drop",
            OperationKind::Pin => "pin",
            OperationKind::Truncate => "truncate",
            OperationKind::Restore => "restore",
            OperationKind::Compact => "compact",
            OperationKind::Reduce => "reduce",
            OperationKind::BranchOpen => "branch_open",
            OperationKind::BranchClose => "branch_close",
            OperationKind::Fold => "fold",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "drop" => Some(OperationKind::Drop),
            "pin" => Some(OperationKind::Pin),
            "truncate" => Some(OperationKind::Truncate),
            "restore" => Some(OperationKind::Restore),
            "compact" => Some(OperationKind::Compact),
            "reduce" => Some(OperationKind::Reduce),
            "branch_open" => Some(OperationKind::BranchOpen),
            "branch_close" => Some(OperationKind::BranchClose),
            "fold" => Some(OperationKind::Fold),
            _ => None,
        }
    }
}

/// A persisted, auditable change to how items appear in the view (`CX-2`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextOperation {
    pub id: String,
    pub seq: u64,
    pub conversation_id: String,
    pub kind: OperationKind,
    pub item_ids: Vec<String>,
    /// Why the operation was applied.
    pub reason: String,
    /// What decided it (for example `harness:PR-7`).
    pub decided_by: String,
    /// The branch a `branch_open`, `branch_close`, or `fold` operation is
    /// about (`brn_…`); `None` for every other kind.
    #[serde(default)]
    pub branch_id: Option<String>,
    pub created_at: i64,
}

/// A stable 64-bit FNV-1a hash of an item's kind and content, as hex.
///
/// Used to prove that ledger content is unchanged (AC-CX-3), not for security.
pub fn content_hash(kind: ItemKind, content: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in kind.as_str().bytes().chain([0u8]).chain(content.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The handle a stub shows for a ledger item (`CX-5b`): `ctx_` plus the
/// item id's random part, so `context_recall` can find the item.
pub fn handle_for(item_id: &str) -> String {
    format!("ctx_{}", item_id.strip_prefix("itm_").unwrap_or(item_id))
}

/// The ledger item id a `ctx_` handle names, if it is one.
pub fn item_id_for_handle(handle: &str) -> Option<String> {
    handle
        .trim()
        .strip_prefix("ctx_")
        .filter(|rest| !rest.is_empty())
        .map(|rest| format!("itm_{rest}"))
}

/// A new random identifier with the given prefix.
pub fn new_id(prefix: &str) -> String {
    use rand::RngCore;
    format!("{prefix}_{:016x}", rand::thread_rng().next_u64())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_round_trip_to_item_ids() {
        let id = new_id("itm");
        let handle = handle_for(&id);
        assert!(handle.starts_with("ctx_"));
        assert_eq!(item_id_for_handle(&handle), Some(id));
        assert_eq!(item_id_for_handle("blob_ab"), None);
        assert_eq!(item_id_for_handle("ctx_"), None);
    }

    #[test]
    fn new_kinds_round_trip() {
        assert_eq!(
            ItemKind::parse(ItemKind::Summary.as_str()),
            Some(ItemKind::Summary)
        );
        for kind in [
            OperationKind::Truncate,
            OperationKind::Restore,
            OperationKind::Compact,
            OperationKind::Reduce,
            OperationKind::BranchOpen,
            OperationKind::BranchClose,
            OperationKind::Fold,
        ] {
            assert_eq!(OperationKind::parse(kind.as_str()), Some(kind));
        }
    }

    #[test]
    fn content_hash_is_stable_and_kind_sensitive() {
        let a = content_hash(ItemKind::UserMessage, "hello");
        assert_eq!(a, content_hash(ItemKind::UserMessage, "hello"));
        assert_ne!(a, content_hash(ItemKind::AssistantMessage, "hello"));
        assert_ne!(a, content_hash(ItemKind::UserMessage, "hello!"));
    }

    #[test]
    fn item_kind_round_trips_through_its_spelling() {
        for kind in [
            ItemKind::UserMessage,
            ItemKind::AssistantMessage,
            ItemKind::Reasoning,
            ItemKind::System,
            ItemKind::ToolCall,
            ItemKind::ToolResult,
            ItemKind::UsageReport,
        ] {
            assert_eq!(ItemKind::parse(kind.as_str()), Some(kind));
        }
    }

    #[test]
    fn model_output_is_untrusted_and_user_input_trusted() {
        let user = NewItem::new("c", "r", 1, ItemKind::UserMessage, "hi");
        let reply = NewItem::new("c", "r", 1, ItemKind::AssistantMessage, "hi");
        assert_eq!(user.provenance, Provenance::Trusted);
        assert_eq!(reply.provenance, Provenance::Untrusted);
    }
}
