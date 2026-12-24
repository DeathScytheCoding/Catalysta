//! Provider abstraction.
//!
//! The core depends only on the [`Provider`] trait, never on a specific
//! implementation (OpenAI-compatible, LM Studio, mock, ...). This keeps
//! application logic decoupled from any provider's wire protocol. See
//! `docs/SPEC.md` §4.3 (PR-1) and the architectural constraints in
//! `docs/scrum/sprints/sprint-02.md`.
//!
//! The trait models what the application needs: connectivity checking, model
//! discovery, capability probing, and streaming chat. It is deliberately not
//! over-generalized; future providers are added by implementing this trait.
//!
//! Streaming chat is object-safe on the pinned toolchain: the streaming loop
//! runs on the provider side inside [`tokio::Runtime::block_on`]
//! ([`tokio::runtime::Runtime::block_on`](tokio::runtime::Runtime::block_on)),
//! never in the frontend or Tauri adapter. The [`Provider::chat`] method
//! consumes the stream, normalizes it, and reports progress through a callback
//! so the Tauri adapter can emit live events while the stream is still running.
use crate::conversation::{Message, NormalizedResponse};
use crate::provider::capabilities::ModelCapabilities;
use crate::provider::errors::ProviderError;
use crate::provider::openai::{ModelInfo, ProviderConnectivity};
use crate::request_queue::CancellationHandle;

/// A model provider abstraction.
///
/// Implementations translate provider-specific wire formats into normalized
/// internal types. The core depends on this trait, not on any concrete
/// implementation.
pub trait Provider: Send + Sync + std::fmt::Debug {
    /// A short, stable identifier for this provider (for example `openai`).
    fn id(&self) -> &str;

    /// A human-readable display name.
    fn display_name(&self) -> &str;

    /// Check that the endpoint is reachable and returns a useful, normalized
    /// connectivity result.
    fn check_connectivity(&self) -> ProviderConnectivity;

    /// Discover the models available at the endpoint, if the endpoint exposes
    /// such an endpoint. Returns an empty list when discovery is not supported.
    fn discover_models(&self) -> Vec<ModelInfo>;

    /// Probe what capabilities the endpoint exposes.
    ///
    /// Capabilities that the endpoint does not expose reliably are left as
    /// user-configured/unknown rather than assumed.
    fn probe_capabilities(&self) -> ModelCapabilities;

    /// Stream a chat completion from the endpoint.
    ///
    /// This is the streaming chat entry point added in Sprint 3 (fixing the
    /// K-012 trait gap). It sends `messages` to the endpoint, yields normalized
    /// [`NormalizedResponse`]s through `on_event` as the stream progresses, and
    /// returns the final [`NormalizedResponse`] once the stream closes.
    ///
    /// The streaming loop runs on the provider side inside
    /// [`tokio::Runtime::block_on`](tokio::runtime::Runtime::block_on) so the trait
    /// stays object-safe. The callback lets the caller (the Tauri adapter) emit
    /// live tokens to the frontend while the stream is still running.
    ///
    /// Cancellation is cooperative: pass a [`CancellationHandle`] and the provider
    /// polls it with sub-second responsiveness. Cancelling stops the stream and
    /// returns [`ProviderError::Connection`] with the reason `cancelled`. Cancelling
    /// does not corrupt the request queue; the caller owns that lifecycle.
    ///
    /// Non-2xx responses surface as [`ProviderError`] (authentication, rate limit,
    /// server, or a generic `Other` variant carrying the status code). Transient
    /// failures are retried with exponential backoff honoring `Retry-After`;
    /// non-recoverable errors (for example 401) are not retried.
    fn chat(
        &self,
        messages: Vec<Message>,
        cancel: Option<CancellationHandle>,
        on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError>;

    /// Stream a chat completion with request options (Sprint 4).
    ///
    /// Providers that cannot honor an option ignore it. The default ignores all
    /// of them and calls [`Provider::chat`].
    fn chat_with_options(
        &self,
        messages: Vec<Message>,
        options: &ChatOptions,
        cancel: Option<CancellationHandle>,
        on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        let _ = options;
        self.chat(messages, cancel, on_event)
    }

    /// Whether the endpoint rejected the request for streamed usage, so the
    /// caller should stop asking (`PR-10`).
    fn usage_option_rejected(&self) -> bool {
        false
    }

    /// Whether the endpoint rejected the `reasoning_effort` parameter, so the
    /// caller should stop sending it (`PR-12`).
    fn reasoning_option_rejected(&self) -> bool {
        false
    }

    /// Whether the endpoint rejected the thinking switch
    /// (`chat_template_kwargs`), so the caller should stop sending it (D-035).
    fn thinking_option_rejected(&self) -> bool {
        false
    }

    /// Whether the endpoint rejected the `seed` parameter, so later requests
    /// go without it (K-024).
    fn seed_option_rejected(&self) -> bool {
        false
    }

    /// Whether the endpoint rejected `reasoning_budget_tokens`, so later
    /// requests go without it.
    fn reasoning_budget_rejected(&self) -> bool {
        false
    }
}

/// Options for one chat request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatOptions {
    /// The most tokens the reply may use (the reserve `R`, `CX-6`).
    pub max_tokens: Option<u32>,
    /// Ask the server to report usage on the stream
    /// (`stream_options.include_usage`, `PR-10`).
    pub include_usage: bool,
    /// The reasoning effort to request (`reasoning_effort`, `PR-12`), or
    /// `None` to leave it to the server.
    pub reasoning_effort: Option<String>,
    /// Ask the model not to think
    /// (`chat_template_kwargs: {"enable_thinking": false}`, D-035).
    pub disable_thinking: bool,
    /// Tool definitions offered to the model (the OpenAI `tools` array,
    /// `TL-1`). Empty means no tools are offered.
    pub tools: Vec<serde_json::Value>,
    /// A sampling seed (`seed`), so repeats of an EXP-1 block sample alike
    /// where the server honors it (K-024). `None` leaves it to the server.
    pub seed: Option<u64>,
    /// The most tokens the model may think (`reasoning_budget_tokens`), so
    /// thinking cannot use up the reply's share of `max_tokens` (D-058).
    /// `None` leaves it to the server.
    pub reasoning_budget: Option<u32>,
}

