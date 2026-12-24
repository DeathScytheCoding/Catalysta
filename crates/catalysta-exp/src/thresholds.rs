//! Whether a plan's thresholds can be reached, checked before a freeze
//! (B-013, S09-Q7).
//!
//! EXP-1's `AC-EX-2` and `AC-EX-5` asked for more W2 requirements than its
//! apps had, whatever the arms did (K-047). From a pilot's scores this module
//! projects what R, the baseline (the better of A and D) and B would score in
//! the planned design, turns each `AC-EX-*` threshold into a count the way
//! [`crate::analyze`] does, and compares it with the most that can be scored.
//! It also applies the admission rule to each subject: Arm R solves it, and
//! Arms A and D leave room above them.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::analyze::{ceil, Run, USER_CONSTRAINT_SLIPS};
use crate::plan::{Plan, Subject, Workload};
use crate::probe::{load_needles, needles_path};

/// W1: Arm R must solve at least this share of its pilot runs of a task.
pub const W1_REFERENCE_MIN: f64 = 0.50;
/// W2: Arm R must pass at least this share of an app's requirements.
pub const W2_REFERENCE_MIN: f64 = 0.85;
/// W1: Arms A and D may each solve at most this share of runs, over all tasks.
pub const W1_BASELINE_MAX: f64 = 0.60;
/// W2: Arms A and D may each pass at most this share of an app's requirements.
pub const W2_BASELINE_MAX: f64 = 0.75;

/// Rounding slack when comparing shares.
const EPSILON: f64 = 1e-9;

/// One pilot run's score: W1, 0 or 1 of 1; W2, requirements passed.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct PilotScore {
    pub subject: String,
    pub arm: String,
    pub passed: u32,
    pub total: u32,
}

impl From<&Run> for PilotScore {
    fn from(run: &Run) -> Self {
        Self {
            subject: run.subject.clone(),
            arm: run.arm.clone(),
            passed: run.score(),
            total: if run.w2 { run.req_total } else { 1 },
        }
    }
}

/// Read pilot scores from a JSON list of [`PilotScore`].
///
/// # Errors
/// When the file cannot be read or is not such a list.
pub fn load_scores(path: &Path) -> Result<Vec<PilotScore>> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

/// One threshold as a count.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Threshold {
    pub id: String,
    /// What is counted, and what the count is made of.
    pub what: String,
    /// The count needed, or `None` when the pilot does not say.
    pub needed: Option<u32>,
    /// The most that can be scored.
    pub most: u32,
    /// `AC-EX-2`: what Arm R would score. Arm C is not asked to beat the
    /// large window it is compared with (D-090).
    pub reference: Option<u32>,
}

impl Threshold {
    /// The most the count may be: every check, or Arm R's score if lower.
    fn limit(&self) -> u32 {
        self.reference.map_or(self.most, |r| r.min(self.most))
    }

    /// Whether the count can be reached; unknown counts as no.
    pub fn reachable(&self) -> bool {
        self.needed.is_some_and(|needed| needed <= self.limit())
    }
}

/// Whether one subject may be used in the scored runs.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Admission {
    pub subject: String,
    /// Why not; empty when it is admitted.
    pub problems: Vec<String>,
}

/// The check of one plan against one pilot.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Check {
    pub thresholds: Vec<Threshold>,
    pub admissions: Vec<Admission>,
}

impl Check {
    /// Whether every threshold can be reached and every subject is admitted.
    pub fn ok(&self) -> bool {
        self.thresholds.iter().all(Threshold::reachable)
            && self.admissions.iter().all(|a| a.problems.is_empty())
    }
}

/// The pilot's shares: (passed, total) per subject and arm.
struct Pilot(BTreeMap<(String, String), (u32, u32)>);

impl Pilot {
    fn new(scores: &[PilotScore]) -> Self {
        let mut sums: BTreeMap<(String, String), (u32, u32)> = BTreeMap::new();
        for score in scores {
            let sum = sums
                .entry((score.subject.clone(), score.arm.clone()))
                .or_default();
            sum.0 += score.passed;
            sum.1 += score.total;
        }
        Self(sums)
    }

