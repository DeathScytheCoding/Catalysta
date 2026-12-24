//! Standalone, deterministic OpenAI-compatible mock endpoint.
//!
//! This binary runs a tiny_http server that answers the subset of the OpenAI
//! compatible `/v1/models` and `/v1/chat/completions` contract that the
//! `catalysta_core` provider exercises in Sprint 2. It exists purely as test
//! support: it is deterministic, isolated from production application code, and
//! can be launched as a separate process.
//!
//! Usage:
//!
//! ```bat
//! cargo run -p catalysta-mock -- --port 9099
//! ```
//!
//! Optional flags (each also accepts an environment variable):
//!
//! * `--fail-models` / `MOCK_FAIL_MODELS=1` — return `503` on `/v1/models` to
//!   exercise endpoint-error handling.
//! * `--fail-auth` / `MOCK_FAIL_AUTH=1` — return `401` on `/v1/chat/completions`
//!   to exercise authentication-failure handling.
//! * `--stream` / `MOCK_STREAM=1` — serve `/v1/chat/completions` as a
//!   Server-Sent Events stream (honoring `stream: true` in the request body).
//! * `--token-delay-ms MS` / `MOCK_TOKEN_DELAY_MS` — with `--stream`, wait this
//!   long between streamed lines (overrides `--slow`'s delay).
//! * `--slow` / `MOCK_SLOW=1` — with `--stream`, add a small delay between
//!   streamed tokens so contract tests can observe incremental arrival.
//! * `--fail-once` / `MOCK_FAIL_ONCE=1` — with `--stream`, fail the first
//!   chat-completion attempt with a retryable status (503) and serve the stream
//!   on the next attempt. Exercises the provider's retry loop.
//! * `--retry-after SECONDS` / `MOCK_RETRY_AFTER=SECONDS` — with `--fail-once`,
//!   send a `Retry-After` header on the failed attempt.
//! * `--tool-calls` / `MOCK_TOOL_CALLS=1` — with `--stream`, stream two parallel
//!   tool calls with partial-JSON argument fragments instead of text.
//! * `--overflow-summaries` / `MOCK_OVERFLOW_SUMMARIES=1` — reject every
//!   summarizer request (compaction or fold) as a context overflow (400).
//! * `--context-window TOKENS` / `MOCK_CONTEXT_WINDOW` — reject (400,
//!   `context_length_exceeded`) any request whose true prompt tokens plus its
//!   `max_tokens` exceed the window.
//! * `--token-skew FACTOR` / `MOCK_TOKEN_SKEW` — scale the mock's true prompt
//!   count, imitating a server whose tokenizer differs from the app's.
//! * `--code-skew FACTOR` / `MOCK_CODE_SKEW` — count messages that contain a
//!   fenced code block (```` ``` ````) this many times higher again, imitating a
//!   tokenizer whose ratio to the app's depends on the content.
//! * `--start-delay-ms MS` / `MOCK_START_DELAY_MS` — with `--stream`, send the
//!   response headers, then wait this long before the first chunk, as a server
//!   reading a long prompt does.
//! * `--prompt-overhead TOKENS` / `MOCK_PROMPT_OVERHEAD` — add a fixed number
//!   of tokens to every request's true prompt count, as a server's chat
//!   template or preamble does.
//! * `--usage-factor FACTOR` / `MOCK_USAGE_FACTOR` — report `prompt_tokens` as
//!   the true count times this factor (wrong usage reporting).
//! * `--no-usage` / `MOCK_NO_USAGE=1` — never report usage, even when asked.
//! * `--reject-stream-options` / `MOCK_REJECT_STREAM_OPTIONS=1` — reject requests
//!   that carry `stream_options` with a 400.
//! * `--reject-reasoning-effort` / `MOCK_REJECT_REASONING_EFFORT=1` — reject
//!   requests that carry `reasoning_effort` with a 400.
//! * `--reject-chat-template-kwargs` / `MOCK_REJECT_CHAT_TEMPLATE_KWARGS=1` —
//!   reject requests that carry `chat_template_kwargs` (the thinking switch).
//! * `--reject-seed` / `MOCK_REJECT_SEED=1` — reject requests that carry
//!   `seed` with a 400.
//! * `--reject-reasoning-budget` / `MOCK_REJECT_REASONING_BUDGET=1` — reject
//!   requests that carry `reasoning_budget_tokens` with a 400.
//! * `--stream-error N` — answer the first N streamed chat requests with a
//!   200 stream whose only event is `data: {"error": …}` (K-030).
//!
//! Streams report usage only when the request asks for it with
//! `stream_options: {"include_usage": true}`, as OpenAI-compatible servers do.
//!
use std::env;
use std::io::Write;
use std::str::FromStr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use tiny_http::{Method, Request, Response, Server, StatusCode};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use catalysta_mock::script::{self, script_stream_body, Script};
use catalysta_mock::{
    chat_completion_body, chat_completion_stream_body, chat_completion_tool_call_stream_body,
    context_overflow_body, count_request_tokens, model_detail_body, model_list_body,
    stream_options_rejected_body, unrecognized_argument_body, usage_block,
};

