//! EXP-1 metrics (spec §6.10 M1–M13) and the summary.
//!
//! Each run gets a [`RunMetrics`] row. The summary groups rows by workload and
//! arm and reports W1 success with a Wilson 95% interval and W2's mean share
//! of requirements passed. M5 (compactions) and M8 (recalls and re-reads of
//! elided files) are measured since Sprint 6, M6 (folds) since Sprint 7;
//! M7 (retention probes) comes from the probe pass (`catalysta-exp probe`,
//! S7-07): [`read_metrics`] fills it from `probes/NAME.json` when present.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use catalysta_core::agent::{Ending, StopReason};
use serde::{Deserialize, Serialize};

use crate::plan::Workload;
use crate::run::RunRecord;

/// No file change or new passing requirement for this many steps is a stall (M13).
pub const STALL_STEPS: u32 = 30;

/// One run's metrics.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunMetrics {
    pub run_index: usize,
    pub subject: String,
    pub repeat: u32,
    pub arm: String,
    pub workload: Workload,
    pub stop: String,
    /// M1: W1 success (1 or 0) or W2 share of requirements passed (0–1).
    /// Absent when the subject has no suite.
    pub m1_score: Option<f64>,
    /// M2: over-limit requests the app sent (0 by construction: the guard
    /// never sends an estimate above the budget), server overflow errors, and
    /// silent-truncation warnings.
    pub m2_server_overflows: u32,
    pub m2_truncation_warnings: u32,
    /// M3: total tokens, prompt plus completion.
    pub m3_total_tokens: u64,
    /// M4: median and p95 utilization of the input budget.
    pub m4_median_utilization: f64,
    pub m4_p95_utilization: f64,
    /// M5: full compactions, those that used the fallback digest, and those
    /// whose first summary passed validation.
    #[serde(default)]
    pub m5_compactions: u32,
    #[serde(default)]
    pub m5_fallbacks: u32,
    #[serde(default)]
    pub m5_first_pass_valid: u32,
    /// Summaries slightly over their cap and trimmed (K-040), which do not
    /// count as valid on the first reply.
    #[serde(default)]
    pub m5_trimmed: u32,
    /// M6: folds committed, fold attempts, those that used the fallback
    /// digest, those whose every summary passed validation on the first
    /// reply (AC-EX-6), and the compression of committed folds (original
    /// tokens over summary tokens; `None` without folds).
    #[serde(default)]
    pub m6_folds: u32,
    #[serde(default)]
    pub m6_attempts: u32,
    #[serde(default)]
    pub m6_fallbacks: u32,
    #[serde(default)]
    pub m6_first_pass_valid: u32,
    /// Fold summaries trimmed, as `m5_trimmed`.
    #[serde(default)]
    pub m6_trimmed: u32,
    #[serde(default)]
    pub m6_compression: Option<f64>,
    /// M7: retention at the end of the run (correct probes over all probes;
    /// `AC-EX-4` uses these) and its counts by needle kind, plus the mid-run
    /// checkpoint's share (reported). `None` until the run is probed.
    #[serde(default)]
    pub m7_retention: Option<f64>,
    #[serde(default)]
    pub m7_mid_retention: Option<f64>,
    #[serde(default)]
    pub m7_user_constraint: Option<(u32, u32)>,
    #[serde(default)]
    pub m7_decision: Option<(u32, u32)>,
    #[serde(default)]
    pub m7_incidental: Option<(u32, u32)>,
    /// M8: `context_recall` calls and re-reads of files whose earlier read
    /// was elided.
    #[serde(default)]
    pub m8_recalls: u32,
    #[serde(default)]
    pub m8_rereads: u32,
    /// M9: steps, wall-clock seconds, malformed and failed tool-call rates.
    pub m9_steps: u32,
    pub m9_wall_clock_secs: f64,
    pub m9_malformed_rate: f64,
    pub m9_failed_rate: f64,
    /// M10: unrecoverable-information incidents (ledger items whose content no
    /// longer matches their hash).
    pub m10_unrecoverable: u32,
    /// M11: the first step at which the app built and started.
    pub m11_first_runnable_step: Option<u32>,
    /// M12: share of early requirements passed (W2).
    pub m12_early_share: Option<f64>,
    /// M13: declared done, hit a cap, longest stretch without a file change.
    pub m13_declared_done: bool,
    pub m13_hit_cap: bool,
    pub m13_longest_quiet_steps: u32,
    pub m13_stalled: bool,
    /// Tool calls that mentioned hidden material (K-028); not an EXP-1
    /// metric, but a run with any needs review before its score counts.
    #[serde(default)]
    pub hidden_material_flags: u32,
    /// `write_file` calls that appended, and those cut off at the output
    /// limit (K-042).
    #[serde(default)]
    pub append_writes: u32,
    #[serde(default)]
    pub cut_off_writes: u32,
    /// How the run ended: `verified`, `unverified`, `goal_unmet`,
    /// `out_of_resources` or `failed` (D-116). `None` in older records, as are
    /// the goal's state and the numbers below.
    #[serde(default)]
    pub ending: Option<Ending>,
    /// How the goal stood at the end; `None` also without a goal.
    #[serde(default)]
    pub goal: Option<String>,
    #[serde(default)]
    pub goal_reviews: u32,
    #[serde(default)]
    pub goal_refusals: u32,
    #[serde(default)]
    pub low_time_check: bool,
    /// The two parts of M3, and the goal check's share of each.
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
    #[serde(default)]
    pub review_prompt_tokens: u64,
    #[serde(default)]
    pub review_completion_tokens: u64,
    /// Seconds spent on the goal, and on compactions and folds.
    #[serde(default)]
    pub review_secs: f64,
    #[serde(default)]
    pub summary_secs: f64,
    /// M8's recalls and re-reads that went after folded content.
    #[serde(default)]
    pub recalls_of_folded: u32,
    #[serde(default)]
    pub rereads_of_folded: u32,
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (p * (sorted.len() - 1) as f64).round() as usize;
    sorted[rank.min(sorted.len() - 1)]
}

