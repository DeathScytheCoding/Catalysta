//! Last-resort compaction (`CX-7`, `CX-4c`, `CX-11`), PB-022.
//!
//! When levels 0–2 of the pressure ladder cannot bring a request within
//! budget, the oldest part of the working context is replaced by one summary
//! item holding a structured **state digest**. This module holds the pure
//! parts: which items are replaced, the summarizer's input, the digest's
//! mechanical validation, the deterministic fallback, and the summary text.
//! The pipeline makes the summarizer request and commits the result.
//!
//! * **Kept verbatim:** pinned items (system and user messages) and the last
//!   `keep_steps` steps. A tool result whose call is replaced is replaced
//!   with it, so no pair is split.
//! * **Target (K-041):** the request should end at or below `target_percent`
//!   of the budget. Fewer recent steps are kept, down to
//!   [`TARGET_KEEP_STEPS`], and then the summary is trimmed, to reach it.
//! * **Earlier summaries are absorbed (D-065):** every shown summary (from
//!   folds and earlier compactions) is replaced too, so one summary is ever
//!   shown; kept verbatim forever, they piled up until each compaction freed
//!   almost nothing (the Arm C smoke, S7-08). The model summarizes only the
//!   newly replaced items; the absorbed summaries are parsed back into their
//!   fields ([`parse`]) and merged in mechanically ([`absorb`]): the newest
//!   entries first, every file changed anywhere in the stretch kept from the
//!   ledger ([`expand`]). Fitting the cap drops the oldest commands and files
//!   read before decisions, errors, issues, and facts. (A first version had
//!   the model rewrite the carried digest on every compaction, which in the
//!   A/C re-smoke cost about 4,400 tokens per compaction and half the run's
//!   wall clock.)
//! * **Work in progress (K-041):** every digest ends with what the agent was
//!   in the middle of ([`work_in_progress`]), read from the ledger whether the
//!   model or the fallback wrote the rest. Trimming removes it last.
//! * **Reasoning (K-048):** the summarizer is shown the end of each replaced
//!   step's reasoning, because a thinking model often says only there what it
//!   found and decided. The reasoning itself stays out of the context.
//! * **The user's request (K-061):** the summarizer is shown it and asked for
//!   the next steps, because pinned messages are not among the replaced items.
//! * **Validation (`CX-4c`):** the reply must be one JSON object with every
//!   digest field; a file the replaced steps changed (from the ledger's
//!   successful file-changing calls) that it leaves out is added; the rendered
//!   summary must fit `summary_cap_percent` of the input budget. One retry,
//!   then the fallback built from the ledger.
//! * **Nothing is lost silently (D-114):** when neither the model nor an
//!   absorbed summary names a failure that is still open, the ledger's newest
//!   ones are added; and a summary that had to be trimmed says how many changed
//!   files and open failures it no longer lists ([`LeftOut`]).
//! * **Originals stay** in the ledger behind `ctx_` handles; the summary names
//!   the replaced range and that `context_recall` can bring items back.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::truncation::is_failure;
use super::view::{ItemState, ViewItem};
use super::{estimate, ItemKind, LedgerItem};
use crate::conversation::models::ToolCall;
use crate::conversation::Message;

/// Tools whose successful call changes the file at `path` (or `from`/`to`).
pub const FILE_CHANGE_TOOLS: &[&str] = &[
    "edit_file",
    "write_file",
    "delete_file",
    "move_file",
    "copy_file",
];

/// Who decided a compaction, as recorded.
pub const DECIDER: &str = "harness:CX-7";

/// Compaction settings (D-046(5)); per profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionSettings {
    /// Compact when the request would exceed this share of the input budget
    /// (level 3), or the guard would refuse it.
    pub trigger_percent: u32,
    /// A compaction aims to leave the request at or below this share of the
    /// input budget, so the next one is not due a step later (K-041). When
    /// that cannot be reached, a result that fits is accepted.
    #[serde(default = "default_target_percent")]
    pub target_percent: u32,
    /// The last this many steps are kept verbatim.
    pub keep_steps: u32,
    /// The summary may take at most this share of the input budget.
    pub summary_cap_percent: u32,
}

/// The sliding window's target, so the two are compared alike (D-081).
fn default_target_percent() -> u32 {
    70
}

/// The fewest recent steps kept to reach the target; only a request that
/// would not fit at all goes down to the newest step alone.
pub const TARGET_KEEP_STEPS: u32 = 2;

impl Default for CompactionSettings {
    fn default() -> Self {
        Self {
            trigger_percent: 85,
            target_percent: default_target_percent(),
            keep_steps: 4,
            summary_cap_percent: 15,
        }
    }
}

/// The most next steps a digest keeps.
const MOST_NEXT_STEPS: usize = 3;

/// The summarizer's instructions (`SP-6`), with `{{entries}}` and `{{words}}`
/// for the size to stay under.
pub const SUMMARIZER_PROMPT: &str = include_str!("../../prompts/compaction.md");

/// The summarizer is asked for this share of the real cap: models write a
/// little past the size they are given (median 16% over in EXP-1, K-040).
const ASK_PERCENT: u32 = 75;

/// A valid reply up to this share of the cap is trimmed to it, not refused.
const TRIM_PERCENT: u32 = 125;

/// The size to ask the summarizer for when validation allows `cap_tokens`.
pub fn asked_tokens(cap_tokens: u32) -> u32 {
    (u64::from(cap_tokens) * u64::from(ASK_PERCENT) / 100) as u32
}

/// About how long one summary entry is, in tokens.
const ENTRY_TOKENS: u32 = 30;

/// The fewest entries a summary is asked for, however small its cap.
const LEAST_ENTRIES: u32 = 2;

/// The most entries a summary is asked for, however large its cap: the rest
/// of the cap is for the earlier summaries' entries.
const MOST_ENTRIES: u32 = 25;

/// How many entries fit into `asked_tokens`. Models keep to a number of
/// entries better than to a number of tokens (B-031).
pub(crate) fn asked_entries(asked_tokens: u32) -> u32 {
    (asked_tokens / ENTRY_TOKENS).clamp(LEAST_ENTRIES, MOST_ENTRIES)
}

/// The compaction summarizer's system prompt for a digest capped at
/// `cap_tokens`: [`SUMMARIZER_PROMPT`] with the size to stay under
/// ([`asked_tokens`]).
pub fn prompt(cap_tokens: u32) -> String {
    let asked = asked_tokens(cap_tokens);
    SUMMARIZER_PROMPT
        .trim_end()
        .replace("{{entries}}", &asked_entries(asked).to_string())
        .replace("{{words}}", &(asked * 3 / 4).to_string())
}

/// A summarizer reply that passed validation.
#[derive(Clone, Debug, PartialEq)]
pub struct Checked {
    pub digest: Digest,
    /// Whether the reply was slightly over its cap, so that the summary has
    /// to be trimmed. It is usable, but does not count as valid on the first
    /// reply (`AC-EX-6`).
    pub trimmed: bool,
}

/// Whether a summary of `tokens` has to be trimmed to `cap_tokens`.
///
/// # Errors
/// When it is too far over the cap to be trimmed.
pub(crate) fn check_size(tokens: u32, cap_tokens: u32, asked_tokens: u32) -> Result<bool, String> {
    if u64::from(tokens) * 100 > u64::from(cap_tokens) * u64::from(TRIM_PERCENT) {
        return Err(format!(
            "it is too long ({tokens} tokens; the cap is {cap_tokens}): keep only the {} most \
             important entries, each one short sentence",
            asked_entries(asked_tokens)
        ));
    }
    Ok(tokens > cap_tokens)
}

/// A state digest (`CX-7`), or a branch summary (`CX-4`), which adds the
/// branch's goal, outcome, and key findings and has no next steps.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Digest {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub goal: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_findings: Vec<String>,
    pub decisions: Vec<String>,
    pub files_read: Vec<String>,
    pub files_modified: Vec<String>,
    pub commands: Vec<String>,
    pub errors: Vec<DigestError>,
    pub open_issues: Vec<String>,
    pub facts: Vec<Fact>,
    /// What the agent was in the middle of, taken from the ledger
    /// ([`work_in_progress`]), never from the model. Compaction digests only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub in_progress: Vec<String>,
    /// What the agent should do next for the user's request, the very next
    /// action first. Compaction digests only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next_steps: Vec<String>,
    /// What had to be left out. Counted here, never by the model.
    #[serde(skip)]
    pub left_out: LeftOut,
}

/// Changed files and open failures that a summary has no room for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeftOut {
    pub files: usize,
    pub failures: usize,
}

