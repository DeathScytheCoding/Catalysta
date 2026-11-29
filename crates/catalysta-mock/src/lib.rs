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
}
