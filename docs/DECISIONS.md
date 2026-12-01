# Catalysta — Decisions Log

> Architectural, scope, security, persistence, and acceptance-criteria decisions
> belong here. This log is subordinate to [`MASTER-SPEC.md`](MASTER-SPEC.md); if
> a decision conflicts with the spec, evaluate alternatives, record the tradeoff
> here, and update `MASTER-SPEC.md` as appropriate.
>
> **Rule:** every decision records the date, the decision, the rationale, the
> author, and its status. A change that weakens an acceptance threshold requires
> a Decisions Log entry.

## How to use this log

- One row per significant decision.
- Prefer small, focused, reversible decisions; record them as they are made.
- Status values: `Accepted` (implemented), `Proposed` (agreed, pending implementation), `Superseded` (replaced), `Open` (still being decided).
- Do not log trivial or purely cosmetic choices.

## Decisions

| # | Date | Decision | Rationale | Author | Status | Affects |
|---|------|----------|-----------|--------|--------|----------|
| D-001 | 2026-11-28 | Use internal package name `catalysta` until branding is confirmed. | Avoid branding churn; do not block technical work. | Product Owner (via Sprint 1 authorization) | Accepted | PB-001 |
| D-002 | 2026-11-28 | Keep business logic in `crates/catalysta-core/`; the Tauri adapter only translates command/event shapes. | Enforce ARCH-1/2/5; keep the core UI-agnostic and independently testable. | Architect (Sprint 1 plan) | Accepted | PB-001, PB-002 |
| D-003 | 2026-11-28 | Command/event contract types are `serde`-serializable with `rename_all = "camelCase"`. | Consistent JSON naming across the IPC boundary; matches frontend convention. | Architect (Sprint 1 plan) | Accepted | PB-002 |
| D-004 | 2026-11-28 | Persistence uses `rusqlite` (WAL) with `rusqlite-migrations` for forward migrations. | Spec calls for SQLite/WAL with forward migrations (DA-1, D12); `user_version`-based migrations are lightweight. | Architect (Sprint 1 plan) | Accepted | PB-003 |
| D-005 | 2026-11-28 | Logging uses `tracing` + `tracing-subscriber` with a redaction layer. | Spec calls for structured logging with secret redaction (NF-4, DA-5). | Architect (Sprint 1 plan) | Accepted | PB-005 |
| D-006 | 2026-11-28 | Redaction scrubbing key set: `password`, `token`, `api_key`, `secret`, `authorization`. | Cover the credential shapes most likely to appear in payloads/logs. | Architect (Sprint 1 plan) | Accepted | PB-005 |
| D-007 | 2026-11-28 | Remove the `crates/smoke/` toolchain crate at the end of PB-001. | Avoid two near-empty crates; `catalysta-core` now exercises the pipeline. | Architect (Sprint 1 plan) | Accepted | PB-001 |
| D-008 | 2026-11-28 | Do not add SQLite-backed app settings, provider, chat, editor, context management, tools, or orchestration in Sprint 1. | Sprint 1 is a deliberately small foundation slice; those items remain in the Product Backlog / later phases. | Product Owner (Sprint 1 authorization) | Accepted | All |
| D-009 | 2026-11-28 | `SqliteEventStore` (not `EventLog`) is managed as Tauri state; the `EventStore` trait is imported at the call site. | `EventLog::append` takes `&mut self`, which Tauri's immutable `state()` cannot provide; `SqliteEventStore::append` takes `&self` via an internal `Mutex`. | Implementer (Sprint 1) | Accepted | PB-003, PB-002 |
| D-010 | 2026-11-28 | Tauri adapter targets the Tauri 2.13 API explicitly. | The scaffold was written against the installed 2.13 API; deprecated/removed items were replaced (see D-011). | Implementer (Sprint 1) | Accepted | PB-001 |
| D-011 | 2026-11-28 | `generate_context!` needs a `build.rs` + `tauri-build` dependency; inline JSON macro form is rejected by 2.13. | `generate_context!` requires `OUT_DIR` for embedded assets; the no-arg form auto-reads `tauri.conf.json`. | Implementer (Sprint 1) | Accepted | PB-001 |
| D-012 | 2026-11-28 | `database_path` uses `app.path().app_data_dir()` instead of the removed `path_resolver`. | `path_resolver()` was removed from Tauri 2.13; `PathResolver` is now accessed via `app.path()`. | Implementer (Sprint 1) | Accepted | PB-001 |
| D-013 | 2026-11-29 | Provider profiles and app settings persist in the same SQLite file as the event log via a separate `SqliteSettingsStore` with an idempotent schema. | Reuses the existing SQLite/WAL foundation (D-004) instead of duplicating a second persistence system; `ensure_settings_schema` runs `CREATE TABLE IF NOT EXISTS` so it is safe on an existing DB. | Implementer (Sprint 2) | Accepted | PB-006 |
| D-014 | 2026-11-29 | Tauri settings/provider commands serialize as camelCase over IPC. | Rust struct fields keep default snake_case; Tauri 2 converts struct field names to camelCase on the wire, while enum variants use `#[serde(rename_all = "snake_case")]` (e.g. `open_ai_compatible`, `discovered`/`user_configured`). | Implementer (Sprint 2) | Accepted | PB-006 |
| D-015 | 2026-11-29 | Provider profiles store a credential *reference*, never the API key. | `DA-5` / `MASTER-SPEC.md` §3.4 require keys in the OS credential store. The `keyring` integration is deferred for this sprint; the reference is opaque to the core. Profiles never hold the key. | Implementer (Sprint 2) | Accepted | PB-006 |
| D-016 | 2026-11-29 | Capability values record a `CapabilitySource` (discovered vs. user-configured). | Unknown endpoint metadata must not be silently treated as known facts (R-009); the UI can override and the source is preserved across round-trips. | Implementer (Sprint 2) | Accepted | PB-007 |
| D-017 | 2026-11-29 | The frontend is a pure view; settings state lives in the Rust core and persists across restarts. | Preserves ARCH-1/2/5; the React UI only renders and forwards commands via `settings.ts`, never owning persistence or business logic. | Implementer (Sprint 2) | Accepted | PB-006 |
| D-018 | 2026-12-01 | Chat command arguments and returns are camelCased by Tauri 2, but event payloads (`chat-event`, `chat-complete`) are sent verbatim as snake_case `NormalizedResponse`/`Usage`, while `chat_resume`'s `Event[]` return is camelCased. | Tauri 2 camelCases command arguments and return structs, but event payloads are delivered to the frontend verbatim with no camelCase conversion. The `NormalizedResponse`/`Usage` wire shape therefore stays snake_case on `chat-event`/`chat-complete`, while `chat_resume` returns camelCased `Event[]` like other commands. The frontend `settings.ts` models chat payloads as snake_case and resume events as camelCase. | Implementer (Sprint 3) | Accepted | PB-010, PB-014 |

## Open decisions (to confirm during implementation)

| # | Question | Options | Notes |
|---|----------|---------|-------|
| OD-001 | Where does the SQLite database file live? | (a) Under a user data directory, (b) a dev-local path for the sprint | For the sprint, document the path convention; refine in a later phase. |
| OD-002 | Async vs sync `EventStore` trait? | (a) `async_trait`, (b) plain sync | Match the eventual async core; keep the sprint seam minimal. |
| OD-003 | Text vs JSON log format for the sprint? | (a) Text (simple), (b) JSON (structured) | Text is fine for the demonstrator; JSON later for queryability. |
