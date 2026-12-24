//! Disposable working copies (spec §6.10: a fresh checkout per run).
//!
//! A W1 copy is a snapshot of the pinned commit **without history and without
//! the excluded paths** (`experiments/` always): the files are checked out
//! through a temporary index, so the source repository is never modified, and
//! the copy gets a fresh git repository with one commit. Without history the
//! agent cannot recover the hidden suites with `git show`. A W2 copy is an
//! empty repository.
//!
//! Every copy is created under the runner's root next to a marker file holding
//! a random token. [`crate::policy::AutoApprove`] checks that marker, so
//! auto-approval only ever applies inside a copy this process created.
//!
//! A copy is deleted when it is dropped unless it was explicitly kept, so a
//! run that fails part way (after the hidden suite was copied in, say) never
//! leaves a solved copy beside the next run's: `run_command` is not confined
//! to the workspace and could reach it (K-028).

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};

/// Always left out of W1 copies: the hidden suites and subjects live there.
pub const ALWAYS_EXCLUDED: &str = "experiments";

/// Where copies are made.
pub struct WorkingCopies {
    root: PathBuf,
}

/// A copy this process created. It has no public constructor. Dropping it
/// deletes it; call [`DisposableCopy::keep`] to leave it on disk.
#[derive(Debug)]
pub struct DisposableCopy {
    path: PathBuf,
    marker: PathBuf,
    token: String,
    /// The copy's snapshot commit: what the run started from.
    snapshot: Option<String>,
    /// Set once the copy was kept or removed explicitly.
    settled: bool,
}

impl DisposableCopy {
    /// The copy's directory (the workspace root for the run).
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The commit the run started from, whatever the agent commits on top
    /// of it (K-032).
    pub fn snapshot_commit(&self) -> Option<&str> {
        self.snapshot.as_deref()
    }

    pub(crate) fn marker(&self) -> &Path {
        &self.marker
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    /// Delete the copy and its marker, reporting a failure.
    pub fn remove(mut self) -> Result<()> {
        self.settled = true;
        std::fs::remove_dir_all(&self.path)
            .with_context(|| format!("removing {}", self.path.display()))?;
        let _ = std::fs::remove_file(&self.marker);
        Ok(())
    }

    /// Leave the copy on disk (for inspection) and return its path. The
    /// marker is removed, so auto-approve can never apply to it again.
    pub fn keep(mut self) -> PathBuf {
        self.settled = true;
        let _ = std::fs::remove_file(&self.marker);
        self.path.clone()
    }
}

impl Drop for DisposableCopy {
    fn drop(&mut self) {
        if !self.settled {
            let _ = std::fs::remove_dir_all(&self.path);
            let _ = std::fs::remove_file(&self.marker);
        }
    }
}

/// `path` without the Windows `\\?\` prefix: git does not accept verbatim
/// paths.
pub(crate) fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

fn git(dir: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(plain(dir))
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", "core.fsmonitor=false"]);
    command
}

fn run(mut command: Command, what: &str) -> Result<String> {
    let output = command
        .output()
        .with_context(|| format!("starting git to {what}"))?;
    if !output.status.success() {
        bail!(
            "git failed to {what}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Turn `dir` into a repository with one commit of its current files and
/// return that commit's id.
fn init_snapshot(dir: &Path, message: &str) -> Result<String> {
    let mut init = git(dir);
    init.args(["init", "-q", "-b", "main"]);
    run(init, "initialize the copy")?;
    let mut add = git(dir);
    add.args(["add", "-A"]);
    run(add, "stage the snapshot")?;
    let mut commit = git(dir);
    commit.args([
        "-c",
        "user.name=catalysta-exp",
        "-c",
        "user.email=exp@catalysta.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-q",
        "--allow-empty",
        "--no-verify",
        "-m",
        message,
    ]);
    run(commit, "commit the snapshot")?;
    let mut head = git(dir);
    head.args(["rev-parse", "HEAD"]);
    run(head, "read the snapshot commit")
}

/// Copy every file under `from` to the same place under `to`; returns how
/// many there were.
fn copy_files(from: &Path, to: &Path) -> Result<usize> {
    let mut files = 0;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            std::fs::create_dir_all(&target)?;
            files += copy_files(&entry.path(), &target)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), &target)?;
            files += 1;
        } else {
            bail!("{} is neither a file nor a folder", entry.path().display());
        }
    }
    Ok(files)
}

