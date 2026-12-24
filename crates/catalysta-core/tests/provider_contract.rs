//! Provider contract integration tests.
//!
//! These tests exercise the [`Provider`] contract end-to-end against the
//! standalone, deterministic mock endpoint binary (`catalysta-mock`), rather than
//! against a real network endpoint. The mock is launched as a separate process so
//! the core stays fully isolated from mock implementation details: the core
//! depends only on the provider trait and the OpenAI-compatible wire contract,
//! never on the mock crate.
//!
//! The mock binary is resolved from the target directory (see
//! [`mock_binary_path`]) so the test does not depend on Cargo exporting the
//! variable for a dev-dependency.
//!
//! See `docs/SPEC.md` §4.3 (PR-1) and `docs/scrum/sprints/sprint-02.md`.

use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

use catalysta_core::conversation::Message;
use catalysta_core::provider::capabilities::CapabilitySource;
use catalysta_core::provider::errors::ProviderError;
use catalysta_core::provider::openai::OpenAiCompatibleProvider;
use catalysta_core::provider::traits::{ChatOptions, Provider, ProviderFromProfile};
use catalysta_core::request_queue::CancellationHandle;
use catalysta_core::settings::ProviderProfile;

/// A spawned mock endpoint that is shut down when dropped.
struct MockEndpoint {
    child: Child,
    /// `http://127.0.0.1:<port>`, from the mock's banner.
    base_url: String,
}

impl Drop for MockEndpoint {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The model ids the mock endpoint reports. Kept in sync with the mock crate.
const MOCK_MODEL_IDS: &[&str] = &["gpt-4o", "llama-3", "llava-1.5"];

/// Locate the sibling `catalysta-mock` binary.
///
/// The mock is a dev-dependency (test support only), so the canonical
/// `CARGO_BIN_EXE_catalysta-mock` variable may be absent for the test target.
/// Resolve the binary from the target directory, which is always correct for the
/// default workspace layout.
fn mock_binary_path() -> PathBuf {
    if let Ok(path) = std::env::var("CARGO_BIN_EXE_catalysta-mock") {
        return PathBuf::from(path);
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|crates| crates.parent())
        .expect("catalysta-core is nested under crates/");
    let target_dir = std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| workspace_root.join("target"));
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    target_dir
        .join(profile)
        .join(format!("catalysta-mock{}", std::env::consts::EXE_SUFFIX))
}

/// Bind a free TCP port and return its number.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("bind a free port")
        .local_addr()
        .expect("free port address")
        .port()
}

/// Launch the mock endpoint on a port it picks (`--port 0`), with `flags`.
///
/// The mock prints `catalysta-mock listening on <url>` once bound, so parallel
/// tests never share a mock (K-026).
fn spawn_mock_with_args(flags: &[&str]) -> MockEndpoint {
    use std::io::BufRead;
    let mut child = Command::new(mock_binary_path())
        .args(["--host", "127.0.0.1", "--port", "0"])
        .args(flags)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn the mock endpoint binary");
    let stdout = child.stdout.take().expect("mock stdout");
    let mut reader = std::io::BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).expect("read the mock banner");
    // Keep draining: the mock may print more, and a closed pipe would kill it.
    std::thread::spawn(move || std::io::copy(&mut reader, &mut std::io::sink()));
    let base_url = line
        .trim()
        .strip_prefix("catalysta-mock listening on ")
        .unwrap_or_else(|| panic!("unexpected mock banner: {line}"))
        .trim_end_matches('/')
        .to_string();
    MockEndpoint { child, base_url }
}

/// Launch the mock endpoint with no flags.
fn spawn_mock() -> MockEndpoint {
    spawn_mock_with_args(&[])
}

/// Launch the mock endpoint with one feature flag (`--fail-models`,
/// `--fail-auth`, ...), to exercise its error paths against the real provider.
fn spawn_mock_with_flag(flag: &str) -> MockEndpoint {
    spawn_mock_with_args(&[flag])
}

/// Options that ask for streamed usage, as the chat pipeline does.
fn with_usage() -> ChatOptions {
    ChatOptions {
        max_tokens: None,
        include_usage: true,
        reasoning_effort: None,
        disable_thinking: false,
        tools: Vec::new(),
        seed: None,
        reasoning_budget: None,
    }
}

