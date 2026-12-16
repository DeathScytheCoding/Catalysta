//! Scoring a run against its hidden acceptance suite (spec §6.10 M1, M12).
//!
//! The suite directory is copied into the working copy as `.exp-suite/` only
//! after the run has ended, so the agent never sees it. The suite command runs
//! in the copy's root with the run's shell, through the same `run_command`
//! tool (Job Object, timeout). W1 passes when the command exits 0. W2 suites
//! print one line per requirement, `REQ-nn: PASS` or `REQ-nn: FAIL`; a
//! requirement with no line counts as failed.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use catalysta_core::request_queue::CancellationHandle;
use catalysta_core::tools::command::{RunCommand, Shell};
use catalysta_core::tools::{Tool, ToolContext};
use catalysta_core::workspace::Workspace;
use serde::{Deserialize, Serialize};

use crate::plan::{Plan, Subject, Suite, Workload};

/// Where the suite is copied in the working copy.
pub const SUITE_DIR: &str = ".exp-suite";

/// A suite's verdict.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    /// W1: the oracle passed (exit code 0).
    pub passed: bool,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    /// W2: declared requirements and how many passed.
    pub requirements_total: u32,
    pub requirements_passed: u32,
    /// W2: early requirements (M12) and how many passed.
    pub early_total: u32,
    pub early_passed: u32,
    /// Each reported requirement's result.
    pub requirements: BTreeMap<String, bool>,
    /// The end of the suite's output, for diagnosis.
    pub output_tail: String,
}

/// Parse `REQ-nn: PASS|FAIL` lines; the last line for an id wins.
pub fn parse_requirements(output: &str) -> BTreeMap<String, bool> {
    let mut results = BTreeMap::new();
    for line in output.lines() {
        let line = line.trim();
        let Some((id, verdict)) = line.split_once(':') else {
            continue;
        };
        let id = id.trim();
        if !id.starts_with("REQ-") || id.len() <= 4 {
            continue;
        }
        match verdict.trim() {
            "PASS" => {
                results.insert(id.to_string(), true);
            }
            "FAIL" => {
                results.insert(id.to_string(), false);
            }
            _ => {}
        }
    }
    results
}

fn run_shell(
    shell: &Shell,
    dir: &Path,
    command: &str,
    timeout_secs: u64,
) -> Result<(Option<i32>, bool, String)> {
    let workspace = Workspace::new(dir)?;
    let cancel = CancellationHandle::new();
    let ctx = ToolContext::new(&workspace, &cancel, Duration::from_secs(timeout_secs + 5));
    let tool = RunCommand {
        shell: shell.clone(),
    };
    let result = tool.execute(
        &serde_json::json!({ "command": command, "timeout_seconds": timeout_secs.max(1) }),
        &ctx,
    );
    let timed_out = result.error_kind == Some(catalysta_core::tools::ErrorKind::Timeout);
    let code = result
        .content
        .strip_prefix("exit code ")
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok());
    Ok((code, timed_out, result.content))
}

/// Whether `command` exits 0 in `dir` within `timeout_secs`.
pub fn command_succeeds(shell: &Shell, dir: &Path, command: &str, timeout_secs: u64) -> bool {
    matches!(
        run_shell(shell, dir, command, timeout_secs),
        Ok((Some(0), false, _))
    )
}

/// `git diff --shortstat` of everything in `dir` against `snapshot`, the
/// commit the run started from, so changes the agent committed itself are
/// counted too (K-032).
pub fn diff_stat(dir: &Path, snapshot: &str) -> Result<String> {
    let add = std::process::Command::new("git")
        .current_dir(dir)
        .args(["-c", "core.fsmonitor=false", "add", "-A"])
        .output()?;
    if !add.status.success() {
        anyhow::bail!("git add failed");
    }
    let stat = std::process::Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "core.fsmonitor=false",
            "diff",
            "--cached",
            "--shortstat",
            snapshot,
            "--",
        ])
        .output()?;
    Ok(String::from_utf8_lossy(&stat.stdout).trim().to_string())
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Run `suite` on the final working copy `copy`.
pub fn score(
    plan: &Plan,
    subject: &Subject,
    suite: &Suite,
    copy: &Path,
    shell: &Shell,
) -> Result<Score> {
    if let Some(dir) = &suite.dir {
        copy_dir(&plan.path(dir), &copy.join(SUITE_DIR))?;
    }
    let (exit_code, timed_out, output) =
        run_shell(shell, copy, &suite.command, suite.timeout_secs)?;
    let requirements = parse_requirements(&output);
    let tail: String = {
        let lines: Vec<&str> = output.lines().collect();
        lines[lines.len().saturating_sub(40)..].join("\n")
    };
    let mut score = Score {
        passed: exit_code == Some(0) && !timed_out,
        exit_code,
        timed_out,
        output_tail: tail,
        ..Score::default()
    };
    if subject.workload == Workload::W2 {
        score.requirements_total = suite.requirements.max(requirements.len() as u32);
        score.requirements_passed = requirements.values().filter(|p| **p).count() as u32;
        score.early_total = suite.early.len() as u32;
        score.early_passed = suite
            .early
            .iter()
            .filter(|id| requirements.get(id.as_str()) == Some(&true))
            .count() as u32;
    }
    score.requirements = requirements;
    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirement_lines_are_parsed_and_the_last_wins() {
        let out = "building...\nREQ-01: PASS\nREQ-02: FAIL\n  REQ-03 : PASS \nREQ-02: PASS\nREQ-: PASS\nnoise: PASS\nREQ-04: maybe\n";
        let r = parse_requirements(out);
        assert_eq!(r.len(), 3);
        assert!(r["REQ-01"]);
        assert!(r["REQ-02"]);
        assert!(r["REQ-03"]);
    }
}
