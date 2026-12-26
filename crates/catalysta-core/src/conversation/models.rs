//! Normalized conversation data types.
//!
//! These are the internal, provider-agnostic types the rest of Catalysta uses.
//! Provider-specific request/response JSON is translated into these types at the
//! provider boundary (see [`crate::provider`]). Keeping them independent of any
//! provider's JSON means application logic never couples to OpenAI/LM Studio
//! shapes.
//!
//! See `docs/SPEC.md` §4.3 (PR-1) and `docs/DECISIONS.md`.

use serde::{Deserialize, Serialize};

/// The role of a participant in a conversation turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The end user.
    User,
    /// The model assistant.
    Assistant,
    /// System-level instructions.
    System,
    /// A tool's result, answering one of the assistant's tool calls.
    Tool,
}

/// A normalized conversation message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    /// The participant role.
    pub role: Role,
    /// The text content of the message.
    pub content: String,
    /// Tool calls an assistant message requested.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
    /// For a tool message: the id of the call it answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    /// For an assistant message: the reasoning behind it, sent back while its
    /// turn goes on (`PR-7`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
}

impl Message {
    /// A message with a role and text only.
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            reasoning: None,
        }
    }

    /// Build a user message.
    pub fn user(content: impl Into<String>) -> Self {
        Self::new(Role::User, content)
    }

    /// Build an assistant message.
    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new(Role::Assistant, content)
    }

    /// Build a system message.
    pub fn system(content: impl Into<String>) -> Self {
        Self::new(Role::System, content)
    }

    /// Build a tool message answering the call `call_id`.
    pub fn tool(call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            tool_call_id: Some(call_id.into()),
            ..Self::new(Role::Tool, content)
        }
    }
}

/// A tool (function) the assistant can call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCall {
    /// Stable identifier for the tool call.
    pub id: String,
    /// The name of the tool/function to invoke.
    pub function_name: String,
    /// The arguments to pass to the function, as raw JSON.
    pub arguments: serde_json::Value,
}

/// Normalized usage statistics for a response.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    /// Input tokens consumed.
    pub prompt_tokens: u32,
    /// Output tokens produced.
    pub completion_tokens: u32,
    /// Total tokens consumed.
    pub total_tokens: u32,
}

/// A normalized assistant response from a provider.
///
/// This is what the rest of Catalysta operates on, regardless of which provider
/// produced it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedResponse {
    /// The assistant message text.
    pub message: Message,
    /// Tool calls the assistant requested, if any.
    #[serde(default)]
    pub tool_calls: Vec<ToolCall>,
    /// Usage statistics, if the provider reported them.
    #[serde(default)]
    pub usage: Usage,
    /// The model's reasoning ("thinking") text, kept apart from the message so it
    /// is displayed separately and never sent back as conversation context
    /// (`PR-7`). Empty when the model produced none.
    #[serde(default)]
    pub reasoning: String,
    /// Whether the endpoint reported usage. Distinguishes "no usage" from zero
    /// counts (`PR-10`).
    #[serde(default)]
    pub usage_reported: bool,
    /// Whether the server stopped the reply at `max_tokens`
    /// (`finish_reason: "length"`), so its text or tool-call arguments may be
    /// incomplete (K-036).
    #[serde(default)]
    pub cut_off: bool,
}

impl NormalizedResponse {
    /// Build a plain text assistant response with no tool calls or usage.
    pub fn text(content: impl Into<String>) -> Self {
        Self {
            message: Message::assistant(content),
            tool_calls: Vec::new(),
            usage: Usage::default(),
            reasoning: String::new(),
            usage_reported: false,
            cut_off: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_roles_serialize_to_snake_case() {
        let json = serde_json::to_string(&Role::Assistant).unwrap();
        assert_eq!(json, "\"assistant\"");
    }

    #[test]
    fn plain_messages_serialize_without_tool_fields() {
        let json = serde_json::to_value(Message::user("hi")).unwrap();
        assert_eq!(json, serde_json::json!({"role": "user", "content": "hi"}));
        let old: Message = serde_json::from_str(r#"{"role":"assistant","content":"x"}"#).unwrap();
        assert_eq!(old, Message::assistant("x"));
        let tool = serde_json::to_value(Message::tool("c1", "out")).unwrap();
        assert_eq!(tool["tool_call_id"], "c1");
        assert_eq!(tool["role"], "tool");
    }

    #[test]
    fn helper_constructors_set_role() {
        assert_eq!(Message::user("hi").role, Role::User);
        assert_eq!(Message::system("sys").role, Role::System);
        assert_eq!(Message::assistant("yo").role, Role::Assistant);
    }

    #[test]
    fn response_defaults_tool_calls_and_usage() {
        let response = NormalizedResponse::text("hello");
        assert!(response.tool_calls.is_empty());
        assert_eq!(response.usage, Usage::default());
        assert_eq!(response.message.content, "hello");
    }

    #[test]
    fn response_round_trips_through_json() {
        let response = NormalizedResponse {
            message: Message::assistant("hi there"),
            tool_calls: vec![ToolCall {
                id: "call_1".to_string(),
                function_name: "get_weather".to_string(),
                arguments: serde_json::json!({ "location": "indy" }),
            }],
            usage: Usage {
                prompt_tokens: 10,
                completion_tokens: 5,
                total_tokens: 15,
            },
            reasoning: "thinking".to_string(),
            usage_reported: true,
            cut_off: false,
        };
        let json = serde_json::to_string(&response).unwrap();
        let decoded: NormalizedResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(response, decoded);
    }
}
