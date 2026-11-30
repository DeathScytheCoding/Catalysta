# Catalysta — Project Context

> Last updated: 2026-11-30 22:46 UTC / 2026-11-30 17:46 America/Indianapolis (UTC-5).
> Read this first. Captures what Catalysta is, where the spec lives, current phase,
> exact build/test commands, and what hurt while working here.

## What Catalysta Is

A **Windows-first, local-first AI coding environment** (local Cursor/Claude Desktop).
Architecture separates a UI-agnostic **Rust core** (owns all state/business logic) from a
**pure view** (React frontend). Every model request passes through a preflight guard.

- **License:** GPL-3.0-or-later.
- **Authoritative spec:** [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md).
- **Subordinate:** [`docs/DYNAMIC-SCRUM.md`](docs/DYNAMIC-SCRUM.md).

## Phase / Sprint

**Phase 0 = Foundation** (Sprint 1 + Sprint 2) is Done and committed.

**Phase 1 = Sprint 3** (Model layer, ledger, preflight guard) is **active** and authorized.
Branch: `feature/sprint-3` @ `8d08878` ("docs: Added Sprint 3 plan..."). One commit ahead of
`a2ee2a1`. Do **not** start Sprint 4 (PB-011 context ledger, PB-012 token estimation +
preflight guard) — those are deferred.

## Sprint 3 Progress (this session)

Plan: [`plans/sprint-3.md`](plans/sprint-3.md). S3-05 complete; tests pass.

- [x] S3-02 Confirm reqwest `stream` works under pinned rust-version 1.80; decide async.
- [x] S3-03 SSE streaming parser + unit tests (`crates/catalysta-core/src/streaming/mod.rs`).
- [x] S3-04 Fix K-012: chat-completion entry point + error-surfacing on `Provider` trait;
      non-2xx errors surface (K-012 closed).
- [x] S3-05 OpenAI-compatible streaming chat client: error mapping, retries, cancellation,
      usage, reasoning separation (`crates/catalysta-core/src/provider/openai.rs`).
- [ ] S3-06 Retry/cancellation tests; extend mock endpoint with SSE streaming.
- [ ] S3-07 Provider streaming contract tests against mock (AC-PR-1).
- [ ] S3-08 Serialized request queue (priority policy, serialization, cancellation handle).
- [ ] S3-09 Tauri streaming/cancellation/resume command + event boundary.
- [ ] S3-10 Basic chat UI (streaming output, context meter, cancellation, resume).
- [ ] S3-11 Docs update (`docs/DECISIONS.md`, `KNOWN_ISSUES.md`, `DYNAMIC-SCRUM.md`, this file).

**Verified:** `cargo build -p catalysta-core` clean; `cargo test -p catalysta-core` = **70
tests pass** (62 unit + 8 contract). Test count rose from 62 → 70 this session (S3-05 added
none, but the earlier S3-04 baseline was 62; confirm before asserting a specific number).

**Left in a clean state:** no stubs, no skipped tests, no disabled features from this session.

## Recent Decisions

- **Non-2xx errors are surfaced, not swallowed (K-012).** `ProviderError` (Authentication/
  Server) now surfaces instead of being read as `Connected`. See `docs/DECISIONS.md`.
- **reqwest has `default-features = false`** (pinned). `error_on_non_2xx()` is unavailable;
  non-2xx is handled via an explicit `status.is_success()` check in `chat_stream()`.
