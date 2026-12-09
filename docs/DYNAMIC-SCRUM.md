# Catalysta — Dynamic Scrum Product Backlog & Sprint Plan

> **Agent maintenance directive — keep this document current.** The implementing agent MUST update this Scrum document continuously as requirements change and as the project progresses. Keep the Product Backlog ordered, revise estimates and acceptance criteria when new information is learned, add or update risks and decisions, and maintain an accurate Sprint Backlog and status. Update it at the end of each meaningful work session and before/after each sprint event. Never silently change the authoritative requirements: reconcile changes with `MASTER-SPEC.md` and record architectural or scope decisions in the Decisions Log and the main specification as appropriate.

| Field | Value |
|---|---|
| Product | Catalysta (working name; confirm branding separately) |
| Source of truth | `MASTER-SPEC.md` — v3.0 (context-first MVP re-scope), 2026-12-09 |
| Document role | Living Scrum planning and execution record; subordinate to `MASTER-SPEC.md` |
| Current state | Pre-MVP. Sprints 1–3 Done (Sprint 3 / Phase 1 streaming chat and request queue delivered 2026-12-01; the 82-Rust-test and frontend-gate results recorded then are not re-verified here). **Re-scoped 2026-12-09 (spec v3.0, Decisions D-019):** the MVP is now chat with tool calling, an embedded IDE surface, Git tools, context folding/truncation (the differentiator), and project memory. Orchestration/subagents, the full knowledge base, and mobile/remote supervision are **Deferred**, not deleted. Sprint 4 (ledger, preflight guard, keyring) is planned but remains **gated on explicit Product Owner authorization; no Sprint 4 work has started.** An early validation experiment (EXP-1, end of Sprint 7) gates Sprints 8+. |
| Product Owner | User |
| Scrum Master | To be assigned / agent may facilitate Scrum practices |
| Developers | User and coding agent(s), as assigned |
| Sprint cadence | **2 weeks proposed**; confirm or adjust based on actual working capacity |
| Estimation | Fibonacci story points; initial estimates are provisional until the repository and implementation constraints are inspected |

---

## 1. Product vision and MVP outcome

Build a Windows-first, local-first desktop coding environment in which a developer chats with a local or remote OpenAI-compatible LLM that can call tools against their project, inside a lightweight IDE surface, while the application proactively manages the model's context window. Context is treated as a budget: completed investigations are folded into validated summaries, stale or redundant content is selectively truncated, removed information remains recoverable, and full compaction is only a last resort. The central claim, that this lets smaller models work on projects larger than their window, is tested early (EXP-1) and gates how much of the rest is built.

The MVP must deliver (see `MASTER-SPEC.md` §1.1):

- **Chat with tool calling**, on the delivered Sprint 3 streaming chat and serialized request queue, with permissions and approvals.
- **An integrated IDE surface** built on an embedded editor component (CodeMirror 6 recommended, spike-gated): viewing, light editing, diffs, file explorer, tabs, search, and an interactive terminal. No editor is built from scratch.
- **Git tools:** status, diff, stage/unstage, commit, branch. Not a full Git client.
- **Context folding and intelligent truncation** (core differentiator): lossless ledger and working-context view, preflight guard that prevents over-limit requests, Tier-1 truncation, branch folding with validation, reversible recall, last-resort compaction, and the recovery design.
- **Project memory:** a structured, agent-maintained store of typed entries (decisions, architecture notes, known issues, dead ends, backlog items, plans). No semantic indexing or embeddings.
- Persistent state, event replay, crash recovery, and the MVP security baseline.

**Deferred (kept in the backlog, not deleted):** multi-agent orchestration and subagents (including stalled-agent detection and escalation), the full persistent knowledge base, and mobile/remote agent supervision. **Planned v2 layer:** scrum-style Backlog / Sprint / Task views built as views over project memory, not a separate system.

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

> **Re-sequenced 2026-12-09** around the context ledger, folding, the EXP-1 validation experiment, project memory, then IDE/Git (`MASTER-SPEC.md` §7). The `Target` column is indicative; Sprints 8+ are re-planned after the EXP-1 gate. Estimates for retained PBIs are unchanged except where marked *re-scoped*; all estimates remain provisional.

