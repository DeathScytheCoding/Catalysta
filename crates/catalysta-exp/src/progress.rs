//! How far a `run` command has got, and roughly how long is left.
//!
//! The runner updates a [`Progress`] at every step and after every run, prints
//! a one-line status, and writes it to `progress.json` in the output
//! directory, so a long pilot can be checked from another terminal.
//!
//! **The estimate.** Runs usually stop well before their step cap (the agent
//! declares itself done), so the expected time of a run is the mean wall clock
//! of the finished runs of the same workload. Before any run of a workload has
//! finished, it is the cap times the mean time per step seen so far. The
//! current run's expectation is never less than the time it has already
//! taken plus one step. "At most" assumes every remaining step cap is reached,
//! bounded by each run's wall-clock limit.

use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::plan::Workload;

/// A run the command will execute.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedRun {
    pub index: usize,
    pub subject: String,
    pub arm: String,
    pub workload: Workload,
    pub max_steps: u32,
    pub max_wall_clock: Duration,
}

#[derive(Clone, Debug)]
struct Finished {
    workload: Workload,
    steps: u32,
    wall_clock: Duration,
}

/// Progress through the planned runs.
#[derive(Debug)]
pub struct Progress {
    planned: Vec<PlannedRun>,
    finished: Vec<Finished>,
    started: Instant,
    /// Position in `planned` of the run in progress.
    current: Option<usize>,
    current_started: Instant,
    current_step: u32,
}

/// What `progress.json` holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub runs_total: usize,
    pub runs_finished: usize,
    /// The run in progress, counted from 1 (`runsFinished + 1`).
    pub current_run: Option<usize>,
    pub current_subject: Option<String>,
    pub current_arm: Option<String>,
    pub current_step: u32,
    pub current_max_steps: u32,
    pub elapsed_secs: u64,
    pub expected_left_secs: u64,
    pub at_most_left_secs: u64,
    /// Seconds since the Unix epoch when this snapshot was written.
    pub updated_at: u64,
}

impl Progress {
    pub fn new(planned: Vec<PlannedRun>) -> Self {
        Self::starting_at(planned, Instant::now())
    }

    fn starting_at(planned: Vec<PlannedRun>, now: Instant) -> Self {
        Self {
            planned,
            finished: Vec::new(),
            started: now,
            current: None,
            current_started: now,
            current_step: 0,
        }
    }

    /// The run at position `position` of the plan starts.
    pub fn start_run(&mut self, position: usize) {
        self.start_run_at(position, Instant::now());
    }

    fn start_run_at(&mut self, position: usize, now: Instant) {
        self.current = Some(position);
        self.current_started = now;
        self.current_step = 0;
    }

    /// The current run reached `step` (counted from 1).
    pub fn step(&mut self, step: u32) {
        self.current_step = step;
    }

    /// The current run ended after `steps` steps (also for a runner error).
    pub fn finish_run(&mut self, steps: u32) {
        self.finish_run_at(steps, Instant::now());
    }

    fn finish_run_at(&mut self, steps: u32, now: Instant) {
        if let Some(position) = self.current.take() {
            self.finished.push(Finished {
                workload: self.planned[position].workload,
                steps,
                wall_clock: now.saturating_duration_since(self.current_started),
            });
        }
        self.current_step = 0;
    }

    /// Mean time per step over finished runs and the current one.
    fn secs_per_step(&self, now: Instant) -> Option<f64> {
        let mut steps: u64 = self.finished.iter().map(|f| u64::from(f.steps)).sum();
        let mut secs: f64 = self
            .finished
            .iter()
            .map(|f| f.wall_clock.as_secs_f64())
            .sum();
        if self.current.is_some() && self.current_step > 1 {
            // Steps before the one in flight are complete.
            steps += u64::from(self.current_step - 1);
            secs += now
                .saturating_duration_since(self.current_started)
                .as_secs_f64();
        }
        (steps > 0).then_some(secs / steps as f64)
    }

    /// Expected wall clock of a whole run of `run`'s kind, if anything is known.
    fn expected_run_secs(&self, run: &PlannedRun, now: Instant) -> Option<f64> {
        let same: Vec<f64> = self
            .finished
            .iter()
            .filter(|f| f.workload == run.workload)
            .map(|f| f.wall_clock.as_secs_f64())
            .collect();
        let estimate = if same.is_empty() {
            self.secs_per_step(now)? * f64::from(run.max_steps)
        } else {
            same.iter().sum::<f64>() / same.len() as f64
        };
        Some(estimate.min(run.max_wall_clock.as_secs_f64()))
    }

