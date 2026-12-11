//! Deterministic, OpenAI-compatible mock model endpoint.
//!
//! This crate exists purely as test support for the Catalysta provider
//! implementation. It serves a small, fixed set of OpenAI-compatible responses
//! so that provider connectivity, model discovery, and error handling can be
//! exercised without a running local model server.
//!
//! The endpoint deliberately mirrors the subset of the OpenAI-compatible
//! `/v1/models` contract that the [`catalysta_core::provider`] implementation
//! consumes in this sprint. It is not a production dependency of the core.

pub mod script;

use serde::{Deserialize, Serialize};

/// The model identifiers served by the mock endpoint.
pub const MOCK_MODELS: &[&str] = &["gpt-4o", "llama-3", "llava-1.5"];

/// The context-window size (in tokens) reported for every mock model.
pub const MOCK_CONTEXT_WINDOW: u32 = 128_000;

/// A single model entry as returned by the OpenAI-compatible `/v1/models` list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockModelEntry {
    /// The model identifier.
    pub id: String,
    /// The object type. OpenAI-compatible endpoints return `model` here.
    #[serde(default = "object_type")]
    pub object: String,
    /// The owning organization / app, for realism.
    #[serde(default = "owner")]
    pub owned_by: String,
}

fn object_type() -> String {
    "model".to_string()
}

fn owner() -> String {
    "catalysta-mock".to_string()
}

/// The `/v1/models` response envelope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockModelList {
    /// The object type of the list itself.
    #[serde(default = "list_object_type")]
    pub object: String,
    /// The individual model entries.
    pub data: Vec<MockModelEntry>,
}

fn list_object_type() -> String {
    "list".to_string()
}

/// Build the deterministic `/v1/models` response body for every mock model.
pub fn model_list_body() -> String {
    let list = MockModelList {
        object: list_object_type(),
        data: MOCK_MODELS
            .iter()
            .map(|id| MockModelEntry {
                id: (*id).to_string(),
                object: object_type(),
                owned_by: owner(),
            })
            .collect(),
    };
    serde_json::to_string(&list).expect("mock model list serializes")
}

/// Build the `/v1/models` response body for a single model by identifier.
pub fn model_detail_body(id: &str) -> String {
    let entry = MockModelEntry {
        id: id.to_string(),
        object: object_type(),
        owned_by: owner(),
    };
    serde_json::to_string(&entry).expect("mock model detail serializes")
}

/// The `context_window` value returned for a mock chat completion.
pub const MOCK_COMPLETION_CONTEXT_WINDOW: u32 = MOCK_CONTEXT_WINDOW;

/// A single streamed delta used by [`chat_completion_stream_body`].
pub const STREAM_WORDS: &[&str] = &[
    "This",
    "is",
    "a",
    "deterministic",
    "mock",
    "streamed",
    "completion",
    "for",
    "testing",
    ".",
];

/// Completion tokens the mock reports for every streamed reply.
pub const STREAM_COMPLETION_TOKENS: u32 = 13;

/// The mock's own, exact prompt-token count for a chat request (Sprint 4).
///
/// Deliberately *not* the app's tokenizer: one token per 4 characters of
/// content (rounded up), 4 per message, 3 per request, then scaled by `skew` to
/// imitate a server whose tokenizer differs. This is the "true" count the
/// zero-overflow tests measure against, so the app's guard is never checked
/// against its own estimate (AC-CX-1).
pub fn count_prompt_tokens(messages: &[serde_json::Value], skew: f64) -> u32 {
    count_prompt_tokens_with_code_skew(messages, skew, 1.0)
}

/// [`count_prompt_tokens`], with messages that contain a fenced code block
/// counted `code_skew` times higher again: a tokenizer whose ratio to the
/// app's depends on the content.
pub fn count_prompt_tokens_with_code_skew(
    messages: &[serde_json::Value],
    skew: f64,
    code_skew: f64,
) -> u32 {
    let base: f64 = messages
        .iter()
        .map(|message| {
            let content = message
                .get("content")
                .and_then(|c| c.as_str())
                .unwrap_or_default();
            // Tool calls are part of the prompt too: their names and arguments.
            let calls: usize = message
                .get("tool_calls")
                .and_then(|c| c.as_array())
                .into_iter()
                .flatten()
                .map(|call| {
                    call.get("function")
                        .map(|f| f.to_string().chars().count())
                        .unwrap_or(0)
                })
                .sum();
            let chars = (content.chars().count() + calls) as u32;
            let tokens = f64::from(chars.div_ceil(4) + 4);
            if content.contains("```") {
                tokens * code_skew
            } else {
                tokens
            }
        })
        .sum::<f64>()
        + 3.0;
    (base * skew).ceil() as u32
}

