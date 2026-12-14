//! The input budget and output reservation (`CX-6`, `PR-12`).
//!
//! `InputBudget = (W − R) × (1 − M)`: `W` is the model's context window, `R` the
//! tokens reserved for the reply (output plus a reasoning allowance), and `M` the
//! safety margin. The guard's single invariant is `estimate ≤ InputBudget`.

use serde::{Deserialize, Serialize};

/// The default safety margin `M`.
pub const DEFAULT_SAFETY_MARGIN: f64 = 0.10;

/// The default safety margin `M`, in percent, as profiles store it (D-032).
pub const DEFAULT_SAFETY_MARGIN_PERCENT: u32 = 10;

/// Fixed overhead above this share of the input budget earns a warning (`CX-8`).
pub const FIXED_OVERHEAD_WARNING_RATIO: f64 = 0.35;

/// Windows below this are unsupported; up to 16k is best-effort (`CX-8`).
pub const MIN_SUPPORTED_WINDOW: u32 = 8_192;

/// The recommended minimum window.
pub const RECOMMENDED_WINDOW: u32 = 16_384;

/// The output reserve when the profile sets no maximum: a quarter of the
/// window, at most this many tokens.
pub const DEFAULT_OUTPUT_RESERVE_CAP: u32 = 4_096;

/// A configured maximum output is capped at this share of the window (1/8):
/// what suits a 128k window would take most of a 32k one (D-058).
pub const OUTPUT_WINDOW_DIVISOR: u32 = 8;

/// How much the model may reason when thinking is on, which sets the
/// reasoning allowance in `R`. Whether the model thinks at all is a separate
/// switch (`ModelConfig::thinking_enabled`, D-035).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningLevel {
    Low,
    #[default]
    Medium,
    High,
}

impl ReasoningLevel {
    /// The `reasoning_effort` value sent to the server (D-034).
    pub fn effort(self) -> &'static str {
        match self {
            ReasoningLevel::Low => "low",
            ReasoningLevel::Medium => "medium",
            ReasoningLevel::High => "high",
        }
    }

    /// The most tokens reserved for reasoning at this level, reached at large
    /// windows (decision D-030).
    pub fn allowance(self) -> u32 {
        match self {
            ReasoningLevel::Low => 512,
            ReasoningLevel::Medium => 2_048,
            ReasoningLevel::High => 8_192,
        }
    }

    /// Tokens reserved for reasoning at this level in a `window`-token
    /// window: a share of the window (High 1/8, Medium 1/16, Low 1/64), at
    /// most [`Self::allowance`]. A 32k window thinks at most 4,096 tokens at
    /// High, a 128k one 8,192 (D-058). The server is told the same number as
    /// its thinking budget, so the reply keeps its share.
    pub fn allowance_for(self, window: u32) -> u32 {
        let divisor = match self {
            ReasoningLevel::Low => 64,
            ReasoningLevel::Medium => 16,
            ReasoningLevel::High => 8,
        };
        (window / divisor).min(self.allowance())
    }
}

/// The budget for requests to one model.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    /// `W`.
    pub window: u32,
    /// Tokens reserved for the reply text.
    pub output_reserve: u32,
    /// Tokens reserved for reasoning.
    pub reasoning_reserve: u32,
    /// `R` = output plus reasoning reserve. Sent as the request's `max_tokens`.
    pub reserve: u32,
    /// `M`.
    pub margin: f64,
    /// `InputBudget`.
    pub input_budget: u32,
}

/// Why no budget could be computed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetError {
    /// The profile has no context window, so nothing can be checked (S4-Q2).
    NoContextWindow,
    /// The reserve leaves no room for input.
    ReserveExceedsWindow { window: u32, reserve: u32 },
    /// The safety margin leaves no room for input.
    MarginLeavesNoRoom { margin_percent: u32 },
}

