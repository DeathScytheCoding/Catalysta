//! Sequence-numbered event log.
//!
//! [`EventLog`] owns the "next sequence number" bookkeeping and delegates
//! storage to a pluggable [`EventStore`]. This keeps the ordering logic
//! independent of any specific backend so it can be unit-tested with an
//! in-memory store.

use anyhow::Result;

use crate::event::Event;
use crate::persistence::EventStore;

/// Wraps an [`EventStore`] and assigns the next sequence number on append.
pub struct EventLog<S>
where
    S: EventStore,
{
    store: S,
    next_id: u64,
}

impl<S> EventLog<S>
where
    S: EventStore,
{
    /// Create a log backed by `store`, starting to number from `start_id`.
    pub fn new(store: S, start_id: u64) -> Self {
        Self {
            store,
            next_id: start_id,
        }
    }

    /// Append a new event, assigning the next sequence number and persisting it.
    ///
    /// The returned event carries the canonical sequence number confirmed by the
    /// store. Sequence numbers are strictly increasing and monotonic.
    pub fn append(&mut self, event: Event) -> Result<Event> {
        let mut event = event;
        event.id = self.next_id;
        self.next_id += 1;

        let persisted = self.store.append(&event)?;
        // Keep the in-memory counter in sync with whatever the store confirms.
        self.next_id = persisted.id + 1;
        Ok(persisted)
    }

    /// Read all stored events in ascending sequence order.
    pub fn read_all(&self) -> Result<Vec<Event>> {
        self.store.read_all()
    }
}

#[cfg(test)]
mod tests {
    use super::EventLog;
    use crate::event::Event;
    use crate::persistence::EventStore;
    use anyhow::Result;
    use serde_json::json;
    use std::collections::BTreeMap;

    /// Minimal in-memory store for storage-agnostic tests.
    struct MemStore {
        events: std::sync::Mutex<BTreeMap<u64, Event>>,
    }

    impl MemStore {
        fn new() -> Self {
            Self {
                events: std::sync::Mutex::new(BTreeMap::new()),
            }
        }
    }

    impl EventStore for MemStore {
        fn append(&self, event: &Event) -> Result<Event> {
            self.events
                .lock()
                .expect("event store mutex poisoned")
                .insert(event.id, event.clone());
            Ok(Event {
                id: event.id,
                kind: event.kind.clone(),
                payload: event.payload.clone(),
                created_at: event.created_at,
            })
        }

        fn read_all(&self) -> Result<Vec<Event>> {
            Ok(self
                .events
                .lock()
                .expect("event store mutex poisoned")
                .values()
                .cloned()
                .collect())
        }
    }

    fn record(text: &str) -> Event {
        Event::new("record", json!({ "text": text }))
    }

    #[test]
    fn appends_have_strictly_increasing_sequence_numbers() {
        let mut log = EventLog::new(MemStore::new(), 1);

        let first = log.append(record("a")).unwrap();
        let second = log.append(record("b")).unwrap();
        let third = log.append(record("c")).unwrap();

        assert_eq!((first.id, second.id, third.id), (1, 2, 3));
    }

    #[test]
    fn read_all_returns_events_in_sequence_order() {
        let mut log = EventLog::new(MemStore::new(), 1);
        log.append(record("a")).unwrap();
        log.append(record("b")).unwrap();
        log.append(record("c")).unwrap();

        let all = log.read_all().unwrap();
        let ids: Vec<u64> = all.iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![1, 2, 3]);
    }

    #[test]
    fn log_is_storage_agnostic() {
        // The EventLog logic must not depend on SQLite; a trait-backed store is
        // sufficient.
        let mut log = EventLog::new(MemStore::new(), 10);
        log.append(record("x")).unwrap();
        log.append(record("y")).unwrap();
        assert_eq!(log.read_all().unwrap().len(), 2);
    }
}
