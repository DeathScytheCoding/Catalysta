//! What a run changed, measured against the state it started from (D-112).
//!
//! The goal check has to see the work, whoever made it: a file tool, a shell
//! command, or a change that was committed since. So [`Baseline::take`] keeps
//! the workspace's files as they were when the run began, and [`Baseline::scan`]
//! compares the disk with them. It reads files itself and asks Git only to
//! compare two temporary files, so the user's index, config and filters are
//! never touched.
//!
//! Files that `.gitignore` leaves out, and folders that only tools write
//! ([`GENERATED`]), are not looked at, except files that the run wrote with a
//! file tool.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use ignore::WalkBuilder;

use crate::request_queue::CancellationHandle;
use crate::tools::fs::{is_binary, version_of};
use crate::tools::process::{run_captured, ChildKiller};
use crate::tools::ToolContext;
use crate::workspace::Workspace;

/// Folders that hold no work of anyone.
const GENERATED: &[&str] = &[
    ".git",
    "__pycache__",
    "node_modules",
    ".pytest_cache",
    ".mypy_cache",
    "target",
    // The hidden suite of an experiment, should one ever be there.
    ".exp-suite",
];

/// Endings of files that programs write as they run. Such a file, when only a
/// command made it, is shown but makes no earlier command output outdated.
const DATA: &[&str] = &[
    "bak", "cache", "csv", "db", "json", "jsonl", "log", "out", "sqlite", "tmp", "tsv", "txt",
];

/// The largest file kept, and the most kept in all. Beyond them only a file's
/// version is known, and a change to it is shown as the whole file.
const MOST_FILE_BYTES: u64 = 1 << 20;
const MOST_KEPT_BYTES: usize = 64 << 20;

/// A file whose time is this close to the look at it may still change without
/// its time changing, so its content is read again.
const RACY: Duration = Duration::from_secs(2);

const DIFF_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug)]
struct Seen {
    len: u64,
    modified: Option<SystemTime>,
    looked: SystemTime,
    version: String,
}

/// The versions of a workspace's files at one moment, by path.
pub type Versions = BTreeMap<String, String>;

/// How a changed file differs from the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    New,
    Edited,
    Deleted,
}

/// The files a run started from.
#[derive(Debug, Default)]
pub struct Baseline {
    versions: Versions,
    contents: BTreeMap<String, Vec<u8>>,
    /// What the last look saw, so that untouched files are not read again.
    seen: BTreeMap<String, Seen>,
}

fn wanted(path: &Path) -> bool {
    !path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| GENERATED.contains(&n))
}

/// Every file of the workspace that counts, by its path with `/`.
fn files(workspace: &Workspace) -> BTreeMap<String, PathBuf> {
    WalkBuilder::new(workspace.root())
        .hidden(false)
        .require_git(false)
        // Only the workspace's own rules: the same everywhere.
        .parents(false)
        .git_global(false)
        .filter_entry(|entry| entry.depth() == 0 || wanted(entry.path()))
        .build()
        .flatten()
        .filter(|entry| entry.file_type().is_some_and(|t| t.is_file()))
        .map(|entry| (workspace.relative(entry.path()), entry.into_path()))
        .collect()
}

impl Baseline {
    /// Keep the workspace as it is now.
    pub fn take(workspace: &Workspace) -> Self {
        let mut out = Self::default();
        let mut kept = 0usize;
        for (name, path) in files(workspace) {
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            let looked = SystemTime::now();
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let version = version_of(&bytes);
            out.seen.insert(
                name.clone(),
                Seen {
                    len: meta.len(),
                    modified: meta.modified().ok(),
                    looked,
                    version: version.clone(),
                },
            );
            out.versions.insert(name.clone(), version);
            if meta.len() <= MOST_FILE_BYTES && kept + bytes.len() <= MOST_KEPT_BYTES {
                kept += bytes.len();
                out.contents.insert(name, bytes);
            }
        }
        out
    }

    /// The workspace's files now. `written` are files that the run wrote with
    /// a tool: they count even where `.gitignore` leaves them out.
    pub fn scan(&mut self, workspace: &Workspace, written: &[String]) -> Versions {
        let mut found = files(workspace);
        // A file that a new `.gitignore` rule hides is not gone.
        for name in self.versions.keys().chain(written) {
            if !found.contains_key(name) {
                if let Some(path) = workspace.resolve(name).ok().filter(|p| p.is_file()) {
                    found.insert(name.clone(), path);
                }
            }
        }
        let mut now = Versions::new();
        for (name, path) in found {
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            let modified = meta.modified().ok();
            let known = self.seen.get(&name).filter(|seen| {
                seen.len == meta.len()
                    && seen.modified == modified
                    && modified
                        .is_some_and(|m| seen.looked.duration_since(m).is_ok_and(|age| age > RACY))
            });
            let version = match known {
                Some(seen) => seen.version.clone(),
                None => {
                    let looked = SystemTime::now();
                    let Ok(bytes) = std::fs::read(&path) else {
                        continue;
                    };
                    let version = version_of(&bytes);
                    self.seen.insert(
                        name.clone(),
                        Seen {
                            len: meta.len(),
                            modified,
                            looked,
                            version: version.clone(),
                        },
                    );
                    version
                }
            };
            now.insert(name, version);
        }
        now
    }

