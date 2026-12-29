//! Reminds the model to check its work against the request (D-102, K-066).
//!
//! Tests that the model writes itself share its misreadings: a run can pass
//! them and still miss a rule that the request states. The reminder comes every
//! so many steps while files keep changing, and once when the model wants to
//! finish without having had one since its last change.
//!
//! It names the documents that the model read long ago: files named in the
//! request, and other text documents that the run did not write. In 15
//! recorded app runs no such file was opened again after step 9.

use crate::conversation::models::ToolCall;
use crate::tools::ToolResult;

const FILE_CHANGE_TOOLS: &[&str] = &["edit_file", "write_file", "delete_file"];

/// Files that count as documents even when the request does not name them.
const DOCUMENTS: &[&str] = &[".md", ".txt", ".rst", ".adoc"];

/// The most documents a reminder names.
const MAX_DOCUMENTS: usize = 6;

const SENDER: &str = "[Automatic note from Catalysta, not from the user]";

const CHECK: &str = "Go through the request again, rule by rule, with the details in the files it \
                     names. For each rule, run the program or code on an example from those texts \
                     and on one unusual input, and compare the real output with the rule, \
                     character by character. Tests that you wrote yourself can share a mistake \
                     with the code.";

/// When the model was last reminded, and what happened since.
#[derive(Debug)]
pub struct Review {
    every: u32,
    request: String,
    last: u32,
    changed: bool,
    asked_at_end: bool,
    /// Documents by path, with the step that last read them.
    documents: Vec<(String, u32)>,
    written: Vec<String>,
}

impl Review {
    pub fn new(every: u32, request: &str) -> Self {
        Self {
            every: every.max(1),
            request: request.to_lowercase(),
            last: 0,
            changed: false,
            asked_at_end: false,
            documents: Vec::new(),
            written: Vec::new(),
        }
    }

    /// Take in a call that finished in `step`.
    pub fn observe(&mut self, call: &ToolCall, result: &ToolResult, step: u32) {
        if result.error_kind.is_some() {
            return;
        }
        let tool = call.function_name.as_str();
        let changes = FILE_CHANGE_TOOLS.contains(&tool);
        self.changed |= changes;
        let Some(path) = call.arguments.get("path").and_then(|p| p.as_str()) else {
            return;
        };
        let path = path.trim().replace('\\', "/");
        let path = path.trim_start_matches("./");
        if changes {
            self.written.push(path.to_string());
        } else if tool == "read_file" {
            let lower = path.to_lowercase();
            let name = lower.rsplit('/').next().unwrap_or(&lower);
            if DOCUMENTS.iter().any(|end| name.ends_with(end)) || self.request.contains(name) {
                self.documents.retain(|(p, _)| p != path);
                self.documents.push((path.to_string(), step));
            }
        }
    }

    /// Names the documents last read at least half an interval ago.
    fn reread(&self, step: u32) -> String {
        let old: Vec<&str> = self
            .documents
            .iter()
            .filter(|(path, read)| read + self.every / 2 <= step && !self.written.contains(path))
            .map(|(path, _)| path.as_str())
            .take(MAX_DOCUMENTS)
            .collect();
        if old.is_empty() {
            return String::new();
        }
        format!(
            "First open these files again, you read them long ago: {}. ",
            old.join(", ")
        )
    }

    /// The reminder due after `step`, if any.
    pub fn after_step(&mut self, step: u32) -> Option<String> {
        if !self.changed || step - self.last < self.every {
            return None;
        }
        self.last = step;
        self.changed = false;
        Some(format!(
            "{SENDER} Time to compare the work with the request. {}{CHECK} Fix what differs, then \
             go on.",
            self.reread(step)
        ))
    }

    /// The reminder for a model that wants to finish; at most one in a run.
    pub fn at_end(&mut self, step: u32) -> Option<String> {
        if !self.changed || self.asked_at_end {
            return None;
        }
        self.asked_at_end = true;
        self.changed = false;
        Some(format!(
            "{SENDER} Before you finish, compare the work with the request. {}{CHECK} Fix what \
             differs. When everything holds, reply with your summary again.",
            self.reread(step)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ErrorKind;
    use serde_json::json;

    fn call(tool: &str, path: &str) -> ToolCall {
        ToolCall {
            id: "c".into(),
            function_name: tool.into(),
            arguments: json!({ "path": path }),
        }
    }

    fn edited(review: &mut Review) {
        review.observe(&call("edit_file", "a.rs"), &ToolResult::ok("edited"), 1);
    }

    #[test]
    fn a_reminder_comes_at_its_interval_and_only_after_changes() {
        let mut review = Review::new(10, "Build it.");
        assert!(review.after_step(10).is_none(), "nothing changed");
        let refused = ToolResult::error(ErrorKind::Conflict, "no");
        review.observe(&call("edit_file", "a.rs"), &refused, 10);
        assert!(review.after_step(11).is_none(), "a refused edit");
        edited(&mut review);
        assert!(review.after_step(9).is_none(), "too early");
        assert!(review.after_step(12).is_some());
        edited(&mut review);
        assert!(review.after_step(21).is_none());
        assert!(review.after_step(22).is_some());
    }

    #[test]
    fn finishing_is_questioned_once_and_only_after_unchecked_changes() {
        let mut review = Review::new(10, "Build it.");
        assert!(review.at_end(5).is_none(), "a question changed no file");
        edited(&mut review);
        assert!(review.at_end(6).is_some());
        edited(&mut review);
        assert!(review.at_end(7).is_none(), "never twice");
        let mut review = Review::new(10, "Build it.");
        edited(&mut review);
        review.after_step(10);
        assert!(review.at_end(11).is_none(), "just checked");
    }

    #[test]
    fn a_reminder_names_the_documents_that_were_read_long_ago() {
        let ok = ToolResult::ok("x");
        let mut review = Review::new(10, "Follow docs/format.md and schema.json exactly.");
        for path in ["docs/format.md", "./schema.json", "src/main.rs", "notes.md"] {
            review.observe(&call("read_file", path), &ok, 1);
        }
        review.observe(&call("write_file", "notes.md"), &ok, 2);
        review.observe(&call("read_file", "docs/late.md"), &ok, 9);
        let note = review.after_step(10).unwrap();
        assert!(
            note.contains("long ago: docs/format.md, schema.json. Go through"),
            "{note}"
        );
        for left_out in ["main.rs", "notes.md", "late.md"] {
            assert!(!note.contains(left_out), "{left_out}");
        }
    }
}
