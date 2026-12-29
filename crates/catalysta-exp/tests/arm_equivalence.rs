//! Arms A, B, and D send the requests they sent on the frozen runner's commit
//! (S7-06, D-064(8), R-045), except where D-065 and D-081 changed compaction and D-080 `write_file` (below).
//!
//! Folding was built into the pipeline the other arms share, so before the
//! scored runner is rebuilt for Arm C this test shows that A, B, and D are
//! unchanged. Each arm runs one deterministic session: a scripted, in-process
//! provider (summarizer requests answered with a valid digest, usage counted
//! from the request) against a workspace of large files, long enough to make
//! A compact, B truncate, and D drop steps at 32k. Every request
//! (messages and options) is recorded, with the random `ctx_` handles
//! replaced, and its fingerprint (FNV-1a of the canonical JSON) compared with
//! the golden files in `tests/golden/`.
//!
//! The golden files come from this same file run on `fcd5863`, the commit of
//! the frozen `bin-scored` runner, which wrote the full requests; they were
//! then reduced to fingerprints by this file in this tree:
//!
//! ```text
//! git worktree add <dir> fcd5863
//! copy this file to <dir>/crates/catalysta-exp/tests/
//! set ARM_EQUIVALENCE_RECORD=<full>   and run the test in <dir>
//! set ARM_EQUIVALENCE_FROM_FULL=<full> and run the test here
//! ```
//!
//! (On 2026-12-16 the full requests this tree sends were also byte-identical
//! to `fcd5863`'s.)
//!
//! **Since D-065** compaction absorbs earlier summaries (merged in without the
//! model) and its prompt states the digest's size cap. Arm A's golden was
//! re-recorded from the D-065 tree (`ARM_EQUIVALENCE_LABEL`); against
//! `fcd5863`'s full recording it differs in one request only: its compaction
//! request's system prompt gains the size-limit sentence (request 13).
//! B and D never compact in this session, so D-065 left theirs unchanged.
//!
//! **Since D-080** `write_file` has an append mode. All three goldens were
//! re-recorded from the D-080 tree; against full recordings of the tree before
//! it, every message is identical and the options differ only in
//! `write_file`'s tool definition.
//!
//! **Since D-081** compaction asks for 75% of its cap and carries a
//! work-in-progress section. Arm A's golden was re-recorded: requests 0 to 12
//! are unchanged; request 13, its compaction, differs in the size it states,
//! and later ones in the summary's added section. B and D are unchanged.
//!
//! **Since D-082** its prompt also asks for what the reasoning decided, which
//! changes request 13 only; the scripted session has no reasoning.
//!
//! **Since D-094** a summary names `context_recall` only in arms that have it,
//! which changes Arm A from request 14 on, and the tool's description says that
//! a summary's handle lists what it replaced, which changes Arm B's options.
//! D is unchanged. Both goldens were re-recorded.
//!
//! **Since D-097** (Sprint 11) the compaction request shows the user's request
//! and has new wording, and a summary has a new heading and next steps, which
//! changes Arm A from request 13 on. `context_recall`'s description says when
//! to use it, which changes Arm B's options only. D is unchanged. The goldens
//! of A and B were re-recorded.
#![cfg(windows)]

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use catalysta_core::agent::{
    run_loop, AgentDeps, Decision, RunConfig, RunLimits, StopReason, ToolPolicy,
};
use catalysta_core::context::pipeline::TurnDeps;
use catalysta_core::context::{LedgerStore, MemoryLedgerStore};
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

