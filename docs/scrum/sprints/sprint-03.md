# Sprint 3 — Streaming Chat & Request Queue (Overview)

| Field | Value |
|---|---|
| Branch | `feature/sprint-3` (style-guide §2.2 `feature/` prefix; matches existing repo convention `feature/sprint-1`) |
| Sprint | 3 |
| Duration (proposed) | 2 weeks (confirm with Product Owner) |
| State | **Gated — awaiting explicit PO authorization.** This document is a plan, not a commit trigger. |
| Sprint Goal | Deliver streaming OpenAI-compatible chat transport, provider error mapping and retries, a serialized request queue, and the initial chat UI with streaming output, cancellation, and conversation resume. This is the first slice of Phase 1 (Model layer, ledger, preflight guard). |
| Selected PBIs | PB-010 (streaming chat transport, cancellation, error mapping, retries), PB-013 (serialized request queue), PB-014 (basic chat UI) |
| Deferred PBIs | PB-011 (ledger + working-context view), PB-012 (token estimation, reservation, calibration, preflight guard) — each a 13-point epic; carried to Sprint 4 |
| Traceability | `MASTER-SPEC.md` Phase 1 §7; ARCH-1–7; PR-1, PR-8, PR-9; DA-1; TI-1 |
| DoD | See `DYNAMIC-SCRUM.md` §4 and `verification-acceptance.md` |

> **Scope decision note:** One 13-point epic (PB-012) carries the preflight guard, which the spec mandates before the first real request. Pulling it into this sprint would leave the streaming/chat path without its guard — a spec violation. The request queue (PB-013) is deliberately designed as the architectural seam where the preflight guard drops in during Sprint 4. See "Architectural constraints" and "Next sprint preview".

## Why this sprint

Sprint 2 established the provider abstraction, normalized data contracts, and a deterministic mock endpoint. Sprint 3 is the first Phase 1 increment: it makes the application actually *chat* with a model over a streaming transport, route every request through a single serialized queue, and expose that in the UI.

This sprint delivers the foundation for the chat experience:

```text
[React chat UI]
       │
       ▼
[Tauri adapter]        ← streaming + cancellation events
       │
       ▼
[Rust request pipeline]
       │
       ├──▶ [Request queue]        (PB-013: serialized, priority-ordered)
       │          │
       │          ▼
       │     [Provider chat entry point]   (PB-010: streaming SSE, error mapping, retries, cancellation)
       │          │
       │          ▼
       │     [Normalized streaming events]
       │
       └──▶ [Persistence: ledger + conversation]  ← deferred to Sprint 4
```

The purpose is to prove a complete streaming chat path end-to-end against the mock and LM Studio. The normalized internal data model from Sprint 2 is consumed here, and the request queue establishes the single-pipeline boundary (ARCH-7) the preflight guard will enforce next sprint.

This sprint does **not** implement the context ledger, token estimation, preflight guard, or tool-calling loop. Those remain in the Product Backlog and are carried to Sprint 4.

## Ordering and dependencies

Work in this strict dependency order. Each foundational task must build and pass its tests before dependent work begins.

```text
S3-01 (inspect repo, current state)
       │
       ▼
S3-02 (async/streaming approach decision)
       │
       ▼
S3-03 (SSE streaming parser) ───────────────┐
       │                                    │
       ▼                                    ▼
S3-04 (chat-completion entry point         S3-06 (mock SSE streaming)
        + error mapping +                 ────────────────▶
        normalization)                          S3-07 (provider streaming
       │                              contract tests → AC-PR-1)
       ▼
S3-05 (retry/backoff)
       │
       ▼
S3-07 (provider streaming contract tests → AC-PR-1)
       │
       ▼
S3-08 (serialized request queue)   ← architectural seam for Sprint 4 preflight
       │
       ▼
S3-09 (Tauri command/event boundary for streaming)
       │
       ▼
S3-10 (chat UI with streaming output, cancellation, resume)
       │
       ▼
S3-11 (docs)
```

