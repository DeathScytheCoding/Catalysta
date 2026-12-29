//! Agent loop integration tests against the scripted mock (S5-11).
//!
//! Each test writes a script, starts `catalysta-mock --script`, and runs
//! `agent::run_loop` with the real OpenAI-compatible provider, an in-memory
//! ledger, the built-in tools, and a temporary workspace. Run
//! `cargo build --workspace` first so the mock binary is current (K-019).

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use catalysta_core::agent::{
    run_loop, AgentDeps, AgentEvent, Decision, Limit, ReadOnlyPolicy, RunConfig, RunLimits,
    RunReport, StopReason, ToolPolicy,
};
use catalysta_core::context::branch::{self, Outcome, Status};
use catalysta_core::context::folding::FoldSettings;
use catalysta_core::context::pipeline::{TurnDeps, TurnEvent};
use catalysta_core::context::policy::ContextPolicy;
use catalysta_core::context::segmentation::{self, SegmentationSettings};
use catalysta_core::context::truncation::TruncationSettings;
use catalysta_core::context::{ItemKind, LedgerStore, MemoryLedgerStore, OperationKind};
use catalysta_core::conversation::models::ToolCall;
use catalysta_core::provider::openai::OpenAiCompatibleProvider;
use catalysta_core::request_queue::{CancellationHandle, RequestQueue};
use catalysta_core::settings::ProviderProfile;
use catalysta_core::tools::command::Shell;
use catalysta_core::tools::lifecycle::{ExecutionLog, ExecutionState};
use catalysta_core::tools::{builtin_registry, ToolSpec};
use catalysta_core::workspace::Workspace;

struct Mock(Child);

impl Drop for Mock {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn mock_binary() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .unwrap()
        .to_path_buf();
    let target = std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target"));
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    target
        .join(profile)
        .join(format!("catalysta-mock{}", std::env::consts::EXE_SUFFIX))
}

/// A temporary directory removed on drop.
struct Temp(PathBuf);

impl Temp {
    /// A fresh folder per call: the process id and a counter, never reused
    /// while the tests run. Free port numbers were used before, and the OS
    /// hands the same port out again, so two parallel tests could share a
    /// folder and overwrite each other's mock script.
    fn new(name: &str) -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("catalysta-agent-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start_mock(dir: &Temp, script: serde_json::Value, extra: &[&str]) -> (Mock, String) {
    use std::io::BufRead;
    let script_path = dir.0.join("script.json");
    std::fs::write(&script_path, script.to_string()).unwrap();
    // Port 0: the mock binds a free port and prints it, so parallel tests never
    // share a mock.
    let mut child = Command::new(mock_binary())
        .args(["--host", "127.0.0.1", "--port", "0", "--script"])
        .arg(&script_path)
        .args(extra)
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn mock (run cargo build --workspace first)");
    let stdout = child.stdout.take().unwrap();
    let mock = Mock(child);
    let mut reader = std::io::BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    // Keep draining: the mock prints more, and a closed pipe would kill it.
    std::thread::spawn(move || std::io::copy(&mut reader, &mut std::io::sink()));
    let base_url = line
        .trim()
        .strip_prefix("catalysta-mock listening on ")
        .unwrap_or_else(|| panic!("unexpected mock banner: {line}"))
        .to_string();
    (mock, base_url)
}

fn profile(base_url: &str, window: u32) -> ProviderProfile {
    let mut profile = ProviderProfile::with_id("agent");
    profile.base_url = base_url.to_string();
    profile.model.model_id = "mock".to_string();
    profile.model.context_window = Some(window);
    profile.model.max_output_tokens = Some(256);
    profile.model.thinking_enabled = false;
    profile
}

/// Allows every tool: the experiment-style policy, test-only here.
struct AllowAll;

impl ToolPolicy for AllowAll {
    fn decide(&self, _spec: &ToolSpec, _call: &ToolCall) -> Decision {
        Decision::Allow
    }
}

struct Run {
    report: RunReport,
    ledger: MemoryLedgerStore,
    events: Vec<AgentEvent>,
}

fn run(
    script: serde_json::Value,
    limits: RunLimits,
    window: u32,
    policy: &dyn ToolPolicy,
    setup: impl FnOnce(&std::path::Path),
    cancel: CancellationHandle,
) -> Run {
    run_with_mock_args(script, limits, window, policy, setup, cancel, &[])
}

fn run_with_mock_args(
    script: serde_json::Value,
    limits: RunLimits,
    window: u32,
    policy: &dyn ToolPolicy,
    setup: impl FnOnce(&std::path::Path),
    cancel: CancellationHandle,
    mock_args: &[&str],
) -> Run {
    run_full(
        script,
        limits,
        window,
        policy,
        setup,
        cancel,
        mock_args,
        ContextPolicy::none(),
        &|_| {},
    )
}

#[allow(clippy::too_many_arguments)]
fn run_full(
    script: serde_json::Value,
    limits: RunLimits,
    window: u32,
    policy: &dyn ToolPolicy,
    setup: impl FnOnce(&std::path::Path),
    cancel: CancellationHandle,
    mock_args: &[&str],
    context: ContextPolicy,
    watch: &dyn Fn(&AgentEvent),
) -> Run {
    let dir = Temp::new("run");
    let workspace_dir = dir.0.join("ws");
    std::fs::create_dir_all(&workspace_dir).unwrap();
    setup(&workspace_dir);
    let (_mock, base_url) = start_mock(&dir, script, mock_args);
    let ledger = MemoryLedgerStore::default();
    let queue = RequestQueue::default();
    let profile = profile(&base_url, window);
    let provider = OpenAiCompatibleProvider::new(profile.clone());
    let registry = builtin_registry(Shell::platform_default());
    let workspace = Workspace::new(&workspace_dir).unwrap();
    let conversation = ledger.create_conversation("agent").unwrap();
    let deps = AgentDeps {
        turn: TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        },
        blobs: &ledger,
        executions: &ledger,
        registry: &registry,
        policy,
        workspace: &workspace,
    };
    let config = RunConfig {
        review_every: None,
        finish: Default::default(),
        conversation_id: &conversation.id,
        system_prompt: Some("You are a coding agent. Use the tools."),
        prompt: "Do the task.",
        limits,
        seed: None,
        policy: context,
    };
    let mut events = Vec::new();
    let report = run_loop(&deps, &config, &cancel, &mut |e| {
        watch(&e);
        events.push(e)
    });
    Run {
        report,
        ledger,
        events,
    }
}

