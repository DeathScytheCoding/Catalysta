//! Ingestion caps for tool results (`TL-4`, `CX-5`(a), `CX-5b`).
//!
//! A result longer than the cap keeps its head and tail with an elision marker
//! between them, and the full text goes to the [`BlobStore`] under a handle.
//! The cap is `min(8k tokens, 10% of InputBudget)`. Every EXP-1 arm shares it:
//! it is tool behavior, not context handling (spec §6.10, D-041).

use anyhow::Result;

use super::blob::BlobStore;
use super::ToolResult;
use crate::context::estimate::text_tokens;

/// The absolute ceiling on one tool result, in tokens.
pub const MAX_CAP_TOKENS: u32 = 8_000;
/// The cap never goes below this, however small the budget.
pub const MIN_CAP_TOKENS: u32 = 256;
/// Tokens kept free for the elision marker.
const MARKER_TOKENS: u32 = 80;

/// The cap for one tool result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IngestionCap {
    pub max_tokens: u32,
}

impl IngestionCap {
    /// `min(8k, 10% of input_budget)`, at least [`MIN_CAP_TOKENS`].
    pub fn for_budget(input_budget: u32) -> Self {
        Self {
            max_tokens: (input_budget / 10).clamp(MIN_CAP_TOKENS, MAX_CAP_TOKENS),
        }
    }
}

/// Cap `result`'s content. `label` names the source for the marker, for
/// example `read_file src/lib.rs`.
pub fn apply(
    mut result: ToolResult,
    label: &str,
    cap: IngestionCap,
    blobs: &dyn BlobStore,
) -> Result<ToolResult> {
    let total = text_tokens(&result.content);
    if total <= cap.max_tokens {
        return Ok(result);
    }
    let handle = blobs.put_blob(&result.content)?;
    let keep = cap.max_tokens.saturating_sub(MARKER_TOKENS);
    let head = prefix_within(&result.content, keep * 3 / 5);
    let rest = &result.content[head.len()..];
    let tail = suffix_within(rest, keep - text_tokens(head));
    let shown = text_tokens(head) + text_tokens(tail);
    let marker = format!(
        "\n[elided: tool output, {label}, {} of {} tokens not shown, handle={handle}; \
         narrow the request (a line range, a more specific pattern, less output) to see the rest]\n",
        group(total.saturating_sub(shown)),
        group(total)
    );
    result.content = format!("{head}{marker}{tail}");
    result.truncated = true;
    result.handle = Some(handle);
    Ok(result)
}

/// The longest prefix of `text` within `max_tokens`, cut at a line end when
/// that keeps at least half of it.
fn prefix_within(text: &str, max_tokens: u32) -> &str {
    let cut = longest_fit(text, max_tokens, false);
    let prefix = &text[..cut];
    match prefix.rfind('\n') {
        Some(nl) if nl + 1 >= cut / 2 => &prefix[..=nl],
        _ => prefix,
    }
}

/// The longest suffix of `text` within `max_tokens`, starting after a line
/// end when that keeps at least half of it.
fn suffix_within(text: &str, max_tokens: u32) -> &str {
    let len = longest_fit(text, max_tokens, true);
    let suffix = &text[text.len() - len..];
    match suffix.find('\n') {
        Some(nl) if suffix.len() - (nl + 1) >= len / 2 => &suffix[nl + 1..],
        _ => suffix,
    }
}

/// The largest byte length on a char boundary such that the prefix (or, with
/// `from_end`, the suffix) of `text` of that length is within `max_tokens`,
/// by binary search over the char boundaries.
fn longest_fit(text: &str, max_tokens: u32, from_end: bool) -> usize {
    let mut lengths: Vec<usize> = text
        .char_indices()
        .map(|(i, _)| if from_end { text.len() - i } else { i })
        .chain([if from_end { 0 } else { text.len() }])
        .collect();
    lengths.sort_unstable();
    let piece = |n: usize| {
        if from_end {
            &text[text.len() - n..]
        } else {
            &text[..n]
        }
    };
    let (mut lo, mut hi) = (0usize, lengths.len() - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if text_tokens(piece(lengths[mid])) <= max_tokens {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lengths[lo]
}

/// `12345` → `12,345`.
fn group(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::MemoryLedgerStore;

    fn big_output(lines: usize) -> String {
        (0..lines)
            .map(|i| {
                format!(
                    "line {i}: some log output with words and numbers {}\n",
                    i * 7
                )
            })
            .collect()
    }

    #[test]
    fn the_cap_follows_the_budget_within_its_bounds() {
        assert_eq!(IngestionCap::for_budget(200_000).max_tokens, 8_000);
        assert_eq!(IngestionCap::for_budget(25_000).max_tokens, 2_500);
        assert_eq!(IngestionCap::for_budget(1_000).max_tokens, 256);
    }

    #[test]
    fn short_results_are_unchanged() {
        let store = MemoryLedgerStore::default();
        let result = ToolResult::ok("small");
        let capped = apply(
            result.clone(),
            "t",
            IngestionCap { max_tokens: 256 },
            &store,
        )
        .unwrap();
        assert_eq!(capped, result);
    }

    #[test]
    fn long_results_keep_head_and_tail_within_the_cap() {
        let store = MemoryLedgerStore::default();
        let full = big_output(2_000);
        let cap = IngestionCap { max_tokens: 1_000 };
        let capped = apply(
            ToolResult::ok(full.clone()),
            "run_command cargo test",
            cap,
            &store,
        )
        .unwrap();
        assert!(capped.truncated);
        assert!(
            text_tokens(&capped.content) <= cap.max_tokens,
            "within the cap"
        );
        assert!(capped.content.starts_with("line 0:"));
        assert!(capped.content.trim_end().ends_with("13993"));
        assert!(capped
            .content
            .contains("[elided: tool output, run_command cargo test,"));
        let handle = capped.handle.clone().unwrap();
        assert!(capped.content.contains(&handle));
        assert_eq!(store.get_blob(&handle).unwrap().unwrap(), full);
    }

    #[test]
    fn a_single_huge_line_and_multibyte_text_are_cut_on_char_boundaries() {
        let store = MemoryLedgerStore::default();
        let full = "é漢字🙂".repeat(5_000);
        let cap = IngestionCap { max_tokens: 300 };
        let capped = apply(ToolResult::ok(full), "read_file min.js", cap, &store).unwrap();
        assert!(text_tokens(&capped.content) <= cap.max_tokens);
        assert!(capped.content.starts_with('é'));
        assert!(capped.content.ends_with('🙂'));
    }

    #[test]
    fn errors_are_capped_too() {
        let store = MemoryLedgerStore::default();
        let result = ToolResult::error(super::super::ErrorKind::NonZeroExit, big_output(2_000));
        let capped = apply(
            result,
            "run_command x",
            IngestionCap { max_tokens: 400 },
            &store,
        )
        .unwrap();
        assert!(!capped.ok);
        assert!(capped.truncated);
    }

    #[test]
    fn groups_thousands() {
        assert_eq!(group(0), "0");
        assert_eq!(group(999), "999");
        assert_eq!(group(4_812), "4,812");
        assert_eq!(group(1_234_567), "1,234,567");
    }
}
