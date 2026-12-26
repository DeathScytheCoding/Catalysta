//! OpenAI-compatible provider implementation.
//!
//! This is the initial concrete provider. It speaks the OpenAI-compatible chat
//! completions / models API, which LM Studio also implements. It performs
//! connectivity checking, model discovery, capability probing, and streaming
//! chat.
//!
//! Provider-specific request/response JSON is parsed here and translated into
//! normalized [`crate::conversation`] types at this boundary. See
//! `docs/SPEC.md` §4.3 (PR-1) and `docs/DECISIONS.md`.
//!
//! The core is fully synchronous (the event store, logging, and settings are
//! all sync). To talk HTTP without introducing an async trait boundary — which
//! would be awkward for a `dyn Provider` on the pinned toolchain — each provider
//! drives [`reqwest`] through an internal multi-threaded tokio runtime. The
//! runtime is built once and reused. The streaming chat loop runs on the provider
//! side inside [`tokio::Runtime::block_on`](tokio::runtime::Runtime::block_on),
//! so the [`crate::provider::traits::Provider`] trait stays object-safe.

use anyhow::Result;
use futures_util::stream::StreamExt;
use rand::RngCore;
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::runtime::Runtime;

use crate::conversation::{Message, NormalizedResponse, ToolCall};
use crate::credentials::Secret;
use crate::provider::capabilities::{Capability, ModelCapabilities};
use crate::provider::errors::ProviderError;
use crate::provider::traits::{ChatOptions, Provider, ProviderFromProfile};
use crate::request_queue::CancellationHandle;
use crate::settings::ProviderProfile;
use crate::streaming::{SseEvent, SseParser};

/// Information about a single model exposed by a provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    /// The model identifier (for example `gpt-4o` or `lmstudio-ai/llama-3`).
    pub id: String,
}

/// The result of a connectivity check, normalized for the rest of Catalysta.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderConnectivity {
    /// The endpoint is reachable. `message` carries a useful detail (for example
    /// the HTTP status).
    Connected { message: String },
    /// The endpoint could not be reached.
    Disconnected { message: String },
    /// The endpoint was reachable but the request failed for another reason.
    Error { message: String },
}

/// An OpenAI-compatible provider backed by a [`ProviderProfile`].
///
/// Network calls are driven through an internal tokio runtime so the trait stays
/// synchronous and object-safe.
#[derive(Debug)]
pub struct OpenAiCompatibleProvider {
    profile: ProviderProfile,
    /// The API key resolved from the credential store, if the endpoint needs one.
    /// [`Secret`] redacts itself in `Debug`, so deriving `Debug` here is safe.
    api_key: Option<Secret>,
    /// Set once the endpoint rejects `stream_options`; later requests omit it.
    usage_option_rejected: std::sync::atomic::AtomicBool,
    /// Set once the endpoint rejects `reasoning_effort`; later requests omit it.
    reasoning_option_rejected: std::sync::atomic::AtomicBool,
    /// Set once the endpoint rejects `chat_template_kwargs`; later requests omit it.
    thinking_option_rejected: std::sync::atomic::AtomicBool,
    /// Set once the endpoint rejects `seed`; later requests omit it (K-024).
    seed_option_rejected: std::sync::atomic::AtomicBool,
    /// Set once the endpoint rejects `reasoning_budget_tokens`; later
    /// requests omit it.
    reasoning_budget_rejected: std::sync::atomic::AtomicBool,
    /// The streaming client, built once so connections are reused across
    /// requests (a new client per request opened a new connection each time,
    /// which exhausted local ports in long runs, K-034).
    streaming: std::sync::OnceLock<Client>,
    runtime: Runtime,
}

impl OpenAiCompatibleProvider {
    /// Build a provider from a profile.
    pub fn new(profile: ProviderProfile) -> Self {
        // A multi-threaded runtime is safe to block_on from the async Tauri
        // handler context and from synchronous callers alike.
        let runtime = Runtime::new().expect("failed to build provider tokio runtime");
        Self {
            profile,
            api_key: None,
            usage_option_rejected: std::sync::atomic::AtomicBool::new(false),
            reasoning_option_rejected: std::sync::atomic::AtomicBool::new(false),
            thinking_option_rejected: std::sync::atomic::AtomicBool::new(false),
            seed_option_rejected: std::sync::atomic::AtomicBool::new(false),
            reasoning_budget_rejected: std::sync::atomic::AtomicBool::new(false),
            streaming: std::sync::OnceLock::new(),
            runtime,
        }
    }

    /// Build a provider that authenticates with `api_key`.
    ///
    /// The caller resolves the key from the credential store
    /// ([`crate::credentials::resolve_key`]); the profile itself holds only a
    /// reference.
    pub fn with_api_key(profile: ProviderProfile, api_key: Option<Secret>) -> Self {
        let mut provider = Self::new(profile);
        provider.api_key = api_key;
        provider
    }

    /// The base URL of the endpoint.
    pub fn base_url(&self) -> &str {
        &self.profile.base_url
    }

    /// The model id this profile targets.
    pub fn model_id(&self) -> &str {
        &self.profile.model.model_id
    }

    /// The effective request timeout.
    pub fn timeout(&self) -> Duration {
        Duration::from_millis(self.profile.request_timeout_ms() as u64)
    }

    /// How long a streamed chat may wait for the reply to start: for the
    /// response and its first chunk. A local server can take minutes to read a
    /// long prompt before it writes anything (D-038).
    pub fn response_start_timeout(&self) -> Duration {
        Duration::from_millis(self.profile.model.response_start_timeout_ms as u64)
    }

    /// The error for a reply that did not start in time.
    fn start_timeout_error(&self) -> ProviderError {
        ProviderError::Connection(format!(
            "the server did not start replying within {} s; a long prompt can take a local \
             server longer than that to read, so raise \"Response start timeout\" in the \
             provider settings if the server is busy rather than down",
            self.response_start_timeout().as_secs()
        ))
    }

    /// Build the shared HTTP client.
    ///
    /// Non-2xx responses are surfaced (the K-012 fix) by checking the response
    /// status in [`OpenAiCompatibleProvider::chat_stream`] — the pinned reqwest
    /// build has `default-features = false`, so `error_on_non_2xx()` is not
    /// available. Without the explicit status check, `reqwest` treats a non-2xx
    /// response (for example 401 or 503) as a successful `Ok` body, so
    /// authentication and server failures were silently read as `Connected`.
    ///
    /// The profile's request timeout is a *total* timeout for short requests
    /// such as the model list.
    fn http_client(&self) -> anyhow::Result<Client> {
        Client::builder()
            .timeout(self.timeout())
            .build()
            .map_err(|e| anyhow::anyhow!("failed to build HTTP client: {e}"))
    }

    /// Build the HTTP client for a streamed chat.
    ///
    /// A streamed reply takes as long as the model needs to write it, so the
    /// profile's request timeout must not cap the whole request: a total
    /// timeout cut off every reply that took longer to generate and lost it
    /// (only completed replies are recorded). The client bounds only
    /// connecting; [`Self::chat_stream`] bounds the wait for the reply to start
    /// with the response start timeout and [`Self::consume_stream`] each later
    /// wait for the next chunk with the request timeout, so a stalled server
    /// still fails (D-033, D-038).
    fn streaming_client(&self) -> anyhow::Result<Client> {
        if let Some(client) = self.streaming.get() {
            return Ok(client.clone());
        }
        let client = Client::builder()
            .connect_timeout(self.timeout())
            .build()
            .map_err(|e| anyhow::anyhow!("failed to build HTTP client: {e}"))?;
        // Another thread may have built one first; either works.
        Ok(self.streaming.get_or_init(|| client).clone())
    }