/// Replace each `ctx_` handle (16 hex digits from a random item id) with
/// `ctx_N`, numbered in order of first appearance, so requests compare.
fn normalize(text: &str, seen: &mut Vec<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("ctx_") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 4..];
        let hex: String = after
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        if hex.len() == 16 {
            let n = match seen.iter().position(|h| *h == hex) {
                Some(n) => n,
                None => {
                    seen.push(hex.clone());
                    seen.len() - 1
                }
            };
            out.push_str(&format!("ctx_{n}"));
            rest = &after[16..];
        } else {
            out.push_str("ctx_");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn session(arm_id: &str) -> Vec<serde_json::Value> {
    // Tests run in parallel: every session gets its own workspace.
    static SESSIONS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = SESSIONS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "catalysta-equivalence-{arm_id}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("out")).unwrap();
    for i in 1..=14 {
        let text: String = (0..200)
            .map(|line| {
                format!("big{i} line {line}: the ledger keeps every item, and views are rebuilt.\n")
            })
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
    let conversation = ledger.create_conversation("equivalence").unwrap();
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
        seed: Some(20261211),
        policy: arm.policy,
    };
    let report = run_loop(&deps, &config, &CancellationHandle::new(), &mut |_| {});
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(report.stop, StopReason::Completed, "{report:?}");
    let mut seen = Vec::new();
    let requests = provider.requests.into_inner().unwrap();
    requests
        .into_iter()
        .map(|r| serde_json::from_str(&normalize(&r.to_string(), &mut seen)).unwrap())
        .collect()
}

/// FNV-1a (64-bit) of a request's canonical JSON, as hex.
fn fingerprint(request: &serde_json::Value) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in serde_json::to_string(request).unwrap().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn golden(arm_id: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("arm-equivalence-{arm_id}.json"))
}

#[test]
fn arms_a_b_and_d_send_what_the_frozen_runner_sent_except_recorded_changes() {
    for arm_id in ["A", "B", "D"] {
        if let Ok(dir) = std::env::var("ARM_EQUIVALENCE_FROM_FULL") {
            let path = PathBuf::from(dir).join(format!("arm-equivalence-{arm_id}.json"));
            let full: Vec<serde_json::Value> =
                serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            let label = std::env::var("ARM_EQUIVALENCE_LABEL").unwrap_or_else(|_| "fcd5863".into());
            let golden_json = serde_json::json!({
                "recordedOn": label,
                "requests": full.iter().map(fingerprint).collect::<Vec<_>>(),
            });
            std::fs::create_dir_all(golden(arm_id).parent().unwrap()).unwrap();
            std::fs::write(
                golden(arm_id),
                serde_json::to_string_pretty(&golden_json).unwrap() + "\n",
            )
            .unwrap();
            continue;
        }
        let requests = session(arm_id);
        if let Ok(dir) = std::env::var("ARM_EQUIVALENCE_RECORD") {
            let path = PathBuf::from(dir).join(format!("arm-equivalence-{arm_id}.json"));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, serde_json::to_string_pretty(&requests).unwrap()).unwrap();
            continue;
        }
        let expected: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(golden(arm_id)).unwrap()).unwrap();
        let expected: Vec<&str> = expected["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(
            requests.len(),
            expected.len(),
            "arm {arm_id}: request count"
        );
        for (n, (got, want)) in requests.iter().zip(&expected).enumerate() {
            let text = serde_json::to_string_pretty(got).unwrap();
            assert_eq!(
                fingerprint(got),
                *want,
                "arm {arm_id}: request {n} differs from the golden; it is now:\n{}",
                &text[..text.len().min(4_000)]
            );
        }
    }
}

#[test]
fn the_session_exercises_each_arms_machinery() {
    // Guard against a script too short to test anything: A compacts, B
    // truncates (capped tool results keep it from needing compaction here;
    // A covers that path), D drops steps.
    let a = session("A");
    let b = session("B");
    let d = session("D");
    let has =
        |rs: &[serde_json::Value], text: &str| rs.iter().any(|r| r.to_string().contains(text));
    assert!(has(&a, "You write the handoff notes"), "A compacted");
    assert!(has(&b, "[elided:"), "B truncated");
    let first_user = |rs: &[serde_json::Value]| {
        rs.iter()
            .filter(|r| r.to_string().contains("step 0"))
            .count()
    };
    assert!(first_user(&d) < d.len(), "D dropped its oldest steps");
}
