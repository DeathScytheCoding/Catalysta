//! Zero-overflow soak (AC-CX-1, reduced scope for Sprint 4).
//!
//! Runs the real chat pipeline ([`run_turn`]: ledger, view, calibration,
//! preflight guard, request queue, OpenAI-compatible provider) against the mock
//! endpoint binary, which counts prompt tokens with its *own* tokenizer, applies
//! a configurable skew, and rejects any request whose true prompt tokens plus
//! `max_tokens` exceed its window. A rejection is a server overflow, so the
//! soak's pass condition is measured against the mock's count, never against
//! the guard's own estimate.
//!
//! Matrix: 3 window tiers × 5 seeds. Each seed is an endpoint behaviour (token
//! skew, usage correct / over-reported / missing) and a reasoning level or
//! thinking off; every combination of the two settings is covered. Each run sends `SOAK_TURNS` (default 300) seeded messages,
//! including large pastes. When the guard refuses, the run starts a new
//! conversation, as a user would; nothing grows the window back, because
//! truncation and folding arrive in Sprints 6–7.
//!
//! Not covered here (see `docs/KNOWN_ISSUES.md` K-020): a server that
//! *under*-reports usage, and a very large first message to an uncalibrated
//! profile whose server counts far more tokens than `cl100k_base`. Both need the
//! server-overflow retry deferred to Sprint 6.

use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use catalysta_core::context::budget::ReasoningLevel;
use catalysta_core::context::pipeline::{self, run_turn, TurnDeps, TurnError};
use catalysta_core::context::{ItemKind, LedgerStore, MemoryLedgerStore};
use catalysta_core::provider::errors::ProviderError;
use catalysta_core::provider::openai::OpenAiCompatibleProvider;
use catalysta_core::request_queue::{Priority, RequestQueue};
use catalysta_core::settings::ProviderProfile;

struct Mock(Child);

