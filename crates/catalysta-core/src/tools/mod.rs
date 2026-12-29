//! The tool system (`TL-1`, `TL-6`).
//!
//! A [`Tool`] has a name, a description, a JSON-schema for its parameters, a
//! [`PermissionClass`], and an executor that returns a structured
//! [`ToolResult`]. Tools live in a [`ToolRegistry`], which produces the
//! OpenAI `tools` array for a request and turns a model's [`ToolCall`] into a
//! result: it finds the tool, checks the arguments against the schema, and
//! runs it. The agent loop knows nothing about individual tools, so external
//! tools (MCP, post-MVP) register through the same trait (`TL-6`).
//!
//! Every tool receives a [`ToolContext`] with the confined [`Workspace`] (all
//! paths go through [`Workspace::resolve`], `PI-6`), a cancellation handle,
//! and a deadline (`TL-5`).

pub mod blob;
pub mod cap;
pub mod command;
pub mod fs;
pub mod git;
pub mod lifecycle;
pub mod process;
pub mod schema;
pub mod write;

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::conversation::models::ToolCall;
use crate::request_queue::CancellationHandle;
use crate::workspace::{ConfineError, Workspace};

/// What a tool may do, for the policy engine (`PM-1`, PB-016) and the
/// experiment's auto-approve (D-041).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionClass {
    Read,
    Write,
    Destructive,
    Execute,
    Context,
    Memory,
}

/// Why a tool call failed. Serialized in snake_case into results and records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// The model named a tool that is not registered.
    UnknownTool,
    /// The arguments were not valid JSON or did not match the schema.
    InvalidArguments,
    /// A path resolved outside the workspace root (`PI-6`).
    OutsideWorkspace,
    /// A file or directory does not exist.
    NotFound,
    /// The file changed, or an edit's search text did not match exactly once.
    Conflict,
    /// The tool ran past its time limit.
    Timeout,
    /// The run was cancelled.
    Cancelled,
    /// A command exited with a non-zero status.
    NonZeroExit,
    /// Refused by policy.
    Denied,
    /// Any other I/O or execution failure.
    Io,
}

impl ErrorKind {
    /// The serialized spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorKind::UnknownTool => "unknown_tool",
            ErrorKind::InvalidArguments => "invalid_arguments",
            ErrorKind::OutsideWorkspace => "outside_workspace",
            ErrorKind::NotFound => "not_found",
            ErrorKind::Conflict => "conflict",
            ErrorKind::Timeout => "timeout",
            ErrorKind::Cancelled => "cancelled",
            ErrorKind::NonZeroExit => "non_zero_exit",
            ErrorKind::Denied => "denied",
            ErrorKind::Io => "io",
        }
    }
}

/// A tool's structured result (`TL-1`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolResult {
    pub ok: bool,
    /// The text the model sees (output, or the error message).
    pub content: String,
    pub error_kind: Option<ErrorKind>,
    /// Whether `content` was cut by the ingestion cap (`TL-4`).
    #[serde(default)]
    pub truncated: bool,
    /// Handle to the full output when it was capped.
    #[serde(default)]
    pub handle: Option<String>,
}

impl ToolResult {
    /// A successful result.
    pub fn ok(content: impl Into<String>) -> Self {
        Self {
            ok: true,
            content: content.into(),
            error_kind: None,
            truncated: false,
            handle: None,
        }
    }

    /// A failed result.
    pub fn error(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            ok: false,
            content: message.into(),
            error_kind: Some(kind),
            truncated: false,
            handle: None,
        }
    }

    /// The text sent back to the model as the tool message.
    pub fn to_model_text(&self) -> String {
        match self.error_kind {
            None => self.content.clone(),
            Some(kind) => format!("error ({}): {}", kind.as_str(), self.content),
        }
    }
}

impl ToolResult {
    /// A recorded result read back from what [`Self::to_model_text`] gave.
    pub fn from_model_text(text: &str) -> Self {
        let failed = text
            .strip_prefix("error (")
            .and_then(|rest| rest.split_once("): "))
            .and_then(|(kind, message)| {
                let kind = serde_json::from_value(Value::String(kind.to_string())).ok()?;
                Some(Self::error(kind, message))
            });
        failed.unwrap_or_else(|| Self::ok(text))
    }
}

impl From<ConfineError> for ToolResult {
    fn from(e: ConfineError) -> Self {
        let kind = match e {
            ConfineError::OutsideWorkspace(_) => ErrorKind::OutsideWorkspace,
            ConfineError::Invalid(_) => ErrorKind::InvalidArguments,
            ConfineError::Io(_) => ErrorKind::Io,
        };
        ToolResult::error(kind, e.to_string())
    }
}

/// A tool's description for the registry and the request.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// JSON schema of the arguments (see [`schema`] for the supported subset).
    pub parameters: Value,
    pub permission: PermissionClass,
}