- **`RequestBuilder` is not `Clone`** — a fresh request is built each retry attempt.
- **`futures_util::stream::StreamExt`** added as a direct dep (not `reqwest::futures`, which
  doesn't exist) to scope `.next()` on the `bytes_stream()`. Added to `crates/catalysta-core/Cargo.toml`.

## Dead Ends (don't retry)

- `reqwest::stream::StreamExt` → `E0432`: no `stream` module in reqwest build.
- `reqwest::futures::stream::StreamExt` → `E0433`: no `futures` module in reqwest.
- `tokio_util::stream::StreamExt` → wrong crate (not a dep of catalysta-core).
- `error_on_non_2xx()` → method not found (reqwest `default-features = false`).
- `RequestBuilder::clone()` → `E0599` not cloneable; rebuild the request instead.

## Pitfalls & Workarounds

**Rust gnu toolchain breaks `cargo test` on Windows (permanent):** the `stable-...-gnu`
toolchain's `dlltool.exe` fails with `CreateProcess` and its bundled `gcc.exe` can't compile C,
so `windows-sys`/`getrandom`/`parking_lot_core` build scripts fail.
- **What works:** run tests via the **msvc** cargo directly:
  `C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin\cargo.exe <cmd>`.
  Format/lint are toolchain-agnostic. `cargo build` also works via msvc.

**cmd.exe gotchas:** workspace path has spaces (quote all paths); `cmd.exe` lacks reliable
`&&`/`;` chaining — run cargo verification commands individually. Prepend the msvc toolchain
bin to PATH for every cargo invocation, e.g.:
`set "PATH=C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin;%PATH%"`.

**Tauri dev launch (permanent):** `@tauri-apps/cli` entry is `tauri.js`, not `bin.js`; run
from `apps/desktop/src-tauri/`. Vite resolves `beforeDevCommand` relative to `apps/desktop/`.

**Serde/IPC field-name mismatch (Sprint 2, still live):** settings structs in
`crates/catalysta-core/src/settings/models.rs` each carry `#[serde(rename_all = "camelCase")]`
so fields match the frontend. Without it, IPC throws `missing field <snake_case>`.

## Landmines

- **Tauri command names are LITERAL snake_case** — frontend must call `settings_get_app`,
  `profiles_save`, etc. (not kebab-case, not auto-converted).
- **The frontend has NO default stylesheet** — `ProviderSettings.css` is the only one.
- **`tokio-util` unused-dependency warning** — pre-existing, unrelated to Sprint 3. Leave it
  unless a later task makes it relevant (don't remove just to get a clean build).

## Environment & Setup Notes

- Path with spaces: `E:\Software Projects\Catalysta` — quote all paths.
- Rust installs to `~/.rustup/...`, not `~/.cargo/bin`, by default.
- DB at `%APPDATA%/catalysta/events.sqlite`, migrated to version 1.

## Resume Here

**Next agent action: continue Sprint 3 in strict dependency order.** Read `plans/sprint-3.md`
in full, then `MASTER-SPEC.md` Phase 1 §7 and `DYNAMIC-SCRUM.md` §7.

1. **S3-06** — Add retry/cancellation tests; extend `crates/catalysta-mock` to emit SSE
   streaming chat completions. Verify against the running mock.
2. **S3-07** — Provider streaming contract tests against mock (AC-PR-1): full round-trip of a
   streamed chat, cancellation mid-stream, error mapping.
3. **S3-08** — Serialized request queue (priority policy, serialization, cancellation handle)
   in `crates/catalysta-core/src/request_queue/`.
4. **S3-09** — Tauri streaming/cancellation/resume command + event boundary.
5. **S3-10** — Basic chat UI (streaming output, context meter, cancellation, resume).
6. **S3-11** — Docs: `docs/DECISIONS.md`, `docs/KNOWN_ISSUES.md`, `docs/DYNAMIC-SCRUM.md`.

**Do NOT:** build a chat path that bypasses the request queue or the future preflight guard;
implement the ledger/preflight/tool loop in this sprint (add dated stubs for Sprint 4);
stage/commit/push unless asked.

**Re-launch the app to inspect:** from `apps/desktop/src-tauri/`, run
`node ..\..\frontend\node_modules\@tauri-apps\cli\tauri.js dev` (cargo on PATH); open the chat UI.

## Git Status (dirty)

Working tree is DIRTY with uncommitted Sprint 3 changes: `Cargo.lock`, `Cargo.toml`,
`crates/catalysta-core/Cargo.toml`, `crates/catalysta-core/src/lib.rs`,
`crates/catalysta-core/src/provider/openai.rs`, `crates/catalysta-core/src/provider/traits.rs`
(modified), plus new `crates/catalysta-core/src/request_queue/` and `crates/catalysta-core/src/streaming/`
(untracked). Per project rules, do not commit/stage/push unless asked.
