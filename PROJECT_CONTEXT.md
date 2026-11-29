# Catalysta — Project Context

> Read this first. This file captures what Catalysta is, where the spec lives,
> the current phase, and exact commands to build, test, and validate quality.

## What Catalysta Is

Catalysta is a **Windows-first, local-first AI coding environment** (a desktop
app similar to a local Cursor/Claude Desktop). The architecture separates a
UI-agnostic **Rust core** (that owns all state and business logic) from a **pure
view** (the React frontend). Every model request must pass through a preflight
guard before leaving the machine.

- **License:** GPL-3.0-or-later.
- **Authoritative spec:** [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md) (v2.0).
- **Subordinate guidance:** [`docs/DYNAMIC-SCRUM.md`](docs/DYNAMIC-SCRUM.md) (Scrum; subordinate to MASTER-SPEC.md).

## Current Phase

**Phase 0 — Development Foundation.** Sprint 1 is **complete** (2026-11-28): the
buildable Tauri + React/TS + Rust shell, the UI-agnostic core command/event
contract, the append-only sequence-numbered SQLite event log, and the logging
baseline are all implemented and verified. No Phase 1 product features (editor,
chat, orchestration, context management) have been implemented yet. Do **not**
start Sprint 3 / Phase 1 work until a human explicitly authorizes it.

**Sprint 2 (Phase 0, continued) — Provider Configuration & Connectivity.**
[`plans/sprint-2.md`](plans/sprint-2.md) (selected PBIs: PB-006, PB-007, PB-008,
PB-009). **Implemented and verified 2026-11-29.** All 56 Rust tests pass
(45 unit + 7 provider-contract integration + 4 mock); frontend typecheck/lint/
test/build are green (8 tests). The Rust settings framework, provider profile
persistence, OpenAI-compatible provider abstraction, connectivity/capability
probing, and the deterministic mock endpoint are complete. The initial provider
settings UI is wired into the app. See "State at hand-off (Sprint 2)" below.

**Phase / Sprint mapping (corrected 2026-11-29):** Phase 0 = Foundation spans
two sprints — **Sprint 1** (Foundation slice 1, Done) and **Sprint 2**
(Phase 0 continuation: settings + provider connectivity, Done when the app
persists settings/events and reaches a configured endpoint per `MASTER-SPEC.md`
Phase 0). **Sprint 3 = Phase 1** (Model layer, ledger, preflight guard). Sprint
2 is a continuation of Phase 0, not of Sprint 1; Sprint 3 is the first Phase 1
sprint. `DYNAMIC-SCRUM.md` and this file were updated so all gating references
read "Sprint 3 / Phase 1" rather than the previous "Sprint 2 / Phase 1".

**Phase / Sprint mapping (corrected 2026-11-29):** Phase 0 = Foundation spans
two sprints — **Sprint 1** (Foundation slice 1, Done) and **Sprint 2**
(Phase 0 continuation: settings + provider connectivity, Done when the app
persists settings/events and reaches a configured endpoint per `MASTER-SPEC.md`
Phase 0). **Sprint 3 = Phase 1** (Model layer, ledger, preflight guard). Sprint
2 is a continuation of Phase 0, not of Sprint 1; Sprint 3 is the first Phase 1
sprint. `DYNAMIC-SCRUM.md` and this file were updated so all gating references
read "Sprint 3 / Phase 1" rather than the previous "Sprint 2 / Phase 1".

## Stack

- **Rust core:** Tokio async, Cargo workspace under [`crates/`](crates/).
- **Desktop shell:** Tauri 2 (`apps/desktop/`).
- **Frontend:** React 18 + TypeScript 5.7 + Vite 5 under
  [`apps/desktop/frontend/`](apps/desktop/frontend).
- **Data:** SQLite (WAL) via `rusqlite` (forward migrations via `rusqlite-migrations`).
- **HTTP:** `reqwest` with rustls (added in Sprint 2).
- **Tokens:** `tiktoken-rs` (planned). **Indexing:** tree-sitter (planned).

## Repository Layout

