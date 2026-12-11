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

/// Raw token count of `text`. Special-token text is counted as ordinary text.
pub fn text_tokens(text: &str) -> u32 {
    tokenizer().encode_ordinary(text).len() as u32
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
}
