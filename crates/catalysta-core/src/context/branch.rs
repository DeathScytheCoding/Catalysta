//! Branches: spans of items that serve a sub-goal (`CX-3`).
//!
//! A branch's lifecycle is `open → closed(outcome) → folded`, and each step is
//! a persisted context operation, so branches are computed from the operation
//! list the same way the view is ([`branches`]):
//!
//! * `branch_open`: the operation's `branch_id` names the branch, its
//!   `item_ids` are the branch's first items, and its `reason` is
//!   [`OpenDetail`] as JSON (label and parent).
//! * `branch_close`: `item_ids` is the branch's full membership and `reason`
//!   is [`CloseDetail`] as JSON (outcome and a note).
//! * `fold`: `item_ids` are the items the branch's summary replaces; it is
//!   recorded with the summary item (`CX-4`).
//!
//! Opening and closing change no item's state; only a fold does (`view`).
//! Membership is recorded by operations rather than the ledger's `branch_id`
//! column because harness segmentation decides it after the items exist
//! (D-064).

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use super::store::NewOperation;
use super::{new_id, ContextOperation, OperationKind};

/// Branches nest at most this deep (`CX-3`): a top-level branch has depth 1.
pub const MAX_DEPTH: u8 = 3;

/// How a branch ended (`CX-3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Resolved,
    Abandoned,
    Failed,
    Superseded,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Resolved => "resolved",
            Outcome::Abandoned => "abandoned",
            Outcome::Failed => "failed",
            Outcome::Superseded => "superseded",
        }
    }
}

/// Where a branch is in its lifecycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "status", content = "outcome")]
pub enum Status {
    Open,
    Closed(Outcome),
    Folded(Outcome),
}

impl Status {
    /// The outcome, once closed.
    pub fn outcome(self) -> Option<Outcome> {
        match self {
            Status::Open => None,
            Status::Closed(o) | Status::Folded(o) => Some(o),
        }
    }
}

/// What a `branch_open` operation's `reason` holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenDetail {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

/// What a `branch_close` operation's `reason` holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseDetail {
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// A branch as its operations describe it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    /// `brn_…`.
    pub id: String,
    pub label: String,
    pub parent: Option<String>,
    /// 1 for a top-level branch.
    pub depth: u8,
    /// What opened it (`harness:segment-H1`, …).
    pub opened_by: String,
    /// Member item ids: the first items while open, the full membership once
    /// closed.
    pub items: Vec<String>,
    pub status: Status,
    /// The `seq` of the opening operation.
    pub opened_seq: u64,
}

impl Branch {
    pub fn is_open(&self) -> bool {
        self.status == Status::Open
    }
}

/// Every branch the operations describe, in the order they were opened.
///
/// Operations that do not fit the lifecycle (a close of a branch that is not
/// open, a fold of one that is not closed, an open beyond [`MAX_DEPTH`]) are
/// ignored; the constructors below never produce them.
pub fn branches(operations: &[ContextOperation]) -> Vec<Branch> {
    let mut out: Vec<Branch> = Vec::new();
    for op in operations {
        let Some(id) = op.branch_id.as_deref() else {
            continue;
        };
        let found = out.iter().position(|b| b.id == id);
        match (op.kind, found) {
            (OperationKind::BranchOpen, None) => {
                let detail: OpenDetail = serde_json::from_str(&op.reason).unwrap_or(OpenDetail {
                    label: op.reason.clone(),
                    parent: None,
                });
                let parent = detail
                    .parent
                    .as_deref()
                    .and_then(|p| out.iter().find(|b| b.id == p));
                let depth = parent.map_or(1, |p| p.depth + 1);
                if depth > MAX_DEPTH {
                    continue;
                }
                out.push(Branch {
                    id: id.to_string(),
                    label: detail.label,
                    parent: parent.map(|p| p.id.clone()),
                    depth,
                    opened_by: op.decided_by.clone(),
                    items: op.item_ids.clone(),
                    status: Status::Open,
                    opened_seq: op.seq,
                });
            }
            (OperationKind::BranchClose, Some(i)) if out[i].is_open() => {
                let outcome = serde_json::from_str::<CloseDetail>(&op.reason)
                    .map(|d| d.outcome)
                    .unwrap_or(Outcome::Resolved);
                out[i].status = Status::Closed(outcome);
                out[i].items = op.item_ids.clone();
            }
            (OperationKind::Fold, Some(i)) => {
                if let Status::Closed(outcome) = out[i].status {
                    out[i].status = Status::Folded(outcome);
                }
            }
            _ => {}
        }
    }
    out
}

/// A new branch id.
pub fn new_branch_id() -> String {
    new_id("brn")
}

/// The operation that opens a branch over `first_items`, inside `parent` if
/// given. Refused beyond [`MAX_DEPTH`] or inside a branch that is not open.
pub fn open(
    label: &str,
    parent: Option<&Branch>,
    first_items: Vec<String>,
    decided_by: &str,
) -> Result<(String, NewOperation)> {
    if let Some(p) = parent {
        if !p.is_open() {
            bail!("branch {} is not open", p.id);
        }
        if p.depth >= MAX_DEPTH {
            bail!("branches nest at most {MAX_DEPTH} deep");
        }
    }
    if first_items.is_empty() {
        bail!("a branch opens over at least one item");
    }
    let id = new_branch_id();
    let detail = OpenDetail {
        label: label.to_string(),
        parent: parent.map(|p| p.id.clone()),
    };
    let op = NewOperation::new(
        OperationKind::BranchOpen,
        first_items,
        serde_json::to_string(&detail)?,
        decided_by,
    )
    .for_branch(&id);
    Ok((id, op))
}

