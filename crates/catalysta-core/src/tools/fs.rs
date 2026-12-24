//! Read-only file tools (`TL-2`): `read_file`, `list_dir`, `find_files`, and
//! `search_text`.
//!
//! All paths are confined to the workspace ([`ToolContext::resolve`], `PI-6`).
//! Directory walks respect `.gitignore`, `.ignore`, and git's exclude files
//! (also outside a git repository), skip `.git`, and stop at their result
//! caps. Output names paths relative to the workspace root with `/`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use ignore::overrides::{Override, OverrideBuilder};
use ignore::{Match, WalkBuilder};
use regex::RegexBuilder;
use serde_json::{json, Value};

use super::{ErrorKind, PermissionClass, Tool, ToolContext, ToolResult, ToolSpec};

/// Lines `read_file` returns when no range is given.
pub const READ_FILE_DEFAULT_LINES: usize = 400;
/// Files larger than this are refused by `read_file` and skipped by searches.
pub const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;
/// Entries `list_dir` returns at most.
pub const LIST_DIR_MAX_ENTRIES: usize = 500;
/// Paths `find_files` returns at most.
pub const FIND_FILES_MAX_RESULTS: usize = 500;
/// Matches `search_text` returns at most.
pub const SEARCH_MAX_MATCHES: usize = 200;
/// Longer lines are clipped in search output.
const MAX_LINE_CHARS: usize = 400;

/// The built-in read tools.
pub fn read_tools() -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(ReadFile),
        Box::new(ListDir),
        Box::new(FindFiles),
        Box::new(SearchText),
    ]
}

fn str_arg<'v>(args: &'v Value, name: &str) -> Option<&'v str> {
    args.get(name).and_then(Value::as_str)
}

fn u64_arg(args: &Value, name: &str) -> Option<u64> {
    args.get(name).and_then(Value::as_u64)
}

