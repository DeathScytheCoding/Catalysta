//! Folding (`CX-4`, `CX-4a` to `CX-4d`), PB-021.
//!
//! A closed branch is replaced in the view by one summary item when that is
//! worthwhile. This module holds the pure parts: which branches are fold
//! candidates, the summarizer's prompt, chunking a branch too large for one
//! request, validation, the deterministic fallback, merging chunk digests,
//! and the summary text. The pipeline makes the requests and commits the
//! fold with its summary in one transaction (`super::pipeline`).
//!
//! * **Candidates:** closed, unfolded branches with no member in the last
//!   `recency_steps` steps, that show at least `min_fold_savings` tokens,
//!   and whose fold was not already attempted (a `purpose: fold` usage
//!   report names the branch).
//! * **Summary production (`CX-4b`, D-064(4), D-064(5)):** a fresh summarizer
//!   request over the branch's **original** items; a branch too large for one
//!   request is summarized in chunks whose digests are merged mechanically.
//!   No model-declared summaries (PB-073).
//! * **Validation (`CX-4c`):** every field present, every file the branch
//!   changed listed, at least one `unresolved` error when the ledger shows a
//!   failure the branch never recovered from, and the size within the cap.
//!   One retry, then the deterministic digest.
//! * **Worthwhile (`CX-4`):** commit only when the view saves at least
//!   `min_fold_savings` tokens and the summary is at most
//!   `max_summary_ratio_percent` of the branch's original tokens.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::branch::{self, Branch, Status};
use super::compaction::{self, calls_by_id, Checked, Digest, DigestError};
use super::truncation::is_failure;
use super::view::{ItemState, ViewItem};
use super::{estimate, handle_for, ContextOperation, ItemKind, LedgerItem};
use crate::conversation::Message;

/// Who decided a fold, as recorded.
pub const DECIDER: &str = "harness:CX-4";

/// When folding happens (`CX-4a`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "mode")]
pub enum Eagerness {
    /// Every worthwhile closed branch, at once.
    Eager,
    /// Only while utilization is at or above `floor_percent`.
    Balanced { floor_percent: u32 },
    /// Only under pressure (ladder level 1 or more).
    Lazy,
}

/// Folding settings (D-064(3)); recorded with EXP-1's freeze amendment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoldSettings {
    pub eagerness: Eagerness,
    /// A fold must save at least this many tokens in the view.
    pub min_fold_savings: u32,
    /// The summary may be at most this share of the branch's original tokens
    /// (25: the 4:1 of AC-CX-6).
    pub max_summary_ratio_percent: u32,
    /// The summary may take at most this share of the input budget.
    pub summary_cap_percent: u32,
    /// Branches with an item in the last this many steps are not folded.
    pub recency_steps: u32,
}

impl Default for FoldSettings {
    fn default() -> Self {
        Self {
            eagerness: Eagerness::Eager,
            min_fold_savings: 800,
            max_summary_ratio_percent: 25,
            summary_cap_percent: 15,
            recency_steps: 3,
        }
    }
}

impl FoldSettings {
    /// Whether to fold now, at `utilization` (0.0–1.0+) and ladder `level`.
    pub fn should_fold(&self, utilization: f64, level: u8) -> bool {
        match self.eagerness {
            Eagerness::Eager => true,
            Eagerness::Balanced { floor_percent } => {
                utilization * 100.0 >= f64::from(floor_percent) || level > 0
            }
            Eagerness::Lazy => level > 0,
        }
    }
}

/// Under pressure (ladder level 1 and up) folds that save at least this
/// much are taken too (`CX-6`: "fold completed sub-spans").
pub const PRESSURE_MIN_SAVINGS: u32 = 400;

/// The savings a fold must reach at ladder `level`.
pub fn min_savings(settings: &FoldSettings, level: u8) -> u32 {
    if level >= 1 {
        settings.min_fold_savings.min(PRESSURE_MIN_SAVINGS)
    } else {
        settings.min_fold_savings
    }
}

/// The fold summarizer's instructions (`SP-6`), with places for the size.
pub const FOLD_PROMPT: &str = include_str!("../../prompts/fold.md");

/// The share of the real cap that a fold summary is asked for. Lower than
/// compaction's: fold caps are small, and at 75% four of 24 first replies were
/// still slightly over (K-058, D-093).
const ASK_PERCENT: u32 = 60;