- S3-01 (inspection) is the prerequisite for everything.
- S3-02 (async/streaming approach) resolves the known K-012 trait gap and the sync-core streaming strategy before code is written.
- S3-03 (SSE parser) is the transport primitive S3-04 and S3-06 depend on.
- S3-04 (chat-completion entry point + error mapping) fixes K-012 and produces the normalized response S3-07 tests.
- S3-05 (retry/backoff) builds on the streaming client.
- S3-06 (mock SSE streaming) must be ready before S3-07 can run contract tests.
- S3-07 (provider streaming contract tests) is the AC-PR-1 acceptance gate.
- S3-08 (request queue) is independent of streaming but must exist before S3-09/03-10 wire it into the UI.
- S3-09 (Tauri boundary) exposes streaming + cancellation events to the frontend.
- S3-10 (chat UI) consumes S3-04/07/08/09.
- S3-11 (docs) is the final reconciliation pass.

## Files this sprint creates / changes

The agent must inspect the existing repository and Sprint 1/2 implementation before changing anything. The following represents the expected logical organization, not a requirement to create every file exactly as shown.

All Rust business logic belongs in the existing core crate. Tauri remains a thin adapter, and React remains a presentation layer.

```text
crates/
└── catalysta-core/
    └── src/
        ├── provider/
        │   ├── traits.rs          # ADD chat-completion entry point + error-surfacing method (fixes K-012)
        │   ├── openai.rs          # SSE streaming, error mapping, retries, cancellation, normalization
        │   ├── errors.rs          # ProviderError variants for non-2xx (Authentication/RateLimit/Server)
        │   └── mod.rs
        │
        ├── streaming/             # NEW module: SSE parsing + chat transport
        │   └── mod.rs             # StreamingChatEvent, SSE line parser, buffer management
        │
        ├── request_queue/         # NEW module: serialized request pipeline
        │   └── mod.rs             # QueueEntry, priority policy, serialization, cancellation handle
        │
        └── conversation/
            └── models.rs          # consume/extend normalized types; usage parsing, reasoning separation
        │
        └── conversation/
            └── ledger.rs          # DEFERRED — stub with a dated note (Sprint 4)

apps/
└── desktop/
    ├── src-tauri/
    │   └── src/
    │       └── tauri_app.rs       # NEW chat command + streaming/cancellation event emission
    │
    └── frontend/
        └── src/
            ├── components/
            │   └── chat/          # NEW chat UI (streaming output, context meter, cancel, resume)
            └── ...
```

The mock endpoint (`crates/catalysta-mock/`) must gain SSE streaming support (S3-06). It stays a standalone runnable server so provider-contract tests can run against it; production code must not depend on mock-server code.

## Dependencies and environment changes

- **reqwest SSE transport.** `reqwest` is already a shared dependency with `default-features = false, features = ["rustls-tls", "json"]`. Streaming requires consuming the response body as a stream. Confirm the current `reqwest` build can yield a byte stream (chunked body) without pulling in `stream`-only features that break the pinned toolchain; if a feature flag is required, surface it to the Product Owner rather than silently changing dependency versions.
- **Async in a synchronous core.** The core is synchronous; providers drive `reqwest` through an internal `tokio::Runtime::block_on` (already the established pattern in `openai.rs`). Streaming must remain object-safe (`dyn Provider`) — the streaming loop runs inside `block_on` on the provider side, not in the frontend or Tauri adapter.
- **K-012 trait gap (must fix first).** The `Provider` trait currently has no chat-completion entry point and cannot surface `ProviderError` for non-2xx responses. `reqwest` is built without `error_on_non_2xx`, so non-2xx bodies are read as `Ok`. This sprint adds a chat-completion entry point / error-surfacing method to the trait and enables non-2xx error handling so `ProviderError` (Authentication/Server) surfaces instead of being read as `Connected`.
- **Mock endpoint streaming.** The mock must emit SSE-formatted `data:` lines ending in `[DONE]` so streaming contract tests are deterministic.
- **Persistence seam.** The request queue may persist queue state; extend the existing SQLite/WAL foundation rather than introducing a second persistence system. If ledger persistence is needed, do not implement it in this sprint (deferred).
- **Confirm toolchain compatibility.** The workspace pins `rust-version = "1.80"` and `edition = "2021"`. If streaming deps require a newer `rust-version`, surface it to the Product Owner rather than silently bumping (material change).

## Architectural constraints (must not violate)