/// Read a text file: refuses directories, binary files, and huge files.
/// Returns the text and its [`version_of`] the raw bytes.
pub(crate) fn read_text(path: &Path, shown: &str) -> Result<(String, String), ToolResult> {
    let meta = std::fs::metadata(path).map_err(|e| not_found_or_io(e, shown))?;
    if meta.is_dir() {
        return Err(ToolResult::error(
            ErrorKind::InvalidArguments,
            format!("{shown} is a directory; use list_dir"),
        ));
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(ToolResult::error(
            ErrorKind::InvalidArguments,
            format!(
                "{shown} is {} bytes, larger than the {MAX_FILE_BYTES}-byte limit",
                meta.len()
            ),
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| not_found_or_io(e, shown))?;
    if is_binary(&bytes) {
        return Err(ToolResult::error(
            ErrorKind::InvalidArguments,
            format!("{shown} looks like a binary file"),
        ));
    }
    Ok((
        String::from_utf8_lossy(&bytes).into_owned(),
        version_of(&bytes),
    ))
}

/// A short content version (64-bit FNV-1a, hex) that `edit_file` and
/// `write_file` can check to refuse writing over a file that changed since it
/// was read.
pub fn version_of(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

pub(crate) fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|&b| b == 0)
}

pub(crate) fn not_found_or_io(e: std::io::Error, shown: &str) -> ToolResult {
    if e.kind() == std::io::ErrorKind::NotFound {
        ToolResult::error(ErrorKind::NotFound, format!("{shown} does not exist"))
    } else {
        ToolResult::error(ErrorKind::Io, format!("{shown}: {e}"))
    }
}

/// A gitignore-aware walker over `root`.
fn walker(root: &Path, max_depth: Option<usize>) -> ignore::Walk {
    WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_exclude(true)
        .git_global(false)
        .require_git(false)
        .parents(true)
        .max_depth(max_depth)
        .filter_entry(|entry| entry.file_name() != ".git")
        .sort_by_file_name(|a, b| a.cmp(b))
        .build()
}

/// A glob matcher with gitignore semantics: `*.rs` matches at any depth,
/// `src/**/*.rs` is anchored at the workspace root.
fn glob_matcher(root: &Path, glob: &str) -> Result<Override, ToolResult> {
    let mut builder = OverrideBuilder::new(root);
    builder
        .add(glob)
        .map_err(|e| ToolResult::error(ErrorKind::InvalidArguments, format!("bad glob: {e}")))?;
    builder
        .build()
        .map_err(|e| ToolResult::error(ErrorKind::InvalidArguments, format!("bad glob: {e}")))
}

fn glob_matches(matcher: &Override, path: &Path) -> bool {
    matches!(matcher.matched(path, false), Match::Whitelist(_))
}

pub(crate) fn clip(line: &str) -> String {
    if line.chars().count() <= MAX_LINE_CHARS {
        line.to_string()
    } else {
        let head: String = line.chars().take(MAX_LINE_CHARS).collect();
        format!("{head}… [line clipped]")
    }
}

/// `read_file`: a line range of a text file, with line numbers.
pub struct ReadFile;

impl Tool for ReadFile {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "read_file",
            description: "Read a text file in the workspace. Returns numbered lines \
                (`<number>| <text>`; the number and bar are not part of the file). Without a \
                range, returns the first 400 lines; use start_line and end_line to read more. The \
                header shows the file's version, which edit_file and write_file can check.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path, relative to the workspace root." },
                    "start_line": { "type": "integer", "minimum": 1, "description": "First line to return (1-based)." },
                    "end_line": { "type": "integer", "minimum": 1, "description": "Last line to return (inclusive)." }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
            permission: PermissionClass::Read,
        }
    }

    fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
        let shown = str_arg(args, "path").unwrap_or_default();
        let path = match ctx.resolve(shown) {
            Ok(p) => p,
            Err(e) => return e,
        };
        let shown = ctx.workspace.relative(&path);
        let (text, version) = match read_text(&path, &shown) {
            Ok(t) => t,
            Err(e) => return e,
        };
        let lines: Vec<&str> = text.lines().collect();
        let total = lines.len();
        let start = u64_arg(args, "start_line").unwrap_or(1) as usize;
        let end = u64_arg(args, "end_line")
            .map(|e| e as usize)
            .unwrap_or(start + READ_FILE_DEFAULT_LINES - 1)
            .min(total);
        if total == 0 {
            return ToolResult::ok(format!("{shown} is empty (version {version})"));
        }
        if start > total {
            return ToolResult::error(
                ErrorKind::InvalidArguments,
                format!("start_line {start} is past the end of {shown} ({total} lines)"),
            );
        }
        if end < start {
            return ToolResult::error(
                ErrorKind::InvalidArguments,
                format!("end_line {end} is before start_line {start}"),
            );
        }
        let width = end.to_string().len();
        let mut out = format!("{shown} (lines {start}-{end} of {total}, version {version})\n");
        for (i, line) in lines[start - 1..end].iter().enumerate() {
            let _ = writeln!(out, "{:>width$}| {line}", start + i);
        }
        if end < total {
            let _ = writeln!(
                out,
                "[{} more lines; continue with start_line={}]",
                total - end,
                end + 1
            );
        }
        ToolResult::ok(out)
    }
}

/// `list_dir`: a directory listing, gitignore-aware.
pub struct ListDir;

impl Tool for ListDir {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "list_dir",
            description: "List a directory in the workspace, skipping files ignored by \
                .gitignore. Directories end with `/`; files show their size in bytes.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Directory, relative to the workspace root. Default: the root." },
                    "depth": { "type": "integer", "minimum": 1, "description": "How many levels to list (1-5). Default 1." }
                },
                "additionalProperties": false
            }),
            permission: PermissionClass::Read,
        }
    }

    fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
        let dir = match ctx.resolve(str_arg(args, "path").unwrap_or(".")) {
            Ok(p) => p,
            Err(e) => return e,
        };
        let shown = ctx.workspace.relative(&dir);
        match std::fs::metadata(&dir) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                return ToolResult::error(
                    ErrorKind::InvalidArguments,
                    format!("{shown} is a file; use read_file"),
                )
            }
            Err(e) => return not_found_or_io(e, &shown),
        }
        let depth = u64_arg(args, "depth").unwrap_or(1).clamp(1, 5) as usize;
        let mut out = format!("{shown}/\n");
        let mut count = 0;
        for entry in walker(&dir, Some(depth)).flatten() {
            if entry.depth() == 0 {
                continue;
            }
            if let Some(stopped) = ctx.interrupted() {
                return stopped;
            }
            if count == LIST_DIR_MAX_ENTRIES {
                let _ = writeln!(
                    out,
                    "[stopped at {LIST_DIR_MAX_ENTRIES} entries; list a subdirectory]"
                );
                break;
            }
            count += 1;
            let indent = "  ".repeat(entry.depth());
            let name = entry.file_name().to_string_lossy();
            if entry.file_type().is_some_and(|t| t.is_dir()) {
                let _ = writeln!(out, "{indent}{name}/");
            } else {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                let _ = writeln!(out, "{indent}{name} ({size} bytes)");
            }
        }
        if count == 0 {
            out.push_str("  (empty)\n");
        }
        ToolResult::ok(out)
    }
}

