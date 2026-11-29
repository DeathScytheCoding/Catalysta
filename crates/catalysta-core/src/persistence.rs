//! Persistence seam for the event stream.
//!
//! The core depends only on the [`EventStore`] trait, never on a specific
//! storage backend. [`persistence_sqlite::SqliteEventStore`] is the concrete
//! implementation for the sprint; tests inject an in-memory store to prove the
//! [`EventLog`](crate::event_log::EventLog) logic is storage-agnostic.
//!
//! See `docs/MASTER-SPEC.md` §4.9 (DA-1/DA-3) and `docs/DECISIONS.md` (D-004).

use crate::event::Event;

/// Append an event (assigning/confirming its sequence number) and read all
/// events back in sequence order.
///
/// Implementations must guarantee that `read_all` returns events ordered by
/// ascending `id`.
pub trait EventStore: Send + Sync {
    /// Append an event, assigning its sequence number.
    ///
    /// The store confirms the canonical sequence number on the returned event,
    /// which may differ from the number supplied by the caller.
    fn append(&self, event: &Event) -> anyhow::Result<Event>;

    /// Return all events ordered by ascending sequence number.
    fn read_all(&self) -> anyhow::Result<Vec<Event>>;
}