/// About what a fold's goal and outcome take, in tokens.
const GOAL_TOKENS: u32 = 50;

/// The size to ask for when validation allows `cap_tokens`.
fn asked_tokens(cap_tokens: u32) -> u32 {
    (u64::from(cap_tokens) * u64::from(ASK_PERCENT) / 100) as u32
}

/// The fold summarizer's system prompt for a summary capped at `cap_tokens`:
/// [`FOLD_PROMPT`] with the limit, which validation enforces (the Arm C
/// smoke's summaries ran over a cap they were never told, S7-08).
pub fn prompt(cap_tokens: u32) -> String {
    compaction::sized(FOLD_PROMPT, asked_tokens(cap_tokens), GOAL_TOKENS)
}

/// The summarizer's request for the branch items `ids`, read as originals
/// (D-064(4)), its summary capped at `cap_tokens` and each item at
/// `item_cap_tokens`.
pub fn request(
    items: &[LedgerItem],
    view: &[ViewItem],
    ids: &[String],
    cap_tokens: u32,
    item_cap_tokens: u32,
) -> Vec<Message> {
    let history = compaction::transcript_of(items, view, ids, item_cap_tokens, true);
    let known = known_facts(
        &compaction::modified_files(items, ids),
        &unresolved_failures(items, ids),
    );
    vec![
        Message::system(prompt(cap_tokens)),
        Message::user(compaction::summarizer_input(
            items,
            &history,
            &known,
            item_cap_tokens,
        )),
    ]
}

/// What validation will look for and the ledger already knows, told to the
/// model (B-031).
fn known_facts(modified: &[String], unresolved: &[String]) -> String {
    let mut out = String::new();
    if !modified.is_empty() {
        out.push_str(&format!(
            "- This part changed these files; list each in files_modified: {}\n",
            modified.join(", ")
        ));
    }
    let mut failures: Vec<&str> = Vec::new();
    for failure in unresolved {
        if !failures.contains(&failure.as_str()) {
            failures.push(failure);
        }
    }
    if !failures.is_empty() {
        out.push_str(&format!(
            "- These calls failed and never succeeded later; record the failure in errors as \
             unresolved: {}\n",
            failures.join("; ")
        ));
    }
    if out.is_empty() {
        out
    } else {
        format!("# Known from the records\n\n{out}\n")
    }
}

/// The largest summary of a branch of `original_tokens`, in tokens.
pub fn cap_tokens(settings: &FoldSettings, input_budget: u32, original_tokens: u32) -> u32 {
    let share = u64::from(input_budget) * u64::from(settings.summary_cap_percent) / 100;
    (share as u32)
        .min(original_tokens * settings.max_summary_ratio_percent / 100)
        .max(64)
}

/// The keys a branch summary must have.
const FOLD_KEYS: &[&str] = &[
    "goal",
    "outcome",
    "key_findings",
    "decisions",
    "files_read",
    "files_modified",
    "commands",
    "errors",
    "open_issues",
    "facts",
];

/// A branch that may be folded now.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub branch: Branch,
    /// Members still shown (live, truncated, or reduced), in ledger order:
    /// what the fold replaces.
    pub shown: Vec<String>,
    /// What those members cost in the view now (stubs as sent).
    pub view_tokens: u32,
    /// What the branch's members cost as originals.
    pub original_tokens: u32,
}

/// The branch ids whose fold was attempted: named by a `purpose: fold`
/// usage report.
pub fn attempted(items: &[LedgerItem]) -> HashSet<String> {
    items
        .iter()
        .filter(|i| i.kind == ItemKind::UsageReport)
        .filter_map(|i| serde_json::from_str::<Value>(&i.content).ok())
        .filter(|v| v["purpose"] == "fold")
        .filter_map(|v| v["branch"].as_str().map(str::to_string))
        .collect()
}

