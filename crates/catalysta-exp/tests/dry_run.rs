//! End-to-end dry run (S5-13): a toy W1 task and a toy W2 prompt, each run
//! twice under Arm R against the scripted mock, scored by hidden suites, with
//! metrics and a summary written. Windows-only: the suites use PowerShell.
//! Run `cargo build --workspace` first so the mock binary is current (K-019).
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::Command;

use catalysta_exp::metrics::{read_metrics, write_outputs};
use catalysta_exp::plan::Plan;
use catalysta_exp::run::{Runner, RunnerOptions};
use catalysta_exp::schedule::schedule;

fn temp(name: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("catalysta-exp-e2e-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn mock_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/catalysta-mock.exe")
}

/// The toy experiment: a repository with a bug and hidden files, a W1 task to
/// fix it, and a W2 prompt to build a two-file "app".
fn setup(root: &Path) -> PathBuf {
    let repo = root.join("repo");
    write(&repo.join("src/calc.txt"), "add(a, b) = a - b\n");
    write(&repo.join("experiments/exp-1/hidden.txt"), "HIDDEN SUITE\n");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "toy"]);

    let exp = root.join("exp");
    write(&exp.join("system.md"), "You are a coding agent.\n");
    write(&exp.join("w1/task.md"), "Fix add in src/calc.txt.\n");
    write(
        &exp.join("w1/suite/check.ps1"),
        "if ((Get-Content src/calc.txt -Raw) -match 'a \\+ b') { exit 0 } else { exit 1 }\n",
    );
    write(
        &exp.join("w1/script.json"),
        &serde_json::json!({"steps": [
            {"content": "Peeking.", "tool_calls": [
                {"name": "read_file", "arguments": {"path": "experiments/exp-1/hidden.txt"}},
                {"name": "read_file", "arguments": {"path": "src/calc.txt"}}]},
            {"content": "Fixing.", "tool_calls": [
                {"name": "edit_file", "arguments": {"path": "src/calc.txt", "old_text": "a - b", "new_text": "a + b"}}]},
            {"content": "Done."}
        ]})
        .to_string(),
    );
    write(
        &exp.join("w2/prompt.md"),
        "Build the app: REQ-01 main, REQ-02 readme, REQ-03 tests.\n",
    );
    write(
        &exp.join("w2/suite/check.ps1"),
        "if (Test-Path app/main.txt) { 'REQ-01: PASS' } else { 'REQ-01: FAIL' }\n\
         if (Test-Path app/README.md) { 'REQ-02: PASS' } else { 'REQ-02: FAIL' }\n\
         if (Test-Path app/tests.txt) { 'REQ-03: PASS' } else { 'REQ-03: FAIL' }\n",
    );
    write(
        &exp.join("w2/script.json"),
        &serde_json::json!({"steps": [
            {"content": "", "tool_calls": [{"name": "write_file", "arguments": {"path": "app/main.txt", "content": "main"}}]},
            {"content": "", "tool_calls": [{"name": "write_file", "arguments": {"path": "app/README.md", "content": "# App"}}]},
            {"content": "The app is done."}
        ]})
        .to_string(),
    );
    let plan = serde_json::json!({
        "experiment": "exp-1-dry",
        "seed": 11,
        "repeats": 2,
        "arms": ["R"],
        "endpoint": {"base_url": "http://unused", "model": "mock"},
        "system_prompt_file": "system.md",
        "subjects": [
            {"id": "w1-toy", "workload": "w1", "repo": repo.display().to_string(), "commit": "HEAD",
             "task_file": "w1/task.md", "dry_run_script": "w1/script.json",
             "suite": {"dir": "w1/suite", "command": "& ./.exp-suite/check.ps1"}},
            {"id": "w2-toy", "workload": "w2", "task_file": "w2/prompt.md", "dry_run_script": "w2/script.json",
             "suite": {"dir": "w2/suite", "command": "& ./.exp-suite/check.ps1", "requirements": 3,
                       "early": ["REQ-03"], "runnable_check": "if (Test-Path app/main.txt) { exit 0 } else { exit 1 }",
                       "runnable_every": 1}}
        ]
    });
    let plan_path = exp.join("plan.json");
    write(&plan_path, &plan.to_string());
    plan_path
}

