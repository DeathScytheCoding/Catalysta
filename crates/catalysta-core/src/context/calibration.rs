//! Per-profile token calibration (`CX-8`, `PR-10`, `PR-11`).
//!
//! The raw estimate is scaled by a factor learned from the `prompt_tokens` the
//! endpoint reports: the first report sets it, later reports move it by an
//! exponentially weighted average. Responses without usage are counted and
//! leave the factor alone.
//!
//! Until the first report, estimates are raised by the profile's
//! *uncalibrated allowance* (`ModelConfig::uncalibrated_margin_percent`,
//! default [`DEFAULT_UNCALIBRATED_MARGIN_PERCENT`]). The app's tokenizer is only
//! an approximation of the server's, and the Sprint 4 soak showed that the 10%
//! safety margin alone does not absorb the difference (decisions D-030, D-031).
//! So an uncalibrated profile, including one whose server never reports usage,
//! is estimated conservatively.

use anyhow::Result;
use serde::{Deserialize, Serialize};

/// The default allowance, in percent, added to estimates before any usage has
/// been reported (D-030, D-031). Each profile can change it.
pub const DEFAULT_UNCALIBRATED_MARGIN_PERCENT: u32 = 25;

/// Weight of each new report in the moving average.
pub const ALPHA: f64 = 0.3;

/// A report this far below the calibrated estimate suggests the server is
/// truncating the prompt (`PR-11`).
pub const TRUNCATION_THRESHOLD: f64 = 0.85;

/// Reports needed before truncation is suspected, so an uncalibrated first
/// guess cannot raise a false alarm.
pub const MIN_SAMPLES_FOR_TRUNCATION_CHECK: u32 = 3;

/// Ratios outside this range are clamped (a corrupt report must not run away).
const RATIO_BOUNDS: (f64, f64) = (0.25, 4.0);

/// What has been learned about one profile's token counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calibration {
    /// Multiplier from the raw estimate to the endpoint's count.
    pub factor: f64,
    /// Usage reports folded into `factor`.
    pub samples: u32,
    /// Responses that carried no usage.
    pub no_usage_responses: u32,
    /// The endpoint rejected `stream_options`, so usage is no longer requested.
    pub usage_option_rejected: bool,
    /// The endpoint rejected `reasoning_effort`, so it is no longer sent.
    #[serde(default)]
    pub reasoning_option_rejected: bool,
    /// The endpoint rejected the thinking switch, so it is no longer sent.
    #[serde(default)]
    pub thinking_option_rejected: bool,
}

impl Default for Calibration {
    fn default() -> Self {
        Self {
            factor: 1.0,
            samples: 0,
            no_usage_responses: 0,
            usage_option_rejected: false,
            reasoning_option_rejected: false,
            thinking_option_rejected: false,
        }
    }
}

/// What a response's usage told us.
#[derive(Clone, Debug, PartialEq)]
pub enum UsageObservation {
    /// The report was folded into the factor.
    Recorded { reported: u32, raw_estimate: u32 },
    /// The response carried no usage.
    NoUsage,
    /// The report is far below the estimate; the server may be truncating.
    SuspectedTruncation { reported: u32, estimated: u32 },
}

impl Calibration {
    /// Whether any usage report has been folded in yet.
    pub fn is_calibrated(&self) -> bool {
        self.samples > 0
    }

    /// The estimate the guard uses for a raw estimate, rounded up: scaled by
    /// the learned factor once calibrated, otherwise raised by
    /// `uncalibrated_margin_percent`.
    pub fn apply(&self, raw: u32, uncalibrated_margin_percent: u32) -> u32 {
        let factor = if self.is_calibrated() {
            self.factor
        } else {
            1.0 + f64::from(uncalibrated_margin_percent) / 100.0
        };
        (f64::from(raw) * factor).ceil() as u32
    }

