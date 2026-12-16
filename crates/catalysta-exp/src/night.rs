//! Running the scored runs a night at a time (D-049).
//!
//! Each night runs whole blocks (every arm of one subject and repeat) until
//! the next block's expected time would pass the night's budget; the next
//! night resumes in the same output folder, skipping runs that already have a
//! record. Expected times come from this night's finished runs of the same
//! workload, or the given defaults before any has finished.

use std::time::Duration;

use crate::plan::Workload;
use crate::schedule::ScheduledRun;

/// The schedule's runs grouped into blocks (consecutive runs of one subject
/// and repeat), as index ranges into `runs`.
pub fn blocks(runs: &[ScheduledRun]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for (i, run) in runs.iter().enumerate() {
        match out.last_mut() {
            Some(range)
                if runs[range.start].subject == run.subject
                    && runs[range.start].repeat == run.repeat =>
            {
                range.end = i + 1
            }
            _ => out.push(i..i + 1),
        }
    }
    out
}

/// Expected run times per workload, learned as runs finish.
#[derive(Clone, Debug)]
pub struct Expectation {
    default_w1: Duration,
    default_w2: Duration,
    finished: Vec<(Workload, Duration)>,
}

impl Expectation {
    pub fn new(default_w1: Duration, default_w2: Duration) -> Self {
        Self {
            default_w1,
            default_w2,
            finished: Vec::new(),
        }
    }

    pub fn record(&mut self, workload: Workload, took: Duration) {
        self.finished.push((workload, took));
    }

    /// The expected time of one run of `workload`.
    pub fn run(&self, workload: Workload) -> Duration {
        let same: Vec<Duration> = self
            .finished
            .iter()
            .filter(|(w, _)| *w == workload)
            .map(|(_, d)| *d)
            .collect();
        if same.is_empty() {
            match workload {
                Workload::W1 => self.default_w1,
                Workload::W2 => self.default_w2,
            }
        } else {
            same.iter().sum::<Duration>() / same.len() as u32
        }
    }
}

/// Whether a block of `runs` runs of `workload` should start, `elapsed` into
/// a night of `budget`.
pub fn block_fits(
    elapsed: Duration,
    budget: Duration,
    workload: Workload,
    runs: usize,
    expected: &Expectation,
) -> bool {
    elapsed + expected.run(workload) * runs as u32 <= budget
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(subject: &str, repeat: u32, arm: &str) -> ScheduledRun {
        ScheduledRun {
            index: 0,
            subject: subject.into(),
            repeat,
            arm: arm.into(),
            block_seed: 1,
        }
    }

    #[test]
    fn blocks_group_consecutive_runs_of_one_subject_and_repeat() {
        let runs = vec![
            run("a", 0, "A"),
            run("a", 0, "B"),
            run("b", 1, "A"),
            run("b", 1, "D"),
            run("a", 1, "A"),
        ];
        assert_eq!(blocks(&runs), vec![0..2, 2..4, 4..5]);
    }

    #[test]
    fn a_block_starts_only_if_it_fits_the_night() {
        let mut e = Expectation::new(Duration::from_secs(25 * 60), Duration::from_secs(55 * 60));
        let night = Duration::from_secs(9 * 3600);
        assert!(block_fits(Duration::ZERO, night, Workload::W2, 4, &e));
        assert!(!block_fits(
            Duration::from_secs(6 * 3600),
            night,
            Workload::W2,
            4,
            &e
        ));
        assert!(block_fits(
            Duration::from_secs(7 * 3600),
            night,
            Workload::W1,
            4,
            &e
        ));
        // Finished runs replace the default.
        e.record(Workload::W1, Duration::from_secs(40 * 60));
        e.record(Workload::W1, Duration::from_secs(20 * 60));
        assert_eq!(e.run(Workload::W1), Duration::from_secs(30 * 60));
        assert!(!block_fits(
            Duration::from_secs(7 * 3600 + 60),
            night,
            Workload::W1,
            4,
            &e
        ));
    }
}
