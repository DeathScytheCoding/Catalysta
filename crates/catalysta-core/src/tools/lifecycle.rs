//! Tool execution lifecycle (`TL-5`, `ARCH-3`) and the executor.
//!
//! Every call moves `pending → running → completed | failed | interrupted`.
//! Each transition is appended to an [`ExecutionLog`] (append-only, like the
//! ledger; migration 8) and passed to the caller's callback so it can be
//! forwarded as an application event.
//!
//! [`ToolExecutor`] runs a call end to end: record `pending`, check the
//! arguments and run the tool through the [`ToolRegistry`], cap the result
//! ([`super::cap`]), and record the outcome. A cancelled call ends
//! `interrupted`; a timeout or any other error ends `failed`.
//!
//! Timeouts and cancellation are cooperative inside a tool (it checks
//! [`super::ToolContext::interrupted`] between units of work), except
//! `run_command`, which kills its process tree. A tool is never abandoned on a
//! background thread, because a write could then land after the run moved on.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::blob::BlobStore;
use super::cap::{self, IngestionCap};
use super::{ErrorKind, ToolContext, ToolRegistry, ToolResult};
use crate::conversation::models::ToolCall;

/// A tool execution state (`TL-5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionState {
    Pending,
    Running,
    Completed,
    Failed,
    Interrupted,
}

impl ExecutionState {
    pub fn as_str(self) -> &'static str {
        match self {
            ExecutionState::Pending => "pending",
            ExecutionState::Running => "running",
            ExecutionState::Completed => "completed",
            ExecutionState::Failed => "failed",
            ExecutionState::Interrupted => "interrupted",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "pending" => ExecutionState::Pending,
            "running" => ExecutionState::Running,
            "completed" => ExecutionState::Completed,
            "failed" => ExecutionState::Failed,
            "interrupted" => ExecutionState::Interrupted,
            _ => return None,
        })
    }
}

/// One recorded state change of a tool execution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionTransition {
    /// Identifies the execution (`exe_…`); shared by its transitions.
    pub execution_id: String,
    pub run_id: String,
    /// The model's tool-call id.
    pub call_id: String,
    pub tool: String,
    pub state: ExecutionState,
    /// For terminal states: the error kind, if any.
    pub error_kind: Option<ErrorKind>,
    /// For terminal states: whether the result was capped.
    pub truncated: bool,
    pub created_at: i64,
}

/// Append-only storage for execution transitions.
pub trait ExecutionLog: Send + Sync {
    fn record_transition(&self, transition: &ExecutionTransition) -> Result<()>;
    /// A run's transitions, in the order recorded.
    fn transitions(&self, run_id: &str) -> Result<Vec<ExecutionTransition>>;
}

/// Runs tool calls through the registry with caps and lifecycle records.
pub struct ToolExecutor<'a> {
    pub registry: &'a ToolRegistry,
    pub blobs: &'a dyn BlobStore,
    pub log: &'a dyn ExecutionLog,
    pub cap: IngestionCap,
}

impl ToolExecutor<'_> {
    /// Run `call` for `run_id`, reporting each transition to `on_transition`.
    /// Storage failures are returned; everything else is a [`ToolResult`].
    pub fn execute(
        &self,
        run_id: &str,
        call: &ToolCall,
        ctx: &ToolContext<'_>,
        on_transition: &mut dyn FnMut(&ExecutionTransition),
    ) -> Result<ToolResult> {
        let execution_id = crate::context::new_id("exe");
        let mut record = |state: ExecutionState, result: Option<&ToolResult>| -> Result<()> {
            let transition = ExecutionTransition {
                execution_id: execution_id.clone(),
                run_id: run_id.to_string(),
                call_id: call.id.clone(),
                tool: call.function_name.clone(),
                state,
                error_kind: result.and_then(|r| r.error_kind),
                truncated: result.is_some_and(|r| r.truncated),
                created_at: crate::event::Event::now_ms(),
            };
            self.log.record_transition(&transition)?;
            on_transition(&transition);
            Ok(())
        };
        record(ExecutionState::Pending, None)?;
        record(ExecutionState::Running, None)?;
        let result = self.registry.call(call, ctx);
        let label = label_for(call);
        let result = cap::apply(result, &label, self.cap, self.blobs)?;
        let state = match result.error_kind {
            None => ExecutionState::Completed,
            Some(ErrorKind::Cancelled) => ExecutionState::Interrupted,
            Some(_) => ExecutionState::Failed,
        };
        record(state, Some(&result))?;
        Ok(result)
    }
}