/// The URL prefix the mock endpoint answers under.
const MODELS_PATH: &str = "/v1/models";
const CHAT_PATH: &str = "/v1/chat/completions";

/// The number of chat-completion requests seen so far in this process.
static REQUEST_COUNT: AtomicU32 = AtomicU32::new(0);
/// Streamed requests answered so far, for `--stream-error`.
static STREAM_ERRORS_SENT: AtomicU32 = AtomicU32::new(0);

struct Args {
    host: String,
    port: u16,
    fail_models: bool,
    fail_auth: bool,
    /// Fail the first chat-completion attempt with a retryable status, then
    /// succeed on the next attempt. Exercises the provider's retry loop.
    fail_once: bool,
    stream: bool,
    slow: bool,
    /// Delay between streamed lines, overriding `--slow`'s default.
    token_delay: Option<Duration>,
    /// Seconds to send in a `Retry-After` header on a `--fail-once` failure.
    retry_after: Option<u64>,
    /// Stream tool calls instead of text.
    tool_calls: bool,
    /// Reject requests over this many tokens (prompt plus `max_tokens`).
    context_window: Option<u32>,
    /// Reject every summarizer request as a context overflow.
    overflow_summaries: bool,
    /// Multiplier on the true prompt count.
    token_skew: f64,
    /// Further multiplier for messages that contain a fenced code block.
    code_skew: f64,
    /// Wait after the headers before the first streamed chunk.
    start_delay: Option<Duration>,
    /// Fixed tokens added to every request's true prompt count.
    prompt_overhead: u32,
    /// Multiplier from the true count to the reported `prompt_tokens`.
    usage_factor: f64,
    /// Never report usage.
    no_usage: bool,
    /// Reject `stream_options` with a 400.
    reject_stream_options: bool,
    /// Reject `reasoning_effort` with a 400.
    reject_reasoning_effort: bool,
    /// Reject `chat_template_kwargs` with a 400.
    reject_chat_template_kwargs: bool,
    /// Reject `seed` with a 400.
    reject_seed: bool,
    /// Reject `reasoning_budget_tokens` with a 400.
    reject_reasoning_budget: bool,
    /// Answer this many streamed requests with an in-stream error event.
    stream_errors: u32,
    /// Scripted replies (`--script FILE`): the reply follows the request's
    /// assistant-message count. Implies streaming.
    script: Option<Script>,
}

/// Delay between streamed tokens when `--slow` is enabled.
const SLOW_TOKEN_DELAY: Duration = Duration::from_millis(20);