impl std::fmt::Display for BudgetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BudgetError::NoContextWindow => write!(
                f,
                "the provider profile has no context window, so Catalysta cannot check that \
                 requests fit; set the model's context window in the profile"
            ),
            BudgetError::ReserveExceedsWindow { window, reserve } => write!(
                f,
                "the reply reserve ({reserve} tokens: max output plus reasoning allowance) leaves \
                 no room for input in a {window}-token window; lower max output tokens or the \
                 reasoning level"
            ),
            BudgetError::MarginLeavesNoRoom { margin_percent } => write!(
                f,
                "a {margin_percent}% context safety margin leaves no room for input; lower it"
            ),
        }
    }
}

impl std::error::Error for BudgetError {}

/// Compute the budget for a model. `reasoning` is `None` when thinking is off,
/// which reserves nothing for reasoning.
pub fn compute(
    window: Option<u32>,
    max_output_tokens: Option<u32>,
    reasoning: Option<ReasoningLevel>,
    margin: f64,
) -> Result<Budget, BudgetError> {
    compute_with_thinking(window, max_output_tokens, reasoning, None, margin)
}

/// [`compute`], with `thinking_tokens` (when thinking is on) reserved for
/// reasoning instead of the level's window-scaled share: a fixed thinking
/// budget, as EXP-1 uses so every arm thinks alike (D-059).
pub fn compute_with_thinking(
    window: Option<u32>,
    max_output_tokens: Option<u32>,
    reasoning: Option<ReasoningLevel>,
    thinking_tokens: Option<u32>,
    margin: f64,
) -> Result<Budget, BudgetError> {
    let window = window
        .filter(|w| *w > 0)
        .ok_or(BudgetError::NoContextWindow)?;
    let output_reserve = match max_output_tokens {
        Some(max) => max.min(window / OUTPUT_WINDOW_DIVISOR),
        None => (window / 4).min(DEFAULT_OUTPUT_RESERVE_CAP),
    };
    let reasoning_reserve = reasoning.map_or(0, |level| {
        thinking_tokens.unwrap_or_else(|| level.allowance_for(window))
    });
    let reserve = output_reserve.saturating_add(reasoning_reserve);
    if reserve >= window {
        return Err(BudgetError::ReserveExceedsWindow { window, reserve });
    }
    let input_budget = (f64::from(window - reserve) * (1.0 - margin)).floor() as u32;
    if input_budget == 0 {
        if margin >= 1.0 {
            return Err(BudgetError::MarginLeavesNoRoom {
                margin_percent: (margin * 100.0).round() as u32,
            });
        }
        return Err(BudgetError::ReserveExceedsWindow { window, reserve });
    }
    Ok(Budget {
        window,
        output_reserve,
        reasoning_reserve,
        reserve,
        margin,
        input_budget,
    })
}