    /// Normalize the base URL: strip a trailing slash so `/v1` is appended cleanly.
    fn trim_base_url(&self) -> String {
        self.profile.base_url.trim_end_matches('/').to_string()
    }

    /// Build the full URL for the chat completions endpoint.
    fn chat_url(&self) -> String {
        format!("{}/v1/chat/completions", self.trim_base_url())
    }

    /// Build the full URL for the models listing endpoint.
    fn models_url(&self) -> String {
        format!("{}/v1/models", self.trim_base_url())
    }

    /// Attach the bearer token header when an API key is present.
    ///
    /// The key comes from the credential store, never from the profile's
    /// `credential_reference`, which is only a pointer into that store.
    fn with_auth(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.api_key {
            Some(key) => request.bearer_auth(key.expose()),
            None => request,
        }
    }

    /// Run an async HTTP request to the models endpoint and return the raw text.
    async fn get_models_text(&self) -> anyhow::Result<String> {
        let client = self.http_client()?;
        let url = self.models_url();
        tracing::debug!("models request to {url}");
        let resp = self.with_auth(client.get(&url)).send().await?;
        resp.text()
            .await
            .map_err(|e| anyhow::anyhow!("failed to read response body: {e}"))
    }

    /// Build the streaming chat request. Each optional field arrives already
    /// filtered by what the endpoint has rejected.
    #[allow(clippy::too_many_arguments)]
    fn build_chat_request(
        &self,
        messages: &[Message],
        options: &ChatOptions,
        include_usage: bool,
        reasoning_effort: Option<&str>,
        disable_thinking: bool,
        seed: Option<u64>,
        reasoning_budget: Option<u32>,
    ) -> anyhow::Result<reqwest::RequestBuilder> {
        let wire: Vec<serde_json::Value> = messages.iter().map(wire_message).collect();
        let mut body = serde_json::json!({
            "model": self.model_id(),
            "messages": wire,
            "stream": true,
        });
        if !options.tools.is_empty() {
            body["tools"] = serde_json::Value::Array(options.tools.clone());
        }
        if let Some(max_tokens) = options.max_tokens {
            body["max_tokens"] = serde_json::json!(max_tokens);
        }
        if include_usage {
            body["stream_options"] = serde_json::json!({ "include_usage": true });
        }
        if let Some(effort) = reasoning_effort {
            body["reasoning_effort"] = serde_json::json!(effort);
        }
        if let Some(seed) = seed {
            body["seed"] = serde_json::json!(seed);
        }
        if let Some(budget) = reasoning_budget {
            // The thinking budget PolyStrata and llama.cpp read: thinking
            // stops there and the reply keeps the rest of `max_tokens` (D-058).
            body["reasoning_budget_tokens"] = serde_json::json!(budget);
        }
        if disable_thinking {
            // The chat-template switch Qwen-style models use, honored by
            // llama.cpp, vLLM, and LM Studio (D-035).
            body["chat_template_kwargs"] = serde_json::json!({ "enable_thinking": false });
        }
        // The options only, never the messages, so this is safe to log at info
        // and lets the user check what was asked of the server.
        tracing::info!(
            model = %self.model_id(),
            max_tokens = ?options.max_tokens,
            reasoning_effort = ?reasoning_effort,
            seed = ?seed,
            reasoning_budget = ?reasoning_budget,
            thinking = if disable_thinking { "off (enable_thinking=false)" } else { "server default" },
            include_usage,
            "chat request"
        );
        let payload = body.to_string();
        let client = self.streaming_client()?;
        Ok(client
            .post(self.chat_url())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(payload))
    }

    /// Stream a chat completion, retrying transient failures.
    ///
    /// Runs inside [`tokio::Runtime::block_on`](tokio::runtime::Runtime::block_on)
    /// from [`Provider::chat`] so the trait stays object-safe.
    async fn chat_stream(
        &self,
        messages: Vec<Message>,
        options: &ChatOptions,
        cancel: Option<CancellationHandle>,
        on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        let mut attempt: u32 = 0;

        loop {
            // Cooperative cancellation with sub-second responsiveness.
            if let Some(cancel) = &cancel {
                if cancel.is_cancelled() {
                    tracing::info!("chat cancelled by caller");
                    return Err(Self::cancelled_error());
                }
            }

            // `RequestBuilder` is not cloneable, so build a fresh request each
            // attempt. Each attempt reads a new request from the endpoint.
            let include_usage = options.include_usage
                && !self
                    .usage_option_rejected
                    .load(std::sync::atomic::Ordering::SeqCst);
            let reasoning_effort = options.reasoning_effort.as_deref().filter(|_| {
                !self
                    .reasoning_option_rejected
                    .load(std::sync::atomic::Ordering::SeqCst)
            });
            let disable_thinking = options.disable_thinking
                && !self
                    .thinking_option_rejected
                    .load(std::sync::atomic::Ordering::SeqCst);
            let seed = options.seed.filter(|_| {
                !self
                    .seed_option_rejected
                    .load(std::sync::atomic::Ordering::SeqCst)
            });
            let reasoning_budget = options.reasoning_budget.filter(|_| {
                !self
                    .reasoning_budget_rejected
                    .load(std::sync::atomic::Ordering::SeqCst)
            });
            let request = match self.build_chat_request(
                &messages,
                options,
                include_usage,
                reasoning_effort,
                disable_thinking,
                seed,
                reasoning_budget,
            ) {
                Ok(request) => request,
                Err(e) => return Err(ProviderError::from(e)),
            };

            let started = std::time::Instant::now();
            let sent = match within(
                self.response_start_timeout(),
                self.with_auth(request).send(),
            )
            .await
            {
                Some(sent) => sent,
                // Not retried: a server still reading a long prompt would only
                // be asked to start again.
                None => return Err(self.start_timeout_error()),
            };
            match sent {
                Ok(response) => {
                    let status = response.status();
                    if status.is_success() {
                        match self
                            .consume_stream(response, started, cancel.clone(), on_event)
                            .await
                        {
                            Ok(response) => return Ok(response),
                            // An error event before any output is retried like
                            // a 5xx: nothing has reached the caller yet.
                            Err(StreamFailure {
                                error: ProviderError::Server(message),
                                before_output: true,
                            }) if attempt < MAX_RETRIES => {
                                attempt += 1;
                                let delay = retry_delay(None, attempt);
                                tracing::warn!(
                                    "the stream reported an error before any output ({message}); \
                                     retrying in {delay:?} (attempt {attempt}/{MAX_RETRIES})"
                                );
                                if sleep_or_cancel(delay, cancel.as_ref()).await {
                                    return Err(Self::cancelled_error());
                                }
                                continue;
                            }
                            Err(failure) => return Err(failure.error),
                        }
                    }
                    let retry_after = retry_after_header(&response);
                    // A server asking for a longer wait than we are willing to
                    // block a chat turn for gets its error surfaced instead of a
                    // retry that would ignore its `Retry-After`.
                    let wait_acceptable =
                        retry_after.map_or(true, |seconds| seconds <= MAX_RETRY_AFTER_SECS);
                    if should_retry_status(status) && attempt < MAX_RETRIES && wait_acceptable {
                        attempt += 1;
                        let delay = retry_delay(retry_after, attempt);
                        tracing::warn!(
                            "chat returned {status}; retrying in {delay:?} (attempt {attempt}/{MAX_RETRIES})"
                        );
                        if sleep_or_cancel(delay, cancel.as_ref()).await {
                            tracing::info!("chat cancelled during retry wait");
                            return Err(Self::cancelled_error());
                        }
                        continue;
                    }
                    let body = response.text().await.unwrap_or_default();
                    // An overflow is never a rejected option, even when the
                    // error text happens to name one.
                    if is_context_overflow(status, &body) {
                        return Err(self.map_status(status, &body));
                    }
                    // Some servers reject the streamed-usage option outright.
                    // Remember that and retry once without it (`PR-10`); this
                    // does not count against the transient-retry budget.
                    // The same for `reasoning_effort` (`PR-12`): servers and
                    // models that do not support it may reject the field.
                    if reasoning_effort.is_some()
                        && rejects_field(status, &body, "reasoning_effort")
                    {
                        tracing::info!("endpoint rejected reasoning_effort; retrying without it");
                        self.reasoning_option_rejected
                            .store(true, std::sync::atomic::Ordering::SeqCst);
                        continue;
                    }
                    if reasoning_budget.is_some()
                        && rejects_field(status, &body, "reasoning_budget_tokens")
                    {
                        tracing::info!(
                            "endpoint rejected reasoning_budget_tokens; retrying without it"
                        );
                        self.reasoning_budget_rejected
                            .store(true, std::sync::atomic::Ordering::SeqCst);
                        continue;
                    }
                    if seed.is_some() && rejects_field(status, &body, "seed") {
                        tracing::info!("endpoint rejected seed; retrying without it");
                        self.seed_option_rejected
                            .store(true, std::sync::atomic::Ordering::SeqCst);
                        continue;
                    }
                    if disable_thinking && rejects_field(status, &body, "chat_template_kwargs") {
                        tracing::info!(
                            "endpoint rejected chat_template_kwargs; retrying without it"
                        );
                        self.thinking_option_rejected
                            .store(true, std::sync::atomic::Ordering::SeqCst);
                        continue;
                    }
                    if include_usage && rejects_field(status, &body, "stream_options") {
                        tracing::info!("endpoint rejected stream_options; retrying without it");
                        self.usage_option_rejected
                            .store(true, std::sync::atomic::Ordering::SeqCst);
                        continue;
                    }
                    return Err(self.map_status(status, &body));
                }
                Err(e) => {
                    // A transport-level failure. Retry transient ones, surface others.
                    if attempt < MAX_RETRIES {
                        attempt += 1;
                        let delay = retry_delay(None, attempt);
                        tracing::warn!(
                            "chat request failed: {e}; retrying in {delay:?} (attempt {attempt}/{MAX_RETRIES})"
                        );
                        if sleep_or_cancel(delay, cancel.as_ref()).await {
                            tracing::info!("chat cancelled during retry wait");
                            return Err(Self::cancelled_error());
                        }
                        continue;
                    }
                    return Err(ProviderError::from(anyhow::Error::from(e)));
                }
            }
        }
    }

