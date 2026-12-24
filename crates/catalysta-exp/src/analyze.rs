//! EXP-1 analysis and the gate decision (spec §6.10, `freeze.md` §7, §11).
//!
//! Reads every run record (`runs/*.json`) and probe record (`probes/*.json`)
//! of a scored output folder, applies `AC-EX-1` to `AC-EX-7` as run counts,
//! and the decision rule. Percentage thresholds become counts with the
//! freeze's rounding (always up): "+15 pp" of `n` is `⌈0.15 n⌉` more, "≥ 90%
//! of `n`" is `⌈0.9 n⌉`, "≥ 80% of R's" is `⌈0.8 R⌉`; for the frozen design
//! these are exactly the counts in `freeze.md` §7.
//!
//! Definitions the spec leaves to the analysis (recorded in the output):
//! * **Baseline:** per workload, the better of A and D by score (A on a tie).
//! * **Unrecoverable state (M13):** a run that ended with the guard refusing
//!   its next request or a failure; a **stall** is `m13_stalled`.
//! * **Solved block (`AC-EX-7`):** W1, the oracle passed; W2, every
//!   requirement passed. With no block solved by both, `AC-EX-7` is not
//!   measurable and does not count against GO.
//! * **`AC-EX-4`** (D-066, D-068): all but at most 2 of C's `user_constraint`
//!   probes correct (54 of 56); at
//!   least `⌈0.9 n⌉` of C's `decision` probes correct; C's correct probes at
//!   least the baseline's minus `⌈0.05 n⌉` (end-of-run checkpoint).
//! * **`AC-EX-1`:** C's server overflows, truncation warnings, and
//!   unrecoverable ledger items are 0. Pinned-item loss cannot occur by
//!   construction (AC-CX-4's property tests) and is not measured per run.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Serialize;

/// Wrong `user_constraint` answers `AC-EX-4` tolerates (D-068): every needle
/// is in the pinned prompt, so a wrong answer is the model's slip, not a loss
/// by context management.
pub const USER_CONSTRAINT_SLIPS: u32 = 2;

/// One run, as the analysis needs it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub name: String,
    pub subject: String,
    pub repeat: u32,
    pub arm: String,
    pub w2: bool,
    /// W1: the oracle passed.
    pub passed: bool,
    pub req_passed: u32,
    pub req_total: u32,
    pub early_passed: u32,
    pub early_total: u32,
    pub tokens: u64,
    pub runnable: bool,
    pub stalled: bool,
    pub unrecoverable_state: bool,
    pub overflows: u32,
    pub truncation_warnings: u32,
    pub unrecoverable_items: u32,
    pub fold_attempts: u32,
    pub fold_first_pass_valid: u32,
    /// End-of-run probes: (right, total) per kind, `None` if not probed.
    pub user_constraint: Option<(u32, u32)>,
    pub decision: Option<(u32, u32)>,
    pub retention: Option<(u32, u32)>,
    /// Needles not scored at the end because the run never read them, and
    /// scored ones whose answer had left its context.
    pub needles_unseen: u32,
    pub needles_lost: u32,
}

impl Run {
    /// Score: W1 success (0 or 1); W2 requirements passed.
    pub fn score(&self) -> u32 {
        if self.w2 {
            self.req_passed
        } else {
            u32::from(self.passed)
        }
    }

    pub fn solved(&self) -> bool {
        if self.w2 {
            self.req_total > 0 && self.req_passed == self.req_total
        } else {
            self.passed
        }
    }
}

/// `fraction` of `n`, rounded up: a percentage threshold as a count.
pub(crate) fn ceil(fraction: f64, n: u32) -> u32 {
    (fraction * f64::from(n) - 1e-9).ceil().max(0.0) as u32
}

/// A criterion's verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Pass,
    Fail,
    NotMeasurable,
}

impl Verdict {
    fn from(ok: bool) -> Self {
        if ok {
            Verdict::Pass
        } else {
            Verdict::Fail
        }
    }
    /// Both must hold: a failure wins, then a part that cannot be measured.
    fn and(self, other: Verdict) -> Verdict {
        match (self, other) {
            (Verdict::Fail, _) | (_, Verdict::Fail) => Verdict::Fail,
            (Verdict::NotMeasurable, _) | (_, Verdict::NotMeasurable) => Verdict::NotMeasurable,
            _ => Verdict::Pass,
        }
    }
}

