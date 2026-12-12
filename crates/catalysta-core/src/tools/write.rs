//! Write tools (`TL-2`, PB-057): `edit_file`, `write_file`, and `delete_file`.
//!
//! Paths are confined to the workspace (`PI-6`). Writes go to a temporary file
//! in the same directory and are renamed into place, so a crash or a full disk
//! never leaves a half-written file. `edit_file` replaces text only when the
//! search text matches exactly once, and both writers accept the `version`
//! that `read_file` reports, refusing to write over a file that changed since.
//!
//! Approval of writes and deletes is the policy engine's job (PB-016). Until it
//! exists these tools are reachable only from the headless loop (D-041).

use std::path::Path;

use serde_json::{json, Value};

use super::fs::{is_binary, not_found_or_io, version_of, MAX_FILE_BYTES};
use super::{ErrorKind, PermissionClass, Tool, ToolContext, ToolResult, ToolSpec};

/// The built-in write tools.
pub fn write_tools() -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(EditFile),
        Box::new(WriteFile),
        Box::new(DeleteFile),
    ]
}

/// Write `bytes` to `path` through a temporary sibling and a rename. On Unix
/// an existing file's permissions are copied to the replacement, so an edit
/// neither drops an executable bit nor widens a restrictive mode.
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = path.with_file_name(format!(
        ".{name}.catalysta-{}.tmp",
        crate::context::new_id("w")
    ));
    std::fs::write(&temp, bytes)?;
    #[cfg(unix)]
    if let Ok(existing) = std::fs::metadata(path) {
        if let Err(e) = std::fs::set_permissions(&temp, existing.permissions()) {
            let _ = std::fs::remove_file(&temp);
            return Err(e);
        }
    }
    std::fs::rename(&temp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

fn check_version(args: &Value, current: &[u8], shown: &str) -> Result<(), ToolResult> {
    match args.get("version").and_then(Value::as_str) {
        Some(expected) if expected != version_of(current) => Err(ToolResult::error(
            ErrorKind::Conflict,
            format!(
                "{shown} changed since version {expected} (now {}); read it again before writing",
                version_of(current)
            ),
        )),
        _ => Ok(()),
    }
}

/// `edit_file`: replace text that matches exactly once.
pub struct EditFile;

impl Tool for EditFile {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "edit_file",
            description: "Edit a text file by replacing `old_text` with `new_text`. `old_text` \
                must match the file exactly once, including whitespace; include enough \
                surrounding lines to make it unique. Do not include read_file's line numbers. \
                Pass the version from read_file to refuse the edit if the file changed.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path, relative to the workspace root." },
                    "old_text": { "type": "string", "description": "Exact text to replace; must occur exactly once." },
                    "new_text": { "type": "string", "description": "Replacement text (may be empty to delete)." },
                    "version": { "type": "string", "description": "The file version read_file reported." }
                },
                "required": ["path", "old_text", "new_text"],
                "additionalProperties": false
            }),
            permission: PermissionClass::Write,
        }
    }

    fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
        let path = match ctx.resolve(args["path"].as_str().unwrap_or_default()) {
            Ok(p) => p,
            Err(e) => return e,
        };
        let shown = ctx.workspace.relative(&path);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => return not_found_or_io(e, &shown),
        };
        if bytes.len() as u64 > MAX_FILE_BYTES || is_binary(&bytes) {
            return ToolResult::error(
                ErrorKind::InvalidArguments,
                format!("{shown} is binary or too large to edit"),
            );
        }
        if let Err(e) = check_version(args, &bytes, &shown) {
            return e;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            return ToolResult::error(
                ErrorKind::InvalidArguments,
                format!("{shown} is not valid UTF-8; use write_file to replace it"),
            );
        };
        let mut old = args["old_text"].as_str().unwrap_or_default().to_string();
        let mut new = args["new_text"].as_str().unwrap_or_default().to_string();
        if old.is_empty() {
            return ToolResult::error(
                ErrorKind::InvalidArguments,
                "old_text is empty; use write_file to create or replace a whole file",
            );
        }
        // Models write `\n`; keep a CRLF file's line endings.
        if text.contains("\r\n") && !old.contains('\r') {
            old = old.replace('\n', "\r\n");
            new = new.replace("\r\n", "\n").replace('\n', "\r\n");
        }
        let count = text.matches(old.as_str()).count();
        if count != 1 {
            let message = if count == 0 {
                format!(
                    "old_text was not found in {shown}; check whitespace and indentation, or \
                     read the file again"
                )
            } else {
                format!(
                    "old_text matches {count} places in {shown}; include more surrounding \
                     lines so it matches exactly once"
                )
            };
            return ToolResult::error(ErrorKind::Conflict, message);
        }
        if let Some(stopped) = ctx.interrupted() {
            return stopped;
        }
        let at = text.find(old.as_str()).expect("counted once");
        let line = text[..at].matches('\n').count() + 1;
        let updated = text.replacen(old.as_str(), &new, 1);
        if let Err(e) = write_atomic(&path, updated.as_bytes()) {
            return ToolResult::error(ErrorKind::Io, format!("could not write {shown}: {e}"));
        }
        ToolResult::ok(format!(
            "edited {shown} at line {line} (version {})",
            version_of(updated.as_bytes())
        ))
    }
}

