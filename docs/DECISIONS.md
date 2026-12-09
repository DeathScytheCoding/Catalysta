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
| D-019 | 2026-12-09 | **Rescope the MVP to a context-first scope** (spec v3.0): chat with tool calling, an embedded IDE surface (editor component, file explorer, terminal), Git tools (status, diff, stage/unstage, commit, branch), context folding and intelligent truncation, and project memory. Defer, without deleting: multi-agent orchestration and subagents (including stalled-agent detection and escalation), the full persistent knowledge base, and mobile/remote agent supervision. Full record and alternatives below. | The differentiator is context management, and the orchestration layer added backlog (PB-037–PB-041 on 2026-11-30) that depends on it and that nothing yet validates. Putting the differentiator first, with an early experiment, reduces the risk of building a large system on an unproven claim. | Product Owner (rescope request); drafted by agent | Accepted (scope direction); details in D-020–D-024 pending PO review | MASTER-SPEC v3.0, DYNAMIC-SCRUM, readme, OCM plan, all later sprints |
| D-020 | 2026-12-09 | Embed an existing editor component and do not build an editor. **Recommend CodeMirror 6** (+ `@codemirror/merge`); Monaco is the fallback if the Phase 5 spike fails. | Viewing, light editing, and diffs do not need a full IDE editor. CodeMirror is modular and small, fits transaction-based agent edits and decorations, and styles with plain CSS in WebView2. Monaco has a richer built-in diff editor and IntelliSense-style widgets but is heavier and needs worker/theming plumbing for features the MVP excludes (no LSP). Reaffirms spec D3. The spike result (20k-line open < 500 ms, no streaming jank, acceptable Windows IME/clipboard) is not yet measured. | Agent (recommendation) | Proposed | PB-017, PB-019, PB-025; spec §3.5 |
| D-021 | 2026-12-09 | Project memory is a SQLite store of typed entries (`decision`, `architecture_note`, `known_issue`, `dead_end`, `backlog_item`, `plan`) with status vocabularies, typed links, provenance, and append-only revisions. Retrieval is structured/keyword only, with no embeddings. Entries are data, never pinned, and size/rate-limited. | A lightweight substitute for the knowledge base that persists decisions and dead ends outside the context window. Agent-written memory persists across sessions, so it is treated as a prompt-injection vector (spec `PI-11`). Alternatives rejected: repo-only markdown files (no typed validation or link queries, awkward concurrent writes; a mirror stays an open question) and reusing the full knowledge-base design (needs embeddings and indexing). | Agent (proposal) | Proposed | PB-035, PB-045, PB-046; spec §4.6 |
| D-022 | 2026-12-09 | Add an early validation experiment (EXP-1) whose result gates Sprints 8+: a repo larger than the context window, a multi-file task, arms A (baseline with last-resort compaction), B (truncation only), C (full folding), with pre-registered metrics and thresholds and a GO / GO-TRUNCATION-FIRST / ITERATE / NO-GO decision rule. Protocol in spec §6.10. | Tests the central claim before memory, IDE, and Git are built on it. Pre-registering thresholds guards against moving the goalposts. The design can only detect large effects (about 12 paired runs per arm per model); it gates, it does not prove. Thresholds are initial and need PO confirmation. | Agent (proposal), PO requirement for the experiment | Proposed | PB-043, PB-044; spec §6.10 |
| D-023 | 2026-12-09 | Git tools are user-driven through a Git panel (status, diff, stage/unstage, commit, branch) behind a `GitService` trait with a system-`git`-CLI backend. The model gets read-only `git_status`/`git_diff`; mutating tools are off by default and always ask per call if enabled. | Delivers the requested Git features without weakening `PM-8` and D17. The CLI backend avoids bundling libgit2 on Windows; the choice is open (spec §9.2). | Agent (proposal) | Proposed | PB-047, PB-048; spec §4.1, `GIT-*` |
| D-024 | 2026-12-09 | A scrum-style view (Backlog / Sprint / Task tabs) is a planned v2 layer built as views over the project memory store, not a separate system. The memory schema is designed now for it (typed entries, status fields, nullable priority/estimate, `child_of` and `in_sprint` links, reserved `sprint`/`task` types) and a fixture test proves it. | One shared source of truth for backlog and plan data between the agent and the user, and no migration later. The scrum-first alternative is recorded below. | Product Owner (direction); agent (schema constraint) | Proposed | PB-051; spec `MEM-13`, §8.2 |

## Decision records

### D-019: Rescope the MVP to a context-first scope (2026-12-09)

**Context.** Spec v2.0 plus the 2026-11-30 reconciliation with `plans/orchestration-and-context-management-plan.md` put an orchestrator/subagent layer (Manager mode, workers, scheduler, approval and rollover) in the MVP. Sprints 1–3 delivered the foundation, provider layer, and streaming chat with a request queue. The ledger, token estimation, and preflight guard (PB-011/PB-012) are not built. By this document's own provisional estimates, about 296 points remained, roughly 9–10 sprints at the 29 and 34 points delivered in Sprints 2 and 3.

