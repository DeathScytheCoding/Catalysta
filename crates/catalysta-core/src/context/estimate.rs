//! Token estimation (`CX-8`).
//!
//! The approximation is `cl100k_base` (through `tiktoken-rs`) plus the OpenAI
//! chat-format overhead: 4 tokens per message and 3 to prime the reply. The
//! result is *raw*; [`super::calibration`] scales it to the endpoint's own count.

use std::sync::OnceLock;

use tiktoken_rs::CoreBPE;

/// Tokens each chat message adds on top of its content (role and separators).
pub const MESSAGE_OVERHEAD: u32 = 4;

/// Tokens every request adds to prime the assistant's reply.
pub const REQUEST_OVERHEAD: u32 = 3;

fn tokenizer() -> &'static CoreBPE {
    static BPE: OnceLock<CoreBPE> = OnceLock::new();
    BPE.get_or_init(|| tiktoken_rs::cl100k_base().expect("cl100k_base tokenizer data is bundled"))
}

/// Text up to this size is counted in one call.
const DIRECT_COUNT_BYTES: usize = 4 * 1024;
/// An unbroken run of one character class longer than this is counted in
/// pieces of this size (K-029).
const RUN_PIECE_BYTES: usize = 128;

/// Raw token count of `text`. Special-token text is counted as ordinary text.
///
/// The tokenizer's cost grows with the square of an unbroken run of one
/// character class (a long run of spaces, letters, or punctuation is one
/// pre-token to it; K-029). Such runs are counted in pieces of
/// [`RUN_PIECE_BYTES`]; everything else is counted as it is, so ordinary text
/// gets its exact count and a long run gets a count within a token or so per
/// piece (never fewer tokens in practice, so the guard stays conservative).
pub fn text_tokens(text: &str) -> u32 {
    if text.len() <= DIRECT_COUNT_BYTES {
        return count(text);
    }
    let mut total = 0u32;
    let mut segment_start = 0;
    for (start, end) in long_runs(text) {
        // Everything before the run is counted whole, up to the run's start.
        total = total.saturating_add(count(&text[segment_start..start]));
        let mut piece = start;
        while piece < end {
            let next = floor_boundary(text, (piece + RUN_PIECE_BYTES).min(end))
                .max(ceil_boundary(text, piece + 1));
            total = total.saturating_add(count(&text[piece..next]));
            piece = next;
        }
        segment_start = end;
    }
    total.saturating_add(count(&text[segment_start..]))
}

fn count(text: &str) -> u32 {
    if text.is_empty() {
        0
    } else {
        tokenizer().encode_ordinary(text).len() as u32
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Space,
    Letter,
    Digit,
    Other,
}

fn class(c: char) -> Class {
    if c.is_whitespace() {
        Class::Space
    } else if c.is_alphabetic() {
        Class::Letter
    } else if c.is_numeric() {
        Class::Digit
    } else {
        Class::Other
    }
}

/// Byte ranges of runs of one class (digits excepted: the tokenizer splits
/// them every three) longer than [`RUN_PIECE_BYTES`].
fn long_runs(text: &str) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut run_start = 0;
    let mut run_class = None;
    for (i, c) in text.char_indices() {
        let k = class(c);
        if Some(k) != run_class {
            if let Some(prev) = run_class {
                if prev != Class::Digit && i - run_start > RUN_PIECE_BYTES {
                    runs.push((run_start, i));
                }
            }
            run_start = i;
            run_class = Some(k);
        }
    }
    if let Some(prev) = run_class {
        if prev != Class::Digit && text.len() - run_start > RUN_PIECE_BYTES {
            runs.push((run_start, text.len()));
        }
    }
    runs
}

fn floor_boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn ceil_boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at += 1;
    }
    at
}

/// Raw estimate of one request message with this content.
pub fn item_tokens(content: &str) -> u32 {
    text_tokens(content) + MESSAGE_OVERHEAD
}

/// Raw estimate of a request made of messages with these per-item estimates.
pub fn request_tokens(item_estimates: impl IntoIterator<Item = u32>) -> u32 {
    item_estimates
        .into_iter()
        .fold(REQUEST_OVERHEAD, |total, item| total.saturating_add(item))
}

/// Raw estimate of the tool definitions offered with a request: the servers
/// render them into the prompt, so they count like text.
pub fn tools_tokens(tools: &[serde_json::Value]) -> u32 {
    if tools.is_empty() {
        0
    } else {
        text_tokens(&serde_json::Value::Array(tools.to_vec()).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_known_text() {
        assert_eq!(text_tokens(""), 0);
        assert_eq!(text_tokens("hello world"), 2);
        assert_eq!(item_tokens("hello world"), 2 + MESSAGE_OVERHEAD);
    }

    #[test]
    fn special_token_text_does_not_panic() {
        assert!(text_tokens("<|endoftext|> and <|im_start|>") > 0);
    }

    #[test]
    fn tool_definitions_count_only_when_offered() {
        assert_eq!(tools_tokens(&[]), 0);
        let tool = serde_json::json!({"type": "function", "function": {"name": "read_file"}});
        assert!(tools_tokens(&[tool]) > 5);
    }

    #[test]
    fn request_adds_priming_overhead() {
        assert_eq!(request_tokens([]), REQUEST_OVERHEAD);
        assert_eq!(request_tokens([10, 5]), 15 + REQUEST_OVERHEAD);
    }
    #[test]
    fn ordinary_text_counts_exactly_at_any_size() {
        let prose = "The quick brown fox jumps over the lazy dog. ".repeat(400);
        assert!(prose.len() > DIRECT_COUNT_BYTES);
        assert_eq!(text_tokens(&prose), count(&prose));
    }

    #[test]
    fn long_single_class_runs_cost_about_as_much_as_prose() {
        // K-029: 32 KB of spaces took about 3.8 s counted whole, against 29 ms
        // for 32 KB of prose. Pieces make every run cost about what prose does.
        count("warm up the tokenizer");
        let size = 64 * 1024;
        let prose = "The quick brown fox jumps over the lazy dog. ".repeat(size / 45);
        let started = std::time::Instant::now();
        text_tokens(&prose);
        let prose_time = started.elapsed();
        for run in [" ".repeat(size), "a".repeat(size), "=".repeat(size)] {
            let text = format!("fn main() {{}}\n{run}\nend");
            let started = std::time::Instant::now();
            let tokens = text_tokens(&text);
            let elapsed = started.elapsed();
            assert!(
                elapsed < prose_time * 5 + std::time::Duration::from_millis(50),
                "{:?} took {elapsed:?}; prose took {prose_time:?}",
                &run[..1]
            );
            // Never fewer tokens than the pieces of the run alone.
            let pieces = (run.len() / RUN_PIECE_BYTES) as u32;
            let piece = count(&run[..RUN_PIECE_BYTES]);
            assert!(tokens >= piece * pieces, "{tokens} < {}", piece * pieces);
        }
    }

    #[test]
    fn multibyte_runs_split_on_char_boundaries() {
        let text = "é".repeat(5_000);
        assert!(text_tokens(&text) > 0);
    }
}