- **ARCH-1–5:** The Rust core remains independent of Tauri and the webview. The frontend communicates through the command/event API. The core owns application state.
- **ARCH-7:** Every model request must pass through the single request pipeline and queue. Do not create a direct frontend-to-provider request path. The queue is the seam where the preflight guard (Sprint 4) will sit.
- **Provider abstraction:** Core logic depends on a provider trait, not directly on the OpenAI-compatible implementation or LM Studio. Streaming must remain object-safe.
- **API normalization:** Provider-specific streaming chunks must be translated into internal Catalysta types at the provider boundary.
- **No LM Studio coupling:** LM Studio is a reference endpoint, not a special case.
- **Streaming transport contract:** Consume `data:` lines, buffer incomplete lines, keep the `[DONE]` sentinel, and preserve token ordering. Do not assume every endpoint implements identical optional streaming features.
- **Cancellation:** Streaming must be cancellable with sub-second responsiveness; the queue must support cancelling an in-flight entry without corrupting the queue.
- **Retry/backoff:** Retries must honor `Retry-After` and use exponential backoff with jitter; never retry non-recoverable errors (e.g. 401).
- **Secret handling:** API keys and credentials must never appear in logs, error messages, or diagnostic output.
- **No premature ledger:** Do not implement the context ledger or preflight guard in this sprint. Add stubs with dated notes for Sprint 4.
- **No premature tool loop:** Do not implement the agent tool-calling loop, permissions system, editor, terminal, or advanced context manager in this sprint.
- **Do not introduce a broad crate hierarchy prematurely.** Extend existing boundaries where possible.
- **LF line endings** everywhere (`rustfmt.toml` sets `newline_style = "Unix"`; `.gitattributes` forces LF).
- **`clippy -D warnings` and `cargo fmt --check` must stay clean.**
- **Never stage, commit, or push** unless explicitly asked.

## Definition of Done (per PBI)

Each PBI is Done when its acceptance criteria are satisfied, automated tests are added and pass, formatting/linting/build checks pass, documentation is updated, and the implementation is integrated into the working branch without being staged or committed by an agent.

Streaming-provider work must include tests that exercise both successful streaming behavior and failure conditions (auth errors, server errors, malformed SSE, cancellation, retries). Do not mark streaming complete merely because a request returned `Ok`; the streamed content must be correctly buffered, normalized, and delivered in order.

## Verification commands (run after each PBI)

Rust (from workspace root; quote paths due to spaces; run individually — `cmd.exe` lacks reliable `&&` chaining):

```bat
cd "e:\Software Projects\Catalysta"
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --workspace
```