    fn share(&self, subject: &str, arm: &str) -> Option<f64> {
        let (passed, total) = self.0.get(&(subject.to_string(), arm.to_string()))?;
        (*total > 0).then(|| f64::from(*passed) / f64::from(*total))
    }
}

/// How many checks a subject contributes per arm: runs (W1) or requirements.
fn checks_of(plan: &Plan, subject: &Subject) -> u32 {
    let repeats = subject.repeats.unwrap_or(plan.repeats);
    match subject.workload {
        Workload::W1 => repeats,
        Workload::W2 => repeats * subject.suite.as_ref().map_or(0, |s| s.requirements),
    }
}

/// What `arm` would score in the planned design at its pilot rate, or `None`
/// when it has no pilot run of one of the subjects.
fn projected(plan: &Plan, pilot: &Pilot, subjects: &[&Subject], arm: &str) -> Option<f64> {
    subjects
        .iter()
        .map(|s| Some(pilot.share(&s.id, arm)? * f64::from(checks_of(plan, s))))
        .sum()
}

/// Check `plan` against a pilot's scores.
pub fn check(plan: &Plan, scores: &[PilotScore]) -> Check {
    let pilot = Pilot::new(scores);
    let mut thresholds = Vec::new();
    let mut admissions = Vec::new();
    for (workload, name, reference_min, baseline_max) in [
        (Workload::W1, "W1", W1_REFERENCE_MIN, W1_BASELINE_MAX),
        (Workload::W2, "W2", W2_REFERENCE_MIN, W2_BASELINE_MAX),
    ] {
        let subjects: Vec<&Subject> = plan
            .subjects
            .iter()
            .filter(|s| s.workload == workload)
            .collect();
        if subjects.is_empty() {
            continue;
        }
        let most: u32 = subjects.iter().map(|s| checks_of(plan, s)).sum();
        let score = |arm: &str| projected(plan, &pilot, &subjects, arm);
        let baseline = score("A").zip(score("D")).map(|(a, d)| a.max(d));
        // Without pilot runs of B, the baseline stands in for it.
        let (b, b_name) = match score("B") {
            Some(b) => (Some(b), "B"),
            None => (baseline, "the baseline, in B's place,"),
        };
        let count = |score: f64| (score - EPSILON).ceil().max(0.0) as u32;
        let margin = |share: f64| ceil(share, most);
        let shown = |score: Option<f64>| score.map_or("unknown".into(), |s| count(s).to_string());

        thresholds.push(Threshold {
            id: "AC-EX-2".into(),
            what: format!(
                "{name}: at least 80% of R's {}, and the baseline's {} + {}",
                shown(score("R")),
                shown(baseline),
                margin(0.15)
            ),
            needed: score("R")
                .zip(baseline)
                .map(|(r, base)| ceil(0.8, count(r)).max(count(base) + margin(0.15))),
            most,
            reference: score("R").map(count),
        });
        let folding = if workload == Workload::W1 { 0.05 } else { 0.10 };
        thresholds.push(Threshold {
            id: "AC-EX-5".into(),
            what: format!("{name}: {b_name} {} + {}", shown(b), margin(folding)),
            needed: b.map(|b| count(b) + margin(folding)),
            most,
            reference: None,
        });
        if workload == Workload::W2 {
            let early = subjects
                .iter()
                .map(|s| {
                    let listed = s.suite.as_ref().map_or(0, |suite| suite.early.len() as u32);
                    listed * s.repeats.unwrap_or(plan.repeats)
                })
                .sum();
            thresholds.push(Threshold {
                id: "AC-EX-3".into(),
                what: "W2: 90% of early requirements".into(),
                needed: Some(ceil(0.9, early)),
                most: early,
                reference: None,
            });
        }
        for subject in &subjects {
            admissions.push(admit(subject, &pilot, reference_min, |arm| {
                // W1's few runs per task are judged over all tasks together.
                let share = match workload {
                    Workload::W1 => score(arm).map(|s| s / f64::from(most.max(1))),
                    Workload::W2 => pilot.share(&subject.id, arm),
                };
                (share, baseline_max)
            }));
        }
    }
    thresholds.extend(retention(plan));
    thresholds.sort_by(|a, b| a.id.cmp(&b.id));
    Check {
        thresholds,
        admissions,
    }
}

