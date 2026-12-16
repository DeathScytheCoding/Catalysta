//! Application and provider settings models.
//!
//! These are the typed representations of what the user configures. They are
//! plain data: serializable, testable, and independent of any storage backend.
//!
//! * [`AppSettings`] — application-level settings (currently: which provider is
//!   selected).
//! * [`ProviderProfile`] — everything needed to connect to an OpenAI-compatible
//!   model endpoint.
//! * [`ApiStyle`] — the wire contract a provider speaks (only `OpenAiCompatible`
//!   for this sprint).
//! * [`CapabilitySource`] — records whether a capability value was discovered from
//!   the endpoint or supplied explicitly by the user.

use serde::{Deserialize, Serialize};

/// The API contract a provider implements.
///
/// Only one style exists for this sprint (OpenAI-compatible, which LM Studio
/// follows), but the type is an enum so new styles can be added without churn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiStyle {
    /// OpenAI-compatible chat completions endpoint.
    #[default]
    OpenAiCompatible,
}

/// Whether a capability value was discovered from the endpoint or supplied by the
/// user. Recorded so unknown values are not silently treated as known facts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilitySource {
    /// Discovered from the endpoint (for example a `/v1/models` list or a
    /// capability probe).
    Discovered,
    /// Supplied explicitly by the user in the settings UI.
    #[default]
    UserConfigured,
}

/// Model capability information for a provider profile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityFlags {
    /// The endpoint exposes a model list endpoint (for example `/v1/models`).
    pub has_model_list: bool,
    /// The endpoint exposes reliable context-window metadata.
    pub has_context_window: bool,
    /// The endpoint exposes token/usage statistics in responses.
    pub has_usage: bool,
    /// The endpoint exposes tool/function calling.
    pub has_tool_call: bool,
    /// Whether the model can think: `None` until known (D-036). Set by the user,
    /// or detected from a reply that carried reasoning text.
    #[serde(default)]
    pub can_think: Option<bool>,
    /// Where `can_think` came from.
    #[serde(default)]
    pub can_think_source: CapabilitySource,
    /// When `can_think` was detected (ms since the Unix epoch), if it was.
    #[serde(default)]
    pub can_think_detected_at: Option<i64>,
    /// Whether the model honors reasoning levels (`reasoning_effort`). Cannot be
    /// detected, since servers accept the field even when the model ignores it,
    /// so only the user sets it (D-036). Default off.
    #[serde(default)]
    pub has_reasoning_levels: bool,
}

impl CapabilityFlags {
    /// Record that a reply carried reasoning text. Fills `can_think` only while
    /// it is unknown, so the user's own setting always wins. Returns whether
    /// anything changed (the profile then needs saving).
    pub fn observe_reasoning(&mut self, now_ms: i64) -> bool {
        if self.can_think.is_some() {
            return false;
        }
        self.can_think = Some(true);
        self.can_think_source = CapabilitySource::Discovered;
        self.can_think_detected_at = Some(now_ms);
        true
    }
}

/// A single model configuration within a [`ProviderProfile`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "ModelConfigWire")]
pub struct ModelConfig {
    /// The model identifier (for example `gpt-4o` or `lmstudio-ai/llama-3`).
    pub model_id: String,
    /// The context window in tokens, if known. `None` means unknown.
    pub context_window: Option<u32>,
    /// Where the context-window value came from.
    pub context_window_source: CapabilitySource,
    /// The maximum number of output tokens, if constrained. `None` means
    /// unconstrained / unknown.
    pub max_output_tokens: Option<u32>,
    /// The request timeout in milliseconds. For a streamed chat, the longest
    /// gap between parts of the reply once it has started.
    pub request_timeout_ms: u32,
    /// For a streamed chat, the longest wait in milliseconds for the reply to
    /// start, which covers the server reading the prompt. Default 5 minutes;
    /// 0 means no limit (D-038).
    #[serde(default = "default_response_start_timeout_ms")]
    pub response_start_timeout_ms: u32,
    /// Whether the model should think (the chat page's lightbulb, D-035). Off
    /// asks the server to skip thinking and reserves nothing for reasoning.
    pub thinking_enabled: bool,
    /// How much the model may reason when thinking is on; sets the reasoning
    /// allowance in the reply reserve and the `reasoning_effort` sent
    /// (`PR-12`, D-034).
    pub reasoning_level: crate::context::budget::ReasoningLevel,
    /// Percent added to token estimates until the server first reports usage,
    /// covering the difference between the app's tokenizer and the server's
    /// (D-030, D-031). Default 25.
    #[serde(default = "default_uncalibrated_margin_percent")]
    pub uncalibrated_margin_percent: u32,
    /// The context safety margin `M` in percent (`CX-6`): the input budget is
    /// `(W − R) × (1 − M)`, and a request over it is refused (and, once
    /// compaction exists, triggers it). Default 10 (D-032).
    #[serde(default = "default_safety_margin_percent")]
    pub safety_margin_percent: u32,
    /// A fixed thinking budget in tokens, used instead of the level's
    /// window-scaled share when thinking is on (D-058, D-059). `None` in the
    /// app; EXP-1 sets it so every arm thinks alike whatever its window.
    #[serde(default)]
    pub thinking_budget_tokens: Option<u32>,
}

