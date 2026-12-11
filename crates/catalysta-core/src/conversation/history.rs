//! Persisting and restoring conversation turns through the event log.
//!
//! Both sides of a conversation are stored as events so that resume restores the
//! whole conversation, not only the assistant's half (K-015). User turns use the
//! [`USER_EVENT_KIND`] kind and completed assistant turns use
//! [`ASSISTANT_EVENT_KIND`]; both carry `role` and `content` in the payload.
//!
//! This is the minimal close-out fix. Moving the whole history into the core and
//! through the ledger is PB-011.

use super::models::{Message, Role};
use crate::event::Event;
use crate::persistence::EventStore;

/// Event kind for a persisted user turn.
pub const USER_EVENT_KIND: &str = "user";

/// Event kind for a persisted, completed assistant turn.
pub const ASSISTANT_EVENT_KIND: &str = "assistant";

/// Build the event that records a user message.
pub fn user_event(message: &Message) -> Event {
    Event::new(
        USER_EVENT_KIND,
        serde_json::json!({ "role": message.role, "content": message.content }),
    )
}

/// Append a user message to the store and return the stored event.
pub fn record_user_message(store: &dyn EventStore, message: &Message) -> anyhow::Result<Event> {
    store.append(&user_event(message))
}

/// Rebuild the conversation from persisted events, in sequence order.
///
/// Only user and assistant turns are restored; other event kinds are skipped, as
/// are payloads without a string `content`.
pub fn messages_from_events(events: &[Event]) -> Vec<Message> {
    events
        .iter()
        .filter_map(|event| {
            let role = match event.kind.as_str() {
                USER_EVENT_KIND => Role::User,
                ASSISTANT_EVENT_KIND => Role::Assistant,
                _ => return None,
            };
            let content = event.payload.get("content")?.as_str()?.to_string();
            Some(Message::new(role, content))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemStore(Mutex<Vec<Event>>);

    impl EventStore for MemStore {
        fn append(&self, event: &Event) -> anyhow::Result<Event> {
            let mut events = self.0.lock().unwrap();
            let mut stored = event.clone();
            stored.id = events.len() as u64 + 1;
            events.push(stored.clone());
            Ok(stored)
        }

        fn read_all(&self) -> anyhow::Result<Vec<Event>> {
            Ok(self.0.lock().unwrap().clone())
        }
    }

    fn record_assistant(store: &MemStore, content: &str) {
        store
            .append(&Event::new(
                ASSISTANT_EVENT_KIND,
                serde_json::json!({ "role": "assistant", "content": content }),
            ))
            .unwrap();
    }

    #[test]
    fn resume_restores_user_and_assistant_turns_in_order() {
        let store = MemStore::default();
        record_user_message(&store, &Message::user("first question")).unwrap();
        record_assistant(&store, "first answer");
        record_user_message(&store, &Message::user("second question")).unwrap();
        record_assistant(&store, "second answer");

        let restored = messages_from_events(&store.read_all().unwrap());

        assert_eq!(
            restored,
            vec![
                Message::user("first question"),
                Message::assistant("first answer"),
                Message::user("second question"),
                Message::assistant("second answer"),
            ]
        );
    }

    #[test]
    fn unrelated_events_and_malformed_payloads_are_skipped() {
        let store = MemStore::default();
        store
            .append(&Event::new("record", serde_json::json!({ "content": "x" })))
            .unwrap();
        store
            .append(&Event::new(
                USER_EVENT_KIND,
                serde_json::json!({ "role": "user" }),
            ))
            .unwrap();
        record_user_message(&store, &Message::user("kept")).unwrap();

        let restored = messages_from_events(&store.read_all().unwrap());

        assert_eq!(restored, vec![Message::user("kept")]);
    }
}