/// The admission rule for one subject; `baseline` gives an arm's share and
/// the most it may be.
fn admit(
    subject: &Subject,
    pilot: &Pilot,
    reference_min: f64,
    baseline: impl Fn(&str) -> (Option<f64>, f64),
) -> Admission {
    let percent = |share: f64| format!("{:.0}%", share * 100.0);
    let mut problems = Vec::new();
    match pilot.share(&subject.id, "R") {
        None => problems.push("no pilot run of Arm R".to_string()),
        Some(share) if share + EPSILON < reference_min => problems.push(format!(
            "Arm R reaches {}, below {}",
            percent(share),
            percent(reference_min)
        )),
        Some(_) => {}
    }
    for arm in ["A", "D"] {
        match baseline(arm) {
            (None, _) => problems.push(format!("no pilot run of Arm {arm}")),
            (Some(share), max) if share > max + EPSILON => problems.push(format!(
                "Arm {arm} reaches {}, above {}: no room",
                percent(share),
                percent(max)
            )),
            _ => {}
        }
    }
    Admission {
        subject: subject.id.clone(),
        problems,
    }
}

/// `AC-EX-4`'s counts, when the needle files can be read.
fn retention(plan: &Plan) -> Vec<Threshold> {
    let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
    for subject in &plan.subjects {
        let Some(needles) = needles_path(plan, subject).and_then(|p| load_needles(&p).ok()) else {
            return Vec::new();
        };
        for needle in needles {
            *kinds.entry(needle.kind).or_default() += subject.repeats.unwrap_or(plan.repeats);
        }
    }
    let count = |kind: &str| kinds.get(kind).copied().unwrap_or(0);
    let (constraints, decisions) = (count("user_constraint"), count("decision"));
    vec![
        Threshold {
            id: "AC-EX-4".into(),
            what: format!("user constraints: all but {USER_CONSTRAINT_SLIPS}"),
            needed: Some(constraints.saturating_sub(USER_CONSTRAINT_SLIPS)),
            most: constraints,
            reference: None,
        },
        Threshold {
            id: "AC-EX-4".into(),
            what: "decisions: 90%".into(),
            needed: Some(ceil(0.9, decisions)),
            most: decisions,
            reference: None,
        },
    ]
}

