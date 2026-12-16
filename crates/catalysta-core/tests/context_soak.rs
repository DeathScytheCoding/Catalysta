//! Zero-overflow soak (AC-CX-1; scope recorded in decision D-040).
//!
//! Runs the real chat pipeline ([`run_turn`]: ledger, view, calibration,
//! preflight guard, request queue, OpenAI-compatible provider) against the mock
//! endpoint binary, which counts prompt tokens with its *own* tokenizer, applies
//! a configurable skew, and rejects any request whose true prompt tokens plus
//! `max_tokens` exceed its window. A rejection is a server overflow, so the
//! soak's pass condition is measured against the mock's count, never against
//! the guard's own estimate.
//!
//! Matrix: 3 window tiers × 9 endpoint behaviours × `SOAK_SEEDS` seeds
//! (default 1, so 9 distinct seeds per tier). An endpoint behaviour is a token
//! skew, a fixed per-request overhead, usage that is correct, over- or
//! under-reported, or missing, a tokenizer ratio that depends on the content
//! (code counts more than prose), and a reasoning level or thinking off. Each
//! run sends `SOAK_TURNS` (default 300) seeded messages, including large code
//! pastes. When the guard refuses, the run starts a new conversation, as a
//! user would.
//!
//! The matrix runs twice: with no context policy (Sprint 4's guard alone) and
//! with the product policy (S6-12: Tier-1 truncation, the pressure ladder, and
//! compaction, so most conversations compact instead of restarting; user
//! messages stay pinned, so a run of large pastes can still be refused). The
//! second run also reports compactions per 100 turns per tier (AC-CX-2, which
//! is measured here but not claimed until folding, Sprint 7).
//!
//! Pass conditions (AC-CX-1): no request whose true prompt tokens plus `R`
//! exceed `W` (the mock rejects it as an overflow), no request sent with
//! `estimate > InputBudget`, and no silent-truncation warning (the mock never
//! truncates, so any warning is the app's). AC-CX-10's accuracy is checked
//! where usage is reported correctly and the tokenizer ratio is constant.
//!
//! Skews are relative to the mock's own count (a token per 4 characters), which
//! for this vocabulary is already 1.24–1.42 times the app's `cl100k_base`
//! estimate; "same tokenizer" means skew 1.0 against that count.
//!
//! Limits (`docs/KNOWN_ISSUES.md` K-020): a server that under-reports usage by
//! more than the safety margin, or one that reports no usage and counts more
//! than (1 + allowance) / (1 − margin) times the app's estimate, can still
//! overflow; with the product policy the pipeline then shrinks the view and
//! retries once (S6-09), but the soak counts every such rejection as an
//! overflow, retried or not. The soak covers both up to those bounds: the plain no-usage case (skew 1.05, about 1.3–1.5 times the
//! app's estimate) sits at the second, and two cases past it pass with the
//! allowance raised as the settings warning advises.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use catalysta_core::context::budget::ReasoningLevel;
use catalysta_core::context::pipeline::{
    self, run_turn, run_turn_in_slot_with, wait_for_slot, TurnDeps, TurnError, TurnEvent,
    TurnWarning,
};
use catalysta_core::context::policy::ContextPolicy;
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
    target
        .join(profile)
        .join(format!("catalysta-mock{}", std::env::consts::EXE_SUFFIX))
}