/// What a tool runs with.
pub struct ToolContext<'a> {
    pub workspace: &'a Workspace,
    pub cancel: &'a CancellationHandle,
    /// When the call must stop (`TL-5`).
    pub deadline: Instant,
}

impl<'a> ToolContext<'a> {
    /// A context whose deadline is `timeout` from now.
    pub fn new(
        workspace: &'a Workspace,
        cancel: &'a CancellationHandle,
        timeout: Duration,
    ) -> Self {
        Self {
            workspace,
            cancel,
            deadline: Instant::now() + timeout,
        }
    }

    /// A cancellation or timeout result, if either has happened. Long-running
    /// tools call this between units of work.
    pub fn interrupted(&self) -> Option<ToolResult> {
        if self.cancel.is_cancelled() {
            Some(ToolResult::error(
                ErrorKind::Cancelled,
                "the run was cancelled",
            ))
        } else if Instant::now() >= self.deadline {
            Some(ToolResult::error(
                ErrorKind::Timeout,
                "the tool ran past its time limit",
            ))
        } else {
            None
        }
    }

    /// Resolve a path argument inside the workspace.
    pub fn resolve(&self, path: &str) -> Result<std::path::PathBuf, ToolResult> {
        self.workspace.resolve(path).map_err(ToolResult::from)
    }
}

/// A tool the model can call (`TL-1`).
pub trait Tool: Send + Sync {
    fn spec(&self) -> ToolSpec;
    /// Run the tool. `args` already matches [`ToolSpec::parameters`].
    fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult;
}

/// The Sprint 5 built-in tool set (D-041): file, search, edit, command, and
/// read-only Git tools. `ask_user` and `outline_file` are not included, and
/// the context and memory tools arrive with PB-020, PB-021, and PB-045.
pub fn builtin_registry(shell: command::Shell) -> ToolRegistry {
    let mut registry = ToolRegistry::new();
    let tools = fs::read_tools()
        .into_iter()
        .chain(write::write_tools())
        .chain(std::iter::once(
            Box::new(command::RunCommand { shell }) as Box<dyn Tool>
        ))
        .chain(git::git_tools());
    for tool in tools {
        registry
            .register(tool)
            .expect("built-in tool names are unique");
    }
    registry
}

/// The registered tools, in registration order.
#[derive(Default)]
pub struct ToolRegistry {
    tools: Vec<(ToolSpec, Box<dyn Tool>)>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a tool. Names must be unique.
    pub fn register(&mut self, tool: Box<dyn Tool>) -> Result<(), String> {
        let spec = tool.spec();
        if self.get(spec.name).is_some() {
            return Err(format!(
                "a tool named `{}` is already registered",
                spec.name
            ));
        }
        self.tools.push((spec, tool));
        Ok(())
    }

    /// The spec of the tool named `name`.
    pub fn get(&self, name: &str) -> Option<&ToolSpec> {
        self.tools
            .iter()
            .map(|(spec, _)| spec)
            .find(|spec| spec.name == name)
    }

