//! Agent soak with folding (S7-05, D-064(10)): measured, not gating.
//!
//! The chat soak (`context_soak.rs`) has no tool calls, so it never forms a
//! branch. This soak runs a scripted 150-step coding session through the real
//! agent loop against the mock, which counts tokens its own way and rejects
//! any request over its window: ten-step cycles of four reads (an
//! exploration), an edit, a failing check, a fix, the passing check, a
//! listing, and a re-read. It runs at 8k, 16k, and 32k under the Sprint 6
//! product policy and under the product policy plus folding (EXP-1 Arm C's
//! machinery), and reports:
//!
//! * AC-CX-1 (asserted): every run completes; no request is rejected by the
//!   mock (no overflow retries, no summarizer overflows).
//! * AC-CX-2 (measured): compactions per 100 steps.
//! * AC-CX-6 (measured): median compression of folds whose branch is at
//!   least 2,000 tokens.
//! * AC-CX-8 (measured): p95 utilization after the first 30 steps.
#![cfg(windows)]

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use catalysta_core::agent::{
    run_loop, AgentDeps, AgentEvent, Decision, RunConfig, RunLimits, StopReason, ToolPolicy,
};
use catalysta_core::context::folding::FoldSettings;
use catalysta_core::context::pipeline::{TurnDeps, TurnEvent, TurnWarning};
use catalysta_core::context::policy::ContextPolicy;
use catalysta_core::context::segmentation::SegmentationSettings;
use catalysta_core::context::{ItemKind, LedgerStore, MemoryLedgerStore};
use catalysta_core::conversation::models::ToolCall;
use catalysta_core::provider::openai::OpenAiCompatibleProvider;
use catalysta_core::request_queue::{CancellationHandle, RequestQueue};
use catalysta_core::settings::ProviderProfile;
use catalysta_core::tools::command::Shell;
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

struct AllowAll;

impl ToolPolicy for AllowAll {
    fn decide(&self, _spec: &ToolSpec, _call: &ToolCall) -> Decision {
        Decision::Allow
    }
}

const STEPS: usize = 150;
const FILES: usize = 60;

fn script() -> serde_json::Value {
    let call = |name: &str, args: serde_json::Value| serde_json::json!({"content": "", "tool_calls": [{"name": name, "arguments": args}]});
    let mut steps = Vec::new();
    let mut cycle = 0;
    while steps.len() < STEPS {
        let base = (cycle * 4) % FILES;
        for k in 0..4 {
            steps.push(call(
                "read_file",
                serde_json::json!({"path": format!("src/m{}.rs", base + k)}),
            ));
        }
        steps.push(call(
            "edit_file",
            serde_json::json!({"path": format!("src/m{base}.rs"), "old_text": "value", "new_text": "valve"}),
        ));
        let check = format!("if exist ok{cycle}.txt (echo checks pass) else (echo check {cycle} failed & exit /b 1)");
        steps.push(call("run_command", serde_json::json!({"command": check})));
        steps.push(call(
            "write_file",
            serde_json::json!({"path": format!("ok{cycle}.txt"), "content": "ok"}),
        ));
        steps.push(call("run_command", serde_json::json!({"command": check})));
        steps.push(call("list_dir", serde_json::json!({"path": "src"})));
        steps.push(call(
            "read_file",
            serde_json::json!({"path": format!("src/m{}.rs", (base + 1) % FILES)}),
        ));
        cycle += 1;
    }
    steps.truncate(STEPS);
    steps.push(serde_json::json!({"content": "Done."}));
    serde_json::json!({ "steps": steps })
}

struct Measured {
    window: u32,
    folding: bool,
    stop: StopReason,
    steps: u32,
    compactions: u32,
    folds: u32,
    compression_median: Option<f64>,
    p95_utilization: f64,
    overflow_retries: u32,
    summarizer_overflows: u32,
}