/// The operation that closes an open branch with `outcome` and its full
/// membership `items`.
pub fn close(
    branch: &Branch,
    outcome: Outcome,
    items: Vec<String>,
    note: &str,
    decided_by: &str,
) -> Result<NewOperation> {
    if !branch.is_open() {
        bail!("branch {} is not open", branch.id);
    }
    if items.is_empty() {
        bail!("a closed branch has at least one item");
    }
    let detail = CloseDetail {
        outcome,
        note: note.to_string(),
    };
    Ok(NewOperation::new(
        OperationKind::BranchClose,
        items,
        serde_json::to_string(&detail)?,
        decided_by,
    )
    .for_branch(&branch.id))
}

/// The operation that folds a closed branch's `items` into a summary; record
/// it with the summary item through `LedgerStore::append_compaction`.
pub fn fold(
    branch: &Branch,
    items: Vec<String>,
    reason: &str,
    decided_by: &str,
) -> Result<NewOperation> {
    if !matches!(branch.status, Status::Closed(_)) {
        bail!("only a closed branch can be folded ({})", branch.id);
    }
    Ok(NewOperation::new(OperationKind::Fold, items, reason, decided_by).for_branch(&branch.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{LedgerStore, MemoryLedgerStore, SqliteLedgerStore};

    fn record(store: &dyn LedgerStore, conv: &str, op: NewOperation) -> Vec<Branch> {
        store.append_operations(conv, &[op]).unwrap();
        branches(&store.operations(conv).unwrap())
    }

    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("itm_{i}")).collect()
    }

    fn lifecycle(store: &dyn LedgerStore) {
        let conv = store.create_conversation("c").unwrap().id;
        let (id, op) = open("explore src", None, ids(2), "harness:segment-H1").unwrap();
        let all = record(store, &conv, op);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, id);
        assert_eq!(all[0].label, "explore src");
        assert_eq!(all[0].depth, 1);
        assert_eq!(all[0].status, Status::Open);
        assert_eq!(all[0].opened_by, "harness:segment-H1");

        let op = close(
            &all[0],
            Outcome::Resolved,
            ids(5),
            "edited",
            "harness:segment-H1",
        )
        .unwrap();
        let all = record(store, &conv, op);
        assert_eq!(all[0].status, Status::Closed(Outcome::Resolved));
        assert_eq!(all[0].items, ids(5));
        assert!(close(&all[0], Outcome::Failed, ids(5), "", "x").is_err());

        let op = fold(&all[0], ids(5), "worth it", "harness:CX-4").unwrap();
        let all = record(store, &conv, op);
        assert_eq!(all[0].status, Status::Folded(Outcome::Resolved));
        assert!(fold(&all[0], ids(5), "again", "x").is_err());
    }

    #[test]
    fn a_branch_opens_closes_and_folds_in_either_store() {
        lifecycle(&MemoryLedgerStore::default());
        let path = std::env::temp_dir().join(format!("catalysta-branch-{}.sqlite", new_id("t")));
        lifecycle(&SqliteLedgerStore::open(&path).unwrap());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_open_branch_cannot_be_folded_and_branches_nest_three_deep() {
        let store = MemoryLedgerStore::default();
        let conv = store.create_conversation("c").unwrap().id;
        let (_, op) = open("1", None, ids(1), "t").unwrap();
        let mut all = record(&store, &conv, op);
        assert!(fold(&all[0], ids(1), "r", "t").is_err());
        for depth in 2..=MAX_DEPTH {
            let parent = all.last().unwrap().clone();
            let (_, op) = open(&depth.to_string(), Some(&parent), ids(1), "t").unwrap();
            all = record(&store, &conv, op);
            assert_eq!(all.last().unwrap().depth, depth);
            assert_eq!(
                all.last().unwrap().parent.as_deref(),
                Some(parent.id.as_str())
            );
        }
        assert!(open("4", all.last(), ids(1), "t").is_err());
        assert!(open("empty", None, vec![], "t").is_err());
        // A parent that is closed takes no children.
        let deepest = all.last().unwrap().clone();
        all = record(
            &store,
            &conv,
            close(&deepest, Outcome::Abandoned, ids(1), "", "t").unwrap(),
        );
        assert!(open("child", all.last(), ids(1), "t").is_err());
    }

    #[test]
    fn operations_outside_the_lifecycle_are_ignored() {
        let store = MemoryLedgerStore::default();
        let conv = store.create_conversation("c").unwrap().id;
        // A close and a fold for a branch that was never opened.
        store
            .append_operations(
                &conv,
                &[
                    NewOperation::new(OperationKind::BranchClose, ids(1), "{}", "t")
                        .for_branch("brn_x"),
                    NewOperation::new(OperationKind::Fold, ids(1), "r", "t").for_branch("brn_x"),
                    // A truncation carries no branch and is not a branch event.
                    NewOperation::new(OperationKind::Truncate, ids(1), "r", "t"),
                ],
            )
            .unwrap();
        assert!(branches(&store.operations(&conv).unwrap()).is_empty());
    }
}
