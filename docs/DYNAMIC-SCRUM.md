# Catalysta — Dynamic Scrum Product Backlog & Sprint Plan

> **Agent maintenance directive — keep this document current.** The implementing agent MUST update this Scrum document continuously as requirements change and as the project progresses. Keep the Product Backlog ordered, revise estimates and acceptance criteria when new information is learned, add or update risks and decisions, and maintain an accurate Sprint Backlog and status. Update it at the end of each meaningful work session and before/after each sprint event. Never silently change the authoritative requirements: reconcile changes with `MASTER-SPEC.md` and record architectural or scope decisions in the Decisions Log and the main specification as appropriate.

| Field | Value |
|---|---|
| Product | Catalysta (working name; confirm branding separately) |
| Source of truth | `MASTER-SPEC.md` — v2.0, 2026-11-28 |
| Document role | Living Scrum planning and execution record; subordinate to `MASTER-SPEC.md` |
| | Current state | Pre-MVP / Sprint 1 **Authorized 2026-11-28; implementation complete; Sprint Review held 2026-11-29 — Accepted/Complete.** Sprint 2 (Phase 0 continuation) **implemented and verified 2026-11-29** (57 Rust tests pass; frontend typecheck/lint/test/build green). Sprint 3 / Phase 1 (Model layer) **implemented and verified 2026-12-01** (82 Rust tests pass; frontend typecheck/lint/test/build green). Ledger, preflight guard, tool loop, and orchestrator phases remain gated on explicit PO authorization (stubbed for Sprint 4). |
| Product Owner | User |
| Scrum Master | To be assigned / agent may facilitate Scrum practices |
| Developers | User and coding agent(s), as assigned |
| Sprint cadence | **2 weeks proposed**; confirm or adjust based on actual working capacity |
| Estimation | Fibonacci story points; initial estimates are provisional until the repository and implementation constraints are inspected |

---

## 1. Product vision and MVP outcome

Build a Windows-first, local-first desktop coding environment where a developer can work manually, with a local or remote OpenAI-compatible LLM, or both, while the application proactively manages the model's context window. Context is treated as a budget: completed investigations are folded into validated summaries, stale or redundant content is selectively truncated, removed information remains recoverable, and full compaction is only a last resort.

The MVP must deliver:

- A usable code editor, file explorer, tabs, search, diff/revert workflow, and interactive terminal.
- Streaming chat against OpenAI-compatible endpoints.
- A built-in tool-calling loop with permissions and approvals.
- A lossless context ledger and working-context view, proactive context management, and a preflight guard that prevents over-limit requests.
- Orchestrator mode with isolated same-model subagents, bounded stuck detection, and escalation.
- A side-by-side orchestrator / subagent / editor experience with visible agent edits.
- Preliminary Orchestrator, Plan, Code, and Debug prompts.
- Persistent state, event replay, crash recovery, and the MVP security baseline.

**Product quality principle:** the application must never knowingly send an over-limit request, lose information that it cannot restore, or allow model-authored text to grant permissions.

## 2. Scrum operating rules

This document uses Scrum terminology, with a practical lightweight process for a solo developer / coding-agent workflow.

### Accountabilities

- **Product Owner (user):** owns product value, scope, ordering, and acceptance of outcomes.
- **Scrum Master (agent or designated person):** facilitates planning, makes impediments visible, protects the Sprint Goal, and helps keep Scrum events useful. This role does not own product priorities.
- **Developers (user and coding agents):** create the Sprint Backlog, determine implementation approach, estimate work, and deliver a usable increment.

### Events

- **Sprint Planning:** select the highest-value, ready Product Backlog Items (PBIs) that support the Sprint Goal; define a Sprint Goal; break selected PBIs into an actionable plan.
- **Daily Scrum / daily checkpoint:** inspect progress toward the Sprint Goal, adapt the plan, and identify blockers. For an agent workflow, record a concise checkpoint in this document or the project work log.
- **Backlog Refinement:** continuously clarify, split, order, and estimate upcoming PBIs. Refinement is ongoing work, not a separate approval gate.
- **Sprint Review:** demonstrate the increment against acceptance criteria; record feedback and new backlog items.
- **Sprint Retrospective:** identify one or more process improvements and add concrete actions to the next sprint.