```
.
├── .github/workflows/ci.yml        # CI (Rust + frontend, windows-latest)
├── Cargo.toml                      # Cargo workspace manifest
├── Cargo.lock                      # Locked (tracked)
├── rust-toolchain.toml             # Pins stable + components
├── rustfmt.toml                    # rustfmt config
├── LICENSE                         # GPL-3.0-or-later
├── readme.md
├── docs/
│   ├── MASTER-SPEC.md              # AUTHORITATIVE spec
│   └── DYNAMIC-SCRUM.md            # Scrum (subordinate)
└── crates/
    └── catalysta-core/             # UI-agnostic Rust core (command/event contract,
        │                         # event log, SQLite persistence, logging,
        │                         # settings, provider abstraction)
        │       ├── Cargo.toml
        │       └── src/
        │           ├── lib.rs
        │           ├── command.rs
        │           ├── event.rs
        │           ├── event_log.rs
        │           ├── persistence.rs
        │           ├── persistence_sqlite.rs
        │           ├── logging.rs
        │           ├── settings/
        │           │   ├── mod.rs
        │           │   ├── models.rs        # App settings + provider profiles
        │           │   └── service.rs       # Persistence + CRUD operations
        │           ├── provider/
        │           │   ├── mod.rs
        │           │   ├── traits.rs          # Provider abstraction
        │           │   ├── openai.rs          # OpenAI-compatible client
        │           │   ├── capabilities.rs    # Model capability info
        │           │   └── errors.rs          # Normalized provider errors
        │           └── conversation/
        │               ├── mod.rs
        │               └── models.rs          # Normalized message/response/usage
        └── catalysta-mock/           # Deterministic OpenAI-compatible mock endpoint
            ├── Cargo.toml
            └── src/
                ├── lib.rs
                └── main.rs            # Standalone runnable mock server
└── apps/
    └── desktop/
        ├── src-tauri/              # Tauri 2 adapter (thin command/event IPC boundary)
        │   ├── Cargo.toml
        │   ├── build.rs
        │   ├── tauri.conf.json
        │   ├── capabilities/
        │   ├── icons/
        │   └── src/
        │       ├── main.rs
        │       └── tauri_app.rs       # record + settings/provider command handlers
        └── frontend/               # React + TS + Vite app
            ├── package.json
            ├── tsconfig.json
            ├── vite.config.ts
            ├── eslint.config.js
            ├── .prettierrc.json
            ├── .prettierignore
            ├── index.html
            └── src/
                ├── main.tsx
                ├── App.tsx            # demo tab + Provider settings tab
                ├── App.test.tsx
                ├── setupTests.ts
                ├── vite-env.d.ts
                ├── settings.ts        # IPC wrapper (frontend↔Rust contract)
                └── components/
                    ├── ProviderSettings.tsx
                    └── ProviderSettings.test.tsx
```

## How to Build / Run / Validate

### Rust (requires rustup + stable toolchain)

The Rust toolchain is installed via rustup. If a tool is not on `PATH`, locate
it under `~/.rustup/toolchains/<channel>-x86_64-pc-windows-gnu/bin/` and call it
by path, or run `source ~/.cargo/env` in a new shell.

```bash
# Format check (nonzero exit on mismatch)
cargo fmt --all -- --check

# Lint with warnings denied
cargo clippy --all-targets --all-features -- -D warnings

# Build
cargo build --workspace

# Test
cargo test --workspace
```

### Frontend (requires Node.js >= 20 and npm)

```bash
cd apps/desktop/frontend
npm ci                     # install deps (deterministic, from lockfile)
npm run typecheck          # tsc -b
npm run lint               # eslint (flat config), --max-warnings 0
npm run format:check       # prettier --check
npm run test               # vitest run
npm run build              # tsc -b && vite build
```

## Testing Expectations

- **Rust:** unit tests live next to code; integration tests under `crates/*/tests/`.
  `crates/catalysta-core/` carries the full suite (command/event contract, event
  log, SQLite persistence round-trip, logging redaction). The `crates/smoke/`
  crate was removed once `catalysta-core` exercises the pipeline.
- **Frontend:** Vitest + jsdom. Component tests use `@testing-library/react`.
  Add DOM matchers via `src/setupTests.ts` (imports `@testing-library/jest-dom`).
  `@tauri-apps/api` is mocked in `setupTests.ts` because the real IPC host is
  unavailable in jsdom.
- Quality gates must **fail fast**: any failure must produce a nonzero exit code.

## Code Conventions

- **Rust:** `rustfmt` + `clippy -D warnings`. No `unsafe_code` (warned).
- **TypeScript:** strict mode; `noUnusedLocals`, `noUnusedParameters`,
  `noFallthroughCasesInSwitch`.
- **Lint:** ESLint flat config (`eslint.config.js`) via `@typescript-eslint`.
- **Format:** Prettier (single quotes, trailing commas, print width 100).
- Keep the frontend a **pure view**; business logic stays in the Rust core.

## Line Endings (LF)

`.gitattributes` forces LF on checkout for all text files (`* text=auto eol=lf`).
The local repo sets `core.autocrlf=true`, so without `.gitattributes` git would
rewrite the LF-authored files to CRLF on checkout and break the formatters.
- **Rust:** `rustfmt.toml` sets `newline_style = "Unix"`; `cargo fmt --all -- --check` fails on CRLF.
- **Frontend:** Prettier uses the default `endOfLine = "lf"`; `format:check` fails on CRLF.
- `git ls-files --eol` should show `w/lf i/lf` for every tracked text file. Keep authored files LF.

## Architectural Constraints (do not violate)