    /// The files that differ from the start.
    pub fn changed(&self, now: &Versions) -> Vec<(String, How)> {
        differing(&self.versions, now)
            .into_iter()
            .map(|name| {
                let how = match (self.versions.contains_key(&name), now.contains_key(&name)) {
                    (true, true) => How::Edited,
                    (false, _) => How::New,
                    (true, false) => How::Deleted,
                };
                (name, how)
            })
            .collect()
    }

    /// The files whose difference between two looks makes a command's output
    /// from the first one outdated: all but data that only programs wrote.
    pub fn outdating(&self, then: &Versions, now: &Versions, written: &[String]) -> Vec<String> {
        differing(then, now)
            .into_iter()
            .filter(|name| {
                self.versions.contains_key(name) || written.contains(name) || !is_data(name)
            })
            .collect()
    }

    /// The change to one file as text: a diff, the whole text of a new file,
    /// or what else can be said of it.
    pub fn describe(
        &self,
        name: &str,
        how: How,
        workspace: &Workspace,
        cancel: &CancellationHandle,
    ) -> String {
        if how == How::Deleted {
            return "(deleted)".to_string();
        }
        let now = workspace
            .resolve(name)
            .ok()
            .and_then(|path| std::fs::read(path).ok());
        let Some(now) = now else {
            return "(it could not be read)".to_string();
        };
        let Some(text) = text_of(&now) else {
            return format!("(not text, {} bytes)", now.len());
        };
        let before = self.contents.get(name).and_then(|bytes| text_of(bytes));
        match (how, before) {
            (How::New, _) => format!("(a new file)\n{text}"),
            (_, Some(before)) if before == text => {
                "(only its line ends or its encoding changed)".to_string()
            }
            (_, Some(before)) => diff(&before, &text, workspace, cancel).unwrap_or_else(|| {
                format!("(changed; no comparison could be made, so the whole file)\n{text}")
            }),
            _ => format!("(changed; its earlier state was not kept, so the whole file)\n{text}"),
        }
    }
}

/// The paths whose versions differ, or that only one side has.
fn differing(a: &Versions, b: &Versions) -> BTreeSet<String> {
    a.keys()
        .chain(b.keys())
        .filter(|name| a.get(*name) != b.get(*name))
        .cloned()
        .collect()
}

