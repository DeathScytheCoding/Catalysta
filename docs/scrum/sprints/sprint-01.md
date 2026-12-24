# Sprint 1 — Foundation Slice (Overview)

| Field | Value |
|---|---|
| Sprint | 1 |
| Duration (proposed) | 2 weeks (confirm with Product Owner) |
| State | Done |
| Sprint Goal | Establish a buildable application foundation with a clean **Rust-core / Tauri-adapter / React-frontend** boundary, and prove that the core can **persist and replay a minimal ordered event stream**. |
| Selected PBIs | PB-001, PB-002, PB-003, PB-005 |
| Traceability | `MASTER-SPEC.md` Phase 0; ARCH-1–5; DA-1/DA-3; NF-4; PD-02/PD-12 |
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

---

_The section below was in `docs/DYNAMIC-SCRUM.md` until 2026-12-24 (Sprint 08, B-002). It is unchanged except for links._

## 6. Sprint 1 — Foundation slice

### Sprint metadata

| Field | Value |
|---|---|
| Sprint | 1 |
| Proposed duration | 2 weeks |
| State | **Authorized 2026-11-28 by Product Owner; implementation complete 2026-11-28; Sprint Review held 2026-11-29 — Accepted/Complete. Sprint 2 (Phase 0 continuation) and Sprint 3 / Phase 1 pending explicit PO authorization.** |
| Sprint Goal | Establish a buildable application foundation with a clean Rust-core / Tauri-adapter / React-frontend boundary, and prove that the core can persist and replay a minimal ordered event stream. |
| Sprint scope | A deliberately small, testable slice of Phase 0 |
| Selected PBIs | PB-001 (slice), PB-002 (minimal contract), PB-003 (minimal event log), PB-005 (logging baseline) |
| Capacity | TBD after repository inspection and availability check |
| Sprint review date | Set when Sprint start date is agreed |

### 6.1 Sprint Goal rationale

The first sprint should reduce architectural risk before feature work begins. It should produce a runnable shell and one complete vertical path through the intended architecture: frontend command → Tauri adapter → Rust core → persisted event → event returned/replayed to the frontend. This validates the central UI-agnostic core and event-driven design early.

This sprint is **not** intended to deliver the full Phase 0 roadmap, provider connectivity, SQLite-backed application settings, chat, editor features, or context management. Those remain in the Product Backlog and should be refined for later sprints.

### 6.2 Sprint Backlog

| ID | Task | PBI | Expected outcome / acceptance evidence | Status |
|---|---|---|---|---|
| S1-01 | Inspect repository, current docs, Git status, existing build scripts, and environment | PB-001 | A short repository assessment identifies existing work, build/test commands, constraints, and any conflicts with `MASTER-SPEC.md`; no existing work is overwritten | Done |
| S1-02 | Create or reconcile the top-level workspace layout and Cargo workspace | PB-001 | Rust workspace and documented crate/app layout exist; avoid creating empty crates unless they provide immediate value | Done |
| S1-03 | Scaffold or reconcile Tauri 2 desktop shell with React + TypeScript + Vite frontend | PB-001 | App launches on Windows; frontend and Tauri adapter are separated from core business logic | Done |
| S1-04 | Establish minimal Rust core library boundary independent of Tauri/webview | PB-001 / PB-002 | Core builds and unit tests run without launching the UI; Tauri-specific code remains in adapter layer | Done |
| S1-05 | Define minimal typed command and event contracts for a demonstrator operation | PB-002 | One example command and one event use shared, serializable types; no business logic is embedded in React components | Done |
| S1-06 | Implement sequence-numbered event envelope and append-only in-memory/domain interface | PB-003 | Events have stable IDs/types and monotonically increasing sequence numbers; ordering is covered by tests | Done |
| S1-07 | Persist the minimal event stream using a small SQLite implementation or a clearly isolated persistence seam | PB-003 | Appending and reading events preserves sequence order across process restart; use SQLite/WAL and migration conventions if feasible in the sprint | Done |
| S1-08 | Wire one vertical demo flow through UI → Tauri command → Rust core → persistence → event response/replay | PB-001–003 | A user action in the app records an event; after restart or reload, the event can be queried/replayed; the frontend renders the result | Done |
| S1-09 | Add structured Rust logging baseline with secret-safe conventions | PB-005 | Core and adapter emit structured logs; no credentials or secret values are logged; document log initialization | Done |
| S1-10 | Add build, format, lint, and test instructions for the current scaffold | PB-001 / PB-005 | A clean checkout can follow documented commands to build and run tests on Windows; CI may be added if straightforward, otherwise create a follow-up PBI | Done |
| S1-11 | Update architecture / project context / Scrum status with actual implementation decisions and known issues | All | Documentation reflects the code that exists; unresolved choices are listed rather than silently assumed | Done |

### 6.3 Sprint 1 acceptance criteria

Sprint 1 is successful when all of the following are demonstrated:

1. The desktop application builds and launches on the intended Windows development environment.
2. The Rust core can be built and tested without depending on the webview.
3. The frontend communicates with the core through the Tauri adapter; the adapter contains no product business logic.
4. A minimal command causes a typed, sequence-numbered event to be created and persisted.
5. The event can be read after restarting the application, with ordering preserved.
6. Automated tests cover event sequence ordering, persistence round-trip, and core behavior independent of the UI.
7. Structured logs are available and the logging conventions do not expose secrets.
8. Build / test / format commands are documented and repeatable.
9. `MASTER-SPEC.md` remains authoritative; any discovered architecture discrepancy is recorded for Product Owner review.
10. The user can inspect a working increment during the Sprint Review.

**Important:** If SQLite persistence cannot be completed safely within the sprint, do not fake completion with an in-memory event store. Split the work, retain the event API contract, and explicitly report the incomplete persistence acceptance criterion. The Sprint Goal should be renegotiated with the Product Owner if necessary.

### 6.4 Sprint 1 implementation constraints

- Inspect before modifying. Preserve existing repository work and user changes.
- Do not add business logic to the frontend or Tauri adapter.
- Do not introduce a broad crate hierarchy prematurely. Add crates when they provide a useful boundary or independent testability.
- Event records must be sequence-numbered and persisted from the first milestone.
- Keep persistence behind an interface so storage implementation details do not leak into the core.
- Keep the event schema extensible, but do not design a speculative generalized event framework.
- Do not add provider/chat functionality in this sprint unless all Sprint Goal work is complete and the Product Owner explicitly agrees to a scope change.
- Do not stage or commit files.

### 6.5 Daily checkpoint template

Update this section during each working day / agent session. Keep entries concise and factual.

| Date | Completed since last checkpoint | Next work | Blockers / decisions needed | Sprint Goal confidence |
|---|---|---|---|---|
| 2026-11-28 | Sprint 1 authorized by Product Owner; planning documents complete in `plans/`. | Begin PB-001 (workspace + Tauri shell). | None. | Not assessed |
| 2026-11-28 | PB-001 workspace + Tauri 2 shell scaffolded; `main.rs` module wiring fixed. | PB-002 command/event contract + Tauri adapter. | None. | High |
| 2026-11-28 | PB-002/PB-003 core command/event contract, append-only sequence-numbered event, SQLite persistence complete. PB-005 logging wired. Tauri adapter compiled against Tauri 2.13 API (`generate_context!` needs `build.rs` + `tauri-build`; `path_resolver`→`path`; `app.run(cb)`; removed deprecated `title`/`windowSettings`). | Frontend command→event demo wiring. | None. | High |
| 2026-11-28 | Full Rust workspace builds; 16 core tests pass; clippy `-D warnings` clean; `cargo fmt` clean. Frontend `typecheck`/`lint`/`format:check`/`build` pass; 2 App tests pass. | Sprint Review + doc reconciliation. | None. | Confirmed |
| 2026-12-01 | Sprint 3 implemented and verified: SSE streaming + mock retry/slow flags (PB-010), serialized request queue with priority + cancellation (PB-013), Tauri streaming/cancellation/resume command + event boundary, and the basic chat UI (streaming output, context meter, cancellation, resume) (PB-014). 82 Rust tests pass (63 core unit + 11 provider-contract integration + 8 mock unit); frontend typecheck/lint/test/build green. Fixed chat event-payload snake_case mismatch and the Chat.tsx load-effect re-wipe. | Update Scrum backlog, decisions, known issues, and project context to close out Sprint 3. | None. | Confirmed |

### 6.6 Sprint Review

**Review date:** 2026-11-29

**Demonstration checklist**
- [x] Clean build and launch on Windows
- [x] Demonstrate UI-to-core command
- [x] Show persisted event with sequence number
- [x] Restart application and show event replay
- [x] Run automated core and persistence tests
- [x] Show logs and confirm no secrets are emitted
- [x] Review deviations, known issues, and follow-up backlog items

**Feedback / Product Owner decisions:** No blockers; proceed to Sprint 2 once
authorized. No scope expansion into Phase 1 without explicit Product Owner
authorization. No specification decisions this cycle.

**Outcome:** `Accepted / Complete`

### 6.7 Sprint Retrospective

**What worked:** All Rust and frontend quality gates were green on first pass
(full workspace build, 16 core tests, `clippy -D warnings`, `cargo fmt`,
frontend typecheck/lint/format/build). The Rust-core / Tauri-adapter /
React-frontend boundary held cleanly.

**What did not work / impediments:** Minor documentation reconciliation lag
(e.g. the `MAIN_SPEC.md` → `MASTER-SPEC.md` filename drift across the Scrum doc
and plans, now fixed) and a frontend payload-sync bug in the demo
(`App.tsx` `onSubmit` rendered an empty `payload: {}`), now fixed and recorded
in `PROJECT_CONTEXT.md` as a landmine.

**Improvement actions for Sprint 2:**

| Action | Owner | Due | Status |
|---|---|---|---|
| Keep docs (Scrum, PROJECT_CONTEXT, DECISIONS, KNOWN_ISSUES) updated each session | Agent | Sprint 2 | In progress |
| Keep Phase 1 / Sprint 3 gated behind explicit Product Owner authorization | PO | Sprint 2 | Not started |
