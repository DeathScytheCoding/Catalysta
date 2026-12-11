//! Per-profile token calibration (`CX-8`, `PR-10`, `PR-11`).
//!
//! The endpoint's prompt count is modelled as `factor × raw + overhead`: a
//! multiplier for the tokenizer difference plus a fixed per-request overhead
//! (the server's chat template, any preamble it adds). A single multiplier, as
//! first shipped, was learned mostly from short prompts where the fixed part
//! dominates and then overestimated longer ones by ~40% on a live server
//! (D-037). Both numbers come from a weighted least-squares fit over recent
//! reports, where older reports count less ([`DECAY`]). Until reports span
//! enough prompt sizes to separate the two ([`MIN_SPREAD_TOKENS`]), the
//! multiplier alone is used, which overestimates longer prompts (the safe
//! direction). Responses without usage are counted and change nothing.
//!
//! A line fitted from short prompts can have a low slope and a large
//! overhead, and extrapolating it to a much larger prompt would underestimate
//! it. So for a prompt more than [`EXTRAPOLATION_LIMIT`] times the largest one
//! reported, the estimate is the larger of the fitted line and the multiplier
//! fitted through zero, which errs high for large prompts.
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

/// How much each earlier report still counts when a new one arrives.
pub const DECAY: f64 = 0.8;

/// The spread of prompt sizes (weighted standard deviation, in raw tokens)
/// needed before the overhead is fitted separately from the multiplier.
pub const MIN_SPREAD_TOKENS: f64 = 16.0;

/// A report this far below the calibrated estimate suggests the server is
/// truncating the prompt (`PR-11`).
pub const TRUNCATION_THRESHOLD: f64 = 0.85;

/// ... and it must also be at least this many tokens below: a server only
/// truncates long prompts, and on short ones a few tokens of estimation error
/// are already more than 15% (D-037).
pub const MIN_TRUNCATION_GAP_TOKENS: u32 = 256;

/// Reports needed before truncation is suspected, so an uncalibrated first
/// guess cannot raise a false alarm.
pub const MIN_SAMPLES_FOR_TRUNCATION_CHECK: u32 = 3;

/// A prompt more than this many times the largest reported one is outside the
/// range the fitted line was learned from (see the module documentation).
pub const EXTRAPOLATION_LIMIT: f64 = 2.0;

/// Multipliers outside this range are clamped (a corrupt report must not run
/// away).
const FACTOR_BOUNDS: (f64, f64) = (0.25, 4.0);

/// Decayed sums of recent `(raw, reported)` pairs, for the least-squares fit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FitSums {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub xx: f64,
    pub xy: f64,
}

impl FitSums {
    fn add(&mut self, x: f64, y: f64) {
        self.w = self.w * DECAY + 1.0;
        self.x = self.x * DECAY + x;
        self.y = self.y * DECAY + y;
        self.xx = self.xx * DECAY + x * x;
        self.xy = self.xy * DECAY + x * y;
    }
}