> **Toolchain note:** run `cargo test` via the **msvc** toolchain directly (the gnu toolchain's `dlltool.exe` breaks C build scripts for `windows-sys`/`getrandom`/`parking_lot_core`):
> `C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin\cargo.exe test --workspace`

Frontend (from `apps/desktop/frontend`):

```bat
cd "e:\Software Projects\Catalysta\apps\desktop\frontend"
npm ci
npm run typecheck
npm run lint
npm run format:check
npm run test
npm run build
```

Tauri app launch (Windows, dev mode):

```bat
cd "e:\Software Projects\Catalysta\apps\desktop"
npm run tauri dev
```

> **Note:** Reuse the existing Sprint 1/2 build and verification setup. Do not modify working scripts or dependencies without a demonstrated need. If a required command is missing, add it consistently with existing conventions and document it.

## Acceptance summary

Sprint 3 is successful when all of the following are demonstrated:

1. The application streams chat completions from the OpenAI-compatible provider using `data:`-line buffering that preserves token order and recognizes the `[DONE]` sentinel.
2. Streaming is cancellable with sub-second responsiveness, and cancelling an in-flight request does not corrupt the request queue.
3. Non-2xx responses (401, 503, etc.) surface as `ProviderError` through the trait; the mock's `--fail-auth`/`--fail-models` error paths are exercised by tests.
4. Transient failures are retried with exponential backoff and jitter honoring `Retry-After`; non-recoverable errors are not retried.
5. All model requests pass through a single serialized request queue with a defined priority policy (ARCH-7).
6. The chat UI streams output live, shows a context meter, supports cancellation, and resumes a persisted conversation.
7. Provider streaming contract tests pass against the mock (AC-PR-1).
8. Automated tests cover streaming success/failure, error mapping, retries, cancellation, queue ordering, and normalized data conversion.
9. No API keys, credentials, or other secrets are exposed in logs or diagnostics.
10. The application still builds and launches on Windows, and Sprint 1/2 functionality remains intact.
11. `MASTER-SPEC.md` remains authoritative; any architectural discrepancy is recorded for Product Owner review.

**Explicitly NOT delivered (carried to Sprint 4):** immutable context ledger + working-context view (PB-011), token estimation/calibration/output-reasoning reservation, and the preflight guard (PB-012). The request queue is built to accept the preflight guard as the next increment.

## Sprint Backlog

The following tasks implement the selected Product Backlog Items. The agent should inspect the repository first, refine task boundaries if necessary, and update this table as work progresses.

| ID | Task | PBI | Expected outcome / acceptance evidence | Status |
|---|---|---|---|---|
| S3-01 | Inspect Sprint 1/2 implementation, current repository state, provider trait shape, mock capabilities, and existing command/event contracts | All | Short assessment identifies reusable code, the K-012 trait gap, streaming transport requirements, and any conflicts with `MASTER-SPEC.md`; no existing work is overwritten | Pending |
| S3-01a | Confirm the async/streaming dependency surface and toolchain fit | PB-010, PB-013 | Verify the synchronous core can stream via `tokio::Runtime::block_on` while keeping the trait object-safe; confirm `reqwest` current build yields a byte stream under the pinned `rust-version = "1.80"`; record whether any new feature flag or toolchain bump is required (material change → PO sign-off) | Pending |
| S3-02 | Design and implement the SSE streaming parser (buffering, incomplete-line retention, `[DONE]` sentinel) | PB-010 | `StreamingChatEvent` type and SSE line parser are unit-tested for correct buffering and token ordering across chunk boundaries | Pending |
| S3-03 | Fix K-012: add a chat-completion entry point and error-surfacing method to the `Provider` trait; enable non-2xx error handling | PB-010 | Trait gains a streaming chat entry point that returns `Result<NormalizedResponse, ProviderError>`; `reqwest` surfaces non-2xx as `ProviderError`; object safety preserved | Pending |
| S3-04 | Implement the OpenAI-compatible streaming chat client (error mapping, retries/backoff, cancellation, usage parsing, reasoning separation) | PB-010 | Streaming chat maps errors, retries transient failures with jitter honoring `Retry-After`, cancels in-flight requests, and normalizes message/tool_calls/usage/reasoning | Pending |
| S3-05 | Add retry/backoff and cancellation tests for the streaming client | PB-010 | Tests cover retry with backoff/jitter, `Retry-After` honoring, and non-retryable error handling | Pending |
| S3-06 | Extend the mock endpoint with SSE streaming support (deterministic `data:` lines + `[DONE]`) | PB-010 | Mock can stream a chat completion deterministically for contract tests | Pending |
| S3-07 | Add provider streaming contract tests against the mock (AC-PR-1) | PB-010 | Contract tests cover streaming, usage parsing, reasoning separation, error mapping, retries, and cancellation (< 1 s) against the mock | Pending |
| S3-08 | Design and implement the serialized request queue (priority policy, serialization, cancellation handle) | PB-013 | All requests serialize through the queue; priority ordering is tested; cancelling an in-flight entry does not corrupt the queue; queue is the documented seam for the Sprint 4 preflight guard | Pending |
| S3-09 | Expose chat streaming, cancellation, and resume through the Tauri command/event boundary | PB-010, PB-013, PB-014 | Frontend receives streamed events, cancellation status, and can resume a conversation without owning persistence | Pending |
| S3-10 | Build the basic chat UI (streaming output, context meter, cancellation, conversation resume) | PB-014 | UI streams output live, shows context usage, supports cancel, and resumes a persisted conversation | Pending |
| S3-11 | Update project context, architecture, decisions, known issues, and Scrum documentation | All | `PROJECT_CONTEXT.md`, `DECISIONS.md`, `KNOWN_ISSUES.md`, `DYNAMIC-SCRUM.md`, and `MASTER-SPEC.md` (if a requirement changes) reflect the implementation; ledger/preflight explicitly marked deferred to Sprint 4 | Pending |

## Sprint 3 implementation constraints

- Inspect the repository and existing Sprint 1/2 implementation before changing anything.
- Preserve the existing SQLite/WAL migration conventions. Do not recreate or drop the database; any new tables must be a forward migration that preserves existing rows.
- Do not create a second settings, persistence, or request-pipeline system if the existing architecture can support the feature.
- Keep provider-specific HTTP and JSON handling inside the provider implementation.
- Keep all provider-facing data normalized before it reaches application-level services.
- Keep streaming object-safe on the `Provider` trait; the streaming loop runs on the provider side inside `block_on`, not in the frontend or Tauri adapter.
- Do not implement the context ledger, token estimation, preflight guard, or tool-calling loop in this sprint. Add dated stubs for Sprint 4.
- Do not build a chat path that bypasses the request queue and the future preflight guard.
- Do not expose credentials through frontend diagnostics, Rust logs, errors, or test output.
- Do not assume all OpenAI-compatible endpoints implement identical optional streaming features.
- Do not silently expand the sprint if implementation reveals additional requirements. Add them to the Product Backlog and assess their priority.
- Do not stage or commit files.

## Sprint Review

**Review date:** 2026-12-10 (on `feature/sprint-3` at `f38fde0`, PR 4 open; fixes below applied the same day)

**Increment reviewed:** PB-010 (13), PB-013 (8), PB-014 (13): 34 points, against 29 in Sprint 2. The sprint was delivered 2026-12-01 and then reopened for close-out (`DYNAMIC-SCRUM.md` §7a.1).

**Demonstration checklist**

- [ ] Launch the application and open the chat interface. *Not demonstrated in the review; the desktop binary builds.*
- [x] Live streaming output against the mock endpoint. *Shown by provider-contract tests.*
- [x] Cancellation of an in-flight streamed response. *Contract tests, now held to < 1 s.*
- [x] The mock's error paths (auth and server failures). *Contract tests.*
- [x] Conversation resume. *Resume test restores user and assistant turns (S3-15); not demonstrated in the UI.*
- [x] Rust and frontend verification commands. *All green (see below).*
- [ ] Confirm Sprint 1/2 functionality remains operational. *The tests pass; the app was not launched.*

**Acceptance criteria at review time (before fixes)**

| # | Criterion | Finding |
|---|---|---|
| 1 | SSE buffering, token order, `[DONE]` | Met |
| 2 | Sub-second cancel; queue not corrupted | **Not met.** Retry waits ignored cancel (a `Retry-After: 60` blocked it for a minute). Waiting chats raced for the slot, so the running chat could differ from the entry recorded as in flight and become uncancellable |
| 3 | Non-2xx as `ProviderError` | Met (K-012 resolved) |
| 4 | Backoff, jitter, `Retry-After`, no retry on 401 | Met, but `Retry-After` was uncapped |
| 5 | Single serialized queue (ARCH-7) | Structurally met; order not guaranteed (see 2) |
| 6 | Chat UI: streaming, meter, cancel, resume | Met in code |
| 7 | AC-PR-1 contract tests | **Partial.** Streamed `tool_calls` were never parsed; the cancel test allowed 2 s against the spec's < 1 s, without a Decisions Log entry |
| 8 | Test coverage | Met apart from tool calls and the queue race |
| 9 | No secrets in logs | Met. Error messages carry the raw response body |
| 10 | Builds; Sprint 1/2 intact | Met in build and tests |
| 11 | MASTER-SPEC authoritative | See 7 |

**Fixes applied after the review (2026-12-10, D-028)**

- S3-19: streamed tool calls (single, parallel, partial JSON) are assembled and normalized; the mock streams them with `--tool-calls`.
- S3-20: a chat waits with `RequestQueue::wait_for_turn(id)`, which promotes only its own entry (FIFO within a priority) and returns at once if it was cancelled while waiting.
- S3-21: retry waits check for cancellation every 50 ms; a `Retry-After` over 30 s surfaces the error; the cancel test is held to < 1 s; the mock gains `--retry-after`.
- S3-22: removed the unused `tokio-util` workspace dependency.
- Found K-019: `cargo test` alone runs the contract tests against a stale mock binary; run `cargo build --workspace` first.

**Verification after fixes:** `cargo fmt --check` and `clippy -D warnings` clean on rustc 1.100.1 (msvc). 114 Rust tests pass: 88 core unit, 16 provider contract, 10 mock. The frontend is unchanged; at review time typecheck, lint, format, 18 tests, and build were green.

**Still open**

- S3-16: the live smoke test AC-PR-2 (chat, tool-call round trip, cancel) on a real model server. Needs the PO or a session with the server running.
- S3-18: merge PR 4 into `main`.

**Outcome:** PB-013 and PB-014 accepted. PB-010 accepted once S3-16 is recorded, since the live tool-call round trip is the one AC-PR-2 path not yet exercised. Sprint 3 closes when PR 4 merges.

**Deferred to Sprint 4 (documented at planning):** immutable context ledger + working-context view (PB-011), token estimation/calibration/output-reasoning reservation, and the preflight guard (PB-012). The request queue (S3-08) is built to accept the preflight guard as the next increment.

## Risks

| ID | Risk | Mitigation |
|---|---|---|
| R-017 | Streaming in a synchronous core could block the UI thread | Keep streaming loops on the provider side inside `tokio::Runtime::block_on`; the queue and UI stay responsive |
| R-018 | reqwest build may need a feature flag or newer toolchain for streaming | Confirm under the pinned `rust-version = "1.80"` before coding; surface any required bump to the PO as a material change |
| R-019 | K-012 trait change could break object safety or existing callers | Keep the trait `dyn`-compatible; add the chat entry point and update all callers; test object safety explicitly |
| R-020 | SSE parsing could mishandle partial chunks or token ordering | Unit-test the parser across chunk boundaries; buffer incomplete lines and preserve order |
| R-021 | Cancellation could corrupt the request queue | Model cancellation as a per-entry handle; verify queue integrity after cancel in tests |
| R-022 | Retries could mask real errors or exceed rate limits | Honor `Retry-After`, use exponential backoff with jitter, and skip non-retryable errors (e.g. 401) |
| R-023 | Mock could become coupled to production streaming code | Keep mock streaming in test support; do not introduce a production dependency on mock code |
| R-024 | Scope creep into ledger/preflight could violate the spec's "guard before first request" ordering | Keep ledger/preflight as dated stubs; the queue is the designated seam for the guard in Sprint 4 |
| R-025 | Existing Sprint 1/2 implementation may differ from planning assumptions | Inspect actual code and reconcile this plan before implementation |
| R-026 | Frontend has no default stylesheet; chat UI styling must be added consistently | Add chat UI styling to the existing stylesheet convention (e.g. `ProviderSettings.css`-style approach), not inline styles |

## Documentation updates required as work proceeds

- `DYNAMIC-SCRUM.md` — update PB-010, PB-013, PB-014 statuses, Sprint Backlog task statuses, and dated checkpoint notes.
- `PROJECT_CONTEXT.md` — document the streaming transport, request queue, K-012 resolution, and verified build/test commands.
- `docs/ARCHITECTURE.md` — update the provider boundary, streaming transport, and request-queue pipeline if introduced or changed.
- `docs/DECISIONS.md` — record streaming approach, retry/backoff policy, queue priority policy, and credential-handling decisions.
- `docs/KNOWN_ISSUES.md` — record unsupported endpoint streaming behavior, capability metadata limitations, and the deferred ledger/preflight (dated to Sprint 4).
- `MASTER-SPEC.md` — update only if an actual requirement or architectural decision changes; do not silently diverge from it.

## Next sprint preview

The expected next increment is **Context Ledger & Preflight Guard** (PB-011, PB-012).

It should build on this sprint's streaming transport and request queue to deliver:

- Immutable conversation ledger and computed working-context view.
- Token estimation, calibration, and output/reasoning reservation.
- The preflight guard (`estimate + R ≤ W`) that runs inside the request queue built in S3-08 — the exact seam this sprint established.
- Zero-overflow guarantee before the first real chat request is sent.

**The preflight guard must be implemented before the first real chat request is sent.** Do not create a temporary chat implementation that bypasses it. This sprint's queue is designed so the guard drops in cleanly next sprint without a rework.

---

_The section below was in `docs/DYNAMIC-SCRUM.md` until 2026-12-24 (Sprint 08, B-002). It is unchanged except for links._

## 7a. Sprint 3 — Streaming chat and request queue (summary)

Added 2026-12-09; the detailed plan is [`plans/sprint-3.md`](sprint-03.md) and the session record is in `PROJECT_CONTEXT.md`.

| Field | Value |
|---|---|
| Sprint | 3 (Phase 1) |
| State | **Reopened 2026-12-09 for close-out.** Implemented and verified 2026-12-01 (82 Rust tests; frontend green), committed on `feature/sprint-3` (`0e76406`), but never merged: no pull request exists for it, and PR 3 targets `feature/sprint-3`, not `main`. Re-run 2026-12-09 (msvc, rustc 1.100.1, with the uncommitted SSE change in the tree): **93 Rust tests pass**; `cargo fmt --check` **fails** (`request_queue/mod.rs`, `provider/openai.rs`); `clippy -D warnings` **fails** (one `question_mark` lint in the uncommitted `streaming/mod.rs` change). Frontend gates not re-run |
| Selected PBIs | PB-010, PB-013, PB-014 (34 points) |
| Delivered | SSE streaming transport with cancellation, error mapping, and retries; serialized request queue with priority and cancellation; Tauri streaming/cancel/resume boundary; basic chat UI with context meter |
| Known gaps found later | Resume restores assistant turns only; the frontend owns the history (K-015). Streamed usage is not requested (K-016). The live LM Studio smoke test (AC-PR-2) is not recorded, and an uncommitted SSE-parser fix suggests a live server sent lines the mock never sends (K-017) |

### 7a.1 Sprint 3 close-out (before Sprint 4)

| ID | Task | Evidence of done | Status |
|---|---|---|---|
| S3-12 | Finish the uncommitted SSE parser fix: resolve the clippy `question_mark` lint, demote the per-stream `warn!` in `openai.rs` to `debug!`, and commit it | Its 3 new tests pass (they did on 2026-12-09); clippy clean | Done 2026-12-09 |
| S3-13 | Make `cargo fmt --check` pass and pin the toolchain to an exact version in `rust-toolchain.toml` so formatting and lints cannot drift (K-018) | `fmt --check` clean on the pinned version | Done 2026-12-09 (pinned `1.100.1`) |
| S3-14 | Mock SSE fidelity: emit comment/keep-alive lines and `event:`/`id:`/`retry:` fields (K-017) | A provider-contract test streams them through the mock | Done 2026-12-09 |
| S3-15 | Persist user messages so resume restores the whole conversation (minimal K-015 fix; core-owned history stays in PB-011) | A resume test restores user and assistant turns in order | Done 2026-12-09 |
| S3-16 | Run and record the live smoke test AC-PR-2 (chat, tool-call round trip, cancel) on Tiel Coder 35B-A3B via Polystrata, and on LM Studio if available | Results recorded in `docs/` | Done 2026-12-10: the PO reported running the live smoke test; detailed results were not given for the record |
| S3-17 | Re-run every gate (Rust fmt/clippy/test; frontend typecheck/lint/format/test/build) and record the results | All green, recorded | Done 2026-12-09: Rust fmt/clippy clean; 97 Rust tests pass; frontend typecheck/lint/format/test (13)/build green |
| S3-19 | Sprint review fix: parse streamed `tool_calls` (single, parallel, partial JSON); the mock gains `--tool-calls` | Unit tests and a provider-contract test against the mock | Done 2026-12-10 |
| S3-20 | Sprint review fix: chats take their own turn in the queue (`wait_for_turn`), FIFO within a priority, and stay cancellable | Queue tests with five concurrent waiters and a cancel-while-waiting case | Done 2026-12-10 |
| S3-21 | Sprint review fix: retry waits are cancellable; `Retry-After` capped at 30 s; cancel test tightened from 2 s to < 1 s; the mock gains `--retry-after` | Contract tests for cancel during a `Retry-After` wait and for an over-cap `Retry-After` | Done 2026-12-10 |
| S3-22 | Remove the unused `tokio-util` workspace dependency | No manifest warning | Done 2026-12-10 |
| S3-18 | Open a pull request from `feature/sprint-3` to `main` (PR 3 was already merged into `feature/sprint-3`, so it needs no retarget) | Sprint 3 on `main` | Done 2026-12-10: PR 4 merged to `main` |