/// The mock's true prompt-token count for a whole chat request: the messages
/// (with their tool calls) plus the offered tool definitions, which servers
/// render into the prompt.
pub fn count_request_tokens(request: &serde_json::Value, skew: f64, code_skew: f64) -> u32 {
    let messages = request
        .get("messages")
        .and_then(|m| m.as_array())
        .cloned()
        .unwrap_or_default();
    let tools = request
        .get("tools")
        .filter(|t| t.as_array().is_some_and(|a| !a.is_empty()))
        .map(|t| ((t.to_string().chars().count() as u32).div_ceil(4) as f64 * skew).ceil() as u32)
        .unwrap_or(0);
    count_prompt_tokens_with_code_skew(&messages, skew, code_skew) + tools
}

/// The OpenAI-style error body for a request over the context window.
pub fn context_overflow_body(window: u32, requested: u32) -> String {
    serde_json::json!({
        "error": {
            "message": format!(
                "This model's maximum context length is {window} tokens. However, you requested {requested} tokens. Please reduce the length of the messages."
            ),
            "type": "invalid_request_error",
            "code": "context_length_exceeded",
        }
    })
    .to_string()
}

/// The error body for a server that does not accept `stream_options`.
pub fn stream_options_rejected_body() -> String {
    unrecognized_argument_body("stream_options")
}

/// The OpenAI-style error body for an unsupported request field.
pub fn unrecognized_argument_body(field: &str) -> String {
    serde_json::json!({
        "error": {
            "message": format!("Unrecognized request argument supplied: {field}"),
            "type": "invalid_request_error",
        }
    })
    .to_string()
}

/// The `usage` block for a reply, given the reported prompt tokens.
pub fn usage_block(prompt_tokens: u32) -> serde_json::Value {
    serde_json::json!({
        "prompt_tokens": prompt_tokens,
        "completion_tokens": STREAM_COMPLETION_TOKENS,
        "total_tokens": prompt_tokens + STREAM_COMPLETION_TOKENS,
    })
}

/// The `data: [DONE]` sentinel line, matching the SSE transport contract.
pub const STREAM_DONE_LINE: &str = "data: [DONE]\n";

/// Build a deterministic OpenAI-compatible chat-completion response body.
///
/// The response includes a normal assistant message and a `usage` block so that
/// the provider's normalized response parsing can be exercised.
pub fn chat_completion_body(prompt_tokens: u32, completion_tokens: u32) -> String {
    let body = serde_json::json!({
        "id": "chatcmpl-mock",
        "object": "chat.completion",
        "created": 0,
        "model": "mock-model",
        "choices": [
            {
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "This is a deterministic mock completion.",
                },
                "finish_reason": "stop",
            }
        ],
        "usage": {
            "prompt_tokens": prompt_tokens,
            "completion_tokens": completion_tokens,
            "total_tokens": prompt_tokens + completion_tokens,
        },
    });
    serde_json::to_string(&body).expect("mock chat completion serializes")
}

/// Build a deterministic, OpenAI-compatible streamed chat-completion body.
///
/// The body is a Server-Sent Events payload: one `data:` line per token, each
/// carrying a minimal `choices[].delta.content` chunk, followed by a final
/// `data: [DONE]` line. This mirrors the wire contract the streaming provider
/// consumes, so contract tests can assert on per-token ordering and the
/// `[DONE]` sentinel.
///
/// The final chunk carries the `usage` block and a `finish_reason` so the
/// provider's usage parsing and reasoning separation can be exercised from a
/// single deterministic source.
///
/// Real endpoints interleave non-data SSE lines with the payload, so the body
/// also carries a leading comment, a `retry:` field, per-chunk `event:`/`id:`
/// fields, and a mid-stream comment heartbeat (K-017). A conforming consumer
/// must ignore all of them.
///
/// `usage_prompt_tokens` is the prompt count to report; `None` omits usage, as
/// servers do when it was not requested.
pub fn chat_completion_stream_body(usage_prompt_tokens: Option<u32>) -> String {
    let mut out = String::new();
    out.push_str(
        ": keep-alive
",
    );
    out.push_str(
        "retry: 5000
",
    );
    for (index, word) in STREAM_WORDS.iter().enumerate() {
        if index == STREAM_WORDS.len() / 2 {
            out.push_str(
                ": heartbeat
",
            );
        }
        out.push_str(
            "event: message
",
        );
        out.push_str(&format!(
            "id: {index}
"
        ));
        let chunk = serde_json::json!({
            "id": "chatcmpl-mock",
            "object": "chat.completion.chunk",
            "choices": [
                {
                    "index": 0,
                    "delta": { "content": word },
                    "finish_reason": null,
                }
            ],
        });
        out.push_str("data: ");
        out.push_str(&chunk.to_string());
        out.push('\n');
    }
    // The final chunk carries the finish reason and, if requested, usage.
    let mut final_chunk = serde_json::json!({
        "id": "chatcmpl-mock",
        "object": "chat.completion.chunk",
        "choices": [
            {
                "index": 0,
                "delta": {},
                "finish_reason": "stop",
            }
        ],
    });
    if let Some(prompt_tokens) = usage_prompt_tokens {
        final_chunk["usage"] = usage_block(prompt_tokens);
    }
    out.push_str("data: ");
    out.push_str(&final_chunk.to_string());
    out.push('\n');
    out.push_str(STREAM_DONE_LINE);
    out
}