fn quick_limits() -> RunLimits {
    RunLimits {
        max_steps: 50,
        max_total_tokens: 10_000_000,
        max_wall_clock: Duration::from_secs(120),
        tool_timeout: Duration::from_secs(60),
    }
}

#[test]
fn a_run_reads_edits_and_completes() {
    let script = serde_json::json!({"steps": [
        {"content": "Reading.", "tool_calls": [{"name": "read_file", "arguments": {"path": "src/lib.rs"}}]},
        {"content": "Fixing.", "tool_calls": [{"name": "edit_file", "arguments": {
            "path": "src/lib.rs", "old_text": "a - b", "new_text": "a + b"}}]},
        {"content": "Fixed the sign in add."}
    ]});
    let r = run(
        script,
        quick_limits(),
        16_384,
        &AllowAll,
        |ws| {
            std::fs::create_dir_all(ws.join("src")).unwrap();
            std::fs::write(
                ws.join("src/lib.rs"),
                "pub fn add(a: i32, b: i32) -> i32 { a - b }\n",
            )
            .unwrap();
        },
        CancellationHandle::new(),
    );
    assert_eq!(r.report.stop, StopReason::Completed, "{:?}", r.report);
    assert_eq!(r.report.steps, 3);
    assert_eq!(r.report.tool_calls, 2);
    assert_eq!(r.report.malformed_tool_calls, 0);
    assert_eq!(r.report.final_text, "Fixed the sign in add.");
    assert!(r.report.prompt_tokens > 0 && r.report.steps_without_usage == 0);

    let items = r.ledger.items(&r.report.conversation_id).unwrap();
    let kinds: Vec<ItemKind> = items
        .iter()
        .map(|i| i.kind)
        .filter(|k| *k != ItemKind::UsageReport)
        .collect();
    use ItemKind::*;
    assert_eq!(
        kinds,
        vec![
            System,
            UserMessage,
            AssistantMessage,
            ToolCall,
            ToolResult,
            AssistantMessage,
            ToolCall,
            ToolResult,
            AssistantMessage
        ]
    );
    let read = items.iter().find(|i| i.kind == ToolResult).unwrap();
    assert!(read.content.contains("a - b"), "{}", read.content);
    let transitions = r.ledger.transitions(&r.report.run_id).unwrap();
    assert_eq!(
        transitions
            .iter()
            .filter(|t| t.state == ExecutionState::Completed)
            .count(),
        2
    );
}

