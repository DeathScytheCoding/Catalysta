# Sprint 4 — Context Core I: Ledger, Preflight Guard, Credentials (Plan)

| Field | Value |
|---|---|
| Branch | `feature/sprint-4` |
| Sprint | 4 |
| State | **Done: merged to `main` through PR 5 on 2026-12-11** after the review fixes (D-038 to D-040). Implemented 2026-12-10. Authorized and plan approved by the PO on 2026-12-10 (S4-Q1–Q6 accepted as recommended, D-029) |
| Sprint Goal | Every chat request is built by the core from an immutable ledger and passes a preflight guard that never sends an over-limit request; the frontend stops owning conversation state; API keys live in the OS credential store |
| Selected PBIs | PB-011 (ledger and working-context view, 13), PB-012 (token estimation, reservation, calibration, preflight guard, 13), PB-042 (keyring, 3): **29 points**, against observed velocity of 29 (S2) and 34 (S3) |
| Traceability | `MASTER-SPEC.md` CX-1, CX-2, CX-6, CX-8, CX-9, PR-7, PR-10, PR-11, PR-12, ARCH-2, ARCH-7, CH-4, DA-1, DA-5; AC-CX-1, AC-CX-4, AC-CX-10; K-009, K-015, K-016 |
| Not in this sprint | Truncation (PB-020, S6), compaction (PB-022, S6), folding and branches (PB-021, S7), the tool loop (PB-015, S5). The escalation ladder therefore has no rungs yet: when the guard fails, the turn is aborted with an actionable error (the last step of `CX-8`) |

## Why this sprint

Sprint 3 delivered a streaming chat path, but the frontend owns the conversation (it sends the whole history on every turn), nothing estimates tokens, and nothing stops a request that exceeds the model's window. The spec requires the guard before every request (`ARCH-7`, `CX-8`) and the core to own state (`ARCH-2`). Every later context feature (truncation, folding, compaction, the EXP-1 arms) operates on the ledger and view built here, so this sprint is the foundation of the product's differentiator.

```text
[Chat UI] ── chat_send(conversation_id, text) ──▶ [Tauri adapter]
                                                       │
                                                       ▼
[Core] append user item to ledger ─▶ compute working-context view (CX-1, CX-9, PR-7)
                                                       │
                                                       ▼
                                  [Request queue] ─▶ [Preflight guard] estimate ≤ InputBudget ?
                                                       │ yes                  │ no
                                                       ▼                      ▼
                                              [Provider.chat]         abort turn, actionable error
                                                       │                (request never sent)
                                                       ▼
                         append assistant + reasoning items; record usage; update calibration (PR-10)
```

## Proposed design (for PO review)

**Ledger (`CX-1`).** New core module `context/` with `LedgerItem { id, conversation_id, run_id, kind, role, content, token_estimate, provenance, refs, branch_id, created_at }`. Kinds this sprint: `user_message`, `assistant_message`, `reasoning`, `system`, `usage_report`. Append-only: the store trait has no update or delete. Tool-call and tool-result kinds are defined in the enum but not produced until PB-015.

**Ledger vs event log (open question in PB-011).** Recommended: the ledger gets its own tables (`conversations`, `ledger_items`, `context_operations`) added by a forward migration to the existing SQLite/WAL database. The event log stays the record of application events (`chat-*`, settings changes). Existing `user`/`assistant` events from Sprint 3 are imported into a default conversation once, by the migration, so resume keeps working.

**Working-context view (`CX-2`, `CX-9`, `PR-7`).** A pure function `view(ledger_items, operations) -> Vec<ViewItem>` with states `live` and `pinned` (other states exist in the type for later sprints). User messages and the system prompt are pinned. Reasoning items are excluded from the view once their turn has completed. `context_operations` is created and written for these state decisions so the audit trail starts now.

**Chat path moves into the core (`ARCH-2`, K-015).** `chat` becomes `chat_send(conversation_id, text)`: the core appends the user item, builds the request from the view, runs it through the queue and guard, and appends the assistant reply. `chat_resume` returns ledger items for a conversation. The frontend keeps only display state.