/// A provider that can be constructed from a provider profile.
///
/// This is a convenience super-trait so the Tauri adapter can build a concrete
/// provider from a persisted [`crate::settings::ProviderProfile`].
pub trait ProviderFromProfile: Provider {
    /// Build a provider from a profile. Returns a [`ProviderError::Configuration`]
    /// when the profile is not connectable.
    fn from_profile(
        profile: &crate::settings::ProviderProfile,
    ) -> Result<Box<dyn Provider>, ProviderError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::capabilities::Capability;
    use crate::settings::ProviderProfile;

    /// A trivial test provider implementing the trait directly.
    #[derive(Debug)]
    struct StubProvider {
        id: String,
    }

    impl Provider for StubProvider {
        fn id(&self) -> &str {
            &self.id
        }
        fn display_name(&self) -> &str {
            "Stub"
        }
        fn check_connectivity(&self) -> ProviderConnectivity {
            ProviderConnectivity::Connected {
                message: "ok".to_string(),
            }
        }
        fn discover_models(&self) -> Vec<ModelInfo> {
            vec![ModelInfo {
                id: "stub-model".to_string(),
            }]
        }
        fn probe_capabilities(&self) -> ModelCapabilities {
            ModelCapabilities {
                has_tool_call: Capability::discovered(true),
                ..Default::default()
            }
        }
        fn chat(
            &self,
            _messages: Vec<crate::conversation::Message>,
            _cancel: Option<crate::request_queue::CancellationHandle>,
            _on_event: &mut dyn FnMut(
                crate::conversation::NormalizedResponse,
            ) -> Result<(), ProviderError>,
        ) -> Result<crate::conversation::NormalizedResponse, ProviderError> {
            Err(ProviderError::Server(
                "stub provider does not stream".to_string(),
            ))
        }
    }

    #[test]
    fn stub_provider_reports_identity_and_models() {
        let provider: Box<dyn Provider> = Box::new(StubProvider {
            id: "stub".to_string(),
        });
        assert_eq!(provider.id(), "stub");
        assert_eq!(provider.discover_models().len(), 1);
        assert!(provider.probe_capabilities().has_tool_call.enabled);
    }

    #[test]
    fn profile_from_stub_builds_provider() {
        let mut profile = ProviderProfile::with_id("p1");
        profile.base_url = "http://localhost:1234".to_string();
        profile.model.model_id = "gpt-4o".to_string();
        // The concrete OpenAI provider can be built from a profile.
        let provider =
            crate::provider::openai::OpenAiCompatibleProvider::from_profile(&profile).unwrap();
        assert_eq!(provider.id(), "p1");
    }
}