#[test]
fn tier1_truncation_runs_after_each_step_when_enabled() {
    // PB-020 evidence: a scripted run reads a file, rewrites it, then idles;
    // the superseded read is truncated in one batch, and later requests carry
    // its stub, not its text.
    let body = "fn add(a: i32, b: i32) -> i32 { a - b }\n".repeat(80);
    let idle = serde_json::json!({"content": "checking", "tool_calls": [{"name": "list_dir", "arguments": {}}]});
    let mut steps = vec![
        serde_json::json!({"content": "", "tool_calls": [{"name": "read_file", "arguments": {"path": "lib.rs"}}]}),
        serde_json::json!({"content": "", "tool_calls": [{"name": "write_file", "arguments": {"path": "lib.rs", "content": "fn add(a: i32, b: i32) -> i32 { a + b }\n"}}]}),
    ];
    steps.extend(std::iter::repeat(idle).take(4));
    steps.push(serde_json::json!({"content": "Done."}));
    let script = serde_json::json!({ "steps": steps });
    let file = body.clone();
    let r = run_full(
        script,
        quick_limits(),
        32_768,
        &AllowAll,
        move |ws| std::fs::write(ws.join("lib.rs"), &file).unwrap(),
        CancellationHandle::new(),
        &[],
        ContextPolicy {
            truncation: Some(TruncationSettings::default()),
            ..ContextPolicy::none()
        },
        &|_| {},
    );
    assert_eq!(r.report.stop, StopReason::Completed, "{:?}", r.report.stop);
    let items = r.ledger.items(&r.report.conversation_id).unwrap();
    let operations = r.ledger.operations(&r.report.conversation_id).unwrap();
    let read = items
        .iter()
        .find(|i| i.kind == ItemKind::ToolResult && i.content.contains("a - b"))
        .unwrap();
    let superseded: Vec<_> = operations
        .iter()
        .filter(|o| o.decided_by == catalysta_core::context::truncation::decider::SUPERSEDED)
        .collect();
    assert_eq!(superseded.len(), 1, "{operations:?}");
    assert_eq!(superseded[0].item_ids, vec![read.id.clone()]);
    let recorded = r
        .events
        .iter()
        .filter(|e| {
            matches!(
                e,
                AgentEvent::Step {
                    event: TurnEvent::ContextOperations(_),
                    ..
                }
            )
        })
        .count();
    assert_eq!(recorded, 1, "one batch, at one step's end");
    // The ledger still holds the original (AC-CX-3).
    assert!(read.content.contains("a - b"));
}

#[test]
fn segmentation_opens_and_closes_an_exploration_branch_in_a_run() {
    // PB-021 evidence (S7-02): three steps that only read, an edit, then a
    // reply. The exploration branch opens once the third read is answered and
    // closes once the edit is, holding the three reads with their results.
    let read = |p: &str| serde_json::json!({"content": "", "tool_calls": [{"name": "read_file", "arguments": {"path": p}}]});
    let script = serde_json::json!({"steps": [
        read("a.rs"), read("b.rs"), read("c.rs"),
        {"content": "", "tool_calls": [{"name": "edit_file", "arguments": {
            "path": "a.rs", "old_text": "a - b", "new_text": "a + b"}}]},
        {"content": "Done."}
    ]});
    let r = run_full(
        script,
        quick_limits(),
        32_768,
        &AllowAll,
        |ws| {
            for f in ["a.rs", "b.rs", "c.rs"] {
                std::fs::write(ws.join(f), "fn add(a: i32, b: i32) -> i32 { a - b }\n").unwrap();
            }
        },
        CancellationHandle::new(),
        &[],
        ContextPolicy {
            segmentation: Some(SegmentationSettings::default()),
            ..ContextPolicy::none()
        },
        &|_| {},
    );
    assert_eq!(r.report.stop, StopReason::Completed, "{:?}", r.report.stop);
    let items = r.ledger.items(&r.report.conversation_id).unwrap();
    let operations = r.ledger.operations(&r.report.conversation_id).unwrap();
    let kinds: Vec<OperationKind> = operations.iter().map(|o| o.kind).collect();
    assert_eq!(
        kinds,
        vec![OperationKind::BranchOpen, OperationKind::BranchClose],
        "{operations:?}"
    );
    assert!(operations
        .iter()
        .all(|o| o.decided_by == segmentation::decider::EXPLORATION));
    let all = branch::branches(&operations);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].status, Status::Closed(Outcome::Resolved));
    let members: Vec<_> = items
        .iter()
        .filter(|i| all[0].items.contains(&i.id))
        .collect();
    let calls: Vec<ToolCall> = members
        .iter()
        .filter(|m| m.kind == ItemKind::ToolCall)
        .flat_map(|m| serde_json::from_str::<Vec<ToolCall>>(&m.content).unwrap())
        .collect();
    assert_eq!(calls.len(), 3);
    assert!(calls.iter().all(|c| c.function_name == "read_file"));
    assert_eq!(
        members
            .iter()
            .filter(|m| m.kind == ItemKind::ToolResult)
            .count(),
        3,
        "every read's result is in the branch"
    );
    assert!(members.iter().all(|m| !m.content.contains("edit_file")));
    // Branch operations change no item's state: nothing is folded yet.
    assert!(operations.iter().all(|o| o.kind != OperationKind::Fold));
}

