//! Harness segmentation (`CX-3` source 2, PB-021, D-064(3)).
//!
//! [`plan`] looks at the ledger after a step and returns the `branch_open`
//! and `branch_close` operations its heuristics call for, to be recorded in
//! the step's one batch (`CX-10`). Like Tier-1 truncation it calls no model
//! and is a pure function of the ledger and the operations so far, so the
//! same ledger always segments the same way.
//!
//! The unit is a **step's work**: the assistant's items of one step (its
//! reply, reasoning, and tool calls) together with the results of those
//! calls, which the ledger records in the next step's run. Grouping them
//! keeps every tool call with its result inside one branch, so a folded
//! branch never leaves a call or a result unpaired. User and system messages,
//! summaries, and usage reports are never members.
//!
//! | ID | Opens | Closes | Outcome |
//! |---|---|---|---|
//! | H1 exploration | `exploration_min_steps`+ consecutive complete steps whose calls are all read-only | at the first complete step that is not (an edit, a command, a reply without calls); that step is not a member | resolved |
//! | H2 fix cycle | a step whose `run_command` exits non-zero | a later step runs the same command and it exits zero; that step is not a member | resolved |
//! | H3 repeated error | a second failure of the same tool on the same target (not `run_command`) | a later success of that tool and target (not a member), or `abandon_after_steps` steps after the last failure with none | resolved / abandoned |
//! | H4 superseded | — (opened and closed at once) | the steps that wrote or edited a path that a later step deletes or rewrites in full, when those steps wrote nothing else | superseded |
//!
//! A new branch is either disjoint from every existing branch or nested in
//! one that is still open (at most `branch::MAX_DEPTH` deep); anything else
//! is skipped. Closing a branch first closes the branches still open inside
//! it, with the same outcome, recorded as decided by the parent's heuristic.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::branch::{self, Branch, Outcome, Status};
use super::store::NewOperation;
use super::truncation::is_failure;
use super::{ContextOperation, ItemKind, LedgerItem};
use crate::conversation::models::ToolCall;

/// Segmentation settings (D-064(3)); recorded with EXP-1's freeze amendment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentationSettings {
    /// H1 opens after this many consecutive read-only steps.
    pub exploration_min_steps: u32,
    /// H3 closes as abandoned this many steps after its last failure.
    pub abandon_after_steps: u32,
    pub exploration: bool,
    pub fix_cycle: bool,
    pub repeated_error: bool,
    pub superseded: bool,
}

impl Default for SegmentationSettings {
    fn default() -> Self {
        Self {
            exploration_min_steps: 3,
            abandon_after_steps: 6,
            exploration: true,
            fix_cycle: true,
            repeated_error: true,
            superseded: true,
        }
    }
}

/// Who decided each heuristic's operations, as recorded.
pub mod decider {
    pub const EXPLORATION: &str = "harness:segment-H1-exploration";
    pub const FIX_CYCLE: &str = "harness:segment-H2-fix-cycle";
    pub const REPEATED_ERROR: &str = "harness:segment-H3-repeated-error";
    pub const SUPERSEDED: &str = "harness:segment-H4-superseded";
    /// Level 2 of the pressure ladder closing a stale open branch (`CX-6`).
    pub const LADDER: &str = "harness:ladder-L2-stale-branch";
}

/// Tools that only look: a step that calls nothing else is exploration.
/// `context_recall`, `context_release` and `todo_write` change no file either.
pub const READ_ONLY_TOOLS: &[&str] = &[
    "read_file",
    "search_text",
    "find_files",
    "list_dir",
    "git_status",
    "git_diff",
    "context_recall",
    "context_release",
    super::todo::TODO_WRITE,
];

/// One step's work: its assistant items and the results of its calls.
#[derive(Debug)]
struct Unit<'a> {
    members: Vec<&'a LedgerItem>,
    calls: Vec<ToolCall>,
    /// Each call's result content, by call id.
    results: HashMap<String, &'a str>,
}

impl Unit<'_> {
    /// Every call has its result (a step with no calls is complete).
    fn complete(&self) -> bool {
        self.calls.iter().all(|c| self.results.contains_key(&c.id))
    }

    fn read_only(&self) -> bool {
        !self.calls.is_empty()
            && self
                .calls
                .iter()
                .all(|c| READ_ONLY_TOOLS.contains(&c.function_name.as_str()))
    }

    fn result(&self, call: &ToolCall) -> Option<&str> {
        self.results.get(&call.id).copied()
    }
}