    /// Consume a streaming chat response, normalizing each SSE event.
    ///
    /// Yields a [`NormalizedResponse`] through `on_event` for each streamed
    /// delta, and returns the fully-accumulated response once the stream closes.
    /// Until the first chunk arrives, the wait since `started` is bounded by the
    /// response start timeout; after that, each gap between chunks by the
    /// request timeout. A zero timeout means no limit.
    async fn consume_stream(
        &self,
        response: reqwest::Response,
        started: std::time::Instant,
        cancel: Option<CancellationHandle>,
        on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, StreamFailure> {
        let fail = |error: ProviderError| StreamFailure {
            error,
            before_output: false,
        };
        // Diagnostic: record how the endpoint actually answered so a non-SSE or
        // error body can be distinguished from a malformed SSE line.
        let status = response.status();
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .map(|value| value.to_str().unwrap_or_default())
            .unwrap_or_default();
        tracing::debug!(
            status = %status,
            content_type = %content_type,
            "consuming chat stream"
        );
        let mut stream = response.bytes_stream();
        let mut parser = SseParser::new();
        let mut state = ChatStreamState::default();
        // When the last chunk arrived, or `None` before the first.
        let mut last_chunk: Option<std::time::Instant> = None;
        // The last few payloads, logged if the stream yields nothing (K-030).
        let mut recent: std::collections::VecDeque<String> = std::collections::VecDeque::new();

        loop {
            // Check cancellation between chunks without blocking: the wait for the
            // next chunk below is bounded, so cancellation stays responsive even
            // when the endpoint is quiet, and a busy stream is never throttled.
            if let Some(cancel) = &cancel {
                if cancel.is_cancelled() {
                    tracing::info!("stream cancelled by caller");
                    return Err(fail(Self::cancelled_error()));
                }
            }

            let next = match tokio::time::timeout(Duration::from_millis(200), stream.next()).await {
                Ok(next) => next,
                // No chunk yet; check the timeouts, then loop to re-check
                // cancellation.
                Err(_) => {
                    match last_chunk {
                        None => {
                            let limit = self.response_start_timeout();
                            if !limit.is_zero() && started.elapsed() > limit {
                                return Err(fail(self.start_timeout_error()));
                            }
                        }
                        Some(at) => {
                            let limit = self.timeout();
                            if !limit.is_zero() && at.elapsed() > limit {
                                return Err(fail(ProviderError::Connection(format!(
                                    "the server stopped sending the reply for more than {} ms \
                                     (the request timeout in the provider settings)",
                                    limit.as_millis()
                                ))));
                            }
                        }
                    }
                    continue;
                }
            };

            match next {
                Some(chunk) => {
                    last_chunk = Some(std::time::Instant::now());
                    let bytes = chunk.map_err(|e| {
                        fail(ProviderError::Connection(format!(
                            "failed to read stream chunk: {e}"
                        )))
                    })?;
                    parser.feed(&bytes);
                    while let Some(event) = parser.pop_next() {
                        match event {
                            SseEvent::Done => return Ok(finish(&state, &recent)),
                            SseEvent::Data(payload) => {
                                if recent.len() == 5 {
                                    recent.pop_front();
                                }
                                recent.push_back(payload.chars().take(500).collect());
                                let before_output = !state.has_output();
                                let response =
                                    parse_chunk(&payload, &mut state).map_err(|error| {
                                        StreamFailure {
                                            error,
                                            before_output,
                                        }
                                    })?;
                                if on_event(response).is_err() {
                                    // The caller declined this event; stop the stream.
                                    return Ok(state.finalize());
                                }
                            }
                        }
                    }
                }
                // The stream ended without the `[DONE]` sentinel; finalize with
                // whatever was accumulated.
                None => return Ok(finish(&state, &recent)),
            }
        }
    }

    /// Map a non-2xx HTTP status into a normalized [`ProviderError`].
    fn map_status(&self, status: StatusCode, body: &str) -> ProviderError {
        let message = if body.trim().is_empty() {
            status.as_str().to_string()
        } else {
            body.to_string()
        };
        if is_context_overflow(status, body) {
            return ProviderError::ContextOverflow(message);
        }
        match status {
            s if s == StatusCode::UNAUTHORIZED || s == StatusCode::FORBIDDEN => {
                ProviderError::Authentication(message)
            }
            s if s == StatusCode::TOO_MANY_REQUESTS => ProviderError::RateLimited(message),
            s if s.is_server_error() => ProviderError::Server(message),
            s if s.is_client_error() => ProviderError::Other {
                status_code: Some(s.as_u16()),
                message,
            },
            _ => ProviderError::Other {
                status_code: Some(status.as_u16()),
                message,
            },
        }
    }

    /// The normalized error returned when the caller cancels a streaming chat.
    fn cancelled_error() -> ProviderError {
        ProviderError::Connection("chat cancelled by caller".to_string())
    }
}

impl Provider for OpenAiCompatibleProvider {
    fn id(&self) -> &str {
        &self.profile.id
    }

