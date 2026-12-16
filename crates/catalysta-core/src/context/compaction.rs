//! Last-resort compaction (`CX-7`, `CX-4c`, `CX-11`), PB-022.
//!
//! When levels 0–2 of the pressure ladder cannot bring a request within
//! budget, the oldest part of the working context is replaced by one summary
//! item holding a structured **state digest**. This module holds the pure
//! parts: which items are replaced, the summarizer's input, the digest's
//! mechanical validation, the deterministic fallback, and the summary text.
//! The pipeline makes the summarizer request and commits the result.
//!
//! * **Kept verbatim:** pinned items (system and user messages), earlier
//!   summaries, and the last `keep_steps` steps. A tool result whose call is
//!   replaced is replaced with it, so no pair is split.
//! * **Validation (`CX-4c`):** the reply must be one JSON object with every
//!   digest field; `files_modified` must list every file the replaced steps
//!   changed (from the ledger's successful file-changing calls); the rendered
//!   summary must fit `summary_cap_percent` of the input budget. One retry,
//!   then the fallback built from the ledger.
//! * **Originals stay** in the ledger behind `ctx_` handles; the summary names
//!   the replaced range and that `context_recall` can bring items back.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::truncation::is_failure;
use super::view::{ItemState, ViewItem};
use super::{estimate, ItemKind, LedgerItem};
use crate::conversation::models::ToolCall;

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
    /// The last this many steps are kept verbatim.
    pub keep_steps: u32,
    /// The summary may take at most this share of the input budget.
    pub summary_cap_percent: u32,
}

impl Default for CompactionSettings {
    fn default() -> Self {
        Self {
            trigger_percent: 85,
            keep_steps: 4,
            summary_cap_percent: 15,
        }
    }
}

/// The summarizer's instructions.
pub const SUMMARIZER_PROMPT: &str = "You compress the earlier part of a coding agent's working \
history into a state digest so the agent can continue without it. Reply with one JSON object and \
nothing else, with exactly these keys:\n\
- \"task\": string, what the agent is working on\n\
- \"decisions\": list of strings, each a decision made and why\n\
- \"files_read\": list of file paths read\n\
- \"files_modified\": list of every file path the history changed (created, edited, deleted, moved, or copied)\n\
- \"commands\": list of strings, each a command run and its result\n\
- \"errors\": list of objects {\"error\": string, \"status\": \"resolved\" or \"unresolved\"}\n\
- \"open_issues\": list of strings\n\
- \"facts\": list of objects {\"fact\": string, \"label\": \"confirmed\" or \"assumed\"}\n\
Keep every entry short. Do not invent anything that is not in the history.";

/// A state digest (`CX-7`), or a branch summary (`CX-4`), which adds the
/// branch's goal, outcome, and key findings and leaves `task` empty.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Digest {
    #[serde(default)]
    pub task: String,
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
/// older than the last `keep_steps` steps, except pinned items and summaries,
/// plus any result whose call is replaced. Empty when nothing qualifies.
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
    let mut chosen: Vec<&LedgerItem> = items
        .iter()
        .filter(|i| steps[i.run_id.as_str()] < cutoff)
        .filter(|i| shown(i))
        .filter(|i| {
            matches!(
                i.kind,
                ItemKind::AssistantMessage | ItemKind::ToolCall | ItemKind::ToolResult
            )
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
    // A replaced range must leave something worth summarizing.
    if !chosen
        .iter()
        .any(|i| i.kind != ItemKind::AssistantMessage || !i.content.is_empty())
    {
        return Vec::new();
    }
    chosen.into_iter().map(|i| i.id.clone()).collect()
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

/// The summarizer's input: the replaced items as a transcript, each capped
/// at `item_cap_tokens` (head and tail kept). Items are shown as the view
/// shows them (stubs for truncated items).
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
    let mut out = String::new();
    for v in view
        .iter()
        .filter(|v| replaced.contains(v.item.id.as_str()))
    {
        let content = if originals {
            v.item.content.as_str()
        } else {
            v.stub.as_deref().unwrap_or(&v.item.content)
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
                    .map(|c| c.arguments.to_string())
                    .unwrap_or_default();
                format!("result of {tool} {args}")
            }
            other => other.as_str().to_string(),
        };
        if content.trim().is_empty() {
            continue;
        }
        out.push_str(&format!(
            "### {label}\n{}\n\n",
            cap_text(content, item_cap_tokens)
        ));
    }
    out
}