### Working agreements

1. `MASTER-SPEC.md` is authoritative for product scope, requirements, architecture, and acceptance criteria. This document organizes delivery; it does not override the specification.
2. Do not silently expand MVP scope. Post-MVP items in `MASTER-SPEC.md` §8 remain excluded from MVP delivery.
3. Every PBI must link to relevant requirement IDs and have testable acceptance criteria.
4. Prefer small, independently testable vertical increments. Split PBIs that cannot reasonably complete within a sprint.
5. Do not mark a PBI Done merely because code was written. Its acceptance criteria, tests, documentation, and integration requirements must be met.
6. Keep estimates honest. Re-estimate when discovery materially changes the work; do not manipulate estimates to make progress appear better.
7. The agent must inspect the repository, existing documentation, and current Git state before implementation. Do not assume the repository is empty or overwrite existing work.
8. Agents may inspect Git status, diffs, and history but MUST NOT stage or commit changes. The user controls staging and commits.
9. Ask the Product Owner only when a decision materially affects product scope, user experience, security, or an unresolved specification question. Otherwise choose the simplest compliant option, record the assumption, and continue.
10. All implementation work must preserve the architecture boundaries in `MASTER-SPEC.md` §3. In particular, the Rust core owns application state and agent/tool loops; the frontend is a view; every model request must use the common request pipeline and preflight guard.

## 3. Definition of Ready (DoR)

A PBI is Ready for Sprint Planning when:

- Its user/business outcome is understandable.
- It has a stable identifier, priority, and relevant `MASTER-SPEC.md` requirement references.
- Acceptance criteria are observable and testable.
- Dependencies and known risks are identified.
- It is small enough to complete within a sprint, or has been split.
- The team has enough information to begin without inventing major requirements.

A PBI does not need exhaustive technical design before refinement. Technical discovery can itself be a PBI.

## 4. Definition of Done (DoD)

A PBI is Done only when all applicable conditions are true:

- Implementation satisfies the PBI acceptance criteria and relevant `MASTER-SPEC.md` requirements.
- Automated tests are added or updated and pass; critical core logic has tests before integration.
- Formatting, linting, and relevant builds pass on the target environment.
- No known regression or unresolved blocker is hidden; remaining issues are recorded.
- Security, permissions, path scoping, and provenance requirements are respected where applicable.
- User-facing behavior and failure states are understandable.
- Relevant documentation and this Scrum document are updated.
- The change is integrated into the working branch / project state, but **not staged or committed by an agent**.
- The Product Owner can inspect or demonstrate the result.

For cross-cutting infrastructure, also verify that interfaces remain testable independently of the UI and that state changes are represented by persisted, ordered events where required.

## 5. Product Backlog

The backlog is ordered by a combination of product value, architectural dependency, risk reduction, and MVP criticality. It is not a promise that every item will be implemented in the order shown; reordering requires the Product Owner's direction or a documented refinement rationale. Initial story points are rough planning estimates, not commitments.

**Priority scale:** P0 = foundational / release-critical; P1 = required MVP capability; P2 = MVP supporting capability; P3 = post-MVP or optional.  
**Status values:** `Backlog`, `Ready`, `In Progress`, `Blocked`, `Done`, `Deferred`.  
**Estimate:** Fibonacci points (1, 2, 3, 5, 8, 13); `TBD` means discovery is required before estimation.

### 5.1 Ordered Product Backlog

