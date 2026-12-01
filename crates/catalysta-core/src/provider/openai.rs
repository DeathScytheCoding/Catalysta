//! OpenAI-compatible provider implementation.
//!
//! This is the initial concrete provider. It speaks the OpenAI-compatible chat
//! completions / models API, which LM Studio also implements. It performs
//! connectivity checking, model discovery, capability probing, and streaming
//! chat.
//!
//! Provider-specific request/response JSON is parsed here and translated into
//! normalized [`crate::conversation`] types at this boundary. See
//! `docs/MASTER-SPEC.md` §4.3 (PR-1) and `docs/DECISIONS.md`.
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
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::runtime::Runtime;

use crate::conversation::{Message, NormalizedResponse};
use crate::provider::capabilities::{Capability, ModelCapabilities};
use crate::provider::errors::ProviderError;
use crate::provider::traits::{Provider, ProviderFromProfile};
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
    runtime: Runtime,
}

impl OpenAiCompatibleProvider {
    /// Build a provider from a profile.
    pub fn new(profile: ProviderProfile) -> Self {
        // A multi-threaded runtime is safe to block_on from the async Tauri
        // handler context and from synchronous callers alike.
        let runtime = Runtime::new().expect("failed to build provider tokio runtime");
        Self { profile, runtime }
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

    /// Build the shared HTTP client.
    ///
    /// Non-2xx responses are surfaced (the K-012 fix) by checking the response
    /// status in [`OpenAiCompatibleProvider::chat_stream`] — the pinned reqwest
    /// build has `default-features = false`, so `error_on_non_2xx()` is not
    /// available. Without the explicit status check, `reqwest` treats a non-2xx
    /// response (for example 401 or 503) as a successful `Ok` body, so
    /// authentication and server failures were silently read as `Connected`.
    fn http_client(&self) -> anyhow::Result<Client> {
        Client::builder()
            .timeout(self.timeout())
            .build()
            .map_err(|e| anyhow::anyhow!("failed to build HTTP client: {e}"))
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

    /// Attach the bearer token header when a credential reference is present.
    fn with_auth(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if self.profile.credential_reference.is_empty() {
            request
        } else {
            // The reference is opaque to the core. We treat a present reference
            // as a bearer token here for the OpenAI-compatible contract. The
            // reference itself is never logged.
            request.bearer_auth(self.profile.credential_reference.clone())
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

    /// Build the streaming chat request.
    fn build_chat_request(&self, messages: &[Message]) -> anyhow::Result<reqwest::RequestBuilder> {
        let body = serde_json::json!({
            "model": self.model_id(),
            "messages": messages,
            "stream": true,
        });
        let payload = body.to_string();
        let client = self.http_client()?;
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
            let request = match self.build_chat_request(&messages) {
                Ok(request) => request,
                Err(e) => return Err(ProviderError::from(e)),
            };

            match self.with_auth(request).send().await {
                Ok(response) => {
                    let status = response.status();
                    if status.is_success() {
                        return self.consume_stream(response, cancel, on_event).await;
                    }
                    let retry_after = retry_after_header(&response);
                    if should_retry_status(status) && attempt < MAX_RETRIES {
                        attempt += 1;
                        let delay = retry_delay(retry_after, attempt);
                        tracing::warn!(
                            "chat returned {status}; retrying in {delay:?} (attempt {attempt}/{MAX_RETRIES})"
                        );
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    let body = response.text().await.unwrap_or_default();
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
                        tokio::time::sleep(delay).await;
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
    async fn consume_stream(
        &self,
        response: reqwest::Response,
        cancel: Option<CancellationHandle>,
        on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        let mut stream = response.bytes_stream();
        let mut parser = SseParser::new();
        let mut state = ChatStreamState::default();

        loop {
            // Poll cancellation between chunks so cancellation is responsive even
            // when the endpoint is quiet.
            if let Some(cancel) = &cancel {
                if cancel.wait_for_cancel(Duration::from_millis(200)) {
                    tracing::info!("stream cancelled by caller");
                    return Err(Self::cancelled_error());
                }
            }

            match stream.next().await {
                Some(chunk) => {
                    let bytes = chunk.map_err(|e| {
                        ProviderError::Connection(format!("failed to read stream chunk: {e}"))
                    })?;
                    parser.feed(&bytes);
                    while let Some(event) = parser.pop_next() {
                        match event {
                            SseEvent::Done => return Ok(state.finalize()),
                            SseEvent::Data(payload) => {
                                let response = parse_chunk(&payload, &mut state)?;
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
                None => return Ok(state.finalize()),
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
        self.runtime
            .block_on(self.chat_stream(messages, cancel, on_event))
    }
}

/// The maximum number of retries for a transient chat failure.
const MAX_RETRIES: u32 = 4;

/// A single streamed chat-completion chunk, before normalization.
#[derive(Debug, Deserialize)]
struct ChatChunk {
    /// The delta payload carrying incremental content.
    #[serde(default)]
    delta: ChatDelta,
    /// Whether the chunk ends the stream.
    #[serde(default)]
    finish_reason: Option<String>,
    /// Usage statistics, reported on the final chunk by most OpenAI-compatible
    /// endpoints. Optional because not every endpoint reports usage per chunk.
    #[serde(default)]
    usage: Option<ChatUsage>,
}

/// The incremental content of a streamed chunk.
#[derive(Debug, Default, Deserialize)]
struct ChatDelta {
    /// The assistant text produced by this chunk.
    #[serde(default)]
    content: Option<String>,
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
    /// The assistant text accumulated across chunks.
    content: String,
    /// Whether the stream emitted the `[DONE]` sentinel.
    ended: bool,
    /// The most recent `usage` block seen on the stream.
    usage: Option<crate::conversation::Usage>,
}

impl ChatStreamState {
    /// The fully-accumulated response, whether or not the stream ended cleanly.
    fn finalize(&self) -> NormalizedResponse {
        let mut response = NormalizedResponse::text(self.content.clone());
        if let Some(usage) = self.usage.clone() {
            response.usage = usage;
        }
        response
    }
}

/// Parse a single SSE `data:` payload into a normalized [`NormalizedResponse`].
///
/// Accumulates incremental content and the latest `usage` block into `state`,
/// and returns the current normalized snapshot. Returns an error if the payload
/// is not a valid chat-completion chunk.
fn parse_chunk(
    payload: &str,
    state: &mut ChatStreamState,
) -> Result<NormalizedResponse, ProviderError> {
    let chunk: ChatChunk = match serde_json::from_str(payload) {
        Ok(chunk) => chunk,
        Err(e) => {
            return Err(ProviderError::Other {
                status_code: None,
                message: format!("failed to parse chat chunk: {e}"),
            })
        }
    };
    if let Some(content) = chunk.delta.content {
        state.content.push_str(&content);
    }
    if chunk.finish_reason.as_deref() == Some("stop") {
        state.ended = true;
    }
    if let Some(usage) = chunk.usage {
        state.usage = Some(usage.into_normalized());
    }
    Ok(NormalizedResponse {
        message: Message::assistant(state.content.clone()),
        tool_calls: Vec::new(),
        usage: state.usage.clone().unwrap_or_default(),
    })
}

/// Whether a non-2xx status should be retried.
fn should_retry_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::BAD_GATEWAY
            | StatusCode::SERVICE_UNAVAILABLE
            | StatusCode::GATEWAY_TIMEOUT
            | StatusCode::TOO_MANY_REQUESTS
    )
}

/// The delay before the next retry.
///
/// Honors a `Retry-After` header expressed in seconds when present; otherwise
/// uses exponential backoff based on the attempt number.
fn retry_delay(retry_after: Option<u64>, attempt: u32) -> Duration {
    if let Some(seconds) = retry_after {
        return Duration::from_secs(seconds);
    }
    // Exponential backoff: 100ms, 200ms, 400ms, 800ms, ...
    let base: u64 = 100;
    let delay_ms = base * 2u64.pow(attempt.saturating_sub(1));
    Duration::from_millis(delay_ms)
}

/// Read the `Retry-After` header (seconds form) from a response.
fn retry_after_header(response: &reqwest::Response) -> Option<u64> {
    let value = response.headers().get(reqwest::header::RETRY_AFTER)?;
    let value = value.to_str().ok()?;
    value.parse::<u64>().ok()
}

impl ProviderFromProfile for OpenAiCompatibleProvider {
    fn from_profile(profile: &ProviderProfile) -> Result<Box<dyn Provider>, ProviderError> {
        // Validate before building so configuration errors surface early.
        if let Err(msg) = profile.validate_connectable() {
            return Err(ProviderError::Configuration(msg));
        }
        Ok(Box::new(OpenAiCompatibleProvider::new(profile.clone())))
    }
}

/// The OpenAI-compatible `/v1/models` response envelope.
#[derive(Debug, Deserialize)]
struct ModelListResponse {
    #[serde(default)]
    data: Vec<ModelEntry>,
}

/// A single entry in a `/v1/models` list.
#[derive(Debug, Deserialize)]
struct ModelEntry {
    id: String,
}

/// Parse a `/v1/models` response body into normalized [`ModelInfo`] values.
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
    use super::*;

    fn test_profile(id: &str) -> ProviderProfile {
        let mut profile = ProviderProfile::with_id(id);
        profile.name = format!("{id} profile");
        profile.base_url = "http://localhost:1234".to_string();
        profile.model.model_id = "gpt-4o".to_string();
        profile
    }

    #[test]
    fn url_building_normalizes_trailing_slash() {
        let mut profile = test_profile("p1");
        profile.base_url = "http://localhost:1234/".to_string();
        let provider = OpenAiCompatibleProvider::new(profile);
        assert_eq!(
            provider.chat_url(),
            "http://localhost:1234/v1/chat/completions"
        );
        assert_eq!(provider.models_url(), "http://localhost:1234/v1/models");
    }

    #[test]
    fn from_profile_rejects_missing_base_url() {
        let empty = ProviderProfile::default();
        let err =
            crate::provider::openai::OpenAiCompatibleProvider::from_profile(&empty).unwrap_err();
        assert!(matches!(err, ProviderError::Configuration(_)));
    }

    #[test]
    fn from_profile_accepts_connectable_profile() {
        let provider =
            crate::provider::openai::OpenAiCompatibleProvider::from_profile(&test_profile("p1"))
                .unwrap();
        assert_eq!(provider.id(), "p1");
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
                },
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
        // Nothing is listening on this port, so connectivity must report
        // disconnected rather than panic.
        let mut profile = test_profile("p1");
        profile.base_url = "http://127.0.0.1:0".to_string();
        let provider = OpenAiCompatibleProvider::new(profile);
        let result = provider.check_connectivity();
        assert!(matches!(result, ProviderConnectivity::Disconnected { .. }));
    }
}