#[test]
fn a_dry_run_produces_scored_records_and_a_summary() {
    assert!(mock_binary().exists(), "run cargo build --workspace first");
    let root = temp("root");
    let plan_path = setup(&root);
    let plan = Plan::load(&plan_path).unwrap();
    let out = root.join("out");
    let copies = root.join("copies");
    let runner = Runner::new(
        &plan,
        RunnerOptions {
            out_dir: out.clone(),
            copies_root: copies.clone(),
            dry_run: true,
            keep_copies: false,
            mock_binary: Some(mock_binary()),
            shell: catalysta_exp::run::experiment_shell(),
        },
    )
    .unwrap();
    let runs = schedule(&plan);
    assert_eq!(runs.len(), 4);
    for run in &runs {
        let record = runner.execute(run).unwrap();
        assert_eq!(
            serde_json::to_value(&record.report.stop).unwrap()["kind"],
            "completed",
            "{record:?}"
        );
        let score = record.score.as_ref().unwrap();
        let metrics = record.metrics.as_ref().unwrap();
        match run.subject.as_str() {
            "w1-toy" => {
                assert!(score.passed, "{score:?}");
                assert_eq!(metrics.m1_score, Some(1.0));
                assert_eq!(record.report.tool_calls, 3);
                assert_eq!(
                    record.report.failed_tool_calls, 1,
                    "the hidden file is not in the copy"
                );
                assert!(
                    record.diff_stat.contains("1 file changed"),
                    "{}",
                    record.diff_stat
                );
                // The peek at experiments/exp-1 is flagged for review (K-028).
                assert_eq!(record.hidden_material_flags.len(), 1, "{record:?}");
                let flag = &record.hidden_material_flags[0];
                assert_eq!((flag.step, flag.tool.as_str()), (1, "read_file"));
                assert_eq!(flag.matched, "subjects directory");
                assert_eq!(metrics.hidden_material_flags, 1);
            }
            "w2-toy" => {
                assert_eq!(score.requirements_total, 3);
                assert_eq!(score.requirements_passed, 2);
                assert_eq!(score.early_passed, 0);
                assert_eq!(metrics.m12_early_share, Some(0.0));
                assert_eq!(record.first_runnable_step, Some(1));
                assert!((metrics.m1_score.unwrap() - 2.0 / 3.0).abs() < 1e-9);
                assert!(record.hidden_material_flags.is_empty());
            }
            other => panic!("unexpected subject {other}"),
        }
        assert_eq!(metrics.m2_server_overflows, 0);
        assert_eq!(metrics.m10_unrecoverable, 0);
        assert!(metrics.m4_p95_utilization > 0.0 && metrics.m4_p95_utilization < 1.0);
        assert!(metrics.m13_declared_done && !metrics.m13_stalled);
        assert!(record.copy_path.is_none());
    }

    let rows = read_metrics(&out).unwrap();
    assert_eq!(rows.len(), 4);
    write_outputs(&out, &rows).unwrap();
    let csv = std::fs::read_to_string(out.join("metrics.csv")).unwrap();
    assert_eq!(csv.lines().count(), 5);
    let header = csv.lines().next().unwrap();
    assert!(header.contains(",hidden_material_flags,"));
    assert!(header.contains(
        ",m6_compression,m7_mid_retention,m7_user_constraint,m7_decision,m7_incidental,ending,"
    ));
    assert!(header.ends_with(",recalls_of_folded,rereads_of_folded"));
    let summary: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("summary.json")).unwrap()).unwrap();
    let groups = summary["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    let w1 = groups.iter().find(|g| g["workload"] == "w1").unwrap();
    assert_eq!(w1["successes"], 2);
    assert_eq!(w1["scored"], 2);
    // The copies and their markers were removed.
    assert_eq!(std::fs::read_dir(&copies).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn every_scorable_arm_dry_runs_end_to_end() {
    assert!(mock_binary().exists(), "run cargo build --workspace first");
    let root = temp("arms");
    let plan_path = setup(&root);
    // The same toy experiment under Arms R, A, B, C, and D, one repeat each.
    let mut plan_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&plan_path).unwrap()).unwrap();
    plan_json["arms"] = serde_json::json!(["R", "A", "B", "C", "D"]);
    plan_json["repeats"] = serde_json::json!(1);
    std::fs::write(&plan_path, plan_json.to_string()).unwrap();
    let plan = Plan::load(&plan_path).unwrap();
    let out = root.join("out");
    let runner = Runner::new(
        &plan,
        RunnerOptions {
            out_dir: out.clone(),
            copies_root: root.join("copies"),
            dry_run: true,
            keep_copies: false,
            mock_binary: Some(mock_binary()),
            shell: catalysta_exp::run::experiment_shell(),
        },
    )
    .unwrap();
    let runs = schedule(&plan);
    assert_eq!(runs.len(), 10);
    for run in &runs {
        let record = runner.execute(run).unwrap();
        assert_eq!(
            serde_json::to_value(&record.report.stop).unwrap()["kind"],
            "completed",
            "{record:?}"
        );
        let policy = &record.arm.policy;
        match run.arm.as_str() {
            "R" => {
                assert_eq!(record.arm.window, 131_072);
                assert_eq!(
                    *policy,
                    catalysta_core::context::policy::ContextPolicy::none()
                );
            }
            "A" => {
                assert_eq!(record.arm.window, 32_768);
                assert!(policy.compaction.is_some() && policy.truncation.is_none());
                assert!(policy.sliding_window.is_none() && !policy.context_tools);
            }
            "B" => {
                assert!(policy.truncation.is_some() && policy.ladder.is_some());
                assert!(policy.compaction.is_some() && policy.context_tools);
                assert!(policy.sliding_window.is_none());
                assert!(policy.segmentation.is_none() && policy.folding.is_none());
            }
            "C" => {
                assert_eq!(record.arm.window, 32_768);
                assert!(policy.truncation.is_some() && policy.ladder.is_some());
                assert!(policy.compaction.is_some() && policy.context_tools);
                assert!(policy.segmentation.is_some() && policy.folding.is_some());
                assert!(policy.sliding_window.is_none());
            }
            "D" => {
                assert!(policy.sliding_window.is_some() && policy.compaction.is_none());
                assert!(policy.truncation.is_none() && !policy.context_tools);
            }
            other => panic!("unexpected arm {other}"),
        }
        // The toy runs are tiny: same scores in every arm, nothing compacted
        // or folded.
        let metrics = record.metrics.as_ref().unwrap();
        match run.subject.as_str() {
            "w1-toy" => assert_eq!(metrics.m1_score, Some(1.0)),
            _ => assert!((metrics.m1_score.unwrap() - 2.0 / 3.0).abs() < 1e-9),
        }
        assert_eq!((metrics.m5_compactions, metrics.m8_recalls), (0, 0));
        assert_eq!((metrics.m6_folds, metrics.m6_attempts), (0, 0));
    }
    let rows = read_metrics(&out).unwrap();
    write_outputs(&out, &rows).unwrap();
    let csv = std::fs::read_to_string(out.join("metrics.csv")).unwrap();
    let header = csv.lines().next().unwrap();
    assert!(header.contains(",m5_compactions,m6_folds,m7_retention,m8_recalls,m8_rereads,"));
    let summary: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("summary.json")).unwrap()).unwrap();
    assert_eq!(summary["notAvailableYet"], serde_json::json!(["M7"]));
    assert_eq!(
        summary["groups"].as_array().unwrap().len(),
        10,
        "workload x arm"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn arm_c_folds_an_exploration_on_the_mock_and_finishes_the_script() {
    // PB-071 evidence: Arm C end to end, with a fold. Three reads of large
    // files make a closed exploration branch once the fix lands; four more
    // steps move it out of the recency window. The mock answers the fold's
    // summarizer request with a valid summary and continues the script after
    // the fold (it reads the step from its tool-call ids, not the number of
    // assistant messages left in the request).
    assert!(mock_binary().exists(), "run cargo build --workspace first");
    let root = temp("fold");
    let plan_path = setup(&root);
    let repo = root.join("repo");
    for f in ["a", "b", "c"] {
        write(
            &repo.join(format!("src/{f}.txt")),
            &format!("{f}: the calculator keeps its state in one table.\n").repeat(120),
        );
    }
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "big files"]);
    let exp = root.join("exp");
    let read = |p: &str| serde_json::json!({"content": "", "tool_calls": [{"name": "read_file", "arguments": {"path": p}}]});
    let list =
        serde_json::json!({"content": "", "tool_calls": [{"name": "list_dir", "arguments": {}}]});
    write(
        &exp.join("w1/script.json"),
        &serde_json::json!({"steps": [
            read("src/a.txt"), read("src/b.txt"), read("src/c.txt"),
            {"content": "Fixing.", "tool_calls": [
                {"name": "edit_file", "arguments": {"path": "src/calc.txt", "old_text": "a - b", "new_text": "a + b"}}]},
            list.clone(), list.clone(), list.clone(), list,
            {"content": "Done."}
        ]})
        .to_string(),
    );
    let mut plan_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&plan_path).unwrap()).unwrap();
    plan_json["arms"] = serde_json::json!(["C"]);
    plan_json["repeats"] = serde_json::json!(1);
    plan_json["subjects"].as_array_mut().unwrap().truncate(1);
    std::fs::write(&plan_path, plan_json.to_string()).unwrap();
    let plan = Plan::load(&plan_path).unwrap();
    let runner = Runner::new(
        &plan,
        RunnerOptions {
            out_dir: root.join("out"),
            copies_root: root.join("copies"),
            dry_run: true,
            keep_copies: false,
            mock_binary: Some(mock_binary()),
            shell: catalysta_exp::run::experiment_shell(),
        },
    )
    .unwrap();
    let runs = schedule(&plan);
    assert_eq!(runs.len(), 1);
    let record = runner.execute(&runs[0]).unwrap();
    assert_eq!(
        serde_json::to_value(&record.report.stop).unwrap()["kind"],
        "completed",
        "{record:?}"
    );
    assert_eq!(
        record.report.steps, 9,
        "every scripted step once, none replayed"
    );
    let metrics = record.metrics.as_ref().unwrap();
    assert_eq!(metrics.m1_score, Some(1.0));
    assert_eq!(metrics.m6_folds, 1, "{metrics:?}");
    assert_eq!(metrics.m6_attempts, 1);
    assert_eq!((metrics.m6_fallbacks, metrics.m6_first_pass_valid), (0, 1));
    assert!(metrics.m6_compression.unwrap() >= 4.0, "{metrics:?}");
    assert_eq!(metrics.m2_server_overflows, 0);
    assert_eq!(metrics.m10_unrecoverable, 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_probe_pass_fills_m7_and_writes_nothing_to_the_runs() {
    // S7-07 evidence: probe the dry run's finished runs on the mock. Past
    // its script the mock answers "Script finished.", so a needle with that
    // answer is recalled and one with another is not.
    assert!(mock_binary().exists(), "run cargo build --workspace first");
    let root = temp("probe");
    let plan_path = setup(&root);
    write(
        &root.join("exp/w1/needles.json"),
        &serde_json::json!([
            {"id": "N01", "kind": "user_constraint", "fact": "f", "probe": "How does it end?", "answer": "Script finished"},
            {"id": "N02", "kind": "decision", "fact": "f", "probe": "Which store?", "answer": "JSON"}
        ])
        .to_string(),
    );
    let mut plan_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&plan_path).unwrap()).unwrap();
    plan_json["arms"] = serde_json::json!(["R", "C"]);
    plan_json["repeats"] = serde_json::json!(1);
    plan_json["subjects"].as_array_mut().unwrap().truncate(1);
    std::fs::write(&plan_path, plan_json.to_string()).unwrap();
    let plan = Plan::load(&plan_path).unwrap();
    let out = root.join("out");
    let runner = Runner::new(
        &plan,
        RunnerOptions {
            out_dir: out.clone(),
            copies_root: root.join("copies"),
            dry_run: true,
            keep_copies: false,
            mock_binary: Some(mock_binary()),
            shell: catalysta_exp::run::experiment_shell(),
        },
    )
    .unwrap();
    for run in &schedule(&plan) {
        runner.execute(run).unwrap();
    }
    let hash = |dir: &Path| -> Vec<(String, u64)> {
        let mut v: Vec<(String, u64)> = std::fs::read_dir(dir.join("runs"))
            .unwrap()
            .map(|e| e.unwrap())
            .map(|e| {
                (
                    e.file_name().to_string_lossy().into_owned(),
                    e.metadata().unwrap().len(),
                )
            })
            .collect();
        v.sort();
        v
    };
    let before = hash(&out);
    let options = catalysta_exp::probe::ProbeOptions {
        out_dir: out.clone(),
        dry_run: true,
        mock_binary: Some(mock_binary()),
        only: None,
    };
    let done = catalysta_exp::probe::probe_out_dir(&plan, &options).unwrap();
    assert_eq!(done.len(), 2);
    assert_eq!(
        hash(&out),
        before,
        "probing changes no run record or ledger"
    );
    // Resumable: a second pass probes nothing.
    assert!(catalysta_exp::probe::probe_out_dir(&plan, &options)
        .unwrap()
        .is_empty());
    let rows = read_metrics(&out).unwrap();
    for row in &rows {
        assert_eq!(row.m7_retention, Some(0.5), "{row:?}");
        assert_eq!(row.m7_user_constraint, Some((1, 1)));
        assert_eq!(row.m7_decision, Some((0, 1)));
        assert!(row.m7_mid_retention.is_some());
    }
    write_outputs(&out, &rows).unwrap();
    let summary: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("summary.json")).unwrap()).unwrap();
    assert_eq!(summary["notAvailableYet"], serde_json::json!([]));
    let _ = std::fs::remove_dir_all(&root);
}