    fn display_name(&self) -> &str {
        &self.profile.name
    }

    fn check_connectivity(&self) -> ProviderConnectivity {
        match self.runtime.block_on(self.get_models_text()) {
            Ok(_) => {
                // A 200 response means the endpoint is reachable; an error body
                // still proves reachability, so classify by status is not
                // available here — treat any successful text as connected.
                ProviderConnectivity::Connected {
                    message: format!("{} responded", self.display_name()),
                }
            }
            Err(e) => ProviderConnectivity::Disconnected {
                message: e.to_string(),
            },
        }
    }

    fn discover_models(&self) -> Vec<ModelInfo> {
        match self.runtime.block_on(self.get_models_text()) {
            Ok(body) => parse_model_list(&body),
            Err(e) => {
                tracing::warn!("model discovery failed: {e}");
                Vec::new()
            }
        }
    }

    fn probe_capabilities(&self) -> ModelCapabilities {
        // This sprint probes by attempting the models endpoint. A successful
        // response means the list endpoint exists; context window, usage, and
        // tool calling remain user-configured/unknown because this endpoint does
        // not expose them reliably.
        let mut caps = ModelCapabilities::unknown();
        match self.runtime.block_on(self.get_models_text()) {
            Ok(_) => caps.has_model_list = Capability::discovered(true),
            Err(e) => tracing::debug!("capability probe failed: {e}"),
        }
        caps
    }

    fn chat(
        &self,
        messages: Vec<Message>,
        cancel: Option<CancellationHandle>,
        on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        // The streaming loop runs on the provider side inside block_on so the
        // trait stays object-safe.
        self.chat_with_options(messages, &ChatOptions::default(), cancel, on_event)
    }

    fn chat_with_options(
        &self,
        messages: Vec<Message>,
        options: &ChatOptions,
        cancel: Option<CancellationHandle>,
        on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        self.runtime
            .block_on(self.chat_stream(messages, options, cancel, on_event))
    }