fn units(items: &[LedgerItem]) -> Vec<Unit<'_>> {
    let mut order: Vec<&str> = Vec::new();
    for item in items {
        if !order.contains(&item.run_id.as_str()) {
            order.push(&item.run_id);
        }
    }
    let index: HashMap<&str, usize> = order.iter().enumerate().map(|(i, r)| (*r, i)).collect();
    let mut units: Vec<Unit> = order
        .iter()
        .map(|_| Unit {
            members: Vec::new(),
            calls: Vec::new(),
            results: HashMap::new(),
        })
        .collect();
    let mut unit_of_call: HashMap<String, usize> = HashMap::new();
    for item in items {
        let u = index[item.run_id.as_str()];
        match item.kind {
            ItemKind::AssistantMessage | ItemKind::Reasoning => units[u].members.push(item),
            ItemKind::ToolCall => {
                units[u].members.push(item);
                let calls: Vec<ToolCall> = serde_json::from_str(&item.content).unwrap_or_default();
                for c in &calls {
                    unit_of_call.insert(c.id.clone(), u);
                }
                units[u].calls.extend(calls);
            }
            ItemKind::ToolResult => {
                if let Some(&u) = item.refs.first().and_then(|id| unit_of_call.get(id)) {
                    units[u].members.push(item);
                    units[u]
                        .results
                        .insert(item.refs[0].clone(), item.content.as_str());
                }
            }
            _ => {}
        }
    }
    units
}

fn path_of(call: &ToolCall) -> Option<String> {
    call.arguments
        .get("path")
        .and_then(|v| v.as_str())
        .map(|p| p.trim().replace('\\', "/").to_lowercase())
}

fn target_of(call: &ToolCall) -> String {
    path_of(call)
        .or_else(|| {
            call.arguments
                .get("command")
                .and_then(|v| v.as_str())
                .map(|c| c.trim().to_string())
        })
        .unwrap_or_default()
}

/// A span a heuristic found: units `start..=end`, or still open from
/// `start` (`end` is the last unit seen so far).
#[derive(Clone, Debug)]
struct Candidate {
    decider: &'static str,
    label: String,
    start: usize,
    end: usize,
    /// `None` while the branch should stay open.
    outcome: Option<Outcome>,
}

fn exploration(units: &[Unit], min: usize) -> Vec<Candidate> {
    let mut out = Vec::new();
    let mut run_start: Option<usize> = None;
    for (i, u) in units.iter().enumerate() {
        if !u.complete() {
            break;
        }
        if u.read_only() {
            run_start.get_or_insert(i);
            continue;
        }
        if let Some(s) = run_start.take() {
            if i - s >= min {
                out.push(Candidate {
                    decider: decider::EXPLORATION,
                    label: format!("exploration over {} steps", i - s),
                    start: s,
                    end: i - 1,
                    outcome: Some(Outcome::Resolved),
                });
            }
        }
    }
    if let Some(s) = run_start {
        let last = units[s..]
            .iter()
            .take_while(|u| u.complete())
            .count()
            .saturating_add(s)
            .saturating_sub(1);
        if last + 1 - s >= min {
            out.push(Candidate {
                decider: decider::EXPLORATION,
                label: "exploration".into(),
                start: s,
                end: last,
                outcome: None,
            });
        }
    }
    out
}

fn fix_cycles(units: &[Unit]) -> Vec<Candidate> {
    let mut out = Vec::new();
    let mut open: Option<(usize, String)> = None;
    for (i, u) in units.iter().enumerate() {
        for call in u.calls.iter().filter(|c| c.function_name == "run_command") {
            let Some(result) = u.result(call) else {
                continue;
            };
            let command = target_of(call);
            match &open {
                None if is_failure(result) => open = Some((i, command)),
                Some((s, cmd)) if *cmd == command && !is_failure(result) => {
                    if i > *s {
                        out.push(Candidate {
                            decider: decider::FIX_CYCLE,
                            label: format!("fix cycle: {cmd}"),
                            start: *s,
                            end: i - 1,
                            outcome: Some(Outcome::Resolved),
                        });
                    }
                    open = None;
                }
                _ => {}
            }
        }
    }
    if let Some((s, cmd)) = open {
        let last = units.iter().rposition(|u| u.complete()).unwrap_or(s).max(s);
        out.push(Candidate {
            decider: decider::FIX_CYCLE,
            label: format!("fix cycle: {cmd}"),
            start: s,
            end: last,
            outcome: None,
        });
    }
    out
}

