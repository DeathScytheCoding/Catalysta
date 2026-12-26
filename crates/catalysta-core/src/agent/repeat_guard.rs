//! Notices when a run goes in circles and tells the model (D-100, K-064).
//!
//! Two signs count, both only while no file tool changes a file:
//!
//! * the same call, with the same arguments, for the [`SAME_CALL`]th time or
//!   later;
//! * [`COMMANDS`] commands in a row, however they differ: small variations of
//!   one trial never repeat exactly.
//!
//! The guard only sends a note. It never blocks a call or ends a run, so a
//! false alarm costs a few sentences.
//!
//! The wording follows what helped small models in published tests: the note is
//! a user message, not part of the tool result; it does not quote the repeated
//! call, because seeing it once more makes another repeat likelier; and it says
//! what to do next, since "do not repeat this" alone did not help. Sources:
//! `docs/research/2026-12-26-harness-loops.md`.

use std::collections::HashMap;

use crate::conversation::models::ToolCall;
use crate::tools::ToolResult;

/// From this many identical calls on, each one gets a note.
pub const SAME_CALL: u32 = 3;

/// Every this many commands without a changed file, one note.
pub const COMMANDS: u32 = 15;

const SENDER: &str = "[Automatic note from Catalysta, not from the user]";

const NEXT: &str = "Think first: what do the results so far tell you about the cause? Then take \
                    one different step: put the fix into the file if you know it, read the code \
                    that the results point to, or go on with the next unfinished part of the \
                    request. If every part works, finish.";

const FILE_CHANGE_TOOLS: &[&str] = &["edit_file", "write_file", "delete_file"];

/// Counts calls since the last changed file.
#[derive(Debug, Default)]
pub struct RepeatGuard {
    calls: HashMap<String, u32>,
    commands: u32,
}

impl RepeatGuard {
    /// Take in a finished call; returns a note for the model if the run is
    /// going in circles.
    pub fn observe(&mut self, call: &ToolCall, result: &ToolResult) -> Option<String> {
        let tool = call.function_name.as_str();
        if FILE_CHANGE_TOOLS.contains(&tool) && result.error_kind.is_none() {
            *self = Self::default();
            return None;
        }
        // Object keys are sorted, so the order the model wrote them in does
        // not matter.
        let same = self
            .calls
            .entry(format!("{tool} {}", call.arguments))
            .and_modify(|n| *n += 1)
            .or_insert(1);
        let same = *same;
        let command = tool == "run_command";
        self.commands += u32::from(command);
        if same >= SAME_CALL {
            return Some(format!(
                "{SENDER} The last call has now been made {same} times without a changed file in \
                 between, so its answer is settled. {NEXT}"
            ));
        }
        (command && self.commands % COMMANDS == 0).then(|| {
            format!(
                "{SENDER} {} commands have run since a file was last changed. {NEXT}",
                self.commands
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ErrorKind;
    use serde_json::json;

    fn call(tool: &str, arguments: serde_json::Value) -> ToolCall {
        ToolCall {
            id: "c".into(),
            function_name: tool.into(),
            arguments,
        }
    }

    fn command(text: &str) -> ToolCall {
        call("run_command", json!({ "command": text }))
    }

    #[test]
    fn the_third_identical_call_gets_a_note_and_a_changed_file_starts_over() {
        let mut guard = RepeatGuard::default();
        let ok = ToolResult::ok("x");
        let test = command("cargo test");
        assert_eq!(guard.observe(&test, &ok), None);
        assert_eq!(guard.observe(&test, &ok), None);
        assert!(guard.observe(&test, &ok).unwrap().contains("3 times"));
        let note = guard.observe(&test, &ok).unwrap();
        assert!(note.contains("4 times"));
        assert!(!note.contains("cargo test"), "the call is not quoted");

        let edit = call("edit_file", json!({"path": "a", "old_text": "b"}));
        let failed = ToolResult::error(ErrorKind::Conflict, "not found");
        assert_eq!(guard.observe(&edit, &failed), None);
        assert!(
            guard.observe(&test, &ok).is_some(),
            "a failed edit changes nothing"
        );
        assert_eq!(guard.observe(&edit, &ok), None);
        assert_eq!(guard.observe(&test, &ok), None);
    }

    #[test]
    fn many_different_commands_without_a_change_get_a_note() {
        let mut guard = RepeatGuard::default();
        let ok = ToolResult::ok("x");
        let noted: Vec<u32> = (1..=40)
            .filter(|n| guard.observe(&command(&format!("try {n}")), &ok).is_some())
            .collect();
        assert_eq!(noted, vec![15, 30]);
    }

    #[test]
    fn reading_different_places_is_not_going_in_circles() {
        let mut guard = RepeatGuard::default();
        let ok = ToolResult::ok("x");
        for line in 1..100 {
            let read = call("read_file", json!({"path": "a", "start_line": line}));
            assert_eq!(guard.observe(&read, &ok), None);
        }
    }

    #[test]
    fn the_order_of_arguments_does_not_matter() {
        let mut guard = RepeatGuard::default();
        let ok = ToolResult::ok("x");
        let one: serde_json::Value = serde_json::from_str(r#"{"a":1,"b":2}"#).unwrap();
        let two: serde_json::Value = serde_json::from_str(r#"{"b":2,"a":1}"#).unwrap();
        guard.observe(&call("read_file", one.clone()), &ok);
        guard.observe(&call("read_file", two), &ok);
        assert!(guard.observe(&call("read_file", one), &ok).is_some());
    }
}