- The Rust core owns all state; the frontend is a view.
- Every model request goes through a preflight guard.
- The Tauri adapter contains no business logic.
- Do not move business logic from Rust into the frontend.

## MVP Exclusions (Phase 0)

No editor, chat, agent orchestration, context management, SQLite app data, tool
execution, or Sprint 1 product features. This phase is tooling only.

## Instructions for Future Agents

1. **Read the spec first.** [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md) is the
   source of truth. [`docs/DYNAMIC-SCRUM.md`](docs/DYNAMIC-SCRUM.md) is
   subordinate.
2. Work **within** the existing architecture; keep the Rust/frontend split.
3. Make **small, focused** changes.
4. Do **not** silently change the architecture, stack, or the
   `EnsureCreatedAsync()` database initialization strategy. If a change is
   needed, explain it and ask.
5. **Run tests and quality checks** before claiming success.
6. **Fix warnings** — `clippy -D warnings` and `lint --max-warnings 0` must be
   clean.
7. **Update docs** (this file, the spec, the Scrum doc) when behavior changes.
8. **Never commit, stage, or push** unless explicitly asked.
9. **Never claim a check passed unless you executed it** and saw the exit code.
11. **Report environmental limitations separately** (offline CI, missing
      toolchains, network restrictions) rather than hiding them.

## Landmines

- **Frontend demo renders `payload` from `App.tsx`:** the backend always emits a
  full `DemoEvent`; the frontend renders `JSON.stringify(event.payload)`. In the
  `onSubmit` handler the synthetic log entry must carry `payload: { text: trimmed }`
  — an empty `payload: {}` was the cause of a past bug where the UI showed
  `#0 record — {}` even though the backend stored the text correctly. Keep the two
  in sync if the demo's entry shape changes.

## Pitfalls & Workarounds

**Tauri dev launch (permanent — applies every launch):**
- The `@tauri-apps/cli` entry is `tauri.js`, **not** `bin.js` (per its
  `package.json` `bin` field `{ "tauri": "./tauri.js" }`). Calling `bin.js`
  fails with "Cannot find module".
- It must be run from `apps/desktop/src-tauri/` (where `tauri.conf.json` lives).
- It exits "program not found" if `cargo` isn't on `PATH`. Prepend the rustup
  toolchain bin, e.g.
  `set "PATH=C:\Users\popcheese\.cargo\bin;C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin;%PATH%"`.
- The frontend is a **sibling** of `src-tauri` under `apps/desktop/`, but Tauri
  resolves `beforeDevCommand`/`beforeBuildCommand` relative to `apps/desktop/`.
  So those commands use `npm --prefix ./frontend run dev|build` — NOT
  `../frontend` (which resolves to the nonexistent `apps/frontend`). See
  `apps/desktop/src-tauri/tauri.conf.json`.

## Resume Here (Sprint 1 Authorized — Ready to Implement)

**Sprint 1 is authorized by the Product Owner (2026-11-28) and implementation is
complete (2026-11-28).** Detailed, actionable plans live in the [`plans/`](plans)
directory. They break Sprint 1 into four PBI plans (PB-001, PB-002, PB-003,
PB-005) plus a verification/acceptance document. `docs/DYNAMIC-SCRUM.md` marks
Sprint 1 as "implementation complete; awaiting Sprint Review."

**Sprint 1 is complete and the app launches.** No Sprint 2 (Phase 0
continuation) or Sprint 3 / Phase 1 work is authorized — stop and ask before
starting anything new.

1. **Relaunch (Windows, dev mode):** from `apps/desktop/src-tauri/`, run
   `node ..\..\frontend\node_modules\@tauri-apps\cli\tauri.js dev` with cargo on
   `PATH` (see Pitfalls). The app builds, migrates the DB to version 1, and stays
   up. Recorded events persist across relaunches.
2. Run the Sprint Review / close out remaining Open backlog items in
   `docs/DYNAMIC-SCRUM.md`.
3. Do **not** begin Phase 1 (editor, chat, orchestration, context) until a human
   explicitly authorizes it.

**To implement Sprint 1 (in Code mode):**

1. Read [`plans/README.md`](plans/README.md) for authority hierarchy and repo state.
2. Read [`plans/sprint-1.md`](plans/sprint-1.md) for the Sprint Goal, constraints, ordering, and verification commands.
3. Follow the PBI plans in dependency order:
   `plans/pb-001-workspace-shell.md` → `plans/pb-002-command-event-contract.md` →
   `plans/pb-003-event-log-persistence.md` (independent of these,
   `plans/pb-005-logging.md` may start anytime).
