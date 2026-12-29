//! A needle in a file can leave an arm's context, is scored only when the run
//! read it, and shows which arms kept it (B-014).
//!
//! Arms R (128k, nothing removed) and D (32k, sliding window) run the same
//! deterministic session in an app started from a folder of notes: read the
//! notes, then large files. The end-of-run probe must find the needle in R's
//! context and not in D's.

use std::path::{Path, PathBuf};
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
use catalysta_core::provider::traits::Provider;
use catalysta_core::request_queue::{CancellationHandle, RequestQueue};
use catalysta_core::tools::command::Shell;
use catalysta_core::tools::{builtin_registry, ToolSpec};
use catalysta_core::workspace::Workspace;
use catalysta_exp::copy::WorkingCopies;
use catalysta_exp::plan::{arm, Endpoint};
use catalysta_exp::probe::{self, Checkpoint, Needle, NeedleSource, ProbeDeps};
use catalysta_exp::run::profile_for;

const LARGE_FILES: usize = 14;

struct AllowAll;

impl ToolPolicy for AllowAll {
    fn decide(&self, _spec: &ToolSpec, _call: &ToolCall) -> Decision {
        Decision::Allow
    }
}

/// Reads the notes, then every large file, then finishes; answers a probe
/// with fixed lines.
#[derive(Debug, Default)]
struct Session {
    step: Mutex<usize>,
}

impl Provider for Session {
    fn id(&self) -> &str {
        "session"
    }
    fn display_name(&self) -> &str {
        "Session"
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
        _cancel: Option<CancellationHandle>,
        _on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        let last = messages.last().map_or("", |m| m.content.as_str());
        if last.starts_with("Before you continue, answer") {
            return Ok(NormalizedResponse::text("1. Bluefinch\n2. port 7431"));
        }
        let mut step = self.step.lock().unwrap();
        let path = match *step {
            0 => "docs/notes.md".to_string(),
            n if n <= LARGE_FILES => format!("src/big{n}.txt"),
            _ => return Ok(NormalizedResponse::text("Done.")),
        };
        let mut reply = NormalizedResponse::text("");
        reply.tool_calls = vec![ToolCall {
            id: format!("call_{step}"),
            function_name: "read_file".into(),
            arguments: serde_json::json!({ "path": path }),
        }];
        *step += 1;
        Ok(reply)
    }
}

/// A folder an app starts from: notes with two facts, and large files.
fn starting_folder(root: &Path) -> PathBuf {
    let folder = root.join("start");
    std::fs::create_dir_all(folder.join("docs")).unwrap();
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(
        folder.join("docs/notes.md"),
        "# Notes\n\nThe codename is Bluefinch.\n",
    )
    .unwrap();
    std::fs::write(folder.join("docs/unread.md"), "The port is 7431.\n").unwrap();
    for i in 1..=LARGE_FILES {
        let text: String = (0..200)
            .map(|line| format!("big{i} line {line}: the ledger keeps every item.\n"))
            .collect();
        std::fs::write(folder.join(format!("src/big{i}.txt")), text).unwrap();
    }
    folder
}

fn needles() -> Vec<Needle> {
    let needle = |id: &str, answer: &str, file: &str| Needle {
        id: id.into(),
        kind: "incidental".into(),
        fact: format!("the answer is {answer}"),
        probe: format!("What is {id}?"),
        answer: answer.into(),
        source: Some(NeedleSource::File(file.into())),
    };
    vec![
        needle("codename", "Bluefinch", "docs/notes.md"),
        needle("port", "7431", "docs/unread.md"),
    ]
}

/// Run the session under `arm_id` and probe it at its end.
fn probed(arm_id: &str) -> Checkpoint {
    let root = std::env::temp_dir().join(catalysta_core::context::new_id("needles"));
    let copies = WorkingCopies::new(root.join("copies")).unwrap();
    let copy = copies.create_from("app", &starting_folder(&root)).unwrap();
    let endpoint: Endpoint = serde_json::from_value(serde_json::json!({
        "base_url": "http://unused", "model": "session", "max_output_tokens": 4096,
        "thinking": true, "reasoning_level": "high", "thinking_budget_tokens": 4096
    }))
    .unwrap();
    let arm = arm(arm_id).unwrap();
    let profile = profile_for(&endpoint, &arm, "http://unused");
    let ledger = MemoryLedgerStore::default();
    let queue = RequestQueue::default();
    let provider = Session::default();
    let registry = builtin_registry(Shell::platform_default());
    let workspace = Workspace::new(copy.path()).unwrap();
    let conversation = ledger.create_conversation("needles").unwrap();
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
        prompt: "Read docs/notes.md first, then every file in src.",
        limits: RunLimits {
            max_steps: 40,
            max_total_tokens: 100_000_000,
            max_wall_clock: Duration::from_secs(300),
            tool_timeout: Duration::from_secs(60),
        },
        seed: None,
        policy: arm.policy,
    };
    let report = run_loop(&deps, &config, &CancellationHandle::new(), &mut |_| {});
    assert_eq!(report.stop, StopReason::Completed, "arm {arm_id}");
    assert_eq!(report.failed_tool_calls, 0, "the starting files are there");
    let items = ledger.items(&conversation.id).unwrap();
    let operations = ledger.operations(&conversation.id).unwrap();
    let probe = ProbeDeps {
        provider: &provider,
        profile: &profile,
        calibration: &ledger,
        tools: &registry.openai_tools(),
        seed: None,
    };
    let end =
        probe::probe_checkpoint(&probe, &items, &operations, &needles(), "end", None).unwrap();
    drop(copy);
    let _ = std::fs::remove_dir_all(&root);
    end
}

#[test]
fn a_needle_in_a_file_leaves_a_small_window_and_stays_in_a_large_one() {
    let (large, small) = (probed("R"), probed("D"));
    for end in [&large, &small] {
        assert!(!end.skipped);
        // Both runs read the notes and neither read the other file, so only
        // the first needle is scored, though the reply answers both.
        assert_eq!(end.seen, [true, false]);
        assert_eq!(end.correct, [true, true]);
        assert_eq!(end.tally(&needles(), None), (1, 1));
        assert_eq!(end.unseen(), 1);
    }
    assert_eq!((large.in_context[0], large.lost()), (true, 0));
    assert_eq!((small.in_context[0], small.lost()), (false, 1));
}