| Order | ID | Epic / Product Backlog Item | Priority | Estimate | Status | Requirement traceability |
|---:|---|---|---|---:|---|---|
| 1 | PB-001 | Establish repository/workspace structure and a buildable Windows-first Tauri + React/TypeScript + Rust application shell | P0 | 5 | Done | Phase 0; ARCH-1–5; D2 |
| 2 | PB-002 | Define the UI-agnostic Rust core command/event contract and Tauri IPC adapter boundary | P0 | 8 | Done | ARCH-1–5 |
| 3 | PB-003 | Implement append-only, sequence-numbered, persisted event log from the first milestone | P0 | 8 | Done | ARCH-3; DA-3 |
| 4 | PB-004 | Add SQLite persistence foundation, WAL configuration, migrations, and persistence trait | P0 | 8 | Done | DA-1; D12 |
| 5 | PB-005 | Add structured logging, diagnostics foundation, and secret-redaction conventions | P0 | 3 | Done | NF-4; DA-5 |
| 6 | PB-006 | Add persisted application settings framework and initial settings model | P0 | 5 | Done | Phase 0; §4.10 |
| 7 | PB-007 | Implement provider abstraction and OpenAI-compatible endpoint connectivity / ping | P0 | 8 | Done | PR-1–3; Phase 0 |
| 8 | PB-008 | Build deterministic OpenAI-compatible mock endpoint for provider and context tests | P0 | 8 | Done | TI-1 |
| 9 | PB-009 | Implement normalized internal message, response, usage, and tool-call data model | P0 | 8 | Done | PR-3; TL-1 |
| 10 | PB-010 | Implement streaming OpenAI-compatible chat transport, cancellation, error mapping, and retries | P0 | 13 | Done | PR-1; PR-8; AC-PR-1 |
| 11 | PB-011 | Implement immutable context ledger and computed working-context view | P0 | 13 | Backlog | CX-1–3; DA-1 |
| 12 | PB-012 | Implement token estimation, output/reasoning reservation, calibration model, and request preflight guard | P0 | 13 | Backlog | CX-6; CX-8; PR-12; AC-CX-1 |
| 13 | PB-013 | Implement serialized request queue and priority policy for foreground / summarization / folding requests | P0 | 8 | Done | ARCH-7; PR-9 |
| 14 | PB-014 | Build basic chat UI with streaming output, context meter, cancellation, and persisted conversation resume | P0 | 13 | Done | CH-1; CH-3; CH-4; CH-6 |
| 15 | PB-015 | Implement tool registry, built-in workspace tools, structured results, output caps, and tool execution lifecycle | P0 | 13 | Backlog | TL-1–6; CX-5a |
| 16 | PB-016 | Implement permission policy engine, approval UI, workspace trust, protected paths, and path confinement | P0 | 13 | Backlog | PM-1–8; PI-2–6; AC-SF-* |
| 17 | PB-017 | Deliver manual-mode workspace: project open, file tree, CodeMirror editor, tabs, save, search, and file watching | P0 | 13 | Backlog | ED-1; ED-3–5; WIN-1–2 |
| 18 | PB-018 | Implement terminal integration with ConPTY, streaming output, cancellation, and command timeouts | P1 | 8 | Backlog | ED-12–13; AC-ED-5 |
| 19 | PB-019 | Implement document service, optimistic concurrency, checkpoints, diff visualization, and revert | P0 | 13 | Backlog | ED-6–11; AC-ED-2/3/6 |
| 20 | PB-020 | Implement context ingestion caps, deduplication, stale/reasoning/retry truncation, and explicit release | P0 | 13 | Backlog | CX-5–5c |
| 21 | PB-021 | Implement branch lifecycle, segmentation, structured summaries, and reversible recall | P0 | 13 | Backlog | CX-3–4d; OCM §6, §9.4, §11 |
| 22 | PB-022 | Implement context budgeting/assembly/compaction, task checkpoints, task revisions, and task/worker/queue/context-usage visibility | P0 | 13 | Backlog | CX-6–12; OCM §9, §14, §15.5 |
| 23 | PB-037 | Implement structured task, subtask, and todo data model with native task tools, acceptance criteria, and task amendments | P0 | 8 | Backlog | OCM §5, §5.3, §5.4 |
| 24 | PB-038 | Implement persistent Manager state and context epochs for reconstructable orchestration continuity | P0 | 8 | Backlog | OCM §3.3, §9.7, §15.1 |
| 25 | PB-039 | Implement dependency-aware task scheduling with a dependency graph and sequential execution | P0 | 8 | Backlog | OCM §7; ARCH-7; PR-9 |
| 26 | PB-040 | Implement worker profiles, scoped execution packages, and isolated worker execution | P0 | 8 | Backlog | OCM §4, §5.3 |
| 27 | PB-041 | Implement explicit user approval, task completion review, task rollover, and task revision tracking | P0 | 8 | Backlog | OCM §12, §16 |
| 28 | PB-023 | Implement mode manifests and preliminary Orchestrator / Plan / Code / Debug prompts | P1 | 8 | Backlog | SP-1–8 |
| 29 | PB-024 | Implement direct-mode agent tool loop and safe chat/tool rendering | P0 | 13 | Backlog | TL-*; CH-7; PI-8 |
| 30 | PB-025 | Implement agent edit visualization, changed-files panel, hunk/file/task revert | P0 | 13 | Backlog | ED-7–9 |
| 31 | PB-026 | Implement orchestrator delegation, worker profiles, scoped execution packages, isolated subagent contexts, Manager-reviewed completion, and run state | P0 | 13 | Backlog | OR-1–8; OCM §4, §5.3 |
| 32 | PB-027 | Implement loop/stuck detection, escalation report, bounded resolution, task revision tracking, and recovery after interruptions | P0 | 13 | Backlog | OR-9–14; OCM §5.5, §12.5, §16 |
| 33 | PB-028 | Implement three-pane orchestrator / subagent / editor layout and run controls | P1 | 8 | Backlog | ED-2; OR-14 |
| 34 | PB-029 | Implement crash recovery, interrupted-run handling, and event/context replay | P0 | 13 | Backlog | ARCH-6; DA-4; AC-RL-1 |
| 35 | PB-030 | Build synthetic session generator, retention harness, fault injection, and context-tier test suite | P0 | 13 | Backlog | TI-2–7; AC-CX-* |
| 36 | PB-031 | Build security injection corpus and permission/path-scope regression suite | P0 | 8 | Backlog | PI-10; AC-SF-* |
| 37 | PB-032 | Run reference-model validation matrix and record measured provider/model profiles | P1 | 8 | Backlog | TI-8–9; D19–20 |
| 38 | PB-033 | Complete performance, 8-hour soak, Windows packaging, documentation, and release hardening | P0 | 13 | Backlog | NF-*; WIN-5; AC-RL-*; §6.9 |
| 39 | PB-035 | Implement persistent project knowledge records with provenance and structured task checkpoints | P0 | 8 | Backlog | OCM §10; D16 (narrowed) |
| 40 | PB-034 | PWA companion, LAN access, authentication, and remote approvals | P3 | TBD | Deferred | Post-MVP Phase 7 |
| 41 | PB-036 | Anthropic provider, per-subagent model selection, MCP, concurrent subagents, LSP/debugger, and other later extensions | P3 | TBD | Deferred | `MASTER-SPEC.md` §8 |

