# PB-003 — Implement append-only, sequence-numbered, persisted event log from the first milestone

- **Priority:** P0
- **Estimate:** 8 points (provisional)
- **Status:** To Do
- **Traceability:** ARCH-3; DA-1; PD-12
- **Depends on:** PB-002 (command/event contract)

## Objective

Implement the **sequence-numbered, append-only event envelope** and one **persistence seam** so events survive a process restart with ordering preserved. Persistence sits behind a trait so storage details do not leak into the core. This is the highest-risk part of the sprint; it must be genuinely persisted (not an in-memory store that fakes durability).

## Definition of Done

- Events have stable IDs/types and monotonically increasing sequence numbers; ordering is covered by tests.
- Appending and reading events preserves sequence order across a process restart.
- Persistence is behind a trait; a SQLite/WAL implementation exists (or an honest report that it was split out — see "Honesty clause").
- Core behavior is tested independently of the UI and of any specific storage backend.

## Inputs

- `crates/catalysta-core/src/event.rs` (PB-002 event types).
- `docs/MASTER-SPEC.md` §4.9 (DA-1/DA-3), §3.2 (ARCH-3).

## Step-by-step

### 1. Event envelope (`crates/catalysta-core/src/event.rs`)

Extend the event type with the envelope fields required by ARCH-3:

```rust
// illustrative — adjust to fit
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: u64,               // monotonically increasing sequence number
    pub kind: String,          // event kind / type discriminator
    pub payload: serde_json::Value, // extensible payload
    pub created_at: i64,       // unix timestamp (ms), optional for sprint
}
```

- `id` is the sequence number (monotonic).
- `kind` discriminates event types (extensible).
- `payload` is a generic JSON value so later events can carry domain-specific data without schema churn.

### 2. Persistence trait (`crates/catalysta-core/src/persistence.rs`)

Define a trait so the core does not depend on a specific storage backend:

```rust
// illustrative — adjust to fit
#[async_trait?]  // or plain sync for the sprint
pub trait EventStore: Send + Sync {
    /// Append an event, assigning/confirming its sequence number.
    async fn append(&self, event: &Event) -> anyhow::Result<Event>;
    /// Return all events ordered by sequence number.
    async fn read_all(&self) -> anyhow::Result<Vec<Event>>;
}
```

- Keep the trait minimal: `append` + `read_all`.
- No storage-specific types (SQLite handles, connection strings) leak into the core beyond what the trait requires.

### 3. SQLite implementation (`crates/catalysta-core/src/persistence_sqlite.rs` or a `persistence/` submodule)

- Use `rusqlite` (WAL mode) with `rusqlite-migrations` for forward migrations (per `PD-12`, `DA-1`).
- Schema: a single `events` table with columns `id INTEGER PRIMARY KEY`, `kind TEXT`, `payload TEXT`, `created_at INTEGER`. Add a migration.
- `append` inserts a row and returns it; `read_all` orders by `id ASC`.
- Set `PRAGMA journal_mode = WAL` for concurrency.
- Open the database at a configurable path (e.g., under a user data directory). For the sprint, an in-file-path SQLite DB is acceptable; document the path convention.

### 4. Event log service (`crates/catalysta-core/src/event_log.rs`)

- Wraps an `EventStore` (dependency-injected so tests can inject a mock or in-memory store).
- Assigns the next sequence number on append.
- Exposes `append` and `read_all`.
- Guarantees monotonic ordering.

### 5. Tauri adapter wiring (`apps/desktop/src-tauri/src/tauri_app.rs`)

- Instantiate the SQLite `EventStore`, hand it to the `EventLog`, and use it from the demonstrator command.
- The command appends an event; the adapter emits the event to the frontend.

### 6. Frontend replay demo (`apps/desktop/frontend/src/App.tsx`)

- After a command, the frontend can request `read_all` (a new command) and render events in order. Or rely on the emitted event. Keep it minimal.

## Tests (critical)

- **Sequence ordering test:** append several events; assert `id` values are strictly increasing and `read_all` returns them in order.
- **Persistence round-trip test:** append events to the SQLite store, drop the connection, reopen, and assert all events are present in order. This is the key durability test.
- **Storage-agnostic test:** use the trait with an in-memory store (a simple `Vec`-backed impl in tests) to prove the `EventLog` logic is independent of SQLite.
- **Migration test:** ensure the schema migration applies cleanly on a fresh DB.

## Acceptance evidence

- `cargo test --workspace` passes, including the round-trip test.
- The running app: fire a command, restart, read events, observe ordering preserved.

## Honesty clause (read carefully)

Per `DYNAMIC-SCRUM.md` §6.3: **If SQLite persistence cannot be completed safely within the sprint, do not fake completion with an in-memory event store.** Options:
1. Complete the SQLite persistence seam (preferred).
2. If blocked, retain the `EventStore` trait and a working `EventLog` with an in-memory store, expose the sequence-numbered event API, and explicitly report the incomplete persistence acceptance criterion (item 5 in `verification-acceptance.md`). Split the work, record the blocker, and do not claim the round-trip criterion passed.

## Notes / assumptions

- Use `rusqlite` + `rusqlite-migrations` (see research: `user_version`-based migrations, WAL pragma).
- Keep the event schema extensible but do not design a speculative generalized event framework.
- Record the persistence library choice and schema in `docs/DECISIONS.md`.