    /// The registered tool names, in order.
    pub fn names(&self) -> Vec<&'static str> {
        self.tools.iter().map(|(spec, _)| spec.name).collect()
    }

    /// The OpenAI `tools` array for a request.
    pub fn openai_tools(&self) -> Vec<Value> {
        self.tools
            .iter()
            .map(|(spec, _)| {
                serde_json::json!({
                    "type": "function",
                    "function": {
                        "name": spec.name,
                        "description": spec.description,
                        "parameters": spec.parameters,
                    }
                })
            })
            .collect()
    }

    /// Run a model's tool call: find the tool, check the arguments, execute.
    /// Every failure becomes a structured error result for the model; this
    /// never panics on model input.
    pub fn call(&self, call: &ToolCall, ctx: &ToolContext<'_>) -> ToolResult {
        let Some((spec, tool)) = self
            .tools
            .iter()
            .find(|(spec, _)| spec.name == call.function_name)
        else {
            return ToolResult::error(
                ErrorKind::UnknownTool,
                format!(
                    "there is no tool named `{}`; available tools: {}",
                    call.function_name,
                    self.names().join(", ")
                ),
            );
        };
        if let Value::String(raw) = &call.arguments {
            // The provider keeps arguments that are not valid JSON as raw text.
            return ToolResult::error(
                ErrorKind::InvalidArguments,
                format!("the arguments are not valid JSON: {raw}"),
            );
        }
        if let Err(message) = schema::validate(&spec.parameters, &call.arguments) {
            return ToolResult::error(ErrorKind::InvalidArguments, message);
        }
        if let Some(stopped) = ctx.interrupted() {
            return stopped;
        }
        tool.execute(&call.arguments, ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::test_support::TempDir;
    use serde_json::json;

    #[test]
    fn a_recorded_result_is_read_back() {
        for result in [
            ToolResult::ok("fine"),
            ToolResult::ok("error (mine): not a kind"),
            ToolResult::error(ErrorKind::NonZeroExit, "exit code 1): x"),
        ] {
            assert_eq!(ToolResult::from_model_text(&result.to_model_text()), result);
        }
    }

    struct Echo;

    impl Tool for Echo {
        fn spec(&self) -> ToolSpec {
            ToolSpec {
                name: "echo",
                description: "Echo text back.",
                parameters: json!({
                    "type": "object",
                    "properties": { "text": { "type": "string" } },
                    "required": ["text"],
                    "additionalProperties": false
                }),
                permission: PermissionClass::Read,
            }
        }
        fn execute(&self, args: &Value, _ctx: &ToolContext<'_>) -> ToolResult {
            ToolResult::ok(args["text"].as_str().unwrap_or_default())
        }
    }

    fn call(name: &str, arguments: Value) -> ToolCall {
        ToolCall {
            id: "c1".to_string(),
            function_name: name.to_string(),
            arguments,
        }
    }

    fn with_ctx(f: impl FnOnce(&ToolContext<'_>)) {
        let dir = TempDir::new("registry");
        let ws = Workspace::new(dir.path()).unwrap();
        let cancel = CancellationHandle::new();
        f(&ToolContext::new(&ws, &cancel, Duration::from_secs(5)));
    }

    #[test]
    fn the_builtin_set_matches_the_sprint_5_tool_list() {
        let registry = builtin_registry(command::Shell::platform_default());
        assert_eq!(
            registry.names(),
            vec![
                "read_file",
                "list_dir",
                "find_files",
                "search_text",
                "edit_file",
                "write_file",
                "delete_file",
                "run_command",
                "git_status",
                "git_diff"
            ]
        );
        for (spec, _) in &registry.tools {
            assert_eq!(spec.parameters["type"], "object", "{}", spec.name);
            assert_eq!(
                spec.parameters["additionalProperties"], false,
                "{}",
                spec.name
            );
        }
        assert_eq!(
            registry.get("delete_file").unwrap().permission,
            PermissionClass::Destructive
        );
        assert_eq!(
            registry.get("run_command").unwrap().permission,
            PermissionClass::Execute
        );
    }

    #[test]
    fn registers_tools_and_produces_openai_schemas() {
        let mut registry = ToolRegistry::new();
        registry.register(Box::new(Echo)).unwrap();
        assert!(registry.register(Box::new(Echo)).is_err());
        assert_eq!(registry.names(), vec!["echo"]);
        let tools = registry.openai_tools();
        assert_eq!(tools[0]["type"], "function");
        assert_eq!(tools[0]["function"]["name"], "echo");
        assert_eq!(tools[0]["function"]["parameters"]["required"][0], "text");
    }

    #[test]
    fn calls_validate_before_executing() {
        let mut registry = ToolRegistry::new();
        registry.register(Box::new(Echo)).unwrap();
        with_ctx(|ctx| {
            assert_eq!(
                registry.call(&call("echo", json!({"text": "hi"})), ctx),
                ToolResult::ok("hi")
            );
            let unknown = registry.call(&call("nope", json!({})), ctx);
            assert_eq!(unknown.error_kind, Some(ErrorKind::UnknownTool));
            assert!(unknown.content.contains("available tools: echo"));
            let bad = registry.call(&call("echo", json!({"text": 1})), ctx);
            assert_eq!(bad.error_kind, Some(ErrorKind::InvalidArguments));
            let raw = registry.call(&call("echo", json!("{\"text\":")), ctx);
            assert_eq!(raw.error_kind, Some(ErrorKind::InvalidArguments));
            assert!(raw
                .to_model_text()
                .starts_with("error (invalid_arguments):"));
        });
    }

    #[test]
    fn a_cancelled_or_expired_context_stops_the_call() {
        let mut registry = ToolRegistry::new();
        registry.register(Box::new(Echo)).unwrap();
        let dir = TempDir::new("registry");
        let ws = Workspace::new(dir.path()).unwrap();
        let cancel = CancellationHandle::new();
        let expired = ToolContext::new(&ws, &cancel, Duration::ZERO);
        let result = registry.call(&call("echo", json!({"text": "hi"})), &expired);
        assert_eq!(result.error_kind, Some(ErrorKind::Timeout));
        cancel.cancel();
        let ctx = ToolContext::new(&ws, &cancel, Duration::from_secs(5));
        let result = registry.call(&call("echo", json!({"text": "hi"})), &ctx);
        assert_eq!(result.error_kind, Some(ErrorKind::Cancelled));
    }

    #[test]
    fn confinement_errors_map_to_error_kinds() {
        with_ctx(|ctx| {
            let outside = ctx.resolve("../x").unwrap_err();
            assert_eq!(outside.error_kind, Some(ErrorKind::OutsideWorkspace));
            let invalid = ctx.resolve("dir/file:stream").unwrap_err();
            assert_eq!(invalid.error_kind, Some(ErrorKind::InvalidArguments));
        });
    }
}
