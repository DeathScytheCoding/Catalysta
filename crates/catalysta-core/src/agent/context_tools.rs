//! `context_release` and `context_recall` (`CX-5a`, `CX-4d`, `CX-5c`), PB-058.
//!
//! These are harness tools: they read and change the conversation's working
//! context, so the agent loop runs them itself instead of the tool registry,
//! whose tools see only the workspace. They are offered only when a run turns
//! them on (EXP-1 Arms B and C, and the product; D-046(6)).
//!
//! * `context_release(handles, reason)` truncates the named items, recorded
//!   as a `truncate` operation decided by `model:context_release`. Pinned
//!   items (system and user messages) cannot be released.
//! * `context_recall(handle, start_line?, max_lines?)` returns the original
//!   text behind a `ctx_…` handle (a truncated, reduced, or compacted item) or
//!   a `blob_…` handle (a capped tool output) as a new tool result, under the
//!   ingestion cap. A range `ctx_…..ctx_…`, as a summary names it, returns the
//!   list of the items it replaced, each with its own handle (D-094). Nothing old is shown again, so the prompt prefix stays as
//!   it was (`CX-10`); the agent loop holds the recall's result against
//!   truncation for a few steps (`CX-5c`).

use serde_json::{json, Value};

use crate::context::view::{self, ItemState};
use crate::context::{item_id_for_handle, ItemKind, LedgerStore, OperationKind};
use crate::tools::blob::BlobStore;
use crate::tools::{ErrorKind, ToolResult};

pub const RELEASE: &str = "context_release";
pub const RECALL: &str = "context_recall";

/// Who decided a release, as recorded on its operation.
pub const RELEASE_DECIDER: &str = "model:context_release";

/// Lines a recall returns when `max_lines` is not given.
pub const DEFAULT_RECALL_LINES: usize = 400;

/// The OpenAI tool definitions for both tools.
pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": RELEASE,
                "description": "Drop items you no longer need from your context to make room. \
                    Pass the handles shown in tool output or stubs (ctx_...). The originals stay \
                    recallable with context_recall.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "handles": { "type": "array", "items": { "type": "string" }, "description": "Handles of the items to release." },
                        "reason": { "type": "string", "description": "Why they are no longer needed." }
                    },
                    "required": ["handles", "reason"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": RECALL,
                "description": "Bring back the original text behind a handle (ctx_... or blob_...) \
                    from an elided stub, a capped output or a summary. Use it when you need an \
                    exact detail from earlier that no file holds, such as an error message or \
                    command output; for the current content of a file, use read_file. A summary's handle \
                    (ctx_a..ctx_b) lists the items it replaced with their handles. Use \
                    start_line and max_lines to read a long original in parts.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "handle": { "type": "string", "description": "The handle to recall." },
                        "start_line": { "type": "integer", "minimum": 1, "description": "First line to return (1-based, default 1)." },
                        "max_lines": { "type": "integer", "minimum": 1, "description": "Most lines to return (default 400)." }
                    },
                    "required": ["handle"],
                    "additionalProperties": false
                }
            }
        }),
    ]
}

/// The JSON schema of a tool's arguments, for validation.
pub fn parameters(name: &str) -> Option<Value> {
    tool_definitions()
        .into_iter()
        .find(|d| d["function"]["name"] == name)
        .map(|d| d["function"]["parameters"].clone())
}