**Options considered.**

| Option | For | Against |
|---|---|---|
| 1. Keep the full original scope (v2.0 + OCM plan) | Complete vision, including multi-agent orchestration. Already documented and traced | The differentiator sits behind about 74 points of orchestration scaffolding that depends on it. No early evidence that folding works. Longest path to something a person can use. Risk compounds: orchestration inherits any flaw in the context layer |
| 2. **Context-first rescope (chosen)** | Validates the differentiator first, with an experiment that gates later spending. Keeps a usable product shape (chat with tools, light IDE, Git, memory). Orchestration is deferred, not deleted, and its text is preserved | Remaining work only falls from 296 to about 251 provisional points (−15%) because the experiment, memory, and Git are added, so it is not a large schedule saving. Loses the multi-agent story for now. Memory and the gate rules are new designs with their own risk. If EXP-1 fails, the product needs rethinking |
| 3. Scrum-first pivot | Visible, demoable value early; builds on the existing scrum process; an agent-maintained backlog could keep tasks small for small models | It is a planning layer over an agent that still overflows its window while working each task, so its value depends on the same unproven context machinery. Duplicates widely available trackers. Risks a second data system unconnected to the ledger. Postpones the test of the core bet |

**Decision.** Option 2. Scrum-style views are kept as a v2 direction over the same store (D-024) so that Option 3's good idea is not lost and no data system is duplicated.

**Retained from orchestration (only what folding needs).** The branch lifecycle (`CX-3`), mechanical summary validation (`CX-4c`), per-run autonomy limits (`PM-7`), and the serialized request pipeline (`ARCH-7`, `PR-9`). Stalled-agent detection (`OR-9`) is deferred; `PM-7` limits bound any runaway tool loop.

**Acceptance criteria changes (required by the rule above).**

- `AC-OR-1` to `AC-OR-6` and manual Scenarios D and E are removed from the MVP release gate. They are deferred with the features they test, not weakened; their text is preserved in spec §8.1.
- **Weakened:** `AC-ED-2` previously required agent edits visible within 200 ms and working per-hunk revert as blocking. Now file-level and task-level byte-identical revert stay blocking; the 200 ms live visibility and per-hunk revert are SHOULD (`ED-7`, `ED-8`, `ED-11` move from MUST to SHOULD).
- `AC-CX-*`, `AC-PR-*`, `AC-SF-*`, and `AC-RL-*` thresholds are unchanged. `AC-RL-1` is extended to include mid-memory-write kills.
- Added: `AC-MEM-1` to `AC-MEM-6`, `AC-GIT-1` to `AC-GIT-4`, and the EXP-1 gate criteria `AC-EX-1` to `AC-EX-6`.
- The OCM plan's illustrative 65/80/92% context thresholds are not adopted; spec `CX-6` (50/70/85%) stays authoritative.

**Consequences.** PB-026–PB-028 and PB-037–PB-041 are Deferred; PB-021, PB-022, PB-023, PB-025, and PB-035 are re-scoped; PB-042–PB-051 are added. Sprint 4 remains gated on explicit PO authorization. Known issue K-009 becomes a recorded prerequisite for real API keys.

## Open decisions (to confirm during implementation)

| # | Question | Options | Notes |
|---|----------|---------|-------|
| OD-001 | Where does the SQLite database file live? | (a) Under a user data directory, (b) a dev-local path for the sprint | For the sprint, document the path convention; refine in a later phase. |
| OD-002 | Async vs sync `EventStore` trait? | (a) `async_trait`, (b) plain sync | Match the eventual async core; keep the sprint seam minimal. |
| OD-003 | Text vs JSON log format for the sprint? | (a) Text (simple), (b) JSON (structured) | Text is fine for the demonstrator; JSON later for queryability. |
| OD-004 | EXP-1 repository, task set, compute budget, and threshold confirmation? | (a) Catalysta's own repo if it meets the size rule, (b) an open-source repo with a Windows-runnable test suite | Spec §6.10 and §9.2 item 6. Measure repository size with the app's estimator before choosing; run a pilot to price the run budget. |
| OD-005 | Does a poor EXP-1 result block all of Sprints 8+ or only memory and context-dependent work? | (a) Block all, (b) block memory/folding-dependent work only | Explorer, terminal, and Git panel do not depend on the result. Current draft blocks all. |
| OD-006 | Git backend and model exposure? | (a) System `git` CLI, (b) libgit2/`gix`; mutating Git tools (a) never exposed, (b) exposed behind per-call approval | Spec §9.2 item 8. |
| OD-007 | Project memory storage? | (a) SQLite only, (b) SQLite plus mirrored repo files | Spec §9.2 item 9. Mirroring helps version control but invites conflicts with agent writes. |