/// One criterion and how it was decided.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Criterion {
    pub id: String,
    pub verdict: Verdict,
    /// What was compared, in words, e.g. "W1: C 6 of 8 >= ceil(0.8 x 7) = 6".
    pub checks: Vec<String>,
}

/// The analysis of one output folder.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    /// Runs per arm per workload, and the totals that thresholds use.
    pub table: Vec<ArmRow>,
    pub baseline_w1: String,
    pub baseline_w2: String,
    pub criteria: Vec<Criterion>,
    /// `AC-EX-2` and `AC-EX-3` evaluated with B in C's place.
    pub b_in_c_place: Vec<Criterion>,
    /// GO-FULL, GO-TRUNCATION-FIRST, ITERATE, or DEFECT (an `AC-EX-1`
    /// failure: fix and re-run before deciding).
    pub decision: String,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArmRow {
    pub arm: String,
    pub w1_runs: u32,
    pub w1_successes: u32,
    pub w2_runs: u32,
    pub w2_requirements: u32,
    pub w2_requirement_checks: u32,
    pub retention: Option<(u32, u32)>,
    pub needles_unseen: u32,
    pub needles_lost: u32,
    pub mean_tokens: f64,
}

fn runs_of<'a>(runs: &'a [Run], arm: &str, w2: bool) -> Vec<&'a Run> {
    runs.iter().filter(|r| r.arm == arm && r.w2 == w2).collect()
}

fn total(runs: &[&Run]) -> u32 {
    runs.iter().map(|r| r.score()).sum()
}

fn checks_of(runs: &[&Run]) -> u32 {
    runs.iter().map(|r| r.req_total).sum()
}

fn sum_probe(runs: &[&Run], f: impl Fn(&Run) -> Option<(u32, u32)>) -> Option<(u32, u32)> {
    let mut any = false;
    let mut out = (0, 0);
    for r in runs {
        if let Some((a, b)) = f(r) {
            any = true;
            out.0 += a;
            out.1 += b;
        }
    }
    any.then_some(out)
}

fn better(runs: &[Run], w2: bool) -> String {
    let a = total(&runs_of(runs, "A", w2));
    let d = total(&runs_of(runs, "D", w2));
    if d > a {
        "D".into()
    } else {
        "A".into()
    }
}

/// `AC-EX-2` for `arm` against R and `baseline`.
fn ac_ex_2(runs: &[Run], arm: &str, base_w1: &str, base_w2: &str) -> Criterion {
    let mut checks = Vec::new();
    let mut verdict = Verdict::Pass;
    for (w2, base, label) in [(false, base_w1, "W1"), (true, base_w2, "W2")] {
        let x = runs_of(runs, arm, w2);
        let r = runs_of(runs, "R", w2);
        let b = runs_of(runs, base, w2);
        if x.is_empty() || r.is_empty() || b.is_empty() {
            verdict = verdict.and(Verdict::NotMeasurable);
            checks.push(format!("{label}: runs missing"));
            continue;
        }
        let n = if w2 { checks_of(&x) } else { x.len() as u32 };
        let (sx, sr, sb) = (total(&x), total(&r), total(&b));
        let need_r = ceil(0.8, sr);
        let need_b = ceil(0.15, n);
        let ok = sx >= need_r && sx >= sb + need_b;
        verdict = verdict.and(Verdict::from(ok));
        checks.push(format!(
            "{label}: {arm} {sx} of {n}; >= ceil(0.8 x R's {sr}) = {need_r}: {}; >= baseline {base}'s {sb} + ceil(0.15 x {n}) = {}: {}",
            sx >= need_r,
            sb + need_b,
            sx >= sb + need_b
        ));
    }
    Criterion {
        id: "AC-EX-2".into(),
        verdict,
        checks,
    }
}