impl LeftOut {
    fn line(self) -> Option<String> {
        let part = |n: usize, what: &str| (n > 0).then(|| format!("{n} {what}"));
        let parts: Vec<String> = [
            part(self.files, "changed file(s)"),
            part(self.failures, "earlier failure(s) without a later success"),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DigestError {
    pub error: String,
    pub status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub fact: String,
    pub label: String,
}

fn step_index(items: &[LedgerItem]) -> HashMap<&str, usize> {
    let mut steps: HashMap<&str, usize> = HashMap::new();
    for item in items {
        let next = steps.len();
        steps.entry(item.run_id.as_str()).or_insert(next);
    }
    steps
}

/// The ids of the items a compaction replaces, in ledger order: shown items
/// older than the last `keep_steps` steps, except pinned items, plus every
/// shown summary, plus any result whose call is replaced. Empty when nothing
/// qualifies or only a lone summary would be replaced.
pub fn select(items: &[LedgerItem], view: &[ViewItem], keep_steps: u32) -> Vec<String> {
    let steps = step_index(items);
    let last = steps.len().saturating_sub(1);
    let cutoff = (last + 1).saturating_sub(keep_steps as usize);
    let state: HashMap<&str, ItemState> =
        view.iter().map(|v| (v.item.id.as_str(), v.state)).collect();
    let shown = |i: &LedgerItem| {
        matches!(
            state.get(i.id.as_str()),
            Some(ItemState::Live | ItemState::Truncated | ItemState::Reduced)
        )
    };
    // Every shown summary is absorbed, whatever step recorded it: a summary
    // always stands for older history (D-065).
    let mut chosen: Vec<&LedgerItem> = items
        .iter()
        .filter(|i| shown(i))
        .filter(|i| {
            i.kind == ItemKind::Summary
                || (steps[i.run_id.as_str()] < cutoff
                    && matches!(
                        i.kind,
                        ItemKind::AssistantMessage | ItemKind::ToolCall | ItemKind::ToolResult
                    ))
        })
        .collect();
    let replaced_calls: HashSet<&str> = chosen
        .iter()
        .filter(|i| i.kind == ItemKind::ToolCall)
        .flat_map(|i| i.refs.iter().map(String::as_str))
        .collect();
    for item in items.iter().filter(|i| {
        i.kind == ItemKind::ToolResult
            && steps[i.run_id.as_str()] >= cutoff
            && shown(i)
            && i.refs
                .first()
                .is_some_and(|c| replaced_calls.contains(c.as_str()))
    }) {
        chosen.push(item);
    }
    chosen.sort_by_key(|i| i.seq);
    // A replaced range must leave something worth summarizing, and more than
    // a lone summary (re-summarizing one summary frees nothing).
    let summaries = chosen
        .iter()
        .filter(|i| i.kind == ItemKind::Summary)
        .count();
    if summaries == chosen.len() && summaries < 2 {
        return Vec::new();
    }
    if !chosen
        .iter()
        .any(|i| i.kind != ItemKind::AssistantMessage || !i.content.is_empty())
    {
        return Vec::new();
    }
    chosen.into_iter().map(|i| i.id.clone()).collect()
}

/// `replaced` plus, recursively, the items each replaced summary replaced:
/// the whole stretch of history the new digest stands for.
pub fn expand(items: &[LedgerItem], replaced: &[String]) -> Vec<String> {
    let by_id: HashMap<&str, &LedgerItem> = items.iter().map(|i| (i.id.as_str(), i)).collect();
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut stack: Vec<String> = replaced.iter().rev().cloned().collect();
    while let Some(id) = stack.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        if let Some(item) = by_id.get(id.as_str()) {
            if item.kind == ItemKind::Summary {
                stack.extend(item.refs.iter().rev().cloned());
            }
        }
        out.push(id);
    }
    let order: HashMap<&str, u64> = items.iter().map(|i| (i.id.as_str(), i.seq)).collect();
    out.sort_by_key(|id| order.get(id.as_str()).copied().unwrap_or(u64::MAX));
    out
}

/// The list headings [`render`] and the fold renderer write, as [`parse`]
/// recognises them.
const DIGEST_SECTIONS: &[&str] = &[
    "Decisions:",
    "Files read:",
    "Files modified:",
    "Commands:",
    "Errors:",
    "Open issues:",
    "Facts:",
    "Key findings:",
    "Work in progress:",
    "Next steps:",
    LEFT_OUT,
];

/// The heading of [`LeftOut`]. [`parse`] skips what stands below it: the next
/// summary counts for itself.
const LEFT_OUT: &str = "Not listed for lack of room:";

/// How an open failure taken from the ledger begins. The next summary takes
/// them from the ledger again, so an absorbed one is not carried on.
const STILL_FAILING: &str = "no success since: ";

/// The most open failures added from the ledger.
const MOST_FAILURES: usize = 2;

/// A rendered summary (a compaction's or a fold's) read back into its
/// fields. A fold's goal and outcome become one confirmed fact and its key
/// findings confirmed facts, since a compaction digest has no such fields.
/// An entry or field rendered over several lines (its text held a newline)
/// is read back whole: a line that is neither an entry, a heading nor a
/// labelled field continues the one before it.
pub fn parse(text: &str) -> Digest {
    /// Where a line that is neither an entry nor a heading belongs: an entry
    /// or a field that held a newline was rendered over several lines.
    #[derive(Clone, Copy)]
    enum Last {
        Nothing,
        Task,
        Goal,
        Outcome,
        Entry,
    }
    let mut d = Digest::default();
    let mut section = "";
    let mut goal = String::new();
    let mut outcome = String::new();
    let mut last = Last::Nothing;
    for line in text.lines() {
        if let Some(entry) = line.strip_prefix("- ") {
            let entry = entry.trim().to_string();
            let tagged = |e: &str| -> Option<(String, String)> {
                let rest = e.strip_prefix('[')?;
                let (tag, body) = rest.split_once("] ")?;
                Some((tag.to_string(), body.to_string()))
            };
            last = Last::Entry;
            match section {
                "Decisions:" => d.decisions.push(entry),
                "Files read:" => d.files_read.push(entry),
                "Files modified:" => d.files_modified.push(entry),
                "Commands:" => d.commands.push(entry),
                "Open issues:" => d.open_issues.push(entry),
                "Work in progress:" => d.in_progress.push(entry),
                "Next steps:" => d.next_steps.push(entry),
                "Key findings:" => d.facts.push(Fact {
                    fact: entry,
                    label: "confirmed".into(),
                }),
                "Errors:" => {
                    let (status, error) =
                        tagged(&entry).unwrap_or(("unresolved".into(), entry.clone()));
                    d.errors.push(DigestError { error, status });
                }
                "Facts:" => {
                    let (label, fact) = tagged(&entry).unwrap_or(("assumed".into(), entry.clone()));
                    d.facts.push(Fact { fact, label });
                }
                _ => last = Last::Nothing,
            }
        } else if line.starts_with("Task: ") {
            // Summaries from before B-031 guessed the task; the request itself
            // is in the context.
            section = "";
            last = Last::Task;
        } else if let Some(g) = line.strip_prefix("Goal: ") {
            goal = g.trim().to_string();
            section = "";
            last = Last::Goal;
        } else if let Some(o) = line.strip_prefix("Outcome: ") {
            outcome = o.trim().to_string();
            section = "";
            last = Last::Outcome;
        } else if let Some(heading) = DIGEST_SECTIONS.iter().find(|h| line.trim() == **h) {
            section = heading;
            last = Last::Nothing;
        } else if line.trim().is_empty() || line.starts_with('[') && matches!(last, Last::Nothing) {
            // A blank line, or the summary's bracketed header.
        } else {
            let more = line.trim_end();
            let add = |s: &mut String| {
                s.push('\n');
                s.push_str(more);
            };
            match last {
                Last::Goal => add(&mut goal),
                Last::Outcome => add(&mut outcome),
                Last::Entry => match section {
                    "Decisions:" => d.decisions.last_mut().into_iter().for_each(add),
                    "Files read:" => d.files_read.last_mut().into_iter().for_each(add),
                    "Files modified:" => d.files_modified.last_mut().into_iter().for_each(add),
                    "Commands:" => d.commands.last_mut().into_iter().for_each(add),
                    "Open issues:" => d.open_issues.last_mut().into_iter().for_each(add),
                    "Work in progress:" => d.in_progress.last_mut().into_iter().for_each(add),
                    "Next steps:" => d.next_steps.last_mut().into_iter().for_each(add),
                    "Key findings:" | "Facts:" => {
                        d.facts
                            .last_mut()
                            .into_iter()
                            .for_each(|f| add(&mut f.fact));
                    }
                    "Errors:" => d
                        .errors
                        .last_mut()
                        .into_iter()
                        .for_each(|e| add(&mut e.error)),
                    _ => {}
                },
                Last::Task | Last::Nothing => {}
            }
        }
    }
    if !goal.is_empty() {
        d.facts.insert(
            0,
            Fact {
                fact: if outcome.is_empty() {
                    format!("finished part: {goal}")
                } else {
                    format!("finished part: {goal} ({outcome})")
                },
                label: "confirmed".into(),
            },
        );
    }
    d
}

/// Merge the summaries among `replaced` into `fresh`, the digest of the newly
/// replaced items: `fresh`'s entries first (newest), then each absorbed
/// summary's, newest summary first, without duplicates; every file changed
/// anywhere in the stretch (ledger truth) is listed. The caller fits the
/// result to the cap, which drops from the ends of the lists: the oldest
/// entries go first.
pub fn absorb(items: &[LedgerItem], replaced: &[String], fresh: Digest) -> Digest {
    let set: HashSet<&str> = replaced.iter().map(String::as_str).collect();
    let mut out = fresh;
    fn extend(into: &mut Vec<String>, from: Vec<String>) {
        for x in from {
            if !into.iter().any(|y| normalize(y) == normalize(&x)) {
                into.push(x);
            }
        }
    }
    out.in_progress = work_in_progress(items, replaced);
    let mut olds: Vec<&LedgerItem> = items
        .iter()
        .filter(|i| i.kind == ItemKind::Summary && set.contains(i.id.as_str()))
        .collect();
    olds.sort_by_key(|i| std::cmp::Reverse(i.seq));
    for old in olds {
        let d = parse(&old.content);
        // A newer summary's next steps replace the older ones.
        if out.next_steps.is_empty() {
            out.next_steps = d.next_steps;
        }
        extend(&mut out.decisions, d.decisions);
        extend(&mut out.files_modified, d.files_modified);
        extend(&mut out.open_issues, d.open_issues);
        extend(&mut out.files_read, d.files_read);
        extend(&mut out.commands, d.commands);
        // Only what the newer stretch says nothing about is carried over.
        for w in d.in_progress {
            let kind = w.split_once(": ").map(|(kind, _)| kind);
            if !out
                .in_progress
                .iter()
                .any(|x| x.split_once(": ").map(|(kind, _)| kind) == kind)
            {
                out.in_progress.push(w);
            }
        }
        for e in d.errors {
            if !e.error.starts_with(STILL_FAILING) && !out.errors.iter().any(|x| x.error == e.error)
            {
                out.errors.push(e);
            }
        }
        for f in d.facts {
            if !out.facts.iter().any(|x| x.fact == f.fact) {
                out.facts.push(f);
            }
        }
    }
    let stretch = expand(items, replaced);
    extend(&mut out.files_modified, modified_files(items, &stretch));
    if !out.errors.iter().any(|e| e.status == "unresolved") {
        let mut failing = still_failing(items, &stretch);
        let rest = failing.split_off(failing.len().min(MOST_FAILURES));
        out.left_out.failures = rest.len();
        out.errors
            .extend(failing.into_iter().map(|error| DigestError {
                error,
                status: "unresolved".into(),
            }));
    }
    out
}

/// Failed calls among `ids`, the newest first, whose tool never succeeded on
/// the same target afterwards, in the replaced stretch or after it.
fn still_failing(items: &[LedgerItem], ids: &[String]) -> Vec<String> {
    let set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let calls = calls_by_id(items);
    let mut settled: HashSet<(String, String)> = HashSet::new();
    let mut out = Vec::new();
    for result in items
        .iter()
        .rev()
        .filter(|i| i.kind == ItemKind::ToolResult)
    {
        let Some(call) = result.refs.first().and_then(|id| calls.get(id)) else {
            continue;
        };
        let target = ["path", "command"]
            .iter()
            .find_map(|key| call.arguments.get(key).and_then(|v| v.as_str()))
            .unwrap_or_default();
        // The first one seen from the end decides for the earlier ones.
        if settled.insert((call.function_name.clone(), target.to_string()))
            && set.contains(result.id.as_str())
            && is_failure(&result.content)
        {
            out.push(format!(
                "{STILL_FAILING}{} {} -> {}",
                call.function_name,
                one_line(target, 120),
                first_line(&result.content, 80)
            ));
        }
    }
    out
}

/// About how long the end of the latest reasoning is there, in tokens.
const THOUGHT_TOKENS: u32 = 100;

/// The most changed files a work-in-progress section names.
const IN_PROGRESS_FILES: usize = 8;

/// What the agent was in the middle of when `replaced` ends (K-041): the
/// files changed (newest first, with how each was last changed), the last
/// command and its result, the latest assistant text, and the end of the
/// latest reasoning. One entry per kind,
/// `kind: text`; a kind with nothing to report is left out.
pub fn work_in_progress(items: &[LedgerItem], replaced: &[String]) -> Vec<String> {
    let set: HashSet<&str> = replaced.iter().map(String::as_str).collect();
    let calls = calls_by_id(items);
    let mut files: Vec<(String, &str)> = Vec::new();
    let mut command = None;
    let mut note = None;
    let steps = replied_in(items, &set);
    let thought = items
        .iter()
        .rev()
        .find(|i| i.kind == ItemKind::Reasoning && steps.contains(i.run_id.as_str()))
        .map(|i| one_line(&tail_text(&i.content, THOUGHT_TOKENS), usize::MAX))
        .filter(|text| !text.is_empty());
    for item in items.iter().rev().filter(|i| set.contains(i.id.as_str())) {
        if item.kind == ItemKind::AssistantMessage && note.is_none() {
            let text = one_line(&item.content, 400);
            if !text.is_empty() {
                note = Some(text);
            }
        }
        if item.kind != ItemKind::ToolResult {
            continue;
        }
        let Some(call) = item.refs.first().and_then(|id| calls.get(id)) else {
            continue;
        };
        let argument = |key: &str| call.arguments.get(key).and_then(|v| v.as_str());
        if call.function_name == "run_command" && command.is_none() {
            command = Some(format!(
                "{} -> {}",
                one_line(argument("command").unwrap_or(""), 160),
                one_line(&item.content, 160)
            ));
        }
        if FILE_CHANGE_TOOLS.contains(&call.function_name.as_str()) && !is_failure(&item.content) {
            let how = match call.function_name.as_str() {
                "write_file" if argument("mode") == Some("append") => "appended to",
                "write_file" => "written",
                "edit_file" => "edited",
                "delete_file" => "deleted",
                "move_file" => "moved here",
                _ => "copied here",
            };
            if let Some(path) = argument("path").or_else(|| argument("to")) {
                if !files.iter().any(|(f, _)| normalize(f) == normalize(path)) {
                    files.push((path.to_string(), how));
                }
            }
        }
    }
    let mut out = Vec::new();
    if !files.is_empty() {
        let more = files.len().saturating_sub(IN_PROGRESS_FILES);
        let mut list: Vec<String> = files
            .iter()
            .take(IN_PROGRESS_FILES)
            .map(|(path, how)| format!("{path} ({how})"))
            .collect();
        if more > 0 {
            list.push(format!("and {more} more"));
        }
        out.push(format!("files changed last: {}", list.join(", ")));
    }
    out.extend(command.map(|c| format!("last command: {c}")));
    out.extend(note.map(|n| format!("last note: {n}")));
    out.extend(thought.map(|t| format!("last thought: {t}")));
    out
}

/// `text` on one line, cut to `max_chars`.
fn one_line(text: &str, max_chars: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = line.chars().take(max_chars).collect();
    if out.len() < line.len() {
        out.push('…');
    }
    out
}

pub(crate) fn calls_by_id(items: &[LedgerItem]) -> HashMap<String, ToolCall> {
    items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolCall)
        .flat_map(|i| serde_json::from_str::<Vec<ToolCall>>(&i.content).unwrap_or_default())
        .map(|c| (c.id.clone(), c))
        .collect()
}

pub(crate) fn normalize(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_lowercase()
}

/// Files the replaced items changed: successful file-changing calls among
/// them (paths as the model wrote them, first spelling kept).
pub fn modified_files(items: &[LedgerItem], replaced: &[String]) -> Vec<String> {
    let replaced: HashSet<&str> = replaced.iter().map(String::as_str).collect();
    let calls = calls_by_id(items);
    let mut files: Vec<String> = Vec::new();
    for result in items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolResult && replaced.contains(i.id.as_str()))
        .filter(|i| !is_failure(&i.content))
    {
        let Some(call) = result.refs.first().and_then(|id| calls.get(id)) else {
            continue;
        };
        if !FILE_CHANGE_TOOLS.contains(&call.function_name.as_str()) {
            continue;
        }
        for key in ["path", "to", "from"] {
            if call.function_name != "move_file" && key == "from" {
                continue;
            }
            if let Some(p) = call.arguments.get(key).and_then(|v| v.as_str()) {
                if !files.iter().any(|f| normalize(f) == normalize(p)) {
                    files.push(p.to_string());
                }
            }
        }
    }
    files
}

