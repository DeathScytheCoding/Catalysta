//! Which file versions are out of date only because of the run's own changes
//! (D-101, K-065).
//!
//! `edit_file` and appends refuse an outdated `version`, so that a change made
//! outside the run is never written over (`ED-6`, `AC-ED-6`). A model often
//! passes the version it knew before its own last change; nothing changed
//! behind its back then, and [`OwnChanges::current`] replaces the version with
//! the current one. A change from outside breaks the chain, and the call is
//! refused as before.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::conversation::models::ToolCall;
use crate::tools::fs::version_of;
use crate::tools::ToolResult;
use crate::workspace::Workspace;

const FILE_CHANGE_TOOLS: &[&str] = &["edit_file", "write_file"];

struct Chain {
    /// The version after the run's last change.
    last: String,
    /// Versions that only the run's own changes made outdated.
    known: HashSet<String>,
}

#[derive(Default)]
pub struct OwnChanges {
    files: HashMap<PathBuf, Chain>,
}

/// The file a call changes and its version on disk, if there is one.
fn target(call: &ToolCall, workspace: &Workspace) -> Option<(PathBuf, String)> {
    if !FILE_CHANGE_TOOLS.contains(&call.function_name.as_str()) {
        return None;
    }
    let path = workspace
        .resolve(call.arguments.get("path")?.as_str()?)
        .ok()?;
    let version = version_of(&std::fs::read(&path).ok()?);
    Some((path, version))
}

impl OwnChanges {
    /// `call` with the current version in place of one that only the run's own
    /// changes made outdated; `None` when it can go as it is. Replacing a whole
    /// file is left alone: that would undo the changes the version lacks.
    pub fn current(&self, call: &ToolCall, workspace: &Workspace) -> Option<ToolCall> {
        let append = call.arguments.get("mode").and_then(|v| v.as_str()) == Some("append");
        if call.function_name == "write_file" && !append {
            return None;
        }
        let (path, version) = target(call, workspace)?;
        let given = call.arguments.get("version")?.as_str()?;
        let chain = self.files.get(&path)?;
        if given == version || chain.last != version || !chain.known.contains(given) {
            return None;
        }
        let mut updated = call.clone();
        updated.arguments["version"] = version.into();
        Some(updated)
    }

    /// The version of the file `call` is about to change, for [`Self::done`].
    pub fn before(&self, call: &ToolCall, workspace: &Workspace) -> Option<String> {
        target(call, workspace).map(|(_, version)| version)
    }

    /// Take in a finished call.
    pub fn done(
        &mut self,
        call: &ToolCall,
        before: Option<String>,
        result: &ToolResult,
        workspace: &Workspace,
    ) {
        if result.error_kind.is_some() {
            return;
        }
        let Some((path, after)) = target(call, workspace) else {
            return;
        };
        let chain = self.files.entry(path).or_insert_with(|| Chain {
            last: String::new(),
            known: HashSet::new(),
        });
        // Someone else changed the file since the run last did: what the model
        // knew before that is really out of date.
        if before.as_deref() != Some(chain.last.as_str()) {
            chain.known.clear();
        }
        chain.known.extend(before);
        chain.last = after;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ErrorKind;
    use crate::workspace::test_support::TempDir;
    use serde_json::json;

    fn edit(version: &str) -> ToolCall {
        call(
            "edit_file",
            json!({"path": "a.txt", "old_text": "x", "new_text": "y", "version": version}),
        )
    }

    fn call(tool: &str, arguments: serde_json::Value) -> ToolCall {
        ToolCall {
            id: "c".into(),
            function_name: tool.into(),
            arguments,
        }
    }

    /// The run changes a.txt to `text`.
    fn change(own: &mut OwnChanges, dir: &TempDir, workspace: &Workspace, text: &str) {
        let call = edit("any");
        let before = own.before(&call, workspace);
        dir.write("a.txt", text);
        own.done(&call, before, &ToolResult::ok("edited"), workspace);
    }

    #[test]
    fn a_version_from_before_the_runs_own_changes_is_brought_up_to_date() {
        let dir = TempDir::new("own");
        dir.write("a.txt", "one");
        let workspace = Workspace::new(dir.path()).unwrap();
        let mut own = OwnChanges::default();
        assert!(own.current(&edit("0"), &workspace).is_none());
        change(&mut own, &dir, &workspace, "two");
        change(&mut own, &dir, &workspace, "three");
        for old in ["one", "two"] {
            let updated = own.current(&edit(&version_of(old.as_bytes())), &workspace);
            assert_eq!(updated.unwrap().arguments["version"], version_of(b"three"));
        }
        assert!(
            own.current(&edit(&version_of(b"never")), &workspace)
                .is_none(),
            "a version the run never had"
        );
        let stale = version_of(b"one");
        let append =
            json!({"path": "a.txt", "content": "z", "mode": "append", "version": stale.clone()});
        assert!(own
            .current(&call("write_file", append), &workspace)
            .is_some());
        let replace = json!({"path": "a.txt", "content": "z", "version": stale});
        assert!(own
            .current(&call("write_file", replace), &workspace)
            .is_none());
    }

    #[test]
    fn a_change_from_outside_keeps_the_refusal() {
        let dir = TempDir::new("own-outside");
        dir.write("a.txt", "one");
        let workspace = Workspace::new(dir.path()).unwrap();
        let mut own = OwnChanges::default();
        change(&mut own, &dir, &workspace, "two");
        dir.write("a.txt", "edited by the user");
        let old = edit(&version_of(b"one"));
        assert!(own.current(&old, &workspace).is_none());
        // The run then changes it again, knowing the user's version.
        change(&mut own, &dir, &workspace, "three");
        assert!(own.current(&old, &workspace).is_none());
        assert!(own
            .current(&edit(&version_of(b"edited by the user")), &workspace)
            .is_some());
    }

    #[test]
    fn a_refused_call_changes_nothing() {
        let dir = TempDir::new("own-refused");
        dir.write("a.txt", "one");
        let workspace = Workspace::new(dir.path()).unwrap();
        let mut own = OwnChanges::default();
        let call = edit("0");
        let before = own.before(&call, &workspace);
        let refused = ToolResult::error(ErrorKind::Conflict, "stale");
        own.done(&call, before, &refused, &workspace);
        assert!(own.files.is_empty());
    }
}