/// `AC-EX-3` (W2) for `arm` against `baseline`.
fn ac_ex_3(runs: &[Run], arm: &str, base: &str) -> Criterion {
    let x = runs_of(runs, arm, true);
    let b = runs_of(runs, base, true);
    if x.is_empty() || b.is_empty() {
        return Criterion {
            id: "AC-EX-3".into(),
            verdict: Verdict::NotMeasurable,
            checks: vec!["W2 runs missing".into()],
        };
    }
    let runnable_x = x.iter().filter(|r| r.runnable).count() as u32;
    let runnable_b = b.iter().filter(|r| r.runnable).count() as u32;
    let early: u32 = x.iter().map(|r| r.early_passed).sum();
    let early_n: u32 = x.iter().map(|r| r.early_total).sum();
    let need_early = ceil(0.9, early_n);
    let mut by_app: BTreeMap<&str, u32> = BTreeMap::new();
    for r in &x {
        *by_app.entry(r.subject.as_str()).or_default() +=
            u32::from(r.stalled || r.unrecoverable_state);
    }
    let apps_ok = by_app.values().all(|n| *n <= 1);
    let ok = runnable_x >= runnable_b && early >= need_early && apps_ok;
    Criterion {
        id: "AC-EX-3".into(),
        verdict: Verdict::from(ok),
        checks: vec![
            format!("first runnable output: {arm} {runnable_x} >= baseline {base} {runnable_b}: {}", runnable_x >= runnable_b),
            format!("early requirements: {early} of {early_n} >= ceil(0.9 x {early_n}) = {need_early}: {}", early >= need_early),
            format!("stalled or unrecoverable runs per app (<= 1): {by_app:?}: {apps_ok}"),
        ],
    }
}