/// The full commit id of `commit` in `repo`.
pub fn resolve_commit(repo: &Path, commit: &str) -> Result<String> {
    let mut command = git(repo);
    command.args(["rev-parse", "--verify", &format!("{commit}^{{commit}}")]);
    run(command, &format!("resolve {commit}"))
}

impl WorkingCopies {
    /// Copies under `root`, which is created if needed.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        std::fs::create_dir_all(&root).with_context(|| format!("creating {}", root.display()))?;
        Ok(Self {
            root: std::fs::canonicalize(&root)?,
        })
    }

    /// The root copies are made under.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Entries already in the root: copies kept by `--keep-copies`, or left by
    /// a runner that was killed. A run's `run_command` can reach them, so the
    /// runner warns about them before it starts.
    pub fn leftovers(&self) -> Result<Vec<PathBuf>> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(&self.root)? {
            found.push(entry?.path());
        }
        found.sort();
        Ok(found)
    }

    fn fresh(&self, name: &str) -> Result<DisposableCopy> {
        let path = self.root.join(name);
        if path.exists() {
            bail!("{} already exists", path.display());
        }
        std::fs::create_dir_all(&path)?;
        let token = catalysta_core::context::new_id("copy");
        let marker = self.root.join(format!("{name}.disposable"));
        std::fs::write(&marker, &token)?;
        Ok(DisposableCopy {
            path: std::fs::canonicalize(&path)?,
            marker,
            token,
            snapshot: None,
            settled: false,
        })
    }

    /// An empty repository (W2).
    pub fn create_empty(&self, name: &str) -> Result<DisposableCopy> {
        let mut copy = self.fresh(name)?;
        copy.snapshot = Some(init_snapshot(copy.path(), "empty repository")?);
        Ok(copy)
    }

    /// A repository that starts with the files of `folder` (W2 with notes).
    ///
    /// # Errors
    /// When `folder` holds no files, or anything but files and folders (a
    /// link could lead out of the copy).
    pub fn create_from(&self, name: &str, folder: &Path) -> Result<DisposableCopy> {
        let mut copy = self.fresh(name)?;
        let files = copy_files(folder, copy.path())
            .with_context(|| format!("copying the starting folder {}", folder.display()))?;
        if files == 0 {
            bail!("the starting folder {} holds no files", folder.display());
        }
        copy.snapshot = Some(init_snapshot(copy.path(), "starting files")?);
        Ok(copy)
    }

    /// A snapshot of `commit` in `repo` without history and without
    /// `exclude` (plus [`ALWAYS_EXCLUDED`]) (W1).
    pub fn create_snapshot(
        &self,
        name: &str,
        repo: &Path,
        commit: &str,
        exclude: &[String],
    ) -> Result<DisposableCopy> {
        let sha = resolve_commit(repo, commit)?;
        let mut git_dir = git(repo);
        git_dir.args(["rev-parse", "--absolute-git-dir"]);
        let git_dir = run(git_dir, "find the repository")?;
        let mut copy = self.fresh(name)?;
        let index = self.root.join(format!("{name}.index"));

        let indexed = |args: &[&str], what: &str| -> Result<String> {
            let mut command = git(repo);
            command
                .env("GIT_INDEX_FILE", plain(&index))
                .arg(format!("--git-dir={git_dir}"))
                .arg(format!("--work-tree={}", plain(copy.path()).display()))
                .args(args);
            run(command, what)
        };
        let result = (|| -> Result<()> {
            indexed(&["read-tree", &sha], "read the commit")?;
            let mut excluded: Vec<&str> = vec![ALWAYS_EXCLUDED];
            excluded.extend(exclude.iter().map(String::as_str));
            for path in excluded {
                // `-f`: the index is the temporary one read from `commit`, so
                // git's check against the source repository's HEAD does not
                // apply (it refuses a file that changed since `commit`).
                indexed(
                    &[
                        "rm",
                        "-r",
                        "-q",
                        "-f",
                        "--cached",
                        "--ignore-unmatch",
                        "--",
                        path,
                    ],
                    &format!("leave out {path}"),
                )?;
            }
            indexed(&["checkout-index", "-a", "-f"], "write the files")?;
            Ok(())
        })();
        let _ = std::fs::remove_file(&index);
        result?;
        copy.snapshot = Some(init_snapshot(
            copy.path(),
            &format!("subject snapshot of {sha}"),
        )?);
        Ok(copy)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn temp(name: &str) -> PathBuf {
        use rand::RngCore;
        let path = std::env::temp_dir().join(format!(
            "catalysta-exp-{name}-{:x}",
            rand::thread_rng().next_u64()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    /// A source repository with a hidden-suite directory in its history.
    pub fn source_repo() -> PathBuf {
        let repo = temp("source");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::create_dir_all(repo.join("experiments/exp-1")).unwrap();
        std::fs::create_dir_all(repo.join("docs")).unwrap();
        std::fs::write(repo.join("src/lib.rs"), "pub fn a() {}\n").unwrap();
        std::fs::write(repo.join("docs/spec.md"), "spec\n").unwrap();
        std::fs::write(repo.join("experiments/exp-1/suite.txt"), "HIDDEN\n").unwrap();
        init_snapshot(&repo, "source").unwrap();
        repo
    }

    #[test]
    fn diff_stat_counts_changes_the_agent_committed() {
        let repo = source_repo();
        let copies = WorkingCopies::new(temp("copies-diffstat")).unwrap();
        let copy = copies
            .create_snapshot("run-1", &repo, "HEAD", &["docs".to_string()])
            .unwrap();
        let snapshot = copy
            .snapshot_commit()
            .expect("snapshot recorded")
            .to_string();
        // The agent commits one change and leaves another uncommitted (K-032).
        std::fs::write(copy.path().join("src/lib.rs"), "pub fn b() {}\n").unwrap();
        let mut add = git(copy.path());
        add.args(["add", "-A"]);
        run(add, "add").unwrap();
        let mut commit = git(copy.path());
        commit.args([
            "-c",
            "user.name=agent",
            "-c",
            "user.email=agent@t.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--no-verify",
            "-m",
            "agent work",
        ]);
        run(commit, "commit").unwrap();
        std::fs::write(copy.path().join("src/new.rs"), "pub fn c() {}\n").unwrap();

        let stat = crate::score::diff_stat(copy.path(), &snapshot).unwrap();
        assert!(stat.starts_with("2 files changed"), "{stat}");
        let empty = copies.create_empty("run-2").unwrap();
        assert!(empty.snapshot_commit().is_some());
    }

    #[test]
    fn an_excluded_file_that_changed_since_the_commit_is_left_out() {
        let repo = source_repo();
        std::fs::write(repo.join("notes.txt"), "names E:/source\n").unwrap();
        std::fs::write(repo.join("out1.txt"), "log\n").unwrap();
        let commit_all = |message: &str| {
            let mut add = git(&repo);
            add.args(["add", "-A"]);
            run(add, "add").unwrap();
            let mut commit = git(&repo);
            commit.args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-q",
                "--no-verify",
                "-m",
                message,
            ]);
            run(commit, "commit").unwrap();
        };
        commit_all("pin");
        let mut pin = git(&repo);
        pin.args(["rev-parse", "HEAD"]);
        let pin = run(pin, "rev-parse").unwrap().trim().to_string();
        // The file changes after the pinned commit, as PROJECT_CONTEXT.md does.
        std::fs::write(repo.join("notes.txt"), "changed later\n").unwrap();
        commit_all("later");
        let copies = WorkingCopies::new(temp("copies-changed")).unwrap();
        let copy = copies
            .create_snapshot(
                "run-1",
                &repo,
                &pin,
                &["notes.txt".to_string(), "out*.txt".to_string()],
            )
            .unwrap();
        assert!(copy.path().join("src/lib.rs").exists());
        assert!(!copy.path().join("notes.txt").exists());
        assert!(
            !copy.path().join("out1.txt").exists(),
            "globs are pathspecs"
        );
    }

    #[test]
    fn a_snapshot_has_no_history_and_no_hidden_files() {
        let repo = source_repo();
        let copies = WorkingCopies::new(temp("copies")).unwrap();
        let copy = copies
            .create_snapshot("run-1", &repo, "HEAD", &["docs".to_string()])
            .unwrap();
        assert!(copy.path().join("src/lib.rs").exists());
        assert!(!copy.path().join("experiments").exists());
        assert!(!copy.path().join("docs").exists());
        let log = run(
            {
                let mut c = git(copy.path());
                c.args(["log", "--oneline"]);
                c
            },
            "log",
        )
        .unwrap();
        assert_eq!(log.lines().count(), 1, "one snapshot commit: {log}");
        let mut all = git(copy.path());
        all.args(["log", "--all", "-p"]);
        assert!(!run(all, "log -p").unwrap().contains("HIDDEN"));
        // The source repository is untouched.
        let mut status = git(&repo);
        status.args(["status", "--porcelain"]);
        assert_eq!(run(status, "status").unwrap(), "");
        let path = copy.path().to_path_buf();
        copy.remove().unwrap();
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn a_dropped_copy_is_deleted_and_a_kept_one_stays_without_its_marker() {
        let copies = WorkingCopies::new(temp("copies")).unwrap();
        let dropped = copies.create_empty("dropped").unwrap();
        std::fs::create_dir_all(dropped.path().join(".exp-suite")).unwrap();
        let (path, marker) = (dropped.path().to_path_buf(), dropped.marker().to_path_buf());
        drop(dropped);
        assert!(!path.exists() && !marker.exists());

        let kept = copies.create_empty("kept").unwrap();
        let marker = kept.marker().to_path_buf();
        let path = kept.keep();
        assert!(path.join(".git").exists());
        assert!(
            !marker.exists(),
            "a kept copy can no longer be auto-approved"
        );
        assert_eq!(copies.leftovers().unwrap(), vec![path.clone()]);
        let _ = std::fs::remove_dir_all(copies.root());
    }

    #[test]
    fn an_empty_copy_is_a_repository_and_names_are_not_reused() {
        let copies = WorkingCopies::new(temp("copies")).unwrap();
        let copy = copies.create_empty("w2").unwrap();
        assert!(copy.path().join(".git").exists());
        assert!(copies.create_empty("w2").is_err());
        assert_eq!(
            std::fs::read_to_string(copy.marker()).unwrap(),
            copy.token()
        );
    }

    #[test]
    fn a_starting_folder_must_hold_files_and_no_links() {
        let root = temp("start");
        let folder = root.join("start");
        std::fs::create_dir_all(folder.join("docs")).unwrap();
        let copies = WorkingCopies::new(root.join("copies")).unwrap();
        assert!(copies.create_from("empty", &folder).is_err());
        std::fs::write(folder.join("docs/notes.md"), "notes").unwrap();
        let copy = copies.create_from("app", &folder).unwrap();
        let copied = std::fs::read_to_string(copy.path().join("docs/notes.md")).unwrap();
        assert_eq!(copied, "notes");
        assert!(
            copy.snapshot_commit().is_some(),
            "committed, so git shows changes"
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/hostname", folder.join("link")).unwrap();
            assert!(copies.create_from("linked", &folder).is_err());
        }
    }
}