/// Run `context_release`.
pub fn release(ledger: &dyn LedgerStore, conversation_id: &str, args: &Value) -> ToolResult {
    let handles: Vec<String> = args["handles"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|h| h.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let reason = args["reason"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    if handles.is_empty() {
        return ToolResult::error(ErrorKind::InvalidArguments, "no handles given");
    }
    let (items, operations) = match (
        ledger.items(conversation_id),
        ledger.operations(conversation_id),
    ) {
        (Ok(i), Ok(o)) => (i, o),
        (Err(e), _) | (_, Err(e)) => return ToolResult::error(ErrorKind::Io, e.to_string()),
    };
    let current = view::compute(&items, &operations);
    let mut ids = Vec::new();
    let mut tokens = 0u32;
    let mut problems = Vec::new();
    for handle in &handles {
        let Some(id) = item_id_for_handle(handle) else {
            problems.push(format!("{handle} is not a context handle (ctx_...)"));
            continue;
        };
        match current.iter().find(|v| v.item.id == id) {
            None => problems.push(format!("{handle} names no item in this conversation")),
            // A large user message releases only the part after its pinned
            // head (`CX-9`); other pinned items cannot be released.
            Some(v) if v.state == ItemState::Pinned && view::has_attachment(&v.item) => {
                tokens = tokens.saturating_add(v.item.token_estimate);
                ids.push(id);
            }
            Some(v) if v.state == ItemState::Pinned => {
                problems.push(format!("{handle} is pinned and cannot be released"))
            }
            Some(v) if matches!(v.state, ItemState::Live | ItemState::Reduced) => {
                tokens = tokens.saturating_add(v.item.token_estimate);
                ids.push(id);
            }
            Some(_) => problems.push(format!("{handle} is already out of the context")),
        }
    }
    if ids.is_empty() {
        return ToolResult::error(ErrorKind::InvalidArguments, problems.join("; "));
    }
    let reason = if reason.is_empty() {
        "released by the model".to_string()
    } else {
        reason
    };
    let released = ids.len();
    if let Err(e) = ledger.append_operation(
        conversation_id,
        OperationKind::Truncate,
        &ids,
        &reason,
        RELEASE_DECIDER,
    ) {
        return ToolResult::error(ErrorKind::Io, e.to_string());
    }
    let mut text = format!("released {released} item(s), about {tokens} tokens");
    if !problems.is_empty() {
        text.push_str(&format!("; not released: {}", problems.join("; ")));
    }
    ToolResult::ok(text)
}

/// The items that the summary naming `first..last` replaced, one per line, or
/// `None` when no summary did.
fn replaced_items(
    ledger: &dyn LedgerStore,
    conversation_id: &str,
    first: &str,
    last: &str,
) -> anyhow::Result<Option<String>> {
    let ends = (item_id_for_handle(first), item_id_for_handle(last));
    let (Some(first), Some(last)) = ends else {
        return Ok(None);
    };
    let items = ledger.items(conversation_id)?;
    let summary = items.iter().rev().find(|i| {
        i.kind == ItemKind::Summary
            && i.refs.first() == Some(&first)
            && i.refs.last() == Some(&last)
    });
    let calls = view::calls_by_id(&items);
    Ok(summary.map(|summary| {
        let lines: Vec<String> = summary
            .refs
            .iter()
            .filter_map(|id| items.iter().find(|i| i.id == *id))
            .map(|item| view::listed(item, &calls))
            .collect();
        lines.join("\n")
    }))
}

/// Run `context_recall`. The caller caps the result like any tool output.
pub fn recall(
    ledger: &dyn LedgerStore,
    blobs: &dyn BlobStore,
    conversation_id: &str,
    args: &Value,
) -> ToolResult {
    let handle = args["handle"].as_str().unwrap_or_default().trim();
    let start = args["start_line"].as_u64().unwrap_or(1).max(1) as usize;
    let max = args["max_lines"]
        .as_u64()
        .map(|n| n as usize)
        .unwrap_or(DEFAULT_RECALL_LINES)
        .max(1);
    let (label, text) = if let Some((first, last)) = handle.split_once("..") {
        match replaced_items(ledger, conversation_id, first, last) {
            Ok(Some(list)) => (format!("list of the items behind {handle}"), list),
            Ok(None) => {
                return ToolResult::error(
                    ErrorKind::NotFound,
                    format!("no summary in this conversation replaced {handle}"),
                )
            }
            Err(e) => return ToolResult::error(ErrorKind::Io, e.to_string()),
        }
    } else if let Some(id) = item_id_for_handle(handle) {
        let items = match ledger.items(conversation_id) {
            Ok(items) => items,
            Err(e) => return ToolResult::error(ErrorKind::Io, e.to_string()),
        };
        match items.into_iter().find(|i| i.id == id) {
            Some(item) if item.kind != ItemKind::UsageReport => (
                format!("{} {handle}", item.kind.as_str().replace('_', " ")),
                item.content,
            ),
            _ => {
                return ToolResult::error(
                    ErrorKind::NotFound,
                    format!("{handle} names no item in this conversation"),
                )
            }
        }
    } else if handle.starts_with("blob_") {
        match blobs.get_blob(handle) {
            Ok(Some(text)) => (format!("output {handle}"), text),
            Ok(None) => {
                return ToolResult::error(ErrorKind::NotFound, format!("no stored output {handle}"))
            }
            Err(e) => return ToolResult::error(ErrorKind::Io, e.to_string()),
        }
    } else {
        return ToolResult::error(
            ErrorKind::InvalidArguments,
            format!("{handle:?} is not a handle (ctx_... or blob_...)"),
        );
    };
    let lines: Vec<&str> = text.lines().collect();
    let total = lines.len().max(1);
    if start > total {
        return ToolResult::error(
            ErrorKind::InvalidArguments,
            format!("start_line {start} is past the end ({total} lines)"),
        );
    }
    let end = (start - 1 + max).min(lines.len());
    let mut body = format!("recalled {label}, lines {start}-{end} of {total}:\n");
    body.push_str(&lines[start - 1..end].join("\n"));
    if end < lines.len() {
        body.push_str(&format!(
            "\n[{} more lines; continue with start_line={}]",
            lines.len() - end,
            end + 1
        ));
    }
    ToolResult::ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{handle_for, MemoryLedgerStore, NewItem};

    fn ledger_with(kind: ItemKind, content: &str) -> (MemoryLedgerStore, String, String) {
        let ledger = MemoryLedgerStore::default();
        let c = ledger.create_conversation("c").unwrap();
        ledger
            .append_item(NewItem::new(&c.id, "r0", 1, ItemKind::UserMessage, "task"))
            .unwrap();
        let item = ledger
            .append_item(NewItem::new(&c.id, "r1", 1, kind, content))
            .unwrap();
        (ledger, c.id, item.id)
    }

    #[test]
    fn release_truncates_named_items_and_refuses_pinned_ones() {
        let (ledger, conv, id) = ledger_with(ItemKind::ToolResult, &"line\n".repeat(200));
        let user = ledger.items(&conv).unwrap()[0].id.clone();
        let r = release(
            &ledger,
            &conv,
            &json!({"handles": [handle_for(&id), handle_for(&user), "nope"], "reason": "done with it"}),
        );
        assert_eq!(r.error_kind, None, "{}", r.content);
        assert!(r.content.starts_with("released 1 item(s)"), "{}", r.content);
        assert!(r.content.contains("pinned"), "{}", r.content);
        let ops = ledger.operations(&conv).unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].kind, OperationKind::Truncate);
        assert_eq!(ops[0].item_ids, vec![id.clone()]);
        assert_eq!(ops[0].decided_by, RELEASE_DECIDER);
        assert_eq!(ops[0].reason, "done with it");
        // Releasing it again names nothing new.
        let again = release(
            &ledger,
            &conv,
            &json!({"handles": [handle_for(&id)], "reason": "x"}),
        );
        assert_eq!(again.error_kind, Some(ErrorKind::InvalidArguments));
    }

    #[test]
    fn recall_returns_the_original_in_parts() {
        let text: String = (1..=10).map(|n| format!("line {n}\n")).collect();
        let (ledger, conv, id) = ledger_with(ItemKind::ToolResult, &text);
        let blobs = MemoryLedgerStore::default();
        let h = handle_for(&id);
        let r = recall(
            &ledger,
            &blobs,
            &conv,
            &json!({"handle": h, "start_line": 3, "max_lines": 4}),
        );
        assert_eq!(r.error_kind, None, "{}", r.content);
        assert!(r.content.starts_with(&format!(
            "recalled tool result {h}, lines 3-6 of 10:\nline 3\n"
        )));
        assert!(r.content.contains("continue with start_line=7"));
        let past = recall(
            &ledger,
            &blobs,
            &conv,
            &json!({"handle": h, "start_line": 11}),
        );
        assert_eq!(past.error_kind, Some(ErrorKind::InvalidArguments));
    }

    #[test]
    fn recall_returns_an_item_of_a_folded_branch() {
        use crate::context::branch;
        let text = "fn main() {}\n".repeat(5);
        let (ledger, conv, id) = ledger_with(ItemKind::ToolResult, &text);
        let (_, open) = branch::open("look", None, vec![id.clone()], "t").unwrap();
        ledger.append_operations(&conv, &[open]).unwrap();
        let b = branch::branches(&ledger.operations(&conv).unwrap()).remove(0);
        let close =
            branch::close(&b, branch::Outcome::Resolved, vec![id.clone()], "", "t").unwrap();
        ledger.append_operations(&conv, &[close]).unwrap();
        let b = branch::branches(&ledger.operations(&conv).unwrap()).remove(0);
        let mut summary = NewItem::new(&conv, "r2", 1, ItemKind::Summary, "[Branch summary]");
        summary.refs = vec![id.clone()];
        ledger
            .append_compaction(
                summary,
                branch::fold(&b, vec![id.clone()], "r", "t").unwrap(),
            )
            .unwrap();
        let view = crate::context::view::compute(
            &ledger.items(&conv).unwrap(),
            &ledger.operations(&conv).unwrap(),
        );
        assert!(view
            .iter()
            .any(|v| v.item.id == id && v.state == ItemState::Folded));
        let r = recall(
            &ledger,
            &MemoryLedgerStore::default(),
            &conv,
            &json!({"handle": handle_for(&id)}),
        );
        assert_eq!(r.error_kind, None, "{}", r.content);
        assert!(r.content.contains("fn main() {}"), "{}", r.content);
    }

    #[test]
    fn a_summary_handle_lists_what_it_replaced_and_leads_to_each_item() {
        use crate::context::{compaction, folding};
        let ledger = MemoryLedgerStore::default();
        let conv = ledger.create_conversation("c").unwrap().id;
        let add = |kind, content: &str, refs: &[&str]| {
            let mut item = NewItem::new(&conv, "r1", 1, kind, content);
            item.refs = refs.iter().map(|r| r.to_string()).collect();
            ledger.append_item(item).unwrap().id
        };
        let call = |id: &str, path: &str| {
            json!([{"id": id, "function_name": "read_file", "arguments": {"path": path}}])
                .to_string()
        };
        let old = vec![
            add(ItemKind::ToolCall, &call("c1", "a.rs"), &[]),
            add(ItemKind::ToolResult, "text of a", &["c1", "read_file"]),
            add(ItemKind::ToolCall, &call("c2", "b.rs"), &[]),
            add(ItemKind::ToolResult, "text of b", &["c2", "read_file"]),
        ];
        let recall_of = |handle: &str| {
            recall(
                &ledger,
                &MemoryLedgerStore::default(),
                &conv,
                &json!({ "handle": handle }),
            )
        };
        let refs: Vec<&str> = old.iter().map(String::as_str).collect();
        let handles = folding::handles(&old);
        let text = compaction::render(&compaction::Digest::default(), &handles, old.len());
        assert!(
            text.contains(&format!("handle \"{handles}\" lists them")),
            "{text}"
        );
        let summary = add(ItemKind::Summary, &text, &refs);

        let list = recall_of(&handles);
        assert_eq!(list.error_kind, None, "{}", list.content);
        assert_eq!(list.content.lines().count(), 5, "{}", list.content);
        // Items between the first and the last can be reached (D-094).
        let line = list
            .content
            .lines()
            .find(|l| l.contains("result of read_file a.rs"))
            .unwrap();
        let found = recall_of(line.split(' ').next().unwrap());
        assert!(found.content.ends_with("text of a"), "{}", found.content);

        // A summary of that summary leads on to its list.
        let later = add(ItemKind::AssistantMessage, "later", &[]);
        let next = vec![summary, later];
        let refs: Vec<&str> = next.iter().map(String::as_str).collect();
        add(ItemKind::Summary, "[Context summary: 2]", &refs);
        let outer = recall_of(&folding::handles(&next));
        assert!(
            outer
                .content
                .contains(&format!("earlier summary of 4 items, {handles}")),
            "{}",
            outer.content
        );

        assert_eq!(
            recall_of("ctx_1..ctx_2").error_kind,
            Some(ErrorKind::NotFound)
        );
    }

    #[test]
    fn a_reader_without_recall_is_not_told_to_use_it() {
        use crate::context::compaction;
        let text = compaction::render(&compaction::Digest::default(), "", 7);
        assert!(text.starts_with(
            "[Summary of your own earlier work in this conversation, in place of 7 items."
        ));
        assert!(!text.contains(RECALL));
    }

    #[test]
    fn recall_reads_capped_outputs_and_refuses_unknown_handles() {
        let (ledger, conv, _) = ledger_with(ItemKind::ToolResult, "x");
        let blobs = MemoryLedgerStore::default();
        let handle = blobs.put_blob("full output\nsecond line").unwrap();
        let r = recall(&ledger, &blobs, &conv, &json!({"handle": handle}));
        assert_eq!(r.error_kind, None, "{}", r.content);
        assert!(r.content.ends_with("full output\nsecond line"));
        for bad in ["ctx_0000000000000000", "blob_missing_1"] {
            let r = recall(&ledger, &blobs, &conv, &json!({"handle": bad}));
            assert_eq!(r.error_kind, Some(ErrorKind::NotFound), "{bad}");
        }
        let r = recall(&ledger, &blobs, &conv, &json!({"handle": "src/lib.rs"}));
        assert_eq!(r.error_kind, Some(ErrorKind::InvalidArguments));
    }

    #[test]
    fn both_definitions_validate_their_own_examples() {
        use crate::tools::schema::validate;
        validate(
            &parameters(RELEASE).unwrap(),
            &json!({"handles": ["ctx_1"], "reason": "r"}),
        )
        .unwrap();
        validate(
            &parameters(RECALL).unwrap(),
            &json!({"handle": "ctx_1", "max_lines": 5}),
        )
        .unwrap();
        assert!(validate(
            &parameters(RECALL).unwrap(),
            &json!({"handle": "ctx_1", "x": 1})
        )
        .is_err());
    }

    #[test]
    fn a_large_user_message_can_be_released_but_a_small_one_cannot() {
        let ledger = MemoryLedgerStore::default();
        let c = ledger.create_conversation("c").unwrap();
        let big = ledger
            .append_item(NewItem::new(
                &c.id,
                "r0",
                1,
                ItemKind::UserMessage,
                "word ".repeat(3_000),
            ))
            .unwrap();
        let small = ledger
            .append_item(NewItem::new(&c.id, "r1", 2, ItemKind::UserMessage, "short"))
            .unwrap();
        let r = release(
            &ledger,
            &c.id,
            &json!({"handles": [handle_for(&big.id), handle_for(&small.id)], "reason": "pasted log no longer needed"}),
        );
        assert_eq!(r.error_kind, None, "{}", r.content);
        assert!(
            r.content.contains("pinned"),
            "the small one is refused: {}",
            r.content
        );
        let ops = ledger.operations(&c.id).unwrap();
        assert_eq!(ops[0].item_ids, vec![big.id.clone()]);
    }
}