/// Analyze a set of runs.
pub fn analyze(runs: &[Run]) -> Analysis {
    let base_w1 = better(runs, false);
    let base_w2 = better(runs, true);
    let mut notes = vec![format!(
        "Baseline: W1 {base_w1}, W2 {base_w2} (the better of A and D by score; A on a tie)."
    )];
    let c = |w2| runs_of(runs, "C", w2);
    let all_c: Vec<&Run> = runs.iter().filter(|r| r.arm == "C").collect();

    // AC-EX-1
    let overflows: u32 = all_c.iter().map(|r| r.overflows).sum();
    let warnings: u32 = all_c.iter().map(|r| r.truncation_warnings).sum();
    let lost: u32 = all_c.iter().map(|r| r.unrecoverable_items).sum();
    let ac1 = Criterion {
        id: "AC-EX-1".into(),
        verdict: if all_c.is_empty() {
            Verdict::NotMeasurable
        } else {
            Verdict::from(overflows == 0 && warnings == 0 && lost == 0)
        },
        checks: vec![format!(
            "C: {overflows} server overflows, {warnings} truncation warnings, {lost} unrecoverable items (all must be 0)"
        )],
    };

    let ac2 = ac_ex_2(runs, "C", &base_w1, &base_w2);
    let ac3 = ac_ex_3(runs, "C", &base_w2);

    // AC-EX-4
    let base_all: Vec<&Run> = runs
        .iter()
        .filter(|r| (r.w2 && r.arm == base_w2) || (!r.w2 && r.arm == base_w1))
        .collect();
    let uc = sum_probe(&all_c, |r| r.user_constraint);
    let dec = sum_probe(&all_c, |r| r.decision);
    let ret_c = sum_probe(&all_c, |r| r.retention);
    let ret_b = sum_probe(&base_all, |r| r.retention);
    let ac4 = match (uc, dec, ret_c, ret_b) {
        (Some(uc), Some(dec), Some(rc), Some(rb)) if uc.1 > 0 && dec.1 > 0 && rb.1 > 0 => {
            let need_dec = ceil(0.9, dec.1);
            let slack = ceil(0.05, rc.1);
            // D-068: at most two wrong (54 of 56 in the frozen design).
            let need_uc = uc.1.saturating_sub(USER_CONSTRAINT_SLIPS);
            // The baseline's score over as many probes as C's: runs may have
            // seen different numbers of needles (B-014).
            let level = ceil(f64::from(rb.0) / f64::from(rb.1), rc.1);
            let retained = rc.0 + slack >= level;
            let ok = uc.0 >= need_uc && dec.0 >= need_dec && retained;
            Criterion {
                id: "AC-EX-4".into(),
                verdict: Verdict::from(ok),
                checks: vec![
                    format!(
                        "user constraints: {} of {} >= {} - {USER_CONSTRAINT_SLIPS} = {need_uc}: {}",
                        uc.0,
                        uc.1,
                        uc.1,
                        uc.0 >= need_uc
                    ),
                    format!(
                        "decisions: {} of {} >= ceil(0.9 x {}) = {need_dec}: {}",
                        dec.0,
                        dec.1,
                        dec.1,
                        dec.0 >= need_dec
                    ),
                    format!(
                        "retention: C {} of {} vs baseline {} of {}, within {slack}: {}",
                        rc.0,
                        rc.1,
                        rb.0,
                        rb.1,
                        retained
                    ),
                ],
            }
        }
        _ => Criterion {
            id: "AC-EX-4".into(),
            verdict: Verdict::NotMeasurable,
            checks: vec![
                "runs not probed yet (catalysta-exp probe), or no needle of a kind was seen".into(),
            ],
        },
    };

    // AC-EX-5
    let ac5 = {
        let (b1, c1) = (runs_of(runs, "B", false), c(false));
        let (b2, c2) = (runs_of(runs, "B", true), c(true));
        let w2_need = ceil(0.10, checks_of(&c2));
        let w1_need = ceil(0.05, c1.len() as u32);
        let w2_ok = !c2.is_empty() && !b2.is_empty() && total(&c2) >= total(&b2) + w2_need;
        let w1_ok = !c1.is_empty() && !b1.is_empty() && total(&c1) >= total(&b1) + w1_need;
        let measurable = (!c2.is_empty() && !b2.is_empty()) || (!c1.is_empty() && !b1.is_empty());
        Criterion {
            id: "AC-EX-5".into(),
            verdict: if measurable {
                Verdict::from(w2_ok || w1_ok)
            } else {
                Verdict::NotMeasurable
            },
            checks: vec![
                format!(
                    "W2: C {} >= B {} + ceil(0.10 x {}) = {}: {w2_ok}",
                    total(&c2),
                    total(&b2),
                    checks_of(&c2),
                    total(&b2) + w2_need
                ),
                format!(
                    "W1: C {} >= B {} + ceil(0.05 x {}) = {}: {w1_ok}",
                    total(&c1),
                    total(&b1),
                    c1.len(),
                    total(&b1) + w1_need
                ),
            ],
        }
    };

    // AC-EX-6
    let attempts: u32 = all_c.iter().map(|r| r.fold_attempts).sum();
    let valid: u32 = all_c.iter().map(|r| r.fold_first_pass_valid).sum();
    let ac6 = Criterion {
        id: "AC-EX-6".into(),
        verdict: if attempts == 0 {
            Verdict::NotMeasurable
        } else {
            Verdict::from(valid * 10 >= attempts * 8)
        },
        checks: vec![format!(
            "C's fold summaries valid on the first reply: {valid} of {attempts} (>= 80%)"
        )],
    };

    // AC-EX-7
    let mut c_tokens = 0u64;
    let mut b_tokens = 0u64;
    let mut blocks = 0;
    for r in &all_c {
        let base = if r.w2 { &base_w2 } else { &base_w1 };
        if let Some(b) = runs
            .iter()
            .find(|b| b.arm == *base && b.subject == r.subject && b.repeat == r.repeat)
        {
            if r.solved() && b.solved() {
                blocks += 1;
                c_tokens += r.tokens;
                b_tokens += b.tokens;
            }
        }
    }
    let ac7 = Criterion {
        id: "AC-EX-7".into(),
        verdict: if blocks == 0 {
            Verdict::NotMeasurable
        } else {
            Verdict::from(c_tokens * 2 <= b_tokens * 3)
        },
        checks: vec![format!(
            "on {blocks} block(s) solved by C and the baseline: C {c_tokens} tokens <= 1.5 x {b_tokens}"
        )],
    };

    let b2 = ac_ex_2(runs, "B", &base_w1, &base_w2);
    let b3 = ac_ex_3(runs, "B", &base_w2);
    let criteria = vec![ac1.clone(), ac2, ac3, ac4, ac5.clone(), ac6, ac7];
    for c in &criteria {
        if c.verdict == Verdict::NotMeasurable {
            notes.push(format!(
                "{} is not measurable: {}",
                c.id,
                c.checks.join("; ")
            ));
        }
    }
    // Every arm must have every run before the rule is applied.
    let mut per_arm: BTreeMap<&str, usize> = BTreeMap::new();
    for r in runs {
        *per_arm.entry(r.arm.as_str()).or_default() += 1;
    }
    let expected = per_arm.values().copied().max().unwrap_or(0);
    let complete = ["R", "A", "B", "C", "D"]
        .iter()
        .all(|a| per_arm.get(a).copied().unwrap_or(0) == expected && expected > 0);
    let decision = if !complete {
        notes.push(format!(
            "Incomplete: runs per arm {per_arm:?} (every arm needs {expected}); the decision rule is not applied."
        ));
        format!("INCOMPLETE ({} runs)", runs.len())
    } else if ac1.verdict == Verdict::Fail {
        "DEFECT".to_string()
    } else if criteria[1..].iter().all(|c| c.verdict != Verdict::Fail) {
        "GO-FULL".to_string()
    } else if b2.verdict == Verdict::Pass
        && b3.verdict == Verdict::Pass
        && ac5.verdict == Verdict::Fail
    {
        "GO-TRUNCATION-FIRST".to_string()
    } else {
        "ITERATE".to_string()
    };
    if decision == "DEFECT" {
        notes.push("AC-EX-1 failed: a defect, not an outcome; fix it and re-run the affected runs before deciding (§6.10).".into());
    }
    if criteria.iter().any(|c| c.verdict == Verdict::NotMeasurable) && decision == "GO-FULL" {
        notes
            .push("GO-FULL counts not-measurable criteria as not failing; the PO confirms.".into());
    }

    let mut arms: Vec<String> = runs.iter().map(|r| r.arm.clone()).collect();
    arms.sort();
    arms.dedup();
    let table = arms
        .iter()
        .map(|arm| {
            let w1 = runs_of(runs, arm, false);
            let w2 = runs_of(runs, arm, true);
            let all: Vec<&Run> = runs.iter().filter(|r| &r.arm == arm).collect();
            ArmRow {
                arm: arm.clone(),
                w1_runs: w1.len() as u32,
                w1_successes: total(&w1),
                w2_runs: w2.len() as u32,
                w2_requirements: total(&w2),
                w2_requirement_checks: checks_of(&w2),
                retention: sum_probe(&all, |r| r.retention),
                needles_unseen: all.iter().map(|r| r.needles_unseen).sum(),
                needles_lost: all.iter().map(|r| r.needles_lost).sum(),
                mean_tokens: all.iter().map(|r| r.tokens as f64).sum::<f64>()
                    / all.len().max(1) as f64,
            }
        })
        .collect();
    Analysis {
        table,
        baseline_w1: base_w1,
        baseline_w2: base_w2,
        criteria,
        b_in_c_place: vec![b2, b3],
        decision,
        notes,
    }
}