| Order | ID | Epic / Product Backlog Item | Priority | Estimate | Status | Target | Requirement traceability |
|---:|---|---|---|---:|---|---|---|
| 1 | PB-001 | Establish repository/workspace structure and a buildable Windows-first Tauri + React/TypeScript + Rust application shell | P0 | 5 | Done | S1 | Phase 0; ARCH-1–5; D2 |
| 2 | PB-002 | Define the UI-agnostic Rust core command/event contract and Tauri IPC adapter boundary | P0 | 8 | Done | S1 | ARCH-1–5 |
| 3 | PB-003 | Implement append-only, sequence-numbered, persisted event log from the first milestone | P0 | 8 | Done | S1 | ARCH-3; DA-3 |
| 4 | PB-004 | Add SQLite persistence foundation, WAL configuration, migrations, and persistence trait | P0 | 8 | Done | S1 | DA-1; D12 |
| 5 | PB-005 | Add structured logging, diagnostics foundation, and secret-redaction conventions | P0 | 3 | Done | S1 | NF-4; DA-5 |
| 6 | PB-006 | Add persisted application settings framework and initial settings model | P0 | 5 | Done | S2 | Phase 0; §4.10 |
| 7 | PB-007 | Implement provider abstraction and OpenAI-compatible endpoint connectivity / ping | P0 | 8 | Done | S2 | PR-1–3; Phase 0 |
| 8 | PB-008 | Build deterministic OpenAI-compatible mock endpoint for provider and context tests | P0 | 8 | Done | S2 | TI-1 |
| 9 | PB-009 | Implement normalized internal message, response, usage, and tool-call data model | P0 | 8 | Done | S2 | PR-3; TL-1 |
| 10 | PB-010 | Implement streaming OpenAI-compatible chat transport, cancellation, error mapping, and retries | P0 | 13 | Done | S3 | PR-1; PR-8; AC-PR-1 |
| 11 | PB-011 | Implement immutable context ledger and computed working-context view | P0 | 13 | Backlog | S4 | CX-1–3; DA-1 |
| 12 | PB-012 | Implement token estimation, output/reasoning reservation, calibration model, and request preflight guard | P0 | 13 | Backlog | S4 | CX-6; CX-8; PR-12; AC-CX-1 |
| 13 | PB-013 | Implement serialized request queue and priority policy for foreground / summarization / folding requests | P0 | 8 | Done | S3 | ARCH-7; PR-9 |
| 14 | PB-014 | Build basic chat UI with streaming output, context meter, cancellation, and persisted conversation resume | P0 | 13 | Done | S3 | CH-1; CH-3; CH-4; CH-6 |
| 15 | PB-042 | **New.** Integrate the OS credential store (`keyring`) for provider API keys; resolves K-009. Prerequisite before any real API key is used | P0 | 3 | Backlog | S4 | DA-5; §3.4; D-015; K-009 |
| 16 | PB-015 | Implement tool registry, built-in workspace tools (read/search/edit/run), structured results, output caps, and tool execution lifecycle | P0 | 13 | Backlog | S5 | TL-1–6; CX-5a |
| 17 | PB-024 | Implement direct-mode agent tool loop and safe chat/tool rendering (headless loop first; EXP-1 depends on it) | P0 | 13 | Backlog | S5 | TL-*; CH-7; PI-8 |
| 18 | PB-020 | Implement context ingestion caps, deduplication, stale/reasoning/retry truncation, and explicit release | P0 | 13 | Backlog | S6 | CX-5–5c |
| 19 | PB-021 | Implement branch lifecycle, harness segmentation, validated structured summaries, folding, and reversible recall. *Re-scoped:* no Manager review and no subagent/escalation branch sources | P0 | 13 | Backlog | S6 | CX-3–4e; OCM §6.2, §9.4, §11 |
| 20 | PB-022 | Implement pressure ladder, budgeting and context assembly, last-resort compaction with rollback, and the basic context inspector. *Re-scoped (was 13):* task checkpoints, task revisions, and task/worker/queue visibility removed | P0 | 8 | Backlog | S7 | CX-6–7; CX-11–12; OCM §9 |
| 21 | PB-043 | **New.** Build the EXP-1 headless harness: disposable-repo runner, arms A–C (D, R SHOULD), metrics M1–M10, mock-endpoint dry run | P0 | 8 | Backlog | S7 | §6.10; TI-10 |
| 22 | PB-044 | **New.** Run EXP-1 on the reference models, analyze against `AC-EX-*`, write `docs/experiments/exp-1-results.md`, and log the gate decision | P0 | 5 | Backlog | S7 | §6.10; D26 |
| | | **EXP-1 GATE: Sprints 8+ are re-planned from its decision (GO-FULL / GO-TRUNCATION-FIRST / ITERATE / NO-GO)** | | | | | |
| 23 | PB-035 | Implement the project memory store: typed entries, status vocabularies, links, provenance, append-only revisions, SQLite schema with forward migrations, and the scrum-compatible schema fixture. *Re-scoped* from "persistent knowledge records + task checkpoints" | P0 | 8 | Backlog | S8 | MEM-1–6, MEM-10, MEM-12–15; AC-MEM-1–3, 5–6 |
| 24 | PB-045 | **New.** Implement memory tools, prompt conventions, context digest, and fold-to-memory promotion | P0 | 8 | Backlog | S8 | MEM-7–9; CX-4e; PI-11; AC-MEM-4 |
| 25 | PB-016 | Implement permission policy engine, approval UI, workspace trust, protected paths, and path confinement. *Reduced:* the reviewer-subagent auto-approve mode is deferred | P0 | 13 | Backlog | S8 | PM-1–8; PI-2–6; AC-SF-* |
| 26 | PB-046 | **New.** Build the Project Memory panel: list/filter, detail with links and provenance, edit (revision), create, archive | P1 | 5 | Backlog | S9 | MEM-11 |
| 27 | PB-017 | Deliver manual-mode workspace on an embedded editor component: CodeMirror spike first, then project open, file explorer, tabs, save, search, and file watching | P0 | 13 | Backlog | S9 | ED-1; ED-3–5; WIN-1–2; §3.5 |
| 28 | PB-018 | Implement terminal integration with ConPTY, streaming output, cancellation, and command timeouts | P1 | 8 | Backlog | S9 | ED-12–13; AC-ED-5 |
| 29 | PB-019 | Implement document service, optimistic concurrency, checkpoints, diff view, and file/task revert | P0 | 13 | Backlog | S10 | ED-6, ED-9–10; AC-ED-2/3/6 |
| 30 | PB-047 | **New.** Implement the `GitService` trait and git CLI backend: status, diff, stage/unstage, commit, branch list/create/switch; read-only model tools | P0 | 8 | Backlog | S10 | GIT-1–2, GIT-4–6; AC-GIT-1–4 |
| 31 | PB-048 | **New.** Build the Git panel: grouped changes, diff view, commit box, branch switcher | P1 | 5 | Backlog | S10 | GIT-3 |
| 32 | PB-025 | Implement changed-files panel and agent edit visualization. *Re-scoped (was 13):* per-hunk revert, follow-agent, and review-before-apply are SHOULD | P1 | 8 | Backlog | S11 | ED-7–8, ED-11 |
| 33 | PB-023 | Implement mode manifests and preliminary Plan / Code / Debug prompts. *Re-scoped (was 8):* Orchestrator prompt deferred | P1 | 5 | Backlog | S11 | SP-1–8 |
| 34 | PB-029 | Implement crash recovery, interrupted-run handling, and event/context/memory replay | P0 | 13 | Backlog | S11 | ARCH-6; DA-4; AC-RL-1 |
| 35 | PB-030 | Build synthetic session generator, retention harness, fault injection, and context-tier test suite | P0 | 13 | Backlog | S12 | TI-2–7; AC-CX-* |
| 36 | PB-031 | Build security injection corpus (including Git and memory payloads) and permission/path-scope regression suite | P0 | 8 | Backlog | S12 | PI-10; AC-SF-* |
| 37 | PB-032 | Run reference-model validation matrix and record measured provider/model profiles | P1 | 8 | Backlog | S12 | TI-8–9; D19–20 |
| 38 | PB-033 | Complete performance, 8-hour soak, Windows packaging, documentation, and release hardening | P0 | 13 | Backlog | S13 | NF-*; WIN-5; AC-RL-*; §6.9 |
| 39 | PB-026 | Implement orchestrator delegation, worker profiles, scoped execution packages, isolated subagent contexts, Manager-reviewed completion, and run state | P3 | 13 | Deferred | Post-MVP | OR-1–8; OCM §4, §5.3 |
| 40 | PB-027 | Implement loop/stuck detection, escalation report, bounded resolution, task revision tracking, and recovery after interruptions | P3 | 13 | Deferred | Post-MVP | OR-9–14; OCM §5.5, §12.5, §16 |
| 41 | PB-028 | Implement three-pane orchestrator / subagent / editor layout and run controls | P3 | 8 | Deferred | Post-MVP | OR-14; §8.1 |
| 42 | PB-037 | Implement structured task, subtask, and todo data model with native task tools, acceptance criteria, and task amendments | P3 | 8 | Deferred | Post-MVP | OCM §5, §5.3, §5.4 |
| 43 | PB-038 | Implement persistent Manager state and context epochs for reconstructable orchestration continuity | P3 | 8 | Deferred | Post-MVP | OCM §3.3, §9.7, §15.1 |
| 44 | PB-039 | Implement dependency-aware task scheduling with a dependency graph and sequential execution | P3 | 8 | Deferred | Post-MVP | OCM §7; ARCH-7; PR-9 |
| 45 | PB-040 | Implement worker profiles, scoped execution packages, and isolated worker execution | P3 | 8 | Deferred | Post-MVP | OCM §4, §5.3 |
| 46 | PB-041 | Implement explicit user approval, task completion review, task rollover, and task revision tracking | P3 | 8 | Deferred | Post-MVP | OCM §12, §16 |
| 47 | PB-049 | **New placeholder.** Full persistent knowledge base: semantic/hybrid search, source indexing, historical conversation retrieval, consolidation | P3 | TBD | Deferred | Post-MVP | `MASTER-SPEC.md` §8.3 Phases 8–10; OCM §10 |
| 48 | PB-050 | **New placeholder.** Multi-agent orchestration umbrella (Manager mode, workers, scheduler, escalation); reinstating it needs a Decisions Log entry | P3 | TBD | Deferred | Post-MVP | `MASTER-SPEC.md` §8.1; OCM |
| 49 | PB-051 | **New placeholder.** Scrum-style Backlog / Sprint / Task views over project memory (planned v2 layer) | P3 | TBD | Deferred | v2 | `MASTER-SPEC.md` §8.2; MEM-13 |
| 50 | PB-034 | PWA companion, LAN access, authentication, and remote approvals (mobile / remote agent supervision) | P3 | TBD | Deferred | Post-MVP | Post-MVP Phase 7 |
| 51 | PB-036 | Anthropic provider, per-subagent model selection, MCP, concurrent subagents, LSP/debugger, and other later extensions | P3 | TBD | Deferred | Post-MVP | `MASTER-SPEC.md` §8 |

