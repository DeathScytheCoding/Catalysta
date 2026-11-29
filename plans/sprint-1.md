# Sprint 1 — Foundation Slice (Overview)

| Field | Value |
|---|---|
| Sprint | 1 |
| Duration (proposed) | 2 weeks (confirm with Product Owner) |
| State | Not started |
| Sprint Goal | Establish a buildable application foundation with a clean **Rust-core / Tauri-adapter / React-frontend** boundary, and prove that the core can **persist and replay a minimal ordered event stream**. |
| Selected PBIs | PB-001, PB-002, PB-003, PB-005 |
| Traceability | `MASTER-SPEC.md` Phase 0; ARCH-1–5; DA-1/DA-3; NF-4; D2/D12 |
| DoD | See `DYNAMIC-SCRUM.md` §4 and `verification-acceptance.md` |

## Why this sprint

The first sprint reduces architectural risk before feature work begins. It delivers **one complete vertical path** through the intended architecture:

```
[React frontend] --invoke--> [Tauri adapter] --command--> [Rust core]
[Rust core] --emit--> [Tauri adapter] --event--> [React frontend]
[Rust core] --persist--> [SQLite / persistence seam] (sequence-numbered)
```

This validates the central premise — a UI-agnostic, independently testable Rust core that persists and replays an ordered event stream — before building providers, chat, editor, or context management.

## Ordering and dependencies

Work in this strict dependency order. Each PBI must build and pass its tests before the next begins:

```
PB-001 (workspace + shell)
      │
      ├──▶ PB-002 (command/event contract)
      │         │
      │         └──▶ PB-003 (event log + persistence)
      │
      └──▶ PB-005 (logging baseline)   [independent of 002/003]
```

- PB-001 is the foundation: without the Tauri shell and core boundary, nothing else can be wired.
- PB-002 defines the shared types that PB-003 persists.
- PB-005 is independent and can start in parallel with PB-002.

## Files this sprint creates / changes

All Rust lives under `crates/` and the new `apps/desktop/src-tauri/`. The existing `crates/smoke/` crate stays until PB-001 confirms the layout; then it is replaced or removed (the plan explains how).

```
crates/
├── catalysta-core/          # PB-002, PB-003, PB-005
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs           # re-exports
│       ├── command.rs       # PB-002: serializable command types
│       ├── event.rs         # PB-002: serializable event types
│       ├── event_log.rs     # PB-003: sequence-numbered append-only log
│       ├── persistence.rs   # PB-003: persistence trait + SQLite impl
│       └── logging.rs       # PB-005: structured logging + secret redaction
└── smoke/                   # removed at end of PB-001 (or replaced)

apps/desktop/src-tauri/           # PB-001
├── Cargo.toml
├── src/
│   ├── main.rs          # Tauri entry point (thin)
│   └── tauri_app.rs     # app builder, command handlers, event emits
├── capabilities/
│   └── main-capability.json
└── tauri.conf.json
```

The frontend (`apps/desktop/frontend/`) already exists; PB-001 adds only a minimal command→event demo (no new business logic).

## Architectural constraints (must not violate)

- **ARCH-1/2/3/4/5:** The core must not depend on Tauri or the webview. All UI interaction goes through the command/event API. The core owns state. State changes are emitted as ordered, sequence-numbered, persisted events. Components communicate through traits. Loops run in the core, never the frontend.
- **No business logic in the Tauri adapter.** The adapter is a thin translation layer: it maps Tauri command args to core commands and forwards core events back to the frontend.
- **Event persistence from the first milestone** (ARCH-3, DA-3). Do not fake it with an in-memory store that never persists.
- **Persistence behind a trait.** Storage details must not leak into the core.
- **Do not introduce a broad crate hierarchy prematurely.** Add crates only when they provide a useful boundary or independent testability. (This sprint adds exactly one new crate, `catalysta-core`, which is justified by the UI-agnostic core boundary and the need to unit-test the event log without the UI.)
- **LF line endings** everywhere (`rustfmt.toml` sets `newline_style = "Unix"`; `.gitattributes` forces LF). New files must be authored LF.
- **`clippy -D warnings` and `cargo fmt --check` must stay clean.**
- **Never stage, commit, or push** unless explicitly asked.