/// Parse CLI flags, falling back to environment variables and defaults.
fn parse_args() -> Args {
    let mut args = Args {
        host: "127.0.0.1".to_string(),
        port: 9099,
        fail_models: false,
        fail_auth: false,
        fail_once: false,
        stream: false,
        slow: false,
        token_delay: None,
        retry_after: None,
        tool_calls: false,
        context_window: None,
        overflow_summaries: false,
        token_skew: 1.0,
        code_skew: 1.0,
        start_delay: None,
        prompt_overhead: 0,
        usage_factor: 1.0,
        no_usage: false,
        reject_stream_options: false,
        reject_reasoning_effort: false,
        reject_chat_template_kwargs: false,
        reject_seed: false,
        reject_reasoning_budget: false,
        stream_errors: 0,
        script: None,
    };

    let mut iter = env::args().skip(1);
    while let Some(flag) = iter.next() {
        match flag.as_str() {
            "--host" => {
                if let Some(value) = iter.next() {
                    args.host = value;
                }
            }
            "--port" => {
                let value = match iter.next() {
                    Some(v) => v,
                    None => {
                        eprintln!("--port requires a value");
                        std::process::exit(2);
                    }
                };
                args.port = u16::from_str(&value).unwrap_or_else(|_| {
                    eprintln!("--port requires a numeric value");
                    std::process::exit(2);
                });
            }
            "--fail-models" => args.fail_models = true,
            "--overflow-summaries" => args.overflow_summaries = true,
            "--fail-auth" => args.fail_auth = true,
            "--fail-once" => args.fail_once = true,
            "--stream" => args.stream = true,
            "--slow" => args.slow = true,
            "--token-delay-ms" => {
                args.token_delay = Some(Duration::from_millis(parse_or_exit(
                    iter.next(),
                    "--token-delay-ms",
                )))
            }
            "--tool-calls" => args.tool_calls = true,
            "--script" => {
                let path = iter.next().unwrap_or_else(|| {
                    eprintln!("--script requires a file path");
                    std::process::exit(2);
                });
                let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                    eprintln!("cannot read --script {path}: {e}");
                    std::process::exit(2);
                });
                args.script = Some(Script::parse(&text).unwrap_or_else(|e| {
                    eprintln!("{e}");
                    std::process::exit(2);
                }));
                args.stream = true;
            }
            "--no-usage" => args.no_usage = true,
            "--reject-stream-options" => args.reject_stream_options = true,
            "--reject-reasoning-effort" => args.reject_reasoning_effort = true,
            "--reject-chat-template-kwargs" => args.reject_chat_template_kwargs = true,
            "--reject-seed" => args.reject_seed = true,
            "--reject-reasoning-budget" => args.reject_reasoning_budget = true,
            "--stream-error" => {
                args.stream_errors = iter.next().and_then(|v| v.parse().ok()).unwrap_or(1)
            }
            "--context-window" => {
                args.context_window = Some(parse_or_exit(iter.next(), "--context-window"))
            }
            "--token-skew" => args.token_skew = parse_or_exit(iter.next(), "--token-skew"),
            "--code-skew" => args.code_skew = parse_or_exit(iter.next(), "--code-skew"),
            "--start-delay-ms" => {
                args.start_delay = Some(Duration::from_millis(parse_or_exit(
                    iter.next(),
                    "--start-delay-ms",
                )))
            }
            "--prompt-overhead" => {
                args.prompt_overhead = parse_or_exit(iter.next(), "--prompt-overhead")
            }
            "--usage-factor" => args.usage_factor = parse_or_exit(iter.next(), "--usage-factor"),
            "--retry-after" => {
                let value = iter.next().unwrap_or_default();
                args.retry_after = Some(u64::from_str(&value).unwrap_or_else(|_| {
                    eprintln!("--retry-after requires a number of seconds");
                    std::process::exit(2);
                }));
            }
            "-h" | "--help" => {
                println!("usage: catalysta-mock [--host HOST] [--port PORT] [--fail-models] [--fail-auth] [--fail-once] [--retry-after SECONDS] [--stream] [--slow] [--token-delay-ms MS] [--tool-calls] [--script FILE] [--context-window N] [--token-skew F] [--code-skew F] [--start-delay-ms MS] [--prompt-overhead N] [--usage-factor F] [--no-usage] [--reject-stream-options] [--reject-reasoning-effort] [--reject-chat-template-kwargs] [--reject-seed] [--reject-reasoning-budget] [--stream-error N]");
                std::process::exit(0);
            }
            other => {
                eprintln!("unknown flag: {other}");
                std::process::exit(2);
            }
        }
    }

    if let Ok(value) = env::var("MOCK_HOST") {
        args.host = value;
    }
    if let Ok(value) = env::var("MOCK_PORT") {
        if let Ok(port) = value.parse::<u16>() {
            args.port = port;
        } else {
            eprintln!("MOCK_PORT is not numeric: {value}");
            std::process::exit(2);
        }
    }
    if is_truthy(env::var("MOCK_FAIL_MODELS").ok()) {
        args.fail_models = true;
    }
    if is_truthy(env::var("MOCK_FAIL_AUTH").ok()) {
        args.fail_auth = true;
    }
    if is_truthy(env::var("MOCK_FAIL_ONCE").ok()) {
        args.fail_once = true;
    }
    if is_truthy(env::var("MOCK_STREAM").ok()) {
        args.stream = true;
    }
    if is_truthy(env::var("MOCK_SLOW").ok()) {
        args.slow = true;
    }
    if let Ok(value) = env::var("MOCK_TOKEN_DELAY_MS") {
        args.token_delay = Some(Duration::from_millis(parse_or_exit(
            Some(value),
            "MOCK_TOKEN_DELAY_MS",
        )));
    }
    if env::var("MOCK_OVERFLOW_SUMMARIES").is_ok_and(|v| v == "1") {
        args.overflow_summaries = true;
    }
    if let Ok(value) = env::var("MOCK_CONTEXT_WINDOW") {
        args.context_window = Some(parse_or_exit(Some(value), "MOCK_CONTEXT_WINDOW"));
    }
    if let Ok(value) = env::var("MOCK_TOKEN_SKEW") {
        args.token_skew = parse_or_exit(Some(value), "MOCK_TOKEN_SKEW");
    }
    if let Ok(value) = env::var("MOCK_CODE_SKEW") {
        args.code_skew = parse_or_exit(Some(value), "MOCK_CODE_SKEW");
    }
    if let Ok(value) = env::var("MOCK_START_DELAY_MS") {
        args.start_delay = Some(Duration::from_millis(parse_or_exit(
            Some(value),
            "MOCK_START_DELAY_MS",
        )));
    }
    if let Ok(value) = env::var("MOCK_PROMPT_OVERHEAD") {
        args.prompt_overhead = parse_or_exit(Some(value), "MOCK_PROMPT_OVERHEAD");
    }
    if let Ok(value) = env::var("MOCK_USAGE_FACTOR") {
        args.usage_factor = parse_or_exit(Some(value), "MOCK_USAGE_FACTOR");
    }
    if is_truthy(env::var("MOCK_NO_USAGE").ok()) {
        args.no_usage = true;
    }
    if is_truthy(env::var("MOCK_REJECT_STREAM_OPTIONS").ok()) {
        args.reject_stream_options = true;
    }
    if is_truthy(env::var("MOCK_REJECT_REASONING_EFFORT").ok()) {
        args.reject_reasoning_effort = true;
    }
    if is_truthy(env::var("MOCK_REJECT_CHAT_TEMPLATE_KWARGS").ok()) {
        args.reject_chat_template_kwargs = true;
    }
    if is_truthy(env::var("MOCK_REJECT_REASONING_BUDGET").ok()) {
        args.reject_reasoning_budget = true;
    }
    if is_truthy(env::var("MOCK_REJECT_SEED").ok()) {
        args.reject_seed = true;
    }
    if is_truthy(env::var("MOCK_TOOL_CALLS").ok()) {
        args.tool_calls = true;
    }
    if let Ok(value) = env::var("MOCK_RETRY_AFTER") {
        match value.parse::<u64>() {
            Ok(seconds) => args.retry_after = Some(seconds),
            Err(_) => {
                eprintln!("MOCK_RETRY_AFTER is not numeric: {value}");
                std::process::exit(2);
            }
        }
    }

    args
}