fn repeated_errors(units: &[Unit], abandon_after: usize) -> Vec<Candidate> {
    // (tool, target) -> (first failure, last failure, failures)
    let mut open: Vec<((String, String), usize, usize, u32)> = Vec::new();
    let mut out = Vec::new();
    let last_complete = units.iter().rposition(|u| u.complete());
    for (i, u) in units.iter().enumerate() {
        // Abandon spans whose last failure is too long ago.
        open.retain(|((tool, target), first, last, failures)| {
            if *failures >= 2 && i > last + abandon_after {
                out.push(Candidate {
                    decider: decider::REPEATED_ERROR,
                    label: format!("repeated {tool} errors: {target}"),
                    start: *first,
                    end: *last,
                    outcome: Some(Outcome::Abandoned),
                });
                return false;
            }
            true
        });
        for call in u.calls.iter().filter(|c| c.function_name != "run_command") {
            let Some(result) = u.result(call) else {
                continue;
            };
            let key = (call.function_name.clone(), target_of(call));
            let found = open.iter().position(|(k, ..)| *k == key);
            match (found, is_failure(result)) {
                (Some(p), true) => {
                    open[p].2 = i;
                    open[p].3 += 1;
                }
                (None, true) => open.push((key, i, i, 1)),
                (Some(p), false) => {
                    let ((tool, target), first, _, failures) = open.remove(p);
                    if failures >= 2 && i > first {
                        out.push(Candidate {
                            decider: decider::REPEATED_ERROR,
                            label: format!("repeated {tool} errors: {target}"),
                            start: first,
                            end: i - 1,
                            outcome: Some(Outcome::Resolved),
                        });
                    }
                }
                (None, false) => {}
            }
        }
    }
    for ((tool, target), first, _, failures) in open {
        if failures >= 2 {
            out.push(Candidate {
                decider: decider::REPEATED_ERROR,
                label: format!("repeated {tool} errors: {target}"),
                start: first,
                end: last_complete.unwrap_or(first).max(first),
                outcome: None,
            });
        }
    }
    out
}

fn superseded(units: &[Unit]) -> Vec<Candidate> {
    // For each path, the units that wrote or edited it and the unit that
    // later deleted or rewrote it in full.
    let mut out = Vec::new();
    let writes = |u: &Unit| -> Vec<(String, String)> {
        u.calls
            .iter()
            .filter(|c| matches!(c.function_name.as_str(), "write_file" | "edit_file"))
            .filter(|c| u.result(c).is_some_and(|r| !is_failure(r)))
            .filter_map(|c| Some((path_of(c)?, c.function_name.clone())))
            .collect()
    };
    let mut first_write: HashMap<String, usize> = HashMap::new();
    let mut last_write: HashMap<String, usize> = HashMap::new();
    for (i, u) in units.iter().enumerate() {
        if !u.complete() {
            break;
        }
        // A later full rewrite or delete supersedes earlier writes; an append
        // builds on them (K-042).
        let replacing: Vec<String> = u
            .calls
            .iter()
            .filter(|c| match c.function_name.as_str() {
                "write_file" => c.arguments.get("mode").and_then(|m| m.as_str()) != Some("append"),
                "delete_file" => true,
                _ => false,
            })
            .filter(|c| u.result(c).is_some_and(|r| !is_failure(r)))
            .filter_map(path_of)
            .collect();
        for path in replacing {
            if let (Some(&s), Some(&e)) = (first_write.get(&path), last_write.get(&path)) {
                if e < i {
                    // Only if those steps wrote nothing else.
                    let only_this = units[s..=e]
                        .iter()
                        .all(|u| writes(u).iter().all(|(p, _)| *p == path));
                    if only_this {
                        out.push(Candidate {
                            decider: decider::SUPERSEDED,
                            label: format!("superseded work on {path}"),
                            start: s,
                            end: e,
                            outcome: Some(Outcome::Superseded),
                        });
                    }
                }
            }
            first_write.remove(&path);
            last_write.remove(&path);
        }
        for (path, _) in writes(u) {
            first_write.entry(path.clone()).or_insert(i);
            last_write.insert(path, i);
        }
    }
    out
}