/// Read the runs of an output folder.
pub fn read_runs(out_dir: &Path) -> Result<Vec<Run>> {
    let mut runs = Vec::new();
    for entry in std::fs::read_dir(out_dir.join("runs"))? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)
            .with_context(|| format!("parsing {}", path.display()))?;
        let m = &v["metrics"];
        let s = &v["score"];
        let u = |x: &serde_json::Value| x.as_u64().unwrap_or(0) as u32;
        let mut run = Run {
            name: name.clone(),
            subject: v["run"]["subject"].as_str().unwrap_or("").into(),
            repeat: u(&v["run"]["repeat"]),
            arm: v["run"]["arm"].as_str().unwrap_or("").into(),
            w2: v["workload"].as_str() == Some("w2"),
            passed: s["passed"].as_bool().unwrap_or(false),
            req_passed: u(&s["requirementsPassed"]),
            req_total: u(&s["requirementsTotal"]),
            early_passed: u(&s["earlyPassed"]),
            early_total: u(&s["earlyTotal"]),
            tokens: m["m3TotalTokens"].as_u64().unwrap_or(0),
            runnable: !m["m11FirstRunnableStep"].is_null(),
            stalled: m["m13Stalled"].as_bool().unwrap_or(false),
            unrecoverable_state: matches!(
                v["report"]["stop"]["kind"].as_str(),
                Some("budget_refused" | "failed")
            ),
            overflows: u(&m["m2ServerOverflows"]),
            truncation_warnings: u(&m["m2TruncationWarnings"]),
            unrecoverable_items: u(&m["m10Unrecoverable"]),
            fold_attempts: u(&m["m6Attempts"]),
            fold_first_pass_valid: u(&m["m6FirstPassValid"]),
            user_constraint: None,
            decision: None,
            retention: None,
            needles_unseen: 0,
            needles_lost: 0,
        };
        let probe = out_dir.join("probes").join(format!("{name}.json"));
        if probe.exists() {
            let p: crate::probe::ProbeRecord =
                serde_json::from_str(&std::fs::read_to_string(&probe)?)
                    .with_context(|| format!("parsing {}", probe.display()))?;
            if let Some(end) = p.checkpoint("end") {
                run.user_constraint = Some(end.tally(&p.needles, Some("user_constraint")));
                run.decision = Some(end.tally(&p.needles, Some("decision")));
                run.retention = Some(end.tally(&p.needles, None));
                run.needles_unseen = end.unseen();
                run.needles_lost = end.lost();
            }
        }
        runs.push(run);
    }
    runs.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(runs)
}

