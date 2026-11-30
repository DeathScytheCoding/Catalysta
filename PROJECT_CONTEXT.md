# Catalysta — Project Context

> Read this first. Captures what Catalysta is, where the spec lives, current phase,
> exact build/test commands, and what hurt while working here.

## What Catalysta Is

A **Windows-first, local-first AI coding environment** (local Cursor/Claude Desktop).
Architecture separates a UI-agnostic **Rust core** (owns all state/business logic) from a
**pure view** (React frontend). Every model request passes through a preflight guard.

- **License:** GPL-3.0-or-later.
- **Authoritative spec:** [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md).
- **Subordinate:** [`docs/DYNAMIC-SCRUM.md`](docs/DYNAMIC-SCRUM.md).

## Current Phase

**Phase 0 = Foundation**, spanning two sprints. Both are **Done** (verified 2026-11-29):

- **Sprint 1** (Foundation slice): buildable Tauri + React/TS + Rust shell, command/event
  contract, append-only sequence-numbered SQLite event log, logging baseline.
- **Sprint 2** (Phase 0 continuation — Provider Configuration & Connectivity): settings
  framework, provider profile persistence, OpenAI-compatible provider abstraction,
  connectivity/capability probing, deterministic mock endpoint, and the provider settings UI.

**Sprint 3 = Phase 1** (Model layer, ledger, preflight guard). Do **not** start Sprint 3
until a human explicitly authorizes it. `DYNAMIC-SCRUM.md`, `MASTER-SPEC.md`, and this file
were updated so all gating references read "Sprint 3 / Phase 1".

## Repository Layout (key files)

- `crates/catalysta-core/src/settings/{models,service}.rs` — App settings + provider profiles; SQLite persistence (idempotent schema, forward migration).
- `crates/catalysta-core/src/provider/{traits,openai,capabilities,errors}.rs` — Provider abstraction.
- `crates/catalysta-core/src/conversation/models.rs` — Normalized message/response/usage/tool.
- `crates/catalysta-mock/` — Standalone runnable OpenAI-compatible mock server.
- `apps/desktop/src-tauri/src/tauri_app.rs` — Thin command handlers: `settings_get_app`, `settings_save_app`, `profiles_list/get/save/delete`.
- `apps/desktop/frontend/src/settings.ts` — IPC wrapper (frontend↔Rust contract).
- `apps/desktop/frontend/src/components/ProviderSettings.{tsx,css,test.tsx}` — Tabbed settings UI.

## How to Build / Run / Validate

**Rust** (rustup + stable toolchain; `~/.rustup/toolchains/stable-x86_64-pc-windows-gnu/bin/`):
```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --workspace          # 57 tests: 45 unit + 8 provider-contract + 4 mock
```

**Frontend** (`apps/desktop/frontend`, Node ≥ 20):
```bash
npm run typecheck   # tsc -b
npm run lint        # eslint, --max-warnings 0
npm run test        # vitest run (8 tests)
npm run build       # tsc -b && vite build
```

**Launch (Windows, dev mode):** from `apps/desktop/src-tauri/`, prepend the rustup toolchain
bin to PATH then run
`node ..\..\frontend\node_modules\@tauri-apps\cli\tauri.js dev`
(Vite serves :5173; DB at `%APPDATA%/catalysta/events.sqlite`, migrated to version 1).

## Code Conventions (hard gates)

- Rust: `rustfmt` + `clippy -D warnings`. Frontend: strict TS, `lint --max-warnings 0`, Prettier LF.
- Frontend is a **pure view**; business logic stays in the Rust core.
- `.gitattributes` forces LF; keep authored files LF (CRLF breaks formatters).

## Landmines

- **Tauri command names are LITERAL snake_case.** Tauri registers each command under its
  exact Rust function name and never converts it. The frontend must call `settings_get_app`,
  `profiles_save`, etc. (not kebab-case, not the auto-converted form).