/// The longest run of steps with no file change, counting from the start and
/// to the end.
fn longest_quiet(changes: &[u32], steps: u32) -> u32 {
    let mut previous = 0;
    let mut longest = 0;
    for &step in changes.iter().chain(std::iter::once(&steps)) {
        longest = longest.max(step.saturating_sub(previous));
        previous = step;
    }
    longest
}

impl RunMetrics {
    pub fn from_record(record: &RunRecord) -> Self {
        let report = &record.report;
        let budget = f64::from(report.input_budget.unwrap_or(0).max(1));
        let mut utilization: Vec<f64> = record
            .step_estimates
            .iter()
            .map(|e| f64::from(*e) / budget)
            .collect();
        utilization.sort_by(|a, b| a.total_cmp(b));
        let calls = f64::from(report.tool_calls.max(1));
        let m1_score = record.score.as_ref().map(|s| match record.workload {
            Workload::W1 => f64::from(u8::from(s.passed)),
            Workload::W2 => {
                f64::from(s.requirements_passed) / f64::from(s.requirements_total.max(1))
            }
        });
        let m12_early_share = record
            .score
            .as_ref()
            .filter(|s| record.workload == Workload::W2 && s.early_total > 0)
            .map(|s| f64::from(s.early_passed) / f64::from(s.early_total));
        let quiet = longest_quiet(&record.file_change_steps, report.steps);
        Self {
            run_index: record.run.index,
            subject: record.run.subject.clone(),
            repeat: record.run.repeat,
            arm: record.run.arm.clone(),
            workload: record.workload,
            stop: serde_json::to_value(&report.stop)
                .ok()
                .and_then(|v| v.get("kind").and_then(|k| k.as_str()).map(str::to_string))
                .unwrap_or_default(),
            m1_score,
            m2_server_overflows: record.server_overflow_errors,
            m2_truncation_warnings: record.truncation_warnings,
            m3_total_tokens: report.total_tokens(),
            m4_median_utilization: percentile(&utilization, 0.5),
            m4_p95_utilization: percentile(&utilization, 0.95),
            m5_compactions: report.compactions,
            m5_fallbacks: report.compaction_fallbacks,
            m5_first_pass_valid: report.compaction_first_pass_valid,
            m5_trimmed: report.compactions_trimmed,
            m6_folds: report.folds,
            m6_attempts: report.fold_attempts,
            m6_fallbacks: report.fold_fallbacks,
            m6_first_pass_valid: report.fold_first_pass_valid,
            m6_trimmed: report.fold_summaries_trimmed,
            m6_compression: (report.fold_summary_tokens > 0)
                .then_some(report.fold_original_tokens as f64 / report.fold_summary_tokens as f64),
            m7_retention: None,
            m7_mid_retention: None,
            m7_user_constraint: None,
            m7_decision: None,
            m7_incidental: None,
            m8_recalls: report.recalls,
            m8_rereads: report.rereads_of_elided,
            m9_steps: report.steps,
            m9_wall_clock_secs: report.wall_clock.as_secs_f64(),
            m9_malformed_rate: f64::from(report.malformed_tool_calls) / calls,
            m9_failed_rate: f64::from(report.failed_tool_calls) / calls,
            m10_unrecoverable: record.ledger_integrity_failures,
            m11_first_runnable_step: record.first_runnable_step,
            m12_early_share,
            m13_declared_done: report.stop == StopReason::Completed,
            m13_hit_cap: matches!(report.stop, StopReason::LimitReached { .. }),
            m13_longest_quiet_steps: quiet,
            m13_stalled: quiet >= STALL_STEPS,
            hidden_material_flags: record.hidden_material_flags.len() as u32,
            append_writes: report.append_writes,
            cut_off_writes: report.cut_off_writes,
            ending: Some(report.ending()),
            goal: report.finish.goal.map(|goal| word(&goal)),
            goal_reviews: report.finish.goal_reviews,
            goal_refusals: report.finish.goal_refusals,
            low_time_check: report.finish.low_time_check,
            prompt_tokens: report.prompt_tokens,
            completion_tokens: report.completion_tokens,
            review_prompt_tokens: report.finish.review_prompt_tokens,
            review_completion_tokens: report.finish.review_completion_tokens,
            review_secs: report.finish.review_time.as_secs_f64(),
            summary_secs: report.summary_time.as_secs_f64(),
            recalls_of_folded: report.recalls_of_folded,
            rereads_of_folded: report.rereads_of_folded,
        }
    }
}