    /// Expected and worst-case seconds left, or `None` before any step is timed.
    fn left(&self, now: Instant) -> Option<(f64, f64)> {
        let per_step = self.secs_per_step(now)?;
        let first_pending = self.current.map_or(self.finished.len(), |p| p + 1);
        let mut expected = 0.0;
        let mut at_most = 0.0;
        if let Some(position) = self.current {
            let run = &self.planned[position];
            let elapsed = now
                .saturating_duration_since(self.current_started)
                .as_secs_f64();
            let whole = self.expected_run_secs(run, now).unwrap_or(0.0);
            expected += (whole - elapsed).max(per_step);
            let cap = (per_step * f64::from(run.max_steps)).min(run.max_wall_clock.as_secs_f64());
            at_most += (cap - elapsed).max(per_step);
        }
        for run in &self.planned[first_pending.min(self.planned.len())..] {
            expected += self.expected_run_secs(run, now).unwrap_or(0.0);
            at_most += (per_step * f64::from(run.max_steps)).min(run.max_wall_clock.as_secs_f64());
        }
        Some((expected, at_most.max(expected)))
    }

    pub fn snapshot(&self) -> Snapshot {
        self.snapshot_at(Instant::now())
    }

    fn snapshot_at(&self, now: Instant) -> Snapshot {
        let (expected, at_most) = self.left(now).unwrap_or((0.0, 0.0));
        let current = self.current.map(|p| &self.planned[p]);
        Snapshot {
            runs_total: self.planned.len(),
            runs_finished: self.finished.len(),
            current_run: current.map(|_| self.finished.len() + 1),
            current_subject: current.map(|r| r.subject.clone()),
            current_arm: current.map(|r| r.arm.clone()),
            current_step: self.current_step,
            current_max_steps: current.map_or(0, |r| r.max_steps),
            elapsed_secs: now.saturating_duration_since(self.started).as_secs(),
            expected_left_secs: expected.round() as u64,
            at_most_left_secs: at_most.round() as u64,
            updated_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
        }
    }

    /// The one-line status, for example
    /// `run 3/10 w1-t2-env-scrub R · step 37/200 · 1h02m elapsed · about 9h40m left (at most 16h05m)`.
    pub fn line(&self) -> String {
        format_line(&self.snapshot())
    }

    /// Write `progress.json` into `out_dir` (atomically, so a reader never
    /// sees half a file).
    pub fn write(&self, out_dir: &Path) -> std::io::Result<()> {
        let path = out_dir.join("progress.json");
        let tmp = out_dir.join("progress.json.tmp");
        let mut text = serde_json::to_string_pretty(&self.snapshot())?;
        text.push('\n');
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)
    }
}

/// `1h02m`, `4m05s`, `12s`.
pub fn duration_text(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}h{m:02}m")
    } else if m > 0 {
        format!("{m}m{s:02}s")
    } else {
        format!("{s}s")
    }
}