/// The steps whose reply is among `replaced`.
fn replied_in<'a>(items: &'a [LedgerItem], replaced: &HashSet<&str>) -> HashSet<&'a str> {
    items
        .iter()
        .filter(|i| matches!(i.kind, ItemKind::AssistantMessage | ItemKind::ToolCall))
        .filter(|i| replaced.contains(i.id.as_str()))
        .map(|i| i.run_id.as_str())
        .collect()
}

/// The items among `replaced` that are not summaries: what the model
/// summarizes. Earlier summaries are merged in afterwards (D-065).
pub fn fresh_items(items: &[LedgerItem], replaced: &[String]) -> Vec<String> {
    let summaries: HashSet<&str> = items
        .iter()
        .filter(|i| i.kind == ItemKind::Summary)
        .map(|i| i.id.as_str())
        .collect();
    replaced
        .iter()
        .filter(|id| !summaries.contains(id.as_str()))
        .cloned()
        .collect()
}

/// The summarizer's request for a compaction that replaces `replaced`, its
/// digest capped at `cap_tokens` and each transcript item at
/// `item_cap_tokens`.
pub fn request(
    items: &[LedgerItem],
    view: &[ViewItem],
    replaced: &[String],
    cap_tokens: u32,
    item_cap_tokens: u32,
) -> Vec<Message> {
    let fresh = fresh_items(items, replaced);
    let history = transcript(items, view, &fresh, item_cap_tokens);
    vec![
        Message::system(prompt(cap_tokens)),
        Message::user(summarizer_input(items, &history, item_cap_tokens)),
    ]
}

/// The most of the user's messages that a summarizer is shown, in tokens.
const USER_REQUEST_TOKENS: u32 = 2_000;

/// The most user messages shown: the first, which usually states the task, and
/// the latest ones.
const MOST_USER_MESSAGES: usize = 8;

/// What the user asked for, so that a summary serves it (K-061). User messages
/// are pinned and therefore never among the replaced items.
fn user_request(items: &[LedgerItem], max_tokens: u32) -> String {
    let messages: Vec<&str> = items
        .iter()
        .filter(|i| i.kind == ItemKind::UserMessage)
        .map(|i| i.content.trim())
        .collect();
    let shown = messages.len().min(MOST_USER_MESSAGES);
    let left_out = messages.len() - shown;
    let each = max_tokens / shown.max(1) as u32;
    let mut out = String::new();
    for (at, message) in messages.iter().enumerate() {
        if (1..=left_out).contains(&at) {
            if at == 1 {
                out.push_str(&format!("[{left_out} messages left out]\n\n"));
            }
            continue;
        }
        out.push_str(&cap_text(message, each));
        out.push_str("\n\n");
    }
    out
}

