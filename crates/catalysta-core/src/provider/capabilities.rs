//! Model capability information.
//!
//! Capability information records what a model can do and, critically, *where*
//! the information came from. The spec requires that unknown values are not
//! silently treated as known facts: a capability is either discovered from the
//! endpoint or supplied explicitly by the user.
//!
//! See `docs/MASTER-SPEC.md` §4.3 (PR-1) and `docs/DECISIONS.md`.

use serde::{Deserialize, Serialize};

/// Where a capability value came from. Records whether it was discovered from
/// the endpoint or supplied explicitly by the user.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilitySource {
    /// Discovered from the endpoint (for example a capability probe).
    Discovered,
    /// Supplied explicitly by the user in settings.
    #[default]
    UserConfigured,
}

/// A single named capability with a boolean state and its source.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capability {
    /// The capability state.
    pub enabled: bool,
    /// Where the value came from.
    pub source: CapabilitySource,
}

impl Capability {
    /// Build a capability with the given source.
    pub fn new(enabled: bool, source: CapabilitySource) -> Self {
        Self { enabled, source }
    }

    /// Convenience for a discovered capability.
    pub fn discovered(enabled: bool) -> Self {
        Self::new(enabled, CapabilitySource::Discovered)
    }

    /// Convenience for a user-configured capability.
    pub fn user_configured(enabled: bool) -> Self {
        Self::new(enabled, CapabilitySource::UserConfigured)
    }
}

/// The set of capabilities known about a model.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCapabilities {
    /// The endpoint exposes a model list endpoint.
    pub has_model_list: Capability,
    /// The endpoint exposes reliable context-window metadata.
    pub has_context_window: Capability,
    /// The endpoint exposes token/usage statistics in responses.
    pub has_usage: Capability,
    /// The endpoint exposes tool/function calling.
    pub has_tool_call: Capability,
}

impl ModelCapabilities {
    /// Build a capability set where every capability is unknown (`false`) and
    /// user-configured by default.
    pub fn unknown() -> Self {
        Self {
            has_model_list: Capability::user_configured(false),
            has_context_window: Capability::user_configured(false),
            has_usage: Capability::user_configured(false),
            has_tool_call: Capability::user_configured(false),
        }
    }

    /// Merge discovered capabilities over the current set. A discovered value
    /// overrides a user-configured one, but a user-configured value never
    /// overrides a discovered one (discovered is authoritative).
    pub fn merge_discovered(&mut self, discovered: &ModelCapabilities) {
        let set = |current: &mut Capability, next: Capability| {
            if next.source == CapabilitySource::Discovered {
                *current = next;
            }
        };
        set(&mut self.has_model_list, discovered.has_model_list.clone());
        set(
            &mut self.has_context_window,
            discovered.has_context_window.clone(),
        );
        set(&mut self.has_usage, discovered.has_usage.clone());
        set(&mut self.has_tool_call, discovered.has_tool_call.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_capabilities_are_false_and_user_configured() {
        let caps = ModelCapabilities::unknown();
        assert!(!caps.has_tool_call.enabled);
        assert_eq!(caps.has_tool_call.source, CapabilitySource::UserConfigured);
    }

    #[test]
    fn discovered_overrides_user_configured() {
        let mut caps = ModelCapabilities::unknown();
        let discovered = ModelCapabilities {
            has_tool_call: Capability::discovered(true),
            ..Default::default()
        };
        caps.merge_discovered(&discovered);
        assert!(caps.has_tool_call.enabled);
        assert_eq!(caps.has_tool_call.source, CapabilitySource::Discovered);
    }

    #[test]
    fn user_configured_does_not_override_discovered() {
        let mut caps = ModelCapabilities {
            has_usage: Capability::discovered(false),
            ..Default::default()
        };
        let user = ModelCapabilities {
            has_usage: Capability::user_configured(true),
            ..Default::default()
        };
        caps.merge_discovered(&user);
        // Discovered (false) wins over user (true).
        assert!(!caps.has_usage.enabled);
        assert_eq!(caps.has_usage.source, CapabilitySource::Discovered);
    }

    #[test]
    fn capabilities_round_trip_through_json() {
        let caps = ModelCapabilities {
            has_tool_call: Capability::discovered(true),
            ..Default::default()
        };
        let json = serde_json::to_string(&caps).unwrap();
        let decoded: ModelCapabilities = serde_json::from_str(&json).unwrap();
        assert_eq!(caps, decoded);
    }
}