/// The mock's true prompt count for a single user message.
fn true_prompt_tokens(text: &str) -> u32 {
    catalysta_mock::count_prompt_tokens(
        &[serde_json::json!({"role": "user", "content": text})],
        1.0,
    )
}

/// Launch the mock endpoint with `--fail-models` (503 on `/v1/models`).
fn spawn_mock_fail_models() -> MockEndpoint {
    spawn_mock_with_flag("--fail-models")
}

/// Launch the mock endpoint with `--stream` (SSE chat completions).
fn spawn_mock_stream() -> MockEndpoint {
    spawn_mock_with_flag("--stream")
}

/// Launch the mock endpoint with `--stream` and `--slow` (delayed tokens).
fn spawn_mock_stream_slow() -> MockEndpoint {
    spawn_mock_with_args(&["--stream", "--slow"])
}

/// Launch the mock endpoint with `--stream` and `--fail-once` (503 then stream).
fn spawn_mock_stream_fail_once() -> MockEndpoint {
    spawn_mock_with_args(&["--stream", "--fail-once"])
}

/// Poll the mock endpoint's TCP port until it accepts connections (or give up).
///
/// A raw TCP connect is used instead of an HTTP client so the test needs no extra
/// reqwest features: the mock binds the port before it can serve requests, so a
/// successful connect is a reliable readiness signal.
fn wait_until_ready(base_url: &str) {
    let addr = base_url.trim_start_matches("http://").trim_end_matches('/');
    for _ in 0..100 {
        if TcpStream::connect(addr).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("mock endpoint did not become ready on {base_url}");
}

/// Build a connectable profile pointing at the given base URL.
fn connectable_profile(id: &str, base_url: &str) -> ProviderProfile {
    let mut profile = ProviderProfile::with_id(id);
    profile.name = format!("{id} profile");
    profile.base_url = base_url.to_string();
    profile.model.model_id = "gpt-4o".to_string();
    profile
}

#[test]
fn from_profile_rejects_profile_without_base_url() {
    // Invalid configuration must surface as a Configuration error, not a panic.
    let empty = ProviderProfile::default();
    let err = OpenAiCompatibleProvider::from_profile(&empty).unwrap_err();
    assert!(matches!(err, ProviderError::Configuration(_)));
}

#[test]
fn from_profile_rejects_profile_without_model_id() {
    let mut profile = connectable_profile("p1", "http://127.0.0.1:1234");
    profile.model.model_id = String::new();
    let err = OpenAiCompatibleProvider::from_profile(&profile).unwrap_err();
    assert!(matches!(err, ProviderError::Configuration(_)));
}

#[test]
fn provider_reports_identity_and_discovers_mock_models() {
    let mock = spawn_mock();
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();

    // Identity comes from the profile.
    assert_eq!(provider.id(), "p1");
    assert_eq!(provider.display_name(), "p1 profile");

    // The mock serves exactly the three deterministic models.
    let discovered = provider.discover_models();
    let ids: Vec<&str> = discovered.iter().map(|info| info.id.as_str()).collect();
    for expected in MOCK_MODEL_IDS {
        assert!(
            ids.contains(expected),
            "missing model {expected} in {ids:?}"
        );
    }
    assert_eq!(ids.len(), MOCK_MODEL_IDS.len(), "unexpected extra models");
}

#[test]
fn connectivity_reports_connected_against_running_mock() {
    let mock = spawn_mock();
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();
    let result = provider.check_connectivity();
    assert!(
        matches!(
            result,
            catalysta_core::provider::openai::ProviderConnectivity::Connected { .. }
        ),
        "expected Connected, got {result:?}"
    );
}

#[test]
fn connectivity_reports_disconnected_when_mock_not_running() {
    // Nothing is listening on this port, so connectivity must report Disconnected
    // rather than Connected or a panic.
    let port = free_port();
    let base_url = format!("http://127.0.0.1:{port}");
    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();
    let result = provider.check_connectivity();
    assert!(
        matches!(
            result,
            catalysta_core::provider::openai::ProviderConnectivity::Disconnected { .. }
        ),
        "expected Disconnected, got {result:?}"
    );
}

#[test]
fn capability_probe_marks_model_list_as_discovered() {
    let mock = spawn_mock();
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();
    let caps = provider.probe_capabilities();

    // The mock exposes a model list endpoint, so that capability is discovered.
    assert!(caps.has_model_list.enabled);
    assert_eq!(caps.has_model_list.source, CapabilitySource::Discovered);
}

#[test]
fn error_mapping_classifies_connection_failure() {
    // The core routes connection-level failures through ProviderError. Here the
    // endpoint is unreachable, so the normalized error is a Connection error.
    let port = free_port();
    let base_url = format!("http://127.0.0.1:{port}");
    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();

    // Discover returns nothing when the endpoint is unreachable; the normalized
    // contract is that discovery yields no models rather than panicking.
    assert!(provider.discover_models().is_empty());

    // Connectivity must surface as Disconnected, which is the Connection-class
    // failure path in the normalized contract.
    let result = provider.check_connectivity();
    assert!(matches!(
        result,
        catalysta_core::provider::openai::ProviderConnectivity::Disconnected { .. }
    ));
}

#[test]
fn fail_models_flag_is_handled_without_panicking() {
    // The mock's --fail-models flag returns HTTP 503 on /v1/models. The primary
    // contract under test is that a failing endpoint is handled gracefully: model
    // discovery returns an empty list (a 503 body carries no valid model data)
    // rather than panicking, matching the unreachable-endpoint contract.
    let mock = spawn_mock_fail_models();
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();

    assert!(
        provider.discover_models().is_empty(),
        "503 model list must yield no discovered models"
    );

    // Gap (documented in the completion report): neither check_connectivity nor
    // discover_models can surface ProviderError::Server for this path.
    // check_connectivity returns ProviderConnectivity (not ProviderError), and
    // reqwest does not treat a non-2xx status as a transport error, so the 503 is
    // reported as Connected rather than a Server-class failure. ProviderError::Server
    // is therefore not reachable through the current trait.
    let connectivity = provider.check_connectivity();
    assert!(
        matches!(
            connectivity,
            catalysta_core::provider::openai::ProviderConnectivity::Connected { .. }
        ),
        "503 is not treated as a transport error and surfaces as Connected"
    );
}

#[test]
fn streamed_chat_reassembles_tokens_in_order_and_parses_usage() {
    // AC-PR-1: a streamed chat round-trips through the provider, reassembling the
    // deterministic token order and recovering the final usage block.
    let mock = spawn_mock_stream();
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();

    let mut received: Vec<String> = Vec::new();
    let result = provider.chat_with_options(
        vec![Message::user("hello")],
        &with_usage(),
        None,
        &mut |_event| {
            received.push("event".to_string());
            Ok(())
        },
    );

    let final_response = result.expect("streaming chat should succeed");
    // At least one delta event is delivered before the final response.
    assert!(
        received.len() >= 2,
        "expected multiple streamed events, got {}",
        received.len()
    );
    // The final normalized response carries the full reassembled content.
    assert_eq!(
        final_response.message.role,
        catalysta_core::conversation::models::Role::Assistant
    );
    assert!(final_response.usage_reported);
    assert_eq!(
        final_response.usage.prompt_tokens,
        true_prompt_tokens("hello")
    );
    assert_eq!(final_response.usage.completion_tokens, 13);
    assert_eq!(
        final_response.usage.total_tokens,
        true_prompt_tokens("hello") + 13
    );
}

#[test]
fn streamed_chat_ignores_sse_comments_and_non_data_fields() {
    // K-017: the mock interleaves `:` comments and `event:`/`id:`/`retry:` fields
    // with the data lines, as real endpoints do. They must not corrupt the stream.
    let mock = spawn_mock_stream();
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();

    let response = provider
        .chat_with_options(
            vec![Message::user("hello")],
            &with_usage(),
            None,
            &mut |_event| Ok(()),
        )
        .expect("comment and field lines must be ignored, not parsed as data");

    assert_eq!(
        response.message.content,
        catalysta_mock::STREAM_WORDS.concat()
    );
    assert_eq!(
        response.usage.total_tokens,
        true_prompt_tokens("hello") + 13
    );
}

#[test]
fn streamed_chat_is_cancellable_before_completion() {
    // AC-PR-1: cancellation returns sub-second; with `--slow` tokens trickle out
    // and cancelling mid-stream must interrupt the provider quickly.
    let mock = spawn_mock_stream_slow();
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();
    let cancel = CancellationHandle::new();
    let canceller = cancel.clone();

    std::thread::spawn(move || {
        // A brief delay before cancelling so some tokens have been streamed.
        std::thread::sleep(Duration::from_millis(100));
        canceller.cancel();
    });

    let start = std::time::Instant::now();
    let result = provider.chat(vec![Message::user("hello")], Some(cancel), &mut |_event| {
        Ok(())
    });
    let elapsed = start.elapsed();

    assert!(
        matches!(result, Err(ProviderError::Connection(_))),
        "expected a Connection error after cancellation, got {result:?}"
    );
    assert!(
        elapsed < Duration::from_secs(1),
        "cancellation was not sub-second (elapsed {elapsed:?})"
    );
}

#[test]
fn cancellation_during_retry_after_wait_is_sub_second() {
    // AC-PR-1: the mock fails the first attempt with `Retry-After: 20`. Cancelling
    // while the provider waits that out must still return in under a second.
    let mock = spawn_mock_with_args(&["--stream", "--fail-once", "--retry-after", "20"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();
    let cancel = CancellationHandle::new();
    let canceller = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        canceller.cancel();
    });

    let start = std::time::Instant::now();
    let result = provider.chat(vec![Message::user("hello")], Some(cancel), &mut |_event| {
        Ok(())
    });
    let elapsed = start.elapsed();

    assert!(
        matches!(result, Err(ProviderError::Connection(_))),
        "expected a cancellation error, got {result:?}"
    );
    assert!(
        elapsed < Duration::from_millis(1300),
        "cancel at 300ms must land within a second (elapsed {elapsed:?})"
    );
}

#[test]
fn retry_after_beyond_the_cap_surfaces_the_error() {
    // A `Retry-After` longer than the provider will wait is not retried early:
    // the 503 surfaces as a Server error straight away.
    let mock = spawn_mock_with_args(&["--stream", "--fail-once", "--retry-after", "120"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();
    let start = std::time::Instant::now();
    let result = provider.chat(vec![Message::user("hello")], None, &mut |_event| Ok(()));

    assert!(
        matches!(result, Err(ProviderError::Server(_))),
        "expected a Server error, got {result:?}"
    );
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn streamed_parallel_tool_calls_are_assembled_from_partial_json() {
    // AC-PR-1: tool calls (single/parallel/partial JSON). The mock streams two
    // calls whose argument fragments interleave and cut through JSON tokens.
    let mock = spawn_mock_with_args(&["--stream", "--tool-calls"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();

    let mut saw_partial_arguments = false;
    let response = provider
        .chat(vec![Message::user("look around")], None, &mut |event| {
            if event
                .tool_calls
                .iter()
                .any(|call| call.arguments.is_string())
            {
                saw_partial_arguments = true;
            }
            Ok(())
        })
        .expect("tool-call stream should succeed");

    assert!(
        saw_partial_arguments,
        "mid-stream snapshots should carry incomplete arguments as raw text"
    );
    assert_eq!(
        response.tool_calls.len(),
        catalysta_mock::STREAM_TOOL_CALLS.len()
    );
    for (call, (id, name, parts)) in response
        .tool_calls
        .iter()
        .zip(catalysta_mock::STREAM_TOOL_CALLS)
    {
        assert_eq!(call.id, *id);
        assert_eq!(call.function_name, *name);
        let expected: serde_json::Value = serde_json::from_str(&parts.concat()).unwrap();
        assert_eq!(call.arguments, expected);
    }
    assert!(response.message.content.is_empty());
    assert!(
        !response.usage_reported,
        "usage was not requested, so the mock sends none"
    );
}

#[test]
fn auth_failure_surfaces_as_provider_error() {
    // AC-PR-1: a 401 chat completion surfaces as ProviderError::Authentication,
    // not as a streamed success.
    let mock = spawn_mock_with_flag("--fail-auth");
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();

    let result = provider.chat(vec![Message::user("hello")], None, &mut |_event| {
        panic!("no events should arrive on a 401");
    });

    assert!(
        matches!(result, Err(ProviderError::Authentication(_))),
        "expected Authentication error, got {result:?}"
    );
}

#[test]
fn fail_then_succeed_retries_and_completes() {
    // AC-PR-1 / S3-05: the retry loop must recover a transient failure. The mock
    // fails the first chat-completion attempt with a retryable 503 and serves the
    // stream on the next attempt. A successful completion proves the loop retried.
    let mock = spawn_mock_stream_fail_once();
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);

    let profile = connectable_profile("p1", &base_url);
    let provider = OpenAiCompatibleProvider::from_profile(&profile).unwrap();

    let mut received: Vec<String> = Vec::new();
    let result = provider.chat(vec![Message::user("hello")], None, &mut |_event| {
        received.push("event".to_string());
        Ok(())
    });

    let final_response = result.expect("the retry must recover and complete");
    // The reassembled content came back from the stream served after the retry.
    // The mock emits deterministic tokens; the reassembled text is what proves the
    // retry produced a usable completion rather than a truncated/empty stream.
    // Tokens arrive as separate `delta.content` chunks and are concatenated without
    // separators, so assert on a substring that survives that concatenation.
    assert!(
        !final_response.message.content.is_empty(),
        "expected reassembled streamed content after retry, got {:?}",
        final_response.message.content
    );
    assert!(
        final_response.message.content.contains("deterministic"),
        "expected the mock's reassembled content after retry, got {:?}",
        final_response.message.content
    );
    assert!(
        final_response.message.content.contains("testing"),
        "expected the mock's reassembled content after retry, got {:?}",
        final_response.message.content
    );
    // At least one streamed event is delivered before the final response.
    assert!(
        received.len() >= 2,
        "expected multiple streamed events, got {}",
        received.len()
    );
}

#[test]
fn usage_is_reported_only_when_requested() {
    let mock = spawn_mock_stream();
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));

    let plain = provider
        .chat(vec![Message::user("hello")], None, &mut |_| Ok(()))
        .unwrap();
    assert!(!plain.usage_reported);
    let asked = provider
        .chat_with_options(
            vec![Message::user("hello")],
            &with_usage(),
            None,
            &mut |_| Ok(()),
        )
        .unwrap();
    assert!(asked.usage_reported);
}

#[test]
fn rejected_stream_options_fall_back_once_and_are_remembered() {
    // PR-10 / K-016: a server that refuses `stream_options` still chats.
    let mock = spawn_mock_with_args(&["--stream", "--reject-stream-options"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));

    for _ in 0..2 {
        let response = provider
            .chat_with_options(
                vec![Message::user("hello")],
                &with_usage(),
                None,
                &mut |_| Ok(()),
            )
            .expect("the provider retries without stream_options");
        assert!(!response.usage_reported);
        assert_eq!(
            response.message.content,
            catalysta_mock::STREAM_WORDS.concat()
        );
    }
    assert!(provider.usage_option_rejected());
}

#[test]
fn a_request_over_the_window_surfaces_as_context_overflow() {
    let mock = spawn_mock_with_args(&["--stream", "--context-window", "64"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));

    let small = ChatOptions {
        max_tokens: Some(16),
        include_usage: true,
        reasoning_effort: None,
        disable_thinking: false,
        tools: Vec::new(),
        seed: None,
        reasoning_budget: None,
    };
    provider
        .chat_with_options(vec![Message::user("hi")], &small, None, &mut |_| Ok(()))
        .expect("a short request fits");

    let result = provider.chat_with_options(
        vec![Message::user("x".repeat(400))],
        &small,
        None,
        &mut |_| Ok(()),
    );
    assert!(
        matches!(result, Err(ProviderError::ContextOverflow(_))),
        "expected ContextOverflow, got {result:?}"
    );
}

#[test]
fn max_tokens_counts_against_the_window() {
    // The mock checks prompt + max_tokens, as servers that reserve output do.
    let mock = spawn_mock_with_args(&["--stream", "--context-window", "64"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    let options = ChatOptions {
        max_tokens: Some(60),
        include_usage: false,
        reasoning_effort: None,
        disable_thinking: false,
        tools: Vec::new(),
        seed: None,
        reasoning_budget: None,
    };
    let result =
        provider.chat_with_options(vec![Message::user("hi")], &options, None, &mut |_| Ok(()));
    assert!(matches!(result, Err(ProviderError::ContextOverflow(_))));
}

#[test]
fn skewed_and_wrong_usage_are_reported_as_configured() {
    let mock = spawn_mock_with_args(&["--stream", "--token-skew", "1.5", "--usage-factor", "0.5"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    let response = provider
        .chat_with_options(
            vec![Message::user("hello")],
            &with_usage(),
            None,
            &mut |_| Ok(()),
        )
        .unwrap();
    let true_count = catalysta_mock::count_prompt_tokens(
        &[serde_json::json!({"role": "user", "content": "hello"})],
        1.5,
    );
    assert_eq!(
        response.usage.prompt_tokens,
        (f64::from(true_count) * 0.5).round() as u32
    );
}

#[test]
fn a_reply_longer_than_the_request_timeout_still_completes() {
    // Regression: the request timeout was a total timeout, so any reply that
    // took longer to stream than the timeout was cut off and lost. ~27 lines at
    // 50 ms take well over the 400 ms timeout; each gap is far under it.
    let mock = spawn_mock_with_args(&["--stream", "--token-delay-ms", "50"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let mut profile = connectable_profile("p1", &base_url);
    profile.model.request_timeout_ms = 400;
    let provider = OpenAiCompatibleProvider::new(profile);

    let start = std::time::Instant::now();
    let response = provider
        .chat(vec![Message::user("hello")], None, &mut |_| Ok(()))
        .expect("a slow but steady stream must not time out");
    assert!(
        start.elapsed() > Duration::from_millis(400),
        "the stream outlasted the timeout"
    );
    assert_eq!(
        response.message.content,
        catalysta_mock::STREAM_WORDS.concat()
    );
}

#[test]
fn a_stalled_stream_still_times_out() {
    // A gap between chunks longer than the request timeout fails the request.
    let mock = spawn_mock_with_args(&["--stream", "--token-delay-ms", "1500"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let mut profile = connectable_profile("p1", &base_url);
    profile.model.request_timeout_ms = 300;
    let provider = OpenAiCompatibleProvider::new(profile);

    let start = std::time::Instant::now();
    let result = provider.chat(vec![Message::user("hello")], None, &mut |_| Ok(()));
    assert!(result.is_err(), "expected a timeout, got {result:?}");
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_slow_start_within_the_response_start_timeout_completes() {
    // A local server reading a long prompt sends nothing for longer than the
    // request timeout; the response start timeout covers that wait (D-038).
    let mock = spawn_mock_with_args(&["--stream", "--start-delay-ms", "1200"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let mut profile = connectable_profile("p1", &base_url);
    profile.model.request_timeout_ms = 300;
    profile.model.response_start_timeout_ms = 5_000;
    let provider = OpenAiCompatibleProvider::new(profile);

    let response = provider
        .chat(vec![Message::user("hello")], None, &mut |_| Ok(()))
        .expect("a slow start within the start timeout must complete");
    assert_eq!(
        response.message.content,
        catalysta_mock::STREAM_WORDS.concat()
    );
}

#[test]
fn a_reply_that_never_starts_hits_the_response_start_timeout() {
    let mock = spawn_mock_with_args(&["--stream", "--start-delay-ms", "5000"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let mut profile = connectable_profile("p1", &base_url);
    profile.model.request_timeout_ms = 30_000;
    profile.model.response_start_timeout_ms = 600;
    let provider = OpenAiCompatibleProvider::new(profile);

    let start = std::time::Instant::now();
    let error = provider
        .chat(vec![Message::user("hello")], None, &mut |_| Ok(()))
        .expect_err("the reply never started in time");
    assert!(
        error.to_string().contains("Response start timeout"),
        "the error names the setting: {error}"
    );
    assert!(start.elapsed() < Duration::from_secs(4), "not retried");
}

#[test]
fn rejected_reasoning_effort_falls_back_once_and_is_remembered() {
    // PR-12: a server that refuses `reasoning_effort` still chats.
    let mock = spawn_mock_with_args(&["--stream", "--reject-reasoning-effort"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    let options = ChatOptions {
        max_tokens: None,
        include_usage: true,
        reasoning_effort: Some("high".into()),
        disable_thinking: false,
        tools: Vec::new(),
        seed: None,
        reasoning_budget: None,
    };
    for _ in 0..2 {
        let response = provider
            .chat_with_options(
                vec![Message::user("hello")],
                &options,
                None,
                &mut |_| Ok(()),
            )
            .expect("the provider retries without reasoning_effort");
        assert_eq!(
            response.message.content,
            catalysta_mock::STREAM_WORDS.concat()
        );
        assert!(response.usage_reported, "other options are kept");
    }
    assert!(provider.reasoning_option_rejected());
    assert!(!provider.usage_option_rejected());
}

#[test]
fn reasoning_effort_is_sent_only_when_set() {
    // The mock rejects the field whenever it is present, so a request without
    // it (reasoning Off) must not trip the fallback.
    let mock = spawn_mock_with_args(&["--stream", "--reject-reasoning-effort"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    provider
        .chat_with_options(
            vec![Message::user("hello")],
            &ChatOptions::default(),
            None,
            &mut |_| Ok(()),
        )
        .unwrap();
    assert!(!provider.reasoning_option_rejected());
}

#[test]
fn rejected_thinking_switch_falls_back_once_and_is_remembered() {
    // D-035: a server that refuses `chat_template_kwargs` still chats.
    let mock = spawn_mock_with_args(&["--stream", "--reject-chat-template-kwargs"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    let options = ChatOptions {
        max_tokens: None,
        include_usage: true,
        reasoning_effort: None,
        disable_thinking: true,
        tools: Vec::new(),
        seed: None,
        reasoning_budget: None,
    };
    for _ in 0..2 {
        let response = provider
            .chat_with_options(
                vec![Message::user("hello")],
                &options,
                None,
                &mut |_| Ok(()),
            )
            .expect("the provider retries without chat_template_kwargs");
        assert_eq!(
            response.message.content,
            catalysta_mock::STREAM_WORDS.concat()
        );
        assert!(response.usage_reported, "other options are kept");
    }
    assert!(provider.thinking_option_rejected());
    assert!(!provider.reasoning_option_rejected());
}

#[test]
fn an_error_event_before_any_output_is_retried() {
    // K-030: a 200 stream whose only event is an error is not an empty reply.
    let mock = spawn_mock_with_args(&["--stream", "--stream-error", "1"]);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &mock.base_url));
    let response = provider
        .chat_with_options(
            vec![Message::user("hello")],
            &with_usage(),
            None,
            &mut |_| Ok(()),
        )
        .expect("retried after the error event");
    assert_eq!(
        response.message.content,
        catalysta_mock::STREAM_WORDS.concat()
    );
}

#[test]
fn a_repeated_error_event_is_surfaced_as_a_server_error() {
    let mock = spawn_mock_with_args(&["--stream", "--stream-error", "100"]);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &mock.base_url));
    let error = provider
        .chat_with_options(
            vec![Message::user("hello")],
            &with_usage(),
            None,
            &mut |_| Ok(()),
        )
        .expect_err("an error event is an error");
    match error {
        ProviderError::Server(message) => {
            assert!(message.contains("generation failed"), "{message}")
        }
        other => panic!("expected a server error, got {other:?}"),
    }
}

#[test]
fn rejected_seed_falls_back_once_and_is_remembered() {
    // K-024: the seed is sent, and a server that refuses it still chats.
    let mock = spawn_mock_with_args(&["--stream", "--reject-seed"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    let options = ChatOptions {
        include_usage: true,
        seed: Some(42),
        reasoning_budget: None,
        ..ChatOptions::default()
    };
    for _ in 0..2 {
        let response = provider
            .chat_with_options(
                vec![Message::user("hello")],
                &options,
                None,
                &mut |_| Ok(()),
            )
            .expect("the provider retries without seed");
        assert_eq!(
            response.message.content,
            catalysta_mock::STREAM_WORDS.concat()
        );
        assert!(response.usage_reported, "other options are kept");
    }
    assert!(provider.seed_option_rejected(), "the seed was sent");
    assert!(!provider.reasoning_option_rejected());
}

#[test]
fn a_rejected_thinking_budget_falls_back_once_and_is_remembered() {
    // D-058: the thinking budget is sent, and a server that refuses it still
    // chats, without it from then on.
    let mock = spawn_mock_with_args(&["--stream", "--reject-reasoning-budget"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    let options = ChatOptions {
        include_usage: true,
        reasoning_budget: Some(4_096),
        ..ChatOptions::default()
    };
    for _ in 0..2 {
        let response = provider
            .chat_with_options(
                vec![Message::user("hello")],
                &options,
                None,
                &mut |_| Ok(()),
            )
            .expect("the provider retries without reasoning_budget_tokens");
        assert_eq!(
            response.message.content,
            catalysta_mock::STREAM_WORDS.concat()
        );
        assert!(response.usage_reported, "other options are kept");
    }
    assert!(provider.reasoning_budget_rejected(), "the budget was sent");
    assert!(!provider.seed_option_rejected());
}

#[test]
fn no_thinking_budget_is_sent_when_none_is_set() {
    let mock = spawn_mock_with_args(&["--stream", "--reject-reasoning-budget"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    provider
        .chat_with_options(
            vec![Message::user("hello")],
            &ChatOptions::default(),
            None,
            &mut |_| Ok(()),
        )
        .unwrap();
    assert!(!provider.reasoning_budget_rejected());
}

#[test]
fn no_seed_is_sent_when_none_is_set() {
    let mock = spawn_mock_with_args(&["--stream", "--reject-seed"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    provider
        .chat_with_options(
            vec![Message::user("hello")],
            &ChatOptions::default(),
            None,
            &mut |_| Ok(()),
        )
        .unwrap();
    assert!(!provider.seed_option_rejected());
}

#[test]
fn the_thinking_switch_is_sent_only_when_thinking_is_off() {
    let mock = spawn_mock_with_args(&["--stream", "--reject-chat-template-kwargs"]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    let thinking_on = ChatOptions {
        reasoning_effort: Some("medium".into()),
        ..ChatOptions::default()
    };
    provider
        .chat_with_options(
            vec![Message::user("hello")],
            &thinking_on,
            None,
            &mut |_| Ok(()),
        )
        .unwrap();
    assert!(!provider.thinking_option_rejected());
}

/// S5-10: the scripted mock drives a two-step tool round trip through the real
/// provider: a tool call assembled from fragments, then the reply to its result.
#[test]
fn scripted_mock_drives_a_tool_round_trip() {
    use catalysta_core::conversation::models::ToolCall;
    let script = std::env::temp_dir().join(format!("catalysta-script-{}.json", free_port()));
    std::fs::write(
        &script,
        r#"{"steps": [
            {"content": "Let me look.", "tool_calls": [
                {"name": "read_file", "arguments": {"path": "src/lib.rs"}}]},
            {"content": "The file is fine."}
        ]}"#,
    )
    .unwrap();
    let script_arg = script.to_string_lossy().into_owned();
    let mock = spawn_mock_with_args(&["--script", &script_arg]);
    let base_url = mock.base_url.clone();
    wait_until_ready(&base_url);
    let provider = OpenAiCompatibleProvider::new(connectable_profile("p1", &base_url));
    let tools = vec![serde_json::json!({
        "type": "function",
        "function": {"name": "read_file", "parameters": {"type": "object"}}
    })];
    let options = ChatOptions {
        tools: tools.clone(),
        ..with_usage()
    };

    let first = provider
        .chat_with_options(
            vec![Message::user("check lib.rs")],
            &options,
            None,
            &mut |_| Ok(()),
        )
        .expect("first step");
    assert_eq!(first.message.content, "Let me look.");
    assert_eq!(first.tool_calls.len(), 1);
    assert_eq!(first.tool_calls[0].function_name, "read_file");
    assert_eq!(
        first.tool_calls[0].arguments,
        serde_json::json!({"path": "src/lib.rs"})
    );
    assert!(first.usage_reported);

    let mut assistant = Message::assistant(first.message.content.clone());
    assistant.tool_calls = vec![ToolCall {
        id: first.tool_calls[0].id.clone(),
        function_name: "read_file".into(),
        arguments: first.tool_calls[0].arguments.clone(),
    }];
    let history = vec![
        Message::user("check lib.rs"),
        assistant,
        Message::tool(first.tool_calls[0].id.clone(), "fn a() {}"),
    ];
    let second = provider
        .chat_with_options(history, &options, None, &mut |_| Ok(()))
        .expect("second step");
    assert_eq!(second.message.content, "The file is fine.");
    assert!(second.tool_calls.is_empty());
    assert!(
        second.usage.prompt_tokens > first.usage.prompt_tokens,
        "the tool call and result are counted"
    );
    let _ = std::fs::remove_file(&script);
}
