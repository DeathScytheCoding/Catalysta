//! Retention probes rebuild each step's request exactly and never write to
//! the run's ledger (S7-07).
//!
//! Each arm runs a deterministic session against an in-process provider
//! that records every request (the session of `arm_equivalence.rs`). For
//! every main request, `probe::as_sent` on the finished ledger must give the
//! same messages; then the run is probed, and the ledger is unchanged.
#![cfg(windows)]

use std::sync::Mutex;
use std::time::Duration;

use catalysta_core::agent::{
    run_loop, AgentDeps, Decision, RunConfig, RunLimits, StopReason, ToolPolicy,
};
use catalysta_core::context::pipeline::TurnDeps;
use catalysta_core::context::{view, LedgerStore, MemoryLedgerStore};
use catalysta_core::conversation::models::{NormalizedResponse, ToolCall};
use catalysta_core::conversation::Message;
use catalysta_core::provider::capabilities::ModelCapabilities;
use catalysta_core::provider::errors::ProviderError;
use catalysta_core::provider::openai::{ModelInfo, ProviderConnectivity};
use catalysta_core::provider::traits::{ChatOptions, Provider};
use catalysta_core::request_queue::{CancellationHandle, RequestQueue};
use catalysta_core::tools::{builtin_registry, ToolSpec};
use catalysta_core::workspace::Workspace;
use catalysta_exp::plan::{arm, Endpoint};
use catalysta_exp::probe::{self, Needle, ProbeDeps};
use catalysta_exp::run::{experiment_shell, profile_for};

struct AllowAll;

impl ToolPolicy for AllowAll {
    fn decide(&self, _spec: &ToolSpec, _call: &ToolCall) -> Decision {
        Decision::Allow
    }
}

/// The scripted session: reads of large files, writes, edits, re-reads.
fn script() -> Vec<(&'static str, serde_json::Value)> {
    let mut steps = Vec::new();
    for i in 1..=14 {
        steps.push((
            "read_file",
            serde_json::json!({ "path": format!("src/big{i}.txt") }),
        ));
        if i % 4 == 0 {
            steps.push((
                "write_file",
                serde_json::json!({ "path": format!("out/n{i}.txt"), "content": format!("note {i}\n") }),
            ));
        }
        if i % 5 == 0 {
            steps.push((
                "edit_file",
                serde_json::json!({ "path": "out/n4.txt", "old_text": "note", "new_text": "Note" }),
            ));
            steps.push(("read_file", serde_json::json!({ "path": "src/big1.txt" })));
        }
    }
    steps.push(("list_dir", serde_json::json!({ "path": "out" })));
    steps
}

/// A valid digest for a summarizer request: every file-changing call in the
/// transcript listed, every other field empty.
fn digest(transcript: &str) -> String {
    let mut files: Vec<String> = Vec::new();
    for line in transcript.lines() {
        let Some(rest) = line.strip_prefix("### result of ") else {
            continue;
        };
        let Some((tool, args)) = rest.split_once(' ') else {
            continue;
        };
        if ![
            "edit_file",
            "write_file",
            "delete_file",
            "move_file",
            "copy_file",
        ]
        .contains(&tool)
        {
            continue;
        }
        if let Ok(args) = serde_json::from_str::<serde_json::Value>(args) {
            if let Some(p) = args.get("path").and_then(|v| v.as_str()) {
                if !files.iter().any(|f| f == p) {
                    files.push(p.to_string());
                }
            }
        }
    }
    serde_json::json!({
        "next_steps": ["read the files"], "decisions": [], "files_read": [], "files_modified": files,
        "commands": [], "errors": [], "open_issues": [], "facts": []
    })
    .to_string()
}

#[derive(Debug, Default)]
struct Recorder {
    step: Mutex<usize>,
    requests: Mutex<Vec<serde_json::Value>>,
}