fn soak(window: u32, folding: bool) -> Measured {
    let dir = Temp::new(&format!("soak-{window}-{folding}"));
    let ws = dir.0.join("ws");
    std::fs::create_dir_all(ws.join("src")).unwrap();
    for f in 0..FILES {
        let text: String = (0..90)
            .map(|l| format!("pub fn f{f}_{l}(value: u32) -> u32 {{ value * {l} + {f} }}\n"))
            .collect();
        std::fs::write(ws.join(format!("src/m{f}.rs")), text).unwrap();
    }
    let window_arg = window.to_string();
    let (_mock, base_url) = start_mock(&dir, script(), &["--context-window", &window_arg]);
    let ledger = MemoryLedgerStore::default();
    let queue = RequestQueue::default();
    let profile = profile(&base_url, window);
    let provider = OpenAiCompatibleProvider::new(profile.clone());
    let registry = builtin_registry(Shell::cmd());
    let workspace = Workspace::new(&ws).unwrap();
    let conversation = ledger.create_conversation("soak").unwrap();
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
    let mut policy = ContextPolicy::product();
    if folding {
        policy.segmentation = Some(SegmentationSettings::default());
        policy.folding = Some(FoldSettings::default());
    }
    let config = RunConfig {
        review_every: None,
        finish: Default::default(),
        conversation_id: &conversation.id,
        system_prompt: Some("You are a coding agent. Use the tools."),
        prompt: "Fix every module in src, checking as you go.",
        limits: RunLimits {
            max_steps: (STEPS + 20) as u32,
            max_total_tokens: 1_000_000_000,
            max_wall_clock: Duration::from_secs(900),
            tool_timeout: Duration::from_secs(60),
        },
        seed: None,
        policy,
    };
    let mut ratios = Vec::new();
    let mut overflow_retries = 0;
    let mut summarizer_overflows = 0;
    let report = run_loop(&deps, &config, &CancellationHandle::new(), &mut |e| {
        if let AgentEvent::Step { event, .. } = e {
            match event {
                TurnEvent::Warning(TurnWarning::ServerOverflowRetried { .. }) => {
                    overflow_retries += 1
                }
                TurnEvent::Compacted { report, .. } => {
                    summarizer_overflows += u32::from(report.summarizer_overflow)
                }
                TurnEvent::Folded { report, .. } => {
                    summarizer_overflows += u32::from(report.summarizer_overflow);
                    if report.original_tokens >= 2_000 && report.summary_tokens > 0 {
                        ratios.push(
                            f64::from(report.original_tokens) / f64::from(report.summary_tokens),
                        );
                    }
                }
                _ => {}
            }
        }
    });
    ratios.sort_by(f64::total_cmp);
    let mut utilization: Vec<f64> = ledger
        .items(&conversation.id)
        .unwrap()
        .iter()
        .filter(|i| i.kind == ItemKind::UsageReport)
        .filter_map(|i| serde_json::from_str::<serde_json::Value>(&i.content).ok())
        .filter(|v| v.get("purpose").is_none())
        .filter_map(|v| v["utilization"].as_f64())
        .skip(30)
        .collect();
    utilization.sort_by(f64::total_cmp);
    let p95 = utilization
        .get(((utilization.len() as f64 - 1.0) * 0.95).round() as usize)
        .copied()
        .unwrap_or(0.0);
    Measured {
        window,
        folding,
        stop: report.stop.clone(),
        steps: report.steps,
        compactions: report.compactions,
        folds: report.folds,
        compression_median: (!ratios.is_empty()).then(|| ratios[ratios.len() / 2]),
        p95_utilization: p95,
        overflow_retries,
        summarizer_overflows,
    }
}

fn assert_safe(m: &Measured) {
    assert_eq!(
        m.stop,
        StopReason::Completed,
        "{}k folding={}",
        m.window / 1024,
        m.folding
    );
    assert_eq!(
        m.overflow_retries,
        0,
        "{}k folding={}: the mock rejected a request",
        m.window / 1024,
        m.folding
    );
    assert_eq!(m.summarizer_overflows, 0);
}

/// The hardest case, in every test run: 8k with folding.
#[test]
fn an_agent_soak_at_8k_with_folding_never_overflows() {
    assert!(mock_binary().exists(), "run cargo build --workspace first");
    let m = soak(8_192, true);
    assert_safe(&m);
    assert!(m.folds > 0, "the session forms and folds branches");
}

/// The full matrix and its table (about 2.5 min):
/// `cargo test -p catalysta-core --test agent_soak -- --ignored --nocapture`.
#[test]
#[ignore]
fn agent_soak_with_folding_is_safe_and_reports_its_measures() {
    assert!(mock_binary().exists(), "run cargo build --workspace first");
    let mut results = Vec::new();
    for window in [8_192u32, 16_384, 32_768] {
        for folding in [false, true] {
            results.push(soak(window, folding));
        }
    }
    println!("| Window | Policy | Stop | Steps | Compactions per 100 steps | Folds | Median compression (branches >= 2k) | p95 U after step 30 | Overflow retries |");
    println!("|---|---|---|---:|---:|---:|---:|---:|---:|");
    for m in &results {
        println!(
            "| {} | {} | {:?} | {} | {:.2} | {} | {} | {:.2} | {} |",
            m.window,
            if m.folding {
                "product + folding"
            } else {
                "product"
            },
            m.stop,
            m.steps,
            f64::from(m.compactions) * 100.0 / f64::from(m.steps.max(1)),
            m.folds,
            m.compression_median
                .map_or("-".into(), |c| format!("{c:.1} : 1")),
            m.p95_utilization,
            m.overflow_retries,
        );
    }
    results.iter().for_each(assert_safe);
}