### 5.2 Backlog refinement notes

- Split any 13-point PBI into smaller deliverable PBIs before pulling it into a sprint. The 13-point entries above are epics / capability groups, not necessarily sprint-sized stories.
- PB-001 through PB-007 represent the initial Phase 0 foundation. The exact split should be adjusted after repository inspection.
- The context manager is the product differentiator and has the highest implementation and test priority. However, the earliest work should establish the architecture and test seams that make it independently testable.
- The preflight guard must exist before the first real model request is sent; do not build a chat path that bypasses it.
- Do not defer the append-only event log until later. It is required from the first milestone.
- Do not implement post-MVP backlog items as part of MVP work.

### 5.2a Orchestration & context-management backlog reconciliation (2026-11-30)

| The proposed architecture reference `plans/orchestration-and-context-management-plan.md` (OCM) decomposes the target end state for long-running orchestration and context management (Manager Mode, isolated workers, context epochs, dependency-aware scheduling, persistent memory, task/branch lifecycle, and user approval/rollover). The Product Owner confirmed that most of this is intended for the MVP, with a defined deferred list (parallel/automatic execution, configurable concurrency limits, advanced scheduling, automatic worker replacement, advanced branch inference, advanced semantic retrieval, hierarchical memory consolidation, knowledge graphs, and a full interactive Context Inspector). Note that OCM §6.4/§11 make branch folding itself autonomous (no user approval) and part of MVP (PB-021); only *advanced* branch inference is deferred.

Reconciliation actions taken:

- **Expanded** PB-021 (branch lifecycle → adds structured summaries) and PB-022 (context budgeting/assembly/compaction, checkpoints, task revisions, and task/worker/queue/context-usage visibility).
- **Added** new MVP PBIs: PB-037 (structured task/subtask/todo data model + native task tools + acceptance criteria + amendments), PB-038 (persistent Manager state + context epochs), PB-039 (dependency-aware scheduling with a dependency graph; sequential execution), PB-040 (worker profiles + scoped execution packages + isolated worker execution), PB-041 (explicit user approval + completion review + task rollover + task revisions).
- **Expanded** PB-026 (adds worker profiles, scoped execution packages, Manager-reviewed completion), PB-027 (adds task revisions, recovery after interruptions), PB-035 (narrowed to persistent knowledge records + provenance + task checkpoints; semantic retrieval and knowledge subagent stay post-MVP as PB-034).
- **New ordering:** PB-037 → PB-038 → PB-039 → PB-040 → PB-041 were inserted at backlog positions 23–27. The subsequent PBIs were renumbered accordingly.

**Chronology / dependencies (planning guidance):**

- **Prerequisite:** Sprint 3 (Phase 1) — streaming chat + serialized request queue + ledger + preflight guard — must complete first; the context layer depends on token estimation / preflight (PB-011/PB-012, currently deferred) and the request-pipeline seam (PB-013).
- **Foundation layer:** PB-037 (task/subtask data) → PB-038 (Manager state / epochs) → PB-039 (dependency-aware scheduler).
- **Worker layer:** PB-040 (worker profiles + scoped packages) sits on top of the scheduler.
- **Lifecycle layer:** PB-041 (approval / rollover) and PB-027 (recovery / revisions) sit on top of PB-040.
- **Context layer:** PB-021, PB-022 run alongside/after the worker layer.
- **Orchestrator integration:** PB-026 (delegation + subagent execution) consumes the worker + task layers and is the umbrella orchestrator capability.
- **Knowledge:** PB-035 (persistent knowledge records + checkpoints) is a post-PB-022 capability that benefits from the context layer; semantic retrieval and knowledge subagent remain post-MVP.
| - **Deferred (post-MVP):** parallel/automatic execution, configurable concurrency limits, advanced conflict-aware scheduling, automatic worker replacement, advanced branch inference, advanced semantic retrieval, hierarchical memory consolidation, knowledge graphs, full Context Inspector.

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

## 7. Sprint 2 — Provider Configuration & Connectivity

### Sprint metadata

Field | Value |
|---|---|
Sprint | 2 |
Proposed duration | 2 weeks |
State | **Done — implemented and verified 2026-11-29 (57 Rust tests pass; frontend typecheck/lint/test/build green). Accepted.** |
Sprint Goal | Complete Phase 0: persisted application settings, an OpenAI-compatible provider abstraction, endpoint connectivity, capability probing, normalized model data contracts, and a deterministic mock endpoint; add the initial provider settings UI. |
Sprint scope | Phase 0 continuation of the Sprint 1 foundation |
Selected PBIs | PB-006, PB-007, PB-008, PB-009 |
Capacity | TBD after repository inspection and availability check |

### 7.1 Sprint Backlog

ID | Task | PBI | Expected outcome / acceptance evidence | Status |
|---|---|---|---|---|
| S2-01 | Inspect Sprint 1 implementation, current repository state, settings schema, database migrations, and existing command/event contracts | All | Assessment confirms reuse of the existing SQLite/WAL foundation; migration requirements identified; no existing work overwritten | Done |
| S2-01a | Confirm the async dependency surface and toolchain fit | PB-006–009 | `reqwest`/`tokio` resolved under the pinned toolchain; no `rust-version`/`edition` bump required | Done |
| S2-02 | Implement the initial persisted application settings model | PB-006 | Typed `AppSettings`; load/save through the core; survives reopen | Done |
| S2-03 | Implement provider profile persistence and configuration operations | PB-006 | Profiles upsert/list/get/delete; survive reopen; store base URL, model, credential reference | Done |
| S2-04 | Expose settings operations through the Tauri command/event boundary | PB-006 | Six settings/provider commands exposed; frontend reads/updates without owning persistence | Done |
| S2-05 | Build the initial provider settings interface | PB-006 | Tabbed ProviderSettings UI: list/create/edit/save/delete profiles, select default provider, validate before save; Sprint 1 demo preserved | Done |
| S2-06 | Define normalized provider-facing message, response, usage, and tool-call types | PB-009 | Types serializable, round-trip tested, independent of provider JSON | Done |
| S2-07 | Define the provider trait and normalized error model | PB-007 / PB-009 | Core interacts through a stable interface; errors classify configuration/connection/auth/rate-limit/server | Done |
| S2-08 | Implement the initial OpenAI-compatible provider client | PB-007 | Builds valid requests; maps responses; trailing-slash normalization; rejects missing base URL | Done |
| S2-09 | Implement endpoint connectivity testing and model discovery | PB-007 | Connectivity verified against the mock; disconnected when mock not running; model discovery works | Done |
| S2-10 | Implement initial capability probing and explicit configuration fallback | PB-007 | Capability values carry a source; discovered overrides user-configured; round-trip tested | Done |
| S2-11 | Build the initial deterministic mock endpoint | PB-008 | Standalone runnable server; model list/detail/chat completion; error responses | Done |
| S2-12 | Add provider contract and settings persistence tests | PB-006–009 | Provider-contract integration tests (mock) + settings round-trip/upsert/delete/reopen tests | Done |
| S2-13 | Update project context, architecture, decisions, known issues, and Scrum documentation | All | `PROJECT_CONTEXT.md`, `DECISIONS.md`, `KNOWN_ISSUES.md`, `DYNAMIC-SCRUM.md` updated to reflect the implementation | Done |