/// The summarizer's user message: the user's request, the history and what
/// to do. The instruction stands after the long text,
/// because small models lose one that stands only before it (B-031).
fn summarizer_input(items: &[LedgerItem], history: &str, item_cap_tokens: u32) -> String {
    let request_tokens = USER_REQUEST_TOKENS.min(item_cap_tokens.saturating_mul(2));
    format!(
        "# The user's request\n\n{}# The agent's history to summarize\n\n{history}# Your \
         reply\n\nWrite the JSON object now, for the agent that continues the user's request.",
        user_request(items, request_tokens)
    )
}

/// The item cap a summarizer request starts with, in tokens.
pub const ITEM_CAP_TOKENS: u32 = 1_500;

/// The item cap at which a request stops shrinking.
const LEAST_ITEM_CAP_TOKENS: u32 = 100;

/// The largest request that `fits`, halving the item cap from
/// [`ITEM_CAP_TOKENS`] (`CX-13`). The smallest one is returned when none fits.
pub fn largest_fitting(
    request: impl Fn(u32) -> Vec<Message>,
    fits: impl Fn(&[Message]) -> bool,
) -> Vec<Message> {
    let mut item_cap = ITEM_CAP_TOKENS;
    loop {
        let messages = request(item_cap);
        if fits(&messages) || item_cap <= LEAST_ITEM_CAP_TOKENS {
            return messages;
        }
        item_cap /= 2;
    }
}

/// The summarizer's input: the replaced items as a transcript, each capped
/// at `item_cap_tokens` (head and tail kept). Items are shown as the view
/// shows them (stubs for truncated items), with the end of the reasoning
/// behind each replaced reply (K-048).
pub fn transcript(
    items: &[LedgerItem],
    view: &[ViewItem],
    replaced: &[String],
    item_cap_tokens: u32,
) -> String {
    transcript_of(items, view, replaced, item_cap_tokens, false)
}

/// [`transcript`], with each item's original content instead of its stub
/// when `originals` (folding reads originals, D-064(4)).
pub fn transcript_of(
    items: &[LedgerItem],
    view: &[ViewItem],
    replaced: &[String],
    item_cap_tokens: u32,
    originals: bool,
) -> String {
    let replaced: HashSet<&str> = replaced.iter().map(String::as_str).collect();
    let calls = calls_by_id(items);
    let steps = if originals {
        HashSet::new()
    } else {
        replied_in(items, &replaced)
    };
    let mut out = String::new();
    for v in view {
        // A compaction shows the reasoning behind each replaced reply; a fold
        // the branch's own.
        let explains = steps.contains(v.item.run_id.as_str())
            || (originals && replaced.contains(v.item.id.as_str()));
        if v.item.kind == ItemKind::Reasoning && explains {
            let end = tail_text(
                &v.item.content,
                item_cap_tokens * REASONING_CAP_PERCENT / 100,
            );
            if !end.is_empty() {
                out.push_str(&format!("### reasoning\n{end}\n\n"));
            }
            continue;
        }
        if !replaced.contains(v.item.id.as_str()) {
            continue;
        }
        let content = if originals {
            v.item.content.as_str()
        } else {
            v.stub.as_deref().unwrap_or(&v.item.content)
        };
        // Earlier summaries are read whole: their content is what the new
        // digest must carry forward (D-065).
        let cap = if v.item.kind == ItemKind::Summary {
            u32::MAX
        } else {
            item_cap_tokens
        };
        let label = match v.item.kind {
            ItemKind::AssistantMessage => "assistant".to_string(),
            ItemKind::ToolCall => "tool calls".to_string(),
            ItemKind::ToolResult => {
                let tool = v.item.refs.get(1).cloned().unwrap_or_else(|| "tool".into());
                let args = v
                    .item
                    .refs
                    .first()
                    .and_then(|id| calls.get(id))
                    .map(|c| cap_arguments(&c.arguments, item_cap_tokens).to_string())
                    .unwrap_or_default();
                format!("result of {tool} {args}")
            }
            other => other.as_str().to_string(),
        };
        if content.trim().is_empty() {
            continue;
        }
        out.push_str(&format!("### {label}\n{}\n\n", cap_text(content, cap)));
    }
    out
}

/// The share of the item cap that a step's reasoning takes in the transcript.
const REASONING_CAP_PERCENT: u32 = 60;

/// The end of `text`, about `max_tokens` long: reasoning ends in what the
/// agent concluded.
fn tail_text(text: &str, max_tokens: u32) -> String {
    let text = text.trim();
    if estimate::text_tokens(text) <= max_tokens {
        return text.to_string();
    }
    // About 4 bytes per token.
    let start = ceil(text, text.len().saturating_sub(max_tokens as usize * 4));
    format!("[...] {}", &text[start..])
}

/// The most a string argument takes in a result's heading, in tokens. The
/// heading only says which call this was; the call itself is its own entry.
const HEADING_ARGUMENT_TOKENS: u32 = 100;

/// `arguments` with every long string cut, still valid JSON: a `write_file`
/// call's heading would otherwise repeat the whole file, and no item cap
/// could make the summarizer's request fit (K-041).
fn cap_arguments(arguments: &Value, item_cap_tokens: u32) -> Value {
    let cap = item_cap_tokens.min(HEADING_ARGUMENT_TOKENS);
    match arguments {
        Value::String(text) => Value::String(cap_text(text, cap)),
        Value::Array(list) => list.iter().map(|v| cap_arguments(v, cap)).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(key, v)| (key.clone(), cap_arguments(v, cap)))
            .collect(),
        other => other.clone(),
    }
}

/// `text` cut to about `max_tokens`, keeping the head and the tail.
pub(crate) fn cap_text(text: &str, max_tokens: u32) -> String {
    if estimate::text_tokens(text) <= max_tokens {
        return text.to_string();
    }
    // About 4 bytes per token; keep two thirds head, one third tail.
    let budget = max_tokens as usize * 4;
    let head = floor(text, budget * 2 / 3);
    let tail_start = ceil(text, text.len().saturating_sub(budget / 3));
    format!(
        "{}\n[... {} tokens elided ...]\n{}",
        &text[..head],
        estimate::text_tokens(text).saturating_sub(max_tokens),
        &text[tail_start.max(head)..]
    )
}

fn floor(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn ceil(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at += 1;
    }
    at
}

/// The changed files `modified` that `listed` leaves out.
pub(crate) fn missing_files(listed: &[String], modified: &[String]) -> Vec<String> {
    let listed: Vec<String> = listed.iter().map(|f| normalize(f)).collect();
    modified
        .iter()
        .filter(|m| {
            let m = normalize(m);
            !listed
                .iter()
                .any(|l| *l == m || l.ends_with(&format!("/{m}")) || m.ends_with(&format!("/{l}")))
        })
        .cloned()
        .collect()
}

/// Parse and check a summarizer reply (`CX-4c`). A changed file the reply
/// leaves out is added from the ledger's list, `modified`, not refused: the
/// ledger is the authority on it, and the rest of the digest is worth keeping.
pub fn validate(reply: &str, modified: &[String], cap_tokens: u32) -> Result<Checked, String> {
    let text = reply.trim();
    let start = text.find('{').ok_or("the reply holds no JSON object")?;
    let end = text.rfind('}').ok_or("the reply holds no JSON object")?;
    if end < start {
        return Err("the reply holds no JSON object".into());
    }
    let value: Value =
        serde_json::from_str(&text[start..=end]).map_err(|e| format!("invalid JSON: {e}"))?;
    let object = value.as_object().ok_or("the reply is not a JSON object")?;
    for key in [
        "decisions",
        "files_read",
        "files_modified",
        "commands",
        "errors",
        "open_issues",
        "facts",
        "next_steps",
    ] {
        if !object.contains_key(key) {
            return Err(format!("missing field \"{key}\""));
        }
    }
    let mut digest: Digest =
        serde_json::from_value(value).map_err(|e| format!("a field has the wrong type: {e}"))?;
    digest.in_progress.clear();
    digest.next_steps.truncate(MOST_NEXT_STEPS);
    for e in &digest.errors {
        if e.status != "resolved" && e.status != "unresolved" {
            return Err(format!(
                "error status must be resolved or unresolved, not {:?}",
                e.status
            ));
        }
    }
    for f in &digest.facts {
        if f.label != "confirmed" && f.label != "assumed" {
            return Err(format!(
                "fact label must be confirmed or assumed, not {:?}",
                f.label
            ));
        }
    }
    let tokens = estimate::text_tokens(&render(&digest, "", 0));
    let trimmed = check_size(tokens, cap_tokens, asked_tokens(cap_tokens))?;
    let missing = missing_files(&digest.files_modified, modified);
    digest.files_modified.extend(missing);
    Ok(Checked { digest, trimmed })
}

fn first_line(text: &str, max_chars: usize) -> String {
    let line = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let mut out: String = line.chars().take(max_chars).collect();
    if out.len() < line.len() {
        out.push('…');
    }
    out
}