#[test]
fn a_summarizer_overflow_is_counted_in_the_run_report() {
    // Review fix: a fold summarizer request the server rejects as too long
    // must count as a server overflow even though the run goes on with the
    // deterministic digest. Three large reads make an exploration branch; four
    // more steps move it out of the recency window so it folds.
    let read = |p: &str| serde_json::json!({"content": "", "tool_calls": [{"name": "read_file", "arguments": {"path": p}}]});
    let list =
        serde_json::json!({"content": "", "tool_calls": [{"name": "list_dir", "arguments": {}}]});
    let script = serde_json::json!({"steps": [
        read("a.txt"), read("b.txt"), read("c.txt"),
        {"content": "", "tool_calls": [{"name": "edit_file", "arguments": {
            "path": "calc.txt", "old_text": "a - b", "new_text": "a + b"}}]},
        list.clone(), list.clone(), list.clone(), list,
        {"content": "Done."}
    ]});
    let r = run_full(
        script,
        quick_limits(),
        32_768,
        &AllowAll,
        |ws| {
            for f in ["a", "b", "c"] {
                std::fs::write(
                    ws.join(format!("{f}.txt")),
                    format!("{f}: the calculator keeps its state in one table.\n").repeat(120),
                )
                .unwrap();
            }
            std::fs::write(ws.join("calc.txt"), "a - b\n").unwrap();
        },
        CancellationHandle::new(),
        &["--overflow-summaries"],
        ContextPolicy {
            segmentation: Some(SegmentationSettings::default()),
            folding: Some(FoldSettings::default()),
            ..ContextPolicy::none()
        },
        &|_| {},
    );
    assert_eq!(r.report.stop, StopReason::Completed, "{:?}", r.report.stop);
    assert!(r.report.fold_attempts >= 1, "{:?}", r.report);
    assert!(r.report.summarizer_overflows >= 1, "{:?}", r.report);
    assert!(
        !r.report.server_overflow,
        "the run itself did not end on an overflow"
    );
}

#[test]
fn without_truncation_nothing_is_truncated() {
    let body = "x".repeat(4_000);
    let mut steps = vec![
        serde_json::json!({"content": "", "tool_calls": [{"name": "read_file", "arguments": {"path": "a.txt"}}]}),
        serde_json::json!({"content": "", "tool_calls": [{"name": "write_file", "arguments": {"path": "a.txt", "content": "y"}}]}),
    ];
    steps.extend(std::iter::repeat(serde_json::json!({"content": "", "tool_calls": [{"name": "list_dir", "arguments": {}}]})).take(4));
    steps.push(serde_json::json!({"content": "Done."}));
    let r = run(
        serde_json::json!({ "steps": steps }),
        quick_limits(),
        32_768,
        &AllowAll,
        move |ws| std::fs::write(ws.join("a.txt"), &body).unwrap(),
        CancellationHandle::new(),
    );
    let operations = r.ledger.operations(&r.report.conversation_id).unwrap();
    assert!(
        operations.iter().all(|o| o.kind == OperationKind::Drop),
        "{operations:?}"
    );
}

#[test]
fn the_step_limit_ends_the_run_with_a_reason() {
    let step = serde_json::json!({"content": "again", "tool_calls": [{"name": "list_dir", "arguments": {}}]});
    let script = serde_json::json!({"steps": vec![step; 10]});
    let limits = RunLimits {
        max_steps: 3,
        ..quick_limits()
    };
    let r = run(
        script,
        limits,
        16_384,
        &AllowAll,
        |_| {},
        CancellationHandle::new(),
    );
    assert_eq!(
        r.report.stop,
        StopReason::LimitReached {
            limit: Limit::Steps
        }
    );
    assert_eq!(r.report.steps, 3);
}

