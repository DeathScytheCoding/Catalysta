//! Which context machinery a conversation runs (D-046(7), PB-059).
//!
//! The pipeline has one path; a [`ContextPolicy`] only chooses which of its
//! steps are on. The desktop chat and the agent run [`ContextPolicy::product`];
//! the EXP-1 arms pick their own (S6-11).

use serde::{Deserialize, Serialize};

use super::compaction::CompactionSettings;
use super::pipeline::StepOptions;
use super::pressure::LadderSettings;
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
}

impl ContextPolicy {
    /// Everything on, with the default settings: the product's policy.
    pub fn product() -> Self {
        Self {
            truncation: Some(TruncationSettings::default()),
            ladder: Some(LadderSettings::default()),
            compaction: Some(CompactionSettings::default()),
            context_tools: true,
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
}