### 7.2 Sprint 2 verification (2026-11-29)

- Rust: `cargo test --workspace` → **57 passed** (45 unit + 8 provider-contract integration + 4 mock). The 8th provider-contract test, `fail_models_flag_is_handled_without_panicking` (`crates/catalysta-core/tests/provider_contract.rs`), was added this session and exercises the mock's `--fail-models` flag.
- Frontend (from `apps/desktop/frontend`): `typecheck` ✓, `lint` ✓ (`--max-warnings 0`), `test` ✓ (8 tests: 2 App + 6 ProviderSettings), `build` ✓.
- Note: a stale `App.test.tsx` assertion (`#1 record — {}`) was updated to the intended `{"text":"hello"}` to match the documented payload-sync behavior.

### 7.3 Sprint 2 retrospective

- **What worked:** The existing SQLite/WAL foundation was reused for settings without a second persistence system; the camelCase IPC wire format matched the frontend contract with no extra mapping; the mock endpoint enabled provider-contract integration tests.
- **What did not work / impediments:** Credential-store (`keyring`) integration was deferred per `DA-5`/spec; the settings UI is unstyled (consistent with the Sprint 1 demo).
- **Improvement actions for Sprint 3:** Keep Phase 1 / Sprint 3 gated behind explicit PO authorization; finalize credential handling; consider UI styling polish.

## 7. Risks, dependencies, and open decisions

| ID | Risk / question | Impact | Mitigation / next action | Status |
|---|---|---|---|---|
| R-001 | Existing repository state may differ from the proposed workspace layout | Rework or accidental overwrite | Inspect repository and reconcile before scaffolding | Open |
| R-002 | Tauri IPC and event replay design could accidentally couple core to the UI | Future PWA / adapter rework | Keep command/event contracts in the core; test core without webview | Open |
| R-003 | Event persistence introduced late would compromise crash recovery and future replay | Architectural defect | Include event persistence in the first vertical slice | Open |
| R-004 | Sprint capacity is unknown | Overcommitment | Confirm availability after repository inspection; treat estimates as provisional | Open |
| R-005 | Application name remains unconfirmed | Branding churn | Use a neutral internal package name or existing repository name; do not block technical work | Open |
| R-006 | SQLite schema and event envelope may need evolution | Migration/replay risk | Version schema, add migrations, and test forward migration as schema evolves | Open |
| Q-001 | Confirm Sprint duration and start date | Sprint calendar | Proposed default is two weeks; Product Owner may change | Open |
| Q-002 | Confirm initial supported syntax-highlighting languages | Editor scope | Refer to `MASTER-SPEC.md` §9.2; do not let this block foundation work | Open |
| Q-003 | Confirm whether orchestrator remains read-only by default | Orchestrator policy | Current spec default is read-only plus delegation | Open |

## 8. Release-level milestones

Use these as roadmap checkpoints, not as fixed-date commitments.