#[test]
fn the_token_limit_ends_the_run_with_a_reason() {
    let step = serde_json::json!({"content": "again", "tool_calls": [{"name": "list_dir", "arguments": {}}]});
    let script = serde_json::json!({"steps": vec![step; 10]});
    let limits = RunLimits {
        max_total_tokens: 1,
        ..quick_limits()
    };
    let r = run(
        script,
        limits,
        16_384,
        &AllowAll,
        |_| {},
        CancellationHandle::new(),
    );
    assert_eq!(
        r.report.stop,
        StopReason::LimitReached {
            limit: Limit::TotalTokens
        }
    );
    assert_eq!(r.report.steps, 1);
}

#[cfg(windows)]
#[test]
fn the_wall_clock_limit_bounds_a_running_tool() {
    let script = serde_json::json!({"steps": [
        {"content": "waiting", "tool_calls": [{"name": "run_command", "arguments": {
            "command": "Start-Sleep -Seconds 30", "timeout_seconds": 60}}]}
    ]});
    let limits = RunLimits {
        max_wall_clock: Duration::from_secs(4),
        ..quick_limits()
    };
    let started = std::time::Instant::now();
    let r = run(
        script,
        limits,
        16_384,
        &AllowAll,
        |_| {},
        CancellationHandle::new(),
    );
    assert_eq!(
        r.report.stop,
        StopReason::LimitReached {
            limit: Limit::WallClock
        },
        "{:?}",
        r.report
    );
    assert!(started.elapsed() < Duration::from_secs(20));
    // Stopped by the run's limit, not by its own timeout: interrupted, never
    // counted as a failed call (which would inflate M9).
    assert_eq!(r.report.failed_tool_calls, 0, "{:?}", r.report);
    let last_state = r
        .events
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Tool(t) => Some(t.state),
            _ => None,
        })
        .next_back();
    assert_eq!(
        last_state,
        Some(catalysta_core::tools::lifecycle::ExecutionState::Interrupted)
    );
}

#[test]
fn the_guard_refuses_once_tool_output_fills_a_small_window() {
    let step = serde_json::json!({"content": "", "tool_calls": [{"name": "read_file", "arguments": {"path": "big.txt"}}]});
    let script = serde_json::json!({"steps": vec![step; 40]});
    let r = run(
        script,
        quick_limits(),
        4_096,
        &AllowAll,
        |ws| {
            let text: String = (0..3_000)
                .map(|i| format!("line {i} with some words\n"))
                .collect();
            std::fs::write(ws.join("big.txt"), text).unwrap();
        },
        CancellationHandle::new(),
    );
    match &r.report.stop {
        StopReason::BudgetRefused { refusal } => {
            assert!(refusal.estimate > refusal.input_budget)
        }
        other => panic!("expected a guard refusal, got {other:?}"),
    }
    assert!(r.report.steps > 2, "several reads fit first");
    assert!(r.report.peak_estimate <= r.report.input_budget.unwrap());
    let capped = r.ledger.items(&r.report.conversation_id).unwrap();
    assert!(capped
        .iter()
        .filter(|i| i.kind == ItemKind::ToolResult)
        .all(|i| i
            .content
            .contains("[elided: tool output, read_file big.txt")));
}

#[test]
fn malformed_and_unknown_calls_are_answered_and_counted() {
    let script = serde_json::json!({"steps": [
        {"content": "", "tool_calls": [
            {"name": "read_file", "arguments": "{\"path\": "},
            {"name": "teleport", "arguments": {}},
            {"name": "read_file", "arguments": {"path": 7}}
        ]},
        {"content": "Recovered."}
    ]});
    let r = run(
        script,
        quick_limits(),
        16_384,
        &AllowAll,
        |_| {},
        CancellationHandle::new(),
    );
    assert_eq!(r.report.stop, StopReason::Completed);
    assert_eq!(r.report.malformed_tool_calls, 3);
    let results: Vec<String> = r
        .ledger
        .items(&r.report.conversation_id)
        .unwrap()
        .into_iter()
        .filter(|i| i.kind == ItemKind::ToolResult)
        .map(|i| i.content)
        .collect();
    assert!(results[0].starts_with("error (invalid_arguments): the arguments are not valid JSON"));
    assert!(results[1].contains("no tool named `teleport`"));
    assert!(results[2].contains("`path` must be a string"));
}