- **Serde struct fields serialize per `#[serde(rename_all)]`.** `CapabilityFlags`,
  `ModelConfig`, `ProviderProfile`, and `AppSettings` in `crates/catalysta-core/src/settings/models.rs`
  each carry `#[serde(rename_all = "camelCase")]` so their fields match the frontend interfaces.
  Without it, IPC throws `missing field <snake_case>`.
- **The frontend has NO default stylesheet.** The app was an unstyled mockup (class names only).
  `ProviderSettings.css` is the only stylesheet; component styling lives there, not in inline styles.

## Pitfalls & Workarounds

**Tauri dev launch (permanent):**
- `@tauri-apps/cli` entry is `tauri.js`, **not** `bin.js`. Run from `apps/desktop/src-tauri/`.
- Exits "program not found" if `cargo` isn't on PATH — prepend the rustup toolchain bin.
- Vite resolves `beforeDevCommand` relative to `apps/desktop/`, so Tauri config uses
  `npm --prefix ./frontend run dev` (NOT `../frontend`). See `apps/desktop/src-tauri/tauri.conf.json`.

**Serde/IPC field-name mismatch (Sprint 2):**
- Symptom: `invalid args profile for command profiles_save: missing field has_model_list`
  / `missing field api_style`. Cause: Rust structs had no `rename_all` (serialized snake_case)
  while the frontend sent camelCase. Fix: added `#[serde(rename_all = "camelCase")]` to the four
  settings structs. Verified (cargo test + clippy clean).

**Endpoint ambiguity in settings UI (Sprint 2):**
- The core auto-appends `/v1` (`/v1/models`, `/v1/chat/completions`); `base_url` must be the host
  only, and `model_id` is the model name in the chat body (not an endpoint). Added a "Endpoint"
  section + helper text to `ProviderSettings.tsx` and a `ProviderSettings.css` so Base URL and
  Model id are visually separated and documented.

**Concatenated list-item rendering (Sprint 2):**
- Symptom: a saved profile showed `testhttp://localhost:3313/v1ornith-1.5-9b`. Cause: `ProfileListView`
  renders name/url/model as three inline `<span>`s with no separation (fixed in CSS, no JSX change).
  `ProviderSettings.css` now stacks them vertically with `—` separators (`.profile-item__meta`,
  `.profile-item__url::before`, `.profile-item__model::before`).

**cmd.exe gotchas:** workspace path has spaces (quote paths); `cmd.exe` lacks reliable `&&`/`;`
chaining — run verification commands individually.

## Resume Here

**Sprint 2 is Done and committed.** No further Sprint 2 work is queued. To re-launch:

1. From `apps/desktop/src-tauri/`, run
   `node ..\..\frontend\node_modules\@tauri-apps\cli\tauri.js dev` (cargo on PATH).
2. Open the **Provider settings** tab; verify a saved profile renders as three separated lines
   (name / — URL / — model), not concatenated.
3. Run the quality gates above if continuing.

**Next step — Sprint 3 / Phase 1 (Model layer, ledger, preflight guard): GATED on explicit PO authorization.** No action until a human authorizes it. If the PO wants it in Sprint 3, the highest-priority follow-up is the provider-trait architecture gap (K-012): add a chat-completion / error-surfacing method to the `Provider` trait and enable non-2xx error handling, so `ProviderError` (Authentication/Server) can surface instead of being read as `Connected`.

## Environment & Setup Notes

- Path with spaces: `E:\Software Projects\Catalysta` — quote all paths.
- Rust installs to `~/.rustup/...`, not `~/.cargo/bin`, by default.
- `git` on Windows: quote the repo path in `cd "..."` and use `&&` (cmd.exe).

## Git Status (clean)

Working tree is clean (zero uncommitted, zero staged). Branch: `feature/sprint-1` @ `8e1b733` ("fix: Corrected provider settings IPC serialization and UI rendering"), one commit ahead of `7803eb5` ("feature: Implemented Sprint 2 provider configuration and connectivity"), up to date with `origin/feature/sprint-1`. Per project rules, do not commit/stage/push unless asked.