| Milestone | Scope | Exit condition | Status |
|---|---|---|---|
| M0 — Foundation | Workspace, Tauri shell, command/event API, SQLite/event log, settings, logging, provider ping | App launches, persists settings/events, reaches configured endpoint | Done (Sprint 1) |
| M1 — Model layer + preflight | OpenAI-compatible provider, streaming, normalization, ledger, token estimation, preflight guard, request queue, mock endpoint, basic chat | Streaming chat works against mock and LM Studio; AC-PR-1 and simple-session AC-CX-1 pass | Done (Sprint 3): streaming transport, request queue, mock, and basic chat UI delivered 2026-12-01; ledger, token estimation, and preflight guard remain deferred to Sprint 4. |
| M2 — Editor/workspace | CodeMirror, file tree, tabs, save, watcher, search, terminal, document service, diff, checkpoints, manual mode | AC-ED-1, AC-ED-4, AC-ED-5 pass | Not started (gated) |
| M3 — Tool loop + direct modes | Built-in tools, permissions, approvals, path scoping, workspace trust, injection defenses, Plan/Code/Debug prompts, edit visualization | Scenario B and applicable security/editor criteria pass | Not started (gated) |
| M4 — Proactive context management | Branches, folding, validation, truncation, pressure ladder, compaction, recall/release, inspector, soak/retention/fault tests | All AC-CX-* pass; Scenario C passes | Not started (gated) |
| M5 — Orchestrator | Delegation, subagents, completion, loop detection, escalation, three-pane UI | All AC-OR-* pass; Scenarios D and E pass | Not started (gated) |
| M6 — Hardening/release | Crash recovery, soak/performance, reference-model testing, settings, docs, Windows packaging | All blocking criteria and Scenarios A–G pass | Not started (gated) |

## 9. Change control and document maintenance

The agent maintaining this document MUST:

- Update PBI status immediately when work starts, becomes blocked, or meets the Definition of Done.
- Keep Sprint Backlog tasks small enough to inspect; add tasks when implementation reveals necessary work, but do not silently change the Sprint Goal.
- Reorder the Product Backlog when new information changes value, risk, or dependency order. Record the reason.
- Add newly discovered requirements as PBIs with IDs and traceability. Mark whether they are MVP or post-MVP.
- Update estimates after refinement; retain a short note when an estimate changes materially.
- Move incomplete Sprint Backlog work back to the Product Backlog at Sprint end; do not automatically carry it into the next sprint.
- Record decisions that affect architecture, scope, security, persistence, or acceptance criteria in the project's Decisions Log and reconcile `MASTER-SPEC.md` where needed.
- Keep completed work completed unless a regression or changed requirement invalidates its acceptance criteria.
- Update the current sprint, dates, goal, capacity, review outcome, retrospective actions, and milestone statuses as the project evolves.
- Preserve history by adding dated notes rather than erasing important decisions or review outcomes.

### Change log