## Definition of Done (per PBI)

Each PBI is Done when: implementation satisfies its acceptance criteria, automated tests are added and pass, `cargo fmt --check` + `cargo clippy --all-targets --all-features -- -D warnings` + `cargo test` pass, documentation (`DYNAMIC-SCRUM.md` backlog, `PROJECT_CONTEXT.md`, `docs/DECISIONS.md`, `docs/KNOWN_ISSUES.md`) is updated, and the change is integrated into the working branch but **not staged or committed by an agent**.

## Verification commands (run after each PBI)

Rust (from workspace root; quote paths due to spaces):

```bat
cd "e:\Software Projects\Catalysta"
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --workspace
```

Frontend (from `apps/desktop/frontend`):

```bat
cd "e:\Software Projects\Catalysta\apps\desktop\frontend"
npm ci
npm run typecheck
npm run lint
npm run format:check
npm run test
```

Tauri app launch (Windows, dev mode):

```bat
cd "e:\Software Projects\Catalysta\apps\desktop"
npm run tauri dev
```

> **Note:** `npm run tauri dev` requires the `@tauri-apps/cli` devDependency and a working `beforeDevCommand`/`beforeBuildCommand` pair. If `npm ci` fails because the frontend lacks `@tauri-apps/cli`, add it in PB-001 and confirm the dev command works; otherwise record the limitation.

## Acceptance summary (full details in `verification-acceptance.md`)

1. The desktop application builds and launches on Windows.
2. The Rust core builds and tests without depending on the webview.
3. The frontend talks to the core through the Tauri adapter; the adapter has no product business logic.
4. A minimal command causes a typed, sequence-numbered event to be created and persisted.
5. The event can be read after restarting, with ordering preserved.
6. Automated tests cover event sequence ordering, persistence round-trip, and core behavior independent of the UI.
7. Structured logs are available and do not expose secrets.
8. Build / test / format commands are documented and repeatable.
9. `MASTER-SPEC.md` remains authoritative; any architecture discrepancy is recorded.
10. The Product Owner can inspect a working increment.

## Risks

| ID | Risk | Mitigation |
|---|---|---|
| R-001 | `apps/desktop/src-tauri/` does not exist; Tauri not yet wired | Scaffold it fresh in PB-001 per Tauri 2 docs; confirm `tauri dev` runs |
| R-002 | Core could accidentally couple to Tauri | Keep all business logic in `crates/catalysta-core/`; the adapter only translates |
| R-003 | Event persistence introduced late compromises the vertical slice | Persist in PB-003 as part of the first vertical flow |
| R-004 | Sprint capacity unknown | Treat estimates as provisional; if SQLite persistence is not feasible, retain the event API contract and report the incomplete criterion honestly (see PB-003) |
| R-005 | App name unconfirmed | Use internal package name `catalysta`; do not block technical work |
| R-006 | Toolchain / Windows dev environment specifics | Rust installs to `~/.rustup/`; quote paths; `cmd.exe` lacks `&&` chaining |

## Documentation updates required as work proceeds

- `DYNAMIC-SCRUM.md` — update Sprint Backlog task statuses and Product Backlog PBI statuses; add dated checkpoint notes (§6.5).
- `PROJECT_CONTEXT.md` — reflect the new crate layout, the `src-tauri` backend, and any build/run changes.
- `docs/DECISIONS.md` (create if absent) — record architectural choices (crate boundaries, persistence library, logging backend).
- `docs/KNOWN_ISSUES.md` (create if absent) — record any unresolved issues.
