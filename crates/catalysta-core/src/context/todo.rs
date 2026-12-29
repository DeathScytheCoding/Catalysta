//! The agent's todo list (B-060, D-104).
//!
//! The model writes the whole list with `todo_write`; the list is the last
//! valid call in the ledger, so it survives a restart and needs no storage of
//! its own. Folding, compaction, truncation and the sliding window may take
//! that call out of the working context. [`due`] then puts the list back as a
//! note with the next request, in every arm alike, and shows it again when it
//! has not been in sight for a while. The pipeline counts it in the request's
//! size before the guard decides.

use std::collections::HashSet;

use serde_json::{json, Value};

use super::view::{self, ItemState};
use super::{ContextOperation, ItemKind, LedgerItem};
use crate::conversation::models::ToolCall;

/// The tool's name.
pub const TODO_WRITE: &str = "todo_write";

/// The first ref of a note that shows the list; the second is the id of the
/// item that holds the call.
pub const NOTE_REF: &str = "todo";

/// An unfinished list is shown again after this many steps without it.
pub const SHOW_EVERY_STEPS: usize = 25;

/// The most entries a list may have, and the most characters shown of one, so
/// that a list takes about 1,000 tokens at most.
pub const MOST_ENTRIES: usize = 30;
const MOST_CHARS: usize = 160;

const STATUSES: [&str; 3] = ["pending", "in_progress", "completed"];

/// How far an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    InProgress,
    Completed,
}

/// One entry of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub text: String,
    pub status: Status,
}

/// The list as last written, and the ledger item that holds the call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TodoList {
    pub entries: Vec<Entry>,
    pub item_id: String,
}

impl TodoList {
    /// The entries that are not completed.
    pub fn open(&self) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(|e| e.status != Status::Completed)
    }
}

