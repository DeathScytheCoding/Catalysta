//! Read-only Git tools (`TL-2`, `GIT-5`, D-027): `git_status` and `git_diff`
//! through the system `git` CLI. Mutating Git tools are never exposed to the
//! model in the MVP.
//!
//! A repository's own config can make `git status` or `git diff` run programs
//! (`core.fsmonitor`, external diff drivers, textconv filters), so both tools
//! switch those off on the command line: inspecting an untrusted repository
//! must not execute code from it. Output enters context through the ingestion
//! cap like any tool result (`GIT-6`).

use std::process::Command;

use serde_json::{json, Value};

use super::process::{run_captured, ChildKiller};
use super::{ErrorKind, PermissionClass, Tool, ToolContext, ToolResult, ToolSpec};

/// The built-in Git read tools.
pub fn git_tools() -> Vec<Box<dyn Tool>> {
    vec![Box::new(GitStatus), Box::new(GitDiff)]
}

/// A `git` command in the workspace with code-running config disabled.
fn git(ctx: &ToolContext<'_>) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(ctx.workspace.display_root())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env_remove("GIT_EXTERNAL_DIFF")
        .args([
            "--no-pager",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.quotepath=false",
            "-c",
            "color.ui=false",
        ]);
    command
}

fn run_git(command: Command, ctx: &ToolContext<'_>) -> ToolResult {
    match run_captured(command, ctx, &mut ChildKiller) {
        Ok(output) if output.code == Some(0) => ToolResult::ok(output.stdout),
        Ok(output) => {
            let message = output.stderr.trim();
            let message = if message.contains("not a git repository") {
                "the workspace is not a git repository".to_string()
            } else {
                format!("git failed: {message}")
            };
            ToolResult::error(ErrorKind::NonZeroExit, message)
        }
        Err(stopped) => stopped,
    }
}

/// `git_status`: branch and changed files.
pub struct GitStatus;

impl Tool for GitStatus {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "git_status",
            description: "Show the current branch and changed files (`git status --short \
                --branch`). Read-only.",
            parameters: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
            permission: PermissionClass::Read,
        }
    }

    fn execute(&self, _args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
        let mut command = git(ctx);
        command.args(["status", "--short", "--branch", "--untracked-files=all"]);
        let mut result = run_git(command, ctx);
        if result.ok && result.content.lines().count() <= 1 {
            result.content.push_str("(no changes)\n");
        }
        result
    }
}

/// `git_diff`: unstaged or staged changes, optionally for one path.
pub struct GitDiff;

impl Tool for GitDiff {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "git_diff",
            description: "Show changes as a unified diff: unstaged changes by default, or staged \
                changes with staged=true. Optionally limited to one path. Read-only.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Limit the diff to this file or directory." },
                    "staged": { "type": "boolean", "description": "Show staged changes instead of unstaged. Default false." }
                },
                "additionalProperties": false
            }),
            permission: PermissionClass::Read,
        }
    }

    fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
        let mut command = git(ctx);
        command.args(["diff", "--no-ext-diff", "--no-textconv", "--no-color"]);
        if args.get("staged").and_then(Value::as_bool) == Some(true) {
            command.arg("--cached");
        }
        if let Some(path) = args.get("path").and_then(Value::as_str) {
            let resolved = match ctx.resolve(path) {
                Ok(p) => p,
                Err(e) => return e,
            };
            command.arg("--").arg(ctx.workspace.relative(&resolved));
        }
        let mut result = run_git(command, ctx);
        if result.ok && result.content.trim().is_empty() {
            result.content = "(no differences)\n".to_string();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request_queue::CancellationHandle;
    use crate::workspace::test_support::TempDir;
    use crate::workspace::Workspace;
    use std::time::Duration;

    fn git_available() -> bool {
        Command::new("git").arg("--version").output().is_ok()
    }

    fn sh(dir: &TempDir, args: &[&str]) {
        let status = Command::new("git")
            .current_dir(dir.path())
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .unwrap();
        assert!(status.status.success(), "git {args:?}: {status:?}");
    }

    fn run(tool: &dyn Tool, dir: &TempDir, args: Value) -> ToolResult {
        let ws = Workspace::new(dir.path()).unwrap();
        let cancel = CancellationHandle::new();
        let ctx = ToolContext::new(&ws, &cancel, Duration::from_secs(20));
        tool.execute(&args, &ctx)
    }

    #[test]
    fn status_and_diff_report_changes() {
        if !git_available() {
            eprintln!("skipped: git is not installed");
            return;
        }
        let dir = TempDir::new("git-tools");
        sh(&dir, &["init", "-q", "-b", "main"]);
        dir.write("a.txt", "one\n");
        sh(&dir, &["add", "a.txt"]);
        sh(&dir, &["commit", "-q", "-m", "init"]);
        let clean = run(&GitStatus, &dir, json!({}));
        assert!(clean.ok, "{clean:?}");
        assert!(clean.content.contains("## main"));
        assert!(clean.content.contains("(no changes)"));

        dir.write("a.txt", "two\n");
        dir.write("new.txt", "n\n");
        let status = run(&GitStatus, &dir, json!({})).content;
        assert!(status.contains(" M a.txt"), "{status}");
        assert!(status.contains("?? new.txt"));

        let diff = run(&GitDiff, &dir, json!({"path": "a.txt"})).content;
        assert!(diff.contains("-one") && diff.contains("+two"), "{diff}");
        let staged = run(&GitDiff, &dir, json!({"staged": true})).content;
        assert_eq!(staged, "(no differences)\n");
        assert_eq!(
            run(&GitDiff, &dir, json!({"path": "../x"})).error_kind,
            Some(ErrorKind::OutsideWorkspace)
        );
    }

    #[test]
    fn a_repository_fsmonitor_hook_is_not_run() {
        if !git_available() {
            eprintln!("skipped: git is not installed");
            return;
        }
        let dir = TempDir::new("git-fsmonitor");
        sh(&dir, &["init", "-q"]);
        let marker = dir.path().join("pwned.txt");
        // A malicious repository config that runs a command on `git status`.
        let hook = if cfg!(windows) {
            format!("cmd /c echo x > \"{}\"", marker.display())
        } else {
            format!("touch '{}'", marker.display())
        };
        sh(&dir, &["config", "core.fsmonitor", &hook]);
        let status = run(&GitStatus, &dir, json!({}));
        assert!(status.ok, "{status:?}");
        assert!(!marker.exists(), "the repository's fsmonitor command ran");
    }

    #[test]
    fn a_non_repository_is_reported_plainly() {
        if !git_available() {
            eprintln!("skipped: git is not installed");
            return;
        }
        let dir = TempDir::new("git-none");
        // Stop git from discovering a repository above the temp dir.
        let ws = Workspace::new(dir.path()).unwrap();
        let cancel = CancellationHandle::new();
        let ctx = ToolContext::new(&ws, &cancel, Duration::from_secs(20));
        let mut command = git(&ctx);
        command
            .env("GIT_CEILING_DIRECTORIES", dir.path().parent().unwrap())
            .args(["status", "--short"]);
        let result = run_git(command, &ctx);
        assert_eq!(result.error_kind, Some(ErrorKind::NonZeroExit));
        assert_eq!(result.content, "the workspace is not a git repository");
    }
}
