//! The run order (spec §6.10 Design and analysis): every block (subject ×
//! repeat) runs every arm on the same commit and seed; blocks are shuffled and
//! arms are shuffled within each block, from the plan's seed, so the order is
//! randomized, interleaved, and reproducible.

use rand::seq::SliceRandom;
use rand::{RngCore, SeedableRng};
use serde::Serialize;

use crate::plan::Plan;

/// One scheduled run.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ScheduledRun {
    /// Position in the run order, from 0.
    pub index: usize,
    pub subject: String,
    pub repeat: u32,
    pub arm: String,
    /// The block's seed: shared by every arm of the block.
    pub block_seed: u64,
}

/// The plan's runs in order.
pub fn schedule(plan: &Plan) -> Vec<ScheduledRun> {
    let mut rng = rand::rngs::StdRng::seed_from_u64(plan.seed);
    let mut blocks: Vec<(String, u32, u64)> = plan
        .subjects
        .iter()
        .flat_map(|s| (0..s.repeats.unwrap_or(plan.repeats)).map(move |r| (s.id.clone(), r)))
        .map(|(subject, repeat)| (subject, repeat, 0))
        .collect();
    for block in &mut blocks {
        block.2 = rng.next_u64();
    }
    blocks.shuffle(&mut rng);
    let mut runs = Vec::new();
    for (subject, repeat, block_seed) in blocks {
        let mut arms = plan.arms.clone();
        arms.shuffle(&mut rng);
        for arm in arms {
            runs.push(ScheduledRun {
                index: runs.len(),
                subject: subject.clone(),
                repeat,
                arm,
                block_seed,
            });
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Endpoint, Subject, Workload};
    use std::path::PathBuf;

    fn plan(seed: u64, arms: &[&str]) -> Plan {
        let subject = |id: &str| Subject {
            id: id.to_string(),
            workload: Workload::W2,
            repo: None,
            commit: None,
            exclude: vec![],
            start: None,
            task_file: PathBuf::from("t.md"),
            suite: None,
            dry_run_script: None,
            limits: None,
            goal: None,
            repeats: None,
        };
        Plan {
            experiment: "x".into(),
            seed,
            repeats: 3,
            arms: arms.iter().map(|a| a.to_string()).collect(),
            endpoint: Endpoint {
                base_url: String::new(),
                model: String::new(),
                api_key_env: None,
                max_output_tokens: 1,
                thinking: false,
                reasoning_level: None,
                thinking_budget_tokens: None,
                response_start_timeout_secs: 1,
            },
            system_prompt_file: None,
            prompt_date: None,
            review_every: None,
            small_window: None,
            finish_tools: None,
            todo_nudge_after: None,
            reserve_percent: None,
            goal: None,
            subjects: vec![subject("a"), subject("b")],
            base_dir: PathBuf::new(),
        }
    }

    #[test]
    fn every_block_runs_every_arm_with_one_seed() {
        let runs = schedule(&plan(1, &["R", "X"]));
        assert_eq!(runs.len(), 2 * 3 * 2);
        for pair in runs.chunks(2) {
            assert_eq!(pair[0].subject, pair[1].subject);
            assert_eq!(pair[0].repeat, pair[1].repeat);
            assert_eq!(pair[0].block_seed, pair[1].block_seed);
            assert_ne!(pair[0].arm, pair[1].arm);
        }
        assert!(runs.iter().enumerate().all(|(i, r)| r.index == i));
    }

    #[test]
    fn a_subject_can_override_the_repeats() {
        let mut plan = plan(1, &["R"]);
        plan.subjects[1].repeats = Some(1);
        let runs = schedule(&plan);
        assert_eq!(runs.iter().filter(|r| r.subject == "a").count(), 3);
        assert_eq!(runs.iter().filter(|r| r.subject == "b").count(), 1);
    }

    #[test]
    fn the_order_is_reproducible_and_seed_dependent() {
        assert_eq!(schedule(&plan(5, &["R"])), schedule(&plan(5, &["R"])));
        let orders: std::collections::HashSet<Vec<(String, u32)>> = (0..10)
            .map(|seed| {
                schedule(&plan(seed, &["R"]))
                    .into_iter()
                    .map(|r| (r.subject, r.repeat))
                    .collect()
            })
            .collect();
        assert!(orders.len() > 1, "different seeds give different orders");
    }
}