/// The stored form of [`ModelConfig`], which also reads older profiles.
///
/// Before D-035, "off" was a reasoning level. A profile saved that way loads
/// with thinking off and the level at medium.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelConfigWire {
    model_id: String,
    context_window: Option<u32>,
    context_window_source: CapabilitySource,
    max_output_tokens: Option<u32>,
    request_timeout_ms: u32,
    #[serde(default = "default_response_start_timeout_ms")]
    response_start_timeout_ms: u32,
    #[serde(default)]
    thinking_enabled: Option<bool>,
    #[serde(default)]
    reasoning_level: StoredReasoningLevel,
    #[serde(default = "default_uncalibrated_margin_percent")]
    uncalibrated_margin_percent: u32,
    #[serde(default = "default_safety_margin_percent")]
    safety_margin_percent: u32,
    #[serde(default)]
    thinking_budget_tokens: Option<u32>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredReasoningLevel {
    Off,
    Low,
    #[default]
    Medium,
    High,
}

impl From<ModelConfigWire> for ModelConfig {
    fn from(wire: ModelConfigWire) -> Self {
        use crate::context::budget::ReasoningLevel;
        let (level, legacy_off) = match wire.reasoning_level {
            StoredReasoningLevel::Off => (ReasoningLevel::Medium, true),
            StoredReasoningLevel::Low => (ReasoningLevel::Low, false),
            StoredReasoningLevel::Medium => (ReasoningLevel::Medium, false),
            StoredReasoningLevel::High => (ReasoningLevel::High, false),
        };
        Self {
            model_id: wire.model_id,
            context_window: wire.context_window,
            context_window_source: wire.context_window_source,
            max_output_tokens: wire.max_output_tokens,
            request_timeout_ms: wire.request_timeout_ms,
            response_start_timeout_ms: wire.response_start_timeout_ms,
            thinking_enabled: wire.thinking_enabled.unwrap_or(!legacy_off),
            reasoning_level: level,
            uncalibrated_margin_percent: wire.uncalibrated_margin_percent,
            safety_margin_percent: wire.safety_margin_percent,
            thinking_budget_tokens: wire.thinking_budget_tokens,
        }
    }
}

/// The default wait for a streamed reply to start (D-038).
pub const DEFAULT_RESPONSE_START_TIMEOUT_MS: u32 = 300_000;

fn default_response_start_timeout_ms() -> u32 {
    DEFAULT_RESPONSE_START_TIMEOUT_MS
}

fn default_safety_margin_percent() -> u32 {
    crate::context::budget::DEFAULT_SAFETY_MARGIN_PERCENT
}

fn default_uncalibrated_margin_percent() -> u32 {
    crate::context::calibration::DEFAULT_UNCALIBRATED_MARGIN_PERCENT
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            model_id: String::new(),
            context_window: None,
            context_window_source: CapabilitySource::UserConfigured,
            max_output_tokens: None,
            request_timeout_ms: 30_000,
            response_start_timeout_ms: DEFAULT_RESPONSE_START_TIMEOUT_MS,
            thinking_enabled: true,
            reasoning_level: Default::default(),
            uncalibrated_margin_percent: default_uncalibrated_margin_percent(),
            safety_margin_percent: default_safety_margin_percent(),
            thinking_budget_tokens: None,
        }
    }
}

/// A persisted provider profile: everything needed to connect to an
/// OpenAI-compatible endpoint.
///
/// A profile stores a credential *reference*, never the API key itself. The
/// reference is opaque to the core; credential storage is deferred (see
/// `docs/DECISIONS.md`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderProfile {
    /// Stable identifier for this profile (for example a UUID or a user-facing
    /// name). Unique within the set of profiles.
    pub id: String,
    /// Human-readable name for the profile.
    pub name: String,
    /// The API contract this provider speaks.
    pub api_style: ApiStyle,
    /// The base URL of the endpoint (for example `http://localhost:1234`).
    pub base_url: String,
    /// A reference to the stored credential, never the key itself. Empty when the
    /// endpoint requires no authentication.
    pub credential_reference: String,
    /// The model this profile talks to by default.
    pub model: ModelConfig,
    /// The capabilities learned about this endpoint.
    pub capabilities: CapabilityFlags,
}