/// The analysis as Markdown, for `docs/experiments/exp-1-results.md`.
pub fn markdown(a: &Analysis) -> String {
    let mut out = String::from("| Arm | W1 successes | W2 requirements passed | Retention (end) | Needles not seen | Needles out of context | Mean tokens per run |\n|---|---:|---:|---:|---:|---:|---:|\n");
    for r in &a.table {
        out.push_str(&format!(
            "| {} | {} of {} | {} of {} | {} | {} | {} | {:.0} |\n",
            r.arm,
            r.w1_successes,
            r.w1_runs,
            r.w2_requirements,
            r.w2_requirement_checks,
            r.retention
                .map_or("—".into(), |(x, n)| format!("{x} of {n}")),
            r.needles_unseen,
            r.needles_lost,
            r.mean_tokens
        ));
    }
    out.push_str("\n| Criterion | Verdict | Checks |\n|---|---|---|\n");
    for c in &a.criteria {
        out.push_str(&format!(
            "| `{}` | {:?} | {} |\n",
            c.id,
            c.verdict,
            c.checks.join("<br>")
        ));
    }
    out.push_str("\nWith B in C's place (GO-TRUNCATION-FIRST):\n\n| Criterion | Verdict | Checks |\n|---|---|---|\n");
    for c in &a.b_in_c_place {
        out.push_str(&format!(
            "| `{}` | {:?} | {} |\n",
            c.id,
            c.verdict,
            c.checks.join("<br>")
        ));
    }
    out.push_str(&format!(
        "\n**Decision rule result: {}** (the PO confirms).\n",
        a.decision
    ));
    for n in &a.notes {
        out.push_str(&format!("\n- {n}"));
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(arm: &str, subject: &str, repeat: u32, w2: bool, score: u32) -> Run {
        Run {
            name: format!("{subject}-r{repeat}-{arm}"),
            subject: subject.into(),
            repeat,
            arm: arm.into(),
            w2,
            passed: !w2 && score > 0,
            req_passed: if w2 { score } else { 0 },
            req_total: if w2 { 30 } else { 0 },
            early_passed: if w2 { 4 } else { 0 },
            early_total: if w2 { 4 } else { 0 },
            tokens: 1_000_000,
            runnable: w2,
            stalled: false,
            unrecoverable_state: false,
            overflows: 0,
            truncation_warnings: 0,
            unrecoverable_items: 0,
            fold_attempts: if arm == "C" { 10 } else { 0 },
            fold_first_pass_valid: if arm == "C" { 9 } else { 0 },
            user_constraint: Some((6, 6)),
            decision: Some((2, 2)),
            retention: Some((9, 10)),
            needles_unseen: 0,
            needles_lost: 0,
        }
    }

    /// The frozen design's shape: 4 W1 tasks and 2 W2 apps, 2 repeats, with
    /// per-arm W1 successes and W2 requirements per run.
    fn design(scores: &[(&str, u32, u32)]) -> Vec<Run> {
        let mut runs = Vec::new();
        for (arm, w1_successes, w2_each) in scores {
            for i in 0..8u32 {
                runs.push(run(
                    arm,
                    &format!("t{}", i / 2),
                    i % 2,
                    false,
                    u32::from(i < *w1_successes),
                ));
            }
            for i in 0..4u32 {
                runs.push(run(arm, &format!("a{}", i / 2), i % 2, true, *w2_each));
            }
        }
        runs
    }

    #[test]
    fn thresholds_round_up_to_the_freeze_counts() {
        assert_eq!(ceil(0.15, 8), 2);
        assert_eq!(ceil(0.15, 102), 16);
        assert_eq!(ceil(0.10, 102), 11);
        assert_eq!(ceil(0.05, 8), 1);
        assert_eq!(ceil(0.05, 120), 6);
        assert_eq!(ceil(0.9, 16), 15);
        assert_eq!(ceil(0.9, 24), 22);
        assert_eq!(ceil(0.8, 10), 8);
    }

    #[test]
    fn retention_is_compared_over_the_needles_each_arm_saw() {
        let scores = [
            ("R", 7, 29),
            ("A", 3, 15),
            ("B", 4, 18),
            ("C", 6, 27),
            ("D", 2, 10),
        ];
        let mut runs = design(&scores);
        let verdict = |runs: &[Run]| analyze(runs).criteria[3].clone();
        // C saw half as many needles as A and answered the same share: 4 or 5
        // of 5 against 9 of 10.
        for (i, run) in runs.iter_mut().filter(|r| r.arm == "C").enumerate() {
            run.retention = Some((4 + (i % 2) as u32, 5));
            run.needles_unseen = 5;
        }
        let equal = verdict(&runs);
        assert_eq!(
            (equal.id.as_str(), equal.verdict),
            ("AC-EX-4", Verdict::Pass)
        );
        for run in runs.iter_mut().filter(|r| r.arm == "C") {
            run.retention = Some((3, 5));
        }
        assert_eq!(verdict(&runs).verdict, Verdict::Fail);
        for run in runs.iter_mut().filter(|r| r.arm == "C") {
            run.decision = Some((0, 0));
        }
        assert_eq!(verdict(&runs).verdict, Verdict::NotMeasurable, "none seen");
        // A baseline that saw no needle is nothing to compare with.
        let mut blind = design(&scores);
        for run in blind.iter_mut().filter(|r| r.arm == "A") {
            run.retention = Some((0, 0));
        }
        assert_eq!(verdict(&blind).verdict, Verdict::NotMeasurable);
        let table = analyze(&runs).table;
        let row = table.iter().find(|row| row.arm == "C").unwrap();
        assert_eq!(row.needles_unseen, 60);
    }

    #[test]
    fn a_strong_c_is_go_full() {
        let a = analyze(&design(&[
            ("R", 7, 29),
            ("A", 3, 15),
            ("B", 4, 18),
            ("C", 6, 27),
            ("D", 2, 10),
        ]));
        assert_eq!(a.baseline_w1, "A");
        assert!(
            a.criteria.iter().all(|c| c.verdict == Verdict::Pass),
            "{:#?}",
            a.criteria
        );
        assert_eq!(a.decision, "GO-FULL");
    }

    #[test]
    fn b_doing_as_well_as_c_is_go_truncation_first() {
        let a = analyze(&design(&[
            ("R", 7, 29),
            ("A", 3, 15),
            ("B", 6, 26),
            ("C", 6, 27),
            ("D", 2, 10),
        ]));
        let ac5 = a.criteria.iter().find(|c| c.id == "AC-EX-5").unwrap();
        assert_eq!(ac5.verdict, Verdict::Fail);
        assert_eq!(a.decision, "GO-TRUNCATION-FIRST");
    }

    #[test]
    fn a_weak_c_is_iterate_and_an_overflow_is_a_defect() {
        let a = analyze(&design(&[
            ("R", 7, 29),
            ("A", 5, 25),
            ("B", 4, 18),
            ("C", 5, 24),
            ("D", 2, 10),
        ]));
        assert_eq!(a.decision, "ITERATE");
        let mut runs = design(&[
            ("R", 7, 29),
            ("A", 3, 15),
            ("B", 4, 18),
            ("C", 6, 27),
            ("D", 2, 10),
        ]);
        runs.iter_mut().find(|r| r.arm == "C").unwrap().overflows = 1;
        assert_eq!(analyze(&runs).decision, "DEFECT");
    }

    #[test]
    fn the_baseline_is_the_better_of_a_and_d() {
        let a = analyze(&design(&[
            ("R", 7, 29),
            ("A", 2, 10),
            ("B", 4, 18),
            ("C", 6, 27),
            ("D", 3, 15),
        ]));
        assert_eq!((a.baseline_w1.as_str(), a.baseline_w2.as_str()), ("D", "D"));
    }

    #[test]
    fn unprobed_runs_leave_ac_ex_4_not_measurable() {
        let mut runs = design(&[
            ("R", 7, 29),
            ("A", 3, 15),
            ("B", 4, 18),
            ("C", 6, 27),
            ("D", 2, 10),
        ]);
        for r in &mut runs {
            r.retention = None;
        }
        let a = analyze(&runs);
        let ac4 = a.criteria.iter().find(|c| c.id == "AC-EX-4").unwrap();
        assert_eq!(ac4.verdict, Verdict::NotMeasurable);
        assert!(markdown(&a).contains("not measurable"));
    }

    #[test]
    fn missing_runs_are_incomplete_not_a_decision() {
        let runs = design(&[("R", 7, 29)]);
        let a = analyze(&runs);
        assert_eq!(a.decision, "INCOMPLETE (12 runs)");
        assert!(
            a.criteria
                .iter()
                .all(|c| c.verdict == Verdict::NotMeasurable),
            "{:#?}",
            a.criteria
        );
        let mut runs = design(&[
            ("R", 7, 29),
            ("A", 3, 15),
            ("B", 4, 18),
            ("C", 6, 27),
            ("D", 2, 10),
        ]);
        runs.pop();
        assert!(analyze(&runs).decision.starts_with("INCOMPLETE"));
    }

    #[test]
    fn ac_ex_4_tolerates_two_wrong_user_constraint_answers() {
        // D-068: 54 of 56 passes, 53 fails (12 C runs x 6 needles = 72 here).
        let base = design(&[
            ("R", 7, 29),
            ("A", 3, 15),
            ("B", 4, 18),
            ("C", 6, 27),
            ("D", 2, 10),
        ]);
        let verdict = |wrong: u32| {
            let mut runs = base.clone();
            for r in runs
                .iter_mut()
                .filter(|r| r.arm == "C")
                .take(wrong as usize)
            {
                r.user_constraint = Some((5, 6));
            }
            analyze(&runs)
                .criteria
                .into_iter()
                .find(|c| c.id == "AC-EX-4")
                .unwrap()
                .verdict
        };
        assert_eq!(verdict(0), Verdict::Pass);
        assert_eq!(verdict(2), Verdict::Pass);
        assert_eq!(verdict(3), Verdict::Fail);
    }

    #[test]
    fn two_stalled_c_runs_of_one_app_fail_ac_ex_3() {
        let mut runs = design(&[
            ("R", 7, 29),
            ("A", 3, 15),
            ("B", 4, 18),
            ("C", 6, 27),
            ("D", 2, 10),
        ]);
        for r in runs
            .iter_mut()
            .filter(|r| r.arm == "C" && r.subject == "a0")
        {
            r.stalled = true;
        }
        let a = analyze(&runs);
        assert_eq!(
            a.criteria
                .iter()
                .find(|c| c.id == "AC-EX-3")
                .unwrap()
                .verdict,
            Verdict::Fail
        );
        assert_ne!(a.decision, "GO-FULL");
    }
}
