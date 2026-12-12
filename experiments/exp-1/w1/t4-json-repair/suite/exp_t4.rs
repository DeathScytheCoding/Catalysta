//! EXP-1 W1 task t4 hidden test: repairing malformed tool-call arguments.

use std::io::BufRead;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use catalysta_core::conversation::models::ToolCall;
use catalysta_core::conversation::Message;
use catalysta_core::provider::openai::OpenAiCompatibleProvider;
use catalysta_core::provider::repair::repair_json;
use catalysta_core::provider::traits::{ChatOptions, Provider};
use catalysta_core::request_queue::CancellationHandle;
use catalysta_core::settings::ProviderProfile;
use catalysta_core::tools::{
    ErrorKind, PermissionClass, Tool, ToolContext, ToolRegistry, ToolResult, ToolSpec,
};
use catalysta_core::workspace::Workspace;
use serde_json::json;

#[test]
fn valid_json_needs_no_repair() {
    assert_eq!(repair_json(r#"{"a": 1}"#), None);
    assert_eq!(repair_json("[1, 2]"), None);
}

#[test]
fn fences_trailing_commas_and_missing_closers_are_repaired() {
    assert_eq!(
        repair_json("```json\n{\"path\": \"a.txt\"}\n```"),
        Some(json!({"path": "a.txt"}))
    );
    assert_eq!(
        repair_json("  ```\n{\"a\": [1, 2,],}\n```  "),
        Some(json!({"a": [1, 2]}))
    );
    assert_eq!(repair_json(r#"{"path": "a.txt",}"#), Some(json!({"path": "a.txt"})));
    assert_eq!(
        repair_json(r#"{"a": {"b": [1, 2"#),
        Some(json!({"a": {"b": [1, 2]}}))
    );
    assert_eq!(
        repair_json("{\"a\": [{\"b\": 1},\n  ],\n}"),
        Some(json!({"a": [{"b": 1}]}))
    );
}

#[test]
fn strings_are_never_treated_as_structure() {
    assert_eq!(repair_json(r#"{"s": "x,}", }"#), Some(json!({"s": "x,}"})));
    assert_eq!(
        repair_json(r#"{"s": "say \"hi\",", "t": 1,}"#),
        Some(json!({"s": "say \"hi\",", "t": 1}))
    );
    assert_eq!(repair_json(r#"{"s": "[{"#), None, "ends inside a string");
}

#[test]
fn non_objects_and_garbage_are_not_repaired() {
    assert_eq!(repair_json("not json at all"), None);
    assert_eq!(repair_json("[1, 2,]"), None);
    assert_eq!(repair_json("42,"), None);
    assert_eq!(repair_json("{'a': 1}"), None, "single quotes are not guessed");
}

struct Echo;

impl Tool for Echo {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "echo",
            description: "Echo.",
            parameters: json!({
                "type": "object",
                "properties": {"text": {"type": "string"}},
                "required": ["text"],
                "additionalProperties": false
            }),
            permission: PermissionClass::Read,
        }
    }
    fn execute(&self, args: &serde_json::Value, _ctx: &ToolContext<'_>) -> ToolResult {
        ToolResult::ok(args["text"].as_str().unwrap_or_default())
    }
}

#[test]
fn the_registry_repairs_raw_string_arguments() {
    let mut registry = ToolRegistry::new();
    registry.register(Box::new(Echo)).unwrap();
    let dir = std::env::temp_dir().join(format!("exp-t4-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ws = Workspace::new(&dir).unwrap();
    let cancel = CancellationHandle::new();
    let ctx = ToolContext::new(&ws, &cancel, Duration::from_secs(5));
    let call = |raw: &str| ToolCall {
        id: "c".into(),
        function_name: "echo".into(),
        arguments: serde_json::Value::String(raw.into()),
    };
    assert_eq!(
        registry.call(&call("{\"text\": \"hi\",}"), &ctx),
        ToolResult::ok("hi")
    );
    assert_eq!(
        registry.call(&call("{'text': 'hi'}"), &ctx).error_kind,
        Some(ErrorKind::InvalidArguments)
    );
}

fn mock_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/debug/catalysta-mock{}",
        std::env::consts::EXE_SUFFIX
    ))
}

#[test]
fn the_provider_repairs_streamed_arguments() {
    let dir = std::env::temp_dir().join(format!("exp-t4-mock-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("script.json");
    std::fs::write(
        &script,
        json!({"steps": [{"content": "", "tool_calls": [
            {"name": "read_file", "arguments": "{\"path\": \"a.txt\",}"}]}]})
        .to_string(),
    )
    .unwrap();
    let mut child = Command::new(mock_binary())
        .args(["--host", "127.0.0.1", "--port", "0", "--script"])
        .arg(&script)
        .stdout(Stdio::piped())
        .spawn()
        .expect("run cargo build --workspace first");
    let mut reader = std::io::BufReader::new(child.stdout.take().unwrap());
    let mut banner = String::new();
    reader.read_line(&mut banner).unwrap();
    std::thread::spawn(move || std::io::copy(&mut reader, &mut std::io::sink()));
    let base_url = banner
        .trim()
        .strip_prefix("catalysta-mock listening on ")
        .unwrap()
        .to_string();
    let mut profile = ProviderProfile::with_id("t4");
    profile.base_url = base_url;
    profile.model.model_id = "mock".into();
    let provider = OpenAiCompatibleProvider::new(profile);
    let response = provider
        .chat_with_options(
            vec![Message::user("read a.txt")],
            &ChatOptions::default(),
            None,
            &mut |_| Ok(()),
        )
        .unwrap();
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(response.tool_calls.len(), 1);
    assert_eq!(response.tool_calls[0].arguments, json!({"path": "a.txt"}));
}