impl Provider for Recorder {
    fn id(&self) -> &str {
        "recorder"
    }
    fn display_name(&self) -> &str {
        "Recorder"
    }
    fn check_connectivity(&self) -> ProviderConnectivity {
        ProviderConnectivity::Connected {
            message: String::new(),
        }
    }
    fn discover_models(&self) -> Vec<ModelInfo> {
        Vec::new()
    }
    fn probe_capabilities(&self) -> ModelCapabilities {
        ModelCapabilities::default()
    }
    fn chat(
        &self,
        messages: Vec<Message>,
        cancel: Option<CancellationHandle>,
        on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        self.chat_with_options(messages, &ChatOptions::default(), cancel, on_event)
    }
    fn chat_with_options(
        &self,
        messages: Vec<Message>,
        options: &ChatOptions,
        _cancel: Option<CancellationHandle>,
        _on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        self.requests.lock().unwrap().push(serde_json::json!({
            "messages": serde_json::to_value(&messages).unwrap(),
            "options": format!("{options:?}"),
        }));
        let chars: usize = messages.iter().map(|m| m.content.len()).sum();
        let summarizer = messages
            .first()
            .is_some_and(|m| m.content.starts_with("You write the handoff notes"));
        let mut response = if summarizer {
            NormalizedResponse::text(digest(&messages[1].content))
        } else {
            let mut step = self.step.lock().unwrap();
            let steps = script();
            let response = match steps.get(*step) {
                Some((name, args)) => {
                    let mut r = NormalizedResponse::text(format!("step {}", *step));
                    r.tool_calls = vec![ToolCall {
                        id: format!("call_{}", *step),
                        function_name: name.to_string(),
                        arguments: args.clone(),
                    }];
                    r
                }
                None => NormalizedResponse::text("Done."),
            };
            *step += 1;
            response
        };
        response.usage_reported = true;
        response.usage.prompt_tokens = (chars / 4) as u32 + 20;
        response.usage.completion_tokens = 30;
        response.usage.total_tokens = response.usage.prompt_tokens + 30;
        Ok(response)
    }
}

fn is_summarizer(messages: &[Message]) -> bool {
    messages.first().is_some_and(|m| {
        m.content.starts_with("You write the handoff notes")
            || m.content.starts_with("You summarize")
    })
}

/// Answers probe requests with fixed lines (and everything else as the
/// session's recorder).
#[derive(Debug)]
struct Prober;

impl Provider for Prober {
    fn id(&self) -> &str {
        "prober"
    }
    fn display_name(&self) -> &str {
        "Prober"
    }
    fn check_connectivity(&self) -> ProviderConnectivity {
        ProviderConnectivity::Connected {
            message: String::new(),
        }
    }
    fn discover_models(&self) -> Vec<ModelInfo> {
        Vec::new()
    }
    fn probe_capabilities(&self) -> ModelCapabilities {
        ModelCapabilities::default()
    }
    fn chat(
        &self,
        _messages: Vec<Message>,
        _cancel: Option<CancellationHandle>,
        _on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        Ok(NormalizedResponse::text("1. Thistle\n2. no, never"))
    }
}