/// Closed branches worth trying to fold now, oldest first.
pub fn candidates(
    items: &[LedgerItem],
    operations: &[ContextOperation],
    view: &[ViewItem],
    settings: &FoldSettings,
    min_savings: u32,
) -> Vec<Candidate> {
    let mut step_of_run: HashMap<&str, usize> = HashMap::new();
    for item in items {
        let next = step_of_run.len();
        step_of_run.entry(item.run_id.as_str()).or_insert(next);
    }
    let last = step_of_run.len().saturating_sub(1);
    let recent_from = (last + 1).saturating_sub(settings.recency_steps as usize);
    let by_id: HashMap<&str, &ViewItem> = view.iter().map(|v| (v.item.id.as_str(), v)).collect();
    let tried = attempted(items);
    let mut out = Vec::new();
    for b in branch::branches(operations) {
        if !matches!(b.status, Status::Closed(_)) || tried.contains(&b.id) {
            continue;
        }
        let members: Vec<&ViewItem> = b
            .items
            .iter()
            .filter_map(|id| by_id.get(id.as_str()).copied())
            .collect();
        if members
            .iter()
            .any(|v| step_of_run[v.item.run_id.as_str()] >= recent_from)
        {
            continue;
        }
        let shown: Vec<&ViewItem> = members
            .iter()
            .copied()
            .filter(|v| {
                matches!(
                    v.state,
                    ItemState::Live | ItemState::Truncated | ItemState::Reduced
                )
            })
            .collect();
        let view_tokens: u32 = shown
            .iter()
            .map(|v| match &v.stub {
                Some(stub) => estimate::item_tokens(stub),
                None => v.item.token_estimate,
            })
            .sum();
        if shown.is_empty() || view_tokens < min_savings {
            continue;
        }
        let original_tokens = members.iter().map(|v| v.item.token_estimate).sum();
        out.push(Candidate {
            shown: shown.iter().map(|v| v.item.id.clone()).collect(),
            view_tokens,
            original_tokens,
            branch: b,
        });
    }
    out
}

/// Failures among `ids` that no later success of the same tool on the same
/// target, also among `ids`, recovered: what a summary must record as
/// unresolved (`CX-4c`).
pub fn unresolved_failures(items: &[LedgerItem], ids: &[String]) -> Vec<String> {
    let set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let calls = calls_by_id(items);
    let mut open: Vec<(String, String, String)> = Vec::new();
    for result in items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolResult && set.contains(i.id.as_str()))
    {
        let Some(call) = result.refs.first().and_then(|id| calls.get(id)) else {
            continue;
        };
        let target = call
            .arguments
            .get("path")
            .or_else(|| call.arguments.get("command"))
            .map(|v| v.to_string())
            .unwrap_or_default();
        let key = (call.function_name.clone(), target);
        if is_failure(&result.content) {
            open.retain(|(t, a, _)| (t, a) != (&key.0, &key.1));
            let line = result.content.lines().next().unwrap_or("").to_string();
            open.push((key.0, key.1, format!("{}: {line}", call.function_name)));
        } else {
            open.retain(|(t, a, _)| (t, a) != (&key.0, &key.1));
        }
    }
    open.into_iter().map(|(_, _, e)| e).collect()
}

/// Parse and check a branch summary (`CX-4c`).
pub fn validate(
    reply: &str,
    modified: &[String],
    unresolved: &[String],
    cap_tokens: u32,
) -> Result<Checked, String> {
    let text = reply.trim();
    let (Some(start), Some(end)) = (text.find('{'), text.rfind('}')) else {
        return Err("the reply holds no JSON object".into());
    };
    if end < start {
        return Err("the reply holds no JSON object".into());
    }
    let value: Value =
        serde_json::from_str(&text[start..=end]).map_err(|e| format!("invalid JSON: {e}"))?;
    let object = value.as_object().ok_or("the reply is not a JSON object")?;
    for key in FOLD_KEYS {
        if !object.contains_key(*key) {
            return Err(format!("missing field \"{key}\""));
        }
    }
    // Reuse compaction's checks (files, labels, statuses), with the cap
    // applied to the branch rendering below instead.
    let mut as_compaction = value.clone();
    as_compaction["next_steps"] = Value::Array(Vec::new());
    // A branch's own list must be complete: `AC-EX-6` counts first replies
    // strictly, so nothing is filled in here.
    let reported: Vec<String> =
        serde_json::from_value(value["files_modified"].clone()).unwrap_or_default();
    let missing = compaction::missing_files(&reported, modified);
    let digest = compaction::validate(&as_compaction.to_string(), modified, u32::MAX)?.digest;
    if !missing.is_empty() {
        return Err(format!(
            "files_modified must list every changed file; missing: {}",
            missing.join(", ")
        ));
    }
    if !unresolved.is_empty() && !digest.errors.iter().any(|e| e.status == "unresolved") {
        return Err(format!(
            "errors must record the unresolved failure(s): {}",
            unresolved.join("; ")
        ));
    }
    let tokens = estimate::text_tokens(&render(&digest, "", "", "", 0));
    let trimmed = compaction::check_size(
        tokens,
        cap_tokens,
        asked_tokens(cap_tokens).saturating_sub(GOAL_TOKENS),
    )?;
    Ok(Checked { digest, trimmed })
}