impl Drop for Mock {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn mock_binary() -> PathBuf {
    if let Ok(path) = std::env::var("CARGO_BIN_EXE_catalysta-mock") {
        return PathBuf::from(path);
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/ layout")
        .to_path_buf();
    let target = std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target"));
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    target.join(profile).join("catalysta-mock.exe")
}

fn spawn_mock(args: &[String]) -> (Mock, String) {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mock = Mock(
        Command::new(mock_binary())
            .args([
                "--host",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "--stream",
            ])
            .args(args)
            .stdout(Stdio::null())
            .spawn()
            .expect("spawn the mock (run `cargo build --workspace` first, K-019)"),
    );
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return (mock, format!("http://127.0.0.1:{port}"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("mock did not start");
}

/// A deterministic xorshift generator, so every run sends the same messages.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const WORDS: &[&str] = &[
    "the",
    "context",
    "window",
    "budget",
    "function",
    "returns",
    "error",
    "while",
    "parsing",
    "configuration",
    "a",
    "of",
    "to",
    "refactor",
    "module",
    "test",
    "fails",
    "because",
    "value",
    "is",
    "None",
    "fn",
    "main()",
    "{",
    "}",
    "let",
    "x",
    "=",
    "42;",
    "println!",
    "src/lib.rs",
    "Option<String>",
    "unwrap",
    "the",
    "and",
    "with",
    "request",
    "queue",
    "token",
    "stream",
];

/// A seeded user message: usually a sentence or two, sometimes a large paste.
fn message(rng: &mut Rng) -> String {
    let words = match rng.below(10) {
        0 => 300 + rng.below(1_200),
        1 | 2 => 60 + rng.below(140),
        _ => 3 + rng.below(40),
    };
    (0..words)
        .map(|_| WORDS[rng.below(WORDS.len() as u64) as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

struct Endpoint {
    name: &'static str,
    skew: f64,
    /// Fixed tokens the server adds to every request (its chat template).
    overhead: u32,
    usage: Usage,
    /// `None` is thinking off.
    level: Option<ReasoningLevel>,
}

enum Usage {
    Correct,
    OverReported(f64),
    Missing,
}

const ENDPOINTS: &[Endpoint] = &[
    Endpoint {
        name: "same tokenizer",
        overhead: 0,
        skew: 1.0,
        usage: Usage::Correct,
        level: None,
    },
    Endpoint {
        name: "server counts 30% more, +16 per request",
        overhead: 16,
        skew: 1.3,
        usage: Usage::Correct,
        level: Some(ReasoningLevel::Low),
    },
    Endpoint {
        name: "server counts 20% fewer, +24 per request",
        overhead: 24,
        skew: 0.8,
        usage: Usage::Correct,
        level: Some(ReasoningLevel::Medium),
    },
    Endpoint {
        name: "server counts 60% more and over-reports usage",
        overhead: 8,
        skew: 1.6,
        usage: Usage::OverReported(1.2),
        level: Some(ReasoningLevel::High),
    },
    Endpoint {
        name: "no usage reported",
        overhead: 16,
        skew: 1.05,
        usage: Usage::Missing,
        level: Some(ReasoningLevel::Medium),
    },
];

const TIERS: &[u32] = &[8_192, 16_384, 32_768];

#[derive(Default, Debug)]
struct Tally {
    sent: u32,
    refused: u32,
    conversations: u32,
    overflows: Vec<String>,
    /// |estimate − true| / true for each sent request after warm-up, when the
    /// endpoint reports usage correctly (AC-CX-10 on the mock).
    errors: Vec<f64>,
}

fn soak_turns() -> u32 {
    std::env::var("SOAK_TURNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300)
}

fn run(window: u32, seed: u64, endpoint: &Endpoint) -> Option<Tally> {
    let mut profile = ProviderProfile::with_id(format!("soak-{window}-{seed}"));
    profile.base_url = "unused".into();
    profile.model.model_id = "soak".into();
    profile.model.context_window = Some(window);
    profile.model.max_output_tokens = Some(256);
    profile.model.thinking_enabled = endpoint.level.is_some();
    profile.capabilities.has_reasoning_levels = true;
    profile.model.reasoning_level = endpoint.level.unwrap_or_default();
    let budget = match pipeline::profile_budget(&profile) {
        Ok(budget) => budget,
        // For example High reasoning in an 8k window: the profile is refused
        // before any request, which is the correct outcome.
        Err(_) => return None,
    };

    let mut args = vec![
        "--context-window".to_string(),
        window.to_string(),
        "--token-skew".to_string(),
        endpoint.skew.to_string(),
        "--prompt-overhead".to_string(),
        endpoint.overhead.to_string(),
    ];
    match endpoint.usage {
        Usage::Correct => {}
        Usage::OverReported(factor) => {
            args.push("--usage-factor".into());
            args.push(factor.to_string());
        }
        Usage::Missing => args.push("--no-usage".into()),
    }
    let (_mock, base_url) = spawn_mock(&args);
    profile.base_url = base_url;
    let provider = OpenAiCompatibleProvider::new(profile.clone());

    let ledger = MemoryLedgerStore::default();
    let queue = RequestQueue::default();
    let deps = TurnDeps {
        ledger: &ledger,
        calibration: &ledger,
        queue: &queue,
        provider: &provider,
        profile: &profile,
    };

    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ ((seed + 1) * u64::from(window)));
    let mut tally = Tally::default();
    let mut conversation = ledger.create_conversation("soak").unwrap().id;
    tally.conversations = 1;
    for _ in 0..soak_turns() {
        let text = message(&mut rng);
        // A refusal on a non-empty conversation starts a fresh one and retries
        // the same message once.
        for attempt in 0..2 {
            let (entry, _) = queue.enqueue(Priority::Foreground, "soak").unwrap();
            match run_turn(
                &deps,
                &conversation,
                &text,
                entry.id,
                entry.cancel,
                &mut |_| {},
            ) {
                Ok(outcome) => {
                    tally.sent += 1;
                    // The usage report records what the guard compared.
                    let report = outcome
                        .items
                        .iter()
                        .find(|i| i.kind == ItemKind::UsageReport)
                        .expect("every turn records usage");
                    let report: serde_json::Value = serde_json::from_str(&report.content).unwrap();
                    let estimate = report["estimate"].as_u64().unwrap() as u32;
                    if matches!(endpoint.usage, Usage::Correct) && tally.sent > 5 {
                        let reported = report["prompt_tokens"].as_u64().unwrap() as f64;
                        tally
                            .errors
                            .push((f64::from(estimate) - reported).abs() / reported);
                    }
                    assert!(
                        estimate <= budget.input_budget,
                        "a request was sent with estimate {estimate} > budget {}",
                        budget.input_budget
                    );
                    break;
                }
                Err(TurnError::Guard(_)) => {
                    tally.refused += 1;
                    if attempt == 0 && !ledger.items(&conversation).unwrap().is_empty() {
                        conversation = ledger.create_conversation("soak").unwrap().id;
                        tally.conversations += 1;
                    } else {
                        break;
                    }
                }
                Err(TurnError::Provider(ProviderError::ContextOverflow(message))) => {
                    tally.overflows.push(message);
                    break;
                }
                Err(other) => panic!("unexpected turn error: {other}"),
            }
        }
    }
    Some(tally)
}

#[test]
fn zero_requests_overflow_the_true_window() {
    let mut ran = 0;
    let mut failures = Vec::new();
    for &window in TIERS {
        for (seed, endpoint) in ENDPOINTS.iter().enumerate() {
            let Some(tally) = run(window, seed as u64, endpoint) else {
                eprintln!(
                    "{window} / {}: profile refused (reserve too large)",
                    endpoint.name
                );
                continue;
            };
            ran += 1;
            eprintln!(
                "{window} / {}: {} sent, {} refused, {} conversations, {} overflows",
                endpoint.name,
                tally.sent,
                tally.refused,
                tally.conversations,
                tally.overflows.len()
            );
            assert!(tally.sent > 0);
            if !tally.errors.is_empty() {
                let mut errors = tally.errors.clone();
                errors.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let median = errors[errors.len() / 2];
                let p95 = errors[errors.len() * 95 / 100];
                eprintln!("    estimate error: median {median:.3}, p95 {p95:.3}");
                if median > 0.05 || p95 > 0.10 {
                    failures.push(format!(
                        "{window} / {}: estimate error median {median:.3}, p95 {p95:.3}",
                        endpoint.name
                    ));
                }
            }
            if !tally.overflows.is_empty() {
                failures.push(format!(
                    "{window} / {}: {:?}",
                    endpoint.name, tally.overflows
                ));
            }
        }
    }
    assert!(ran >= 14, "only {ran} tier/seed runs were possible");
    assert!(failures.is_empty(), "failures: {failures:#?}");
}