/// `find_files`: files matching a glob, gitignore-aware.
pub struct FindFiles;

impl Tool for FindFiles {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "find_files",
            description: "Find files in the workspace whose path matches a glob, skipping \
                ignored files. `*.rs` matches at any depth; `src/**/*.rs` is anchored at the root.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "glob": { "type": "string", "description": "Glob pattern, for example `**/*.toml` or `*.rs`." }
                },
                "required": ["glob"],
                "additionalProperties": false
            }),
            permission: PermissionClass::Read,
        }
    }

    fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
        let root = ctx.workspace.root();
        let glob = str_arg(args, "glob").unwrap_or_default();
        let matcher = match glob_matcher(root, glob) {
            Ok(m) => m,
            Err(e) => return e,
        };
        let mut found: Vec<String> = Vec::new();
        let mut capped = false;
        for entry in walker(root, None).flatten() {
            if let Some(stopped) = ctx.interrupted() {
                return stopped;
            }
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            if glob_matches(&matcher, entry.path()) {
                if found.len() == FIND_FILES_MAX_RESULTS {
                    capped = true;
                    break;
                }
                found.push(ctx.workspace.relative(entry.path()));
            }
        }
        if found.is_empty() {
            return ToolResult::ok(format!("no files match {glob}"));
        }
        let mut out = found.join("\n");
        out.push('\n');
        if capped {
            let _ = writeln!(
                out,
                "[stopped at {FIND_FILES_MAX_RESULTS} files; use a narrower glob]"
            );
        }
        ToolResult::ok(out)
    }
}

/// `search_text`: regex search with context lines, gitignore-aware.
pub struct SearchText;