/// The deterministic branch summary (`CX-4b` (3)).
pub fn fallback(items: &[LedgerItem], ids: &[String], branch: &Branch) -> Digest {
    let mut digest = compaction::fallback(items, ids);
    digest.goal = branch.label.clone();
    digest.outcome = branch
        .status
        .outcome()
        .map(|o| o.as_str().to_string())
        .unwrap_or_default();
    let note = compaction::work_in_progress(items, ids)
        .into_iter()
        .find(|entry| entry.starts_with("last note: "));
    digest.facts.extend(note.map(|fact| compaction::Fact {
        fact,
        label: "confirmed".into(),
    }));
    // compaction's fallback marks every failure unresolved; keep only those
    // the branch never recovered from.
    let unresolved = unresolved_failures(items, ids);
    for e in &mut digest.errors {
        if !unresolved
            .iter()
            .any(|u| e.error.starts_with(u.as_str()) || u.starts_with(&e.error))
        {
            e.status = "resolved".into();
        }
    }
    digest
}

/// Merge chunk digests into one (the reduce step of `CX-4b`'s map-reduce),
/// mechanically: lists concatenated without duplicates, the first goal and
/// the last outcome kept.
pub fn merge(digests: Vec<Digest>) -> Digest {
    let mut out = Digest::default();
    fn extend(into: &mut Vec<String>, from: Vec<String>) {
        for x in from {
            if !into.contains(&x) {
                into.push(x);
            }
        }
    }
    for d in digests {
        if out.goal.is_empty() {
            out.goal = d.goal;
        }
        if !d.outcome.is_empty() {
            out.outcome = d.outcome;
        }
        extend(&mut out.key_findings, d.key_findings);
        extend(&mut out.decisions, d.decisions);
        extend(&mut out.files_read, d.files_read);
        extend(&mut out.files_modified, d.files_modified);
        extend(&mut out.commands, d.commands);
        extend(&mut out.open_issues, d.open_issues);
        for e in d.errors {
            if let Some(same) = out.errors.iter_mut().find(|x| x.error == e.error) {
                same.status = e.status;
            } else {
                out.errors.push(e);
            }
        }
        for f in d.facts {
            if !out.facts.contains(&f) {
                out.facts.push(f);
            }
        }
    }
    out
}

