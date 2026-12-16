//! Which context machinery a conversation runs (D-046(7), PB-059).
//!
//! The pipeline has one path; a [`ContextPolicy`] only chooses which of its
//! steps are on. The desktop chat and the agent run [`ContextPolicy::product`];
//! the EXP-1 arms pick their own (S6-11).

use serde::{Deserialize, Serialize};

use super::compaction::CompactionSettings;
use super::folding::FoldSettings;
use super::pipeline::StepOptions;
use super::pressure::LadderSettings;
use super::segmentation::SegmentationSettings;
use super::truncation::TruncationSettings;

/// The context machinery a conversation runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextPolicy {
    /// Tier-1 truncation after each step (`CX-5`).
    pub truncation: Option<TruncationSettings>,
    /// The pressure ladder (`CX-6`); used together with `truncation`.
    pub ladder: Option<LadderSettings>,
    /// Last-resort compaction (`CX-7`).
    pub compaction: Option<CompactionSettings>,
    /// Offer `context_release` and `context_recall` to an agent (PB-058).
    pub context_tools: bool,
    /// **Experiment-only** (EXP-1 Arm D, D-046(3)): drop the oldest steps,
    /// with no summary, when a request is over budget. [`Self::product`]
    /// never sets it, and the desktop app uses only `product`.
    pub sliding_window: Option<SlidingWindowSettings>,
    /// Harness segmentation into branches (`CX-3`). Folding (PB-021) is EXP-1
    /// Arm C's until the gate decision (D-064(6)), so [`Self::product`]
    /// leaves it off.
    #[serde(default)]
    pub segmentation: Option<SegmentationSettings>,
    /// Folding of closed branches (`CX-4`); used with `segmentation`. Off in
    /// [`Self::product`] until the gate (D-064(6)).
    #[serde(default)]
    pub folding: Option<FoldSettings>,
}

/// The sliding-window baseline (EXP-1 Arm D): what a conventional agent does
/// when it simply forgets its oldest turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlidingWindowSettings {
    /// Act when a request would exceed this share of the input budget, or
    /// the guard would refuse it.
    pub trigger_percent: u32,
    /// Drop the oldest whole steps until the request is at or below this.
    pub target_percent: u32,
}

impl Default for SlidingWindowSettings {
    fn default() -> Self {
        Self {
            trigger_percent: 85,
            target_percent: 70,
        }
    }
}

/// Who decided a sliding-window drop, as recorded.
pub const SLIDING_WINDOW_DECIDER: &str = "harness:sliding-window";

impl ContextPolicy {
    /// Everything on, with the default settings: the product's policy.
    pub fn product() -> Self {
        Self {
            truncation: Some(TruncationSettings::default()),
            ladder: Some(LadderSettings::default()),
            compaction: Some(CompactionSettings::default()),
            context_tools: true,
            sliding_window: None,
            segmentation: None,
            folding: None,
        }
    }

    /// Nothing on: ledger, guard, and ingestion caps only (EXP-1 Arm R).
    pub fn none() -> Self {
        Self::default()
    }

    /// Step options for this policy.
    pub fn step_options<'a>(&'a self, tools: &'a [serde_json::Value]) -> StepOptions<'a> {
        StepOptions {
            tools,
            truncation: self.truncation.as_ref(),
            ladder: self.ladder.as_ref(),
            compaction: self.compaction.as_ref(),
            sliding_window: self.sliding_window.as_ref(),
            segmentation: self.segmentation.as_ref(),
            folding: self.folding.as_ref(),
            ..StepOptions::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_product_turns_everything_on_and_none_nothing() {
        let product = ContextPolicy::product();
        let options = product.step_options(&[]);
        assert!(
            options.truncation.is_some()
                && options.ladder.is_some()
                && options.compaction.is_some()
        );
        assert!(product.context_tools);
        let none = ContextPolicy::none();
        let options = none.step_options(&[]);
        assert!(
            options.truncation.is_none()
                && options.ladder.is_none()
                && options.compaction.is_none()
        );
    }

    #[test]
    fn folding_stays_out_of_the_product_until_the_gate() {
        // D-064(6): segmentation and folding are EXP-1 Arm C's until the
        // gate decision.
        assert_eq!(ContextPolicy::product().segmentation, None);
        assert_eq!(ContextPolicy::product().folding, None);
        assert!(ContextPolicy::product()
            .step_options(&[])
            .segmentation
            .is_none());
    }

    #[test]
    fn the_product_never_uses_the_sliding_window() {
        assert_eq!(ContextPolicy::product().sliding_window, None);
        assert!(ContextPolicy::product()
            .step_options(&[])
            .sliding_window
            .is_none());
    }
}