### 5.2 Backlog refinement notes

- Split any 13-point PBI into smaller deliverable PBIs before pulling it into a sprint. The 13-point entries above are epics / capability groups, not necessarily sprint-sized stories.
- PB-001 through PB-007 represent the initial Phase 0 foundation. The exact split should be adjusted after repository inspection.
- The context manager is the product differentiator and has the highest implementation and test priority. However, the earliest work should establish the architecture and test seams that make it independently testable.
- The preflight guard must exist before the first real model request is sent; do not build a chat path that bypasses it.
- Do not defer the append-only event log until later. It is required from the first milestone.
- Do not implement post-MVP backlog items as part of MVP work.
- `Deferred` items stay in the backlog with their traceability; reinstating one requires a Decisions Log entry and a spec update. The only orchestration pieces the MVP keeps are those folding needs: the branch lifecycle and mechanical summary validation (PB-021) and per-run autonomy limits (PB-015/PB-024).
- Sprints 8+ are gated by the EXP-1 decision (`MASTER-SPEC.md` §6.10). Do not start them before `docs/experiments/exp-1-results.md` exists and the decision is in `docs/DECISIONS.md`.

### 5.2a Orchestration & context-management backlog reconciliation (2026-11-30)

> **Superseded 2026-12-09 by §5.2b.** Kept as a dated record. The PB-037–PB-041 items and the expansions of PB-026/PB-027 described here are now **Deferred**.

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