**Token estimation (`CX-8`).** `tiktoken-rs` (named in the spec's technology table) with `cl100k_base` as the default approximation, plus per-message format overhead. `calibrated = raw × factor`, where `factor` is an exponentially weighted ratio of reported `prompt_tokens` to raw estimate, stored per profile.

**Budget (`CX-6`, `PR-12`).** `InputBudget = (W − R) × (1 − M)`, with `W` the profile's context window, `R = max_output_tokens + reasoning_allowance(level)`, and `M = 10%` by default.

**Guard (`CX-8`).** It runs inside the request pipeline: after a request is dequeued and before `provider.chat`, so no caller can bypass it. If `estimate > InputBudget`, the turn is aborted with an error naming the numbers and what to change. The fixed-overhead warning (35% of `InputBudget`) is shown on profile save.

**Usage (`PR-10`, `PR-11`, K-016).** Requests send `stream_options: {"include_usage": true}`. If a server rejects the field, retry once without it and remember that per profile. A response with no usage is recorded as such, and the guard keeps using the uncalibrated estimate plus margin. When reported `prompt_tokens` is more than 15% below the estimate, a silent-truncation warning event is emitted.

**Server overflow defense (`CX-8`).** An overflow error from the server is parsed, surfaced, and logged as a defect event. The "shrink and retry once" step needs truncation or compaction, so it is deferred to Sprint 6 and recorded in `KNOWN_ISSUES.md`.

**Credentials (`DA-5`, K-009).** A `CredentialStore` trait in the core with a `keyring` backend (Windows Credential Manager) and an in-memory test backend. The profile keeps an opaque reference; the key is written and read only through the store and is never sent to the frontend, logged, or put in an event.

**Mock (for AC-CX-1).** The mock gains `--context-window N` (it rejects over-limit requests with an OpenAI-style overflow error) and reports a deterministic **true** `prompt_tokens` from its own count, with `--token-skew F` to simulate a server whose tokenizer differs from the app's. This makes "0 over-limit requests" measurable against something other than the guard's own estimate.

## Decisions (approved by the PO 2026-12-10, D-029)

| ID | Question | Recommendation |
|---|---|---|
| S4-Q1 | Ledger in its own tables, or ledger items stored as events in the existing log? | Own tables in the same database; the event log stays for app events (above) |
| S4-Q2 | What does the guard do when a profile has no context window set? | Refuse to send, with an error asking for the window. Guessing a default could overflow a small model silently |
| S4-Q3 | Reasoning level (`PR-12`) this sprint? | Add the profile field (off, low, medium, high; default medium) and its `R` allowance. Mapping it to a provider parameter such as `reasoning_effort` waits until a target server is known to accept it |
| S4-Q4 | Multiple conversations (`CH-4`)? | The schema and commands take a `conversation_id`; the UI keeps one current conversation plus a "New conversation" button. A conversation list comes later |
| S4-Q5 | Re-estimate PB-012? | Keep 13, with the server-overflow retry deferred to S6 (above). If the mock work runs long, the soak suite's run length (AC-CX-1's ≥ 300 turns) is the first thing to trim, logged as a decision |
| S4-Q6 | New dependencies `tiktoken-rs` and `keyring` | Approve both. Each is checked against the pinned toolchain (1.100.1) before use; any feature-flag or toolchain change comes back to the PO |

## Sprint Backlog

Work in this order; each task builds and passes its tests before the next starts.