/// The word that a state is recorded as.
fn word<T: Serialize>(state: &T) -> String {
    serde_json::to_value(state)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// The Wilson score interval for `k` successes in `n` trials at 95%.
pub fn wilson(k: u32, n: u32) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let z = 1.959_964_f64;
    let n = f64::from(n);
    let p = f64::from(k) / n;
    let denom = 1.0 + z * z / n;
    let center = (p + z * z / (2.0 * n)) / denom;
    let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / denom;
    ((center - half).max(0.0), (center + half).min(1.0))
}

/// One summary row: a workload and arm.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GroupSummary {
    pub workload: Workload,
    pub arm: String,
    pub runs: u32,
    pub scored: u32,
    /// W1: successes and the Wilson 95% interval of the success rate.
    pub successes: u32,
    pub success_interval: (f64, f64),
    /// Mean M1 over scored runs.
    pub mean_score: Option<f64>,
    pub mean_total_tokens: f64,
    pub server_overflows: u32,
    pub truncation_warnings: u32,
    pub unrecoverable: u32,
}

/// Group rows by workload and arm.
pub fn summarize(rows: &[RunMetrics]) -> Vec<GroupSummary> {
    let mut groups: BTreeMap<(String, String), Vec<&RunMetrics>> = BTreeMap::new();
    for row in rows {
        let key = (format!("{:?}", row.workload), row.arm.clone());
        groups.entry(key).or_default().push(row);
    }
    groups
        .into_values()
        .map(|rows| {
            let scores: Vec<f64> = rows.iter().filter_map(|r| r.m1_score).collect();
            let successes = scores.iter().filter(|s| **s >= 1.0).count() as u32;
            GroupSummary {
                workload: rows[0].workload,
                arm: rows[0].arm.clone(),
                runs: rows.len() as u32,
                scored: scores.len() as u32,
                successes,
                success_interval: wilson(successes, scores.len() as u32),
                mean_score: (!scores.is_empty())
                    .then(|| scores.iter().sum::<f64>() / scores.len() as f64),
                mean_total_tokens: rows.iter().map(|r| r.m3_total_tokens as f64).sum::<f64>()
                    / rows.len() as f64,
                server_overflows: rows.iter().map(|r| r.m2_server_overflows).sum(),
                truncation_warnings: rows.iter().map(|r| r.m2_truncation_warnings).sum(),
                unrecoverable: rows.iter().map(|r| r.m10_unrecoverable).sum(),
            }
        })
        .collect()
}

fn opt<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