/// The JSON schema of the tool's arguments.
pub fn parameters() -> Value {
    json!({
        "type": "object",
        "properties": {
            "todos": {
                "type": "array",
                "description": "The whole list, in the order of the work.",
                "items": {
                    "type": "object",
                    "properties": {
                        "text": { "type": "string", "description": "One result to reach, in one line." },
                        "status": { "type": "string", "enum": STATUSES }
                    },
                    "required": ["text", "status"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["todos"],
        "additionalProperties": false
    })
}

/// The entries of a call's arguments.
///
/// # Errors
/// What is wrong with them, for the model.
pub fn parse(arguments: &Value) -> Result<Vec<Entry>, String> {
    crate::tools::schema::validate(&parameters(), arguments)?;
    let todos = arguments["todos"].as_array().cloned().unwrap_or_default();
    if todos.len() > MOST_ENTRIES {
        return Err(format!(
            "the list has {} entries; use at most {MOST_ENTRIES} and join small ones",
            todos.len()
        ));
    }
    todos
        .iter()
        .map(|todo| {
            let text = todo["text"].as_str().unwrap_or_default();
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.is_empty() {
                return Err("an entry has no text".to_string());
            }
            let status = match todo["status"].as_str() {
                Some("completed") => Status::Completed,
                Some("in_progress") => Status::InProgress,
                _ => Status::Pending,
            };
            Ok(Entry { text, status })
        })
        .collect()
}

/// The result of a valid call: short, since the call itself holds the list.
pub fn summary(entries: &[Entry]) -> String {
    let done = entries
        .iter()
        .filter(|e| e.status == Status::Completed)
        .count();
    format!("List saved: {done} of {} completed.", entries.len())
}

/// The list as text, one line for each entry.
pub fn render(entries: &[Entry]) -> String {
    entries
        .iter()
        .map(|e| {
            let mark = match e.status {
                Status::Pending => "[ ]",
                Status::InProgress => "[in progress]",
                Status::Completed => "[completed]",
            };
            let mut text: String = e.text.chars().take(MOST_CHARS).collect();
            if text.len() < e.text.len() {
                text.push_str("...");
            }
            format!("- {mark} {text}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The list as it stands: the last call that was not refused.
pub fn current(items: &[LedgerItem]) -> Option<TodoList> {
    let refused: HashSet<&str> = items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolResult && i.content.starts_with("error ("))
        .filter_map(|i| i.refs.first().map(String::as_str))
        .collect();
    items
        .iter()
        .rev()
        .filter(|i| i.kind == ItemKind::ToolCall && i.content.contains(TODO_WRITE))
        .find_map(|item| {
            let calls: Vec<ToolCall> = serde_json::from_str(&item.content).ok()?;
            calls
                .iter()
                .rev()
                .filter(|c| c.function_name == TODO_WRITE && !refused.contains(c.id.as_str()))
                .find_map(|c| parse(&c.arguments).ok())
                .map(|entries| TodoList {
                    entries,
                    item_id: item.id.clone(),
                })
        })
}

/// The text of the note that shows `list`.
pub fn note(list: &TodoList) -> String {
    format!(
        "[Automatic note from Catalysta, not from the user] Your todo list as you last wrote \
         it:\n{}\nGo on with the work. Update the list with {TODO_WRITE} when an entry is done or \
         the plan changes.",
        render(&list.entries)
    )
}

/// The note to send with the next request, with the list it shows: when an
/// unfinished list is no longer in the working context, or was last shown
/// [`SHOW_EVERY_STEPS`] steps ago.
pub fn due(items: &[LedgerItem], operations: &[ContextOperation]) -> Option<TodoList> {
    let list = current(items)?;
    list.open().next()?;
    let state = view::compute(items, operations);
    let sent: HashSet<&str> = view::sent_items(&state)
        .iter()
        .map(|s| s.item.id.as_str())
        .collect();
    // The call counts only in full: a stub may have lost its entries.
    let shown = state
        .iter()
        .filter(|v| sent.contains(v.item.id.as_str()))
        .filter(|v| {
            (v.item.id == list.item_id && v.state == ItemState::Live)
                || (v.item.kind == ItemKind::Note
                    && v.item.refs.first().map(String::as_str) == Some(NOTE_REF)
                    && v.item.refs.get(1) == Some(&list.item_id))
        })
        .map(|v| v.item.seq)
        .max();
    let Some(shown) = shown else {
        return Some(list);
    };
    let steps: HashSet<&str> = items
        .iter()
        .filter(|i| i.seq > shown && i.kind == ItemKind::AssistantMessage)
        .map(|i| i.run_id.as_str())
        .collect();
    (steps.len() >= SHOW_EVERY_STEPS).then_some(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{LedgerStore, MemoryLedgerStore, NewItem, NewOperation, OperationKind};

    fn todos(entries: &[(&str, &str)]) -> Value {
        json!({ "todos": entries.iter().map(|(t, s)| json!({"text": t, "status": s})).collect::<Vec<_>>() })
    }

    struct Session {
        ledger: MemoryLedgerStore,
        id: String,
        step: u32,
    }

    impl Session {
        fn new() -> Self {
            let ledger = MemoryLedgerStore::default();
            let id = ledger.create_conversation("c").unwrap().id;
            Self {
                ledger,
                id,
                step: 0,
            }
        }

        fn add(&self, kind: ItemKind, text: &str, refs: &[&str]) -> LedgerItem {
            let run = format!("r{}", self.step);
            let mut item = NewItem::new(&self.id, &run, 1, kind, text);
            item.refs = refs.iter().map(|r| r.to_string()).collect();
            self.ledger.append_item(item).unwrap()
        }

        /// A step that makes `tool` with `arguments`, answered by `result`.
        fn call(&mut self, tool: &str, arguments: Value, result: &str) -> LedgerItem {
            self.step += 1;
            let id = format!("c{}", self.step);
            self.add(ItemKind::AssistantMessage, "", &[]);
            let calls = json!([{ "id": id, "function_name": tool, "arguments": arguments }]);
            let calls: Vec<ToolCall> = serde_json::from_value(calls).unwrap();
            let text = serde_json::to_string(&calls).unwrap();
            let item = self.add(ItemKind::ToolCall, &text, &[&id]);
            self.add(ItemKind::ToolResult, result, &[&id, tool]);
            item
        }

        fn due(&self) -> Option<TodoList> {
            due(
                &self.ledger.items(&self.id).unwrap(),
                &self.ledger.operations(&self.id).unwrap(),
            )
        }
    }

    #[test]
    fn a_refused_call_leaves_the_earlier_list() {
        let mut s = Session::new();
        s.call(TODO_WRITE, todos(&[("parser", "in_progress")]), "saved");
        s.call(
            TODO_WRITE,
            todos(&[("other", "pending")]),
            "error (denied): no",
        );
        s.call(TODO_WRITE, json!({"todos": "parser"}), "saved");
        let list = current(&s.ledger.items(&s.id).unwrap()).unwrap();
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].text, "parser");
        assert_eq!(list.entries[0].status, Status::InProgress);
    }

    #[test]
    fn a_list_taken_out_of_the_context_comes_back_once() {
        for kind in [
            OperationKind::Compact,
            OperationKind::Fold,
            OperationKind::Drop,
            OperationKind::Truncate,
        ] {
            let mut s = Session::new();
            let call = s.call(TODO_WRITE, todos(&[("parser", "pending")]), "saved");
            assert!(s.due().is_none(), "still in sight");
            let gone = NewOperation::new(kind, vec![call.id.clone()], "t", "t");
            s.ledger.append_operations(&s.id, &[gone]).unwrap();
            let list = s.due().unwrap_or_else(|| panic!("{kind:?}"));
            assert!(note(&list).contains("- [ ] parser"));
            s.step += 1;
            s.add(ItemKind::Note, &note(&list), &[NOTE_REF, &call.id]);
            assert!(s.due().is_none(), "shown by the note");
        }
    }

    #[test]
    fn an_unfinished_list_is_shown_again_after_a_while() {
        let mut s = Session::new();
        s.call(TODO_WRITE, todos(&[("parser", "pending")]), "saved");
        for _ in 1..SHOW_EVERY_STEPS {
            s.call("read_file", json!({"path": "a"}), "text");
        }
        assert!(s.due().is_none());
        s.call("read_file", json!({"path": "a"}), "text");
        assert!(s.due().is_some());
        s.call(TODO_WRITE, todos(&[("parser", "completed")]), "saved");
        for _ in 0..SHOW_EVERY_STEPS {
            s.call("read_file", json!({"path": "a"}), "text");
        }
        assert!(s.due().is_none(), "a finished list is left alone");
    }

    #[test]
    fn a_list_has_a_limit_and_long_entries_are_shown_short() {
        let many: Vec<(&str, &str)> = vec![("x", "pending"); MOST_ENTRIES + 1];
        assert!(parse(&todos(&many)).unwrap_err().contains("at most 30"));
        assert!(parse(&todos(&[("  ", "pending")])).is_err());
        let long = "é".repeat(500);
        let entries = parse(&todos(&[(&long, "pending")])).unwrap();
        assert!(render(&entries).chars().count() < MOST_CHARS + 20);
    }
}