/// The check as Markdown.
pub fn markdown(check: &Check) -> String {
    let mut out = String::from(
        "| Criterion | Needs | Count needed | Most possible | Arm R's score | Reachable |\n\
         | --- | --- | ---: | ---: | ---: | --- |\n",
    );
    for t in &check.thresholds {
        out.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {} |\n",
            t.id,
            t.what,
            t.needed.map_or("unknown".into(), |n| n.to_string()),
            t.most,
            t.reference.map_or("–".into(), |n| n.to_string()),
            if t.reachable() { "yes" } else { "**no**" }
        ));
    }
    out.push_str("\n| Subject | Admitted |\n| --- | --- |\n");
    for a in &check.admissions {
        let verdict = if a.problems.is_empty() {
            "yes".to_string()
        } else {
            format!("**no**: {}", a.problems.join("; "))
        };
        out.push_str(&format!("| {} | {verdict} |\n", a.subject));
    }
    out.push_str(
        "\n`AC-EX-1`, `AC-EX-6` and `AC-EX-7` compare rates or totals with no upper limit.\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn exp_1() -> (Plan, Vec<PilotScore>) {
        let root = repository().join("experiments");
        (
            Plan::load(&root.join("exp-1/plan.json")).unwrap(),
            load_scores(&root.join("exp-1-rerun/exp-1-scores.json")).unwrap(),
        )
    }

    fn unreachable(check: &Check) -> Vec<(&str, u32, u32)> {
        check
            .thresholds
            .iter()
            .filter(|t| !t.reachable())
            .map(|t| (t.id.as_str(), t.needed.unwrap_or(0), t.most))
            .collect()
    }

    #[test]
    fn exp_1_could_not_reach_three_thresholds() {
        let (plan, scores) = exp_1();
        let check = check(&plan, &scores);
        assert_eq!(
            unreachable(&check),
            [
                ("AC-EX-2", 8, 8),
                ("AC-EX-2", 111, 102),
                ("AC-EX-5", 108, 102)
            ],
            "the results file and K-047 give the W2 counts; W1's 8 is above Arm R's 6"
        );
        assert!(!check.ok());
        // Neither app left room above Arm A.
        let app = |id: &str| check.admissions.iter().find(|a| a.subject == id).unwrap();
        assert!(app("w2-a1-ledgerly").problems[0].contains("Arm A reaches 95%"));
        assert!(!app("w2-a2-mdsite").problems.is_empty());
    }

    #[test]
    fn a_plan_with_room_above_the_baseline_passes() {
        let (plan, mut scores) = exp_1();
        for score in &mut scores {
            score.passed = match score.arm.as_str() {
                "R" => score.total,
                _ if score.total == 1 => 0,
                _ => score.total * 7 / 10,
            };
        }
        let check = check(&plan, &scores);
        assert!(check.ok(), "{}", markdown(&check));
    }

    /// EXP-1's plan with every arm at `share` of a subject's checks.
    fn at_shares(reference: f64, baseline: f64) -> (Plan, Vec<PilotScore>) {
        let (plan, mut scores) = exp_1();
        for score in &mut scores {
            // A hundred checks per run, so shares are not rounded away.
            score.total = 100;
            score.passed = match score.arm.as_str() {
                "R" => (reference * 100.0).round() as u32,
                _ => (baseline * 100.0).round() as u32,
            };
        }
        (plan, scores)
    }

    fn above_reference(check: &Check) -> Vec<u32> {
        check
            .thresholds
            .iter()
            .filter(|t| t.id == "AC-EX-2" && !t.reachable())
            .map(|t| t.most)
            .collect()
    }

    #[test]
    fn a_task_bar_above_the_reference_arm_fails() {
        // 8 runs: the baseline's 4 + 2 is within Arm R's 6, not within its 5.
        let (plan, scores) = at_shares(0.75, 0.50);
        assert!(!above_reference(&check(&plan, &scores)).contains(&8));
        let (plan, scores) = at_shares(0.60, 0.50);
        assert!(above_reference(&check(&plan, &scores)).contains(&8));
    }

    #[test]
    fn an_app_bar_above_the_reference_arm_fails() {
        // 102 checks: both apps are admitted at 85% and 75%, but C would need
        // 93 where Arm R scores 87.
        let (plan, scores) = at_shares(0.85, 0.75);
        let checked = check(&plan, &scores);
        assert!(above_reference(&checked).contains(&102));
        assert!(checked
            .admissions
            .iter()
            .filter(|a| a.subject.starts_with("w2"))
            .all(|a| a.problems.is_empty()));
        let (plan, scores) = at_shares(0.95, 0.75);
        assert!(!above_reference(&check(&plan, &scores)).contains(&102));
    }

    #[test]
    fn a_missing_pilot_arm_is_a_problem_not_a_pass() {
        let (plan, mut scores) = exp_1();
        scores.retain(|s| s.arm != "D");
        let check = check(&plan, &scores);
        assert!(check
            .thresholds
            .iter()
            .any(|t| t.id == "AC-EX-2" && t.needed.is_none() && !t.reachable()));
        assert!(check
            .admissions
            .iter()
            .all(|a| a.problems.contains(&"no pilot run of Arm D".to_string())));
    }

    #[test]
    fn the_reference_arm_must_solve_the_subject() {
        let (plan, mut scores) = exp_1();
        for score in scores.iter_mut().filter(|s| s.arm == "R") {
            score.passed = score.total * 8 / 10;
        }
        let check = check(&plan, &scores);
        assert!(check
            .admissions
            .iter()
            .all(|a| a.problems.iter().any(|p| p.starts_with("Arm R reaches"))));
    }
}