/// Level 2 of the pressure ladder (`CX-6`, "fold everything outside the
/// active branch"): close, as `superseded`, every open branch that started
/// before the last `recency_steps` steps, with the steps before them as its
/// members, deepest first. Members stop two steps before the window so the
/// last member step's results, recorded in the next run, are outside it too
/// and the closed branch can be folded at once. A branch with no such step
/// stays open.
pub fn close_stale(
    items: &[LedgerItem],
    operations: &[ContextOperation],
    recency_steps: u32,
) -> Vec<NewOperation> {
    let units = units(items);
    let recent_from = units.len().saturating_sub(recency_steps as usize);
    let Some(end) = recent_from.checked_sub(2) else {
        return Vec::new();
    };
    let unit_of: HashMap<&str, usize> = units
        .iter()
        .enumerate()
        .flat_map(|(i, u)| u.members.iter().map(move |m| (m.id.as_str(), i)))
        .collect();
    let mut open: Vec<(Branch, usize)> = branch::branches(operations)
        .into_iter()
        .filter(Branch::is_open)
        .filter_map(|b| {
            let start = *b
                .items
                .iter()
                .filter_map(|id| unit_of.get(id.as_str()))
                .min()?;
            (start <= end).then_some((b, start))
        })
        .collect();
    open.sort_by_key(|(b, _)| std::cmp::Reverse(b.depth));
    open.into_iter()
        .filter_map(|(b, start)| {
            let members: Vec<String> = units[start..=end]
                .iter()
                .flat_map(|u| u.members.iter().map(|m| m.id.clone()))
                .collect();
            branch::close(
                &b,
                Outcome::Superseded,
                members,
                "closed under pressure (ladder level 2)",
                decider::LADDER,
            )
            .ok()
        })
        .collect()
}