/// `text` cut to about `max_tokens`, keeping the head and the tail.
fn cap_text(text: &str, max_tokens: u32) -> String {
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

/// Parse and check a summarizer reply (`CX-4c`).
pub fn validate(reply: &str, modified: &[String], cap_tokens: u32) -> Result<Digest, String> {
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
        "task",
        "decisions",
        "files_read",
        "files_modified",
        "commands",
        "errors",
        "open_issues",
        "facts",
    ] {
        if !object.contains_key(key) {
            return Err(format!("missing field \"{key}\""));
        }
    }
    let digest: Digest =
        serde_json::from_value(value).map_err(|e| format!("a field has the wrong type: {e}"))?;
    let listed: Vec<String> = digest.files_modified.iter().map(|f| normalize(f)).collect();
    let missing: Vec<&String> = modified
        .iter()
        .filter(|m| {
            let m = normalize(m);
            !listed
                .iter()
                .any(|l| *l == m || l.ends_with(&format!("/{m}")) || m.ends_with(&format!("/{l}")))
        })
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "files_modified must list every changed file; missing: {}",
            missing
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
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
    if tokens > cap_tokens {
        return Err(format!(
            "the digest is {tokens} tokens; the cap is {cap_tokens}"
        ));
    }
    Ok(digest)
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
        task: items
            .iter()
            .find(|i| i.kind == ItemKind::UserMessage)
            .map(|i| first_line(&i.content, 200))
            .unwrap_or_default(),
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
    if let Some(last) = items.iter().rev().find(|i| {
        i.kind == ItemKind::AssistantMessage
            && set.contains(i.id.as_str())
            && !i.content.trim().is_empty()
    }) {
        digest.facts.push(Fact {
            fact: format!(
                "last note before compaction: {}",
                first_line(&last.content, 200)
            ),
            label: "confirmed".into(),
        });
    }
    digest
}

/// Shrink a digest's lists, last entries first, until it renders within
/// `cap_tokens` (the fallback must always fit).
pub fn fit(mut digest: Digest, cap_tokens: u32) -> Digest {
    while estimate::text_tokens(&render(&digest, "", 0)) > cap_tokens {
        let lists: [&mut Vec<String>; 5] = [
            &mut digest.commands,
            &mut digest.files_read,
            &mut digest.decisions,
            &mut digest.open_issues,
            &mut digest.files_modified,
        ];
        if let Some(list) = lists.into_iter().find(|l| l.len() > 1) {
            list.pop();
        } else if digest.errors.len() > 1 {
            digest.errors.pop();
        } else if digest.facts.len() > 1 {
            digest.facts.pop();
        } else if digest.task.len() > 40 {
            digest.task = digest
                .task
                .chars()
                .take(digest.task.chars().count() / 2)
                .collect();
        } else {
            break;
        }
    }
    digest
}

/// The summary item's text.
pub fn render(digest: &Digest, handles: &str, replaced_count: usize) -> String {
    let mut out = String::new();
    if replaced_count > 0 {
        out.push_str(&format!(
            "[Context summary: {replaced_count} earlier items were compacted into this digest. \
             The originals are kept; recall any of them with context_recall ({handles}).]\n"
        ));
    }
    out.push_str(&format!("Task: {}\n", digest.task));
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
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::view::compute;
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
            "task": "fix the parser",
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
        let digest = validate(&reply, &modified, 2_000).unwrap();
        assert_eq!(digest.task, "fix the parser");
    }

    #[test]
    fn validation_refuses_missing_fields_files_and_bad_labels() {
        let modified = vec!["src/parse.rs".to_string(), "src/new.rs".to_string()];
        assert!(validate("no json here", &modified, 2_000)
            .unwrap_err()
            .contains("no JSON"));
        let missing_file = validate(&good_reply(&["src/parse.rs"]), &modified, 2_000).unwrap_err();
        assert!(missing_file.contains("src/new.rs"), "{missing_file}");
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
    fn the_fallback_lists_reads_changes_commands_and_errors() {
        let items = session();
        let all: Vec<String> = items.iter().map(|i| i.id.clone()).collect();
        let d = fallback(&items, &all);
        assert_eq!(d.task, "Fix the parser in src/parse.rs");
        assert_eq!(d.files_read, vec!["src/parse.rs"]);
        assert_eq!(d.files_modified, vec!["src/parse.rs", "src/new.rs"]);
        assert_eq!(d.commands, vec!["cargo test -> exit code 101"]);
        assert_eq!(d.errors.len(), 2);
        assert!(d.errors.iter().all(|e| e.status == "unresolved"));
        // A fallback always validates against its own changed files.
        let rendered = serde_json::to_string(&d).unwrap();
        validate(&rendered, &d.files_modified, 5_000).unwrap();
    }

    #[test]
    fn fit_shrinks_a_digest_to_the_cap() {
        let mut d = Digest {
            task: "t".repeat(400),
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
                task: "t".into(),
                ..Digest::default()
            },
            "ctx_1 … ctx_9",
            12,
        );
        assert!(text.starts_with("[Context summary: 12 earlier items"));
        assert!(text.contains("context_recall (ctx_1 … ctx_9)"));
    }
}
