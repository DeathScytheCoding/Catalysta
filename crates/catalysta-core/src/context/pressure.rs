//! The pressure ladder (`CX-6`), PB-022.
//!
//! Utilization `U = estimate / InputBudget`, where the estimate is the
//! calibrated size of everything a request would carry (view and tool
//! definitions). Each level allows more than the one below it:
//!
//! | Level | U | Allowed |
//! |---|---|---|
//! | 0 | below 50% | Tier-1 truncation as configured; eager folding of branches that save `min_fold_savings` (PB-021) |
//! | 1 | 50–70% | + aggressive stale truncation (`stale_steps` halved); fold closed branches that save `folding::PRESSURE_MIN_SAVINGS` (400) |
//! | 2 | 70–85% | + recency window shrunk to 1 step; close stale open branches (`segmentation::close_stale`) and fold them |
//! | 3 | above 85%, or the guard would refuse | levels 0–2 first; then, only if still over, full compaction (`CX-7`, PB-022) |
//!
//! Folding's actions apply when the policy has segmentation and folding
//! (EXP-1 Arm C), at the step end and before the guard refuses. Thresholds
//! are per profile.

use serde::{Deserialize, Serialize};

use super::truncation::TruncationSettings;

/// The ladder's thresholds, as percentages of the input budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LadderSettings {
    pub level1_percent: u32,
    pub level2_percent: u32,
    pub level3_percent: u32,
}

impl Default for LadderSettings {
    fn default() -> Self {
        Self {
            level1_percent: 50,
            level2_percent: 70,
            level3_percent: 85,
        }
    }
}

/// A pressure level (`CX-6`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    L0,
    L1,
    L2,
    L3,
}

impl Level {
    pub fn number(self) -> u8 {
        match self {
            Level::L0 => 0,
            Level::L1 => 1,
            Level::L2 => 2,
            Level::L3 => 3,
        }
    }
}

/// `estimate / input_budget`; 0 for an empty budget.
pub fn utilization(estimate: u32, input_budget: u32) -> f64 {
    if input_budget == 0 {
        0.0
    } else {
        f64::from(estimate) / f64::from(input_budget)
    }
}

impl LadderSettings {
    /// The level for a utilization.
    pub fn level(&self, utilization: f64) -> Level {
        let percent = utilization * 100.0;
        if percent > f64::from(self.level3_percent) {
            Level::L3
        } else if percent >= f64::from(self.level2_percent) {
            Level::L2
        } else if percent >= f64::from(self.level1_percent) {
            Level::L1
        } else {
            Level::L0
        }
    }
}

/// Tier-1 settings with what `level` allows on top (`CX-6`): level 1 halves
/// `stale_steps`; level 2 and above also shrink the recency window to 1 step.
pub fn adjusted(base: &TruncationSettings, level: Level) -> TruncationSettings {
    let mut s = *base;
    if level >= Level::L1 {
        s.stale_steps = (s.stale_steps / 2).max(1);
    }
    if level >= Level::L2 {
        s.recency_steps = s.recency_steps.min(1);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_follow_the_default_thresholds() {
        let l = LadderSettings::default();
        assert_eq!(l.level(0.0), Level::L0);
        assert_eq!(l.level(0.4999), Level::L0);
        assert_eq!(l.level(0.50), Level::L1);
        assert_eq!(l.level(0.6999), Level::L1);
        assert_eq!(l.level(0.70), Level::L2);
        assert_eq!(l.level(0.85), Level::L2);
        assert_eq!(l.level(0.8501), Level::L3);
        assert_eq!(l.level(1.3), Level::L3);
    }

    #[test]
    fn each_level_allows_more_truncation() {
        let base = TruncationSettings::default();
        assert_eq!(adjusted(&base, Level::L0), base);
        let l1 = adjusted(&base, Level::L1);
        assert_eq!((l1.stale_steps, l1.recency_steps), (4, 3));
        let l2 = adjusted(&base, Level::L2);
        assert_eq!((l2.stale_steps, l2.recency_steps), (4, 1));
        assert_eq!(adjusted(&base, Level::L3), l2);
        let tiny = TruncationSettings {
            stale_steps: 1,
            ..base
        };
        assert_eq!(adjusted(&tiny, Level::L1).stale_steps, 1);
    }

    #[test]
    fn utilization_handles_an_empty_budget() {
        assert_eq!(utilization(10, 0), 0.0);
        assert_eq!(utilization(50, 100), 0.5);
    }
}