#[test]
fn a_denied_call_is_reported_to_the_model() {
    let script = serde_json::json!({"steps": [
        {"content": "", "tool_calls": [{"name": "write_file", "arguments": {"path": "x.txt", "content": "x"}}]},
        {"content": "Could not write."}
    ]});
    let dir_check = std::cell::Cell::new(None);
    let r = run(
        script,
        quick_limits(),
        16_384,
        &ReadOnlyPolicy,
        |ws| dir_check.set(Some(ws.join("x.txt"))),
        CancellationHandle::new(),
    );
    assert_eq!(r.report.stop, StopReason::Completed);
    assert_eq!(r.report.denied_tool_calls, 1);
    assert!(!dir_check.take().unwrap().exists());
    let denied = r
        .events
        .iter()
        .find_map(|e| match e {
            AgentEvent::ToolResult { result, .. } => Some(result.clone()),
            _ => None,
        })
        .unwrap();
    assert!(denied.content.contains("not allowed in read-only mode"));
}

#[cfg(windows)]
#[test]
fn cancelling_mid_tool_stops_the_run() {
    // Cancel once the command is running, not on a fixed timer: under load a
    // timer could fire before the tool started, and the run then stopped
    // cancelled with no interrupted execution (K-031).
    let script = serde_json::json!({"steps": [
        {"content": "", "tool_calls": [{"name": "run_command", "arguments": {"command": "Start-Sleep -Seconds 30"}}]},
        {"content": "never"}
    ]});
    let cancel = CancellationHandle::new();
    let cancelled_at = std::sync::Arc::new(std::sync::Mutex::new(None));
    let watch = {
        let (cancel, cancelled_at) = (cancel.clone(), cancelled_at.clone());
        move |event: &AgentEvent| {
            if let AgentEvent::Tool(t) = event {
                if t.state == ExecutionState::Running {
                    let (cancel, cancelled_at) = (cancel.clone(), cancelled_at.clone());
                    // Let the command get going, then cancel it mid-run.
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(500));
                        *cancelled_at.lock().unwrap() = Some(std::time::Instant::now());
                        cancel.cancel();
                    });
                }
            }
        }
    };
    let r = run_full(
        script,
        quick_limits(),
        16_384,
        &AllowAll,
        |_| {},
        cancel,
        &[],
        ContextPolicy::none(),
        &watch,
    );
    assert_eq!(r.report.stop, StopReason::Cancelled, "{:?}", r.report);
    let cancelled_at = cancelled_at
        .lock()
        .unwrap()
        .expect("the command reached running");
    assert!(
        cancelled_at.elapsed() < Duration::from_secs(15),
        "the run stopped {:?} after the cancel",
        cancelled_at.elapsed()
    );
    let transitions = r.ledger.transitions(&r.report.run_id).unwrap();
    assert_eq!(
        transitions.last().map(|t| t.state),
        Some(ExecutionState::Interrupted)
    );
}

#[test]
fn a_server_overflow_is_reported_as_such() {
    // The server's real window (500) is far smaller than the profile says, so
    // the guard passes and the server rejects the request.
    let script = serde_json::json!({"steps": [{"content": "never"}]});
    let r = run_with_mock_args(
        script,
        quick_limits(),
        16_384,
        &AllowAll,
        |_| {},
        CancellationHandle::new(),
        &["--context-window", "500"],
    );
    assert!(
        matches!(r.report.stop, StopReason::Failed { .. }),
        "{:?}",
        r.report
    );
    assert!(r.report.server_overflow);
    let ok = run(
        serde_json::json!({"steps": [{"content": "fine"}]}),
        quick_limits(),
        16_384,
        &AllowAll,
        |_| {},
        CancellationHandle::new(),
    );
    assert!(!ok.report.server_overflow);
}

#[test]
fn the_wall_clock_limit_stops_an_in_flight_model_request() {
    // The mock waits 20 s before its reply starts; the run's limit is 2 s.
    let script = serde_json::json!({"steps": [{"content": "too late"}]});
    let limits = RunLimits {
        max_wall_clock: Duration::from_secs(2),
        ..quick_limits()
    };
    let started = std::time::Instant::now();
    let r = run_with_mock_args(
        script,
        limits,
        16_384,
        &AllowAll,
        |_| {},
        CancellationHandle::new(),
        &["--start-delay-ms", "20000"],
    );
    assert_eq!(
        r.report.stop,
        StopReason::LimitReached {
            limit: Limit::WallClock
        },
        "{:?}",
        r.report
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
}