/// Warnings about a profile's budget, for the settings screen (`CX-8`).
pub fn profile_warnings(budget: &Budget, fixed_overhead_tokens: u32) -> Vec<String> {
    let mut warnings = Vec::new();
    if budget.window < MIN_SUPPORTED_WINDOW {
        warnings.push(format!(
            "a {}-token window is below the supported minimum of {MIN_SUPPORTED_WINDOW}",
            budget.window
        ));
    } else if budget.window < RECOMMENDED_WINDOW {
        warnings.push(format!(
            "a {}-token window is best-effort; {RECOMMENDED_WINDOW} or more is recommended",
            budget.window
        ));
    }
    if f64::from(fixed_overhead_tokens)
        > f64::from(budget.input_budget) * FIXED_OVERHEAD_WARNING_RATIO
    {
        warnings.push(format!(
            "fixed overhead ({fixed_overhead_tokens} tokens) is over 35% of the {}-token input budget",
            budget.input_budget
        ));
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_budget_follows_the_formula() {
        let budget = compute(Some(32_768), Some(2_000), Some(ReasoningLevel::Low), 0.10).unwrap();
        assert_eq!(budget.reserve, 2_512);
        assert_eq!(budget.input_budget, ((32_768 - 2_512) as f64 * 0.9) as u32);
    }

    #[test]
    fn default_output_reserve_is_a_quarter_capped() {
        let small = compute(Some(8_192), None, None, 0.10).unwrap();
        assert_eq!(small.output_reserve, 2_048);
        let large = compute(Some(131_072), None, None, 0.10).unwrap();
        assert_eq!(large.output_reserve, DEFAULT_OUTPUT_RESERVE_CAP);
    }

    #[test]
    fn a_fixed_thinking_budget_replaces_the_scaled_share() {
        // EXP-1 (D-059): every arm thinks at most 4,096 tokens at High,
        // the 32k share, whatever its window.
        let large = compute_with_thinking(
            Some(131_072),
            Some(4_096),
            Some(ReasoningLevel::High),
            Some(4_096),
            0.10,
        )
        .unwrap();
        assert_eq!(large.reasoning_reserve, 4_096);
        assert_eq!(large.reserve, 8_192);
        assert_eq!(large.input_budget, 110_592);
        let small = compute_with_thinking(
            Some(32_768),
            Some(4_096),
            Some(ReasoningLevel::High),
            Some(4_096),
            0.10,
        )
        .unwrap();
        assert_eq!(small.reserve, large.reserve, "the same reply budget");
        let off =
            compute_with_thinking(Some(131_072), Some(4_096), None, Some(4_096), 0.10).unwrap();
        assert_eq!(off.reasoning_reserve, 0, "thinking off reserves nothing");
    }

    #[test]
    fn missing_or_zero_window_is_refused() {
        assert_eq!(
            compute(None, None, Some(ReasoningLevel::Medium), 0.10),
            Err(BudgetError::NoContextWindow)
        );
        assert_eq!(
            compute(Some(0), None, Some(ReasoningLevel::Medium), 0.10),
            Err(BudgetError::NoContextWindow)
        );
    }

    #[test]
    fn a_large_configured_output_is_capped_by_the_window() {
        // 4,000 tokens of output would leave a 4k window almost nothing; the
        // cap (1/8 of the window) keeps room for input (D-058).
        let small = compute(Some(4_096), Some(4_000), Some(ReasoningLevel::Low), 0.10).unwrap();
        assert_eq!(small.output_reserve, 512);
        assert_eq!(small.reasoning_reserve, 64);
        assert!(small.input_budget > 3_000);
        let large = compute(Some(131_072), Some(4_096), None, 0.10).unwrap();
        assert_eq!(large.output_reserve, 4_096, "under the cap it is kept");
    }

    #[test]
    fn thinking_scales_with_the_window_up_to_the_level_cap() {
        // EXP-1's two windows at reasoning High with 4,096 output tokens.
        let small = compute(Some(32_768), Some(4_096), Some(ReasoningLevel::High), 0.10).unwrap();
        assert_eq!(small.reasoning_reserve, 4_096);
        assert_eq!(small.reserve, 8_192);
        assert_eq!(small.input_budget, 22_118);
        let large = compute(Some(131_072), Some(4_096), Some(ReasoningLevel::High), 0.10).unwrap();
        assert_eq!(large.reasoning_reserve, 8_192);
        assert_eq!(large.reserve, 12_288);
        assert_eq!(large.input_budget, 106_905, "the 128k budget is unchanged");
        assert_eq!(ReasoningLevel::Medium.allowance_for(32_768), 2_048);
        assert_eq!(ReasoningLevel::Medium.allowance_for(16_384), 1_024);
        assert_eq!(ReasoningLevel::Low.allowance_for(16_384), 256);
    }

    #[test]
    fn a_full_margin_is_refused_with_its_own_reason() {
        assert_eq!(
            compute(Some(32_768), None, None, 1.0),
            Err(BudgetError::MarginLeavesNoRoom {
                margin_percent: 100
            })
        );
        let none = compute(Some(32_768), Some(1_000), None, 0.0).unwrap();
        assert_eq!(none.input_budget, 31_768);
    }

    #[test]
    fn warnings_cover_small_windows_and_overhead() {
        let tiny = compute(Some(4_096), Some(512), None, 0.10).unwrap();
        assert!(profile_warnings(&tiny, 3)[0].contains("below the supported minimum"));
        let ok = compute(Some(32_768), None, Some(ReasoningLevel::Medium), 0.10).unwrap();
        assert!(profile_warnings(&ok, 3).is_empty());
        assert_eq!(profile_warnings(&ok, ok.input_budget).len(), 1);
    }
}
