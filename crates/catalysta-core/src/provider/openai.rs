//! OpenAI-compatible provider implementation.
//!
//! This is the initial concrete provider. It speaks the OpenAI-compatible chat
//! completions / models API, which LM Studio also implements. The provider is
//! deliberately kept simple for this sprint: connectivity checking, model
//! discovery, and capability probing. Streaming chat is out of scope.
//!
//! Provider-specific request/response JSON is parsed here and translated into
//! normalized [`crate::conversation`] types at this boundary. See
//! `docs/MASTER-SPEC.md` §4.3 (PR-1) and `docs/DECISIONS.md`.
//!
//! The core is fully synchronous (the event store, logging, and settings are
//! all sync). To talk HTTP without introducing an async trait boundary — which
//! would be awkward for a `dyn Provider` on the pinned toolchain — each provider
//! drives [`reqwest`] through an internal multi-threaded tokio runtime. The
//! runtime is built once and reused.

use anyhow::Result;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::runtime::Runtime;

use crate::provider::capabilities::{Capability, ModelCapabilities};
use crate::provider::errors::ProviderError;
use crate::provider::traits::{Provider, ProviderFromProfile};
use crate::settings::ProviderProfile;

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
    ///
    /// Not yet wired to a chat call in this sprint; kept to document the
    /// endpoint contract for the next iteration.
    #[allow(dead_code)]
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
