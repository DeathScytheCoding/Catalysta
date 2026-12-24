# PB-002 — Define the UI-agnostic Rust core command/event contract and Tauri IPC boundary

- **Priority:** P0
- **Estimate:** 8 points (provisional)
- **Status:** To Do
- **Traceability:** ARCH-1–5
- **Depends on:** PB-001 (core crate + Tauri shell exist)

## Objective

Define the shared, serializable **command** and **event** types that form the UI-agnostic contract between the frontend (via Tauri) and the Rust core. The core owns the types; the Tauri adapter only maps Tauri args to core commands and forwards core events back. **No business logic lives in the adapter.**

## Definition of Done

- At least one example command and one example event use shared, serializable types from `catalysta-core`.
- No business logic is embedded in React components or the Tauri adapter.
- The command/event types are `serde`-serializable and usable across the IPC boundary.
- Unit tests exercise the contract types independently of the UI.

## Inputs

- `crates/catalysta-core/` (from PB-001).
- `docs/MASTER-SPEC.md` §3.2 (ARCH-1–5), §3.6 (crate layout), §4.9 (events).

## Step-by-step

### 1. Command types (`crates/catalysta-core/src/command.rs`)

Define a `Command` enum (or a set of command structs) that the frontend can invoke. For the sprint, one demonstrator command is enough:

```rust
// illustrative — adjust to fit
pub enum Command {
    /// A demonstrator command that asks the core to persist an action.
    Record { text: String },
}
```

- Derive `serde::Serialize` and `serde::Deserialize` with `rename_all = "camelCase"` so JSON matches the frontend convention.
- Keep it extensible (an enum allows adding variants without breaking serialization).

### 2. Event types (`crates/catalysta-core/src/event.rs`)

Define an `Event` type representing an ordered, sequence-ready domain event. Keep the shape extensible for PB-003 (which adds sequence numbers and persistence). A demonstrator event:

```rust
// illustrative — adjust to fit
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DemoEvent {
    pub id: u64,
    pub text: String,
}
```

- Derive `serde::Serialize` (and `Deserialize` if the core needs to round-trip).
- Keep the field set minimal but structured so PB-003 can extend it with sequence numbers, timestamps, and provenance.

### 3. Core module wiring (`crates/catalysta-core/src/lib.rs`)

```rust
pub mod command;
pub mod event;
pub use command::*;
pub use event::*;
```

### 4. Tauri adapter mapping (`apps/desktop/src-tauri/src/tauri_app.rs`)

- Register the demonstrator command via `tauri::generate_handler!`.
- The handler receives Tauri-declared argument types, converts them into the core `Command`, calls a core function, and returns a `serde`-serializable result.
- The handler emits a core `Event` back to the frontend via `app.emit()`.
- **The adapter contains no business logic** — it only converts argument shapes and forwards events.

### 5. Frontend demo (`apps/desktop/frontend/src/App.tsx`)

- Invoke the command via `invoke('record', { text })` from `@tauri-apps/api/core`.
- Listen for the event via `listen('demo-event', ...)` from `@tauri-apps/api/event`.
- Render the returned payload. **No business logic** — pure view.

## Tests

- `catalysta-core` unit tests verifying the command/event types serialize/deserialize to the expected JSON shapes.
- Frontend test asserting the demo renders and (optionally) that the invoke path is wired (keep trivial; avoid mocking Tauri IPC unless the environment supports it).

## Acceptance evidence

- `cargo test --workspace` passes.
- Frontend tests pass.
- The command→event flow is demonstrable in the running app.

## Notes / assumptions

- Keep the contract minimal: one command + one event. The real command/event API grows in later sprints.
- Record the serde naming convention (camelCase) in `docs/DECISIONS.md` so later work stays consistent.
- Do not add more commands/events than the demonstrator needs.