/// The deterministic digest (`CX-4b` (3)): built from the ledger alone.
pub fn fallback(items: &[LedgerItem], replaced: &[String]) -> Digest {
    let set: HashSet<&str> = replaced.iter().map(String::as_str).collect();
    let calls = calls_by_id(items);
    let mut digest = Digest {
        files_modified: modified_files(items, replaced),
        ..Digest::default()
    };
    for result in items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolResult && set.contains(i.id.as_str()))
    {
        let Some(call) = result.refs.first().and_then(|id| calls.get(id)) else {
            continue;
        };
        let failed = is_failure(&result.content);
        match call.function_name.as_str() {
            "read_file" => {
                if let Some(p) = call.arguments.get("path").and_then(|v| v.as_str()) {
                    if !failed && !digest.files_read.iter().any(|f| f == p) {
                        digest.files_read.push(p.to_string());
                    }
                }
            }
            "run_command" => {
                let command = call
                    .arguments
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                digest.commands.push(format!(
                    "{} -> {}",
                    first_line(command, 120),
                    first_line(&result.content, 80)
                ));
            }
            _ => {}
        }
        if failed {
            digest.errors.push(DigestError {
                error: format!(
                    "{}: {}",
                    call.function_name,
                    first_line(&result.content, 160)
                ),
                status: "unresolved".into(),
            });
        }
    }
    digest
}

/// Remove the least needed entry of a digest: files read and commands first;
/// then from the longest of the facts, open issues, resolved errors, key
/// findings and decisions (findings and decisions last when equal). Changed
/// files and unresolved errors go only when nothing else is left, then the work
/// in progress, and the next steps last of all. False when the digest is empty. Lists hold the newest entries first, so the oldest go.
fn drop_least_needed(digest: &mut Digest) -> bool {
    if digest.files_read.pop().is_some() || digest.commands.pop().is_some() {
        return true;
    }
    let resolved = |e: &DigestError| e.status == "resolved";
    let lengths = [
        digest.facts.len(),
        digest.open_issues.len(),
        digest.errors.iter().filter(|e| resolved(e)).count(),
        digest.key_findings.len(),
        digest.decisions.len(),
    ];
    let longest = lengths.iter().copied().max().unwrap_or(0);
    if longest > 0 {
        match lengths.iter().position(|n| *n == longest) {
            Some(0) => drop(digest.facts.pop()),
            Some(1) => drop(digest.open_issues.pop()),
            Some(2) => {
                if let Some(at) = digest.errors.iter().rposition(resolved) {
                    digest.errors.remove(at);
                }
            }
            Some(3) => drop(digest.key_findings.pop()),
            _ => drop(digest.decisions.pop()),
        }
        return true;
    }
    if digest.files_modified.pop().is_some() {
        digest.left_out.files += 1;
        return true;
    }
    if digest.errors.pop().is_some() {
        digest.left_out.failures += 1;
        return true;
    }
    digest.in_progress.pop().is_some() || digest.next_steps.pop().is_some()
}

/// Shrink a digest, the least needed entries first, until `render` of it is
/// within `cap_tokens` (a summary must always fit).
pub(crate) fn fit_as(
    mut digest: Digest,
    cap_tokens: u32,
    render: impl Fn(&Digest) -> String,
) -> Digest {
    while estimate::text_tokens(&render(&digest)) > cap_tokens {
        if !drop_least_needed(&mut digest) {
            break;
        }
    }
    digest
}

/// [`fit_as`] for a compaction digest.
pub fn fit(digest: Digest, cap_tokens: u32) -> Digest {
    fit_as(digest, cap_tokens, |d| render(d, "", 0))
}

/// How a summary's reader gets at what it replaced: `handles` as
/// [`super::folding::handles`] writes them, or empty when the reader has no
/// `context_recall` tool, which is then not mentioned (D-094).
pub fn originals_note(handles: &str) -> String {
    if handles.is_empty() {
        String::new()
    } else if handles.contains("..") {
        format!(
            " The originals are kept: context_recall with handle \"{handles}\" lists them, each \
             with its own handle."
        )
    } else {
        format!(" The original is kept: context_recall with handle \"{handles}\" returns it.")
    }
}