### 5.2b Rescope reconciliation (2026-12-09)

The Product Owner rescoped the MVP (spec v3.0, `docs/DECISIONS.md` D-019). Dispositions:

| PBI(s) | Disposition |
|---|---|
| PB-011, PB-012 | Kept. Now the first work after the rescope (Sprint 4); unchanged estimates. Each is a 13-point epic and is split at Sprint 4 planning |
| PB-015, PB-024 | Moved earlier (Sprint 5): EXP-1 needs a working tool loop. The headless loop lands first; chat/tool rendering can trail |
| PB-020, PB-021 | Moved earlier (Sprint 6). PB-021 loses Manager review and subagent/escalation branch sources and gains promotion candidates for project memory |
| PB-022 | Re-scoped 13 → 8: pressure ladder, assembly, compaction, basic inspector. Task checkpoints, task revisions, and task/worker/queue visibility removed |
| PB-043, PB-044 | New: EXP-1 harness and the run-and-decide item (Sprint 7) |
| PB-035 | Re-scoped to the project memory store; semantic retrieval and knowledge subagent move to deferred PB-049 |
| PB-045, PB-046 | New: memory tools/context integration and the memory panel |
| PB-016 | Kept, reduced (no reviewer-subagent mode), moved after the gate. Until then, the EXP-1 runner is confined to a disposable repository copy and its auto-approve mode is experiment-only |
| PB-017, PB-018, PB-019 | Kept; embedded CodeMirror 6 (spike first); moved after the gate |
| PB-047, PB-048 | New: Git service and Git panel |
| PB-023, PB-025 | Re-scoped down (three modes; hunk-level revert, follow-agent, review-before-apply are SHOULD) |
| PB-029, PB-030, PB-031, PB-032, PB-033 | Kept. PB-029 and PB-031 now also cover project memory and Git; PB-030 reuses the EXP-1 harness |
| PB-026, PB-027, PB-028, PB-037–PB-041 | **Deferred** (74 provisional points leave the critical path). PB-037–PB-041 were added on 2026-11-30 and are now deferred |
| PB-034, PB-036 | Deferred (unchanged) |
| PB-042 | New: `keyring` integration (K-009), prerequisite before real keys are used |
| PB-049–PB-051 | New deferred placeholders: full knowledge base, orchestration umbrella, scrum views |