/// Write `metrics.csv` (one row per run) and `summary.json` into `out_dir`.
pub fn write_outputs(out_dir: &Path, rows: &[RunMetrics]) -> Result<()> {
    let mut csv = String::from(
        "run_index,subject,repeat,arm,workload,stop,m1_score,m2_server_overflows,\
         m2_truncation_warnings,m3_total_tokens,m4_median_utilization,m4_p95_utilization,\
         m5_compactions,m6_folds,m7_retention,m8_recalls,m8_rereads,m9_steps,m9_wall_clock_secs,\
         m9_malformed_rate,m9_failed_rate,m10_unrecoverable,m11_first_runnable_step,\
         m12_early_share,m13_declared_done,m13_hit_cap,m13_longest_quiet_steps,m13_stalled,\
         hidden_material_flags,append_writes,cut_off_writes,m5_fallbacks,m5_first_pass_valid,m5_trimmed,m6_attempts,m6_fallbacks,\
         m6_first_pass_valid,m6_trimmed,m6_compression,m7_mid_retention,m7_user_constraint,m7_decision,\
         m7_incidental,ending,goal,goal_reviews,goal_refusals,low_time_check,prompt_tokens,\
         completion_tokens,review_prompt_tokens,review_completion_tokens,review_secs,summary_secs,\
         recalls_of_folded,rereads_of_folded\n",
    );
    for r in rows {
        csv.push_str(&format!(
            "{},{},{},{},{:?},{},{},{},{},{},{:.4},{:.4},{},{},{},{},{},{},{:.1},{:.4},{:.4},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.1},{:.1},{},{}\n",
            r.run_index,
            r.subject,
            r.repeat,
            r.arm,
            r.workload,
            r.stop,
            opt(r.m1_score),
            r.m2_server_overflows,
            r.m2_truncation_warnings,
            r.m3_total_tokens,
            r.m4_median_utilization,
            r.m4_p95_utilization,
            r.m5_compactions,
            r.m6_folds,
            opt(r.m7_retention.map(|v| format!("{v:.4}"))),
            r.m8_recalls,
            r.m8_rereads,
            r.m9_steps,
            r.m9_wall_clock_secs,
            r.m9_malformed_rate,
            r.m9_failed_rate,
            r.m10_unrecoverable,
            opt(r.m11_first_runnable_step),
            opt(r.m12_early_share),
            r.m13_declared_done,
            r.m13_hit_cap,
            r.m13_longest_quiet_steps,
            r.m13_stalled,
            r.hidden_material_flags,
            r.append_writes,
            r.cut_off_writes,
            r.m5_fallbacks,
            r.m5_first_pass_valid,
            r.m5_trimmed,
            r.m6_attempts,
            r.m6_fallbacks,
            r.m6_first_pass_valid,
            r.m6_trimmed,
            opt(r.m6_compression.map(|c| format!("{c:.2}"))),
            opt(r.m7_mid_retention.map(|v| format!("{v:.4}"))),
            opt(r.m7_user_constraint.map(|(a, b)| format!("{a}/{b}"))),
            opt(r.m7_decision.map(|(a, b)| format!("{a}/{b}"))),
            opt(r.m7_incidental.map(|(a, b)| format!("{a}/{b}"))),
            opt(r.ending.map(|ending| word(&ending))),
            opt(r.goal.clone()),
            r.goal_reviews,
            r.goal_refusals,
            r.low_time_check,
            r.prompt_tokens,
            r.completion_tokens,
            r.review_prompt_tokens,
            r.review_completion_tokens,
            r.review_secs,
            r.summary_secs,
            r.recalls_of_folded,
            r.rereads_of_folded,
        ));
    }
    std::fs::write(out_dir.join("metrics.csv"), csv).context("writing metrics.csv")?;
    let summary = serde_json::json!({
        "groups": summarize(rows),
        "notAvailableYet": if rows.iter().any(|r| r.m7_retention.is_some()) {
            serde_json::json!([])
        } else {
            serde_json::json!(["M7"])
        },
        "note": "M7 comes from the retention probe pass (catalysta-exp probe). Report failed and aborted runs; intervals are Wilson 95%."
    });
    std::fs::write(
        out_dir.join("summary.json"),
        serde_json::to_string_pretty(&summary)?,
    )
    .context("writing summary.json")
}

