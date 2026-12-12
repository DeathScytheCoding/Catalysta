//! Scripted replies for tool-loop tests (`--script FILE`, Sprint 5).
//!
//! A script is a JSON file with a list of steps. Each step is one assistant
//! reply: optional text, optional reasoning, and optional tool calls. The
//! mock picks the step from the request itself, so it stays stateless and one
//! mock can serve several conversations: **step `n` answers a request that
//! already holds `n` assistant messages**. A request past the last step gets
//! [`FINISHED_TEXT`] with no tool calls, which ends a well-behaved agent loop.
//!
//! ```json
//! { "steps": [
//!     { "content": "Reading.", "tool_calls": [
//!         { "name": "read_file", "arguments": { "path": "src/lib.rs" } } ] },
//!     { "content": "Done." }
//! ] }
//! ```
//!
//! A tool call's `arguments` may be a JSON object, or a string sent verbatim
//! (to imitate a model that writes invalid JSON).

use serde::Deserialize;

use crate::STREAM_DONE_LINE;

/// The reply to a request past the end of the script.
pub const FINISHED_TEXT: &str = "Script finished.";

/// A loaded script.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Script {
    pub steps: Vec<ScriptStep>,
}

/// One scripted reply.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct ScriptStep {
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub reasoning: String,
    #[serde(default)]
    pub tool_calls: Vec<ScriptToolCall>,
}

/// One scripted tool call.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ScriptToolCall {
    pub name: String,
    #[serde(default = "empty_object")]
    pub arguments: serde_json::Value,
}

fn empty_object() -> serde_json::Value {
    serde_json::json!({})
}

impl Script {
    /// Parse a script from JSON text.
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("invalid script: {e}"))
    }

    /// The step answering `request`, with its index; `None` past the end.
    pub fn step_for(&self, request: &serde_json::Value) -> (usize, Option<&ScriptStep>) {
        let index = request
            .get("messages")
            .and_then(|m| m.as_array())
            .map(|messages| {
                messages
                    .iter()
                    .filter(|m| m.get("role").and_then(|r| r.as_str()) == Some("assistant"))
                    .count()
            })
            .unwrap_or(0);
        (index, self.steps.get(index))
    }
}

fn chunk(delta: serde_json::Value, finish: Option<&str>) -> String {
    let chunk = serde_json::json!({
        "id": "chatcmpl-mock-script",
        "object": "chat.completion.chunk",
        "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }],
    });
    format!("data: {chunk}\n")
}