/// A short label for the elision marker: the tool and its main argument.
fn label_for(call: &ToolCall) -> String {
    let main = ["path", "pattern", "command", "glob"]
        .iter()
        .find_map(|key| call.arguments.get(*key).and_then(|v| v.as_str()));
    match main {
        Some(arg) => {
            let arg: String = arg.chars().take(80).collect();
            format!("{} {arg}", call.function_name)
        }
        None => call.function_name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{MemoryLedgerStore, SqliteLedgerStore};
    use crate::request_queue::CancellationHandle;
    use crate::tools::{PermissionClass, Tool, ToolSpec};
    use crate::workspace::test_support::TempDir;
    use crate::workspace::Workspace;
    use serde_json::{json, Value};
    use std::time::Duration;

    /// Returns `n` lines, or waits for cancellation when `n` is 0.
    struct Lines;

    impl Tool for Lines {
        fn spec(&self) -> ToolSpec {
            ToolSpec {
                name: "lines",
                description: "Print lines.",
                parameters: json!({
                    "type": "object",
                    "properties": { "n": { "type": "integer" } },
                    "required": ["n"],
                    "additionalProperties": false
                }),
                permission: PermissionClass::Read,
            }
        }
        fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
            let n = args["n"].as_u64().unwrap_or(0);
            if n == 0 {
                loop {
                    if let Some(stopped) = ctx.interrupted() {
                        return stopped;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            ToolResult::ok((0..n).map(|i| format!("line {i}\n")).collect::<String>())
        }
    }

    fn call(n: u64) -> ToolCall {
        ToolCall {
            id: format!("call_{n}"),
            function_name: "lines".to_string(),
            arguments: json!({ "n": n }),
        }
    }

    fn run(
        log: &dyn ExecutionLog,
        blobs: &dyn BlobStore,
        call: &ToolCall,
        cancel: &CancellationHandle,
        timeout: Duration,
    ) -> (ToolResult, Vec<ExecutionState>) {
        let mut registry = ToolRegistry::new();
        registry.register(Box::new(Lines)).unwrap();
        let dir = TempDir::new("lifecycle");
        let ws = Workspace::new(dir.path()).unwrap();
        let ctx = ToolContext::new(&ws, cancel, timeout);
        let executor = ToolExecutor {
            registry: &registry,
            blobs,
            log,
            cap: IngestionCap { max_tokens: 256 },
        };
        let mut seen = Vec::new();
        let result = executor
            .execute("run_1", call, &ctx, &mut |t| seen.push(t.state))
            .unwrap();
        (result, seen)
    }

    #[test]
    fn a_successful_call_is_recorded_and_capped() {
        let store = MemoryLedgerStore::default();
        let cancel = CancellationHandle::new();
        let (result, seen) = run(
            &store,
            &store,
            &call(2_000),
            &cancel,
            Duration::from_secs(5),
        );
        assert!(result.ok && result.truncated);
        assert!(result.content.contains("[elided: tool output, lines,"));
        use ExecutionState::*;
        assert_eq!(seen, vec![Pending, Running, Completed]);
        let log = store.transitions("run_1").unwrap();
        assert_eq!(log.len(), 3);
        assert!(log[2].truncated);
        assert!(log.iter().all(|t| t.execution_id == log[0].execution_id));
    }

    #[test]
    fn a_timeout_fails_and_a_cancel_interrupts() {
        let store = MemoryLedgerStore::default();
        let cancel = CancellationHandle::new();
        let (result, seen) = run(&store, &store, &call(0), &cancel, Duration::from_millis(50));
        assert_eq!(result.error_kind, Some(ErrorKind::Timeout));
        assert_eq!(seen.last(), Some(&ExecutionState::Failed));

        let canceller = cancel.clone();
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            canceller.cancel();
        });
        let (result, seen) = run(&store, &store, &call(0), &cancel, Duration::from_secs(10));
        thread.join().unwrap();
        assert_eq!(result.error_kind, Some(ErrorKind::Cancelled));
        assert_eq!(seen.last(), Some(&ExecutionState::Interrupted));
    }

    #[test]
    fn invalid_calls_fail_without_running() {
        let store = MemoryLedgerStore::default();
        let cancel = CancellationHandle::new();
        let bad = ToolCall {
            id: "c".to_string(),
            function_name: "lines".to_string(),
            arguments: json!({}),
        };
        let (result, seen) = run(&store, &store, &bad, &cancel, Duration::from_secs(5));
        assert_eq!(result.error_kind, Some(ErrorKind::InvalidArguments));
        assert_eq!(seen.last(), Some(&ExecutionState::Failed));
    }

    #[test]
    fn the_sqlite_log_is_append_only_and_ordered() {
        let dir = TempDir::new("exec-log");
        let path = dir.path().join("db.sqlite");
        let store = SqliteLedgerStore::open(&path).unwrap();
        let cancel = CancellationHandle::new();
        run(&store, &store, &call(3), &cancel, Duration::from_secs(5));
        let log = store.transitions("run_1").unwrap();
        let states: Vec<_> = log.iter().map(|t| t.state).collect();
        use ExecutionState::*;
        assert_eq!(states, vec![Pending, Running, Completed]);
        assert_eq!(log[0].call_id, "call_3");
        drop(store);
        let conn = rusqlite::Connection::open(&path).unwrap();
        assert!(conn
            .execute("UPDATE tool_executions SET state = 'x'", [])
            .is_err());
        assert!(conn.execute("DELETE FROM tool_executions", []).is_err());
    }

    #[test]
    fn labels_name_the_main_argument() {
        let call = ToolCall {
            id: "c".to_string(),
            function_name: "read_file".to_string(),
            arguments: json!({ "path": "src/lib.rs" }),
        };
        assert_eq!(label_for(&call), "read_file src/lib.rs");
        assert_eq!(label_for(&super::tests::call(1)), "lines");
    }
}
