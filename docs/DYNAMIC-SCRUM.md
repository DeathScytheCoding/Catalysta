# Catalysta — Dynamic Scrum Product Backlog & Sprint Plan

> **Agent maintenance directive — keep this document current.** The implementing agent MUST update this Scrum document continuously as requirements change and as the project progresses. Keep the Product Backlog ordered, revise estimates and acceptance criteria when new information is learned, add or update risks and decisions, and maintain an accurate Sprint Backlog and status. Update it at the end of each meaningful work session and before/after each sprint event. Never silently change the authoritative requirements: reconcile changes with `MASTER-SPEC.md` and record architectural or scope decisions in the Decisions Log and the main specification as appropriate.

| Field | Value |
|---|---|
| Product | Catalysta (working name; confirm branding separately) |
| Source of truth | `MASTER-SPEC.md` — v3.2 (context-first MVP re-scope, plan-review corrections, PO decisions), 2026-12-09 |
| Document role | Living Scrum planning and execution record; subordinate to `MASTER-SPEC.md` |
| Current state | Pre-MVP. Sprints 1–4 Done (Sprint 3 merged to `main` 2026-12-10 via PR 4; Sprint 4 merged 2026-12-11 via PR 5, [`plans/sprint-4.md`](../plans/sprint-4.md)). Sprint 5 Done (authorized 2026-12-11, D-041; merged to `main` 2026-12-11 via PR 6, [`plans/sprint-5.md`](../plans/sprint-5.md)). Sprint 6 Done (authorized 2026-12-12, D-045; merged to `main` 2026-12-16 via PR 8, [`plans/sprint-6.md`](../plans/sprint-6.md)). **Sprint 7 authorized by the PO 2026-12-16 (D-063) on `sprint/sprint-7`; plan decisions S7-Q1–Q10 approved as recommended (D-064); in progress** ([`plans/sprint-7.md`](../plans/sprint-7.md)). **Re-scoped 2026-12-09 (spec v3.0, Decisions D-019):** the MVP is now chat with tool calling, an embedded IDE surface, Git tools, context folding/truncation (the differentiator), and project memory. Orchestration/subagents, the full knowledge base, and mobile/remote supervision are **Deferred**, not deleted. An early validation experiment (EXP-1, end of Sprint 7) gates Sprints 8+. **Plan review 2026-12-09 (D-025):** pre-gate work re-sequenced so the EXP-1 harness and Arm R pilot start in Sprints 5–6; PB-022 and PB-024 split; Sprint 4 scope now includes moving chat state into the core. **PO decisions 2026-12-09 (D-026):** only project memory waits for EXP-1; EXP-1 analysis paired, Arm D required, rule gaps closed; path confinement in PB-015; one decision log. **Further decisions (D-027):** EXP-1 rewritten around the two product claims (W1 existing large project; W2 build an app from one prompt) on one model; DCG defined; Git CLI with no mutating model tools; memory in SQLite only; three modes; D-020–D-024 accepted. Open PO decisions: D-044 (proposed). |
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
8. Agents may inspect Git status, diffs, and history. They stage, commit, or push only when the user asks, never directly to `main`; changes reach `main` only through a pull request (`CLAUDE.md`).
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
- The change is integrated into the working branch, and reaches `main` only through a pull request; an agent commits only when the user asks.
- The Product Owner can inspect or demonstrate the result.

For cross-cutting infrastructure, also verify that interfaces remain testable independently of the UI and that state changes are represented by persisted, ordered events where required.

## 5. Product Backlog

The backlog is ordered by a combination of product value, architectural dependency, risk reduction, and MVP criticality. It is not a promise that every item will be implemented in the order shown; reordering requires the Product Owner's direction or a documented refinement rationale. Initial story points are rough planning estimates, not commitments.

**Priority scale:** P0 = foundational / release-critical; P1 = required MVP capability; P2 = MVP supporting capability; P3 = post-MVP or optional.  
**Status values:** `Backlog`, `Planned` (in a drafted sprint plan awaiting PO authorization), `Ready`, `In Progress`, `Blocked`, `Done`, `Deferred`.  
**Estimate:** Fibonacci points (1, 2, 3, 5, 8, 13); `TBD` means discovery is required before estimation.

### 5.1 Ordered Product Backlog

> **Re-sequenced 2026-12-09** around the context ledger, folding, the EXP-1 validation experiment, project memory, then IDE/Git (`MASTER-SPEC.md` §7). The `Target` column is indicative; Sprints 8+ are re-planned after the EXP-1 gate, which since D-026 blocks only project memory. Estimates for retained PBIs are unchanged except where marked *re-scoped*; all estimates remain provisional.