/// Parse a flag's value, exiting with a usage error if it is missing or invalid.
fn parse_or_exit<T: FromStr>(value: Option<String>, name: &str) -> T {
    value.and_then(|v| v.parse().ok()).unwrap_or_else(|| {
        eprintln!("{name} requires a numeric value");
        std::process::exit(2);
    })
}

/// Recognize common truthy spellings for boolean environment variables.
fn is_truthy(value: Option<String>) -> bool {
    matches!(
        value
            .as_deref()
            .map(|v| v.trim().to_ascii_lowercase())
            .as_deref(),
        Some("1" | "true" | "yes" | "on")
    )
}

/// Build a JSON response with the given status code.
fn json_response(body: String, status: StatusCode) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body)
        .with_header(
            tiny_http::Header::from_bytes(b"content-type", b"application/json")
                .expect("valid content-type header"),
        )
        .with_status_code(status)
}

/// Respond with a deterministic 503 used to exercise endpoint-error handling.
fn endpoint_error(body: String) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body)
        .with_header(
            tiny_http::Header::from_bytes(b"content-type", b"application/json")
                .expect("valid content-type header"),
        )
        .with_status_code(StatusCode(503))
}

/// Respond with a deterministic 401 used to exercise auth-failure handling.
fn auth_error(body: String) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body)
        .with_header(
            tiny_http::Header::from_bytes(b"content-type", b"application/json")
                .expect("valid content-type header"),
        )
        .with_status_code(StatusCode(401))
}