    fn usage_option_rejected(&self) -> bool {
        self.usage_option_rejected
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    fn reasoning_option_rejected(&self) -> bool {
        self.reasoning_option_rejected
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    fn thinking_option_rejected(&self) -> bool {
        self.thinking_option_rejected
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    fn reasoning_budget_rejected(&self) -> bool {
        self.reasoning_budget_rejected
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    fn seed_option_rejected(&self) -> bool {
        self.seed_option_rejected
            .load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// The maximum number of retries for a transient chat failure.
const MAX_RETRIES: u32 = 4;

/// The longest `Retry-After` the provider will wait out, in seconds. A longer
/// requested wait surfaces the error to the caller instead of retrying.
const MAX_RETRY_AFTER_SECS: u64 = 30;

/// How often a retry wait re-checks for cancellation.
const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Sleep for `delay`, waking early if `cancel` is flagged.
///
/// Returns `true` if the wait ended because of cancellation. Checking in short
/// slices keeps cancellation sub-second even while honoring a long `Retry-After`.
async fn sleep_or_cancel(delay: Duration, cancel: Option<&CancellationHandle>) -> bool {
    let Some(cancel) = cancel else {
        tokio::time::sleep(delay).await;
        return false;
    };
    let deadline = tokio::time::Instant::now() + delay;
    loop {
        if cancel.is_cancelled() {
            return true;
        }
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return false;
        }
        tokio::time::sleep((deadline - now).min(CANCEL_POLL_INTERVAL)).await;
    }
}

/// A single streamed chat-completion chunk, before normalization.
///
/// Mirrors the OpenAI streaming wire contract: per-token `delta` and
/// `finish_reason` live inside the single `choices[0]` entry, while an optional
/// `usage` block sits at the top level.
#[derive(Debug, Deserialize)]
struct ChatChunk {
    /// The choice entries. A chat-completion chunk carries exactly one.
    #[serde(default)]
    choices: Vec<ChatChoice>,
    /// Usage statistics, reported on the final chunk by most OpenAI-compatible
    /// endpoints. Optional because not every endpoint reports usage per chunk.
    #[serde(default)]
    usage: Option<ChatUsage>,
    /// An error the server reports inside the stream (`data: {"error": …}`),
    /// for example when generation fails after the response started.
    #[serde(default)]
    error: Option<serde_json::Value>,
}

/// The first (and only) choice of a streamed chat-completion chunk.
#[derive(Debug, Default, Deserialize)]
struct ChatChoice {
    /// The delta payload carrying incremental content.
    #[serde(default)]
    delta: ChatDelta,
    /// Whether the choice ends the stream.
    #[serde(default)]
    finish_reason: Option<String>,
}

/// The incremental content of a streamed chunk.
#[derive(Debug, Default, Deserialize)]
struct ChatDelta {
    /// The assistant text produced by this chunk.
    #[serde(default)]
    content: Option<String>,
    /// Reasoning text, as sent by servers that separate it from the answer
    /// (`reasoning_content` on llama.cpp/vLLM/LM Studio, `reasoning` on others).
    #[serde(default, alias = "reasoning")]
    reasoning_content: Option<String>,
    /// Incremental tool-call fragments. A call's `id` and `function.name` arrive
    /// on its first fragment; `function.arguments` arrives as JSON text split
    /// across any number of later fragments, keyed by `index` for parallel calls.
    #[serde(default)]
    tool_calls: Option<Vec<ToolCallDelta>>,
}

/// One streamed fragment of a tool call.
#[derive(Debug, Default, Deserialize)]
struct ToolCallDelta {
    /// Which call this fragment belongs to. Some servers omit it when they send
    /// one call per chunk; see [`ChatStreamState::push_tool_call_delta`].
    #[serde(default)]
    index: Option<usize>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    function: Option<FunctionDelta>,
}

/// The function part of a streamed tool-call fragment.
#[derive(Debug, Default, Deserialize)]
struct FunctionDelta {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
}

/// A message in the OpenAI chat format: tool calls carry their arguments as a
/// JSON string, and an assistant message that only calls tools has `null`
/// content.
fn wire_message(message: &Message) -> serde_json::Value {
    let mut wire = serde_json::json!({
        "role": message.role,
        "content": message.content,
    });
    if !message.tool_calls.is_empty() {
        let calls: Vec<serde_json::Value> = message
            .tool_calls
            .iter()
            .map(|call| {
                let arguments = match &call.arguments {
                    // Arguments the model sent as invalid JSON are echoed as sent.
                    serde_json::Value::String(raw) => raw.clone(),
                    other => other.to_string(),
                };
                serde_json::json!({
                    "id": call.id,
                    "type": "function",
                    "function": { "name": call.function_name, "arguments": arguments },
                })
            })
            .collect();
        wire["tool_calls"] = serde_json::Value::Array(calls);
        if message.content.is_empty() {
            wire["content"] = serde_json::Value::Null;
        }
    }
    if let Some(id) = &message.tool_call_id {
        wire["tool_call_id"] = serde_json::json!(id);
    }
    if let Some(reasoning) = &message.reasoning {
        // The name llama.cpp, vLLM, SGLang and LM Studio read back (`PR-7`).
        wire["reasoning_content"] = serde_json::json!(reasoning);
    }
    wire
}

/// A tool call being assembled from streamed fragments.
#[derive(Debug, Default, Clone)]
struct PartialToolCall {
    index: usize,
    id: String,
    name: String,
    /// The raw argument JSON text received so far; it is incomplete until the
    /// stream ends.
    arguments: String,
}

impl PartialToolCall {
    /// Normalize into a [`ToolCall`].
    ///
    /// Arguments that parse as JSON become that value; an empty string (a call
    /// with no arguments) becomes `{}`. Anything else, such as arguments still
    /// arriving mid-stream or malformed JSON from the model, is kept as a JSON
    /// string holding the raw text, so nothing the model sent is lost.
    fn to_tool_call(&self) -> ToolCall {
        let trimmed = self.arguments.trim();
        let arguments = if trimmed.is_empty() {
            serde_json::Value::Object(serde_json::Map::new())
        } else {
            serde_json::from_str(trimmed)
                .unwrap_or_else(|_| serde_json::Value::String(self.arguments.clone()))
        };
        ToolCall {
            id: self.id.clone(),
            function_name: self.name.clone(),
            arguments,
        }
    }
}

/// The `usage` block reported on a streamed chunk.
#[derive(Debug, Default, Deserialize)]
struct ChatUsage {
    #[serde(default)]
    prompt_tokens: u32,
    #[serde(default)]
    completion_tokens: u32,
    #[serde(default)]
    total_tokens: u32,
}

impl ChatUsage {
    /// Normalize into the shared [`crate::conversation::Usage`] type.
    fn into_normalized(self) -> crate::conversation::Usage {
        crate::conversation::Usage {
            prompt_tokens: self.prompt_tokens,
            completion_tokens: self.completion_tokens,
            total_tokens: self.total_tokens,
        }
    }
}

/// Accumulated state while consuming a streamed chat completion.
#[derive(Debug, Default)]
struct ChatStreamState {
    /// The raw assistant text accumulated across chunks, which may still contain
    /// inline `<think>` blocks. Use [`ChatStreamState::split`] for the parts.
    content: String,
    /// Reasoning received through a dedicated delta field.
    reasoning: String,
    /// Whether the stream emitted the `[DONE]` sentinel.
    ended: bool,
    /// Whether a chunk reported `finish_reason: "length"`: the server stopped
    /// at `max_tokens`.
    cut_off: bool,
    /// The most recent `usage` block seen on the stream.
    usage: Option<crate::conversation::Usage>,
    /// Tool calls assembled so far, in the order their first fragment arrived.
    tool_calls: Vec<PartialToolCall>,
}

impl ChatStreamState {
    /// The fully-accumulated response, whether or not the stream ended cleanly.
    /// Whether any text, reasoning, or tool call has arrived.
    fn has_output(&self) -> bool {
        !self.content.is_empty() || !self.reasoning.is_empty() || !self.tool_calls.is_empty()
    }

    fn finalize(&self) -> NormalizedResponse {
        let (answer, reasoning) = self.split(false);
        let mut response = NormalizedResponse::text(answer);
        response.reasoning = reasoning;
        if let Some(usage) = self.usage.clone() {
            response.usage = usage;
            response.usage_reported = true;
        }
        response.tool_calls = self.normalized_tool_calls();
        response.cut_off = self.cut_off;
        response
    }

    /// The tool calls assembled so far, normalized.
    fn normalized_tool_calls(&self) -> Vec<ToolCall> {
        self.tool_calls
            .iter()
            .map(PartialToolCall::to_tool_call)
            .collect()
    }

    /// Merge one streamed tool-call fragment into the call it belongs to.
    ///
    /// Fragments are matched by `index`. When a server omits `index`, a fragment
    /// carrying a new `id` starts a new call and any other fragment continues the
    /// most recent one, which covers servers that send each call whole.
    fn push_tool_call_delta(&mut self, delta: &ToolCallDelta) {
        let index = match delta.index {
            Some(index) => index,
            None => {
                let starts_new = match (&delta.id, self.tool_calls.last()) {
                    (Some(id), Some(last)) => !id.is_empty() && *id != last.id,
                    (_, None) => true,
                    (None, Some(_)) => false,
                };
                match self.tool_calls.last() {
                    Some(last) if !starts_new => last.index,
                    _ => self
                        .tool_calls
                        .iter()
                        .map(|c| c.index + 1)
                        .max()
                        .unwrap_or(0),
                }
            }
        };
        let position = match self.tool_calls.iter().position(|c| c.index == index) {
            Some(position) => position,
            None => {
                self.tool_calls.push(PartialToolCall {
                    index,
                    ..PartialToolCall::default()
                });
                self.tool_calls.len() - 1
            }
        };
        let call = &mut self.tool_calls[position];
        if let Some(id) = delta.id.as_deref().filter(|id| !id.is_empty()) {
            call.id = id.to_string();
        }
        if let Some(function) = &delta.function {
            if let Some(name) = function.name.as_deref().filter(|n| !n.is_empty()) {
                call.name = name.to_string();
            }
            if let Some(arguments) = &function.arguments {
                call.arguments.push_str(arguments);
            }
        }
    }
}

impl ChatStreamState {
    /// Split the accumulated output into `(answer, reasoning)`.
    ///
    /// Reasoning is the dedicated field plus anything inside inline
    /// `<think>…</think>` blocks (an unclosed block runs to the end). A trailing
    /// partial tag is held back while `streaming` so it never flashes on screen;
    /// once the stream has ended nothing is held back.
    fn split(&self, streaming: bool) -> (String, String) {
        split_think(&self.content, &self.reasoning, streaming)
    }
}

const THINK_OPEN: &str = "<think>";
const THINK_CLOSE: &str = "</think>";

/// See [`ChatStreamState::split`].
fn split_think(raw: &str, field_reasoning: &str, streaming: bool) -> (String, String) {
    let mut answer = String::new();
    let mut reasoning = field_reasoning.to_string();
    let mut rest = raw;
    loop {
        match rest.find(THINK_OPEN) {
            Some(start) => {
                answer.push_str(&rest[..start]);
                let after = &rest[start + THINK_OPEN.len()..];
                match after.find(THINK_CLOSE) {
                    Some(end) => {
                        reasoning.push_str(&after[..end]);
                        rest = &after[end + THINK_CLOSE.len()..];
                    }
                    None => {
                        reasoning.push_str(hold_back_partial(after, THINK_CLOSE, streaming));
                        break;
                    }
                }
            }
            None => {
                answer.push_str(hold_back_partial(rest, THINK_OPEN, streaming));
                break;
            }
        }
    }
    (
        answer.trim_start().to_string(),
        reasoning.trim().to_string(),
    )
}

/// `text` without a trailing prefix of `tag` (a tag still arriving), when `streaming`.
fn hold_back_partial<'a>(text: &'a str, tag: &str, streaming: bool) -> &'a str {
    if !streaming {
        return text;
    }
    for len in (1..tag.len()).rev() {
        if text.ends_with(&tag[..len]) {
            return &text[..text.len() - len];
        }
    }
    text
}

/// Parse a single SSE `data:` payload into a normalized [`NormalizedResponse`].
///
/// Accumulates incremental content and the latest `usage` block into `state`,
/// and returns the current normalized snapshot. Returns an error if the payload
/// is not a valid chat-completion chunk.
/// A failed stream, and whether it failed before any output reached the
/// caller (so the request can be retried).
struct StreamFailure {
    error: ProviderError,
    before_output: bool,
}

/// The finished response; an empty one (no text, reasoning, calls, or usage)
/// is logged with the stream's last payloads, to diagnose K-030.
fn finish(
    state: &ChatStreamState,
    recent: &std::collections::VecDeque<String>,
) -> NormalizedResponse {
    let response = state.finalize();
    if !state.has_output() && state.usage.is_none() {
        tracing::warn!(
            last_payloads = ?recent,
            "the chat stream ended with no text, reasoning, tool calls, or usage"
        );
    }
    response
}

/// The message of an in-stream error object, whatever its shape.
fn stream_error_message(error: &serde_json::Value) -> String {
    error
        .get("message")
        .and_then(|m| m.as_str())
        .map(str::to_string)
        .or_else(|| error.as_str().map(str::to_string))
        .unwrap_or_else(|| error.to_string())
}

fn parse_chunk(
    payload: &str,
    state: &mut ChatStreamState,
) -> Result<NormalizedResponse, ProviderError> {
    let chunk: ChatChunk = match serde_json::from_str(payload) {
        Ok(chunk) => chunk,
        Err(e) => {
            // Diagnostic: expose the offending payload so a non-JSON line (SSE
            // comment/heartbeat, `event:`/`id:` field, or a non-SSE error body)
            // can be distinguished from a genuinely malformed chunk.
            tracing::debug!(
                payload = %format!("{payload:?}"),
                "failed to parse chat chunk: {e}"
            );
            return Err(ProviderError::Other {
                status_code: None,
                message: format!("failed to parse chat chunk: {e}"),
            });
        }
    };
    if let Some(error) = &chunk.error {
        let message = stream_error_message(error);
        let body = error.to_string();
        return Err(if is_context_overflow(StatusCode::BAD_REQUEST, &body) {
            ProviderError::ContextOverflow(message)
        } else {
            ProviderError::Server(format!(
                "the server reported an error in the stream: {message}"
            ))
        });
    }
    // The streaming contract carries incremental content inside `choices[0]`.
    if let Some(choice) = chunk.choices.first() {
        if let Some(content) = &choice.delta.content {
            state.content.push_str(content);
        }
        if let Some(reasoning) = &choice.delta.reasoning_content {
            state.reasoning.push_str(reasoning);
        }
        for delta in choice.delta.tool_calls.iter().flatten() {
            state.push_tool_call_delta(delta);
        }
        if matches!(
            choice.finish_reason.as_deref(),
            Some("stop" | "tool_calls" | "function_call")
        ) {
            state.ended = true;
        }
        if choice.finish_reason.as_deref() == Some("length") {
            state.cut_off = true;
        }
    }
    if let Some(usage) = chunk.usage {
        state.usage = Some(usage.into_normalized());
    }
    let (answer, reasoning) = state.split(true);
    Ok(NormalizedResponse {
        message: Message::assistant(answer),
        tool_calls: state.normalized_tool_calls(),
        usage: state.usage.clone().unwrap_or_default(),
        reasoning,
        usage_reported: state.usage.is_some(),
        cut_off: state.cut_off,
    })
}

/// Await `future` for at most `limit`; a zero limit waits without one.
async fn within<F: std::future::Future>(limit: Duration, future: F) -> Option<F::Output> {
    if limit.is_zero() {
        Some(future.await)
    } else {
        tokio::time::timeout(limit, future).await.ok()
    }
}

/// Whether an error response says the request is longer than the model's
/// context window. Servers word this differently; these are the common forms
/// (OpenAI's `context_length_exceeded`, llama.cpp, vLLM, LM Studio).
fn is_context_overflow(status: StatusCode, body: &str) -> bool {
    if !(status == StatusCode::BAD_REQUEST || status == StatusCode::PAYLOAD_TOO_LARGE) {
        return false;
    }
    let lower = body.to_ascii_lowercase();
    [
        "context_length_exceeded",
        "maximum context length",
        "context length",
        "context window",
        "exceeds the context",
        "too many tokens",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Whether an error response rejects an optional request field by name.
///
/// Only the error's own description is searched (see [`error_description`]),
/// never the whole body: some servers echo the request in validation errors,
/// and a match there would turn the option off for good after an unrelated
/// error.
fn rejects_field(status: StatusCode, body: &str, field: &str) -> bool {
    (status == StatusCode::BAD_REQUEST || status == StatusCode::UNPROCESSABLE_ENTITY)
        && error_description(body).contains(field)
}

/// The parts of an error body that describe the error, without any echoed
/// input: OpenAI's `error.message` and `error.param`, a top-level `message`
/// or `detail` string, and for FastAPI/pydantic `detail` lists each entry's
/// `loc` and `msg`. A body that is not JSON is used as it is.
fn error_description(body: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return body.to_string();
    };
    let mut parts: Vec<String> = Vec::new();
    let mut push = |v: Option<&serde_json::Value>| {
        if let Some(text) = v.and_then(|v| v.as_str()) {
            parts.push(text.to_string());
        }
    };
    if let Some(error) = value.get("error") {
        if error.is_string() {
            push(Some(error));
        }
        push(error.get("message"));
        push(error.get("param"));
    }
    push(value.get("message"));
    match value.get("detail") {
        Some(serde_json::Value::Array(entries)) => {
            for entry in entries {
                if let Some(loc) = entry.get("loc").and_then(|l| l.as_array()) {
                    for part in loc {
                        push(Some(part));
                    }
                }
                push(entry.get("msg"));
            }
        }
        detail => push(detail),
    }
    parts.join("\n")
}

/// Whether a non-2xx status should be retried.
fn should_retry_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::TOO_MANY_REQUESTS
            | StatusCode::BAD_GATEWAY
            | StatusCode::SERVICE_UNAVAILABLE
            | StatusCode::GATEWAY_TIMEOUT
    )
}

/// Compute the backoff delay before the next retry.
///
/// Honors a `Retry-After` header expressed in seconds when present (never
/// retrying earlier than asked, with up to 250 ms of jitter on top); otherwise
/// uses exponential backoff based on the attempt number. Callers only pass a
/// `Retry-After` at or below [`MAX_RETRY_AFTER_SECS`].
///
/// A small amount of uniform jitter is added so concurrent clients that all
/// compute the same backoff do not wake at the same instant and retry
/// together, re-congesting the endpoint (a "thundering herd"). The jitter is
/// bounded to a fraction of the backoff so it never dominates the delay.
fn retry_delay(retry_after: Option<u64>, attempt: u32) -> Duration {
    if let Some(seconds) = retry_after {
        return Duration::from_secs(seconds) + Duration::from_millis(jitter(1000));
    }
    // Exponential backoff: 100ms, 200ms, 400ms, 800ms, ...
    let base: u64 = 100;
    let delay_ms = base * 2u64.pow(attempt.saturating_sub(1));
    let jitter_ms = jitter(delay_ms);
    Duration::from_millis(delay_ms.saturating_add(jitter_ms))
}

/// Read the `Retry-After` header (seconds form) from a response.
fn retry_after_header(response: &reqwest::Response) -> Option<u64> {
    let value = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?;
    value.parse::<u64>().ok()
}

/// Uniform jitter in `[0, base_ms / 4)`.
///
/// Bounded to a quarter of the backoff so the jitter never dominates the delay
/// but still deschedules retries that would otherwise fire in lockstep.
fn jitter(base_ms: u64) -> u64 {
    if base_ms == 0 {
        return 0;
    }
    let bound = base_ms / 4;
    let mut bytes = [0u8; 4];
    rand::thread_rng().fill_bytes(&mut bytes);
    let raw = u32::from_le_bytes(bytes);
    let fraction = raw as f64 / u32::MAX as f64;
    (bound as f64 * fraction) as u64
}

impl ProviderFromProfile for OpenAiCompatibleProvider {
    fn from_profile(profile: &ProviderProfile) -> Result<Box<dyn Provider>, ProviderError> {
        // Validate before building so configuration errors surface early as a
        // Configuration error the user can fix in settings.
        match profile.validate_connectable() {
            Ok(()) => Ok(Box::new(Self::new(profile.clone()))),
            Err(reason) => Err(ProviderError::Configuration(reason)),
        }
    }
}

/// The `GET /v1/models` list envelope returned by OpenAI-compatible endpoints.
#[derive(Debug, Deserialize)]
struct ModelListResponse {
    data: Vec<ModelEntry>,
}

/// A single entry in a [`ModelListResponse`].
#[derive(Debug, Deserialize)]
struct ModelEntry {
    id: String,
}

/// Parse a model-list body into a list of model identifiers.
fn parse_model_list(body: &str) -> Vec<ModelInfo> {
    match serde_json::from_str::<ModelListResponse>(body) {
        Ok(list) => list
            .data
            .into_iter()
            .map(|entry| ModelInfo { id: entry.id })
            .collect(),
        Err(e) => {
            tracing::warn!("failed to parse model list: {e}");
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_rejected_field_is_read_from_the_error_not_the_echoed_request() {
        use reqwest::StatusCode;
        let named =
            r#"{"error":{"message":"Unrecognized request argument supplied: reasoning_effort"}}"#;
        assert!(super::rejects_field(
            StatusCode::BAD_REQUEST,
            named,
            "reasoning_effort"
        ));
        let param = r#"{"error":{"message":"bad value","param":"stream_options"}}"#;
        assert!(super::rejects_field(
            StatusCode::BAD_REQUEST,
            param,
            "stream_options"
        ));
        let pydantic = r#"{"detail":[{"loc":["body","chat_template_kwargs"],"msg":"Extra inputs are not permitted","input":{"enable_thinking":false}}]}"#;
        assert!(super::rejects_field(
            StatusCode::UNPROCESSABLE_ENTITY,
            pydantic,
            "chat_template_kwargs"
        ));
        // An unrelated error that echoes the whole request names every field.
        let echoed = r#"{"detail":[{"loc":["body","messages",0,"role"],"msg":"Input should be 'user'","input":{"model":"m","reasoning_effort":"low","stream_options":{"include_usage":true}}}]}"#;
        assert!(!super::rejects_field(
            StatusCode::UNPROCESSABLE_ENTITY,
            echoed,
            "reasoning_effort"
        ));
        assert!(!super::rejects_field(
            StatusCode::UNPROCESSABLE_ENTITY,
            echoed,
            "stream_options"
        ));
        // A plain-text error is searched as it is.
        assert!(super::rejects_field(
            StatusCode::BAD_REQUEST,
            "unknown field stream_options",
            "stream_options"
        ));
    }

    use super::split_think;

    #[test]
    fn wire_messages_use_the_openai_tool_format() {
        use crate::conversation::models::ToolCall;
        let mut assistant = Message::assistant("");
        assistant.tool_calls = vec![
            ToolCall {
                id: "c1".into(),
                function_name: "read_file".into(),
                arguments: serde_json::json!({"path": "a"}),
            },
            ToolCall {
                id: "c2".into(),
                function_name: "x".into(),
                arguments: serde_json::Value::String("{bad".into()),
            },
        ];
        let wire = wire_message(&assistant);
        assert_eq!(wire["content"], serde_json::Value::Null);
        assert_eq!(wire["tool_calls"][0]["type"], "function");
        assert_eq!(wire["tool_calls"][0]["function"]["name"], "read_file");
        assert_eq!(
            wire["tool_calls"][0]["function"]["arguments"],
            "{\"path\":\"a\"}"
        );
        assert_eq!(wire["tool_calls"][1]["function"]["arguments"], "{bad");
        let tool = wire_message(&Message::tool("c1", "out"));
        assert_eq!(
            tool,
            serde_json::json!({"role": "tool", "content": "out", "tool_call_id": "c1"})
        );
        let mut thinking = Message::assistant("text");
        thinking.reasoning = Some("why".into());
        assert_eq!(wire_message(&thinking)["reasoning_content"], "why");
        assert!(wire.get("reasoning_content").is_none());
        let plain = wire_message(&Message::user("hi"));
        assert_eq!(plain, serde_json::json!({"role": "user", "content": "hi"}));
    }

    #[test]
    fn split_think_separates_inline_think_block() {
        let (answer, reasoning) = split_think("<think>plan it</think>\nThe answer.", "", false);
        assert_eq!(answer, "The answer.");
        assert_eq!(reasoning, "plan it");
    }

    #[test]
    fn split_think_treats_unclosed_block_as_reasoning() {
        let (answer, reasoning) = split_think("<think>still thinking", "", true);
        assert_eq!(answer, "");
        assert_eq!(reasoning, "still thinking");
    }

    #[test]
    fn split_think_holds_back_partial_tags_only_while_streaming() {
        assert_eq!(split_think("Hello <thi", "", true).0, "Hello ");
        assert_eq!(split_think("<think>x</thi", "", true).1, "x");
        assert_eq!(split_think("a <", "", false).0, "a <");
    }

    #[test]
    fn split_think_keeps_dedicated_field_reasoning() {
        let (answer, reasoning) = split_think("done", "from field", false);
        assert_eq!(answer, "done");
        assert_eq!(reasoning, "from field");
    }

    #[test]
    fn parse_chunk_reads_reasoning_content_and_reasoning_aliases() {
        let mut state = super::ChatStreamState::default();
        super::parse_chunk(
            r#"{"choices":[{"delta":{"reasoning_content":"hm "}}]}"#,
            &mut state,
        )
        .unwrap();
        let response = super::parse_chunk(
            r#"{"choices":[{"delta":{"reasoning":"ok","content":"Hi"}}]}"#,
            &mut state,
        )
        .unwrap();
        assert_eq!(response.reasoning, "hm ok");
        assert_eq!(response.message.content, "Hi");
    }

    use super::*;

    fn test_profile(id: &str) -> ProviderProfile {
        ProviderProfile {
            id: id.to_string(),
            name: id.to_string(),
            api_style: crate::settings::ApiStyle::OpenAiCompatible,
            base_url: "http://localhost:8080/".to_string(),
            credential_reference: String::new(),
            model: crate::settings::ModelConfig {
                model_id: "mock-model".to_string(),
                context_window: None,
                context_window_source: crate::settings::CapabilitySource::UserConfigured,
                max_output_tokens: None,
                request_timeout_ms: 30_000,
                response_start_timeout_ms: 300_000,
                thinking_enabled: true,
                reasoning_level: Default::default(),
                uncalibrated_margin_percent: 25,
                safety_margin_percent: 10,
                thinking_budget_tokens: None,
            },
            capabilities: crate::settings::CapabilityFlags::default(),
        }
    }

    #[test]
    fn url_building_normalizes_trailing_slash() {
        let provider = OpenAiCompatibleProvider::new(test_profile("p1"));
        assert_eq!(
            provider.chat_url(),
            "http://localhost:8080/v1/chat/completions"
        );
        assert_eq!(provider.models_url(), "http://localhost:8080/v1/models");
    }

    #[test]
    fn from_profile_rejects_missing_base_url() {
        let mut profile = test_profile("p1");
        profile.base_url = String::new();
        assert!(OpenAiCompatibleProvider::from_profile(&profile).is_err());
    }

    #[test]
    fn from_profile_accepts_connectable_profile() {
        let profile = test_profile("p1");
        assert!(OpenAiCompatibleProvider::from_profile(&profile).is_ok());
    }

    #[test]
    fn parse_model_list_extracts_ids() {
        let body = r#"{"data":[{"id":"gpt-4o"},{"id":"llama-3"}]}"#;
        let models = parse_model_list(body);
        assert_eq!(
            models,
            vec![
                ModelInfo {
                    id: "gpt-4o".to_string()
                },
                ModelInfo {
                    id: "llama-3".to_string()
                }
            ]
        );
    }

    #[test]
    fn parse_model_list_handles_malformed_body() {
        let models = parse_model_list("not json");
        assert!(models.is_empty());
    }

    #[test]
    fn connectivity_disconnected_when_unreachable() {
        let mut profile = test_profile("p1");
        profile.base_url = "http://127.0.0.1:1/v1".to_string();
        let provider = OpenAiCompatibleProvider::new(profile);
        let result = provider.check_connectivity();
        assert!(matches!(result, ProviderConnectivity::Disconnected { .. }));
    }

    #[test]
    fn a_length_finish_reason_marks_the_reply_cut_off() {
        let mut state = ChatStreamState::default();
        let first = parse_chunk(
            r#"{"choices":[{"delta":{"content":"partial"},"finish_reason":null}]}"#,
            &mut state,
        )
        .unwrap();
        assert!(!first.cut_off);
        let last = parse_chunk(
            r#"{"choices":[{"delta":{},"finish_reason":"length"}]}"#,
            &mut state,
        )
        .unwrap();
        assert!(last.cut_off, "finish_reason length is a cut-off (K-036)");
        assert!(state.finalize().cut_off);
    }

    #[test]
    fn parse_chat_chunk_accumulates_content_and_finish_reason() {
        // A real OpenAI streaming chunk nests delta/finish_reason inside choices[0].
        let mut state = ChatStreamState::default();
        parse_chunk(
            r#"{"choices":[{"delta":{"content":"Hello"},"finish_reason":null}]}"#,
            &mut state,
        )
        .expect("chunk should parse");
        assert_eq!(state.content, "Hello");

        parse_chunk(
            r#"{"choices":[{"delta":{"content":" world"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1,"total_tokens":2}}"#,
            &mut state,
        )
        .expect("chunk should parse");
        assert_eq!(state.content, "Hello world");
        assert!(
            state.ended,
            "the stop finish_reason should mark the stream ended"
        );
        assert!(
            state.usage.is_some(),
            "usage should be captured from the final chunk"
        );
    }

    #[test]
    fn parse_chunk_assembles_parallel_tool_calls_from_partial_json() {
        // Two calls interleaved by `index`, with the argument JSON split mid-token.
        let mut state = ChatStreamState::default();
        for payload in [
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_a","type":"function","function":{"name":"read_file","arguments":""}}]}}]}"#,
            r#"{"choices":[{"delta":{"tool_calls":[{"index":1,"id":"call_b","type":"function","function":{"name":"list_dir","arguments":"{\"pa"}}]}}]}"#,
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"{\"path\": \"src/"}}]}}]}"#,
            r#"{"choices":[{"delta":{"tool_calls":[{"index":1,"function":{"arguments":"th\":\".\"}"}}]}}]}"#,
        ] {
            parse_chunk(payload, &mut state).expect("chunk should parse");
        }
        // Mid-stream, call 0's arguments are incomplete and kept as raw text.
        let snapshot = parse_chunk(
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"lib.rs\"}"}}]}}]}"#,
            &mut state,
        )
        .expect("chunk should parse");
        assert_eq!(snapshot.tool_calls.len(), 2);
        parse_chunk(
            r#"{"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#,
            &mut state,
        )
        .expect("chunk should parse");
        assert!(state.ended, "tool_calls finish_reason ends the turn");

        let calls = state.finalize().tool_calls;
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].id, "call_a");
        assert_eq!(calls[0].function_name, "read_file");
        assert_eq!(
            calls[0].arguments,
            serde_json::json!({"path": "src/lib.rs"})
        );
        assert_eq!(calls[1].id, "call_b");
        assert_eq!(calls[1].function_name, "list_dir");
        assert_eq!(calls[1].arguments, serde_json::json!({"path": "."}));
    }

    #[test]
    fn parse_chunk_keeps_incomplete_tool_arguments_as_raw_text() {
        let mut state = ChatStreamState::default();
        let snapshot = parse_chunk(
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"f","arguments":"{\"a\":"}}]}}]}"#,
            &mut state,
        )
        .expect("chunk should parse");
        assert_eq!(
            snapshot.tool_calls[0].arguments,
            serde_json::Value::String("{\"a\":".to_string())
        );
    }

    #[test]
    fn tool_call_without_index_or_arguments_is_assembled() {
        // Some servers omit `index` and send each call whole; empty arguments
        // normalize to an empty object.
        let mut state = ChatStreamState::default();
        for payload in [
            r#"{"choices":[{"delta":{"tool_calls":[{"id":"x","function":{"name":"now","arguments":""}}]}}]}"#,
            r#"{"choices":[{"delta":{"tool_calls":[{"id":"y","function":{"name":"echo","arguments":"{\"t\":1}"}}]}}]}"#,
        ] {
            parse_chunk(payload, &mut state).expect("chunk should parse");
        }
        let calls = state.finalize().tool_calls;
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].function_name, "now");
        assert_eq!(calls[0].arguments, serde_json::json!({}));
        assert_eq!(calls[1].function_name, "echo");
        assert_eq!(calls[1].arguments, serde_json::json!({"t": 1}));
    }

    #[test]
    fn retry_delay_honors_retry_after_header() {
        let delay = retry_delay(Some(5), 1);
        assert!(delay >= Duration::from_secs(5), "never earlier than asked");
        assert!(delay < Duration::from_millis(5250), "jitter stays small");
    }

    #[test]
    fn retry_delay_grows_exponentially_without_jitter_dominating() {
        // The second attempt's backoff (200ms base) must be larger than the first
        // (100ms base) even after jitter, so retries keep backing off.
        let first = retry_delay(None, 1);
        let second = retry_delay(None, 2);
        assert!(second > first);
        // Jitter is bounded to a quarter of the base backoff, so the first
        // attempt stays well under half a second.
        assert!(first < Duration::from_millis(350));
        assert!(second < Duration::from_millis(700));
    }

    #[test]
    fn retry_delay_never_exceeds_backoff_plus_bound_jitter() {
        let attempt = retry_delay(None, 4);
        // Base backoff for attempt 4 is 800ms; jitter is bounded to a quarter of
        // that (200ms), so the delay must stay within 1000ms.
        assert!(attempt <= Duration::from_millis(1000));
    }

    #[test]
    fn sleep_or_cancel_wakes_early_when_cancelled() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cancel = CancellationHandle::new();
        let canceller = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            canceller.cancel();
        });
        let start = std::time::Instant::now();
        let cancelled = runtime.block_on(sleep_or_cancel(Duration::from_secs(30), Some(&cancel)));
        assert!(cancelled);
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn sleep_or_cancel_runs_full_delay_when_not_cancelled() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cancel = CancellationHandle::new();
        let cancelled =
            runtime.block_on(sleep_or_cancel(Duration::from_millis(120), Some(&cancel)));
        assert!(!cancelled);
    }

    // The retry-recovery path is exercised end-to-end by the integration test
    // `fail_then_succeed_retries_and_completes` in tests/provider_contract.rs,
    // which runs the real provider against the standalone mock binary. Keeping
    // it out of the unit module avoids pulling the mock-binary helpers (which
    // live in a separate crate) into the library build.
}
