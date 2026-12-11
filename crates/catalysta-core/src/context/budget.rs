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

/// How much the model may reason, which sets the reasoning allowance in `R`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningLevel {
    Off,
    Low,
    #[default]
    Medium,
    High,
}

impl ReasoningLevel {
    /// The `reasoning_effort` value sent to the server (D-034). Off sends
    /// nothing: there is no standard "off" value, and many servers reject one.
    pub fn effort(self) -> Option<&'static str> {
        match self {
            ReasoningLevel::Off => None,
            ReasoningLevel::Low => Some("low"),
            ReasoningLevel::Medium => Some("medium"),
            ReasoningLevel::High => Some("high"),
        }
    }

    /// Tokens reserved for reasoning at this level (decision D-030).
    pub fn allowance(self) -> u32 {
        match self {
            ReasoningLevel::Off => 0,
            ReasoningLevel::Low => 512,
            ReasoningLevel::Medium => 2_048,
            ReasoningLevel::High => 8_192,
        }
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

/// Compute the budget for a model.
pub fn compute(
    window: Option<u32>,
    max_output_tokens: Option<u32>,
    reasoning: ReasoningLevel,
    margin: f64,
) -> Result<Budget, BudgetError> {
    let window = window
        .filter(|w| *w > 0)
        .ok_or(BudgetError::NoContextWindow)?;
    let output_reserve =
        max_output_tokens.unwrap_or_else(|| (window / 4).min(DEFAULT_OUTPUT_RESERVE_CAP));
    let reasoning_reserve = reasoning.allowance();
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
        let budget = compute(Some(32_768), Some(2_000), ReasoningLevel::Low, 0.10).unwrap();
        assert_eq!(budget.reserve, 2_512);
        assert_eq!(budget.input_budget, ((32_768 - 2_512) as f64 * 0.9) as u32);
    }

    #[test]
    fn default_output_reserve_is_a_quarter_capped() {
        let small = compute(Some(8_192), None, ReasoningLevel::Off, 0.10).unwrap();
        assert_eq!(small.output_reserve, 2_048);
        let large = compute(Some(131_072), None, ReasoningLevel::Off, 0.10).unwrap();
        assert_eq!(large.output_reserve, DEFAULT_OUTPUT_RESERVE_CAP);
    }

    #[test]
    fn missing_or_zero_window_is_refused() {
        assert_eq!(
            compute(None, None, ReasoningLevel::Medium, 0.10),
            Err(BudgetError::NoContextWindow)
        );
        assert_eq!(
            compute(Some(0), None, ReasoningLevel::Medium, 0.10),
            Err(BudgetError::NoContextWindow)
        );
    }

    #[test]
    fn reserve_at_or_over_the_window_is_refused() {
        assert!(matches!(
            compute(Some(4_096), Some(4_000), ReasoningLevel::Low, 0.10),
            Err(BudgetError::ReserveExceedsWindow { .. })
        ));
    }

    #[test]
    fn a_full_margin_is_refused_with_its_own_reason() {
        assert_eq!(
            compute(Some(32_768), None, ReasoningLevel::Off, 1.0),
            Err(BudgetError::MarginLeavesNoRoom {
                margin_percent: 100
            })
        );
        let none = compute(Some(32_768), Some(1_000), ReasoningLevel::Off, 0.0).unwrap();
        assert_eq!(none.input_budget, 31_768);
    }

    #[test]
    fn warnings_cover_small_windows_and_overhead() {
        let tiny = compute(Some(4_096), Some(512), ReasoningLevel::Off, 0.10).unwrap();
        assert!(profile_warnings(&tiny, 3)[0].contains("below the supported minimum"));
        let ok = compute(Some(32_768), None, ReasoningLevel::Medium, 0.10).unwrap();
        assert!(profile_warnings(&ok, 3).is_empty());
        assert_eq!(profile_warnings(&ok, ok.input_budget).len(), 1);
    }
}