/// Route a GET request to the correct handler based on its path.
fn handle_get(req: Request, args: &Args) {
    let url = req.url().to_string();
    let path = url.split('?').next().unwrap_or(&url);

    match path {
        p if p == MODELS_PATH => {
            if args.fail_models {
                tracing::warn!("serving 503 for {p} (MOCK_FAIL_MODELS)");
                let body = serde_json::json!({
                    "error": { "message": "models endpoint forced failure", "type": "mock_endpoint_error" },
                })
                .to_string();
                let _ = req.respond(endpoint_error(body));
            } else {
                tracing::debug!("serving model list for {p}");
                let body = model_list_body();
                let _ = req.respond(json_response(body, StatusCode(200)));
            }
        }
        p if p.starts_with(MODELS_PATH) => {
            // /v1/models/{id}
            let id = &p[MODELS_PATH.len()..].trim_start_matches('/');
            if id.is_empty() {
                handle_get(req, args);
            } else {
                tracing::debug!("serving model detail for {id}");
                let body = model_detail_body(id);
                let _ = req.respond(json_response(body, StatusCode(200)));
            }
        }
        _ => {
            let body = serde_json::json!({
                "error": { "message": "not found", "type": "not_found" },
            })
            .to_string();
            let _ = req.respond(json_response(body, StatusCode(404)));
        }
    }
}

/// Detect whether a chat-completion request body asks for a streamed response.
fn request_wants_stream(body: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| value.get("stream").and_then(|stream| stream.as_bool()))
        .unwrap_or(false)
}

/// Stream a deterministic OpenAI-compatible SSE chat completion to the socket.
///
/// Writes the SSE preamble (status line, headers, `Content-Type: text/event-stream`)
/// followed by one `data:` line per token, then the `[DONE]` sentinel. Each token
/// is flushed; when `slow` is set a short delay is inserted between tokens so that
/// contract tests can observe incremental arrival.
fn stream_chat_completion(mut writer: Box<dyn Write + Send>, args: &Args, body: String) {
    let slow = args.slow;
    // The whole body is known before it is streamed, so its length is sent
    // and the client can reuse the connection for its next request (without
    // it every reply closed its connection, which exhausted local ports in
    // long soaks, K-034). Each line is written with a CRLF.
    let length: usize = body.lines().map(|line| line.len() + 2).sum();
    let preamble = format!(
        "HTTP/1.1 200 OK\r\n\
         Date: Thu, 01 Jan 1970 00:00:00 GMT\r\n\
         Cache-Control: no-cache\r\n\
         Connection: keep-alive\r\n\
         Content-Type: text/event-stream\r\n\
         Content-Length: {length}\r\n\r\n"
    );
    if writer.write_all(preamble.as_bytes()).is_err() {
        return;
    }
    let _ = writer.flush();
    if let Some(delay) = args.start_delay {
        std::thread::sleep(delay);
    }

    for line in body.lines() {
        if writer.write_all(line.as_bytes()).is_err() {
            return;
        }
        if writer.write_all(b"\r\n").is_err() {
            return;
        }
        let _ = writer.flush();
        if let Some(delay) = args.token_delay {
            std::thread::sleep(delay);
        } else if slow {
            std::thread::sleep(SLOW_TOKEN_DELAY);
        }
    }
}