/// Fill M7 from a run's probe record.
pub fn apply_probe(row: &mut RunMetrics, probe: &crate::probe::ProbeRecord) {
    let share = |c: &crate::probe::Checkpoint| {
        let (right, total) = c.tally(&probe.needles, None);
        f64::from(right) / f64::from(total.max(1))
    };
    if let Some(end) = probe.checkpoint("end") {
        row.m7_retention = Some(share(end));
        row.m7_user_constraint = Some(end.tally(&probe.needles, Some("user_constraint")));
        row.m7_decision = Some(end.tally(&probe.needles, Some("decision")));
        row.m7_incidental = Some(end.tally(&probe.needles, Some("incidental")));
    }
    row.m7_mid_retention = probe.checkpoint("mid").map(share);
}

/// Read every run's metrics back from `out_dir/runs/*.json`, with M7 from
/// `out_dir/probes/*.json` where a run was probed.
pub fn read_metrics(out_dir: &Path) -> Result<Vec<RunMetrics>> {
    let mut rows = Vec::new();
    for entry in std::fs::read_dir(out_dir.join("runs"))? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)
            .with_context(|| format!("parsing {}", path.display()))?;
        if let Some(metrics) = value.get("metrics") {
            let mut row: RunMetrics = serde_json::from_value(metrics.clone())?;
            let probe_path = out_dir
                .join("probes")
                .join(path.file_name().expect("a file"));
            if probe_path.exists() {
                let probe: crate::probe::ProbeRecord =
                    serde_json::from_str(&std::fs::read_to_string(&probe_path)?)
                        .with_context(|| format!("parsing {}", probe_path.display()))?;
                apply_probe(&mut row, &probe);
            }
            rows.push(row);
        }
    }
    rows.sort_by_key(|r: &RunMetrics| r.run_index);
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wilson_intervals_match_known_values() {
        let (lo, hi) = wilson(5, 10);
        assert!(
            (lo - 0.2366).abs() < 1e-3 && (hi - 0.7634).abs() < 1e-3,
            "{lo} {hi}"
        );
        let (lo, hi) = wilson(0, 10);
        assert_eq!(lo, 0.0);
        assert!((hi - 0.2775).abs() < 1e-3);
        assert_eq!(wilson(0, 0), (0.0, 1.0));
    }

    #[test]
    fn quiet_stretches_count_from_the_start_and_to_the_end() {
        assert_eq!(longest_quiet(&[], 12), 12);
        assert_eq!(longest_quiet(&[3, 5, 40], 45), 35);
        assert_eq!(longest_quiet(&[2, 4], 4), 2);
    }

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let v: Vec<f64> = (0..=100).map(f64::from).collect();
        assert_eq!(percentile(&v, 0.5), 50.0);
        assert_eq!(percentile(&v, 0.95), 95.0);
        assert_eq!(percentile(&[], 0.5), 0.0);
    }

    /// A record from before D-116 still loads, and every row has a value for
    /// each column.
    #[test]
    fn old_records_load_and_rows_match_the_header() {
        let old = serde_json::json!({
            "runIndex": 0, "subject": "a", "repeat": 0, "arm": "B", "workload": "w2",
            "stop": "completed", "m1Score": 0.5, "m2ServerOverflows": 0,
            "m2TruncationWarnings": 0, "m3TotalTokens": 10, "m4MedianUtilization": 0.5,
            "m4P95Utilization": 0.9, "m9Steps": 3, "m9WallClockSecs": 1.0,
            "m9MalformedRate": 0.0, "m9FailedRate": 0.0, "m10Unrecoverable": 0,
            "m11FirstRunnableStep": null, "m12EarlyShare": null, "m13DeclaredDone": true,
            "m13HitCap": false, "m13LongestQuietSteps": 1, "m13Stalled": false
        });
        let row: RunMetrics = serde_json::from_value(old).unwrap();
        assert_eq!(row.ending, None);
        let mut new = row.clone();
        new.ending = Some(Ending::GoalUnmet);
        new.goal = Some("unmet".into());
        let dir = std::env::temp_dir().join(catalysta_core::context::new_id("metrics"));
        std::fs::create_dir_all(&dir).unwrap();
        write_outputs(&dir, &[row, new]).unwrap();
        let csv = std::fs::read_to_string(dir.join("metrics.csv")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let columns: Vec<usize> = csv.lines().map(|l| l.split(',').count()).collect();
        assert_eq!(columns.len(), 3);
        assert!(columns.iter().all(|n| *n == columns[0]), "{columns:?}");
        assert!(csv.lines().nth(2).unwrap().contains(",goal_unmet,unmet,"));
    }
}