#[test]
fn as_sent_rebuilds_every_request_and_probing_writes_nothing() {
    for arm_id in ["R", "A", "B", "C", "D"] {
        let dir =
            std::env::temp_dir().join(format!("catalysta-probe-{arm_id}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("out")).unwrap();
        for i in 1..=14 {
            let text: String = (0..200)
                .map(|line| format!("big{i} line {line}: the ledger keeps every item.\n"))
                .collect();
            std::fs::write(dir.join(format!("src/big{i}.txt")), text).unwrap();
        }
        let endpoint: Endpoint = serde_json::from_value(serde_json::json!({
            "base_url": "http://unused", "model": "recorder", "max_output_tokens": 4096,
            "thinking": true, "reasoning_level": "high", "thinking_budget_tokens": 4096
        }))
        .unwrap();
        let arm = arm(arm_id).unwrap();
        let profile = profile_for(&endpoint, &arm, "http://unused");
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let provider = Recorder::default();
        let registry = builtin_registry(experiment_shell());
        let workspace = Workspace::new(&dir).unwrap();
        let conversation = ledger.create_conversation("probe").unwrap();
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
            policy: &AllowAll,
            workspace: &workspace,
        };
        let config = RunConfig {
            review_every: None,
            finish: Default::default(),
            conversation_id: &conversation.id,
            system_prompt: Some("You are a coding agent. Use the tools."),
            prompt: "Read every file in src and keep notes in out.",
            limits: RunLimits {
                max_steps: 80,
                max_total_tokens: 100_000_000,
                max_wall_clock: Duration::from_secs(600),
                tool_timeout: Duration::from_secs(60),
            },
            seed: Some(1),
            policy: arm.policy,
        };
        let report = run_loop(&deps, &config, &CancellationHandle::new(), &mut |_| {});
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(report.stop, StopReason::Completed, "{arm_id}: {report:?}");

        let items = ledger.items(&conversation.id).unwrap();
        let ops = ledger.operations(&conversation.id).unwrap();
        let main: Vec<Vec<Message>> = provider
            .requests
            .lock()
            .unwrap()
            .iter()
            .map(|r| serde_json::from_value::<Vec<Message>>(r["messages"].clone()).unwrap())
            .filter(|m| !is_summarizer(m))
            .collect();
        assert_eq!(
            main.len(),
            probe::step_count(&items),
            "{arm_id}: one request per step"
        );
        for (k, sent) in main.iter().enumerate() {
            let (kept, kept_ops) = probe::as_sent(&items, &ops, Some(k));
            let rebuilt = view::to_messages(&view::sent_items(&view::compute(&kept, &kept_ops)));
            assert_eq!(&rebuilt, sent, "{arm_id}: step {k} rebuilt differently");
        }

        let needles: Vec<Needle> = serde_json::from_value(serde_json::json!([
            {"id": "N01", "kind": "incidental", "fact": "", "probe": "Bot?", "answer": "Thistle"},
            {"id": "N02", "kind": "decision", "fact": "", "probe": "Reasoning?", "answer": "no"}
        ]))
        .unwrap();
        let tools = registry.openai_tools();
        let probe_deps = ProbeDeps {
            provider: &Prober,
            profile: &profile,
            calibration: &ledger,
            tools: &tools,
            seed: Some(1),
        };
        let record = probe::probe_run(&probe_deps, "run", &items, &ops, &needles).unwrap();
        assert_eq!(record.checkpoints.len(), 2);
        for c in &record.checkpoints {
            assert!(!c.skipped, "{arm_id}: {c:?}");
            assert_eq!(c.correct, vec![true, true], "{arm_id}: {c:?}");
        }
        assert_eq!(
            record.checkpoint("mid").unwrap().used_step,
            Some(main.len() / 2)
        );
        assert_eq!(
            ledger.items(&conversation.id).unwrap(),
            items,
            "probing writes no items"
        );
        assert_eq!(ledger.operations(&conversation.id).unwrap(), ops);
    }
}

/// For runs recorded before the exact counts existed (Arm R's reused runs):
/// set `PROBE_CHECK_DIR` to a run output folder; every step rebuilt by time
/// must reproduce the raw estimate its usage report recorded.
#[test]
#[ignore]
fn time_cut_requests_match_recorded_estimates() {
    use catalysta_core::context::{estimate, SqliteLedgerStore};
    let dir = std::path::PathBuf::from(std::env::var("PROBE_CHECK_DIR").unwrap());
    let tools = builtin_registry(experiment_shell()).openai_tools();
    let mut checked = 0;
    for entry in std::fs::read_dir(dir.join("runs")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("sqlite") {
            continue;
        }
        let ledger = SqliteLedgerStore::open(&path).unwrap();
        let conv = &ledger.conversations().unwrap()[0].id;
        let items = ledger.items(conv).unwrap();
        let ops = ledger.operations(conv).unwrap();
        let recorded: Vec<u64> = items
            .iter()
            .filter(|i| i.kind == catalysta_core::context::ItemKind::UsageReport)
            .filter_map(|i| serde_json::from_str::<serde_json::Value>(&i.content).ok())
            .filter(|v| v.get("purpose").is_none())
            .map(|v| v["raw_estimate"].as_u64().unwrap())
            .collect();
        assert_eq!(recorded.len(), probe::step_count(&items));
        for (k, want) in recorded.iter().enumerate() {
            let (kept, kept_ops) = probe::as_sent(&items, &ops, Some(k));
            let raw = view::raw_estimate(&view::sent_items(&view::compute(&kept, &kept_ops)))
                + estimate::tools_tokens(&tools);
            assert_eq!(u64::from(raw), *want, "{}: step {k}", path.display());
            checked += 1;
        }
    }
    println!("checked {checked} steps");
    assert!(checked > 0);
}