| Order | ID | Epic / Product Backlog Item | Priority | Estimate | Status | Target | Requirement traceability |
|---:|---|---|---|---:|---|---|---|
| 1 | PB-001 | Establish repository/workspace structure and a buildable Windows-first Tauri + React/TypeScript + Rust application shell | P0 | 5 | Done | S1 | Phase 0; ARCH-1–5; PD-02 |
| 2 | PB-002 | Define the UI-agnostic Rust core command/event contract and Tauri IPC adapter boundary | P0 | 8 | Done | S1 | ARCH-1–5 |
| 3 | PB-003 | Implement append-only, sequence-numbered, persisted event log from the first milestone | P0 | 8 | Done | S1 | ARCH-3; DA-3 |
| 4 | PB-004 | Add SQLite persistence foundation, WAL configuration, migrations, and persistence trait | P0 | 8 | Done | S1 | DA-1; PD-12 |
| 5 | PB-005 | Add structured logging, diagnostics foundation, and secret-redaction conventions | P0 | 3 | Done | S1 | NF-4; DA-5 |
| 6 | PB-006 | Add persisted application settings framework and initial settings model | P0 | 5 | Done | S2 | Phase 0; §4.10 |
| 7 | PB-007 | Implement provider abstraction and OpenAI-compatible endpoint connectivity / ping | P0 | 8 | Done | S2 | PR-1–3; Phase 0 |
| 8 | PB-008 | Build deterministic OpenAI-compatible mock endpoint for provider and context tests | P0 | 8 | Done | S2 | TI-1 |
| 9 | PB-009 | Implement normalized internal message, response, usage, and tool-call data model | P0 | 8 | Done | S2 | PR-3; TL-1 |
| 10 | PB-010 | Implement streaming OpenAI-compatible chat transport, cancellation, error mapping, and retries | P0 | 13 | Done | S3 | PR-1; PR-8; AC-PR-1 |
| 11 | PB-011 | Implement immutable context ledger and computed working-context view. *Includes (plan review 2026-12-09):* move conversation state from the frontend into the core, persist user messages (today only assistant turns are saved, K-015), route the existing Sprint 3 chat path through the ledger, and define how the ledger relates to the event log. Estimate to be revisited at Sprint 4 planning | P0 | 13 | Done | S4 | CX-1–3; DA-1; ARCH-2; CH-4 |
| 12 | PB-012 | Implement token estimation, output/reasoning reservation, calibration model, and request preflight guard (single invariant `estimate ≤ InputBudget`); request streamed usage (`stream_options.include_usage`) and handle servers that send none (K-016) | P0 | 13 | Done | S4 | CX-6; CX-8; PR-10; PR-12; AC-CX-1 |
| 13 | PB-013 | Implement serialized request queue and priority policy for foreground / summarization / folding requests | P0 | 8 | Done | S3 | ARCH-7; PR-9 |
| 14 | PB-014 | Build basic chat UI with streaming output, context meter, cancellation, and persisted conversation resume. *Note (2026-12-09):* resume restores assistant turns only; user messages are not persisted (K-015, fixed under PB-011) *Update (2026-12-10):* chat bubbles for user turns with plain assistant replies, a collapsed grey "Thought" block fed by `reasoning_content`/`reasoning`/`<think>` (display and persistence of the text only; ledger and context exclusion stay in PB-011), minimal safe markdown, and a "User cancelled." note. | P0 | 13 | Done | S3 | CH-1; CH-3; CH-4; CH-6 |
| 15 | PB-042 | **New.** Integrate the OS credential store (`keyring`) for provider API keys; resolves K-009. Prerequisite before any real API key is used | P0 | 3 | Done | S4 | DA-5; §3.4; D-015; K-009 |
| 16 | PB-015 | Implement tool registry, built-in workspace tools (read/search/edit/run), structured results, output caps, and tool execution lifecycle. *Includes (D-026):* path canonicalization and confinement to the workspace root (`PI-6`, moved from PB-016); re-estimate at Sprint 5 planning. *Split 2026-12-11 (D-041):* write tools and `run_command` moved to PB-057; ingestion caps `CX-5`(a) moved here from PB-020 because every EXP-1 arm shares them | P0 | 8 | Done | S5 | TL-1–6; CX-5a; PI-6 |
| 16a | PB-057 | **New (split from PB-015, D-041).** Write tools `edit_file` (exact single-match replace with a version check), `write_file`, `delete_file`, and `run_command` (child process, timeout, cancellation, Job Object tree kill, configurable shell, capped output) | P0 | 5 | Done | S5 | TL-2; TL-5; PI-6 |
| 17 | PB-024 | Implement the direct-mode agent tool loop, headless (the EXP-1 runner depends on it), with per-run autonomy limits. *Re-scoped (was 13):* chat tool-call rendering split out to PB-053 | P0 | 8 | Done | S5 | TL-*; PM-7 |
| 18 | PB-043 | **New.** Build the EXP-1 headless harness: disposable-working-copy runner for W1 tasks and W2 build-from-a-prompt sessions, hidden-suite scoring, metrics M1–M13, mock-endpoint dry run. Arms are added as their features land (R first, then A, D, B, C). *Moved earlier (was S7)* so the Arm R pilot can start. *Sprint 5 planning:* lives in a new crate `catalysta-exp` so experiment-only auto-approve never ships in the app (D-041) | P0 | 8 | Done | S5 | §6.10; TI-10 |
| 19 | PB-020 | Implement context ingestion caps, deduplication, stale/reasoning/retry truncation, and explicit release. *Split 2026-12-12 (D-046):* `context_release`, `context_recall`, and the anti-thrash hold moved to PB-058; ingestion caps already moved to PB-015 (D-041) | P0 | 8 | Done | S6 | CX-5–5c |
| 19a | PB-058 | **New (split from PB-020, D-046).** `context_release` and `context_recall` tools (arms B and C, and the product), recall hold period and hysteresis (`CX-5c`), M8 thrash counters | P0 | 3 | Done | S6 | CX-5a; CX-5c; CX-4d |
| 20 | PB-022 | Implement pressure ladder, budgeting and context assembly, and last-resort compaction with rollback. *Re-scoped (was 8; 13 before the rescope):* the inspector UI is split out to PB-052. *Moved earlier (was S7):* Arm A needs compaction. *Re-estimated 2026-12-12 (D-046, 5 → 8):* gains the server-overflow retry deferred from PB-012 (D-029) and the chat's compaction marker | P0 | 8 | Done | S6 | CX-6–7; CX-11; OCM §9 |
| 21 | PB-054 | **New.** EXP-1 pilot: Arm R runs to keep only W1 tasks the model can solve, check W2 apps exceed 3× W, measure wall-clock cost per run, and freeze the subjects and run count | P0 | 3 | Done | S6 | §6.10; Q-004; R-009 |
| 21a | PB-059 | **New (D-046).** EXP-1 Arms A, B, and D in the harness: per-conversation `ContextPolicy`, the experiment-only sliding window, M5 and M8 measured, mock dry run of R, A, B, D, and a live 32k smoke | P0 | 3 | Done | S6 | §6.10 |
| 21b | PB-060 | **New (D-050).** `CX-9` per-message cap: a user message over 2,000 tokens keeps its first 2,000 tokens pinned and the rest becomes a truncatable, recallable attachment (rule (h), `context_release`) | P0 | 2 | Done | S6 | CX-9; K-033 |
| 21c | PB-061 | **New (D-051).** Frontend design foundation. *First, design concepts:* five distinct whole-app designs made with the frontend-design skill, each shown as a mockup of the same screens (Chat with a streamed reply, thinking, and the context meter; Provider settings; the shell with room for the later IDE panes), for the PO to compare and pick one; nothing is built before the pick. *Then, from the chosen design:* design tokens (colour for light and dark, type, spacing, radius, motion) as CSS custom properties; an app shell with a navigation rail and grid areas for the IDE panes of Sprints 10–11; shared control styles (buttons, fields, selects, checkboxes, notices, sections, the context meter); Chat and Provider settings moved onto them; `Chat.tsx` split into smaller components; the Sprint 1 event-log demo shown in development builds only. No behaviour change. Resolves K-010 | P1 | 8 | Done | S6 | NF usability; K-010 |
| 22 | PB-055 | **New (D-027).** Author the EXP-1 subjects: measure Catalysta's repository against the W1 size rule and pick W1 tasks; write ≥ 2 W2 app prompts (≥ 20 numbered requirements each) with hidden acceptance suites, stored under `experiments/exp-1/` and excluded from working copies (D-041) | P0 | 5 | Done | S5 | §6.10 |
| 23 | PB-021 | Implement branch lifecycle, harness segmentation, validated structured summaries, folding, and reversible recall. *Re-scoped:* no Manager review and no subagent/escalation branch sources. *Split 2026-12-16 (D-064):* the model-declared branch tools move to PB-073; promotion to memory (`CX-4e`) stays with PB-045 | P0 | 8 | In review | S7 | CX-3–4d; OCM §6.2, §9.4, §11 |
| 23a | PB-073 | **New (split from PB-021, D-064).** Model-declared branches: `context_branch_open(label)` and `context_branch_close(outcome, summary)`, per-profile exposure, model-supplied summaries validated by `CX-4c`. **Gated** with project memory: not built under GO-TRUNCATION-FIRST | P1 | 3 | Backlog | After the gate | CX-3 source 3; CX-4b (1) |
| 23b | PB-071 | **New (D-064).** EXP-1 Arm C in the harness: `plan::arm("C")`, M6 (folds, compression, first-pass validity), a check that A, B, D send the same requests as the frozen runner's commit, a five-arm mock dry run, and a live smoke of C at 32k | P0 | 3 | In review | S7 | §6.10 Arm C, M6; TI-10 |
| 23c | PB-072 | **New (D-064).** EXP-1 retention probes (M7): offline after each run from its ledger, at the middle and last step, one request per checkpoint, scored by containment; the decision-needle-in-summary check (`AC-CX-5`) | P0 | 3 | In review | S7 | §6.10 needles, M7, AC-EX-4; TI-3 |
| 23d | PB-074 | Experimental mechanical execution-state extractor (RX-1); extend existing CX-4/7 paths without changing EXP-1; deterministic evidence, conflict protection and recall tests | P0 | 5 | Backlog | After EXP-1 | RX-1; PB-021; PB-022 |
| 23e | PB-075 | Experimental transparent and hybrid compaction policies; atomic preflight, validation/rollback, trust and audit; keep model-summary baseline | P0 | 8 | Backlog | After EXP-1 | RX-2; PB-074; PB-021; PB-022 |
| 23f | PB-076 | EXP-2 paired continuation and Compact-Bench integration: pin upstream code/data, run production/mechanical controls, retention and isolated task pilot; adapter and provenance; compare strategies using task success, damage and retention | P0 | 5 | Backlog | After EXP-1 | RX-7; PB-074–075; PB-030; PB-043 |
| 23g | PB-083 | Evaluate and integrate CompAct-Bench as a distinct EXP-2 secondary suite: confirm runnable public subset/licensing, pin cutoff/retention protocol and measure paired continuation; preserve upstream vs adapted results | P0 | 5 | Backlog | After EXP-1; PB-076 pilot | RX-7; PB-074–076 |
| 24 | PB-044 | **New.** Run EXP-1 on the reference models, analyze against `AC-EX-*`, write `docs/experiments/exp-1-results.md`, and log the gate decision | P0 | 5 | In review | S7 | §6.10; D-022 |
| | | **EXP-1 GATE (GO-FULL / GO-TRUNCATION-FIRST / ITERATE / NO-GO): only project memory (PB-035, PB-045, PB-046) waits for it (D-026). Everything below may proceed while the experiment runs** | | | | | |
| 24a | PB-062 | **New (D-052).** Refactor sprint baseline: measure before changing anything. Benchmarks and timings for the hot paths (preflight and token estimation, view rebuild, Tier-1 batch, compaction, ledger reads and writes, tool execution, streaming, the chat UI under long conversations), a duplication and size survey, and the targets each later item is judged against | P1 | 3 | Backlog | S8 | NF performance; D-052 |
| 24b | PB-063 | **New (D-052).** Reduce redundant code across the workspace: shared helpers for repeated patterns (error mapping, test fixtures and mocks, IPC wiring, the frontend's event handling), long functions split (for example `run_step_in_slot`, `relieve`, `compact_now`), crate boundaries decided where they ease testing, dead code removed. Code the gate decision retires is removed, not refactored. No behaviour change: every gate green and the soak unchanged | P1 | 8 | Backlog | S8 | ARCH-1–5; D-052 |
| 24c | PB-064 | **New (D-052).** Efficiency and performance: fix what PB-062 measured as slow or wasteful (allocations and clones, repeated token counting, SQLite query and transaction shape, re-renders in long chats), each change judged against its baseline and kept only if it helps | P1 | 8 | Backlog | S8 | NF performance; D-052 |
| 25 | PB-035 | Implement the project memory store: typed entries, status vocabularies, links, provenance, append-only revisions, SQLite schema with forward migrations, and the scrum-compatible schema fixture. *Re-scoped* from "persistent knowledge records + task checkpoints" | P0 | 8 | Backlog | S9 | MEM-1–6, MEM-10, MEM-12–15; AC-MEM-1–3, 5–6 |
| 26 | PB-045 | **New.** Implement memory tools, prompt conventions, context digest, and fold-to-memory promotion | P0 | 8 | Backlog | S9 | MEM-7–9; CX-4e; PI-11; AC-MEM-4 |
| 27 | PB-016 | Implement permission policy engine, approval UI, workspace trust, protected paths, and path confinement. *Reduced:* the reviewer-subagent auto-approve mode is deferred. Path canonicalization and workspace confinement moved to PB-015 (D-026); protected paths stay here. *Re-scoped 2026-12-11 (D-044):* per-chat modes Ask / Custom / Unchained replace Ask me / DCG / Full-send; adds the scope model (sandbox per chat, project root, trusted folders), read-anywhere with sensitive-path prompts, hard-denied paths, saved command-prefix rules with a chain-splitting parser for PowerShell, cmd, and POSIX shells, reply-to-deny, catastrophic-command prompts, and projects with a trust dialog (overlaps PB-017's project open). Estimate to be revisited at planning; likely to split. *D-055:* project instruction files loaded as trusted instructions are protected paths | P0 | 13 | Backlog | S9 | PM-1–13; PJ-1–5; PI-2–6; PI-9; AC-SF-* |
| 28 | PB-053 | *Pulled forward to Sprint 7 (D-064, S7-Q9).* **New (split from PB-024).** Chat tool-call display and safe rendering: collapsible tool calls and results, sanitized markdown, no remote resources, Unicode tricks flagged *Partly delivered early (2026-12-10):* minimal safe markdown (no raw HTML, images blocked, links shown as text with their destination). Remaining: link click-through, Unicode-trick flagging, tool-call display. *Done in S7 (2026-12-17), in review.* | P0 | 5 | In review | S7 | CH-1; CH-7; PI-8; AC-SF-4 |
| 28a | PB-065 | **New (D-053).** Message timestamps: each message shows when it was sent or finished on the line under it (the line where the live "Writing…" state shows while a reply streams). A user setting shows or hides them (default to be decided); resumed conversations show the stored times | P2 | 2 | Backlog | TBD | CH-1; CH-4 |
| 28b | PB-066 | **New (D-054).** Loading messages while a reply is written: the status line under a streaming message (D-053) rotates through short, varied messages instead of a fixed "Writing…", as Claude's apps do. The list of messages is written later with the PO; respects reduced motion | P2 | 2 | Backlog | TBD | CH-1 |
| 29 | PB-046 | **New.** Build the Project Memory panel: list/filter, detail with links and provenance, edit (revision), create, archive | P1 | 5 | Backlog | S10 | MEM-11 |
| 30 | PB-017 | Deliver manual-mode workspace on an embedded editor component: CodeMirror spike first, then project open, file explorer, tabs, save, search, and file watching | P0 | 13 | Backlog | S10 | ED-1; ED-3–5; WIN-1–2; §3.5 |
| 31 | PB-018 | Implement terminal integration with ConPTY, streaming output, cancellation, and command timeouts | P1 | 8 | Backlog | S10 | ED-12–13; AC-ED-5 |
| 32 | PB-052 | **New (split from PB-022).** Basic context inspector UI: usage bar by category, item list with states and token counts, operations timeline, pin/fold/drop/recall controls | P1 | 3 | Backlog | S10 | CX-12; CH-6 |
| 33 | PB-019 | Implement document service, optimistic concurrency, checkpoints, diff view, and file/task revert | P0 | 13 | Backlog | S11 | ED-6, ED-9–10; AC-ED-2/3/6 |
| 34 | PB-047 | **New.** Implement the `GitService` trait and git CLI backend: status, diff, stage/unstage, commit, branch list/create/switch; read-only model tools | P0 | 8 | Backlog | S11 | GIT-1–2, GIT-4–6; AC-GIT-1–4 |
| 35 | PB-048 | **New.** Build the Git panel: grouped changes, diff view, commit box, branch switcher | P1 | 5 | Backlog | S11 | GIT-3 |
| 36 | PB-025 | Implement changed-files panel and agent edit visualization. *Re-scoped (was 13):* per-hunk revert, follow-agent, and review-before-apply are SHOULD | P1 | 8 | Backlog | S12 | ED-7–8, ED-11 |
| 37 | PB-023 | Implement mode manifests and preliminary Plan / Code / Debug prompts. *Re-scoped (was 8):* Orchestrator prompt deferred. *Widened (D-055):* nine bundled prompts (three modes × Small / Medium / Large) starting from the PO's V3 set, reviewed against the tools actually registered; one prompt per request chosen by the profile's size and the chat's mode; a default describes only the mode's allowlisted tools. *D-056:* Plan's write tools limited to `.md` files in code. Estimate to be revisited at planning | P1 | 5 | Backlog | S12 | SP-1–9; AC-SP-1, AC-SP-3 |
| 37a | PB-067 | **New (D-055).** Completion protocol: the `attempt_final` control tool, the `awaiting_review` and `replied` run states, Accept & Finish in chat, typed feedback starting a new run, rejection of mixed, empty, duplicate, and stale calls, pending reviews kept across restarts, headless auto-accept, and the bounded corrective note. Not used by EXP-1 | P1 | 5 | Backlog | Unscheduled | TL-2; TL-7; CH-9; AC-SP-4–6; AC-SF-9 |
| 37b | PB-068 | **New (D-055).** Prompt size per provider profile (default from the context window, never silently overridden, fixed-overhead warning) and prompt overrides in the app's data directory with fallback, restore, and run records (size, mode, source, hash); storage keyed by prompt set so profiles can follow | P1 | 3 | Backlog | Unscheduled | SP-3; SP-4; SP-9; PR-2; AC-SP-1–3 |
| 37c | PB-069 | **New (D-055).** System Prompts settings page: size and mode pickers, prompt editor (embedded editor component where available), save, discard, restore default, customised marker, unsaved-changes warning, live token estimate and size warnings. Builds on PB-061's controls and PB-068's storage | P2 | 5 | Backlog | Unscheduled | §4.10; SP-3; SP-4; AC-SP-2 |
| 37d | PB-070 | **New (D-055).** Prompt experiment after the EXP-1 gate: V3 prompts against shorter variants, and `attempt_final` with and without the corrective note, measured by completion rate, correctness, tokens per completed task, redundant reads, invalid calls, early stops, context exhaustion, and revisions. Uses the `catalysta-exp` harness; does not change EXP-1's frozen conditions | P2 | TBD | Backlog | Unscheduled | SP-1; SP-4; TL-7 |
| 37e | PB-077 | Structured safe tool-call recovery: classify, repair unambiguous syntax only, validate again, bound retry; scripted fault injection and live EXP-4 comparison | P1 | 5 | Backlog | After EXP-1 | RX-3; PB-015; PB-024; PB-031 |
| 37f | PB-078 | EXP-3 optional evidence-gated completion experiment; compare prompt-only workflow with mechanical verifier using recorded tool evidence; preserve user review and mode permissions | P1 | 5 | Backlog | After EXP-1 | RX-4; PB-070; TL-7 |
| 37g | PB-079 | Extend provider profiles with experimental context/recovery configuration; record model/backend/version, quantization and profile provenance; keep guards and permissions invariant | P1 | 3 | Backlog | After EXP-1 | RX-5; PB-070; TI-8 |
| 37h | PB-080 | EXP-5 cross-model configuration matrix: extend PB-070/PB-032 rather than duplicate their existing prompt experiments; measure paired task success, retention, recovery and cost | P1 | 5 | Backlog | After EXP-1 | RX-5; PB-079; PB-032 |
| 37i | PB-084 | Integrate BFCL V4 selected function-call and multi-turn cases for EXP-4/5; compare same model before/after recovery, preserve tool authorization, distinguish upstream vs adapted scores | P1 | 5 | Backlog | After EXP-1; PB-077 | RX-7; PB-077; PB-080 |
| 37j | PB-085 | Evaluate LongMemEval-V2 (agent experience and reuse) with typed lexical project memory; pin public tasks and compare matched memory-enabled/disabled runs, with provenance and abstention | P1 | 5 | Backlog | After EXP-1 GO; PB-035/045 | RX-6–7; PB-035; PB-045 |
| 38 | PB-029 | Implement crash recovery, interrupted-run handling, and event/context/memory replay | P0 | 13 | Backlog | S12 | ARCH-6; DA-4; AC-RL-1 |
| 39 | PB-030 | Build synthetic session generator, retention harness, fault injection, and context-tier test suite | P0 | 13 | Backlog | S13 | TI-2–7; AC-CX-* |
| 40 | PB-031 | Build security injection corpus (including Git and memory payloads) and permission/path-scope regression suite | P0 | 8 | Backlog | S13 | PI-10; AC-SF-* |
| 41 | PB-032 | Run reference-model validation matrix and record measured provider/model profiles, including the project-memory checks (dead-end re-exploration, decision recall after restart; SHOULD, D-026) | P1 | 8 | Backlog | S13 | TI-8–9; PD-19–PD-20 |
| 42 | PB-033 | Complete performance, 8-hour soak, Windows packaging, documentation, and release hardening | P0 | 13 | Backlog | S14 | NF-*; WIN-5; AC-RL-*; §6.9 |
| 42a | PB-086 | Implement benchmark reporting and release workflow: versioned reports, README best released results, historical release-note deltas/regressions, missing-data labels and comparison provenance | P1 | 3 | Backlog | Before first scored public release report | RX-9; PB-076; PB-083–085 |
| 43 | PB-026 | Implement orchestrator delegation, worker profiles, scoped execution packages, isolated subagent contexts, Manager-reviewed completion, and run state | P3 | 13 | Deferred | Post-MVP | OR-1–8; OCM §4, §5.3 |
| 44 | PB-027 | Implement loop/stuck detection, escalation report, bounded resolution, task revision tracking, and recovery after interruptions | P3 | 13 | Deferred | Post-MVP | OR-9–14; OCM §5.5, §12.5, §16 |
| 45 | PB-028 | Implement three-pane orchestrator / subagent / editor layout and run controls | P3 | 8 | Deferred | Post-MVP | OR-14; §8.1 |
| 46 | PB-037 | Implement structured task, subtask, and todo data model with native task tools, acceptance criteria, and task amendments | P3 | 8 | Deferred | Post-MVP | OCM §5, §5.3, §5.4 |
| 47 | PB-038 | Implement persistent Manager state and context epochs for reconstructable orchestration continuity | P3 | 8 | Deferred | Post-MVP | OCM §3.3, §9.7, §15.1 |
| 48 | PB-039 | Implement dependency-aware task scheduling with a dependency graph and sequential execution | P3 | 8 | Deferred | Post-MVP | OCM §7; ARCH-7; PR-9 |
| 49 | PB-040 | Implement worker profiles, scoped execution packages, and isolated worker execution | P3 | 8 | Deferred | Post-MVP | OCM §4, §5.3 |
| 50 | PB-041 | Implement explicit user approval, task completion review, task rollover, and task revision tracking | P3 | 8 | Deferred | Post-MVP | OCM §12, §16 |
| 51 | PB-049 | **New placeholder.** Full persistent knowledge base: semantic/hybrid search, source indexing, historical conversation retrieval, consolidation | P3 | TBD | Deferred | Post-MVP | `MASTER-SPEC.md` §8.3 Phases 8–10; OCM §10 |
| 51a | PB-081 | Advanced hierarchical memory consolidation and hybrid retrieval experiments; no separate compactor required initially | P3 | TBD | Deferred | Post-MVP | RX-6; PB-049 |
| 51b | PB-082 | EXP-6 compare single-agent, shared-history workers, isolated workers and structured handoffs with verified evidence; sequential same-model first | P3 | TBD | Deferred | Post-MVP | RX-8; PB-026; PB-037–041 |
| 52 | PB-050 | **New placeholder.** Multi-agent orchestration umbrella (Manager mode, workers, scheduler, escalation); reinstating it needs a Decisions Log entry | P3 | TBD | Deferred | Post-MVP | `MASTER-SPEC.md` §8.1; OCM |
| 53 | PB-051 | **Re-scoped (D-071).** Scrum record store: backlog items, sprints, and each sprint's todo items as SQLite rows with recorded statuses, links, and revisions; agent tools to create and update them instead of keeping backlogs and todo lists in files; a Scrum (project management) tab with backlog, board, sprint, and todo views. Gated with project memory (EXP-1) | P3 | TBD | Deferred | v2 | `MASTER-SPEC.md` §8.2; D-071 |
| 53a | PB-090 | **New (D-071).** Progress bars along the top of a project: a long project bar (done backlog items over the whole backlog) above a shorter bar per sprint (done todo items over that sprint's list), computed only from PB-051's recorded statuses, weighted by estimate when every item has one and otherwise by count, labeled as an estimate; clicking a sprint's bar opens its plan | P3 | TBD | Deferred | v2; after PB-051 | `MASTER-SPEC.md` §8.2; D-071 |
| 53b | PB-089 | **New (D-071).** Markdown project memory: rewrite spec §4.6 and `AC-MEM-*` so memory is Markdown files with an index loaded each session and free-form entries the agent writes for anything it needs to remember; decide where the files live (project folder or app data, given D-027's Git-conflict concern), how revisions and crash safety work for files, and how `PI-11` covers hand-edited files. Must land before PB-035/PB-045 start; any weakened `AC-MEM-*` threshold needs its own Decisions Log entry | P1 | TBD | Deferred | Before project memory; gated by EXP-1 | `MASTER-SPEC.md` §4.6 note; D-071 |
| 53c | PB-087 | **New (D-071).** Coordinator projects, one request at a time: a per-project mode setting (Classic: one agent in the project folder; Coordinator: a coordinator chat that opens threads with subagents, each with a fresh context); threads forward errors to the coordinator, and the coordinator can forward the user's coordinator-chat messages to a thread; a concurrency setting that ships supporting only one request at a time. First delivery of PB-026/PB-028; reconcile scope and estimates with them when planned | P3 | TBD | Deferred | Post-MVP | `MASTER-SPEC.md` §8.1.4 (`OR-15`–`OR-17`); D-071 |
| 53d | PB-088 | **New (D-071).** Parallel threads: raise the concurrency setting above one, with a scheduler that keeps two threads from editing the same files and a request queue within provider limits. A later sprint than PB-087 | P3 | TBD | Deferred | Post-MVP; after PB-087 | `MASTER-SPEC.md` §8.1.4 (`OR-17`); D-071 |
| 54 | PB-034 | PWA companion, LAN access, authentication, and remote approvals (mobile / remote agent supervision) | P3 | TBD | Deferred | Post-MVP | Post-MVP Phase 7 |
| 55 | PB-036 | Anthropic provider, per-subagent model selection, MCP, concurrent subagents, LSP/debugger, and other later extensions | P3 | TBD | Deferred | Post-MVP | `MASTER-SPEC.md` §8 |
| 56 | PB-056 | **New (D-036).** Detect thinking capability from server-specific metadata where available: Ollama `/api/show` capabilities (`thinking`), llama.cpp `/props` chat template (`enable_thinking`), and LM Studio's native model API if it reports it (to be checked). Fills "can think" only while unknown, as reply-based detection does | P2 | 3 | Backlog | Unscheduled | PR-12; D-036 |

### 5.2 Backlog refinement notes

- Split any 13-point PBI into smaller deliverable PBIs before pulling it into a sprint. The 13-point entries above are epics / capability groups, not necessarily sprint-sized stories.
- PB-001 through PB-007 represent the initial Phase 0 foundation. The exact split should be adjusted after repository inspection.
- The context manager is the product differentiator and has the highest implementation and test priority. However, the earliest work should establish the architecture and test seams that make it independently testable.
- The preflight guard must exist before the first real model request is sent; do not build a chat path that bypasses it.
- Do not defer the append-only event log until later. It is required from the first milestone.
- Do not implement post-MVP backlog items as part of MVP work.
- `Deferred` items stay in the backlog with their traceability; reinstating one requires a Decisions Log entry and a spec update. The only orchestration pieces the MVP keeps are those folding needs: the branch lifecycle and mechanical summary validation (PB-021) and per-run autonomy limits (PB-015/PB-024).
- Only project memory (PB-035, PB-045, PB-046) is gated by the EXP-1 decision (D-026; `MASTER-SPEC.md` §6.10). Do not start it before `docs/experiments/exp-1-results.md` exists and the decision is in `docs/DECISIONS.md`. Other post-gate items may start while the experiment runs.

### 5.2a Orchestration & context-management backlog reconciliation (2026-11-30)

> **Superseded 2026-12-09 by §5.2b.** Kept as a dated record. The PB-037–PB-041 items and the expansions of PB-026/PB-027 described here are now **Deferred**.

The proposed architecture reference `plans/orchestration-and-context-management-plan.md` (OCM) decomposes the target end state for long-running orchestration and context management (Manager Mode, isolated workers, context epochs, dependency-aware scheduling, persistent memory, task/branch lifecycle, and user approval/rollover). The Product Owner confirmed that most of this is intended for the MVP, with a defined deferred list (parallel/automatic execution, configurable concurrency limits, advanced scheduling, automatic worker replacement, advanced branch inference, advanced semantic retrieval, hierarchical memory consolidation, knowledge graphs, and a full interactive Context Inspector). Note that OCM §6.4/§11 make branch folding itself autonomous (no user approval) and part of MVP (PB-021); only *advanced* branch inference is deferred.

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
- **Deferred (post-MVP):** parallel/automatic execution, configurable concurrency limits, advanced conflict-aware scheduling, automatic worker replacement, advanced branch inference, advanced semantic retrieval, hierarchical memory consolidation, knowledge graphs, full Context Inspector.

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

*Superseded in part by §5.2c:* compaction (PB-022) now lands in Sprint 6 and folding (PB-021) in Sprint 7; the harness (PB-043) lands in Sprint 5.

### 5.2c Plan review re-sequencing (2026-12-09, D-025)

Model time, not development time, is the critical path to the gate: Sprints 1–3 each finished in about a day (2026-11-28, 11-29, 12-01), while EXP-1 needs 72+ long agent runs on one local model server (rough ceiling about 1.8 h per run, `MASTER-SPEC.md` §6.10 Cost). Changes:

| PBI(s) | Change |
|---|---|
| PB-011, PB-012 | Scope made explicit: move conversation state from the frontend into the core, persist user messages (K-015), route the Sprint 3 chat path through ledger and guard, define ledger vs event log, request streamed usage (K-016). Estimates kept, flagged for re-estimation at Sprint 4 planning |
| PB-024 | Split: headless loop stays (13 → 8, S5); chat tool-call rendering and safe rendering become PB-053 (5, S8). The experiment is headless |
| PB-022 | Split: pressure ladder, assembly, and compaction stay (8 → 5) and move S7 → S6 because Arm A needs compaction; the inspector UI becomes PB-052 (3, S9) |
| PB-043 | Moved S7 → S5 so the Arm R pilot can run before truncation and folding exist |
| PB-054 | New (3, S6): the Arm R pilot selects tasks, measures cost per run, and freezes the subject repository and tasks |
| PB-021 | Moved S6 → S7 |

Net effect: +3 points (PB-054). Arm R and the pilot run while truncation, compaction, and folding are built, so the scored runs can start as soon as folding lands.

### 5.2d Research-approved extension (2026-12-18, D-069)

- PB-021 and PB-022 retain their frozen EXP-1 contract; PB-074 and PB-075 are experimental extensions, not retroactive changes to those PBIs or their acceptance criteria. PB-076 adds Compact-Bench to PB-030's test strategy, reusing the PB-043 runner rather than modifying EXP-1. See [EXP-2 plan](experiments/exp-2-plan.md).
- PB-077 extends the existing schema and recovery mechanisms in PB-015/PB-024; PB-078 builds on the product completion protocol and PB-070. PB-079/PB-080 extend existing provider profiles and reference-model validation (PB-032/PB-070). Reconcile overlapping work when planning, do not estimate it twice.
- PB-035/PB-045, if GO authorizes them, should preserve bounded ledger/branch/task-state/project-memory layers (RX-6) using current typed records, without shipping new task tools or semantic indexing. PB-081 remains deferred.
- PB-026/PB-037–041 retain their post-MVP status, with verified handoffs, Manager state isolation and deterministic workflow checkpoints (PB-082), not a renewed orchestration MVP.
- Planning order: Sprint 6 closed (PR 8) and Sprint 7 authorized (D-063); complete EXP-1 as frozen and amended (D-061, D-067), then plan EXP-2 before any default-strategy decision. EXP-3/4/5 can follow in authorized reliability work; ungated IDE/Git may proceed independently. Do not begin context research if the gate says NO-GO unless the PO authorizes a redesign.
- **Unscheduled estimates:** 36 provisional points across PB-074–080, not added to the existing committed/indicative sprint totals. Re-estimate after the external benchmark adapter spike; deferred PBIs remain TBD. No sprint is authorized by this docs approval. D-070 approves three additional external suites; see §5.2e. Other candidates remain recommendations only.

### 5.2e Approved benchmark suite and release reporting (2026-12-18, D-070)

- PB-083/PB-084/PB-085 extend PB-076's Compact-Bench work with CompAct-Bench, BFCL and LongMemEval-V2 respectively. Start with version-pinned, small representative pilots on one model at a time; inspect runnable artifacts, licenses and local transport before implementation. CompAct-Bench is not Compact-Bench.
- LongMemEval-V2 is gated on EXP-1 GO and implemented project memory, not a reason to expand memory scope into embeddings or orchestration. The other suites follow EXP-1 and require authorized work; none modifies D-061 or becomes an additional release gate.
- PB-086 establishes per-release benchmark history and a README living best-release table. Read [benchmark reporting policy](experiments/benchmark-reporting.md); compare like-for-like, document regressions and link evidence. No synthetic claims or benchmark scores from an unrun suite.
- **Unscheduled estimates:** 18 additional provisional points (PB-083–086), separate from the 36 in §5.2d; not added to existing sprint commitments. Re-estimate after adapter review. No implementation sprint is authorized by this docs update.

### 5.3 Sprint roadmap (indicative, from Sprint 4)

Sprint length (Q-001) is nominally 2 weeks, but Sprints 1–3 each finished in about a day, so sprints here are scope batches, not calendar commitments. Sprints 4–7 are the committed shape; Sprint 8 is the refactor sprint (D-052); 9+ are re-planned after the EXP-1 gate. Observed velocity was 29 points (Sprint 2) and 34 points (Sprint 3), taken from the estimates in this document.

| Sprint | Goal | PBIs | Points | Notes |
|---|---|---|---:|---|
| 4 | **Context core I:** the ledger and preflight guard exist before any further request path is added; chat state moves into the core; credentials stored safely | PB-011, PB-012, PB-042 | 29 | **Done 2026-12-11** (PR 5, [`plans/sprint-4.md`](../plans/sprint-4.md)) |
| 5 | **Tool loop and harness:** registry, built-in tools, headless loop with output caps; EXP-1 runner with Arm R; EXP-1 subjects authored | PB-015, PB-024, PB-043, PB-055 | 34 | **Done 2026-12-11** (PR 6, [`plans/sprint-5.md`](../plans/sprint-5.md)). PB-015 split into PB-015 (8) + PB-057 (5). Path confinement lands here (D-026); the loop stays headless until PB-016 |
| 6 | **Truncation, compaction, pilot** | PB-020, PB-058, PB-022, PB-059, PB-060, PB-054, PB-061 | 35 | **Done 2026-12-16** (PR 8) ([`plans/sprint-6.md`](../plans/sprint-6.md)). D-046: PB-020 13 → 8 plus PB-058 (3), PB-022 5 → 8, new PB-059 (Arms A, B, D; 3). Arms A, B, and D become runnable; the pilot runs on the model server in parallel. D-051: the frontend foundation (PB-061) added by the PO, starting with five design concepts for the PO to choose from |
| 7 | **Folding and the experiment** | PB-021, PB-071, PB-072, PB-044, PB-053 | 24 | **Authorized 2026-12-16 (D-063); S7-Q1–Q10 approved as recommended (D-064); in progress** ([`plans/sprint-7.md`](../plans/sprint-7.md)). D-064: PB-021 13 → 8 (branch tools split into a gated PB-073), new PB-071 (Arm C, 3) and PB-072 (retention probes, 3), PB-053 pulled forward (S7-Q9). Arm C runnable; scored runs are compute-bound. Exit: EXP-1 result and gate decision recorded |
| 8 | **Refactor:** less redundant code, better efficiency and performance, measured against baselines; no new features | PB-062, PB-063, PB-064 | 19 | **Inserted by the PO (D-052).** Starts once the gate decision is recorded, so code the decision retires is removed rather than refactored. Estimates revisited at its planning |
| 9 | Project memory, policy engine, safe chat rendering | PB-035, PB-045, PB-016 | 29 | PB-035/PB-045 wait for the gate; PB-016 does not; PB-053 moved to Sprint 7 (D-064). At the observed maximum velocity |
| 10 | IDE I: editor spike, explorer, terminal, memory panel, context inspector | PB-046, PB-017, PB-018, PB-052 | 29 | PB-046 waits for the gate; the rest do not |
| 11 | IDE II and Git | PB-019, PB-047, PB-048 | 26 | Not gated |
| 12 | Agent edits, modes, crash recovery | PB-025, PB-023, PB-029 | 26 | Not gated |
| 13 | Verification | PB-030, PB-031, PB-032 | 29 | Not gated |
| 14 | Release hardening | PB-033 | 13 | Not gated; context scope follows the EXP-1 decision |

Total 296 provisional points over 11 sprints (292 before D-064; 265 before D-051 and D-052; 263 before D-050; 259 before D-046; 254 before PB-055, D-027). Sprints 8–13 before D-052 are now 9–14; earlier entries in this document and the Decisions Log keep the old numbers. Under GO-TRUNCATION-FIRST, PB-021 shrinks and polish items are trimmed; under NO-GO, project memory is not built and context work stops at the safety guarantees. Ungated items may be pulled forward into Sprint 7 while the scored runs execute (D-026).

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

| Field | Value |
|---|---|
| Sprint | 2 |
| Proposed duration | 2 weeks |
| State | **Done — implemented and verified 2026-11-29 (57 Rust tests pass; frontend typecheck/lint/test/build green). Accepted.** |
| Sprint Goal | Complete Phase 0: persisted application settings, an OpenAI-compatible provider abstraction, endpoint connectivity, capability probing, normalized model data contracts, and a deterministic mock endpoint; add the initial provider settings UI. |
| Sprint scope | Phase 0 continuation of the Sprint 1 foundation |
| Selected PBIs | PB-006, PB-007, PB-008, PB-009 |
| Capacity | TBD after repository inspection and availability check |

### 7.1 Sprint Backlog

| ID | Task | PBI | Expected outcome / acceptance evidence | Status |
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

## 7a. Sprint 3 — Streaming chat and request queue (summary)

Added 2026-12-09; the detailed plan is [`plans/sprint-3.md`](../plans/sprint-3.md) and the session record is in `PROJECT_CONTEXT.md`.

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

## 7b. Risks, dependencies, and open decisions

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
| R-009 | Wall-clock/compute cost of ≥ 90 long agent runs (60 W1 + 30 W2) on one local 35B-A3B model is unknown | Schedule | Planning ceiling without prefix caching, from the PO's figures (Tiel Coder 35B-A3B via Polystrata, about 60 tok/s generation, 1,200 tok/s prefill): about 1.8 h per W1 run and 3.6 h per W2 run at 32k, more for Arm R at 128k (spec §6.10 Cost). Caching should cut this sharply. The Arm R pilot (PB-054, Sprint 6) measures the real figure before the scored runs; any reduction in arms or tasks needs a Decisions Log entry | Open |
| R-010 | Agent-written project memory becomes a persistent prompt-injection vector | Security | `PI-11`: memory is data, never pinned, provenance-tagged, revisioned, size/rate-limited; memory payloads in the injection corpus | Open |
| R-011 | Embedded-editor spike fails, or IDE scope creeps into building editor features | Schedule | Phase 5 spike gate with Monaco fallback; `ED-*` downgrades; non-goal in spec §1.4 | Open |
| R-012 | Deferred orchestration pieces re-enter through folding or memory work | Scope creep | Any reinstatement needs a Decisions Log entry; keep only the branch lifecycle and validation | Open |
| R-013 | A real API key is used before the credential store exists (K-009) | Secret exposure | PB-042 lands in Sprint 4; local endpoints only until then | Open |
| R-014 | Memory schema is too weak or too heavy for later scrum views | v2 rework | `MEM-13` constraint and the AC-MEM-5 fixture test | Open |
| Q-004 | EXP-1 candidate repository, task set, compute budget, and threshold confirmation | Experiment design | Spec §9.2 item 6 | Approach decided (D-027): Catalysta's repo measured first for W1; W2 app prompts with hidden suites; subjects authored in PB-055 and frozen by the PB-054 pilot |
| Q-005 | Should an EXP-1 result block all of Sprints 8+, or only memory and context-dependent work (explorer, terminal, and Git do not depend on it)? | Gate scope | Closed 2026-12-09 (D-026): only project memory is gated | Closed |
| Q-006 | Git backend: system `git` CLI vs libgit2/`gix`; are mutating Git tools ever exposed to the model? | Git design | Spec §9.2 item 8 | Closed (D-027): system `git` CLI; no mutating Git tools for the model in the MVP |
| Q-007 | Project memory storage: database only vs mirrored repo files; confirm the six types and status vocabularies | Memory design | Spec §9.2 item 9 | Closed (D-027): SQLite only, Markdown/JSON export SHOULD; six types stand |
| Q-008 | Confirm `ED-7`, hunk-level revert, and `ED-11` move from MUST to SHOULD | Editor scope | Spec §9.2 item 10 | Closed (D-027): confirmed as SHOULD |
| Q-009 | EXP-1: run a second model alongside Tiel Coder 35B-A3B, and which? | Experiment power and cost | Spec §9.2 item 6 | Closed (D-027): one model, Tiel Coder 35B-A3B; others run later in PB-032 |
| Q-010 | EXP-1: how should thresholds account for about 24 runs per arm (paired comparison, run counts, tokens as primary for B vs C, more repeats)? | A gate decided by noise | Spec §9.2 item 14 | Closed (D-026, D-027): paired analysis, run-count thresholds; tokens reported only |
| Q-011 | EXP-1: fill the decision-rule gaps (unmapped outcomes; `AC-EX-1` failure treated as a defect) and condition token comparisons on runs both arms solved | An outcome with no defined consequence | Spec §9.2 items 15–16 | Closed (D-026) |
| Q-012 | EXP-1: give Arm A ingestion caps, define which caps are shared tool behavior, and make Arm D required? | Weak-baseline risk (R-008) | Spec §9.2 item 17 | Closed (D-026): caps shared, Arm D required, baseline = better of A and D |
| Q-013 | Tool loop with write/run lands in Sprint 5 but path confinement and the policy engine in Sprint 8: keep the loop headless until PB-016, or move confinement and "ask before run/delete" into PB-015? | Security | Spec §9.2 item 18 | Closed 2026-12-09 (D-026): confinement moves into PB-015; loop headless until PB-016 |
| Q-014 | One decision log and numbering scheme (spec D1–D28 vs `DECISIONS.md` D-001–D-025, which collided) | Traceability | Spec §9.2 item 19 | Closed (D-026): `DECISIONS.md` is the single log; spec D1–D22 became PD-01–PD-22 |
| Q-016 | What does EXP-1 test? The PO's goal is small windows on very large projects, and a whole project in one chat, not speed. Reframe proposed: C at a small window vs the same model at a large window, plus a multi-task one-chat campaign; tokens become a reported cost | Experiment validity | Spec §9.2 item 21 | Closed (D-027): EXP-1 rewritten around the two claims; W1 existing project, W2 build an app from one prompt |
| Q-015 | Add a later measure for project memory, which EXP-1 does not test? | Unvalidated second bet | Spec §9.2 item 20 (optional) | Closed (D-026): SHOULD checks under PB-032 |

## 8. Release-level milestones

Use these as roadmap checkpoints, not as fixed-date commitments. Re-sequenced 2026-12-09 (previous M2–M5 are replaced; history is in the change log).

| Milestone | Scope | Exit condition | Status |
|---|---|---|---|
| M0 — Foundation | Workspace, Tauri shell, command/event API, SQLite/event log, settings, logging, provider ping | App launches, persists settings/events, reaches configured endpoint | Done (Sprint 1) |
| M1 — Streaming chat | OpenAI-compatible provider, streaming, normalization, request queue, mock endpoint, basic chat UI | Streaming chat works against the mock; AC-PR-1 passes | Done (Sprint 3 merged 2026-12-10; the PO reported the live smoke test, S3-16) |
| M2 — Context core | Ledger (with chat state moved into the core), token estimation, preflight guard, keyring, headless tool loop, truncation, folding, compaction, EXP-1 harness and Arm R pilot. The inspector UI moved to M4 (D-025) | AC-CX-1–4 and 7–9 pass on the mock at all tiers; harness runs end to end | In progress: ledger, guard, and keyring done (Sprint 4, 2026-12-11); Sprint 5 (tool loop, harness) planned |
| M3 — Validation gate (EXP-1) | Run the experiment on the reference models and decide | `docs/experiments/exp-1-results.md` exists; decision logged | Not started |
| M4 — Project memory + safe tool use | Memory store/tools/UI, policy engine, approvals, workspace trust, injection defenses, safe chat/tool rendering, basic context inspector UI, modes | AC-MEM-*, AC-SF-*, Scenario H pass | Not started (project memory gated by M3; the rest not gated, D-026) |
| M5 — IDE surface + Git | Editor spike and integration, explorer, tabs, terminal, document service, diff, checkpoints, Git panel | AC-ED-*, AC-GIT-*, Scenarios A, B, I pass | Not started (not gated, D-026) |
| M6 — Hardening/release | Crash recovery, soak/performance, reference-model testing, settings, docs, Windows packaging | All blocking criteria and Scenarios A, B, C, F, G, H, I pass | Not started (not gated, D-026) |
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
| 2026-11-29 | Sprint 1 Review held — Accepted/Complete; no blockers; Sprint 2 (Phase 0 continuation) and Sprint 3 / Phase 1 gated on explicit PO authorization. Retrospective recorded. Fixed `MAIN_SPEC.md` → `MASTER-SPEC.md` filename drift across this doc and `plans/`. | Close out Sprint 1 administration per §9 |
| 2026-11-29 | Sprint 2 implemented and verified: settings framework + provider profile persistence (PB-006), OpenAI-compatible provider abstraction with connectivity and capability probing (PB-007), deterministic mock endpoint (PB-008), normalized message/response/usage/tool types (PB-009), and the tabbed ProviderSettings UI wired into the app. 57 Rust tests pass; frontend typecheck/lint/test/build green. Updated PBI statuses to Done, added Sprint 2 section and checkpoint. | Deliver the Sprint 2 Phase 0 continuation and reconcile Scrum status per §9 |
| 2026-11-30 | Sprint 2 reconciliation: confirmed Sprint 2 Done and committed (HEAD `8e1b733`), corrected the inaccurate "uncommitted/staged at 7803eb5" claim; test count 56→57 (added `fail_models_flag_is_handled_without_panicking`); milestone statuses M0/M1 Done, rest gated; recorded the provider-trait architecture gap as a known limitation + open Phase 1 follow-up (K-012), not a Sprint 2 defect. | Reconcile planning docs with verified committed state per §9 |
| 2026-11-30 | Reconciled backlog with the proposed Orchestration & Context Management architecture reference (`plans/orchestration-and-context-management-plan.md`). Product Owner confirmed most of this architecture is MVP. Expanded PB-021, PB-022, PB-026, PB-027, PB-035; added new MVP PBIs PB-037 (task/subtask data model + native tools), PB-038 (persistent Manager state + context epochs), PB-039 (dependency-aware scheduling; sequential execution), PB-040 (worker profiles + scoped execution packages), PB-041 (user approval + completion review + task rollover + revisions); renumbered subsequent PBIs. Added §5.2a reconciliation notes and chronology/dependency guidance. Updated `MASTER-SPEC.md` §7.1 overview and MVP scope (§1.1, §1.4, §2.1). | Reconcile backlog and spec with the new orchestration/context direction per §9 |
| 2026-11-30 | Corrected the deferred/post-MVP list in §5.2a. "Autonomous branch folding" (which the deferred list labeled post-MVP in two places) contradicted the Orchestration & Context Management plan: OCM §6.4 and §11 make folding autonomous (no user approval) and §18 places transactional folding in the MVP "Branch management" implementation group, with PB-021 delivering it. Changed the deferred item to "advanced branch inference," which is the genuinely deferred capability, and added a clarifying note. | Reconcile backlog with the OCM source of truth per §9 |
| 2026-12-01 | Sprint 3 implemented and verified: streaming OpenAI-compatible chat transport + cancellation/error-mapping/retries (PB-010), serialized request queue with priority policy and cancellation (PB-013), the Tauri streaming/cancellation/resume command + event boundary, and the basic chat UI (streaming output, context meter, cancellation, persisted resume) (PB-014). 82 Rust tests pass (63 core unit + 11 provider-contract integration + 8 mock unit); frontend typecheck/lint/test/build green. Updated PB-010/PB-013/PB-014 to Done and recorded the daily checkpoint. | Deliver the Sprint 3 Phase 1 streaming-chat increment and reconcile Scrum status per §9 |
| 2026-12-09 | **Rescoped the MVP** (spec v3.0, `docs/DECISIONS.md` D-019 to D-024): chat with tool calling, embedded IDE surface (CodeMirror 6 recommended), Git tools, context folding/truncation, and project memory. Deferred (not deleted) orchestration/subagents (PB-026–028, PB-037–041), the full knowledge base, and mobile/remote supervision. Re-sequenced Sprint 4 onward: ledger and preflight, tool loop, truncation and folding, compaction plus the EXP-1 validation experiment (gate), project memory, then IDE/Git. Added PB-042–PB-051 and a Sprint roadmap; re-scoped PB-021, PB-022, PB-023, PB-025, PB-035. Marked §5.2a superseded. Added risks R-007–R-014 and questions Q-004–Q-008; closed Q-003. No code was changed. | Product Owner rescope; reconcile the backlog and milestones with the new spec per §9 |
| 2026-12-09 | **Plan review corrections (D-025, spec v3.1).** Made Sprint 4 scope explicit (chat state into the core, user-message persistence, ledger vs event log, streamed usage). Split PB-024 (→ PB-053) and PB-022 (→ PB-052); added PB-054 (Arm R pilot); moved PB-043 to S5, PB-022 to S6, PB-021 to S7; total 251 → 254. Added §5.2c, §7a (Sprint 3 summary), Q-009–Q-015; updated R-009 with the PO's hardware figures; aligned working agreement #8 and the DoD with `CLAUDE.md`'s pull-request workflow; fixed broken table rows and the duplicate §7 heading. No code was changed. | Plan review with the PO |
| 2026-12-09 | **PO decisions (D-026).** Gate narrowed to project memory; sprint notes and milestones re-marked; PB-015 gains path confinement; PB-032 gains project-memory checks; Q-005 and Q-010–Q-015 closed; Q-016 (what EXP-1 tests) added. Sprint 3 reopened for close-out (§7a.1, tasks S3-12–S3-18) after a gate re-run found `fmt`/`clippy` failures and the branch unmerged. Spec decision references renumbered (PD-01–PD-22). | PO decisions on the plan review |
| 2026-12-09 | **EXP-1 rewrite and remaining decisions (D-027).** Added PB-055 (EXP-1 subjects, S5; total 254 → 259); updated PB-043, PB-054, and R-009 for the W1/W2 design; closed Q-004 (approach), Q-006–Q-010, and Q-016. | PO direction: EXP-1 tests the product claims, not speed; the PO's build-from-a-prompt idea; "do what you think is best" for the rest |
| 2026-12-10 | **Sprint 3 review** (recorded in `plans/sprint-3.md`). Found AC-PR-1 partly met (no streamed tool-call parsing; cancel test allowed 2 s), a queue race between waiting chats, and retry waits that ignored cancel. Fixed as S3-19 to S3-22 (D-028); found K-019 (stale mock binary in local test runs). Rust: fmt/clippy clean, 114 tests pass. S3-16 (live smoke) still open. | PO asked for a sprint review, then fixes |
| 2026-12-10 | **Sprint 3 closed; Sprint 4 authorized.** PR 4 merged (S3-18); the PO reported the live smoke test done (S3-16). The PO authorized Sprint 4 and `CLAUDE.md` was updated. Sprint 4 planning drafted in `plans/sprint-4.md` with six open decisions (S4-Q1 to S4-Q6) for the PO. | PO authorization |
| 2026-12-10 | **Sprint 4 implemented.** PO approved the plan and S4-Q1–Q6 (D-029). Delivered the ledger, view, estimator, budget, calibration, preflight guard inside `run_turn`, streamed usage handling, keyring credentials, the chat path moved into the core, and a zero-overflow soak (0 overflows in 14 runs after D-030's conservative uncalibrated factor). PB-011, PB-012, PB-042 moved to In review. New known issues K-020, K-021; K-009, K-015, K-016 resolved. | Sprint 4 implementation |
| 2026-12-10 | **Pre-calibration allowance made a setting (D-031).** At the PO's request, each profile's "Safety allowance before calibration" defaults to 25% and can be changed in provider settings; values below 25% show a warning. | PO request during Sprint 4 |
| 2026-12-10 | **Two margin sliders (D-032).** Provider settings now has 0–100% sliders for "Context safety margin before compaction" (`M`, default 10%) and "Token estimate allowance before calibration" (default 25%), replacing the 0–200 number field. | PO request during Sprint 4 |
| 2026-12-11 | **PO testing fixes.** Long replies were lost because the chat request timeout capped the whole stream (K-022, fixed with per-read timeouts, D-033); the margin sliders jumped near 10% because the value label's width shifted the slider (fixed layout); the reasoning level moved to the chat page header (D-033). | PO testing of Sprint 4 |
| 2026-12-11 | **Reasoning level sent to the server (D-034).** Low/Medium/High go out as `reasoning_effort`; Off sends nothing; a rejecting server is retried without it, remembered, and warned about. | PO decision |
| 2026-12-11 | **Thinking switch (D-035).** "Off" removed from reasoning levels; a lightbulb button on the chat page turns thinking off by sending `chat_template_kwargs: {"enable_thinking": false}`, with the same reject-and-remember fallback. Request options are logged at info. | PO request after live testing |
| 2026-12-11 | **Thinking capabilities (D-036).** Profiles gain "can think" (unknown until detected from a reply with reasoning text, or set by the user) and "has reasoning levels" (user-set, default off); the chat page hides controls that do not apply. Added PB-056 (server-specific detection, 3 points, unscheduled; not in the 259-point roadmap total). | PO decision |
| 2026-12-11 | **Calibration fix (D-037, K-023).** A false truncation warning on PolyStrata traced to the server's fixed per-request overhead inflating a single-multiplier calibration; calibration now fits overhead plus multiplier, the warning needs a 256-token gap, and the mock and soak model a per-request overhead. | PO live testing |
| 2026-12-11 | **Copy button.** Each finished assistant reply has a Copy button that copies its raw markdown (symbols such as `**` and `#` kept; reasoning excluded). | PO request |
| 2026-12-11 | **Sprint 4 review fixes (D-038 to D-040).** A configurable "Response start timeout" (default 5 min) bounds the wait for a reply to start, separately from the per-chunk request timeout. Calibration no longer extrapolates a fitted line far below the through-zero multiplier, and judges truncation against the lower estimate. Rejected optional fields are read only from the error description, after the overflow check. Queued turns load their profile when sent; a model change resets the thinking capabilities; a server overflow tells the user to start a new conversation. The chat page shows only the active turn's stream and sends a queued message when the turn completes ("Send now" stops the reply first). The soak covers 9 endpoint behaviours per tier, including under-reporting and a content-dependent ratio, and asserts no truncation warnings; its remaining limits are recorded (D-040, K-020). | Sprint 4 review, fixes requested by the PO |
| 2026-12-11 | **Sprint 4 closed; Sprint 5 planned.** PR 5 merged; PB-011, PB-012, PB-042 Done; M1 marked Done and M2 In progress. Sprint 5 drafted in [`plans/sprint-5.md`](../plans/sprint-5.md) on branch `sprint/sprint-5`: tool registry, confinement, caps, headless loop, the `catalysta-exp` harness with Arm R, and EXP-1 subjects (PB-015, PB-024, PB-043, PB-055; 34 points). Ten decisions (S5-Q1–Q10) await the PO, including the proposed PB-015 split (new PB-057) and moving ingestion caps from PB-020 to PB-015. Sprint 4's real-database launch and live-server checks carried over as S5-00. Added status `Planned`. No code changed. | Sprint planning requested by the PO; implementation waits for authorization |
| 2026-12-11 | **Sprint 5 authorized (D-041).** S5-Q1–Q10 approved as recommended; PB-057 added (split from PB-015, 13 → 8 + 5); PB-015, PB-057, PB-024, PB-043, PB-055 In Progress. Working agreement: one branch per feature or fix, squash-merged into `sprint/sprint-5`; nothing pushed before PO review. | PO authorization |
| 2026-12-11 | **Sprint 5 implemented.** Workspace confinement, tool registry, caps and blob store (migration 7), execution log (migration 8), read/Git/write tools, `run_command` with Job Objects, tool items through the ledger and guard (`run_step`), the scripted mock, the headless agent loop, the `catalysta-exp` harness with Arm R and dry runs, and the EXP-1 subject candidates (W1 measured at 17.7× W; 4 W1 tasks and 2 W2 apps with oracles validated against reference solutions). PB-015, PB-057, PB-024, PB-043, PB-055 moved to In review. Decisions D-042, D-043; known issues K-024 (seed not sent), K-025 (symlink/8.3 tests skip here), K-026 (contract-test port race). S5-00 and S5-16 wait for the PO. | Sprint 5 implementation |
| 2026-12-11 | **Sprint 5 live checks.** The PO reported the desktop test on a real Sprint 3 database and the Polystrata check passed (S5-00). The live Arm R smoke (S5-16) ran one W1 task (oracle passed) and one W2 app (cut off by the smoke's 80-step cap) with no overflows; it found a PowerShell exit-code bug (K-027, fixed) and shell friction (system prompt updated). The runner now passes the endpoint's reasoning level. | PO testing and S5-16 |
| 2026-12-12 | **Sprint 6 authorized by the PO (D-045).** Cut `sprint/sprint-6` from `main`; drafted [`plans/sprint-6.md`](../plans/sprint-6.md) with plan decisions S6-Q1–Q12 for the PO. Marked Sprint 5 Done (PR 6) and its PBIs Done. Backlog estimates and new PBIs (PB-058, PB-059) wait for the PO's answers | Start Sprint 6 at the PO's request |
| 2026-12-12 | **Sprint 6 plan approved (D-046).** The PO approved S6-Q1–Q12 as recommended. PB-020 13 → 8; new PB-058 (3) and PB-059 (3); PB-022 5 → 8; total 259 → 263 | PO approval |
| 2026-12-13 | **Sprint 6 implemented, except the freeze.** Tier-1 truncation rules (b)–(h), `context_release` and `context_recall` with hold and hysteresis, the pressure ladder, compaction with validation, fallback, and rollback, the server-overflow retry, the product policy in the desktop chat with a "Context compacted" note, Arms A, B, and D with the experiment-only sliding window and night batching, the product-policy soak, the `CX-9` cap, and the Tidewater frontend foundation. PB-020, PB-058, PB-022, PB-059, PB-060, PB-061 moved to In review; PB-054 stays In Progress until the re-pilot results are reviewed and the subjects frozen (S6-13, S6-14). Model switched to Qwen4 (D-047); subjects revised (D-048); 10-hour nights (D-049); PB-060 (D-050), PB-061 (D-051, D-053), the refactor sprint (D-052), and PB-066 (D-054) added by the PO. Known issues: K-020, K-024, K-026, K-029, K-030, K-031, K-032, K-034, K-035 resolved; K-025 mitigated (required in CI); K-033 partly resolved (total pinned user content is an open PO question). The first night of the re-pilot was lost to a launcher hang (K-035, fixed). | Sprint 6 implementation |
| 2026-12-14 | **System prompts and completion protocol specified (D-055, spec v3.4).** Nine prompts (Plan, Code, Debug × Small, Medium, Large) with the size set per provider profile; `SP-4` size targets; overrides in the app's data directory; project instruction files protected; `attempt_final` with an `awaiting_review` state. EXP-1 unchanged. PB-023 widened; PB-067, PB-068, PB-069, PB-070 added, unscheduled. Docs only | PO review of a Codex proposal |
| 2026-12-14 | **Plan mode may write Markdown files and project memory (D-056).** `SP-2`'s Plan posture adds `.md`-only `write_file`/`edit_file`; PB-023 updated | PO decision |
| 2026-12-16 | **Sprint 6 Review written** ([`plans/sprint-6.md`](../plans/sprint-6.md), Sprint Review). Goal met; 35 points; EXP-1 subjects frozen (D-061) after three pilot rounds; proposed: PB-020, PB-058, PB-059, PB-060, PB-054 accepted, PB-022 and PB-061 once the PO has checked them in the app. Sprint 6 closes when its pull request merges; Sprint 7 (folding, Arm C, scored runs) needs the PO's authorization. | Sprint 6 review |
| 2026-12-16 | **Sprint 6 Done; Sprint 7 authorized by the PO (D-063).** Sprint 6 merged to `main` via PR 8; its PBIs marked Done. Cut `sprint/sprint-7` from `main` at `493ceea`; drafted [`plans/sprint-7.md`](../plans/sprint-7.md) with plan decisions S7-Q1–Q10 for the PO. Backlog estimates and new PBIs (PB-073, PB-071, PB-072) wait for the PO's answers | PO authorization |
| 2026-12-16 | **Sprint 7 plan approved (D-064).** The PO approved S7-Q1–Q10 as recommended. PB-021 13 → 8; new PB-073 (3, gated), PB-071 (3), PB-072 (3); PB-053 (5) pulled forward from Sprint 9; Sprint 7 24 points; total 292 → 296 | PO approval |
| 2026-12-17 | **Sprint 7 built up to the scored runs.** Branch operations, segmentation, folding, the ladder's fold actions (PB-021), Arm C and M6 with the A/B/D equivalence check (PB-071), offline retention probes (PB-072), the agent soak, and safe chat rendering (PB-053) are in review. Smokes found two defects (fold summaries over an unstated cap; compaction thrash from summaries kept forever), fixed by D-065; AC-EX-4's decision part is measured by probes (D-066); the freeze is amended for Arm C (D-067, proposed). PB-044 waits for the PO's go-ahead for the scored nights | Sprint 7 progress |
| 2026-12-17 | **EXP-1 analysis tool added** (`catalysta-exp analyze`): `AC-EX-1` to `AC-EX-7` as the freeze's run counts and the decision rule, ready for after the nights. Sprint 7 now waits only on the PO: D-067's confirmation and the go-ahead for the scored nights | Sprint 7 progress |
| 2026-12-18 | Approved research consolidation (D-069): RX-1–8, PB-074–082, EXP-2–6 and Compact-Bench plan. No implementation or changes to EXP-1, existing estimates or sprint commitments. | PO approval of docs and research roadmap |
| 2026-12-18 | D-070 approved CompAct-Bench, BFCL and LongMemEval-V2, plus release benchmark reporting policy and PB-083–086. EXP-1 unchanged; no implementation or new sprint commitments. | PO approval |
| 2026-12-18 | **`main`'s research roadmap merged into `sprint/sprint-7`.** Its D-063/D-064 renumbered D-069/D-070 and its PB-071–083 renumbered PB-074–086 (Sprint 7's D-063–D-068, PB-071, PB-072 came first); Sprint 7's branch-tools item PB-070, which collided with D-055's PB-070, renumbered PB-073. Sprint 7's scope, points and scored runs unchanged | Merge reconciliation |
| 2026-12-21 | Recorded the PO's deferred direction (D-071): PB-051 re-scoped to a SQLite scrum record store and Scrum tab; new PB-087 (Coordinator projects, one request at a time), PB-088 (parallel threads), PB-089 (Markdown project memory, before project memory starts), PB-090 (project and sprint progress bars). Spec §4.6 marked for revision, §8.1.4 added, §8.2 rewritten. No estimates, no sprint commitments | PO direction |
| 2026-12-23 | **EXP-1 complete; gate proposed as ITERATE (D-071).** All 60 scored runs and probes done; [`exp-1-results.md`](experiments/exp-1-results.md) written. `AC-EX-1`, `AC-EX-4`, `AC-EX-7` pass; `AC-EX-2`, `AC-EX-3`, `AC-EX-5`, `AC-EX-6` fail; B in C's place fails `AC-EX-2`, `AC-EX-3`. PB-044 in review pending the PO's confirmation; K-040–K-043 logged from the runs. Project memory stays gated; the remediation sprint needs authorization (Sprint 08, the dev-standards migration, starts once Sprint 7 merges) | Sprint 7 results |
| 2026-12-23 | **D-071 confirmed: EXP-1 gate ITERATE.** The PO confirmed the outcome and its remediation focus (K-041, K-040, K-042, the early-requirement regressions) and approved Sprint 7 for push and pull request. Sprint 7's PBIs close when it merges | PO confirmation |

---

## 10. Agent startup procedure

At the start of every implementation session:

1. Read `MASTER-SPEC.md` and this document.
2. Inspect the repository, current Git status, and relevant project documentation.
3. Confirm the current sprint and Sprint Goal; do not assume this is still Sprint 1. Sprint 7 was authorized 2026-12-16 (D-063); Sprint 8 requires explicit PO authorization (`CLAUDE.md`); project memory requires a recorded EXP-1 decision.
4. Identify the highest-priority unblocked Sprint Backlog task.
5. Check dependencies and acceptance criteria before coding.
6. Make a small implementation plan and proceed without broadening scope.
7. Run relevant tests and record actual results.
8. Update task status, checkpoint notes, risks, decisions, and backlog items before ending the session.

At the end of a sprint, facilitate the Sprint Review and Retrospective, return unfinished work to the Product Backlog for re-ordering, and create the next Sprint Backlog with the Product Owner's priorities.

---

**Authority reminder:** If this document and `MASTER-SPEC.md` disagree, follow `MASTER-SPEC.md` while surfacing the discrepancy. Do not silently alter the product specification.