/// The one-line status for a snapshot (see [`Progress::line`]).
pub fn format_line(s: &Snapshot) -> String {
    let mut line = match (&s.current_run, &s.current_subject, &s.current_arm) {
        (Some(n), Some(subject), Some(arm)) => format!(
            "run {n}/{} {subject} {arm} · step {}/{}",
            s.runs_total, s.current_step, s.current_max_steps
        ),
        _ => format!("{}/{} runs done", s.runs_finished, s.runs_total),
    };
    line.push_str(&format!(" · {} elapsed", duration_text(s.elapsed_secs)));
    if s.expected_left_secs > 0 || s.at_most_left_secs > 0 {
        line.push_str(&format!(
            " · about {} left (at most {})",
            duration_text(s.expected_left_secs),
            duration_text(s.at_most_left_secs)
        ));
    } else if s.runs_finished < s.runs_total {
        line.push_str(" · time left: after the first step");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(index: usize, workload: Workload, max_steps: u32) -> PlannedRun {
        PlannedRun {
            index,
            subject: format!("s{index}"),
            arm: "R".into(),
            workload,
            max_steps,
            max_wall_clock: Duration::from_secs(4 * 3600),
        }
    }

    #[test]
    fn nothing_is_estimated_before_the_first_timed_step() {
        let t0 = Instant::now();
        let mut p = Progress::starting_at(vec![run(0, Workload::W1, 200)], t0);
        p.start_run_at(0, t0);
        p.step(1);
        let s = p.snapshot_at(t0 + Duration::from_secs(5));
        assert_eq!((s.expected_left_secs, s.at_most_left_secs), (0, 0));
        assert!(format_line(&s).contains("after the first step"));
    }

    #[test]
    fn before_any_run_finishes_the_cap_bounds_the_estimate() {
        let t0 = Instant::now();
        let mut p = Progress::starting_at(
            vec![run(0, Workload::W1, 100), run(1, Workload::W1, 100)],
            t0,
        );
        p.start_run_at(0, t0);
        p.step(11); // 10 steps done in 100 s: 10 s per step.
        let s = p.snapshot_at(t0 + Duration::from_secs(100));
        // Current: 1,000 s cap − 100 s; next: 1,000 s.
        assert_eq!(s.expected_left_secs, 1_900);
        assert_eq!(s.at_most_left_secs, 1_900);
        assert_eq!(s.current_run, Some(1));
    }

    #[test]
    fn finished_runs_of_the_same_workload_set_the_expectation() {
        let t0 = Instant::now();
        let planned = vec![
            run(0, Workload::W1, 200),
            run(1, Workload::W1, 200),
            run(2, Workload::W2, 400),
        ];
        let mut p = Progress::starting_at(planned, t0);
        p.start_run_at(0, t0);
        p.finish_run_at(60, t0 + Duration::from_secs(600)); // 10 s per step.
        p.start_run_at(1, t0 + Duration::from_secs(600));
        p.step(1);
        let s = p.snapshot_at(t0 + Duration::from_secs(600));
        // Current W1: about 600 s; W2 has no finished run: 400 steps × 10 s.
        assert_eq!(s.expected_left_secs, 600 + 4_000);
        // At most: both caps (2,000 s and 4,000 s).
        assert_eq!(s.at_most_left_secs, 2_000 + 4_000);
        assert_eq!(s.runs_finished, 1);
    }

    #[test]
    fn a_run_over_its_expectation_still_has_a_step_left() {
        let t0 = Instant::now();
        let mut p = Progress::starting_at(
            vec![run(0, Workload::W2, 400), run(1, Workload::W2, 400)],
            t0,
        );
        p.start_run_at(0, t0);
        p.finish_run_at(10, t0 + Duration::from_secs(100));
        p.start_run_at(1, t0 + Duration::from_secs(100));
        p.step(31);
        let s = p.snapshot_at(t0 + Duration::from_secs(400));
        // 40 steps in 400 s → 10 s per step; the expected 100 s has passed.
        assert_eq!(s.expected_left_secs, 10);
    }

    #[test]
    fn the_wall_clock_limit_caps_a_run() {
        let t0 = Instant::now();
        let mut long = run(0, Workload::W1, 10_000);
        long.max_wall_clock = Duration::from_secs(3_600);
        let mut p = Progress::starting_at(vec![long], t0);
        p.start_run_at(0, t0);
        p.step(11);
        let s = p.snapshot_at(t0 + Duration::from_secs(100));
        assert_eq!(s.at_most_left_secs, 3_500);
    }

    #[test]
    fn the_line_reads_naturally() {
        let s = Snapshot {
            runs_total: 10,
            runs_finished: 2,
            current_run: Some(3),
            current_subject: Some("w1-t2-env-scrub".into()),
            current_arm: Some("R".into()),
            current_step: 37,
            current_max_steps: 200,
            elapsed_secs: 3_720,
            expected_left_secs: 34_800,
            at_most_left_secs: 57_900,
            updated_at: 0,
        };
        assert_eq!(
            format_line(&s),
            "run 3/10 w1-t2-env-scrub R · step 37/200 · 1h02m elapsed · about 9h40m left (at most 16h05m)"
        );
        assert_eq!(duration_text(245), "4m05s");
        assert_eq!(duration_text(12), "12s");
    }

    #[test]
    fn progress_json_is_written() {
        let dir = std::env::temp_dir().join(format!("catalysta-progress-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = Progress::new(vec![run(0, Workload::W1, 200)]);
        p.write(&dir).unwrap();
        let text = std::fs::read_to_string(dir.join("progress.json")).unwrap();
        assert!(text.contains("\"runsTotal\": 1"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