impl Tool for SearchText {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "search_text",
            description: "Search file contents in the workspace with a regular expression \
                (Rust regex syntax), skipping ignored and binary files. Output lines are \
                `path:line: text` for matches and `path-line- text` for context.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "pattern": { "type": "string", "description": "Regular expression." },
                    "path": { "type": "string", "description": "File or directory to search. Default: the workspace root." },
                    "glob": { "type": "string", "description": "Only search files matching this glob, for example `*.rs`." },
                    "context_lines": { "type": "integer", "minimum": 0, "description": "Lines of context around each match (0-5). Default 0." },
                    "case_insensitive": { "type": "boolean", "description": "Ignore letter case. Default false." }
                },
                "required": ["pattern"],
                "additionalProperties": false
            }),
            permission: PermissionClass::Read,
        }
    }

    fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
        let pattern = str_arg(args, "pattern").unwrap_or_default();
        let regex = match RegexBuilder::new(pattern)
            .case_insensitive(args.get("case_insensitive").and_then(Value::as_bool) == Some(true))
            .size_limit(1 << 20)
            .build()
        {
            Ok(r) => r,
            Err(e) => {
                return ToolResult::error(
                    ErrorKind::InvalidArguments,
                    format!("bad regular expression: {e}"),
                )
            }
        };
        let start = match ctx.resolve(str_arg(args, "path").unwrap_or(".")) {
            Ok(p) => p,
            Err(e) => return e,
        };
        if let Err(e) = std::fs::metadata(&start) {
            return not_found_or_io(e, &ctx.workspace.relative(&start));
        }
        let matcher = match str_arg(args, "glob") {
            Some(glob) => match glob_matcher(ctx.workspace.root(), glob) {
                Ok(m) => Some(m),
                Err(e) => return e,
            },
            None => None,
        };
        let context = u64_arg(args, "context_lines").unwrap_or(0).min(5) as usize;

        let mut out = String::new();
        let mut matches = 0;
        let mut files = 0;
        let mut capped = false;
        'walk: for entry in walker(&start, None).flatten() {
            if let Some(stopped) = ctx.interrupted() {
                return stopped;
            }
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let path: PathBuf = entry.path().to_path_buf();
            if matcher.as_ref().is_some_and(|m| !glob_matches(m, &path)) {
                continue;
            }
            if entry.metadata().map(|m| m.len()).unwrap_or(0) > MAX_FILE_BYTES {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if is_binary(&bytes) {
                continue;
            }
            let text = String::from_utf8_lossy(&bytes);
            let lines: Vec<&str> = text.lines().collect();
            let hits: Vec<usize> = lines
                .iter()
                .enumerate()
                .filter(|(_, line)| regex.is_match(line))
                .map(|(i, _)| i)
                .collect();
            if hits.is_empty() {
                continue;
            }
            files += 1;
            let shown = ctx.workspace.relative(&path);
            let mut last_printed: Option<usize> = None;
            for &hit in &hits {
                if matches == SEARCH_MAX_MATCHES {
                    capped = true;
                    break 'walk;
                }
                matches += 1;
                let from = hit.saturating_sub(context);
                let to = (hit + context).min(lines.len() - 1);
                if context > 0 && last_printed.is_some_and(|l| from > l + 1) {
                    out.push_str("--\n");
                }
                for (i, line) in lines.iter().enumerate().take(to + 1).skip(from) {
                    if last_printed.is_some_and(|l| i <= l) {
                        continue;
                    }
                    let sep = if hits.binary_search(&i).is_ok() {
                        ':'
                    } else {
                        '-'
                    };
                    let _ = writeln!(out, "{shown}{sep}{}{sep} {}", i + 1, clip(line));
                    last_printed = Some(i);
                }
            }
        }
        if matches == 0 {
            return ToolResult::ok(format!("no matches for {pattern}"));
        }
        if capped {
            let _ = writeln!(
                out,
                "[stopped at {SEARCH_MAX_MATCHES} matches; narrow the pattern, path, or glob]"
            );
        } else {
            let _ = writeln!(out, "[{matches} matches in {files} files]");
        }
        ToolResult::ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request_queue::CancellationHandle;
    use crate::workspace::test_support::TempDir;
    use crate::workspace::Workspace;
    use std::time::Duration;

    fn fixture() -> TempDir {
        let dir = TempDir::new("fs-tools");
        dir.write(".gitignore", "target/\n*.log\n");
        dir.write(
            "src/lib.rs",
            "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n",
        );
        dir.write(
            "src/main.rs",
            "fn main() {\n    println!(\"{}\", add(1, 2));\n}\n",
        );
        dir.write("src/nested/deep.rs", "// TODO: deep\n");
        dir.write("target/debug/out.rs", "fn add() {}\n");
        dir.write("build.log", "add add add\n");
        dir.write("README.md", "# Demo\nadd numbers\n");
        let numbered: String = (1..=1000).map(|i| format!("row {i}\n")).collect();
        dir.write("big.txt", &numbered);
        std::fs::write(dir.path().join("image.bin"), [0u8, 1, 2, 3]).unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        dir.write(".git/config", "add\n");
        dir
    }

    fn run(tool: &dyn Tool, dir: &TempDir, args: Value) -> ToolResult {
        let ws = Workspace::new(dir.path()).unwrap();
        let cancel = CancellationHandle::new();
        let ctx = ToolContext::new(&ws, &cancel, Duration::from_secs(10));
        super::super::schema::validate(&tool.spec().parameters, &args).expect("valid args");
        tool.execute(&args, &ctx)
    }

    #[test]
    fn read_file_returns_numbered_ranges_and_a_continuation_hint() {
        let dir = fixture();
        let first = run(&ReadFile, &dir, json!({"path": "big.txt"}));
        assert!(first
            .content
            .starts_with("big.txt (lines 1-400 of 1000, version "));
        assert!(first.content.contains("  1| row 1\n"));
        assert!(first.content.contains("400| row 400\n"));
        assert!(!first.content.contains("row 401"));
        assert!(first.content.contains("continue with start_line=401"));
        let range = run(
            &ReadFile,
            &dir,
            json!({"path": "big.txt", "start_line": 998, "end_line": 2000}),
        );
        assert!(range.content.contains("998| row 998"));
        assert!(range.content.contains("1000| row 1000"));
        assert!(!range.content.contains("more lines"));
    }

    #[test]
    fn read_file_refuses_bad_targets() {
        let dir = fixture();
        let kind = |args| run(&ReadFile, &dir, args).error_kind;
        assert_eq!(kind(json!({"path": "nope.rs"})), Some(ErrorKind::NotFound));
        assert_eq!(
            kind(json!({"path": "src"})),
            Some(ErrorKind::InvalidArguments)
        );
        assert_eq!(
            kind(json!({"path": "image.bin"})),
            Some(ErrorKind::InvalidArguments)
        );
        assert_eq!(
            kind(json!({"path": "../x"})),
            Some(ErrorKind::OutsideWorkspace)
        );
        assert_eq!(
            kind(json!({"path": "big.txt", "start_line": 5000})),
            Some(ErrorKind::InvalidArguments)
        );
    }

    #[test]
    fn list_dir_respects_gitignore_and_depth() {
        let dir = fixture();
        let top = run(&ListDir, &dir, json!({})).content;
        assert!(top.contains("src/\n"));
        assert!(top.contains("README.md ("));
        assert!(!top.contains("target"), "{top}");
        assert!(!top.contains("build.log"));
        assert!(!top.contains(".git/"));
        assert!(top.contains(".gitignore"));
        assert!(!top.contains("lib.rs"));
        let deep = run(&ListDir, &dir, json!({"path": "src", "depth": 3})).content;
        assert!(deep.contains("    deep.rs"));
        assert_eq!(
            run(&ListDir, &dir, json!({"path": "README.md"})).error_kind,
            Some(ErrorKind::InvalidArguments)
        );
    }

    #[test]
    fn find_files_matches_globs_with_gitignore_semantics() {
        let dir = fixture();
        let rs = run(&FindFiles, &dir, json!({"glob": "*.rs"})).content;
        assert_eq!(rs, "src/lib.rs\nsrc/main.rs\nsrc/nested/deep.rs\n");
        let anchored = run(&FindFiles, &dir, json!({"glob": "src/*.rs"})).content;
        assert_eq!(anchored, "src/lib.rs\nsrc/main.rs\n");
        let none = run(&FindFiles, &dir, json!({"glob": "*.py"})).content;
        assert_eq!(none, "no files match *.py");
    }

    #[test]
    fn search_text_finds_matches_with_context_and_skips_ignored_files() {
        let dir = fixture();
        let out = run(&SearchText, &dir, json!({"pattern": "add"})).content;
        assert!(out.contains("src/lib.rs:1: pub fn add"), "{out}");
        assert!(out.contains("src/main.rs:2:"));
        assert!(out.contains("README.md:2: add numbers"));
        assert!(!out.contains("target/"));
        assert!(!out.contains("build.log"));
        assert!(!out.contains(".git/"));
        assert!(!out.contains("image.bin"));
        let ctx = run(
            &SearchText,
            &dir,
            json!({"pattern": "a \\+ b", "context_lines": 1, "glob": "*.rs"}),
        )
        .content;
        assert!(ctx.contains("src/lib.rs-1- pub fn add"));
        assert!(ctx.contains("src/lib.rs:2:     a + b"));
        assert!(ctx.contains("src/lib.rs-3- }"));
        let ci = run(
            &SearchText,
            &dir,
            json!({"pattern": "todo", "case_insensitive": true}),
        )
        .content;
        assert!(ci.contains("src/nested/deep.rs:1:"));
        assert_eq!(
            run(&SearchText, &dir, json!({"pattern": "("})).error_kind,
            Some(ErrorKind::InvalidArguments)
        );
    }

    #[test]
    fn search_text_stops_at_its_match_cap() {
        let dir = fixture();
        let out = run(
            &SearchText,
            &dir,
            json!({"pattern": "row", "path": "big.txt"}),
        )
        .content;
        assert_eq!(
            out.lines().filter(|l| l.starts_with("big.txt:")).count(),
            SEARCH_MAX_MATCHES
        );
        assert!(out.contains("[stopped at 200 matches"));
    }
}