/// Start the mock on a free port. The two soaks take turns (see
/// [`ONE_SOAK_AT_A_TIME`]), so no other test in this binary races for it.
fn spawn_mock(args: &[String]) -> (Mock, String) {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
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
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return (mock, format!("http://127.0.0.1:{port}"));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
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
/// Large pastes are fenced code blocks, which a content-dependent endpoint
/// counts differently.
fn message(rng: &mut Rng) -> String {
    let (words, code) = match rng.below(10) {
        0 => (300 + rng.below(1_200), true),
        1 | 2 => (60 + rng.below(140), false),
        _ => (3 + rng.below(40), false),
    };
    let text = (0..words)
        .map(|_| WORDS[rng.below(WORDS.len() as u64) as usize])
        .collect::<Vec<_>>()
        .join(" ");
    if code {
        format!("```rust\n{text}\n```")
    } else {
        text
    }
}

struct Endpoint {
    name: &'static str,
    skew: f64,
    /// Further skew for messages with a code block (content-dependent ratio).
    code_skew: f64,
    /// Fixed tokens the server adds to every request (its chat template).
    overhead: u32,
    usage: Usage,
    /// `None` is thinking off.
    level: Option<ReasoningLevel>,
    /// The profile's allowance before calibration, in percent.
    allowance: u32,
}

enum Usage {
    Correct,
    /// Reported `prompt_tokens` = true count × this factor.
    Misreported(f64),
    Missing,
}

const ENDPOINTS: &[Endpoint] = &[
    Endpoint {
        name: "same tokenizer",
        overhead: 0,
        skew: 1.0,
        code_skew: 1.0,
        usage: Usage::Correct,
        level: None,
        allowance: 25,
    },
    Endpoint {
        name: "server counts 30% more, +16 per request",
        overhead: 16,
        skew: 1.3,
        code_skew: 1.0,
        usage: Usage::Correct,
        level: Some(ReasoningLevel::Low),
        allowance: 25,
    },
    Endpoint {
        name: "server counts 20% fewer, +24 per request",
        overhead: 24,
        skew: 0.8,
        code_skew: 1.0,
        usage: Usage::Correct,
        level: Some(ReasoningLevel::Medium),
        allowance: 25,
    },
    Endpoint {
        name: "server counts 60% more and over-reports usage",
        overhead: 8,
        skew: 1.6,
        code_skew: 1.0,
        usage: Usage::Misreported(1.2),
        level: Some(ReasoningLevel::High),
        allowance: 25,
    },
    Endpoint {
        name: "server under-reports usage by 5%",
        overhead: 16,
        skew: 1.1,
        code_skew: 1.0,
        usage: Usage::Misreported(0.95),
        level: Some(ReasoningLevel::Low),
        allowance: 25,
    },
    Endpoint {
        name: "code counts 15% more than prose",
        overhead: 16,
        skew: 1.1,
        code_skew: 1.15,
        usage: Usage::Correct,
        level: None,
        allowance: 25,
    },
    Endpoint {
        name: "no usage reported",
        overhead: 16,
        skew: 1.05,
        code_skew: 1.0,
        usage: Usage::Missing,
        level: Some(ReasoningLevel::Medium),
        allowance: 25,
    },
    Endpoint {
        name: "no usage, server counts 15% more, allowance raised to 40%",
        overhead: 16,
        skew: 1.15,
        code_skew: 1.0,
        usage: Usage::Missing,
        level: Some(ReasoningLevel::Low),
        allowance: 40,
    },
    Endpoint {
        // Allowance 100% (D-062): at 80% the bound, (1 + 0.8) / (1 - 0.1) =
        // 2.0 times the raw estimate, is what this server reaches on full
        // requests, and one overflowed by 15 tokens once compaction kept
        // conversations full (D-060).
        name: "no usage, server counts 60% more, allowance raised to 100%",
        overhead: 8,
        skew: 1.6,
        code_skew: 1.0,
        usage: Usage::Missing,
        level: None,
        allowance: 100,
    },
];

const TIERS: &[u32] = &[8_192, 16_384, 32_768];

#[derive(Default, Debug)]
struct Tally {
    sent: u32,
    refused: u32,
    conversations: u32,
    overflows: Vec<String>,
    /// Requests the server rejected as too long and the pipeline retried
    /// after shrinking (each is still an overflow for AC-CX-1).
    retried_overflows: u32,
    /// Full compactions (AC-CX-2), and summarizer requests rejected as too
    /// long (overflows).
    compactions: u32,
    summarizer_overflows: u32,
    /// Silent-truncation warnings; the mock never truncates, so each one is
    /// the app's fault (AC-CX-1).
    truncation_warnings: Vec<String>,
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

fn soak_seeds() -> u64 {
    std::env::var("SOAK_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|n| *n > 0)
        .unwrap_or(1)
}

fn run(
    window: u32,
    seed: u64,
    endpoint: &Endpoint,
    policy: Option<&ContextPolicy>,
) -> Option<Tally> {
    let mut profile = ProviderProfile::with_id(format!("soak-{window}-{seed}"));
    profile.base_url = "unused".into();
    profile.model.model_id = "soak".into();
    profile.model.context_window = Some(window);
    profile.model.max_output_tokens = Some(256);
    profile.model.thinking_enabled = endpoint.level.is_some();
    profile.capabilities.has_reasoning_levels = true;
    profile.model.reasoning_level = endpoint.level.unwrap_or_default();
    profile.model.uncalibrated_margin_percent = endpoint.allowance;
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
        "--code-skew".to_string(),
        endpoint.code_skew.to_string(),
    ];
    match endpoint.usage {
        Usage::Correct => {}
        Usage::Misreported(factor) => {
            args.push("--usage-factor".into());
            args.push(factor.to_string());
        }
        Usage::Missing => args.push("--no-usage".into()),
    }
    let (mut mock, base_url) = spawn_mock(&args);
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
            let mut on_event = |event| match event {
                TurnEvent::Warning(warning @ TurnWarning::SuspectedTruncation { .. }) => {
                    tally.truncation_warnings.push(warning.message())
                }
                TurnEvent::Warning(TurnWarning::ServerOverflowRetried { .. }) => {
                    tally.retried_overflows += 1
                }
                _ => {}
            };
            let result = match policy {
                None => run_turn(
                    &deps,
                    &conversation,
                    &text,
                    entry.id,
                    entry.cancel,
                    &mut on_event,
                ),
                Some(policy) => wait_for_slot(&queue, entry.id, &entry.cancel).and_then(|slot| {
                    run_turn_in_slot_with(
                        &deps,
                        slot,
                        &conversation,
                        &text,
                        policy.step_options(&[]),
                        entry.cancel,
                        &mut on_event,
                    )
                }),
            };
            match result {
                Ok(outcome) => {
                    tally.sent += 1;
                    if let Some(c) = &outcome.compaction {
                        tally.compactions += 1;
                        tally.summarizer_overflows += u32::from(c.summarizer_overflow);
                    }
                    // The usage report records what the guard compared.
                    let report = outcome
                        .items
                        .iter()
                        .find(|i| i.kind == ItemKind::UsageReport)
                        .expect("every turn records usage");
                    let report: serde_json::Value = serde_json::from_str(&report.content).unwrap();
                    let estimate = report["estimate"].as_u64().unwrap() as u32;
                    if matches!(endpoint.usage, Usage::Correct)
                        && endpoint.code_skew == 1.0
                        && tally.sent > 5
                    {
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
                    // The user message stays in the ledger, so the next turn
                    // would be refused or overflow again: start afresh.
                    conversation = ledger.create_conversation("soak").unwrap().id;
                    tally.conversations += 1;
                    tally.overflows.push(message);
                    break;
                }
                Err(other) => panic!(
                    "unexpected turn error: {other} (mock exited: {:?})",
                    mock.0.try_wait()
                ),
            }
        }
    }
    Some(tally)
}

/// The soaks take turns: each starts its mocks on a pre-chosen free port, so
/// two running at once could race for one (K-026's pattern).
static ONE_SOAK_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn soak(policy: Option<&ContextPolicy>) {
    let _turn = ONE_SOAK_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut ran = 0;
    // Per tier: (compactions, turns sent), for AC-CX-2.
    let mut compactions: std::collections::BTreeMap<u32, (u32, u32)> = Default::default();
    let mut failures = Vec::new();
    for &window in TIERS {
        for round in 0..soak_seeds() {
            for (index, endpoint) in ENDPOINTS.iter().enumerate() {
                let seed = index as u64 + round * ENDPOINTS.len() as u64;
                let Some(tally) = run(window, seed, endpoint, policy) else {
                    eprintln!(
                        "{window} / {}: profile refused (reserve too large)",
                        endpoint.name
                    );
                    continue;
                };
                ran += 1;
                eprintln!(
                "{window} / seed {seed} / {}: {} sent, {} refused, {} conversations, {} overflows, \
                 {} truncation warnings",
                endpoint.name,
                tally.sent,
                tally.refused,
                tally.conversations,
                tally.overflows.len() + tally.retried_overflows as usize + tally.summarizer_overflows as usize,
                tally.truncation_warnings.len()
            );
                if policy.is_some() {
                    eprintln!("    {} compactions", tally.compactions);
                    *compactions.entry(window).or_insert((0, 0)) = {
                        let (c, t) = compactions.get(&window).copied().unwrap_or((0, 0));
                        (c + tally.compactions, t + tally.sent)
                    };
                }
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
                if !tally.overflows.is_empty()
                    || tally.retried_overflows > 0
                    || tally.summarizer_overflows > 0
                {
                    failures.push(format!(
                        "{window} / {}: overflows {:?}, {} retried, {} summarizer",
                        endpoint.name,
                        tally.overflows,
                        tally.retried_overflows,
                        tally.summarizer_overflows
                    ));
                }
                if !tally.truncation_warnings.is_empty() {
                    failures.push(format!(
                        "{window} / {}: false truncation warnings {:?}",
                        endpoint.name, tally.truncation_warnings
                    ));
                }
            }
        }
    }
    // High reasoning cannot fit an 8k window, so that one run is refused.
    let expected = (TIERS.len() * ENDPOINTS.len() - 1) as u64 * soak_seeds();
    assert!(
        ran >= expected,
        "only {ran} of {expected} runs were possible"
    );
    for (window, (c, turns)) in &compactions {
        eprintln!(
            "AC-CX-2 (measured, not claimed): {window}-token window, {:.2} compactions per 100 turns ({c} in {turns})",
            f64::from(*c) * 100.0 / f64::from((*turns).max(1))
        );
    }
    assert!(failures.is_empty(), "failures: {failures:#?}");
}

#[test]
fn zero_requests_overflow_the_true_window() {
    soak(None);
}

#[test]
fn zero_requests_overflow_with_the_product_policy() {
    soak(Some(&ContextPolicy::product()));
}