**Effect on size, stated plainly:** provisional remaining MVP work moves from 296 to 251 points (about −15%), not dramatically smaller, because the rescope also adds the experiment, project memory, and Git. The benefit is ordering: the differentiator is validated first and 74 points of orchestration leave the critical path. Arithmetic uses this document's own provisional estimates; no new discovery was done.

**Dependencies (planning guidance):**

- Ledger and preflight (PB-011, PB-012) precede any new request path; the tool loop (PB-015, PB-024) precedes folding because segmentation heuristics observe tool activity.
- Truncation and folding (PB-020, PB-021), then pressure ladder and compaction (PB-022), then the harness (PB-043), then the run (PB-044). Arm A needs compaction; arms B and C need truncation and folding.
- PB-042 (keyring) must land before any run that uses a real API key. EXP-1 against local LM Studio endpoints needs no key.
- Memory (PB-035, PB-045) depends on the tool registry and the fold summary structure; the policy engine (PB-016) lands with it.
- IDE (PB-017–PB-019) and Git (PB-047, PB-048) are independent of folding but are gated by the experiment decision; see open question Q-005.

### 5.3 Sprint roadmap (indicative, from Sprint 4)

Sprints are 2 weeks (Q-001). Sprints 4–7 are the committed shape; 8+ are re-planned after the EXP-1 gate. Observed velocity was 29 points (Sprint 2) and 34 points (Sprint 3), taken from the estimates in this document.