/// `write_file`: create or replace a whole file.
pub struct WriteFile;

impl Tool for WriteFile {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "write_file",
            description: "Create a file, or replace a whole file, with `content`. Parent \
                directories are created. Prefer edit_file for changes to an existing file. Pass \
                the version from read_file to refuse replacing a file that changed.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path, relative to the workspace root." },
                    "content": { "type": "string", "description": "The complete file content." },
                    "version": { "type": "string", "description": "The file version read_file reported." }
                },
                "required": ["path", "content"],
                "additionalProperties": false
            }),
            permission: PermissionClass::Write,
        }
    }

    fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
        let path = match ctx.resolve(args["path"].as_str().unwrap_or_default()) {
            Ok(p) => p,
            Err(e) => return e,
        };
        let shown = ctx.workspace.relative(&path);
        if path == ctx.workspace.root() || path.is_dir() {
            return ToolResult::error(
                ErrorKind::InvalidArguments,
                format!("{shown} is a directory"),
            );
        }
        let existed = match std::fs::read(&path) {
            Ok(current) => {
                if let Err(e) = check_version(args, &current, &shown) {
                    return e;
                }
                true
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            Err(e) => return not_found_or_io(e, &shown),
        };
        let content = args["content"].as_str().unwrap_or_default();
        if let Err(e) = write_atomic(&path, content.as_bytes()) {
            return ToolResult::error(ErrorKind::Io, format!("could not write {shown}: {e}"));
        }
        ToolResult::ok(format!(
            "{} {shown} ({} bytes, version {})",
            if existed { "replaced" } else { "created" },
            content.len(),
            version_of(content.as_bytes())
        ))
    }
}

/// `delete_file`: delete one file.
pub struct DeleteFile;

/// The directory entry `input` names, without following it if it is a link:
/// the parent is resolved inside the workspace (`PI-6`) and the last
/// component is joined as is. Resolving the whole path would follow a link to
/// its target, so deleting a link would delete the file it points to.
fn entry_path(ctx: &ToolContext<'_>, input: &str) -> Result<std::path::PathBuf, ToolResult> {
    let given = Path::new(input);
    let name = match given.components().next_back() {
        Some(std::path::Component::Normal(name)) => name.to_os_string(),
        _ => {
            return Err(ToolResult::error(
                ErrorKind::InvalidArguments,
                format!("{input} does not name a file"),
            ))
        }
    };
    let parent = match given.parent().map(|p| p.to_string_lossy().into_owned()) {
        Some(p) if !p.is_empty() => p,
        _ => ".".to_string(),
    };
    let parent = ctx.resolve(&parent)?;
    Ok(parent.join(name))
}