/// The streamed reply for step `index` (or the finished reply when `step` is
/// `None`). Text and reasoning arrive word by word; each tool call's
/// arguments arrive in two fragments, so clients must assemble them.
pub fn script_stream_body(
    index: usize,
    step: Option<&ScriptStep>,
    usage: Option<serde_json::Value>,
) -> String {
    let finished = ScriptStep {
        content: FINISHED_TEXT.to_string(),
        ..ScriptStep::default()
    };
    let step = step.unwrap_or(&finished);
    let mut out = String::new();
    out.push_str(&chunk(serde_json::json!({ "role": "assistant" }), None));
    for word in step.reasoning.split_inclusive(' ') {
        out.push_str(&chunk(
            serde_json::json!({ "reasoning_content": word }),
            None,
        ));
    }
    for word in step.content.split_inclusive(' ') {
        out.push_str(&chunk(serde_json::json!({ "content": word }), None));
    }
    for (i, call) in step.tool_calls.iter().enumerate() {
        let arguments = match &call.arguments {
            serde_json::Value::String(raw) => raw.clone(),
            other => other.to_string(),
        };
        let mid = arguments
            .char_indices()
            .map(|(at, _)| at)
            .nth(arguments.chars().count() / 2)
            .unwrap_or(0);
        out.push_str(&chunk(
            serde_json::json!({ "tool_calls": [{
                "index": i,
                "id": format!("call_s{index}_{i}"),
                "type": "function",
                "function": { "name": call.name, "arguments": &arguments[..mid] },
            }]}),
            None,
        ));
        out.push_str(&chunk(
            serde_json::json!({ "tool_calls": [{
                "index": i,
                "function": { "arguments": &arguments[mid..] },
            }]}),
            None,
        ));
    }
    let finish = if step.tool_calls.is_empty() {
        "stop"
    } else {
        "tool_calls"
    };
    let mut last = serde_json::json!({
        "id": "chatcmpl-mock-script",
        "object": "chat.completion.chunk",
        "choices": [{ "index": 0, "delta": {}, "finish_reason": finish }],
    });
    if let Some(usage) = usage {
        last["usage"] = usage;
    }
    out.push_str(&format!("data: {last}\n"));
    out.push_str(STREAM_DONE_LINE);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script() -> Script {
        Script::parse(
            r#"{"steps": [
                {"content": "Reading it.", "tool_calls": [
                    {"name": "read_file", "arguments": {"path": "src/lib.rs"}},
                    {"name": "list_dir"}
                ]},
                {"content": "Done.", "reasoning": "all good"}
            ]}"#,
        )
        .unwrap()
    }

    fn data_lines(body: &str) -> Vec<serde_json::Value> {
        body.lines()
            .filter_map(|l| l.strip_prefix("data: "))
            .filter(|l| *l != "[DONE]")
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn the_step_follows_the_assistant_message_count() {
        let s = script();
        let first = serde_json::json!({"messages": [{"role": "user", "content": "go"}]});
        assert_eq!(s.step_for(&first).0, 0);
        let second = serde_json::json!({"messages": [
            {"role": "user", "content": "go"},
            {"role": "assistant", "content": null, "tool_calls": []},
            {"role": "tool", "tool_call_id": "x", "content": "out"}
        ]});
        let (index, step) = s.step_for(&second);
        assert_eq!(index, 1);
        assert_eq!(step.unwrap().content, "Done.");
        let past = serde_json::json!({"messages": [
            {"role": "assistant"}, {"role": "assistant"}, {"role": "assistant"}
        ]});
        assert!(s.step_for(&past).1.is_none());
    }

    #[test]
    fn tool_calls_stream_in_fragments_that_join_into_the_arguments() {
        let s = script();
        let body = script_stream_body(0, s.steps.first(), None);
        let chunks = data_lines(&body);
        let mut args = String::new();
        let mut ids = Vec::new();
        for c in &chunks {
            for call in c["choices"][0]["delta"]["tool_calls"]
                .as_array()
                .into_iter()
                .flatten()
            {
                if call["index"] == 0 {
                    args.push_str(call["function"]["arguments"].as_str().unwrap_or_default());
                }
                if let Some(id) = call["id"].as_str() {
                    ids.push(id.to_string());
                }
            }
        }
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&args).unwrap(),
            serde_json::json!({"path": "src/lib.rs"})
        );
        assert_eq!(ids, vec!["call_s0_0", "call_s0_1"]);
        assert_eq!(
            chunks.last().unwrap()["choices"][0]["finish_reason"],
            "tool_calls"
        );
        assert!(body.ends_with(STREAM_DONE_LINE));
    }

    #[test]
    fn past_the_end_the_reply_is_the_finished_text() {
        let body = script_stream_body(9, None, Some(serde_json::json!({"prompt_tokens": 5})));
        let chunks = data_lines(&body);
        let text: String = chunks
            .iter()
            .filter_map(|c| c["choices"][0]["delta"]["content"].as_str())
            .collect();
        assert_eq!(text, FINISHED_TEXT);
        assert_eq!(chunks.last().unwrap()["usage"]["prompt_tokens"], 5);
        assert_eq!(
            chunks.last().unwrap()["choices"][0]["finish_reason"],
            "stop"
        );
    }
}