| ID | Task | PBI | Evidence of done | Status |
|---|---|---|---|---|
| S4-01 | Confirm `tiktoken-rs` and `keyring` build on the pinned toolchain (msvc and CI); record sizes and features | PB-012, PB-042 | Both build in CI; findings in `DECISIONS.md` | Done: `tiktoken-rs` 0.7, `keyring` 3 build on 1.100.1 msvc (D-029) |
| S4-02 | `CredentialStore` trait, `keyring` backend, in-memory test backend; profile save/load routes keys through it; redaction test | PB-042 | Round-trip test; a test asserts the key never appears in logs, events, or IPC payloads; K-009 resolved | Done: `credentials.rs`; redaction, round-trip, legacy-migration tests; OS store test runs when available |
| S4-03 | Ledger schema and forward migration (`conversations`, `ledger_items`, `context_operations`), plus a one-time import of Sprint 3 `user`/`assistant` events | PB-011 | Migration test on a copy of a Sprint 3 database: rows preserved, order kept | Done: migration 2; import tested on a temp database (order, reasoning split, runs once). The import runs in the app at startup rather than inside the SQL migration |
| S4-04 | Ledger store: append-only API, content hashes, no update or delete | PB-011 | Unit tests; a test proves hashes are unchanged after appends (start of AC-CX-3) | Done: triggers reject UPDATE/DELETE; hash-stability test |
| S4-05 | Working-context view: pinned user and system items, reasoning excluded after its turn, operations recorded | PB-011 | Property tests: every pinned item is in every view (AC-CX-4); reasoning never in a later turn's view | Done: pinned-survival property test (AC-CX-4); reasoning dropped by a recorded operation |
| S4-06 | Token estimator: tokenizer, message overhead, calibration factor (EWMA) persisted per profile | PB-012 | Unit tests; calibration converges on a skewed mock to ≤ 5% median error (AC-CX-10 on the mock) | Done: soak shows median estimate error 0.1–0.3%, p95 ≤ 4% on skewed mocks (AC-CX-10, mock) |
| S4-07 | Budget and reservation: `InputBudget`, `R` with reasoning allowance, margin; profile fields and migration | PB-012 | Unit tests over the formula and edge cases (no window, R ≥ W) | Done: `budget.rs` with tests (formula, no window, R ≥ W, warnings) |
| S4-08 | Preflight guard inside the request pipeline; abort with an actionable error; fixed-overhead warning | PB-012 | Tests: an over-budget request is never sent (the mock sees zero requests); the error text names the numbers | Done: guard in `run_turn`; refused requests reach neither the server nor the ledger (pipeline tests) |
| S4-09 | Streamed usage: `include_usage`, fallback when rejected, no-usage recording, silent-truncation warning | PB-012 | Contract tests against the mock for each case; K-016 resolved | Done: contract tests for usage on request, `stream_options` fallback, overflow mapping |
| S4-10 | Mock: `--context-window`, true `prompt_tokens`, `--token-skew`, overflow error body | PB-012 | Mock unit tests; contract test for the overflow error mapping | Done: mock flags and unit tests |
| S4-11 | Move the chat path into the core: `chat_send(conversation_id, text)`, resume from the ledger, new conversation | PB-011 | Core tests for send and resume; the Tauri command no longer accepts a message history | Done: `chat_send`, `chat_resume(conversationId)`, conversations, `context_usage` |
| S4-12 | Frontend: send only the new message, render from ledger items, show guard and truncation warnings, context meter from the core's view estimate | PB-011, PB-012 | Frontend tests; typecheck, lint, format, build | Done: Chat and ProviderSettings updated (API key, reasoning level, warnings, meter, refusals); 23 frontend tests at implementation, 41 after the review fixes |
| S4-13 | Zero-overflow soak (AC-CX-1, reduced): ≥ 3 window tiers × ≥ 5 seeds × scripted turns against the skewed mock, including wrong usage and no usage | PB-012 | Soak test in CI: 0 requests with true tokens + R > W; 0 sent with estimate > InputBudget; 0 server overflow errors | Done: `tests/context_soak.rs`, 14 runs × 300 turns, 0 overflows (D-030); widened after review to 26 runs, 0 overflows, 0 truncation warnings (D-040) |
| S4-14 | Docs: `PROJECT_CONTEXT.md`, `DECISIONS.md` (S4-Q1–Q6 and any new decisions), `KNOWN_ISSUES.md` (overflow retry deferred), `DYNAMIC-SCRUM.md` statuses | All | Docs match the code | Done: this plan, `DECISIONS.md` D-029/D-030, `KNOWN_ISSUES.md`, `DYNAMIC-SCRUM.md`, `PROJECT_CONTEXT.md` |

## Acceptance summary

Sprint 4 is successful when:

1. Every chat request is built by the core from the working-context view of an append-only ledger. The frontend sends only the new message (`ARCH-2`, `CX-1`).
2. Resume restores the whole conversation from the ledger, including Sprint 3 conversations imported by the migration (`CH-4`, K-015).
3. Pinned items appear in every request (AC-CX-4); reasoning is persisted but excluded after its turn (`PR-7`).
4. The guard runs inside the request pipeline before every request. An over-budget request is never sent and the user gets an actionable error (`CX-8`).
5. Calibration from reported usage brings the estimate to ≤ 5% median error on the skewed mock (AC-CX-10, mock only); servers that send no usage are handled (`PR-10`); silent truncation is warned about (`PR-11`).
6. The zero-overflow soak passes against the mock's true token counts (AC-CX-1, reduced scope; the full suite with folding and compaction runs once those exist).
7. API keys are stored in the OS credential store and never appear in logs, events, errors, or IPC (`DA-5`, K-009).
8. `cargo fmt --check`, clippy with `-D warnings`, all Rust tests (after `cargo build --workspace`, K-019), and the frontend gates pass; the app launches on Windows; Sprint 1–3 behavior is intact.

## Verification commands

```bat
cd "e:\Software Projects\Catalysta"
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build --workspace
cargo test --workspace
cd apps\desktop\frontend
npm run typecheck
npm run lint
npm run format:check
npm run test
npm run build
```

Use the msvc toolchain pinned in `rust-toolchain.toml`. If the incremental cache is locked ("Access is denied"), set `CARGO_INCREMENTAL=0`.

## Risks

| ID | Risk | Mitigation |
|---|---|---|
| R-027 | Moving chat state into the core breaks resume for existing databases | One-time import in the migration, tested on a copy of a Sprint 3 database (S4-03) |
| R-028 | `cl100k_base` is a poor fit for the target model's tokenizer | Calibration factor plus the 10% margin; measured against the skewed mock and, later, the live server's reported usage |
| R-029 | Guard aborts are frequent on small windows because there is no truncation or folding yet | Expected until S6/S7. The error says so and suggests a new conversation; the soak counts aborts separately from overflows |
| R-030 | `keyring` behaves differently on CI runners (no credential service) | The in-memory backend for tests; the `keyring` backend is covered by a Windows-only test that is skipped when no store is available |
| R-031 | The soak suite is slow in CI | Deterministic mock, no delays; seed and turn counts configurable; full length runs nightly if needed |

## Added during the sprint (PO testing and decisions, 2026-12-11)

| Change | Why | Decision |
|---|---|---|
| Two 0–100% margin sliders: context safety margin `M` and the pre-calibration allowance | PO request | D-031, D-032 |
| Streamed chat uses per-read timeouts instead of a total timeout | Long replies were cut off and lost (K-022) | D-033 |
| Reasoning level moved to the chat page and sent as `reasoning_effort` | PO request | D-033, D-034 |
| Lightbulb thinking switch replaces the "Off" level; off sends `chat_template_kwargs.enable_thinking = false` | "Off" did not stop thinking | D-035 |
| "Can think" and "has reasoning levels" capabilities; detection from replies; chat controls hidden when they do not apply | Controls showed for models they do nothing for | D-036 (server-specific detection: PB-056, backlog) |
| Calibration fits a fixed per-request overhead as well as a multiplier; truncation warning needs a 256-token gap | False truncation warning on a live server (K-023) | D-037 |
| Copy button under each finished reply, copying its raw markdown (reasoning excluded) | PO request | — |
| A configurable response start timeout (default 5 min) separate from the per-chunk request timeout | Review: a long prompt on a local server could take longer than 30 s to start | D-038 |
| Review fixes: stricter rejected-field detection, profile loaded when a queued turn runs, capabilities reset on model change, overflow guidance, queued-message and stream handling in the chat page | Sprint 4 review | D-038 |
| Calibration does not extrapolate a fitted line far below the multiplier; truncation judged against the lower estimate | Review: possible underestimate of large prompts; false truncation warnings found by the stronger soak | D-039 |
| Soak widened to 9 endpoint behaviours per tier (under-reporting, content-dependent ratio, no-usage bounds) and asserts no truncation warnings | Review: soak narrower than AC-CX-1 without a decision | D-040 |

## Sprint Review

**Review date:** 2026-12-11

**Outcome:** Merged to `main` through PR 5 (`b5b1a22`) after the review findings were fixed (D-038 to D-040). Gates at merge: 150 core unit + 29 provider-contract + 1 soak + 13 mock Rust tests and 41 frontend tests, all green. **Not done in Sprint 4, carried into Sprint 5 as S5-00:** launching the desktop app against a real Sprint 3 database (the import is tested on temporary databases only) and a live-server check of usage reporting and the guard. No formal retrospective was recorded.