/// What has been learned about one profile's token counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calibration {
    /// Multiplier from the raw estimate to the endpoint's count.
    pub factor: f64,
    /// Fixed tokens the endpoint adds to every request.
    #[serde(default)]
    pub overhead: f64,
    /// The recent reports the two numbers are fitted from.
    #[serde(default)]
    pub fit: FitSums,
    /// Usage reports folded in.
    pub samples: u32,
    /// The largest raw estimate a usage report was folded in for, which bounds
    /// the range the fit was learned from. 0 when unknown.
    #[serde(default)]
    pub max_raw: u32,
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
            overhead: 0.0,
            fit: FitSums::default(),
            samples: 0,
            max_raw: 0,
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
    /// The report was folded into the fit.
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

    /// The estimate the guard uses for a raw estimate, rounded up: the fitted
    /// `factor × raw + overhead` once calibrated, otherwise the raw estimate
    /// raised by `uncalibrated_margin_percent`. Far beyond the largest
    /// reported prompt, the through-zero multiplier is used when it is higher.
    pub fn apply(&self, raw: u32, uncalibrated_margin_percent: u32) -> u32 {
        let estimate = if self.is_calibrated() {
            let line = f64::from(raw) * self.factor + self.overhead;
            if self.overhead > 0.0 && f64::from(raw) > f64::from(self.max_raw) * EXTRAPOLATION_LIMIT
            {
                line.max(f64::from(raw) * self.origin_factor())
            } else {
                line
            }
        } else {
            f64::from(raw) * (1.0 + f64::from(uncalibrated_margin_percent) / 100.0)
        };
        estimate.ceil().max(0.0) as u32
    }

    /// The multiplier fitted through zero (all of the count put down to the
    /// tokenizer difference), which overestimates prompts larger than those it
    /// was learned from whenever the endpoint has a fixed overhead.
    fn origin_factor(&self) -> f64 {
        if self.fit.xx > 0.0 {
            (self.fit.xy / self.fit.xx).clamp(FACTOR_BOUNDS.0, FACTOR_BOUNDS.1)
        } else {
            self.factor
        }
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
        // Only consulted once calibrated, so no allowance applies. The lower of
        // the fitted line and the through-zero multiplier: the line's overhead
        // can carry another prompt's content (a code paste counted at a higher
        // ratio than prose), and only a report far below every plausible
        // estimate suggests truncation.
        let estimated = (f64::from(raw_estimate) * self.factor + self.overhead)
            .min(f64::from(raw_estimate) * self.origin_factor())
            .ceil()
            .max(0.0) as u32;
        if self.samples >= MIN_SAMPLES_FOR_TRUNCATION_CHECK
            && f64::from(reported) < f64::from(estimated) * TRUNCATION_THRESHOLD
            && estimated.saturating_sub(reported) >= MIN_TRUNCATION_GAP_TOKENS
        {
            // An outlier: do not let a truncating server drag the fit down.
            return UsageObservation::SuspectedTruncation {
                reported,
                estimated,
            };
        }
        let x = f64::from(raw_estimate.max(1));
        let y = f64::from(reported);
        self.fit.add(x, y);
        self.samples += 1;
        self.max_raw = self.max_raw.max(raw_estimate);
        self.refit(x, y);
        UsageObservation::Recorded {
            reported,
            raw_estimate,
        }
    }

    /// Recompute `factor` and `overhead` from the decayed sums.
    fn refit(&mut self, last_x: f64, last_y: f64) {
        let fit = &self.fit;
        let mean_x = fit.x / fit.w;
        let mean_y = fit.y / fit.w;
        let variance = (fit.xx / fit.w - mean_x * mean_x).max(0.0);
        if self.samples == 1 {
            // One report: all of it is put down to the multiplier.
            self.factor = (last_y / last_x).clamp(FACTOR_BOUNDS.0, FACTOR_BOUNDS.1);
            self.overhead = 0.0;
            return;
        }
        if variance.sqrt() >= MIN_SPREAD_TOKENS {
            let covariance = fit.xy / fit.w - mean_x * mean_y;
            let slope = covariance / variance;
            let intercept = mean_y - slope * mean_x;
            if intercept >= 0.0 && slope >= FACTOR_BOUNDS.0 && slope <= FACTOR_BOUNDS.1 {
                self.factor = slope;
                self.overhead = intercept;
                return;
            }
            // A negative overhead or a runaway slope: fit through the origin.
            self.factor = (fit.xy / fit.xx).clamp(FACTOR_BOUNDS.0, FACTOR_BOUNDS.1);
            self.overhead = 0.0;
            return;
        }
        // Prompts of similar size cannot separate the two: keep the multiplier
        // and let the overhead absorb the difference at this size.
        self.overhead = (mean_y - self.factor * mean_x).max(0.0);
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
    fn a_fixed_overhead_is_learned_separately_from_the_multiplier() {
        // The live-server case behind D-037: short prompts where the server's
        // fixed template overhead dominates. A single multiplier learned 2.18
        // here and overestimated the 100-token prompt as 218 against 157.
        let mut calibration = Calibration::default();
        let mut warnings = 0;
        for (raw, reported) in [(9, 25), (37, 86), (65, 118), (100, 157)] {
            if matches!(
                calibration.observe(raw, Some(reported)),
                UsageObservation::SuspectedTruncation { .. }
            ) {
                warnings += 1;
            }
        }
        assert_eq!(warnings, 0, "no false truncation warning");
        assert!(
            calibration.overhead > 5.0,
            "overhead {}",
            calibration.overhead
        );
        let estimate = f64::from(calibration.apply(100, 25));
        assert!(
            (estimate - 157.0).abs() / 157.0 < 0.10,
            "estimate {estimate} for 157"
        );
    }

    #[test]
    fn an_exact_linear_server_is_recovered() {
        let mut calibration = Calibration::default();
        for raw in [20u32, 400, 60, 2_000, 150, 900, 5_000, 300] {
            calibration.observe(raw, Some(raw * 13 / 10 + 40));
        }
        assert!(
            (calibration.factor - 1.3).abs() < 0.01,
            "{}",
            calibration.factor
        );
        assert!(
            (calibration.overhead - 40.0).abs() < 3.0,
            "{}",
            calibration.overhead
        );
    }

    #[test]
    fn similar_prompt_sizes_keep_the_first_multiplier() {
        let mut calibration = Calibration::default();
        for _ in 0..5 {
            calibration.observe(100, Some(150));
        }
        assert_eq!(calibration.apply(100, 25), 150);
        assert!((calibration.factor - 1.5).abs() < 1e-9);
    }

    #[test]
    fn calibration_round_trips_through_json() {
        let mut calibration = Calibration::default();
        calibration.observe(50, Some(80));
        calibration.observe(500, Some(700));
        let json = serde_json::to_string(&calibration).unwrap();
        assert_eq!(
            serde_json::from_str::<Calibration>(&json).unwrap(),
            calibration
        );
    }

    #[test]
    fn small_shortfalls_are_not_called_truncation() {
        let mut calibration = Calibration::default();
        for _ in 0..3 {
            calibration.observe(100, Some(200));
        }
        // 30% low but only 60 tokens: estimation noise, not truncation.
        assert!(matches!(
            calibration.observe(100, Some(140)),
            UsageObservation::Recorded { .. }
        ));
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
        assert_eq!(calibration.samples, 3, "the outlier was not learned");
    }

    #[test]
    fn a_low_slope_from_short_prompts_is_not_extrapolated_downward() {
        // Short prompts whose sizes give a shallow line with a large overhead.
        // Applied to a prompt 50 times larger, the line alone would estimate
        // far below a server that counts 1.5 tokens per raw token.
        let mut calibration = Calibration::default();
        for (raw, reported) in [(20, 70), (40, 85), (60, 95), (80, 110), (100, 120)] {
            calibration.observe(raw, Some(reported));
        }
        assert!(calibration.factor < 1.0, "slope {}", calibration.factor);
        let line = f64::from(5_000) * calibration.factor + calibration.overhead;
        let estimate = f64::from(calibration.apply(5_000, 25));
        assert!(
            estimate > line * 1.4,
            "estimate {estimate} should exceed the line {line}"
        );
        // Within the learned range the fitted line is used as is.
        assert_eq!(
            calibration.apply(100, 25),
            (100.0 * calibration.factor + calibration.overhead).ceil() as u32
        );
    }

    #[test]
    fn an_overhead_learned_from_a_paste_does_not_raise_a_false_alarm() {
        // A conversation whose early code paste counts 15% more than prose: the
        // fitted overhead carries the paste's extra tokens. A fresh prose
        // conversation then counts far less than the line, but no less than
        // the through-zero multiplier, so it is not called truncation.
        let mut calibration = Calibration::default();
        let paste = 2_400.0 * 0.15;
        for raw in [2_500u32, 2_700, 2_900, 3_100, 3_300, 3_500] {
            let reported = (f64::from(raw) * 1.1 + 16.0 + paste) as u32;
            calibration.observe(raw, Some(reported));
        }
        for raw in [2_000u32, 2_100, 2_200] {
            let reported = (f64::from(raw) * 1.1 + 16.0) as u32;
            assert!(
                matches!(
                    calibration.observe(raw, Some(reported)),
                    UsageObservation::Recorded { .. }
                ),
                "false alarm at {raw}"
            );
        }
    }

    #[test]
    fn early_low_reports_are_learned_not_flagged() {
        let mut calibration = Calibration::default();
        let observation = calibration.observe(1_000, Some(700));
        assert!(matches!(observation, UsageObservation::Recorded { .. }));
        assert!((calibration.factor - 0.7).abs() < 1e-9);
    }
}
