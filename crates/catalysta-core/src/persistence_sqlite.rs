//! SQLite-backed [`EventStore`] using WAL mode and forward migrations.
//!
//! This is the concrete persistence implementation for the sprint. The core
//! depends only on the [`EventStore`] trait (see [`crate::persistence`]), so all
//! SQLite-specific types are confined to this module. See `docs/DECISIONS.md`
//! (D-004) for the `rusqlite` + `rusqlite-migrations` choice.
//!
//! The connection is wrapped in a [`std::sync::Mutex`] so the store satisfies
//! the [`EventStore`] `Send + Sync` bound while remaining safe to share.

use anyhow::{anyhow, Result};
use rusqlite::{params, Connection, OptionalExtension};
use rusqlite_migration::{Migrations, M};
use std::sync::Mutex;

use crate::event::Event;
use crate::persistence::EventStore;

/// Name of the events table.
const EVENTS_TABLE: &str = "events";

/// The event schema. A single table with a sequence-numbered primary key.
///
/// `rusqlite_migration` uses `user_version` to apply forward migrations
/// idempotently (see D-004).
///
/// Migration 2 (Sprint 4, PB-011) adds the context ledger: conversations,
/// append-only ledger items and context operations (triggers reject UPDATE and
/// DELETE), per-profile token calibration, and a small key/value table for
/// one-time jobs such as the Sprint 3 event import. Both the event store and the
/// ledger store run these on open; `rusqlite_migration` applies each once.
pub(crate) fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(
            r#"
CREATE TABLE IF NOT EXISTS events (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    payload TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
"#,
        ),
        M::up(
            r#"
CREATE TABLE conversations (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE ledger_items (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    conversation_id TEXT NOT NULL REFERENCES conversations(id),
    run_id TEXT NOT NULL,
    turn INTEGER NOT NULL,
    kind TEXT NOT NULL,
    content TEXT NOT NULL,
    token_estimate INTEGER NOT NULL,
    provenance TEXT NOT NULL,
    refs TEXT NOT NULL,
    branch_id TEXT,
    content_hash TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX ledger_items_conversation ON ledger_items(conversation_id, seq);

CREATE TABLE context_operations (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    conversation_id TEXT NOT NULL REFERENCES conversations(id),
    kind TEXT NOT NULL,
    item_ids TEXT NOT NULL,
    reason TEXT NOT NULL,
    decided_by TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX context_operations_conversation ON context_operations(conversation_id, seq);

CREATE TRIGGER ledger_items_no_update BEFORE UPDATE ON ledger_items
BEGIN SELECT RAISE(ABORT, 'ledger items are immutable'); END;
CREATE TRIGGER ledger_items_no_delete BEFORE DELETE ON ledger_items
BEGIN SELECT RAISE(ABORT, 'ledger items are immutable'); END;
CREATE TRIGGER context_operations_no_update BEFORE UPDATE ON context_operations
BEGIN SELECT RAISE(ABORT, 'context operations are immutable'); END;
CREATE TRIGGER context_operations_no_delete BEFORE DELETE ON context_operations
BEGIN SELECT RAISE(ABORT, 'context operations are immutable'); END;

CREATE TABLE token_calibration (
    profile_id TEXT PRIMARY KEY,
    factor REAL NOT NULL,
    samples INTEGER NOT NULL,
    no_usage_responses INTEGER NOT NULL,
    usage_option_rejected INTEGER NOT NULL
);

CREATE TABLE ledger_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#,
        ),
        // Migration 3 (Sprint 4, D-034): remember per profile that a server
        // rejected the `reasoning_effort` parameter.
        M::up(
            "ALTER TABLE token_calibration \
             ADD COLUMN reasoning_option_rejected INTEGER NOT NULL DEFAULT 0;",
        ),
        // Migration 4 (Sprint 4, D-035): the same for the thinking switch.
        M::up(
            "ALTER TABLE token_calibration \
             ADD COLUMN thinking_option_rejected INTEGER NOT NULL DEFAULT 0;",
        ),
        // Migration 5 (Sprint 4, D-037): calibration fits a fixed overhead as
        // well as a multiplier. Multipliers learned the old way are biased by
        // that overhead, so they are reset; the rejection flags are kept.
        M::up(
            r#"
ALTER TABLE token_calibration ADD COLUMN overhead REAL NOT NULL DEFAULT 0;
ALTER TABLE token_calibration ADD COLUMN fit_w REAL NOT NULL DEFAULT 0;
ALTER TABLE token_calibration ADD COLUMN fit_x REAL NOT NULL DEFAULT 0;
ALTER TABLE token_calibration ADD COLUMN fit_y REAL NOT NULL DEFAULT 0;
ALTER TABLE token_calibration ADD COLUMN fit_xx REAL NOT NULL DEFAULT 0;
ALTER TABLE token_calibration ADD COLUMN fit_xy REAL NOT NULL DEFAULT 0;
UPDATE token_calibration SET factor = 1.0, samples = 0;
"#,
        ),
        // Migration 6 (Sprint 4 review): the largest prompt a usage report was
        // learned from, so the fit is not extrapolated far below it. 0 (unknown)
        // makes existing calibrations use the safer estimate for every prompt.
        M::up("ALTER TABLE token_calibration ADD COLUMN max_raw INTEGER NOT NULL DEFAULT 0;"),
        // Migration 7 (Sprint 5, D-041): full tool outputs the ingestion cap
        // cut, keyed by a content-derived handle. Immutable like the ledger.
        M::up(
            r#"
CREATE TABLE blobs (
    handle TEXT PRIMARY KEY,
    content TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TRIGGER blobs_no_update BEFORE UPDATE ON blobs
BEGIN SELECT RAISE(ABORT, 'blobs are immutable'); END;
CREATE TRIGGER blobs_no_delete BEFORE DELETE ON blobs
BEGIN SELECT RAISE(ABORT, 'blobs are immutable'); END;
"#,
        ),
        // Migration 8 (Sprint 5, TL-5): tool execution transitions, one row per
        // state change, append-only.
        M::up(
            r#"
CREATE TABLE tool_executions (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    execution_id TEXT NOT NULL,
    run_id TEXT NOT NULL,
    call_id TEXT NOT NULL,
    tool TEXT NOT NULL,
    state TEXT NOT NULL,
    error_kind TEXT,
    truncated INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX tool_executions_run ON tool_executions(run_id, seq);
CREATE TRIGGER tool_executions_no_update BEFORE UPDATE ON tool_executions
BEGIN SELECT RAISE(ABORT, 'tool executions are append-only'); END;
CREATE TRIGGER tool_executions_no_delete BEFORE DELETE ON tool_executions
BEGIN SELECT RAISE(ABORT, 'tool executions are append-only'); END;
"#,
        ),
        // Migration 9 (Sprint 7, PB-021): the branch a branch or fold
        // operation is about (`CX-3`).
        M::up("ALTER TABLE context_operations ADD COLUMN branch_id TEXT;"),
        // 10: the agent's todo list, apart from the conversation's items, so
        // that nothing done to the context can touch it (D-104).
        M::up(
            "CREATE TABLE todo_lists (
                conversation_id TEXT PRIMARY KEY REFERENCES conversations(id),
                entries         TEXT NOT NULL,
                updated_at      INTEGER NOT NULL
            );",
        ),
    ])
}

/// SQLite-backed event store.
///
/// The database lives at the path supplied to [`SqliteEventStore::open`].
/// `append`/`read_all` preserve ascending sequence order.
pub struct SqliteEventStore {
    conn: Mutex<Connection>,
}

impl SqliteEventStore {
    /// Open (creating if needed) a SQLite database at `path` and apply the
    /// event schema migration.
    ///
    /// The database is opened in WAL mode for concurrent readers.
    pub fn open(path: &std::path::Path) -> Result<Self> {
        // Ensure the parent directory exists so opening the database does not
        // fail on a fresh data directory.
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;

        // Apply the forward migration(s).
        migrations().to_latest(&mut conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Serialize an event to its row values.
    fn event_to_row(event: &Event) -> (i64, String, String, i64) {
        (
            event.id as i64,
            event.kind.clone(),
            event.payload.to_string(),
            event.created_at,
        )
    }

    /// Deserialize a row back into an event.
    fn row_to_event(id: i64, kind: String, payload: String, created_at: i64) -> Result<Event> {
        let payload = serde_json::from_str(&payload)
            .map_err(|e| anyhow!("event payload is not valid JSON: {e}"))?;
        Ok(Event {
            id: id as u64,
            kind,
            payload,
            created_at,
        })
    }

    /// Compute the next strictly-increasing sequence number: one past the
    /// current maximum `id` (or `0` for an empty table).
    fn next_sequence_number(conn: &Connection) -> Result<i64> {
        let max_id: Option<i64> = conn
            .query_row(&format!("SELECT MAX(id) FROM {EVENTS_TABLE}"), [], |row| {
                row.get::<_, Option<i64>>(0)
            })
            .optional()?
            .flatten();
        Ok(max_id.map_or(0, |m| m + 1))
    }

    /// Insert a fully-formed event, returning the stored row unchanged.
    fn insert(conn: &Connection, event: &Event) -> Result<Event> {
        let (id, kind, payload, created_at) = Self::event_to_row(event);
        conn.execute(
            &format!(
                "INSERT INTO {EVENTS_TABLE} (id, kind, payload, created_at) VALUES (?1, ?2, ?3, ?4)"
            ),
            params![id, kind, payload, created_at],
        )?;
        Ok(event.clone())
    }
}

impl EventStore for SqliteEventStore {
    fn append(&self, event: &Event) -> Result<Event> {
        let conn = self.conn.lock().expect("event store mutex poisoned");
        // Assign the next strictly-increasing sequence number from the table so
        // the store is self-sequencing even when appended to directly (bypassing
        // the `EventLog` bookkeeping).
        let id = Self::next_sequence_number(&conn)? as u64;
        let persisted = Self::insert(
            &conn,
            &Event {
                id,
                kind: event.kind.clone(),
                payload: event.payload.clone(),
                created_at: event.created_at,
            },
        )?;
        Ok(persisted)
    }

    fn read_all(&self) -> Result<Vec<Event>> {
        let conn = self.conn.lock().expect("event store mutex poisoned");
        let mut stmt = conn.prepare(&format!(
            "SELECT id, kind, payload, created_at FROM {EVENTS_TABLE} ORDER BY id ASC"
        ))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        rows.into_iter()
            .map(|(id, kind, payload, created_at)| {
                Self::row_to_event(id, kind, payload, created_at)
            })
            .collect::<Result<_>>()
    }
}

#[cfg(test)]
mod tests {
    use super::SqliteEventStore;
    use crate::event::Event;
    use crate::persistence::EventStore;
    use serde_json::json;
    use std::path::PathBuf;

    /// A unique temp path per test so tests do not collide.
    fn temp_db(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        path.push(format!("catalysta-event-store-{name}-{nanos}.sqlite"));
        path
    }

    fn record(text: &str) -> Event {
        Event::new("record", json!({ "text": text }))
    }

    #[test]
    fn migration_applies_cleanly_on_fresh_db() {
        let path = temp_db("fresh");
        let store = SqliteEventStore::open(&path).unwrap();
        // A fresh store must not error; the schema was created.
        assert!(store.read_all().unwrap().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn append_assigns_sequence_numbers() {
        let path = temp_db("append");
        let store = SqliteEventStore::open(&path).unwrap();
        let event = store.append(&record("a")).unwrap();
        assert_eq!(event.id, 0);
        assert_eq!(event.kind, "record");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn read_all_returns_events_in_order() {
        let path = temp_db("order");
        let store = SqliteEventStore::open(&path).unwrap();
        store.append(&record("a")).unwrap();
        store.append(&record("b")).unwrap();
        store.append(&record("c")).unwrap();

        let all = store.read_all().unwrap();
        let ids: Vec<u64> = all.iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![0, 1, 2]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn persistence_survives_reopen_round_trip() {
        let path = temp_db("roundtrip");

        {
            let store = SqliteEventStore::open(&path).unwrap();
            store.append(&record("a")).unwrap();
            store.append(&record("b")).unwrap();
            store.append(&record("c")).unwrap();
            // Drop the store (and its connection) before reopening.
        }

        // Reopen; events must be durable and ordered.
        let reopened = SqliteEventStore::open(&path).unwrap();
        let all = reopened.read_all().unwrap();
        assert_eq!(all.len(), 3);
        let ids: Vec<u64> = all.iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![0, 1, 2]);
        assert_eq!(all[1].payload, json!({ "text": "b" }));
        let _ = std::fs::remove_file(&path);
    }
}