| Sprint | Goal | PBIs | Points | Notes |
|---|---|---|---:|---|
| 4 | **Context core I:** the ledger and preflight guard exist before any further request path is added; credentials stored safely | PB-011, PB-012, PB-042 | 29 | **Gated on explicit PO authorization; not started** (`CLAUDE.md`) |
| 5 | **Tool loop:** registry, built-in tools, direct-mode loop with output caps | PB-015, PB-024 | 26 | Headless loop first |
| 6 | **Truncation and folding** | PB-020, PB-021 | 26 | Mock-endpoint tests at all tiers |
| 7 | **Compaction, harness, and the experiment** | PB-022, PB-043, PB-044 | 21 | Exit: EXP-1 result and gate decision recorded |
| 8 | Project memory and policy engine | PB-035, PB-045, PB-016 | 29 | After gate |
| 9 | IDE I: editor spike, explorer, terminal, memory panel | PB-046, PB-017, PB-018 | 26 | After gate |
| 10 | IDE II and Git | PB-019, PB-047, PB-048 | 26 | After gate |
| 11 | Agent edits, modes, crash recovery | PB-025, PB-023, PB-029 | 26 | After gate |
| 12 | Verification | PB-030, PB-031, PB-032 | 29 | After gate |
| 13 | Release hardening | PB-033 | 13 | After gate |

Total 251 provisional points over 10 sprints (about 20 weeks at the current cadence if velocity holds, which is unproven). Under GO-TRUNCATION-FIRST, PB-021 shrinks and polish items are trimmed; under NO-GO, Sprints 8+ are cancelled.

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
| Q-003 | Confirm whether orchestrator remains read-only by default | Orchestrator policy | Closed 2026-12-09: moot while orchestration is deferred (D-019) | Closed |
| R-007 | EXP-1 shows folding/truncation gives no benefit, so the core thesis fails | Product direction | Gate placed before memory, IDE, and Git; decision rule and one ITERATE pass defined in `MASTER-SPEC.md` §6.10 | Open |
| R-008 | EXP-1 validity: small sample, weak baseline, training-data contamination, task selection bias | A misleading GO or NO-GO | Pre-registered thresholds, Arm D (sliding window) and Arm R (unconstrained) as controls, contamination check, report intervals and failed runs; state that it gates, not proves | Open |
| R-009 | Wall-clock/compute cost of ≥ 72 long agent runs on local 35B-A3B models is unknown | Schedule | Mock dry run, then a pilot to measure cost per run before committing the run budget; any reduction in arms or tasks needs a Decisions Log entry | Open |
| R-010 | Agent-written project memory becomes a persistent prompt-injection vector | Security | `PI-11`: memory is data, never pinned, provenance-tagged, revisioned, size/rate-limited; memory payloads in the injection corpus | Open |
| R-011 | Embedded-editor spike fails, or IDE scope creeps into building editor features | Schedule | Phase 5 spike gate with Monaco fallback; `ED-*` downgrades; non-goal in spec §1.4 | Open |
| R-012 | Deferred orchestration pieces re-enter through folding or memory work | Scope creep | Any reinstatement needs a Decisions Log entry; keep only the branch lifecycle and validation | Open |
| R-013 | A real API key is used before the credential store exists (K-009) | Secret exposure | PB-042 lands in Sprint 4; local endpoints only until then | Open |
| R-014 | Memory schema is too weak or too heavy for later scrum views | v2 rework | `MEM-13` constraint and the AC-MEM-5 fixture test | Open |
| Q-004 | EXP-1 candidate repository, task set, compute budget, and threshold confirmation | Experiment design | Spec §9.2 item 6 | Open |
| Q-005 | Should an EXP-1 result block all of Sprints 8+, or only memory and context-dependent work (explorer, terminal, and Git do not depend on it)? | Gate scope | Spec §9.2 item 7; current draft blocks all | Open |
| Q-006 | Git backend: system `git` CLI vs libgit2/`gix`; are mutating Git tools ever exposed to the model? | Git design | Spec §9.2 item 8 | Open |
| Q-007 | Project memory storage: database only vs mirrored repo files; confirm the six types and status vocabularies | Memory design | Spec §9.2 item 9 | Open |
| Q-008 | Confirm `ED-7`, hunk-level revert, and `ED-11` move from MUST to SHOULD | Editor scope | Spec §9.2 item 10 | Open |