/// Serve a streamed chat completion for `body`, applying the request checks:
/// rejected `stream_options`, the context window, and usage reporting.
fn serve_stream(req: Request, body: &str, args: &Args) {
    let request: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    if args.reject_chat_template_kwargs && request.get("chat_template_kwargs").is_some() {
        tracing::warn!("rejecting chat_template_kwargs (MOCK_REJECT_CHAT_TEMPLATE_KWARGS)");
        let _ = req.respond(json_response(
            unrecognized_argument_body("chat_template_kwargs"),
            StatusCode(400),
        ));
        return;
    }
    if args.reject_reasoning_budget && request.get("reasoning_budget_tokens").is_some() {
        tracing::warn!("rejecting reasoning_budget_tokens (MOCK_REJECT_REASONING_BUDGET)");
        let _ = req.respond(json_response(
            unrecognized_argument_body("reasoning_budget_tokens"),
            StatusCode(400),
        ));
        return;
    }
    if args.reject_seed && request.get("seed").is_some() {
        tracing::warn!("rejecting seed (MOCK_REJECT_SEED)");
        let _ = req.respond(json_response(
            unrecognized_argument_body("seed"),
            StatusCode(400),
        ));
        return;
    }
    if args.reject_reasoning_effort && request.get("reasoning_effort").is_some() {
        tracing::warn!("rejecting reasoning_effort (MOCK_REJECT_REASONING_EFFORT)");
        let _ = req.respond(json_response(
            unrecognized_argument_body("reasoning_effort"),
            StatusCode(400),
        ));
        return;
    }
    if args.reject_stream_options && request.get("stream_options").is_some() {
        tracing::warn!("rejecting stream_options (MOCK_REJECT_STREAM_OPTIONS)");
        let _ = req.respond(json_response(
            stream_options_rejected_body(),
            StatusCode(400),
        ));
        return;
    }
    let true_prompt = count_request_tokens(&request, args.token_skew, args.code_skew)
        .saturating_add(args.prompt_overhead);
    let max_tokens = request
        .get("max_tokens")
        .and_then(|m| m.as_u64())
        .unwrap_or(0) as u32;
    if args.overflow_summaries && script::is_summarizer(&request) {
        tracing::warn!(
            "rejecting a summarizer request as a context overflow (--overflow-summaries)"
        );
        let _ = req.respond(json_response(
            context_overflow_body(true_prompt, true_prompt.saturating_add(max_tokens)),
            StatusCode(400),
        ));
        return;
    }
    if let Some(window) = args.context_window {
        let requested = true_prompt.saturating_add(max_tokens);
        if requested > window {
            tracing::warn!("context overflow: {requested} > {window}");
            let _ = req.respond(json_response(
                context_overflow_body(window, requested),
                StatusCode(400),
            ));
            return;
        }
    }
    let usage_requested = request
        .pointer("/stream_options/include_usage")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let usage = (usage_requested && !args.no_usage)
        .then(|| (f64::from(true_prompt) * args.usage_factor).round() as u32);
    if STREAM_ERRORS_SENT.fetch_add(1, Ordering::SeqCst) < args.stream_errors {
        tracing::warn!("sending an in-stream error event (--stream-error)");
        let body = format!(
            "data: {}\n\ndata: [DONE]\n\n",
            serde_json::json!({"error": {"message": "generation failed", "type": "server_error"}})
        );
        stream_chat_completion(req.into_writer(), args, body);
        return;
    }
    let body = if let Some(script) = &args.script {
        match script::summary_reply(&request) {
            Some(summary) => script_stream_body(0, Some(&summary), usage.map(usage_block)),
            None => {
                let (index, step) = script.step_for(&request);
                script_stream_body(index, step, usage.map(usage_block))
            }
        }
    } else if args.tool_calls {
        chat_completion_tool_call_stream_body(usage)
    } else {
        chat_completion_stream_body(usage)
    };
    let writer = req.into_writer();
    stream_chat_completion(writer, args, body);
}

