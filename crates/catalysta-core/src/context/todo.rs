//! The agent's todo list (B-060, D-104).
//!
//! The list is state of its own: `todo_write` saves it through
//! [`super::LedgerStore::save_todo_list`], in a table apart from the
//! conversation's items. Folding, compaction, truncation and the sliding window
//! work on items, so they cannot touch it, and it outlasts a restart.
//!
//! The pipeline reads the saved list for every request and puts it at the very
//! end of the messages ([`attach`]). That copy is never recorded as an item, so
//! copies do not pile up. Its size counts before the guard decides.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::estimate;
use crate::conversation::models::Role;
use crate::conversation::Message;

/// The tool's name.
pub const TODO_WRITE: &str = "todo_write";

/// The most entries a list may have.
pub const MOST_ENTRIES: usize = 30;

/// An entry is saved up to this many characters: what is shown is always what
/// is saved, so a list that the model copies loses nothing on the way.
const MOST_CHARS: usize = 120;

/// About how large the list may be in a request, in tokens. Above it completed
/// entries are only counted. A llama.cpp server with a hybrid model such as
/// Qwen's keeps a state 516 tokens before the end of a prompt; a list smaller
/// than that lets the next request go on from there (K-070).
const ROOM_TOKENS: u32 = 400;

const STATUSES: [&str; 3] = ["pending", "in_progress", "completed"];

/// How far an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pending,
    InProgress,
    Completed,
}

/// One entry of the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub text: String,
    pub status: Status,
}

/// The entries that are not completed.
pub fn open(entries: &[Entry]) -> Vec<Entry> {
    entries
        .iter()
        .filter(|e| e.status != Status::Completed)
        .cloned()
        .collect()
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
            let text: String = text.chars().take(MOST_CHARS).collect();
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

/// The result of a valid call: short, since every request shows the list.
pub fn summary(entries: &[Entry]) -> String {
    let done = entries
        .iter()
        .filter(|e| e.status == Status::Completed)
        .count();
    format!("List saved: {done} of {} completed.", entries.len())
}

/// The entries as text for a note, one line each.
pub fn render(entries: &[Entry]) -> String {
    entries
        .iter()
        .map(|e| format!("- {}", e.text))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The list as JSON in the form that `todo_write` takes, one entry a line.
fn json_of(entries: &[Entry], hidden: usize) -> String {
    let lines: Vec<String> = entries
        .iter()
        .map(|e| serde_json::to_string(e).unwrap_or_default())
        .collect();
    let hidden = match hidden {
        0 => String::new(),
        n => format!(", \"completed_not_shown\": {n}"),
    };
    format!("{{\"todos\": [\n{}\n]{hidden}}}", lines.join(",\n"))
}

/// What a request says about the saved list; nothing for an empty one.
pub fn block(entries: &[Entry]) -> Option<String> {
    if entries.is_empty() {
        return None;
    }
    let mut list = json_of(entries, 0);
    if estimate::text_tokens(&list) > ROOM_TOKENS {
        let open = open(entries);
        list = json_of(&open, entries.len() - open.len());
    }
    Some(format!(
        "[Your todo list, saved by Catalysta and shown with every request. Change it with \
         {TODO_WRITE}.]\n{list}"
    ))
}

/// Put `block` at the end of a request: at the end of its last message when
/// that is a tool result or the user's, else as a message of its own.
///
/// It joins the last message because some chat templates drop the reasoning
/// before the newest user message; a user message with every request would
/// then make the agent lose its earlier thoughts again (K-063).
pub fn attach(messages: &mut Vec<Message>, block: &str) {
    match messages.last_mut() {
        Some(last) if matches!(last.role, Role::Tool | Role::User) => {
            last.content = format!("{}\n\n{block}", last.content.trim_end());
        }
        _ => messages.push(Message::user(block)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn todos(entries: &[(&str, &str)]) -> Value {
        json!({ "todos": entries.iter().map(|(t, s)| json!({"text": t, "status": s})).collect::<Vec<_>>() })
    }

    #[test]
    fn the_list_joins_the_last_message_of_a_request() {
        let entries = parse(&todos(&[("parser", "completed"), ("retries", "pending")])).unwrap();
        assert_eq!(open(&entries).len(), 1);
        let block = block(&entries).unwrap();
        let mut messages = vec![Message::user("go"), Message::tool("c1", "output\n")];
        attach(&mut messages, &block);
        assert_eq!(messages.len(), 2);
        assert!(messages[1].content.starts_with("output\n\n[Your todo list"));
        assert!(messages[1]
            .content
            .ends_with("\"retries\",\"status\":\"pending\"}\n]}"));
        let shown = block.split_once('\n').unwrap().1;
        let shown: Value = serde_json::from_str(shown).unwrap();
        assert_eq!(
            parse(&shown).unwrap(),
            entries,
            "the tool takes what is shown"
        );
        messages.push(Message::assistant("done"));
        attach(&mut messages, &block);
        assert_eq!(messages.last().unwrap().role, Role::User);
        assert!(super::block(&[]).is_none());
    }

    #[test]
    fn a_long_list_is_shown_without_its_completed_entries() {
        let many: Vec<(&str, &str)> = vec![("x", "pending"); MOST_ENTRIES + 1];
        assert!(parse(&todos(&many)).unwrap_err().contains("at most 30"));
        assert!(parse(&todos(&[("  ", "pending")])).is_err());
        let long = "é".repeat(500);
        let mut list = vec![(long.as_str(), "completed"); 20];
        list.push(("retries", "pending"));
        let entries = parse(&todos(&list)).unwrap();
        assert_eq!(entries[0].text.chars().count(), MOST_CHARS);
        let block = block(&entries).unwrap();
        assert!(block.contains("retries") && !block.contains('é'));
        assert!(block.ends_with("\"completed_not_shown\": 20}"));
    }
}