## 8. Release-level milestones

Use these as roadmap checkpoints, not as fixed-date commitments. Re-sequenced 2026-12-09 (previous M2–M5 are replaced; history is in the change log).

| Milestone | Scope | Exit condition | Status |
|---|---|---|---|
| M0 — Foundation | Workspace, Tauri shell, command/event API, SQLite/event log, settings, logging, provider ping | App launches, persists settings/events, reaches configured endpoint | Done (Sprint 1) |
| M1 — Streaming chat | OpenAI-compatible provider, streaming, normalization, request queue, mock endpoint, basic chat UI | Streaming chat works against the mock; AC-PR-1 passes | Done (Sprint 3, delivered 2026-12-01). Live LM Studio smoke (AC-PR-2) not recorded as run |
| M2 — Context core | Ledger, token estimation, preflight guard, keyring, tool loop, truncation, folding, compaction, basic inspector, EXP-1 harness | AC-CX-1–4 and 7–9 pass on the mock at all tiers; harness runs end to end | Not started (Sprint 4 gated on PO authorization) |
| M3 — Validation gate (EXP-1) | Run the experiment on the reference models and decide | `docs/experiments/exp-1-results.md` exists; decision logged | Not started |
| M4 — Project memory + safe tool use | Memory store/tools/UI, policy engine, approvals, workspace trust, injection defenses, modes | AC-MEM-*, AC-SF-*, Scenario H pass | Not started (gated by M3) |
| M5 — IDE surface + Git | Editor spike and integration, explorer, tabs, terminal, document service, diff, checkpoints, Git panel | AC-ED-*, AC-GIT-*, Scenarios A, B, I pass | Not started (gated by M3) |
| M6 — Hardening/release | Crash recovery, soak/performance, reference-model testing, settings, docs, Windows packaging | All blocking criteria and Scenarios A, B, C, F, G, H, I pass | Not started (gated by M3) |
| (Deferred) Orchestration | Manager, workers, scheduler, escalation, three-pane UI | Previously M5; AC-OR-* and Scenarios D, E now in spec §8.1 | Deferred |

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
| 2026-12-09 | **Rescoped the MVP** (spec v3.0, `docs/DECISIONS.md` D-019 to D-024): chat with tool calling, embedded IDE surface (CodeMirror 6 recommended), Git tools, context folding/truncation, and project memory. Deferred (not deleted) orchestration/subagents (PB-026–028, PB-037–041), the full knowledge base, and mobile/remote supervision. Re-sequenced Sprint 4 onward: ledger and preflight, tool loop, truncation and folding, compaction plus the EXP-1 validation experiment (gate), project memory, then IDE/Git. Added PB-042–PB-051 and a Sprint roadmap; re-scoped PB-021, PB-022, PB-023, PB-025, PB-035. Marked §5.2a superseded. Added risks R-007–R-014 and questions Q-004–Q-008; closed Q-003. No code was changed. | Product Owner rescope; reconcile the backlog and milestones with the new spec per §9 |

---

## 10. Agent startup procedure

At the start of every implementation session:

1. Read `MASTER-SPEC.md` and this document.
2. Inspect the repository, current Git status, and relevant project documentation.
3. Confirm the current sprint and Sprint Goal; do not assume this is still Sprint 1. Sprint 4 requires explicit PO authorization, and Sprints 8+ require a recorded EXP-1 decision.
4. Identify the highest-priority unblocked Sprint Backlog task.
5. Check dependencies and acceptance criteria before coding.
6. Make a small implementation plan and proceed without broadening scope.
7. Run relevant tests and record actual results.
8. Update task status, checkpoint notes, risks, decisions, and backlog items before ending the session.

At the end of a sprint, facilitate the Sprint Review and Retrospective, return unfinished work to the Product Backlog for re-ordering, and create the next Sprint Backlog with the Product Owner's priorities.

---

**Authority reminder:** If this document and `MASTER-SPEC.md` disagree, follow `MASTER-SPEC.md` while surfacing the discrepancy. Do not silently alter the product specification.