/// Split `ids` into chunks whose transcripts fit `max_tokens` each, in
/// order. An item too large on its own is a chunk of its own (its
/// transcript caps it).
pub fn chunks(
    items: &[LedgerItem],
    view: &[ViewItem],
    ids: &[String],
    item_cap_tokens: u32,
    max_tokens: u32,
) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut current: Vec<String> = Vec::new();
    for id in ids {
        current.push(id.clone());
        let text = compaction::transcript_of(items, view, &current, item_cap_tokens, true);
        if estimate::text_tokens(&text) > max_tokens && current.len() > 1 {
            let last = current.pop().expect("non-empty");
            out.push(std::mem::take(&mut current));
            current.push(last);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Shrink a branch summary until it renders within `cap_tokens`.
pub fn fit(digest: Digest, cap_tokens: u32) -> Digest {
    compaction::fit_as(digest, cap_tokens, |d| render(d, "", "", "", 0))
}

/// The summary item's text.
pub fn render(
    digest: &Digest,
    label: &str,
    outcome: &str,
    handles: &str,
    replaced_count: usize,
) -> String {
    let mut out = String::new();
    if replaced_count > 0 {
        out.push_str(&format!(
            "[Summary of a finished part of your own work, \"{label}\" ({outcome}), in place of \
             {replaced_count} items.\
{}]\n",
            compaction::originals_note(handles)
        ));
    }
    if !digest.goal.is_empty() {
        out.push_str(&format!("Goal: {}\n", digest.goal));
    }
    if !digest.outcome.is_empty() {
        out.push_str(&format!("Outcome: {}\n", digest.outcome));
    }
    if !digest.key_findings.is_empty() {
        out.push_str("Key findings:\n");
        for k in &digest.key_findings {
            out.push_str(&format!("- {k}\n"));
        }
    }
    out.push_str(&compaction::render(digest, "", 0));
    out
}

/// The handle a summary names for what it replaced: the item's own for one
/// item, else a range, `first..last`, which `context_recall` lists (D-094).
pub fn handles(ids: &[String]) -> String {
    match (ids.first(), ids.last()) {
        (Some(a), Some(b)) if a != b => format!("{}..{}", handle_for(a), handle_for(b)),
        (Some(a), _) => handle_for(a),
        _ => String::new(),
    }
}

/// A summary's errors as compaction stores them, for callers building one.
pub fn error(text: &str, unresolved: bool) -> DigestError {
    DigestError {
        error: text.to_string(),
        status: if unresolved { "unresolved" } else { "resolved" }.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::branch::Outcome;
    use crate::context::store::NewOperation;
    use crate::context::view::compute;
    use crate::context::{content_hash, new_id, OperationKind, Provenance};
    use crate::conversation::models::ToolCall;
    use serde_json::json;

    fn item(run: &str, kind: ItemKind, content: &str, refs: &[&str]) -> LedgerItem {
        LedgerItem {
            id: new_id("itm"),
            seq: 0,
            conversation_id: "c".into(),
            run_id: run.into(),
            turn: 1,
            kind,
            content: content.into(),
            token_estimate: estimate::item_tokens(content),
            provenance: Provenance::Untrusted,
            refs: refs.iter().map(|r| r.to_string()).collect(),
            branch_id: None,
            content_hash: content_hash(kind, content),
            created_at: 0,
        }
    }

    fn call(id: &str, name: &str, args: Value) -> String {
        serde_json::to_string(&[ToolCall {
            id: id.into(),
            function_name: name.into(),
            arguments: args,
        }])
        .unwrap()
    }

    fn op(o: NewOperation, seq: u64) -> ContextOperation {
        ContextOperation {
            id: new_id("op"),
            seq,
            conversation_id: "c".into(),
            kind: o.kind,
            item_ids: o.item_ids,
            reason: o.reason,
            decided_by: o.decided_by,
            branch_id: o.branch_id,
            created_at: 0,
        }
    }

    /// system, user, then `steps` steps each reading a large file; returns
    /// the items and the ids of steps 1..=n's members.
    fn session(steps: usize) -> (Vec<LedgerItem>, Vec<Vec<String>>) {
        let mut items = vec![
            item("r0", ItemKind::System, "sys", &[]),
            item("r0", ItemKind::UserMessage, "task", &[]),
        ];
        let mut units = Vec::new();
        for s in 1..=steps {
            let run = format!("r{s}");
            let id = format!("c{s}");
            let a = item(&run, ItemKind::AssistantMessage, "reading", &[]);
            let c = item(
                &run,
                ItemKind::ToolCall,
                &call(&id, "read_file", json!({"path": format!("f{s}.rs")})),
                &[&id],
            );
            let r = item(
                &format!("r{}", s + 1),
                ItemKind::ToolResult,
                &"fn f() { let x = 1; }\n".repeat(120),
                &[&id, "read_file"],
            );
            units.push(vec![a.id.clone(), c.id.clone(), r.id.clone()]);
            items.extend([a, c, r]);
        }
        (items, units)
    }

    fn closed(ids: Vec<String>) -> (Branch, Vec<ContextOperation>) {
        let (_, open) = branch::open("explore", None, ids[..1].to_vec(), "t").unwrap();
        let ops = vec![op(open, 1)];
        let b = branch::branches(&ops).remove(0);
        let close = branch::close(&b, Outcome::Resolved, ids, "", "t").unwrap();
        let mut ops = ops;
        ops.push(op(close, 2));
        (branch::branches(&ops).remove(0), ops)
    }

    #[test]
    fn a_closed_branch_outside_the_recency_window_is_a_candidate() {
        let (items, units) = session(8);
        let ids: Vec<String> = units[..3].concat();
        let (_, ops) = closed(ids.clone());
        let view = compute(&items, &ops);
        let found = candidates(&items, &ops, &view, &FoldSettings::default(), 800);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].shown, ids);
        assert!(found[0].view_tokens >= 800);
        // In the recency window: not yet.
        let late: Vec<String> = units[5..].concat();
        let (_, ops) = closed(late);
        let view = compute(&items, &ops);
        assert!(candidates(&items, &ops, &view, &FoldSettings::default(), 800).is_empty());
    }

    #[test]
    fn open_attempted_small_or_folded_branches_are_not_candidates() {
        let (items, units) = session(8);
        let ids: Vec<String> = units[..2].concat();
        // Open only.
        let (_, open) = branch::open("explore", None, ids[..1].to_vec(), "t").unwrap();
        let ops = vec![op(open, 1)];
        let view = compute(&items, &ops);
        assert!(candidates(&items, &ops, &view, &FoldSettings::default(), 800).is_empty());
        // Too small for the savings asked.
        let (b, ops) = closed(ids.clone());
        let view = compute(&items, &ops);
        assert!(candidates(&items, &ops, &view, &FoldSettings::default(), 100_000).is_empty());
        // Already attempted.
        let mut tried = items.clone();
        tried.push(item(
            "r9",
            ItemKind::UsageReport,
            &json!({"purpose": "fold", "branch": b.id}).to_string(),
            &[],
        ));
        let view = compute(&tried, &ops);
        assert!(candidates(&tried, &ops, &view, &FoldSettings::default(), 800).is_empty());
        // Folded.
        let mut folded = ops.clone();
        folded.push(op(branch::fold(&b, ids, "r", "t").unwrap(), 3));
        let view = compute(&items, &folded);
        assert!(candidates(&items, &folded, &view, &FoldSettings::default(), 800).is_empty());
    }

    fn good_reply(files: &[&str], errors: Value) -> String {
        json!({
            "goal": "find where add is defined",
            "outcome": "found it in f1.rs",
            "key_findings": ["add lives in f1.rs"],
            "decisions": ["edit f1.rs, because the bug is there"],
            "files_read": ["f1.rs"],
            "files_modified": files,
            "commands": [],
            "errors": errors,
            "open_issues": [],
            "facts": [{"fact": "codename Bluefinch", "label": "confirmed"}]
        })
        .to_string()
    }

    #[test]
    fn validation_requires_every_field_files_and_unresolved_errors() {
        let ok = validate(
            &good_reply(&["a.rs"], json!([])),
            &["a.rs".into()],
            &[],
            1_000,
        );
        let digest = ok.unwrap();
        assert_eq!(digest.digest.goal, "find where add is defined");
        assert_eq!(digest.digest.key_findings, vec!["add lives in f1.rs"]);

        let mut missing: Value = serde_json::from_str(&good_reply(&[], json!([]))).unwrap();
        missing.as_object_mut().unwrap().remove("key_findings");
        assert!(validate(&missing.to_string(), &[], &[], 1_000)
            .unwrap_err()
            .contains("key_findings"));
        assert!(
            validate(&good_reply(&[], json!([])), &["b.rs".into()], &[], 1_000)
                .unwrap_err()
                .contains("b.rs")
        );
        let unresolved = vec!["run_command: exit code 1".to_string()];
        assert!(
            validate(&good_reply(&[], json!([])), &[], &unresolved, 1_000)
                .unwrap_err()
                .contains("unresolved")
        );
        assert!(validate(
            &good_reply(
                &[],
                json!([{"error": "tests fail", "status": "unresolved"}])
            ),
            &[],
            &unresolved,
            1_000
        )
        .is_ok());
        assert!(validate(&good_reply(&[], json!([])), &[], &[], 10)
            .unwrap_err()
            .contains("cap"));
        assert!(validate("no json here", &[], &[], 1_000).is_err());
    }

    #[test]
    fn the_request_names_the_changed_files_and_each_open_failure_once() {
        let failure = "run_command: exit code 1".to_string();
        let known = known_facts(&["a.rs".into(), "b.rs".into()], &[failure.clone(), failure]);
        assert!(known.contains("files_modified: a.rs, b.rs\n"));
        assert_eq!(known.matches("run_command").count(), 1);
        assert_eq!(known_facts(&[], &[]), "");
    }

    #[test]
    fn unresolved_failures_are_those_never_followed_by_success() {
        let mut items = Vec::new();
        let mut ids = Vec::new();
        for (n, (cmd, out)) in [
            ("cargo test", "exit code 101\nfailed"),
            ("cargo build", "exit code 1\nerror"),
            ("cargo test", "exit code 0\nok"),
        ]
        .iter()
        .enumerate()
        {
            let id = format!("k{n}");
            let c = item(
                "r1",
                ItemKind::ToolCall,
                &call(&id, "run_command", json!({"command": cmd})),
                &[&id],
            );
            let r = item("r2", ItemKind::ToolResult, out, &[&id, "run_command"]);
            ids.extend([c.id.clone(), r.id.clone()]);
            items.extend([c, r]);
        }
        let open = unresolved_failures(&items, &ids);
        assert_eq!(open, vec!["run_command: exit code 1".to_string()]);
    }

    #[test]
    fn the_fallback_names_the_branch_and_keeps_recovered_errors_resolved() {
        let (items, units) = session(2);
        let ids = units.concat();
        let (b, _) = closed(ids.clone());
        let d = fallback(&items, &ids, &b);
        assert_eq!(d.goal, "explore");
        assert_eq!(d.outcome, "resolved");
        assert_eq!(d.files_read, vec!["f1.rs", "f2.rs"]);
        let text = render(&d, &b.label, "resolved", &handles(&ids), ids.len());
        assert!(text.starts_with("[Summary of a finished part of your own work, \"explore\" (resolved), in place of 6 items."));
        assert!(text.contains(&handle_for(&ids[0])));
        assert!(!text.contains("Task:"));
    }

    #[test]
    fn chunks_split_a_large_branch_in_order_and_merge_unites_them() {
        let (items, units) = session(6);
        let ids = units.concat();
        let view = compute(&items, &[]);
        let whole =
            estimate::text_tokens(&compaction::transcript_of(&items, &view, &ids, 1_500, true));
        let parts = chunks(&items, &view, &ids, 1_500, whole / 3);
        assert!(parts.len() >= 3, "{}", parts.len());
        assert_eq!(parts.concat(), ids, "every item once, in order");
        for p in &parts {
            let t = compaction::transcript_of(&items, &view, p, 1_500, true);
            assert!(estimate::text_tokens(&t) <= whole / 3 || p.len() == 1);
        }
        let a = Digest {
            goal: "g".into(),
            files_read: vec!["a".into()],
            errors: vec![error("e", true)],
            ..Digest::default()
        };
        let b = Digest {
            outcome: "done".into(),
            files_read: vec!["a".into(), "b".into()],
            errors: vec![error("e", false)],
            ..Digest::default()
        };
        let m = merge(vec![a, b]);
        assert_eq!(m.goal, "g");
        assert_eq!(m.outcome, "done");
        assert_eq!(m.files_read, vec!["a", "b"]);
        assert_eq!(
            m.errors,
            vec![error("e", false)],
            "a later chunk resolved it"
        );
    }

    #[test]
    fn fit_shrinks_a_summary_to_its_cap() {
        let d = Digest {
            goal: "g".into(),
            key_findings: (0..50).map(|i| format!("finding number {i}")).collect(),
            files_read: (0..50).map(|i| format!("src/file_{i}.rs")).collect(),
            ..Digest::default()
        };
        let fitted = fit(d, 60);
        assert!(estimate::text_tokens(&render(&fitted, "", "", "", 0)) <= 60);
        assert_eq!(fitted.goal, "g");
    }

    #[test]
    fn the_prompt_states_the_cap() {
        let p = prompt(200);
        assert!(p.starts_with("You summarize one finished part"));
        assert!(p.contains("at most 2 entries") && p.contains("under about 90 words"));
        assert!(!p.contains("{{"));
    }

    #[test]
    fn eagerness_decides_when_to_fold() {
        let eager = FoldSettings::default();
        assert!(eager.should_fold(0.0, 0));
        let balanced = FoldSettings {
            eagerness: Eagerness::Balanced { floor_percent: 30 },
            ..eager
        };
        assert!(!balanced.should_fold(0.2, 0));
        assert!(balanced.should_fold(0.3, 0));
        assert!(balanced.should_fold(0.1, 1));
        let lazy = FoldSettings {
            eagerness: Eagerness::Lazy,
            ..eager
        };
        assert!(!lazy.should_fold(0.9, 0));
        assert!(lazy.should_fold(0.1, 1));
        let _ = OperationKind::Fold;
    }
}