    /// Fold one response's usage into the calibration.
    pub fn observe(
        &mut self,
        raw_estimate: u32,
        reported_prompt_tokens: Option<u32>,
    ) -> UsageObservation {
        let Some(reported) = reported_prompt_tokens.filter(|r| *r > 0) else {
            self.no_usage_responses += 1;
            return UsageObservation::NoUsage;
        };
        // Only consulted once calibrated, so the allowance does not matter here.
        let estimated = self.apply(raw_estimate, 0);
        if self.samples >= MIN_SAMPLES_FOR_TRUNCATION_CHECK
            && f64::from(reported) < f64::from(estimated) * TRUNCATION_THRESHOLD
        {
            // An outlier: do not let a truncating server drag the factor down.
            return UsageObservation::SuspectedTruncation {
                reported,
                estimated,
            };
        }
        let ratio = (f64::from(reported) / f64::from(raw_estimate.max(1)))
            .clamp(RATIO_BOUNDS.0, RATIO_BOUNDS.1);
        self.factor = if self.samples == 0 {
            ratio
        } else {
            self.factor * (1.0 - ALPHA) + ratio * ALPHA
        };
        self.samples += 1;
        UsageObservation::Recorded {
            reported,
            raw_estimate,
        }
    }
}

/// Where calibration is kept, per provider profile.
pub trait CalibrationStore: Send + Sync {
    fn load_calibration(&self, profile_id: &str) -> Result<Calibration>;
    fn save_calibration(&self, profile_id: &str, calibration: &Calibration) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uncalibrated_estimates_use_the_allowance_then_the_learned_factor() {
        let mut calibration = Calibration::default();
        assert_eq!(calibration.apply(1_000, 25), 1_250);
        assert_eq!(calibration.apply(1_000, 40), 1_400);
        assert_eq!(calibration.apply(1_000, 0), 1_000);
        calibration.observe(1_000, Some(1_100));
        assert_eq!(
            calibration.apply(1_000, 25),
            1_100,
            "the allowance stops applying"
        );
    }

    #[test]
    fn first_report_sets_the_factor_and_later_ones_average() {
        let mut calibration = Calibration::default();
        calibration.observe(100, Some(120));
        assert!((calibration.factor - 1.2).abs() < 1e-9);
        calibration.observe(100, Some(140));
        assert!((calibration.factor - (1.2 * 0.7 + 1.4 * 0.3)).abs() < 1e-9);
        assert_eq!(calibration.samples, 2);
    }

    #[test]
    fn converges_on_a_steady_skew() {
        let mut calibration = Calibration::default();
        for raw in [50, 300, 900, 1_500, 4_000, 7_000, 12_000, 20_000] {
            calibration.observe(raw, Some((f64::from(raw) * 1.3) as u32));
        }
        assert!((calibration.factor - 1.3).abs() < 0.02);
        let error = (f64::from(calibration.apply(10_000, 25)) - 13_000.0).abs() / 13_000.0;
        assert!(error < 0.05);
    }

    #[test]
    fn missing_usage_is_counted_without_moving_the_factor() {
        let mut calibration = Calibration::default();
        assert_eq!(calibration.observe(100, None), UsageObservation::NoUsage);
        assert_eq!(calibration.observe(100, Some(0)), UsageObservation::NoUsage);
        assert!(!calibration.is_calibrated());
        assert_eq!(calibration.no_usage_responses, 2);
    }

    #[test]
    fn a_low_report_after_warm_up_is_flagged_not_learned() {
        let mut calibration = Calibration::default();
        for _ in 0..3 {
            calibration.observe(1_000, Some(1_000));
        }
        let observation = calibration.observe(10_000, Some(4_096));
        assert!(matches!(
            observation,
            UsageObservation::SuspectedTruncation {
                reported: 4_096,
                ..
            }
        ));
        assert!((calibration.factor - 1.0).abs() < 1e-9);
    }

    #[test]
    fn early_low_reports_are_learned_not_flagged() {
        let mut calibration = Calibration::default();
        let observation = calibration.observe(1_000, Some(700));
        assert!(matches!(observation, UsageObservation::Recorded { .. }));
        assert!((calibration.factor - 0.7).abs() < 1e-9);
    }
}