/// Route a POST request to the correct handler based on its path.
fn handle_post(mut req: Request, args: &Args) {
    let url = req.url().to_string();
    let path = url.split('?').next().unwrap_or(&url);

    if path == CHAT_PATH {
        if args.fail_auth {
            tracing::warn!("serving 401 for chat completions (MOCK_FAIL_AUTH)");
            let body = serde_json::json!({
                "error": {
                    "message": "invalid authentication",
                    "type": "invalid_request_error",
                    "code": "invalid_api_key",
                },
            })
            .to_string();
            let _ = req.respond(auth_error(body));
        } else if args.stream {
            // Drain the request body so the socket is clean, then inspect the
            // `stream` flag before deciding how to respond.
            let mut body = String::new();
            let _ = req.as_reader().read_to_string(&mut body);

            // `--fail-once` fails the first attempt with a retryable status and
            // serves the stream on the next attempt. The mock process is
            // short-lived per test, so a request counter tracks whether this is
            // the first chat-completion request.
            if args.fail_once {
                let attempt = REQUEST_COUNT.load(Ordering::SeqCst);
                REQUEST_COUNT.store(attempt + 1, Ordering::SeqCst);
                if attempt == 0 {
                    tracing::warn!("serving 503 for first chat completion (MOCK_FAIL_ONCE)");
                    let body = serde_json::json!({
                        "error": {
                            "message": "transient upstream failure",
                            "type": "transient_error",
                        },
                    })
                    .to_string();
                    let mut response = endpoint_error(body);
                    if let Some(seconds) = args.retry_after {
                        response = response.with_header(
                            tiny_http::Header::from_bytes(
                                b"retry-after",
                                seconds.to_string().as_bytes(),
                            )
                            .expect("valid retry-after header"),
                        );
                    }
                    let _ = req.respond(response);
                } else if request_wants_stream(&body) {
                    tracing::debug!("serving streamed chat completion after retry");
                    serve_stream(req, &body, args);
                } else {
                    tracing::debug!("serving non-streaming chat completion after retry");
                    let body = chat_completion_body(7, 13);
                    let _ = req.respond(json_response(body, StatusCode(200)));
                }
            } else if request_wants_stream(&body) {
                tracing::debug!("serving streamed chat completion");
                serve_stream(req, &body, args);
            } else {
                tracing::debug!("serving non-streaming chat completion");
                let body = chat_completion_body(7, 13);
                let _ = req.respond(json_response(body, StatusCode(200)));
            }
        } else {
            tracing::debug!("serving chat completion");
            let body = chat_completion_body(7, 13);
            let _ = req.respond(json_response(body, StatusCode(200)));
        }
    } else {
        let body = serde_json::json!({
            "error": { "message": "not found", "type": "not_found" },
        })
        .to_string();
        let _ = req.respond(json_response(body, StatusCode(404)));
    }
}

fn main() {
    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,catalysta_mock=debug")),
        )
        .init();

    let args = parse_args();
    let bind = format!("{}:{}", args.host, args.port);

    let server = match Server::http(&bind) {
        Ok(server) => server,
        Err(e) => {
            eprintln!("failed to bind mock endpoint on {bind}: {e}");
            std::process::exit(1);
        }
    };

    // With `--port 0` the OS picks a free port; report the one actually bound
    // so tests can start mocks in parallel without racing for a port.
    let bound = server
        .server_addr()
        .to_ip()
        .map(|addr| addr.to_string())
        .unwrap_or(bind);
    tracing::info!("catalysta-mock listening on http://{bound}");
    println!("catalysta-mock listening on http://{bound}");
    println!("  GET  /v1/models             -> model list");
    println!("  GET  /v1/models/{{id}}      -> single model");
    println!("  POST /v1/chat/completions   -> mock completion");
    if args.fail_models {
        println!("  (MOCK_FAIL_MODELS: /v1/models returns 503)");
    }
    if args.fail_auth {
        println!("  (MOCK_FAIL_AUTH: /v1/chat/completions returns 401)");
    }
    if args.fail_once {
        println!("  (MOCK_FAIL_ONCE: first chat completion returns 503, then streams)");
    }
    if args.stream {
        println!("  (MOCK_STREAM: chat completions stream SSE when request asks)");
    }
    if args.slow {
        println!("  (MOCK_SLOW: delay between streamed tokens)");
    }
    if args.tool_calls {
        println!("  (MOCK_TOOL_CALLS: stream parallel tool calls)");
    }
    if let Some(seconds) = args.retry_after {
        println!("  (MOCK_RETRY_AFTER: Retry-After {seconds}s on the failed attempt)");
    }

    for req in server.incoming_requests() {
        match req.method() {
            Method::Post => handle_post(req, &args),
            Method::Get => handle_get(req, &args),
            _ => {
                let body = serde_json::json!({
                    "error": { "message": "method not allowed", "type": "method_not_allowed" },
                })
                .to_string();
                let _ = req.respond(json_response(body, StatusCode(405)));
            }
        }
    }
}