impl ProviderProfile {
    /// Build an empty profile with the given id, useful for a new profile being
    /// created in the UI.
    pub fn with_id(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ..Default::default()
        }
    }

    /// The effective request timeout in milliseconds.
    pub fn request_timeout_ms(&self) -> u32 {
        self.model.request_timeout_ms
    }

    /// Validate that the profile has enough information to attempt a connection.
    ///
    /// Returns an error string describing the first problem, or `Ok(())` when
    /// the profile is connectable. This is a light check; the endpoint itself
    /// confirms connectivity.
    pub fn validate_connectable(&self) -> Result<(), String> {
        if self.base_url.trim().is_empty() {
            return Err("base URL is required".to_string());
        }
        if self.model.model_id.trim().is_empty() {
            return Err("model id is required".to_string());
        }
        Ok(())
    }
}

/// Application-level settings.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// The id of the provider profile selected by default. Empty means none is
    /// selected.
    pub selected_provider_id: String,
}

impl AppSettings {
    /// The selected provider id, if any.
    pub fn selected_provider(&self) -> Option<&str> {
        let id = self.selected_provider_id.trim();
        if id.is_empty() {
            None
        } else {
            Some(id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasoning_is_detected_only_while_unknown() {
        let mut caps = CapabilityFlags::default();
        assert_eq!(caps.can_think, None);
        assert!(!caps.has_reasoning_levels);
        assert!(caps.observe_reasoning(42));
        assert_eq!(caps.can_think, Some(true));
        assert_eq!(caps.can_think_source, CapabilitySource::Discovered);
        assert_eq!(caps.can_think_detected_at, Some(42));
        assert!(!caps.observe_reasoning(43), "already known");

        let mut user_said_no = CapabilityFlags {
            can_think: Some(false),
            ..Default::default()
        };
        assert!(
            !user_said_no.observe_reasoning(44),
            "the user's choice wins"
        );
        assert_eq!(user_said_no.can_think, Some(false));
    }

    #[test]
    fn capabilities_saved_before_the_fields_read_as_unknown() {
        let json =
            r#"{"hasModelList":true,"hasContextWindow":false,"hasUsage":true,"hasToolCall":false}"#;
        let caps: CapabilityFlags = serde_json::from_str(json).unwrap();
        assert_eq!(caps.can_think, None);
        assert!(!caps.has_reasoning_levels);
    }

    #[test]
    fn a_legacy_off_reasoning_level_loads_as_thinking_off() {
        let json = r#"{"modelId":"m","contextWindow":8192,"contextWindowSource":"user_configured","maxOutputTokens":null,"requestTimeoutMs":30000,"reasoningLevel":"off"}"#;
        let model: ModelConfig = serde_json::from_str(json).unwrap();
        assert!(!model.thinking_enabled);
        assert_eq!(
            model.reasoning_level,
            crate::context::budget::ReasoningLevel::Medium
        );
        let high = json.replace("\"off\"", "\"high\"");
        let model: ModelConfig = serde_json::from_str(&high).unwrap();
        assert!(model.thinking_enabled);
        // A round trip keeps both settings.
        let mut off = model.clone();
        off.thinking_enabled = false;
        let again: ModelConfig =
            serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
        assert_eq!(again, off);
    }

    #[test]
    fn profiles_saved_before_the_setting_default_to_25_percent() {
        let json = r#"{"modelId":"m","contextWindow":8192,"contextWindowSource":"user_configured","maxOutputTokens":null,"requestTimeoutMs":30000}"#;
        let model: ModelConfig = serde_json::from_str(json).unwrap();
        assert_eq!(model.uncalibrated_margin_percent, 25);
        assert_eq!(model.safety_margin_percent, 10);
        assert!(model.thinking_enabled);
        assert_eq!(ModelConfig::default().uncalibrated_margin_percent, 25);
        assert_eq!(ModelConfig::default().safety_margin_percent, 10);
    }

    #[test]
    fn api_style_serializes_to_snake_case() {
        let json = serde_json::to_string(&ApiStyle::OpenAiCompatible).unwrap();
        assert_eq!(json, "\"open_ai_compatible\"");
    }

    #[test]
    fn default_profile_is_empty() {
        let profile = ProviderProfile::default();
        assert!(profile.base_url.is_empty());
        assert!(profile.model.model_id.is_empty());
        assert_eq!(profile.credential_reference, "");
    }

    #[test]
    fn validate_requires_base_url_and_model() {
        let mut profile = ProviderProfile::with_id("1");
        assert!(profile.validate_connectable().is_err());
        profile.base_url = "http://localhost:1234".to_string();
        assert!(profile.validate_connectable().is_err());
        profile.model.model_id = "gpt-4o".to_string();
        assert!(profile.validate_connectable().is_ok());
    }

    #[test]
    fn app_settings_selected_provider_handles_empty() {
        let mut settings = AppSettings::default();
        assert!(settings.selected_provider().is_none());
        settings.selected_provider_id = "p1".to_string();
        assert_eq!(settings.selected_provider(), Some("p1"));
    }

    #[test]
    fn profile_round_trips_through_json() {
        let profile = ProviderProfile::with_id("p1");
        let json = serde_json::to_string(&profile).unwrap();
        let decoded: ProviderProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(profile, decoded);
    }
}