/// The branch operations segmentation applies after a step, as one batch.
pub fn plan(
    items: &[LedgerItem],
    operations: &[ContextOperation],
    settings: &SegmentationSettings,
) -> Vec<NewOperation> {
    let units = units(items);
    let mut candidates = Vec::new();
    if settings.exploration {
        candidates.extend(exploration(
            &units,
            settings.exploration_min_steps.max(1) as usize,
        ));
    }
    if settings.fix_cycle {
        candidates.extend(fix_cycles(&units));
    }
    if settings.repeated_error {
        candidates.extend(repeated_errors(
            &units,
            settings.abandon_after_steps.max(1) as usize,
        ));
    }
    if settings.superseded {
        candidates.extend(superseded(&units));
    }
    // Outer spans first, so a nested span finds its parent open.
    candidates.sort_by_key(|c| (c.start, std::cmp::Reverse(c.end)));

    let unit_of: HashMap<&str, usize> = units
        .iter()
        .enumerate()
        .flat_map(|(i, u)| u.members.iter().map(move |m| (m.id.as_str(), i)))
        .collect();
    let mut known: Vec<Branch> = branch::branches(operations);
    let span = |b: &Branch| -> Option<(usize, usize)> {
        let start = b
            .items
            .iter()
            .filter_map(|id| unit_of.get(id.as_str()))
            .min()?;
        let end = if b.is_open() {
            usize::MAX
        } else {
            *b.items
                .iter()
                .filter_map(|id| unit_of.get(id.as_str()))
                .max()?
        };
        Some((*start, end))
    };
    let members = |s: usize, e: usize| -> Vec<String> {
        units[s..=e]
            .iter()
            .flat_map(|u| u.members.iter().map(|m| m.id.clone()))
            .collect()
    };

    let mut ops = Vec::new();
    for c in candidates {
        let Some(first) = units[c.start].members.first() else {
            continue;
        };
        let existing = known
            .iter()
            .position(|b| b.opened_by == c.decider && b.items.first() == Some(&first.id));
        let index = match existing {
            Some(i) => i,
            None => {
                // Disjoint from every branch, or nested in an open one.
                let mut parent: Option<&Branch> = None;
                let mut allowed = true;
                for b in &known {
                    let Some((bs, be)) = span(b) else { continue };
                    let disjoint = c.end < bs || c.start > be;
                    if disjoint {
                        continue;
                    }
                    if b.is_open() && bs <= c.start {
                        if parent.map_or(true, |p| p.depth < b.depth) {
                            parent = Some(b);
                        }
                    } else {
                        allowed = false;
                    }
                }
                if !allowed {
                    continue;
                }
                let Ok((id, op)) =
                    branch::open(&c.label, parent, vec![first.id.clone()], c.decider)
                else {
                    continue;
                };
                let depth = parent.map_or(1, |p| p.depth + 1);
                let parent_id = parent.map(|p| p.id.clone());
                ops.push(op);
                known.push(Branch {
                    id,
                    label: c.label.clone(),
                    parent: parent_id,
                    depth,
                    opened_by: c.decider.to_string(),
                    items: vec![first.id.clone()],
                    status: Status::Open,
                    opened_seq: 0,
                });
                known.len() - 1
            }
        };
        let Some(outcome) = c.outcome else { continue };
        if !known[index].is_open() {
            continue;
        }
        // Close the branches still open inside it first, then the branch.
        let mut order = Vec::new();
        let mut frontier = vec![known[index].id.clone()];
        while let Some(id) = frontier.pop() {
            for (i, b) in known.iter().enumerate() {
                if b.parent.as_deref() == Some(id.as_str()) && b.is_open() {
                    order.push(i);
                    frontier.push(b.id.clone());
                }
            }
        }
        order.reverse();
        order.push(index);
        for i in order {
            let items = match span(&known[i]) {
                Some((s, _)) if i != index => members(s.max(c.start), c.end),
                _ => members(c.start, c.end),
            };
            let note = if i == index {
                ""
            } else {
                "closed with its parent"
            };
            if let Ok(op) = branch::close(&known[i], outcome, items.clone(), note, c.decider) {
                ops.push(op);
                known[i].status = Status::Closed(outcome);
                known[i].items = items;
            }
        }
    }
    ops
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{content_hash, new_id, OperationKind, Provenance};
    use serde_json::json;

    /// Builds a headless session: each step is an assistant message and its
    /// tool calls; the results land in the next step's run.
    struct Session {
        items: Vec<LedgerItem>,
        step: usize,
        pending: Vec<(String, String)>,
    }

    impl Session {
        fn new() -> Self {
            let mut s = Self {
                items: Vec::new(),
                step: 0,
                pending: Vec::new(),
            };
            s.push("r0", ItemKind::System, "system".into(), vec![]);
            s.push("r0", ItemKind::UserMessage, "task".into(), vec![]);
            s
        }

        fn push(&mut self, run: &str, kind: ItemKind, content: String, refs: Vec<String>) {
            self.items.push(LedgerItem {
                id: new_id("itm"),
                seq: self.items.len() as u64 + 1,
                conversation_id: "c".into(),
                run_id: run.into(),
                turn: 1,
                kind,
                token_estimate: 100,
                content_hash: content_hash(kind, &content),
                content,
                provenance: Provenance::Untrusted,
                refs,
                branch_id: None,
                created_at: 0,
            });
        }

        /// One step: the results of the previous step's calls arrive (with
        /// `results`, in call order), then the assistant calls `calls`.
        fn step(&mut self, results: &[&str], calls: &[(&str, serde_json::Value)]) {
            self.step += 1;
            let run = format!("r{}", self.step);
            let pending = std::mem::take(&mut self.pending);
            assert_eq!(pending.len(), results.len(), "one result per call");
            for ((id, tool), text) in pending.iter().zip(results) {
                self.push(
                    &run,
                    ItemKind::ToolResult,
                    text.to_string(),
                    vec![id.clone(), tool.clone()],
                );
            }
            self.push(&run, ItemKind::AssistantMessage, "working".into(), vec![]);
            if calls.is_empty() {
                return;
            }
            let list: Vec<ToolCall> = calls
                .iter()
                .enumerate()
                .map(|(i, (name, args))| ToolCall {
                    id: format!("c{}_{i}", self.step),
                    function_name: name.to_string(),
                    arguments: args.clone(),
                })
                .collect();
            let ids: Vec<String> = list.iter().map(|c| c.id.clone()).collect();
            self.pending = list
                .iter()
                .map(|c| (c.id.clone(), c.function_name.clone()))
                .collect();
            self.push(
                &run,
                ItemKind::ToolCall,
                serde_json::to_string(&list).unwrap(),
                ids,
            );
        }

        /// Run `plan` and record its operations, as the pipeline does after
        /// each step; returns this step's operations.
        fn segment(&self, ops: &mut Vec<ContextOperation>) -> Vec<NewOperation> {
            let batch = plan(&self.items, ops, &SegmentationSettings::default());
            for op in &batch {
                ops.push(ContextOperation {
                    id: new_id("op"),
                    seq: ops.len() as u64 + 1,
                    conversation_id: "c".into(),
                    kind: op.kind,
                    item_ids: op.item_ids.clone(),
                    reason: op.reason.clone(),
                    decided_by: op.decided_by.clone(),
                    branch_id: op.branch_id.clone(),
                    created_at: 0,
                });
            }
            batch
        }

        /// The ids of the items of steps `from..=to` (1-based) as a unit:
        /// assistant items plus the results of their calls.
        fn unit_ids(&self, from: usize, to: usize) -> Vec<String> {
            let units = units(&self.items);
            units[from..=to]
                .iter()
                .flat_map(|u| u.members.iter().map(|m| m.id.clone()))
                .collect()
        }
    }

    fn read(path: &str) -> (&'static str, serde_json::Value) {
        ("read_file", json!({ "path": path }))
    }
    fn run(cmd: &str) -> (&'static str, serde_json::Value) {
        ("run_command", json!({ "command": cmd }))
    }
    fn edit(path: &str) -> (&'static str, serde_json::Value) {
        ("edit_file", json!({ "path": path }))
    }
    fn write(path: &str) -> (&'static str, serde_json::Value) {
        ("write_file", json!({ "path": path }))
    }

    fn kinds(batch: &[NewOperation]) -> Vec<(OperationKind, &str)> {
        batch
            .iter()
            .map(|o| (o.kind, o.decided_by.as_str()))
            .collect()
    }

    #[test]
    fn h1_opens_after_three_read_only_steps_and_closes_at_the_edit() {
        let mut s = Session::new();
        let mut ops = Vec::new();
        s.step(&[], &[read("a.rs")]);
        s.step(&["a"], &[read("b.rs")]);
        assert!(s.segment(&mut ops).is_empty(), "one complete step so far");
        s.step(&["b"], &[read("c.rs")]);
        assert!(s.segment(&mut ops).is_empty(), "two complete steps");
        s.step(&["c"], &[edit("a.rs")]);
        let batch = s.segment(&mut ops);
        assert_eq!(
            kinds(&batch),
            vec![(OperationKind::BranchOpen, decider::EXPLORATION)]
        );
        // Opened again by the same heuristic? No: it is already known.
        assert!(s.segment(&mut ops).is_empty());
        s.step(&["ok"], &[]);
        let batch = s.segment(&mut ops);
        assert_eq!(
            kinds(&batch),
            vec![(OperationKind::BranchClose, decider::EXPLORATION)]
        );
        // Members: the three reading steps with their results, not the edit.
        assert_eq!(batch[0].item_ids, s.unit_ids(1, 3));
        let all = branch::branches(&ops);
        assert_eq!(all[0].status, Status::Closed(Outcome::Resolved));
    }

    #[test]
    fn h1_needs_three_steps_and_ignores_mixed_ones() {
        let mut s = Session::new();
        let mut ops = Vec::new();
        s.step(&[], &[read("a.rs")]);
        s.step(&["a"], &[read("b.rs"), edit("b.rs")]);
        s.step(&["b", "ok"], &[read("c.rs")]);
        s.step(&["c"], &[read("d.rs")]);
        s.step(&["d"], &[run("cargo test")]);
        s.step(&["exit code 0\nok"], &[]);
        assert!(s.segment(&mut ops).is_empty());
    }

    #[test]
    fn h2_spans_a_failing_command_to_just_before_it_passes() {
        let mut s = Session::new();
        let mut ops = Vec::new();
        s.step(&[], &[run("cargo test")]);
        s.step(&["exit code 101\nerror[E0308]"], &[edit("src/lib.rs")]);
        let batch = s.segment(&mut ops);
        assert_eq!(
            kinds(&batch),
            vec![(OperationKind::BranchOpen, decider::FIX_CYCLE)]
        );
        s.step(&["ok"], &[run("cargo test")]);
        s.step(&["exit code 0\ntest result: ok"], &[]);
        let batch = s.segment(&mut ops);
        assert_eq!(
            kinds(&batch),
            vec![(OperationKind::BranchClose, decider::FIX_CYCLE)]
        );
        assert_eq!(batch[0].item_ids, s.unit_ids(1, 2));
    }

    #[test]
    fn h2_contains_an_exploration_and_closes_it_first() {
        let mut s = Session::new();
        let mut ops = Vec::new();
        s.step(&[], &[run("cargo test")]);
        s.step(&["exit code 1\nfailed"], &[read("a.rs")]);
        s.segment(&mut ops);
        s.step(&["a"], &[read("b.rs")]);
        s.step(&["b"], &[read("c.rs")]);
        s.step(&["c"], &[read("d.rs")]);
        let batch = s.segment(&mut ops);
        assert_eq!(
            kinds(&batch),
            vec![(OperationKind::BranchOpen, decider::EXPLORATION)]
        );
        let explore = branch::branches(&ops)
            .into_iter()
            .find(|b| b.opened_by == decider::EXPLORATION)
            .unwrap();
        assert_eq!(explore.depth, 2, "nested in the fix cycle");
        // The fix lands and the tests pass while the exploration is open.
        s.step(&["d"], &[run("cargo test")]);
        s.step(&["exit code 0\nok"], &[]);
        let batch = s.segment(&mut ops);
        assert_eq!(
            kinds(&batch),
            vec![
                (OperationKind::BranchClose, decider::FIX_CYCLE),
                (OperationKind::BranchClose, decider::FIX_CYCLE),
            ]
        );
        // The exploration (steps 2-5) closes first, inside the cycle (1-5).
        assert!(batch[0].reason.contains("closed with its parent"));
        assert_eq!(batch[0].branch_id.as_deref(), Some(explore.id.as_str()));
        assert_eq!(batch[0].item_ids, s.unit_ids(2, 5));
        assert_eq!(batch[1].item_ids, s.unit_ids(1, 5));
        assert!(branch::branches(&ops).iter().all(|b| !b.is_open()));
    }

    #[test]
    fn h3_needs_two_failures_and_closes_on_success_or_after_six_quiet_steps() {
        let mut s = Session::new();
        let mut ops = Vec::new();
        s.step(&[], &[edit("a.rs")]);
        s.step(&["error (not_found): no match"], &[edit("a.rs")]);
        assert!(s.segment(&mut ops).is_empty(), "one failure");
        s.step(&["error (not_found): no match"], &[edit("a.rs")]);
        let batch = s.segment(&mut ops);
        assert_eq!(
            kinds(&batch),
            vec![(OperationKind::BranchOpen, decider::REPEATED_ERROR)]
        );
        s.step(&["ok"], &[]);
        let batch = s.segment(&mut ops);
        assert_eq!(
            kinds(&batch),
            vec![(OperationKind::BranchClose, decider::REPEATED_ERROR)]
        );
        assert_eq!(batch[0].item_ids, s.unit_ids(1, 2));

        // Abandoned: two failures, then six steps without trying again.
        let mut s = Session::new();
        let mut ops = Vec::new();
        s.step(&[], &[edit("b.rs")]);
        s.step(&["error (io): denied"], &[edit("b.rs")]);
        s.step(&["error (io): denied"], &[read("x.rs")]);
        s.segment(&mut ops);
        for _ in 0..6 {
            s.step(&["x"], &[read("x.rs")]);
            assert!(branch::branches(&ops)
                .iter()
                .all(|b| b.is_open() || b.status != Status::Closed(Outcome::Abandoned)));
            s.segment(&mut ops);
        }
        s.step(&["x"], &[]);
        s.segment(&mut ops);
        let h3 = branch::branches(&ops)
            .into_iter()
            .find(|b| b.opened_by == decider::REPEATED_ERROR)
            .unwrap();
        assert_eq!(h3.status, Status::Closed(Outcome::Abandoned));
        assert_eq!(h3.items, s.unit_ids(1, 2));
    }

    #[test]
    fn h4_marks_writes_that_a_later_rewrite_replaces() {
        let mut s = Session::new();
        let mut ops = Vec::new();
        s.step(&[], &[write("draft.py")]);
        s.step(&["ok"], &[edit("draft.py")]);
        s.step(&["ok"], &[run("python draft.py")]);
        s.step(&["exit code 0\n"], &[write("draft.py")]);
        s.step(&["ok"], &[]);
        let batch = s.segment(&mut ops);
        assert_eq!(
            kinds(&batch),
            vec![
                (OperationKind::BranchOpen, decider::SUPERSEDED),
                (OperationKind::BranchClose, decider::SUPERSEDED),
            ]
        );
        assert_eq!(batch[1].item_ids, s.unit_ids(1, 2));

        // An append adds to the earlier blocks instead of replacing them.
        let block = |mode| ("write_file", json!({"path": "big.py", "mode": mode}));
        let mut s = Session::new();
        let mut ops = Vec::new();
        s.step(&[], &[write("big.py")]);
        s.step(&["ok"], &[block("append")]);
        s.step(&["ok"], &[block("append")]);
        s.step(&["ok"], &[]);
        assert!(s.segment(&mut ops).is_empty());
        // A later full rewrite replaces the whole series.
        s.step(&[], &[block("replace")]);
        s.step(&["ok"], &[]);
        let batch = s.segment(&mut ops);
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[1].item_ids, s.unit_ids(1, 3));

        // Not when those steps also wrote another file.
        let mut s = Session::new();
        let mut ops = Vec::new();
        s.step(&[], &[write("a.py"), write("b.py")]);
        s.step(&["ok", "ok"], &[("delete_file", json!({"path": "a.py"}))]);
        s.step(&["ok"], &[]);
        assert!(s.segment(&mut ops).is_empty());
    }

    #[test]
    fn level_two_closes_stale_open_branches_deepest_first() {
        let mut s = Session::new();
        let mut ops = Vec::new();
        s.step(&[], &[run("cargo test")]);
        s.step(&["exit code 1\nfailed"], &[read("a.rs")]);
        for f in ["b.rs", "c.rs", "d.rs", "e.rs", "f.rs", "g.rs"] {
            s.step(&["x"], &[read(f)]);
            s.segment(&mut ops);
        }
        let open: Vec<Branch> = branch::branches(&ops)
            .into_iter()
            .filter(|b| b.is_open())
            .collect();
        assert_eq!(open.len(), 2, "the fix cycle and the exploration inside it");
        let batch = close_stale(&s.items, &ops, 3);
        assert_eq!(batch.len(), 2);
        assert!(batch
            .iter()
            .all(|o| o.kind == OperationKind::BranchClose && o.decided_by == decider::LADDER));
        // The exploration (depth 2) closes before the fix cycle.
        let explore = open.iter().find(|b| b.depth == 2).unwrap();
        assert_eq!(batch[0].branch_id.as_deref(), Some(explore.id.as_str()));
        // Members stop two steps before the window: units 1..=4 of 8 here.
        let units = units(&s.items);
        let recent_from = units.len() - 3;
        assert_eq!(batch[1].item_ids, s.unit_ids(1, recent_from - 2));
        for o in &batch {
            ops.push(ContextOperation {
                id: new_id("op"),
                seq: ops.len() as u64 + 1,
                conversation_id: "c".into(),
                kind: o.kind,
                item_ids: o.item_ids.clone(),
                reason: o.reason.clone(),
                decided_by: o.decided_by.clone(),
                branch_id: o.branch_id.clone(),
                created_at: 0,
            });
        }
        assert!(branch::branches(&ops)
            .iter()
            .all(|b| b.status == Status::Closed(Outcome::Superseded)));
        // Nothing left to close, and a young branch is left alone.
        assert!(close_stale(&s.items, &ops, 3).is_empty());
    }

    #[test]
    fn a_span_overlapping_a_closed_branch_is_skipped() {
        let mut s = Session::new();
        let mut ops = Vec::new();
        // H4 over steps 1-2 closes at once; an H2 cycle that starts inside
        // it would partly overlap a closed branch.
        s.step(&[], &[write("d.py")]);
        s.step(&["ok"], &[run("python d.py")]);
        s.step(&["exit code 1\nTraceback"], &[write("d.py")]);
        s.step(&["ok"], &[run("python d.py")]);
        s.step(&["exit code 0\n"], &[]);
        s.segment(&mut ops);
        let all = branch::branches(&ops);
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                let overlap = a.items.iter().any(|id| b.items.contains(id));
                assert!(
                    !overlap || b.parent.as_deref() == Some(a.id.as_str()),
                    "{a:?} and {b:?} overlap without nesting"
                );
            }
        }
    }

    #[test]
    fn members_keep_every_call_with_its_result_and_exclude_pinned_items() {
        let mut s = Session::new();
        let mut ops = Vec::new();
        for i in 0..3 {
            let results: Vec<String> = if i == 0 { vec![] } else { vec!["x".into()] };
            let refs: Vec<&str> = results.iter().map(String::as_str).collect();
            s.step(&refs, &[read(&format!("{i}.rs"))]);
        }
        s.step(&["x"], &[edit("0.rs")]);
        s.step(&["ok"], &[]);
        s.segment(&mut ops);
        let b = branch::branches(&ops).remove(0);
        let members: Vec<&LedgerItem> =
            s.items.iter().filter(|i| b.items.contains(&i.id)).collect();
        assert!(members
            .iter()
            .all(|m| !matches!(m.kind, ItemKind::UserMessage | ItemKind::System)));
        let calls: usize = members
            .iter()
            .filter(|m| m.kind == ItemKind::ToolCall)
            .map(|m| m.refs.len())
            .sum();
        let results = members
            .iter()
            .filter(|m| m.kind == ItemKind::ToolResult)
            .count();
        assert_eq!(calls, results);
        assert_eq!(calls, 3);
    }
}
