//! Reminds the model to check its work against the request (D-102, K-066).
//!
//! Tests that the model writes itself share its misreadings: a run can pass
//! them and still miss a rule that the request states. The reminder comes every
//! so many steps while files keep changing, and once when the model wants to
//! finish without having had one since its last change.

use crate::conversation::models::ToolCall;
use crate::tools::ToolResult;

const FILE_CHANGE_TOOLS: &[&str] = &["edit_file", "write_file", "delete_file"];

const CHECK: &str = "Read the request again, and any file it names for details, and go through it \
                     rule by rule. For each rule, run the program or code on an example from \
                     those texts and on one unusual input, and compare the real output with the \
                     rule, character by character. Tests that you wrote yourself can share a \
                     mistake with the code.";

/// When the model was last reminded, and whether files changed since.
#[derive(Debug)]
pub struct Review {
    every: u32,
    last: u32,
    changed: bool,
    asked_at_end: bool,
}

impl Review {
    pub fn new(every: u32) -> Self {
        Self {
            every: every.max(1),
            last: 0,
            changed: false,
            asked_at_end: false,
        }
    }

    /// Take in a finished call.
    pub fn observe(&mut self, call: &ToolCall, result: &ToolResult) {
        self.changed |=
            result.error_kind.is_none() && FILE_CHANGE_TOOLS.contains(&call.function_name.as_str());
    }

    /// The reminder due after `step`, if any.
    pub fn after_step(&mut self, step: u32) -> Option<String> {
        if !self.changed || step - self.last < self.every {
            return None;
        }
        self.last = step;
        self.changed = false;
        Some(format!(
            "[Automatic note from Catalysta, not from the user] Time to compare the work with the \
             request. {CHECK} Fix what differs, then go on."
        ))
    }

    /// The reminder for a model that wants to finish; at most one in a run.
    pub fn at_end(&mut self) -> Option<String> {
        if !self.changed || self.asked_at_end {
            return None;
        }
        self.asked_at_end = true;
        self.changed = false;
        Some(format!(
            "[Automatic note from Catalysta, not from the user] Before you finish, compare the \
             work with the request. {CHECK} Fix what differs. When everything holds, reply with \
             your summary again."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ErrorKind;
    use serde_json::json;

    fn edit() -> ToolCall {
        ToolCall {
            id: "c".into(),
            function_name: "edit_file".into(),
            arguments: json!({"path": "a"}),
        }
    }

    #[test]
    fn a_reminder_comes_at_its_interval_and_only_after_changes() {
        let mut review = Review::new(10);
        assert!(review.after_step(10).is_none(), "nothing changed");
        review.observe(&edit(), &ToolResult::error(ErrorKind::Conflict, "no"));
        assert!(review.after_step(11).is_none(), "a refused edit");
        review.observe(&edit(), &ToolResult::ok("edited"));
        assert!(review.after_step(9).is_none(), "too early");
        assert!(review.after_step(12).is_some());
        review.observe(&edit(), &ToolResult::ok("edited"));
        assert!(review.after_step(21).is_none());
        assert!(review.after_step(22).is_some());
    }

    #[test]
    fn finishing_is_questioned_once_and_only_after_unchecked_changes() {
        let mut review = Review::new(10);
        assert!(review.at_end().is_none(), "a question changed no file");
        review.observe(&edit(), &ToolResult::ok("edited"));
        assert!(review.at_end().is_some());
        review.observe(&edit(), &ToolResult::ok("edited"));
        assert!(review.at_end().is_none(), "never twice");
        let mut review = Review::new(10);
        review.observe(&edit(), &ToolResult::ok("edited"));
        review.after_step(10);
        assert!(review.at_end().is_none(), "just checked");
    }
}