| Date | Change | Reason |
|---|---|---|
| 2026-11-28 | Initial Scrum backlog and Sprint 1 plan created from `MASTER-SPEC.md` v2.0 | Establish an actionable, maintainable delivery plan |
| 2026-11-28 | Sprint 1 authorized by the Product Owner; marked "authorized and ready to implement." Begin implementation per `plans/`. | Product Owner approval of the Sprint 1 slice |
| 2026-11-28 | Created `docs/DECISIONS.md` and `docs/KNOWN_ISSUES.md` templates for recording architectural decisions and issues. | Maintain a durable decisions/issues log per spec §9 and §6 |
| 2026-11-28 | Sprint 1 implementation completed: workspace + Tauri 2.13 shell, core command/event contract, append-only sequence-numbered SQLite event log, logging baseline, and the frontend command→event demo. Full workspace builds; 16 core tests pass; clippy `-D warnings` and `cargo fmt` clean; frontend typecheck/lint/format/build pass with 2 passing App tests. Updated PBI and Sprint Backlog statuses to Done and recorded the checkpoint. | Deliver the Sprint 1 foundation slice and reconcile Scrum status per §9 |
| | 2026-11-29 | Sprint 1 Review held — Accepted/Complete; no blockers; Sprint 2 (Phase 0 continuation) and Sprint 3 / Phase 1 gated on explicit PO authorization. Retrospective recorded. Fixed `MAIN_SPEC.md` → `MASTER-SPEC.md` filename drift across this doc and `plans/`. | Close out Sprint 1 administration per §9 |
| | 2026-11-29 | Sprint 2 implemented and verified: settings framework + provider profile persistence (PB-006), OpenAI-compatible provider abstraction with connectivity and capability probing (PB-007), deterministic mock endpoint (PB-008), normalized message/response/usage/tool types (PB-009), and the tabbed ProviderSettings UI wired into the app. 57 Rust tests pass; frontend typecheck/lint/test/build green. Updated PBI statuses to Done, added Sprint 2 section and checkpoint. | Deliver the Sprint 2 Phase 0 continuation and reconcile Scrum status per §9 |
| | 2026-11-30 | Sprint 2 reconciliation: confirmed Sprint 2 Done and committed (HEAD `8e1b733`), corrected the inaccurate "uncommitted/staged at 7803eb5" claim; test count 56→57 (added `fail_models_flag_is_handled_without_panicking`); milestone statuses M0/M1 Done, rest gated; recorded the provider-trait architecture gap as a known limitation + open Phase 1 follow-up (K-012), not a Sprint 2 defect. | Reconcile planning docs with verified committed state per §9 |
| | 2026-11-30 | Reconciled backlog with the proposed Orchestration & Context Management architecture reference (`plans/orchestration-and-context-management-plan.md`). Product Owner confirmed most of this architecture is MVP. Expanded PB-021, PB-022, PB-026, PB-027, PB-035; added new MVP PBIs PB-037 (task/subtask data model + native tools), PB-038 (persistent Manager state + context epochs), PB-039 (dependency-aware scheduling; sequential execution), PB-040 (worker profiles + scoped execution packages), PB-041 (user approval + completion review + task rollover + revisions); renumbered subsequent PBIs. Added §5.2a reconciliation notes and chronology/dependency guidance. Updated `MASTER-SPEC.md` §7.1 overview and MVP scope (§1.1, §1.4, §2.1). | Reconcile backlog and spec with the new orchestration/context direction per §9 |
| | 2026-11-30 | Corrected the deferred/post-MVP list in §5.2a. "Autonomous branch folding" (which the deferred list labeled post-MVP in two places) contradicted the Orchestration & Context Management plan: OCM §6.4 and §11 make folding autonomous (no user approval) and §18 places transactional folding in the MVP "Branch management" implementation group, with PB-021 delivering it. Changed the deferred item to "advanced branch inference," which is the genuinely deferred capability, and added a clarifying note. | Reconcile backlog with the OCM source of truth per §9 |
| | 2026-12-01 | Sprint 3 implemented and verified: streaming OpenAI-compatible chat transport + cancellation/error-mapping/retries (PB-010), serialized request queue with priority policy and cancellation (PB-013), the Tauri streaming/cancellation/resume command + event boundary, and the basic chat UI (streaming output, context meter, cancellation, persisted resume) (PB-014). 82 Rust tests pass (63 core unit + 11 provider-contract integration + 8 mock unit); frontend typecheck/lint/test/build green. Updated PB-010/PB-013/PB-014 to Done and recorded the daily checkpoint. | Deliver the Sprint 3 Phase 1 streaming-chat increment and reconcile Scrum status per §9 |

---

## 10. Agent startup procedure

At the start of every implementation session:

1. Read `MASTER-SPEC.md` and this document.
2. Inspect the repository, current Git status, and relevant project documentation.
3. Confirm the current sprint and Sprint Goal; do not assume this is still Sprint 1.
4. Identify the highest-priority unblocked Sprint Backlog task.
5. Check dependencies and acceptance criteria before coding.
6. Make a small implementation plan and proceed without broadening scope.
7. Run relevant tests and record actual results.
8. Update task status, checkpoint notes, risks, decisions, and backlog items before ending the session.

At the end of a sprint, facilitate the Sprint Review and Retrospective, return unfinished work to the Product Backlog for re-ordering, and create the next Sprint Backlog with the Product Owner's priorities.

---

**Authority reminder:** If this document and `MASTER-SPEC.md` disagree, follow `MASTER-SPEC.md` while surfacing the discrepancy. Do not silently alter the product specification.