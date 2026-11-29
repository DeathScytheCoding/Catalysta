//! Sequence-numbered, append-only event envelope.
//!
//! Every state change in the core is represented as an [`Event`]. Events are
//! numbered (monotonic sequence), typed (a `kind` discriminator), and carry an
//! extensible JSON `payload` so later events can add domain fields without
//! schema churn. See `docs/MASTER-SPEC.md` §4.9 (DA-1/DA-3) and ARCH-3.
//!
//! Convention: JSON field names use `camelCase` (see `docs/DECISIONS.md`, D-003).

use serde::{Deserialize, Serialize};

/// A single ordered event in the append-only event stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    /// Monotonically increasing sequence number. `id` doubles as the ordering key.
    pub id: u64,
    /// Event kind / type discriminator (for example `record`).
    pub kind: String,
    /// Extensible JSON payload. Kept generic so later events avoid schema churn.
    pub payload: serde_json::Value,
    /// Unix timestamp in milliseconds.
    pub created_at: i64,
}

impl Event {
    /// Build an event with a fresh sequence number and the current timestamp.
    ///
    /// Callers normally let [`EventLog`](crate::event_log::EventLog) assign the
    /// sequence number; this constructor is useful for tests and for building
    /// events before appending.
    pub fn new(kind: impl Into<String>, payload: serde_json::Value) -> Self {
        Self {
            id: 0,
            kind: kind.into(),
            payload,
            created_at: Self::now_ms(),
        }
    }

    /// Current Unix time in milliseconds.
    pub fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::Event;

    #[test]
    fn event_serializes_to_camel_case() {
        let event = Event {
            id: 1,
            kind: "record".to_string(),
            payload: serde_json::json!({ "text": "hi" }),
            created_at: 42,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"id":1,"kind":"record","payload":{"text":"hi"},"createdAt":42}"#
        );
    }

    #[test]
    fn event_round_trips() {
        let event = Event {
            id: 7,
            kind: "record".to_string(),
            payload: serde_json::json!({ "text": "hi" }),
            created_at: 42,
        };
        let json = serde_json::to_string(&event).unwrap();
        let decoded: Event = serde_json::from_str(&json).unwrap();
        assert_eq!(event, decoded);
    }

    #[test]
    fn now_ms_is_positive() {
        assert!(Event::now_ms() > 0);
    }
}