/// The summary item's text.
pub fn render(digest: &Digest, handles: &str, replaced_count: usize) -> String {
    let mut out = String::new();
    if replaced_count > 0 {
        out.push_str(&format!(
            "[Summary of your own earlier work in this conversation, in place of {replaced_count} \
             items. The changes it lists are yours; go on from where it ends.\
{}]\n",
            originals_note(handles)
        ));
    }
    let list = |out: &mut String, title: &str, items: &[String]| {
        if !items.is_empty() {
            out.push_str(&format!("{title}:\n"));
            for i in items {
                out.push_str(&format!("- {i}\n"));
            }
        }
    };
    list(&mut out, "Decisions", &digest.decisions);
    list(&mut out, "Files read", &digest.files_read);
    list(&mut out, "Files modified", &digest.files_modified);
    list(&mut out, "Commands", &digest.commands);
    if !digest.errors.is_empty() {
        out.push_str("Errors:\n");
        for e in &digest.errors {
            out.push_str(&format!("- [{}] {}\n", e.status, e.error));
        }
    }
    list(&mut out, "Open issues", &digest.open_issues);
    if !digest.facts.is_empty() {
        out.push_str("Facts:\n");
        for f in &digest.facts {
            out.push_str(&format!("- [{}] {}\n", f.label, f.fact));
        }
    }
    list(&mut out, "Work in progress", &digest.in_progress);
    list(&mut out, "Next steps", &digest.next_steps);
    if let Some(line) = digest.left_out.line() {
        out.push_str(&format!("{LEFT_OUT}\n- {line}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::view::compute;
    use crate::context::ContextOperation;
    use crate::context::{content_hash, new_id, Provenance};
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

    fn calls(list: &[(&str, &str, Value)]) -> String {
        serde_json::to_string(
            &list
                .iter()
                .map(|(id, name, args)| ToolCall {
                    id: id.to_string(),
                    function_name: name.to_string(),
                    arguments: args.clone(),
                })
                .collect::<Vec<_>>(),
        )
        .unwrap()
    }

    /// system/user, then 6 steps; step k calls ck and step k+1 holds its result.
    fn session() -> Vec<LedgerItem> {
        let mut items = vec![
            item("r0", ItemKind::System, "sys", &[]),
            item(
                "r0",
                ItemKind::UserMessage,
                "Fix the parser in src/parse.rs",
                &[],
            ),
        ];
        let plan: Vec<(&str, Value, &str)> = vec![
            (
                "read_file",
                json!({"path": "src/parse.rs"}),
                "fn parse() {}",
            ),
            (
                "edit_file",
                json!({"path": "src/parse.rs", "old_text": "a", "new_text": "b"}),
                "edited src/parse.rs",
            ),
            (
                "run_command",
                json!({"command": "cargo test"}),
                "exit code 101\nerror[E0425]: x",
            ),
            (
                "write_file",
                json!({"path": "src/new.rs", "content": "x"}),
                "wrote src/new.rs",
            ),
            (
                "edit_file",
                json!({"path": "src/gone.rs"}),
                "error (not_found): src/gone.rs",
            ),
            ("list_dir", json!({}), "src/"),
        ];
        for (k, (tool, args, result)) in plan.into_iter().enumerate() {
            let run = format!("r{}", k + 1);
            let id = format!("c{k}");
            items.push(item(
                &run,
                ItemKind::AssistantMessage,
                &format!("step {k}"),
                &[],
            ));
            items.push(item(
                &run,
                ItemKind::ToolCall,
                &calls(&[(&id, tool, args)]),
                &[&id],
            ));
            let next = format!("r{}", k + 2);
            items.push(item(&next, ItemKind::ToolResult, result, &[&id, tool]));
        }
        for (i, it) in items.iter_mut().enumerate() {
            it.seq = i as u64 + 1;
        }
        items
    }

    #[test]
    fn select_keeps_pinned_items_the_tail_and_pairs() {
        let items = session();
        let view = compute(&items, &[]);
        let replaced = select(&items, &view, 4);
        // 8 steps (r0..r7): keep r4..r7; replace r1..r3 items, plus the
        // result in r4 of the call made in r3.
        let by_id: HashMap<&str, &LedgerItem> = items.iter().map(|i| (i.id.as_str(), i)).collect();
        assert!(replaced.iter().all(|id| !matches!(
            by_id[id.as_str()].kind,
            ItemKind::System | ItemKind::UserMessage
        )));
        let runs: Vec<&str> = replaced
            .iter()
            .map(|id| by_id[id.as_str()].run_id.as_str())
            .collect();
        assert!(
            runs.iter().all(|r| ["r1", "r2", "r3", "r4"].contains(r)),
            "{runs:?}"
        );
        let result_of_c2 = items
            .iter()
            .find(|i| {
                i.refs.first().map(String::as_str) == Some("c2") && i.kind == ItemKind::ToolResult
            })
            .unwrap();
        assert!(
            replaced.contains(&result_of_c2.id),
            "the result follows its call"
        );
        assert!(select(&items, &view, 100).is_empty());
    }

    /// `session()` with steps r1..r4's items compacted into a summary that
    /// was recorded in r5 (as a compaction at step 5 would record it).
    fn session_with_summary() -> (Vec<LedgerItem>, Vec<ContextOperation>, LedgerItem) {
        let mut items = session();
        let old: Vec<String> = items
            .iter()
            .filter(|i| ["r1", "r2", "r3", "r4"].contains(&i.run_id.as_str()))
            .filter(|i| !matches!(i.kind, ItemKind::System | ItemKind::UserMessage))
            .map(|i| i.id.clone())
            .collect();
        let digest = Digest {
            next_steps: vec!["run the tests".into()],
            decisions: vec!["keep parse() pure, because callers share it".into()],
            files_modified: vec!["src/parse.rs".into()],
            errors: vec![DigestError {
                error: "cargo test: E0425".into(),
                status: "unresolved".into(),
            }],
            open_issues: vec!["tests still fail".into()],
            facts: vec![Fact {
                fact: "codename Bluefinch".into(),
                label: "confirmed".into(),
            }],
            ..Digest::default()
        };
        let mut summary = item(
            "r5",
            ItemKind::Summary,
            &render(&digest, "ctx_a..ctx_b", old.len()),
            &[],
        );
        summary.refs = old.clone();
        summary.seq = items.len() as u64 + 1;
        // Recorded where r5's items are, before the rest of r5..r7.
        let at = items.iter().position(|i| i.run_id == "r5").unwrap();
        items.insert(at, summary.clone());
        for (i, it) in items.iter_mut().enumerate() {
            it.seq = i as u64 + 1;
        }
        let summary = items
            .iter()
            .find(|i| i.kind == ItemKind::Summary)
            .unwrap()
            .clone();
        let ops = vec![ContextOperation {
            id: "op1".into(),
            seq: 1,
            conversation_id: "c".into(),
            kind: crate::context::OperationKind::Compact,
            item_ids: old,
            reason: String::new(),
            decided_by: DECIDER.into(),
            branch_id: None,
            created_at: 0,
        }];
        (items, ops, summary)
    }

    #[test]
    fn select_absorbs_an_earlier_summary_and_expand_reaches_what_it_replaced() {
        let (items, ops, summary) = session_with_summary();
        let view = compute(&items, &ops);
        let replaced = select(&items, &view, 2);
        assert!(
            replaced.contains(&summary.id),
            "the old summary is absorbed"
        );
        // The items the old summary replaced are already out of the view.
        assert!(summary.refs.iter().all(|id| !replaced.contains(id)));
        let expanded = expand(&items, &replaced);
        assert!(summary.refs.iter().all(|id| expanded.contains(id)));
        // src/parse.rs was edited in r2, inside the old summary's range: the
        // new digest must still list it.
        let modified = modified_files(&items, &expanded);
        assert!(modified.iter().any(|f| f == "src/parse.rs"), "{modified:?}");
        assert!(!modified_files(&items, &replaced)
            .iter()
            .any(|f| f == "src/parse.rs"));
        // Keeping 4 steps leaves nothing older but the summary itself: a lone
        // summary is not re-summarized.
        assert!(select(&items, &view, 4).is_empty());
    }

    #[test]
    fn a_rendered_summary_parses_back_into_its_fields() {
        let digest = Digest {
            next_steps: vec!["run the tests".into()],
            decisions: vec!["keep parse() pure".into()],
            files_read: vec!["src/a.rs".into()],
            files_modified: vec!["src/b.rs".into()],
            commands: vec!["cargo test -> exit 0".into()],
            errors: vec![DigestError {
                error: "E0425".into(),
                status: "unresolved".into(),
            }],
            open_issues: vec!["docs".into()],
            facts: vec![Fact {
                fact: "codename Bluefinch".into(),
                label: "confirmed".into(),
            }],
            ..Digest::default()
        };
        assert_eq!(parse(&render(&digest, "ctx_a..ctx_b", 9)), digest);
        // A fold summary: goal and outcome become a fact, findings facts.
        let fold = crate::context::folding::render(
            &Digest {
                goal: "find the bug".into(),
                outcome: "found".into(),
                key_findings: vec!["it is in a.rs".into()],
                ..Digest::default()
            },
            "explore",
            "resolved",
            "ctx_a",
            3,
        );
        let parsed = parse(&fold);
        assert_eq!(parsed.facts[0].fact, "finished part: find the bug (found)");
        assert_eq!(parsed.facts[1].fact, "it is in a.rs");
    }

    #[test]
    fn parsing_keeps_entries_that_span_several_lines() {
        // Review fix: a summarizer string with a newline renders over two
        // lines; reading it back must keep the second line in the entry, and
        // the entries after it, instead of taking it for a heading.
        let digest = Digest {
            decisions: vec![
                "Use JSON.\nKeep timestamps in UTC.".into(),
                "Amounts are integer cents.".into(),
            ],
            files_modified: vec!["ledger.py".into()],
            errors: vec![DigestError {
                error: "pytest failed:\nassert 2 == 3".into(),
                status: "unresolved".into(),
            }],
            facts: vec![Fact {
                fact: "The CLI is argparse.\nSubcommands nest.".into(),
                label: "confirmed".into(),
            }],
            ..Digest::default()
        };
        let back = parse(&render(&digest, "ctx_a..ctx_b", 3));
        assert_eq!(back.decisions, digest.decisions);
        assert_eq!(back.files_modified, digest.files_modified);
        assert_eq!(back.errors, digest.errors);
        assert_eq!(back.facts, digest.facts);
    }

    #[test]
    fn absorbing_merges_old_summaries_after_the_new_digest_and_keeps_every_changed_file() {
        let (items, ops, summary) = session_with_summary();
        let view = compute(&items, &ops);
        let replaced = select(&items, &view, 2);
        let fresh = Digest {
            decisions: vec!["add new.rs".into()],
            commands: vec!["list_dir".into()],
            ..Digest::default()
        };
        let merged = absorb(&items, &replaced, fresh);
        assert_eq!(
            merged.next_steps,
            vec!["run the tests"],
            "carried, as the new digest names none"
        );
        assert_eq!(
            merged.decisions,
            vec!["add new.rs", "keep parse() pure, because callers share it"],
            "newest first"
        );
        assert!(merged.files_modified.iter().any(|f| f == "src/parse.rs"));
        assert!(merged.files_modified.iter().any(|f| f == "src/new.rs"));
        assert_eq!(merged.errors[0].error, "cargo test: E0425");
        assert_eq!(merged.open_issues, vec!["tests still fail"]);
        assert_eq!(merged.facts[0].fact, "codename Bluefinch");
        // Fitting drops commands and old reads before decisions.
        let wip = Digest {
            in_progress: merged.in_progress.clone(),
            ..Digest::default()
        };
        let room = estimate::text_tokens(&render(&wip, "", 0));
        let fitted = fit(merged.clone(), 80 + room);
        assert!(fitted.commands.len() <= 1);
        assert_eq!(fitted.decisions.first(), merged.decisions.first());
        // The model never sees the old summary: the transcript of the new
        // items only.
        let fresh_ids: Vec<String> = replaced
            .iter()
            .filter(|id| **id != summary.id)
            .cloned()
            .collect();
        let text = transcript(&items, &view, &fresh_ids, 1_500);
        assert!(!text.contains("keep parse() pure"));
    }

    #[test]
    fn repeated_compactions_keep_one_summary_instead_of_piling_them_up() {
        // The Arm C smoke's thrash (S7-08): summaries kept verbatim piled up
        // until compaction freed nothing. Thirty rounds of two new steps and
        // a compaction keeping the last two: one summary is ever shown.
        let mut items = vec![
            item("r0", ItemKind::System, "sys", &[]),
            item("r0", ItemKind::UserMessage, "task", &[]),
        ];
        let mut ops: Vec<ContextOperation> = Vec::new();
        let mut step = 0;
        for round in 0..30 {
            for _ in 0..2 {
                step += 1;
                let id = format!("c{step}");
                items.push(item(
                    &format!("r{step}"),
                    ItemKind::AssistantMessage,
                    "work",
                    &[],
                ));
                items.push(item(
                    &format!("r{step}"),
                    ItemKind::ToolCall,
                    &calls(&[(&id, "read_file", json!({"path": format!("f{step}.rs")}))]),
                    &[&id],
                ));
                items.push(item(
                    &format!("r{}", step + 1),
                    ItemKind::ToolResult,
                    &"text ".repeat(200),
                    &[&id, "read_file"],
                ));
            }
            for (i, it) in items.iter_mut().enumerate() {
                it.seq = i as u64 + 1;
            }
            let view = compute(&items, &ops);
            let replaced = select(&items, &view, 2);
            assert!(!replaced.is_empty(), "round {round}");
            let mut summary = item(
                &format!("r{}", step + 1),
                ItemKind::Summary,
                "[Context summary]",
                &[],
            );
            summary.refs = replaced.clone();
            summary.seq = items.len() as u64 + 1;
            items.push(summary);
            ops.push(ContextOperation {
                id: format!("op{round}"),
                seq: round + 1,
                conversation_id: "c".into(),
                kind: crate::context::OperationKind::Compact,
                item_ids: replaced,
                reason: String::new(),
                decided_by: DECIDER.into(),
                branch_id: None,
                created_at: 0,
            });
            let shown = compute(&items, &ops)
                .iter()
                .filter(|v| v.item.kind == ItemKind::Summary && v.state == ItemState::Live)
                .count();
            assert_eq!(shown, 1, "round {round}");
        }
    }

    #[test]
    fn the_prompt_states_the_cap() {
        let p = prompt(400);
        assert!(p.contains("at most 10 entries"), "75% of the cap: {p}");
        assert!(p.contains("under about 225 words"));
    }

    #[test]
    fn a_digest_that_absorbed_a_summary_takes_its_place_in_the_view() {
        let (mut items, mut ops, old) = session_with_summary();
        let view = compute(&items, &ops);
        let replaced = select(&items, &view, 2);
        let mut new = item("r7", ItemKind::Summary, "[Context summary: new]", &[]);
        new.refs = replaced.clone();
        new.seq = items.len() as u64 + 1;
        items.push(new.clone());
        ops.push(ContextOperation {
            id: "op2".into(),
            seq: 2,
            conversation_id: "c".into(),
            kind: crate::context::OperationKind::Compact,
            item_ids: replaced,
            reason: String::new(),
            decided_by: DECIDER.into(),
            branch_id: None,
            created_at: 0,
        });
        let view = compute(&items, &ops);
        let sent = crate::context::view::sent_items(&view);
        let kinds: Vec<ItemKind> = sent.iter().map(|s| s.kind).collect();
        // system, user, then the new digest where the old one was.
        assert_eq!(
            &kinds[..3],
            &[ItemKind::System, ItemKind::UserMessage, ItemKind::Summary]
        );
        assert_eq!(sent[2].id, new.id);
        assert!(sent.iter().all(|s| s.id != old.id));
        assert_eq!(kinds.iter().filter(|k| **k == ItemKind::Summary).count(), 1);
    }

    #[test]
    fn modified_files_come_from_successful_changes_only() {
        let items = session();
        let all: Vec<String> = items.iter().map(|i| i.id.clone()).collect();
        assert_eq!(
            modified_files(&items, &all),
            vec!["src/parse.rs".to_string(), "src/new.rs".to_string()]
        );
    }

    fn good_reply(files: &[&str]) -> String {
        json!({
            "next_steps": ["edit new.rs", "run the tests", "read the diff", "a fourth"],
            "decisions": ["use b instead of a, because the test expects it"],
            "files_read": ["src/parse.rs"],
            "files_modified": files,
            "commands": ["cargo test -> failed E0425"],
            "errors": [{"error": "E0425 in parse.rs", "status": "unresolved"}],
            "open_issues": ["make cargo test pass"],
            "facts": [{"fact": "tests use cargo", "label": "confirmed"}]
        })
        .to_string()
    }

    #[test]
    fn validation_accepts_a_complete_digest_even_inside_fences() {
        let modified = vec!["src/parse.rs".to_string(), "src/new.rs".to_string()];
        let reply = format!(
            "```json\n{}\n```",
            good_reply(&["./src/parse.rs", "src/new.rs"])
        );
        let checked = validate(&reply, &modified, 2_000).unwrap();
        assert!(!checked.trimmed);
        let digest = checked.digest;
        assert_eq!(digest.next_steps.len(), MOST_NEXT_STEPS);
    }

    #[test]
    fn validation_refuses_missing_fields_and_bad_labels() {
        let modified = vec!["src/parse.rs".to_string(), "src/new.rs".to_string()];
        assert!(validate("no json here", &modified, 2_000)
            .unwrap_err()
            .contains("no JSON"));
        let mut v: Value =
            serde_json::from_str(&good_reply(&["src/parse.rs", "src/new.rs"])).unwrap();
        v.as_object_mut().unwrap().remove("facts");
        assert!(validate(&v.to_string(), &modified, 2_000)
            .unwrap_err()
            .contains("facts"));
        let mut v: Value =
            serde_json::from_str(&good_reply(&["src/parse.rs", "src/new.rs"])).unwrap();
        v["facts"][0]["label"] = json!("probably");
        assert!(validate(&v.to_string(), &modified, 2_000)
            .unwrap_err()
            .contains("confirmed or assumed"));
        assert!(
            validate(&good_reply(&["src/parse.rs", "src/new.rs"]), &modified, 10)
                .unwrap_err()
                .contains("cap")
        );
    }

    #[test]
    fn a_changed_file_the_digest_leaves_out_is_added_from_the_ledger() {
        let modified = vec!["src/parse.rs".to_string(), "src/new.rs".to_string()];
        let digest = validate(&good_reply(&["./src/parse.rs"]), &modified, 2_000)
            .unwrap()
            .digest;
        assert_eq!(digest.files_modified, ["./src/parse.rs", "src/new.rs"]);
        assert_eq!(digest.open_issues, ["make cargo test pass"], "rest kept");
    }

    /// ledgerly r0 (K-041): `ledgerly.py` rebuilt from two large drafts, the
    /// second written without a word.
    fn rebuild_session() -> Vec<LedgerItem> {
        let body = "    parser.add_argument('--type', required=True)\n".repeat(300);
        let mut items = vec![item("r0", ItemKind::UserMessage, "Build ledgerly", &[])];
        let steps = [
            (
                "I will rebuild ledgerly.py from two draft files.",
                "_part_a.py",
            ),
            ("", "_part_b.py"),
            ("", "_part_c.py"),
        ];
        for (k, (text, path)) in steps.into_iter().enumerate() {
            let (run, id) = (format!("r{}", k + 1), format!("c{k}"));
            let write = json!({"path": path, "content": body});
            items.push(item(&run, ItemKind::AssistantMessage, text, &[]));
            let call = calls(&[(&id, "write_file", write)]);
            items.push(item(&run, ItemKind::ToolCall, &call, &[&id]));
            let refs = [id.as_str(), "write_file"];
            items.push(item(&run, ItemKind::ToolResult, "wrote the file", &refs));
        }
        for (i, it) in items.iter_mut().enumerate() {
            it.seq = i as u64 + 1;
        }
        items
    }

    #[test]
    fn large_writes_shrink_with_the_item_cap_in_the_transcript() {
        let items = rebuild_session();
        let view = compute(&items, &[]);
        let ids: Vec<String> = items[1..].iter().map(|i| i.id.clone()).collect();
        for originals in [false, true] {
            let tokens =
                |cap| estimate::text_tokens(&transcript_of(&items, &view, &ids, cap, originals));
            assert!(tokens(1_500) < 6_000, "{}", tokens(1_500));
            assert!(tokens(100) < 1_200, "{}", tokens(100));
        }
        // The heading stays one line of JSON naming the file.
        let text = transcript(&items, &view, &ids, 1_500);
        let heading = text
            .lines()
            .find_map(|l| l.strip_prefix("### result of write_file "))
            .unwrap();
        let arguments: Value = serde_json::from_str(heading).unwrap();
        assert_eq!(arguments["path"], "_part_a.py");
    }

    #[test]
    fn the_summarizer_sees_what_the_agent_decided_in_its_reasoning() {
        // mdsite r1 (K-048): a repair decided in a long reasoning, with a
        // reply that only says what is read next.
        let mut items = session();
        let at = items.iter().position(|i| i.run_id == "r2").unwrap();
        let long = "Reading on. ".repeat(3_000);
        let decided = format!("{long}rendered.append must take index.html. Fix. Let me read on.");
        items.insert(at, item("r2", ItemKind::Reasoning, &decided, &[]));
        let kept = items.iter().position(|i| i.run_id == "r7").unwrap();
        items.insert(kept, item("r7", ItemKind::Reasoning, "kept step", &[]));
        for (i, it) in items.iter_mut().enumerate() {
            it.seq = i as u64 + 1;
        }
        let view = compute(&items, &[]);
        let replaced = select(&items, &view, 4);
        let text = transcript(&items, &view, &replaced, 1_500);
        assert!(text.contains("rendered.append must take index.html. Fix."));
        assert!(!text.contains("kept step"), "only of replaced replies");
        assert!(estimate::text_tokens(&text) < 1_500, "only its end");
        // Folding reads branches as before.
        let fold = transcript_of(&items, &view, &replaced, 1_500, true);
        assert!(!fold.contains("### reasoning"));
        // Reasoning that is part of the branch is shown by its end.
        let mut branch = replaced.clone();
        branch.push(items[at].id.clone());
        let fold = transcript_of(&items, &view, &branch, 1_500, true);
        assert!(fold.contains("### reasoning\n[...] "));
        assert!(fold.contains("rendered.append must take index.html. Fix."));
        // The section read from the ledger has the last words of it too.
        let section = work_in_progress(&items, &replaced);
        let thought = section.last().unwrap();
        assert!(thought.starts_with("last thought: [...] "), "{thought}");
        assert!(thought.ends_with("index.html. Fix. Let me read on."));
        assert!(thought.len() < 500);
    }

    #[test]
    fn a_digest_carries_the_work_in_progress_until_a_newer_one_replaces_it() {
        let mut items = rebuild_session();
        let ids: Vec<String> = items[1..].iter().map(|i| i.id.clone()).collect();
        let first = absorb(&items, &ids, fallback(&items, &ids));
        assert_eq!(
            first.in_progress,
            [
                "files changed last: _part_c.py (written), _part_b.py (written), \
                 _part_a.py (written)",
                "last note: I will rebuild ledgerly.py from two draft files.",
            ]
        );
        assert_eq!(
            parse(&render(&first, "ctx_a", 9)).in_progress,
            first.in_progress
        );
        // It outlasts everything else when the digest is trimmed.
        let wip = Digest {
            in_progress: first.in_progress.clone(),
            left_out: LeftOut {
                files: first.files_modified.len(),
                failures: 0,
            },
            ..Digest::default()
        };
        let tiny = fit(
            first.clone(),
            estimate::text_tokens(&render(&wip, "", 0)) + 3,
        );
        assert_eq!(tiny.in_progress, first.in_progress);
        assert!(tiny.files_modified.is_empty() && tiny.facts.is_empty());

        // The next stretch deletes a draft and says nothing: its files replace
        // the old ones, the note is carried.
        let mut summary = item("r4", ItemKind::Summary, &render(&first, "ctx_a", 9), &[]);
        summary.refs = ids;
        let delete = calls(&[("c9", "delete_file", json!({"path": "_part_a.py"}))]);
        let from = items.len();
        items.push(summary);
        items.push(item("r4", ItemKind::ToolCall, &delete, &["c9"]));
        items.push(item(
            "r4",
            ItemKind::ToolResult,
            "deleted",
            &["c9", "delete_file"],
        ));
        for (i, it) in items.iter_mut().enumerate() {
            it.seq = i as u64 + 1;
        }
        let ids: Vec<String> = items[from..].iter().map(|i| i.id.clone()).collect();
        let second = absorb(&items, &ids, Digest::default());
        assert_eq!(
            second.in_progress,
            [
                "files changed last: _part_a.py (deleted)",
                "last note: I will rebuild ledgerly.py from two draft files.",
            ]
        );
    }

    #[test]
    fn a_reply_slightly_over_the_cap_is_accepted_for_trimming() {
        let modified = vec!["src/parse.rs".to_string()];
        let reply = good_reply(&["src/parse.rs"]);
        let size = |cap| validate(&reply, &modified, cap);
        let digest = size(u32::MAX).unwrap().digest;
        let tokens = estimate::text_tokens(&render(&digest, "", 0));
        assert!(!size(tokens).unwrap().trimmed);
        assert!(size(tokens - 1).unwrap().trimmed);
        // 25% over is the most that is trimmed.
        assert!(size(tokens * 100 / 125 + 1).unwrap().trimmed);
        let refused = size(tokens * 100 / 125 - 1).unwrap_err();
        assert!(refused.contains("cap") && refused.contains("most important entries"));
    }

    #[test]
    fn trimming_keeps_findings_and_decisions_over_reads_and_changed_files_longest() {
        let list = |name: &str| (0..6).map(|i| format!("{name} number {i}")).collect();
        let error = |status: &str| DigestError {
            error: format!("an error that is {status}"),
            status: status.into(),
        };
        let mut digest = Digest {
            decisions: list("decision"),
            key_findings: list("finding"),
            files_read: list("read"),
            files_modified: list("changed"),
            commands: list("command"),
            errors: vec![error("resolved"), error("unresolved")],
            open_issues: list("issue"),
            in_progress: vec!["last note: joining the drafts".into()],
            next_steps: vec!["join the drafts".into()],
            ..Digest::default()
        };
        let whole = digest.clone();
        while drop_least_needed(&mut digest) {
            let reads_left = digest.files_read.len() + digest.commands.len() > 0;
            if reads_left {
                assert_eq!(digest.key_findings, whole.key_findings);
                assert_eq!(digest.decisions, whole.decisions);
            }
            let others = digest.key_findings.len() + digest.decisions.len();
            if reads_left || others + digest.open_issues.len() > 0 {
                assert_eq!(digest.files_modified, whole.files_modified);
                assert!(digest.errors.contains(&whole.errors[1]));
            }
            if !digest.files_modified.is_empty() {
                assert_eq!(digest.in_progress, whole.in_progress);
            }
            if !digest.in_progress.is_empty() {
                assert_eq!(digest.next_steps, whole.next_steps);
            }
        }
        assert_eq!(digest.left_out.files, whole.files_modified.len());
        digest.left_out = LeftOut::default();
        assert_eq!(digest, Digest::default());
    }

    #[test]
    fn the_fallback_lists_reads_changes_commands_and_errors() {
        let items = session();
        let all: Vec<String> = items.iter().map(|i| i.id.clone()).collect();
        let d = fallback(&items, &all);
        assert_eq!(d.files_read, vec!["src/parse.rs"]);
        assert_eq!(d.files_modified, vec!["src/parse.rs", "src/new.rs"]);
        assert_eq!(d.commands, vec!["cargo test -> exit code 101"]);
        assert_eq!(d.errors.len(), 2);
        assert!(d.errors.iter().all(|e| e.status == "unresolved"));
        // A fallback always validates against its own changed files.
        let rendered = serde_json::to_string(&d).unwrap();
        let mut reply: Value = serde_json::from_str(&rendered).unwrap();
        reply["next_steps"] = json!([]);
        validate(&reply.to_string(), &d.files_modified, 5_000).unwrap();
    }

    #[test]
    fn fit_shrinks_a_digest_to_the_cap() {
        let mut d = Digest {
            commands: (0..200)
                .map(|i| format!("command number {i} -> exit code 0"))
                .collect(),
            ..Digest::default()
        };
        d.files_read = (0..100).map(|i| format!("src/file{i}.rs")).collect();
        let fitted = fit(d, 300);
        assert!(estimate::text_tokens(&render(&fitted, "", 0)) <= 300);
        assert!(!fitted.commands.is_empty());
    }

    #[test]
    fn the_summarizer_sees_the_request_first_and_the_instruction_last() {
        let items = session();
        let view = compute(&items, &[]);
        let replaced = select(&items, &view, 4);
        let sent = request(&items, &view, &replaced, 2_000, ITEM_CAP_TOKENS);
        let text = &sent[1].content;
        let at = |part: &str| text.find(part).unwrap_or_else(|| panic!("no {part}"));
        assert!(at("Fix the parser in src/parse.rs") < at("# The agent's history"));
        assert!(at("# The agent's history") < at("### result of"));
        assert!(at("### result of") < at("Write the JSON object now"));
        assert!(!sent[0].content.contains("{{"));
        assert!(sent[0].content.contains("at most 25 entries"));
    }

    #[test]
    fn a_long_talk_shows_the_first_and_the_latest_messages_within_the_limit() {
        let items: Vec<LedgerItem> = (0..20)
            .map(|i| {
                let text = format!("message {i}. {}", "word ".repeat(2_000));
                item("r1", ItemKind::UserMessage, &text, &[])
            })
            .collect();
        let text = user_request(&items, 1_000);
        assert!(text.contains("message 0.") && text.contains("message 19."));
        assert!(text.contains("[12 messages left out]") && !text.contains("message 12."));
        assert!(text.contains("message 13."));
        assert!(estimate::text_tokens(&text) < 1_300);
        assert_eq!(user_request(&[], 1_000), "");
    }

    #[test]
    fn summaries_from_before_the_next_steps_are_still_read() {
        let old =
            "[Context summary: 3 items]\nTask: read the\nwhole file\nDecisions:\n- use JSON\n";
        let digest = parse(old);
        assert_eq!(digest.decisions, vec!["use JSON"]);
        assert_eq!(digest.next_steps, Vec::<String>::new());
    }

    #[test]
    fn the_transcript_caps_each_item_and_labels_results() {
        let mut items = session();
        let big = "line of text here\n".repeat(2_000);
        items[4].content = big.clone();
        items[4].token_estimate = estimate::item_tokens(&big);
        let view = compute(&items, &[]);
        let replaced = select(&items, &view, 4);
        let t = transcript(&items, &view, &replaced, 200);
        assert!(t.contains("### result of read_file"));
        assert!(t.contains("tokens elided"));
        assert!(estimate::text_tokens(&t) < 2_000);
    }

    #[test]
    fn render_names_the_range_and_recall() {
        let text = render(
            &Digest {
                next_steps: vec!["t".into()],
                ..Digest::default()
            },
            "ctx_1..ctx_9",
            12,
        );
        assert!(text.starts_with(
            "[Summary of your own earlier work in this conversation, in place of 12 items."
        ));
        assert!(text.contains("context_recall with handle \"ctx_1..ctx_9\" lists them"));
    }

    /// Two failures, one of them settled later, and a summary cut to its cap.
    #[test]
    fn open_failures_and_changed_files_are_named_or_counted() {
        let run = |cmd: &str| json!({ "command": cmd });
        let bad = "error (non_zero_exit): exit code 1";
        let mut items = vec![item("r0", ItemKind::UserMessage, "task", &[])];
        for (n, (cmd, result)) in [
            ("test a", bad),
            ("test b", bad),
            ("test c", bad),
            ("test d", bad),
            ("test a", "exit code 0"),
        ]
        .iter()
        .enumerate()
        {
            let id = format!("c{n}");
            let step = format!("r{}", n + 1);
            items.push(item(
                &step,
                ItemKind::ToolCall,
                &calls(&[(&id, "run_command", run(cmd))]),
                &[&id],
            ));
            items.push(item(
                &step,
                ItemKind::ToolResult,
                result,
                &[&id, "run_command"],
            ));
        }
        assert!(is_failure(bad));
        // The success stands after the replaced stretch.
        let replaced: Vec<String> = items[1..9].iter().map(|i| i.id.clone()).collect();
        let digest = absorb(&items, &replaced, Digest::default());
        let errors: Vec<&str> = digest.errors.iter().map(|e| e.error.as_str()).collect();
        assert_eq!(errors.len(), 2);
        assert!(errors[0].contains("test d") && errors[1].contains("test c"));
        assert_eq!(digest.left_out.failures, 1);
        let text = render(&digest, "", 0);
        assert!(text.contains("- 1 earlier failure(s) without a later success"));
        assert_eq!(parse(&text).left_out, LeftOut::default(), "counted anew");
        assert_eq!(parse(&text).errors, digest.errors);
        // What the model itself calls unresolved is enough, as in a fold.
        let named = Digest {
            errors: vec![DigestError {
                error: "test b fails".into(),
                status: "unresolved".into(),
            }],
            ..Digest::default()
        };
        assert_eq!(absorb(&items, &replaced, named).errors.len(), 1);

        let many = Digest {
            files_modified: (0..200).map(|n| format!("src/module_{n}.rs")).collect(),
            ..digest
        };
        let small = fit(many, 300);
        let text = render(&small, "", 0);
        assert!(estimate::text_tokens(&text) <= 300);
        assert_eq!(small.files_modified.len() + small.left_out.files, 200);
        assert!(text.contains(&format!("- {} changed file(s)", small.left_out.files)));
        assert_eq!(small.errors.len(), 2);
    }
}