/// The text of a file, or `None` when it holds none. Line ends become `\n`, so
/// that a tool that rewrites them changes nothing else. UTF-16 is read by its
/// byte order mark: `>` in Windows PowerShell writes it.
pub fn text_of(bytes: &[u8]) -> Option<String> {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.chunks_exact(2).map(|p| unit([p[0], p[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    let text = match bytes {
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ if is_binary(bytes) => return None,
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    };
    Some(text.replace("\r\n", "\n"))
}

/// Whether programs usually write files that end like `name`.
pub fn is_data(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| DATA.contains(&e.to_lowercase().as_str()))
}

/// The hunks between two texts, made by Git from copies in a temporary folder.
fn diff(
    before: &str,
    now: &str,
    workspace: &Workspace,
    cancel: &CancellationHandle,
) -> Option<String> {
    let folder = std::env::temp_dir().join(crate::context::new_id("diff"));
    std::fs::create_dir_all(&folder).ok()?;
    let made = || -> Option<String> {
        std::fs::write(folder.join("before"), before).ok()?;
        std::fs::write(folder.join("now"), now).ok()?;
        let mut command = Command::new("git");
        command
            .current_dir(&folder)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("GIT_EXTERNAL_DIFF")
            .env_remove("GIT_DIR")
            .args(["--no-pager", "-c", "core.autocrlf=false", "diff"])
            .args(["--no-index", "--no-ext-diff", "--no-textconv", "--no-color"])
            .args(["--", "before", "now"]);
        let ctx = ToolContext::new(workspace, cancel, DIFF_TIMEOUT);
        let output = run_captured(command, &ctx, &mut ChildKiller).ok()?;
        // Everything before the first hunk names the temporary files.
        let from = output.stdout.find("@@")?;
        Some(output.stdout[from..].to_string())
    };
    let out = made();
    let _ = std::fs::remove_dir_all(&folder);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::test_support::TempDir;

    fn at(dir: &TempDir) -> Workspace {
        Workspace::new(dir.path()).unwrap()
    }

    fn names(list: &[(String, How)]) -> Vec<(&str, How)> {
        list.iter().map(|(n, how)| (n.as_str(), *how)).collect()
    }

    #[test]
    fn new_edited_and_deleted_files_are_found_whoever_changed_them() {
        let dir = TempDir::new("baseline");
        for file in ["a.py", "b.py", "same.py", "gone.py"] {
            dir.write(file, "x = 1\ny = 2\n");
        }
        dir.write(".gitignore", "build/\n");
        dir.write("build/out.o", "1");
        let workspace = at(&dir);
        let mut start = Baseline::take(&workspace);
        let now = start.scan(&workspace, &[]);
        assert!(start.changed(&now).is_empty());

        // The same length, straight after the first look.
        dir.write("a.py", "x = 7\ny = 2\n");
        dir.write("src/new.py", "z = 3\n");
        dir.write("build/out.o", "2");
        dir.write("build/mine.py", "by a tool");
        dir.write("__pycache__/a.pyc", "p");
        dir.write(".exp-suite/check.py", "hidden");
        std::fs::remove_file(dir.path().join("gone.py")).unwrap();
        // Hidden by a new rule, but not gone.
        dir.write(".gitignore", "build/\nb.py\n");
        let now = start.scan(&workspace, &["build/mine.py".to_string()]);
        let changed = start.changed(&now);
        assert_eq!(
            names(&changed),
            [
                (".gitignore", How::Edited),
                ("a.py", How::Edited),
                ("build/mine.py", How::New),
                ("gone.py", How::Deleted),
                ("src/new.py", How::New),
            ]
        );
        let cancel = CancellationHandle::new();
        let shown = |name: &str, how| start.describe(name, how, &workspace, &cancel);
        let edit = shown("a.py", How::Edited);
        assert!(
            edit.starts_with("@@") && edit.contains("-x = 1\n+x = 7"),
            "{edit}"
        );
        assert!(shown("src/new.py", How::New).ends_with("z = 3\n"));
        assert_eq!(shown("gone.py", How::Deleted), "(deleted)");
    }

    #[test]
    fn windows_encodings_and_line_ends_hide_nothing() {
        let utf16 = |text: &str, unit: fn(u16) -> [u8; 2]| -> Vec<u8> {
            std::iter::once('\u{feff}')
                .chain(text.chars())
                .collect::<String>()
                .encode_utf16()
                .flat_map(unit)
                .collect()
        };
        for bytes in [
            utf16("é = 1\r\n", u16::to_le_bytes),
            utf16("é = 1\r\n", u16::to_be_bytes),
            "\u{feff}é = 1\r\n".as_bytes().to_vec(),
        ] {
            assert_eq!(text_of(&bytes).as_deref(), Some("é = 1\n"));
        }
        assert_eq!(text_of(b"a\0b"), None);

        let dir = TempDir::new("baseline-ends");
        let lines: String = (1..=50).map(|n| format!("x{n} = {n}\n")).collect();
        dir.write("a.py", &lines);
        dir.write("b.py", &lines);
        dir.write("made.py", "");
        let workspace = at(&dir);
        let start = Baseline::take(&workspace);
        let edited = lines.replace("x30 = 30\n", "x30 = 7\n");
        dir.write("a.py", &edited.replace('\n', "\r\n"));
        dir.write("b.py", &lines.replace('\n', "\r\n"));
        let made = dir.path().join("made.py");
        std::fs::write(made, utf16("made\r\n", u16::to_le_bytes)).unwrap();
        let cancel = CancellationHandle::new();
        let shown = |name: &str, how| start.describe(name, how, &workspace, &cancel);
        let edit = shown("a.py", How::Edited);
        assert!(edit.contains("-x30 = 30\n+x30 = 7\n"), "{edit}");
        assert!(!edit.contains("x2 ="), "only the change: {edit}");
        assert!(shown("b.py", How::Edited).contains("only its line ends"));
        assert_eq!(shown("made.py", How::New), "(a new file)\nmade\n");
    }

    #[test]
    fn data_that_a_program_writes_outdates_nothing() {
        let dir = TempDir::new("baseline-data");
        dir.write("a.py", "1");
        dir.write("settings.json", "{}");
        let workspace = at(&dir);
        let mut start = Baseline::take(&workspace);
        let then = start.scan(&workspace, &[]);
        dir.write("tickets.json", "[]");
        let written = vec!["rules.json".to_string()];
        let now = start.scan(&workspace, &written);
        assert!(start.outdating(&then, &now, &written).is_empty());
        assert_eq!(start.changed(&now).len(), 1, "still shown");
        dir.write("rules.json", "[1]");
        dir.write("settings.json", "[2]");
        dir.write("made_by_shell.py", "3");
        let now = start.scan(&workspace, &written);
        assert_eq!(
            start.outdating(&then, &now, &written),
            ["made_by_shell.py", "rules.json", "settings.json"]
        );
    }
}