impl Tool for DeleteFile {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "delete_file",
            description: "Delete one file in the workspace. Directories cannot be deleted with \
                this tool.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path, relative to the workspace root." }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
            permission: PermissionClass::Destructive,
        }
    }

    fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
        let input = args["path"].as_str().unwrap_or_default();
        let path = match entry_path(ctx, input) {
            Ok(p) => p,
            Err(e) => return e,
        };
        let shown = ctx.workspace.relative(&path);
        match std::fs::symlink_metadata(&path) {
            // A link is removed itself; what it points to is never touched.
            Ok(meta) if meta.file_type().is_symlink() => {
                match std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path)) {
                    Ok(()) => ToolResult::ok(format!("deleted the link {shown}")),
                    Err(e) => not_found_or_io(e, &shown),
                }
            }
            Ok(meta) if meta.is_dir() => ToolResult::error(
                ErrorKind::InvalidArguments,
                format!("{shown} is a directory; delete_file deletes files only"),
            ),
            Ok(_) => match std::fs::remove_file(&path) {
                Ok(()) => ToolResult::ok(format!("deleted {shown}")),
                Err(e) => not_found_or_io(e, &shown),
            },
            Err(e) => not_found_or_io(e, &shown),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request_queue::CancellationHandle;
    use crate::workspace::test_support::TempDir;
    use crate::workspace::Workspace;
    use std::time::Duration;

    fn run(tool: &dyn Tool, dir: &TempDir, args: Value) -> ToolResult {
        let ws = Workspace::new(dir.path()).unwrap();
        let cancel = CancellationHandle::new();
        let ctx = ToolContext::new(&ws, &cancel, Duration::from_secs(10));
        super::super::schema::validate(&tool.spec().parameters, &args).expect("valid args");
        tool.execute(&args, &ctx)
    }

    fn read(dir: &TempDir, rel: &str) -> String {
        std::fs::read_to_string(dir.path().join(rel)).unwrap()
    }

    #[test]
    fn edit_file_replaces_a_unique_match_only() {
        let dir = TempDir::new("edit");
        dir.write("a.rs", "fn a() {}\nfn b() {}\nfn b() {}\n");
        let ok = run(
            &EditFile,
            &dir,
            json!({"path": "a.rs", "old_text": "fn a() {}", "new_text": "fn a() { 1 }"}),
        );
        assert!(ok.ok, "{ok:?}");
        assert!(ok.content.starts_with("edited a.rs at line 1 (version "));
        assert_eq!(read(&dir, "a.rs"), "fn a() { 1 }\nfn b() {}\nfn b() {}\n");

        let ambiguous = run(
            &EditFile,
            &dir,
            json!({"path": "a.rs", "old_text": "fn b() {}", "new_text": "x"}),
        );
        assert_eq!(ambiguous.error_kind, Some(ErrorKind::Conflict));
        assert!(ambiguous.content.contains("matches 2 places"));
        let missing = run(
            &EditFile,
            &dir,
            json!({"path": "a.rs", "old_text": "fn c", "new_text": "x"}),
        );
        assert_eq!(missing.error_kind, Some(ErrorKind::Conflict));
        assert_eq!(
            read(&dir, "a.rs"),
            "fn a() { 1 }\nfn b() {}\nfn b() {}\n",
            "unchanged"
        );
        let empty = run(
            &EditFile,
            &dir,
            json!({"path": "a.rs", "old_text": "", "new_text": "x"}),
        );
        assert_eq!(empty.error_kind, Some(ErrorKind::InvalidArguments));
    }

    #[test]
    fn edits_and_writes_check_the_version() {
        let dir = TempDir::new("version");
        dir.write("a.txt", "one\n");
        let stale = version_of(b"something else");
        let current = version_of(b"one\n");
        let refused = run(
            &EditFile,
            &dir,
            json!({"path": "a.txt", "old_text": "one", "new_text": "two", "version": stale}),
        );
        assert_eq!(refused.error_kind, Some(ErrorKind::Conflict));
        assert!(refused.content.contains("read it again"));
        let refused = run(
            &WriteFile,
            &dir,
            json!({"path": "a.txt", "content": "x", "version": stale}),
        );
        assert_eq!(refused.error_kind, Some(ErrorKind::Conflict));
        assert_eq!(read(&dir, "a.txt"), "one\n");
        let ok = run(
            &EditFile,
            &dir,
            json!({"path": "a.txt", "old_text": "one", "new_text": "two", "version": current}),
        );
        assert!(ok.ok);
        assert!(ok.content.contains(&version_of(b"two\n")));
    }

    #[test]
    fn edit_file_keeps_crlf_line_endings() {
        let dir = TempDir::new("crlf");
        dir.write("w.txt", "a\r\nb\r\nc\r\n");
        let ok = run(
            &EditFile,
            &dir,
            json!({"path": "w.txt", "old_text": "a\nb", "new_text": "a\nB\nb"}),
        );
        assert!(ok.ok, "{ok:?}");
        assert_eq!(read(&dir, "w.txt"), "a\r\nB\r\nb\r\nc\r\n");
    }

    #[test]
    fn write_file_creates_and_replaces_inside_the_workspace() {
        let dir = TempDir::new("write");
        let created = run(
            &WriteFile,
            &dir,
            json!({"path": "new/deep/f.txt", "content": "hi"}),
        );
        assert!(created
            .content
            .starts_with("created new/deep/f.txt (2 bytes"));
        assert_eq!(read(&dir, "new/deep/f.txt"), "hi");
        let replaced = run(
            &WriteFile,
            &dir,
            json!({"path": "new/deep/f.txt", "content": "bye"}),
        );
        assert!(replaced.content.starts_with("replaced"));
        assert_eq!(read(&dir, "new/deep/f.txt"), "bye");
        assert_eq!(
            run(
                &WriteFile,
                &dir,
                json!({"path": "../escape.txt", "content": "x"})
            )
            .error_kind,
            Some(ErrorKind::OutsideWorkspace)
        );
        assert_eq!(
            run(&WriteFile, &dir, json!({"path": "new", "content": "x"})).error_kind,
            Some(ErrorKind::InvalidArguments)
        );
        let leftovers: Vec<_> = std::fs::read_dir(dir.path().join("new/deep"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "no temporary files left behind");
    }

    #[cfg(unix)]
    #[test]
    fn replacing_a_file_keeps_its_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("perms");
        let script = dir.write("run.sh", "echo a\n");
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let secret = dir.write("secret.txt", "a\n");
        std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(
            run(
                &EditFile,
                &dir,
                json!({"path": "run.sh", "old_text": "a", "new_text": "b"})
            )
            .ok
        );
        assert!(
            run(
                &WriteFile,
                &dir,
                json!({"path": "secret.txt", "content": "b"})
            )
            .ok
        );
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&script), 0o755);
        assert_eq!(mode(&secret), 0o600);
    }

    #[test]
    fn delete_file_deletes_files_only() {
        let dir = TempDir::new("delete");
        dir.write("d/f.txt", "x");
        assert_eq!(
            run(&DeleteFile, &dir, json!({"path": "d"})).error_kind,
            Some(ErrorKind::InvalidArguments)
        );
        assert!(run(&DeleteFile, &dir, json!({"path": "d/f.txt"})).ok);
        assert!(!dir.path().join("d/f.txt").exists());
        assert_eq!(
            run(&DeleteFile, &dir, json!({"path": "d/f.txt"})).error_kind,
            Some(ErrorKind::NotFound)
        );
        assert_eq!(
            run(&DeleteFile, &dir, json!({"path": "../x"})).error_kind,
            Some(ErrorKind::OutsideWorkspace)
        );
        for bad in [".", "d/..", "d/."] {
            assert_eq!(
                run(&DeleteFile, &dir, json!({"path": bad})).error_kind,
                Some(ErrorKind::InvalidArguments),
                "{bad}"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn deleting_a_junction_removes_the_link_not_its_target() {
        let dir = TempDir::new("delete-junction");
        let outside = TempDir::new("delete-junction-target");
        outside.write("keep.txt", "keep");
        let link = dir.path().join("link");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(outside.path())
            .output()
            .expect("run mklink");
        assert!(made.status.success(), "mklink /J failed: {made:?}");
        // A file reached through the junction is still outside the workspace.
        assert_eq!(
            run(&DeleteFile, &dir, json!({"path": "link/keep.txt"})).error_kind,
            Some(ErrorKind::OutsideWorkspace)
        );
        let removed = run(&DeleteFile, &dir, json!({"path": "link"}));
        assert!(removed.ok, "{removed:?}");
        assert!(removed.content.contains("deleted the link link"));
        assert!(std::fs::symlink_metadata(&link).is_err());
        assert_eq!(read(&outside, "keep.txt"), "keep");
    }

    #[test]
    fn deleting_a_symlink_removes_the_link_not_its_target() {
        let dir = TempDir::new("delete-symlink");
        dir.write("target.txt", "keep");
        let link = dir.path().join("link.txt");
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file(dir.path().join("target.txt"), &link);
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(dir.path().join("target.txt"), &link);
        if made.is_err() {
            eprintln!("skipped: cannot create symlinks here ({made:?})");
            return;
        }
        assert!(run(&DeleteFile, &dir, json!({"path": "link.txt"})).ok);
        assert!(std::fs::symlink_metadata(&link).is_err());
        assert_eq!(read(&dir, "target.txt"), "keep");
    }
}
