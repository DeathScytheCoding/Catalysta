//! UI-agnostic command contract.
//!
//! Commands are the only thing the frontend (via the Tauri adapter) can ask the
//! core to do. They are plain, serializable data: the adapter converts Tauri
//! command arguments into these types, and the core contains no logic that
//! depends on Tauri. See `docs/MASTER-SPEC.md` §3.2 (ARCH-1–5).
//!
//! Convention: JSON field names use `camelCase` (see `docs/DECISIONS.md`, D-003)
//! so the wire format matches the frontend.

use serde::{Deserialize, Serialize};

/// A command the frontend can invoke through the Tauri adapter.
///
/// The sprint exposes a single demonstrator command. The enum form allows new
/// variants to be added without breaking serialization of existing ones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Command {
    /// Record an arbitrary piece of text as a domain event in the event log.
    Record { text: String },
}

impl Command {
    /// The Tauri IPC handler name for this command.
    pub const HANDLER_NAME: &'static str = "core:record";

    /// Extract the text payload of a `Record` command.
    pub fn text(&self) -> Option<&str> {
        match self {
            Command::Record { text } => Some(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Command;

    #[test]
    fn record_serializes_to_camel_case() {
        let command = Command::Record {
            text: "hello".to_string(),
        };
        // Field names must be camelCase on the wire so the frontend can bind them.
        let json = serde_json::to_string(&command).unwrap();
        assert_eq!(json, r#"{"record":{"text":"hello"}}"#);
    }

    #[test]
    fn record_round_trips() {
        let command = Command::Record {
            text: "hello".to_string(),
        };
        let json = serde_json::to_string(&command).unwrap();
        let decoded: Command = serde_json::from_str(&json).unwrap();
        assert_eq!(command, decoded);
    }

    #[test]
    fn text_accessor_returns_payload() {
        let command = Command::Record {
            text: "data".to_string(),
        };
        assert_eq!(command.text(), Some("data"));
    }
}