/// One tool call the mock streams with `--tool-calls`: `(id, function name,
/// argument fragments)`. Joined, each call's fragments form valid JSON; split,
/// they cut through keys and strings the way real servers do.
pub const STREAM_TOOL_CALLS: &[(&str, &str, &[&str])] = &[
    (
        "call_mock_0",
        "read_file",
        &["{\"pa", "th\": \"src/", "lib.rs\"}"],
    ),
    (
        "call_mock_1",
        "list_dir",
        &["{\"path\":", " \".\", \"depth\": 2}"],
    ),
];

/// Build a deterministic streamed chat completion that requests two parallel
/// tool calls instead of answering in text.
///
/// Mirrors the OpenAI wire contract: each call's first fragment carries its
/// `index`, `id`, `type`, and `function.name`; later fragments carry only the
/// `index` and a piece of `function.arguments`. Fragments of the two calls are
/// interleaved, and the final chunk has `finish_reason: "tool_calls"` and usage.
pub fn chat_completion_tool_call_stream_body(usage_prompt_tokens: Option<u32>) -> String {
    let mut out = String::new();
    let mut push = |delta: serde_json::Value, finish: Option<&str>| {
        let chunk = serde_json::json!({
            "id": "chatcmpl-mock-tools",
            "object": "chat.completion.chunk",
            "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }],
        });
        out.push_str("data: ");
        out.push_str(&chunk.to_string());
        out.push('\n');
    };
    push(
        serde_json::json!({ "role": "assistant", "content": null }),
        None,
    );
    for (index, (id, name, _)) in STREAM_TOOL_CALLS.iter().enumerate() {
        push(
            serde_json::json!({ "tool_calls": [{
                "index": index,
                "id": id,
                "type": "function",
                "function": { "name": name, "arguments": "" },
            }]}),
            None,
        );
    }
    let longest = STREAM_TOOL_CALLS
        .iter()
        .map(|(_, _, parts)| parts.len())
        .max()
        .unwrap_or(0);
    for step in 0..longest {
        for (index, (_, _, parts)) in STREAM_TOOL_CALLS.iter().enumerate() {
            if let Some(part) = parts.get(step) {
                push(
                    serde_json::json!({ "tool_calls": [{
                        "index": index,
                        "function": { "arguments": part },
                    }]}),
                    None,
                );
            }
        }
    }
    let mut final_chunk = serde_json::json!({
        "id": "chatcmpl-mock-tools",
        "object": "chat.completion.chunk",
        "choices": [{ "index": 0, "delta": {}, "finish_reason": "tool_calls" }],
    });
    if let Some(prompt_tokens) = usage_prompt_tokens {
        final_chunk["usage"] = usage_block(prompt_tokens);
    }
    out.push_str("data: ");
    out.push_str(&final_chunk.to_string());
    out.push('\n');
    out.push_str(STREAM_DONE_LINE);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_list_contains_all_mock_models() {
        let body = model_list_body();
        for model in MOCK_MODELS {
            let needle = format!("\"id\":\"{model}\"");
            assert!(body.contains(needle.as_str()), "missing {model} in {body}");
        }
    }

    #[test]
    fn model_list_uses_openai_shape() {
        let body = model_list_body();
        assert!(body.contains("\"object\":\"list\""));
        assert!(body.contains("\"object\":\"model\""));
    }

    #[test]
    fn chat_completion_includes_usage_and_message() {
        let body = chat_completion_body(10, 20);
        assert!(body.contains("\"role\":\"assistant\""));
        assert!(body.contains("\"prompt_tokens\":10"));
        assert!(body.contains("\"completion_tokens\":20"));
        assert!(body.contains("\"total_tokens\":30"));
    }

    #[test]
    fn model_detail_matches_single_entry() {
        let body = model_detail_body("llama-3");
        assert!(body.contains("\"id\":\"llama-3\""));
        assert!(body.contains("\"object\":\"model\""));
        assert!(!body.contains("\"data\""));
    }

    #[test]
    fn stream_body_emits_one_data_line_per_word() {
        let body = chat_completion_stream_body(Some(7));
        let data_lines: Vec<&str> = body
            .lines()
            .filter(|line| line.starts_with("data: ") && !line.contains("[DONE]"))
            .collect();
        assert_eq!(
            data_lines.len(),
            STREAM_WORDS.len() + 1,
            "tokens plus the usage chunk"
        );
    }

    #[test]
    fn stream_body_includes_comment_and_field_lines() {
        let body = chat_completion_stream_body(Some(7));
        assert!(body.lines().any(|line| line.starts_with(':')));
        for field in ["event: ", "id: ", "retry: "] {
            assert!(
                body.lines().any(|line| line.starts_with(field)),
                "missing {field:?} lines"
            );
        }
    }

    #[test]
    fn stream_body_ends_with_done_sentinel() {
        let body = chat_completion_stream_body(Some(7));
        assert!(body.ends_with(STREAM_DONE_LINE));
    }

    #[test]
    fn stream_body_reassembles_expected_text() {
        let body = chat_completion_stream_body(Some(7));
        let words: Vec<String> = body
            .lines()
            .filter(|line| line.starts_with("data: ") && !line.contains("[DONE]"))
            .map(|line| line["data: ".len()..].to_string())
            .collect();
        // The first N lines are per-token content chunks; each delta carries one word.
        let joined: String = words
            .iter()
            .take(STREAM_WORDS.len())
            .map(|json| {
                let value: serde_json::Value = serde_json::from_str(json).unwrap();
                value["choices"][0]["delta"]["content"]
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(joined, STREAM_WORDS.concat());
    }

    #[test]
    fn tool_call_body_fragments_join_into_valid_json() {
        let body = chat_completion_tool_call_stream_body(Some(9));
        assert!(body.ends_with(STREAM_DONE_LINE));
        assert!(body.contains("\"finish_reason\":\"tool_calls\""));
        for (_, _, parts) in STREAM_TOOL_CALLS {
            let joined = parts.concat();
            serde_json::from_str::<serde_json::Value>(&joined).expect("fragments join to JSON");
            assert!(
                serde_json::from_str::<serde_json::Value>(parts[0]).is_err(),
                "the first fragment alone must be partial JSON"
            );
        }
    }

    #[test]
    fn stream_body_final_chunk_carries_usage() {
        let body = chat_completion_stream_body(Some(7));
        assert!(body.contains("\"prompt_tokens\":7"));
        assert!(body.contains("\"completion_tokens\":13"));
        assert!(body.contains("\"total_tokens\":20"));
        assert!(!chat_completion_stream_body(None).contains("usage"));
    }

    #[test]
    fn prompt_count_is_chars_over_four_plus_overhead_times_skew() {
        let messages = vec![
            serde_json::json!({"role": "user", "content": "12345678"}),
            serde_json::json!({"role": "assistant", "content": "123"}),
        ];
        // (2 + 4) + (1 + 4) + 3 = 14
        assert_eq!(count_prompt_tokens(&messages, 1.0), 14);
        assert_eq!(count_prompt_tokens(&messages, 1.5), 21);
    }

    #[test]
    fn tool_calls_and_tool_definitions_are_counted() {
        let plain = serde_json::json!({"messages": [{"role": "user", "content": "abcd"}]});
        let base = count_request_tokens(&plain, 1.0, 1.0);
        assert_eq!(base, 1 + 4 + 3);
        let with_call = serde_json::json!({"messages": [
            {"role": "user", "content": "abcd"},
            {"role": "assistant", "content": null, "tool_calls": [
                {"id": "c", "type": "function", "function": {"name": "read_file", "arguments": "{}"}}
            ]}
        ]});
        assert!(count_request_tokens(&with_call, 1.0, 1.0) > base + 4);
        let with_tools = serde_json::json!({
            "messages": [{"role": "user", "content": "abcd"}],
            "tools": [{"type": "function", "function": {"name": "read_file"}}]
        });
        assert!(count_request_tokens(&with_tools, 1.0, 1.0) > base);
        let empty_tools =
            serde_json::json!({"messages": [{"role": "user", "content": "abcd"}], "tools": []});
        assert_eq!(count_request_tokens(&empty_tools, 1.0, 1.0), base);
    }

    #[test]
    fn code_skew_applies_only_to_messages_with_a_code_block() {
        let prose = serde_json::json!({"role": "user", "content": "abcdefgh"});
        let code = serde_json::json!({"role": "user", "content": "```\nab\n```"});
        assert_eq!(
            count_prompt_tokens_with_code_skew(std::slice::from_ref(&prose), 1.0, 2.0),
            count_prompt_tokens(std::slice::from_ref(&prose), 1.0)
        );
        // 12 chars: 3 + 4 per message, doubled, plus 3 per request.
        assert_eq!(count_prompt_tokens_with_code_skew(&[code], 1.0, 2.0), 17);
    }

    #[test]
    fn overflow_body_uses_the_openai_code() {
        assert!(context_overflow_body(100, 120).contains("context_length_exceeded"));
    }
}