4. Use [`plans/verification-acceptance.md`](plans/verification-acceptance.md) to run every check and record actual exit codes.
5. Record decisions in `docs/DECISIONS.md` and issues in `docs/KNOWN_ISSUES.md` (templates already drafted).
6. Update `docs/DYNAMIC-SCRUM.md` (checkpoint notes, PBI statuses), `docs/MASTER-SPEC.md`/`DYNAMIC-SCRUM.md` decisions, and this file as decisions are made.

**Sprint 1 goal:** a buildable Tauri + React/TS + Rust shell with a clean
Rust-core / Tauri-adapter / React-frontend boundary, and a persisted,
sequence-numbered event stream that can be replayed after restart. See
`docs/DYNAMIC-SCRUM.md` §6 for the full Sprint Backlog.

**Do not** begin Sprint 2 or any Phase 1 feature work until Sprint 1 is complete
and its acceptance criteria pass.

**State at hand-off (verified 2026-11-29):** All Rust and frontend scaffolding is
verified as-is. `crates/catalysta-core/` (command/event contract, append-only
sequence-numbered event log, SQLite persistence, logging baseline, settings
framework, provider abstraction, conversation models) and the
`apps/desktop/src-tauri/` Tauri 2.13 adapter exist and are wired end to end. The
frontend demo (`apps/desktop/frontend/src/App.tsx`) invokes the `record` command
and listens for `demo-event`; the app now also exposes a **Provider settings**
tab that renders `<ProviderSettings />` and talks to the core through
`settings.ts`. Live `npm run tauri dev` launch **has** been exercised (see Resume
Here #1) — backend logs "Database migrated to version 1", Vite serves HTTP 200,
and the app stays up. Recorded events persist across relaunches (sequence numbers
continue; e.g. a fresh run starts at id=2 after prior id=0/1). Commit
`7aacef0 feat: Implement Sprint 1 foundation`.
[`docs/DECISIONS.md`](docs/DECISIONS.md) and
[`docs/KNOWN_ISSUES.md`](docs/KNOWN_ISSUES.md) are populated.

**State at hand-off — Sprint 2 (verified 2026-11-29):** The Sprint 2 Rust work is
complete: `crates/catalysta-core/src/settings/` (models + service, sharing the
SQLite DB with an idempotent schema), `crates/catalysta-core/src/provider/`
(traits, OpenAI-compatible client, capability probing, normalized errors),
`crates/catalysta-core/src/conversation/` (normalized message/response/usage/tool
types), and `crates/catalysta-mock/` (standalone runnable mock server). The Tauri
adapter exposes `settings_get_app`, `settings_save_app`, `profiles_list`,
`profiles_get`, `profiles_save`, `profiles_delete`. The frontend has a
`settings.ts` IPC wrapper and a tabbed `ProviderSettings` component wired into
`App.tsx` (the Sprint 1 demo is preserved behind the "Event log" tab). Verified:
**56 Rust tests pass** (`cargo test --workspace`: 45 unit + 7 provider-contract
integration + 4 mock), and the frontend **typecheck/lint/test/build** are green
(8 tests). Credential-store (`keyring`) integration is deferred; profiles store a
credential reference only. See `docs/DECISIONS.md` D-013–D-017.

**Sprint 2 hand-off (plan reviewed 2026-11-29 — awaiting PO authorization):**
[`plans/sprint-2.md`](plans/sprint-2.md) is complete and implementer-ready.
Before starting, a Code-mode agent MUST read `plans/sprint-2.md` and the
"Dependencies and environment changes" section, which call out the critical
Sprint 1→2 gaps this review surfaced:

1. **The Sprint 1 core is synchronous** (sync `rusqlite`, no Tokio). `reqwest`
   needs a Tokio runtime — add `tokio` + `reqwest` (`rustls-tls`) to the workspace
   manifest and re-export from `catalysta-core`.
2. **Toolchain fit is unconfirmed.** The workspace pins `rust-version = "1.80"`
   and `edition = "2021"`. `reqwest`/`tokio` may pull transitive deps that need a
   newer `rust-version`; if so, surface a bump to the PO (material change) rather
   than doing it silently.
3. **The mock endpoint must be runnable** as a standalone server/crate/example
   (Sprint Review demo needs it), not just a unit-test fixture.
4. **Secret/keyring** — decide in-sprint whether to integrate the OS credential
   store (`keyring`) now or persist only a credential reference; profiles never
   store the key.
5. **Forward-only DB migration** — `events.sqlite` is at `user_version` 1; any
   settings/provider tables must be added as a forward migration that preserves
   the existing `events` table/rows. Never recreate or drop the DB.
No Sprint 2 work is authorized. Do not begin until a human explicitly approves.

## Known Environment Notes

- The workspace path contains spaces (`E:\Software Projects\Catalysta`). Quote
  paths in shell commands.
- `cmd.exe` does not support `&&`/`;` chaining the same way as bash; run
  verification commands individually.
- Rust installs to `~/.rustup/...`, not `~/.cargo/bin`, by default.
