# Archive: what is left of the Dynamic Scrum document

`docs/DYNAMIC-SCRUM.md` was the combined scrum document until Sprint 08 (2026-12-24, D-073). It was split:

| Old section | Now in |
| --- | --- |
| §5.1 ordered backlog | [BACKLOG.md](../scrum/BACKLOG.md) (items) and [KANBAN.md](../scrum/KANBAN.md) (status) |
| §6, §7, §7a (Sprints 1 to 3) | [sprint-01.md](../scrum/sprints/sprint-01.md), [sprint-02.md](../scrum/sprints/sprint-02.md), [sprint-03.md](../scrum/sprints/sprint-03.md) |
| §2, §3, §4, §9 rules, §10 (operating rules, definitions of ready and done, maintenance rules, startup) | dropped in favour of [AGENTS.md](../../AGENTS.md) (S08-Q3); the text is in git history |
| Header table, §1, §5.2 to §5.3, §7b, §8, change log | below, unchanged except for links and the renumbered decision D-074 |

This is a dated record. It is not updated any more. It uses the old file names: see [README.md](README.md).

---

## Catalysta — Dynamic Scrum Product Backlog & Sprint Plan

> **Agent maintenance directive — keep this document current.** The implementing agent MUST update this Scrum document continuously as requirements change and as the project progresses. Keep the Product Backlog ordered, revise estimates and acceptance criteria when new information is learned, add or update risks and decisions, and maintain an accurate Sprint Backlog and status. Update it at the end of each meaningful work session and before/after each sprint event. Never silently change the authoritative requirements: reconcile changes with `MASTER-SPEC.md` and record architectural or scope decisions in the Decisions Log and the main specification as appropriate.

| Field | Value |
|---|---|
| Product | Catalysta (working name; confirm branding separately) |
| Source of truth | `MASTER-SPEC.md` — v3.2 (context-first MVP re-scope, plan-review corrections, PO decisions), 2026-12-09 |
| Document role | Living Scrum planning and execution record; subordinate to `MASTER-SPEC.md` |
| Current state | Pre-MVP. Sprints 1–4 Done (Sprint 3 merged to `main` 2026-12-10 via PR 4; Sprint 4 merged 2026-12-11 via PR 5, [`plans/sprint-4.md`](../scrum/sprints/sprint-04.md)). Sprint 5 Done (authorized 2026-12-11, D-041; merged to `main` 2026-12-11 via PR 6, [`plans/sprint-5.md`](../scrum/sprints/sprint-05.md)). Sprint 6 Done (authorized 2026-12-12, D-045; merged to `main` 2026-12-16 via PR 8, [`plans/sprint-6.md`](../scrum/sprints/sprint-06.md)). **Sprint 7 authorized by the PO 2026-12-16 (D-063) on `sprint/sprint-7`; plan decisions S7-Q1–Q10 approved as recommended (D-064); in progress** ([`plans/sprint-7.md`](../scrum/sprints/sprint-07.md)). **Re-scoped 2026-12-09 (spec v3.0, Decisions D-019):** the MVP is now chat with tool calling, an embedded IDE surface, Git tools, context folding/truncation (the differentiator), and project memory. Orchestration/subagents, the full knowledge base, and mobile/remote supervision are **Deferred**, not deleted. An early validation experiment (EXP-1, end of Sprint 7) gates Sprints 8+. **Plan review 2026-12-09 (D-025):** pre-gate work re-sequenced so the EXP-1 harness and Arm R pilot start in Sprints 5–6; PB-022 and PB-024 split; Sprint 4 scope now includes moving chat state into the core. **PO decisions 2026-12-09 (D-026):** only project memory waits for EXP-1; EXP-1 analysis paired, Arm D required, rule gaps closed; path confinement in PB-015; one decision log. **Further decisions (D-027):** EXP-1 rewritten around the two product claims (W1 existing large project; W2 build an app from one prompt) on one model; DCG defined; Git CLI with no mutating model tools; memory in SQLite only; three modes; D-020–D-024 accepted. Open PO decisions: D-044 (proposed). |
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

- PB-021 and PB-022 retain their frozen EXP-1 contract; PB-074 and PB-075 are experimental extensions, not retroactive changes to those PBIs or their acceptance criteria. PB-076 adds Compact-Bench to PB-030's test strategy, reusing the PB-043 runner rather than modifying EXP-1. See [EXP-2 plan](../experiments/exp-2-plan.md).
- PB-077 extends the existing schema and recovery mechanisms in PB-015/PB-024; PB-078 builds on the product completion protocol and PB-070. PB-079/PB-080 extend existing provider profiles and reference-model validation (PB-032/PB-070). Reconcile overlapping work when planning, do not estimate it twice.
- PB-035/PB-045, if GO authorizes them, should preserve bounded ledger/branch/task-state/project-memory layers (RX-6) using current typed records, without shipping new task tools or semantic indexing. PB-081 remains deferred.
- PB-026/PB-037–041 retain their post-MVP status, with verified handoffs, Manager state isolation and deterministic workflow checkpoints (PB-082), not a renewed orchestration MVP.
- Planning order: Sprint 6 closed (PR 8) and Sprint 7 authorized (D-063); complete EXP-1 as frozen and amended (D-061, D-067), then plan EXP-2 before any default-strategy decision. EXP-3/4/5 can follow in authorized reliability work; ungated IDE/Git may proceed independently. Do not begin context research if the gate says NO-GO unless the PO authorizes a redesign.
- **Unscheduled estimates:** 36 provisional points across PB-074–080, not added to the existing committed/indicative sprint totals. Re-estimate after the external benchmark adapter spike; deferred PBIs remain TBD. No sprint is authorized by this docs approval. D-070 approves three additional external suites; see §5.2e. Other candidates remain recommendations only.

### 5.2e Approved benchmark suite and release reporting (2026-12-18, D-070)

- PB-083/PB-084/PB-085 extend PB-076's Compact-Bench work with CompAct-Bench, BFCL and LongMemEval-V2 respectively. Start with version-pinned, small representative pilots on one model at a time; inspect runnable artifacts, licenses and local transport before implementation. CompAct-Bench is not Compact-Bench.
- LongMemEval-V2 is gated on EXP-1 GO and implemented project memory, not a reason to expand memory scope into embeddings or orchestration. The other suites follow EXP-1 and require authorized work; none modifies D-061 or becomes an additional release gate.
- PB-086 establishes per-release benchmark history and a README living best-release table. Read [benchmark reporting policy](../experiments/benchmark-reporting.md); compare like-for-like, document regressions and link evidence. No synthetic claims or benchmark scores from an unrun suite.
- **Unscheduled estimates:** 18 additional provisional points (PB-083–086), separate from the 36 in §5.2d; not added to existing sprint commitments. Re-estimate after adapter review. No implementation sprint is authorized by this docs update.

### 5.3 Sprint roadmap (indicative, from Sprint 4)

Sprint length (Q-001) is nominally 2 weeks, but Sprints 1–3 each finished in about a day, so sprints here are scope batches, not calendar commitments. Sprints 4–7 are the committed shape; Sprint 8 is the refactor sprint (D-052); 9+ are re-planned after the EXP-1 gate. Observed velocity was 29 points (Sprint 2) and 34 points (Sprint 3), taken from the estimates in this document.

| Sprint | Goal | PBIs | Points | Notes |
|---|---|---|---:|---|
| 4 | **Context core I:** the ledger and preflight guard exist before any further request path is added; chat state moves into the core; credentials stored safely | PB-011, PB-012, PB-042 | 29 | **Done 2026-12-11** (PR 5, [`plans/sprint-4.md`](../scrum/sprints/sprint-04.md)) |
| 5 | **Tool loop and harness:** registry, built-in tools, headless loop with output caps; EXP-1 runner with Arm R; EXP-1 subjects authored | PB-015, PB-024, PB-043, PB-055 | 34 | **Done 2026-12-11** (PR 6, [`plans/sprint-5.md`](../scrum/sprints/sprint-05.md)). PB-015 split into PB-015 (8) + PB-057 (5). Path confinement lands here (D-026); the loop stays headless until PB-016 |
| 6 | **Truncation, compaction, pilot** | PB-020, PB-058, PB-022, PB-059, PB-060, PB-054, PB-061 | 35 | **Done 2026-12-16** (PR 8) ([`plans/sprint-6.md`](../scrum/sprints/sprint-06.md)). D-046: PB-020 13 → 8 plus PB-058 (3), PB-022 5 → 8, new PB-059 (Arms A, B, D; 3). Arms A, B, and D become runnable; the pilot runs on the model server in parallel. D-051: the frontend foundation (PB-061) added by the PO, starting with five design concepts for the PO to choose from |
| 7 | **Folding and the experiment** | PB-021, PB-071, PB-072, PB-044, PB-053 | 24 | **Authorized 2026-12-16 (D-063); S7-Q1–Q10 approved as recommended (D-064); in progress** ([`plans/sprint-7.md`](../scrum/sprints/sprint-07.md)). D-064: PB-021 13 → 8 (branch tools split into a gated PB-073), new PB-071 (Arm C, 3) and PB-072 (retention probes, 3), PB-053 pulled forward (S7-Q9). Arm C runnable; scored runs are compute-bound. Exit: EXP-1 result and gate decision recorded |
| 8 | **Refactor:** less redundant code, better efficiency and performance, measured against baselines; no new features | PB-062, PB-063, PB-064 | 19 | **Inserted by the PO (D-052).** Starts once the gate decision is recorded, so code the decision retires is removed rather than refactored. Estimates revisited at its planning |
| 9 | Project memory, policy engine, safe chat rendering | PB-035, PB-045, PB-016 | 29 | PB-035/PB-045 wait for the gate; PB-016 does not; PB-053 moved to Sprint 7 (D-064). At the observed maximum velocity |
| 10 | IDE I: editor spike, explorer, terminal, memory panel, context inspector | PB-046, PB-017, PB-018, PB-052 | 29 | PB-046 waits for the gate; the rest do not |
| 11 | IDE II and Git | PB-019, PB-047, PB-048 | 26 | Not gated |
| 12 | Agent edits, modes, crash recovery | PB-025, PB-023, PB-029 | 26 | Not gated |
| 13 | Verification | PB-030, PB-031, PB-032 | 29 | Not gated |
| 14 | Release hardening | PB-033 | 13 | Not gated; context scope follows the EXP-1 decision |

Total 296 provisional points over 11 sprints (292 before D-064; 265 before D-051 and D-052; 263 before D-050; 259 before D-046; 254 before PB-055, D-027). Sprints 8–13 before D-052 are now 9–14; earlier entries in this document and the Decisions Log keep the old numbers. Under GO-TRUNCATION-FIRST, PB-021 shrinks and polish items are trimmed; under NO-GO, project memory is not built and context work stops at the safety guarantees. Ungated items may be pulled forward into Sprint 7 while the scored runs execute (D-026).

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
| 2026-12-11 | **Sprint 4 closed; Sprint 5 planned.** PR 5 merged; PB-011, PB-012, PB-042 Done; M1 marked Done and M2 In progress. Sprint 5 drafted in [`plans/sprint-5.md`](../scrum/sprints/sprint-05.md) on branch `sprint/sprint-5`: tool registry, confinement, caps, headless loop, the `catalysta-exp` harness with Arm R, and EXP-1 subjects (PB-015, PB-024, PB-043, PB-055; 34 points). Ten decisions (S5-Q1–Q10) await the PO, including the proposed PB-015 split (new PB-057) and moving ingestion caps from PB-020 to PB-015. Sprint 4's real-database launch and live-server checks carried over as S5-00. Added status `Planned`. No code changed. | Sprint planning requested by the PO; implementation waits for authorization |
| 2026-12-11 | **Sprint 5 authorized (D-041).** S5-Q1–Q10 approved as recommended; PB-057 added (split from PB-015, 13 → 8 + 5); PB-015, PB-057, PB-024, PB-043, PB-055 In Progress. Working agreement: one branch per feature or fix, squash-merged into `sprint/sprint-5`; nothing pushed before PO review. | PO authorization |
| 2026-12-11 | **Sprint 5 implemented.** Workspace confinement, tool registry, caps and blob store (migration 7), execution log (migration 8), read/Git/write tools, `run_command` with Job Objects, tool items through the ledger and guard (`run_step`), the scripted mock, the headless agent loop, the `catalysta-exp` harness with Arm R and dry runs, and the EXP-1 subject candidates (W1 measured at 17.7× W; 4 W1 tasks and 2 W2 apps with oracles validated against reference solutions). PB-015, PB-057, PB-024, PB-043, PB-055 moved to In review. Decisions D-042, D-043; known issues K-024 (seed not sent), K-025 (symlink/8.3 tests skip here), K-026 (contract-test port race). S5-00 and S5-16 wait for the PO. | Sprint 5 implementation |
| 2026-12-11 | **Sprint 5 live checks.** The PO reported the desktop test on a real Sprint 3 database and the Polystrata check passed (S5-00). The live Arm R smoke (S5-16) ran one W1 task (oracle passed) and one W2 app (cut off by the smoke's 80-step cap) with no overflows; it found a PowerShell exit-code bug (K-027, fixed) and shell friction (system prompt updated). The runner now passes the endpoint's reasoning level. | PO testing and S5-16 |
| 2026-12-12 | **Sprint 6 authorized by the PO (D-045).** Cut `sprint/sprint-6` from `main`; drafted [`plans/sprint-6.md`](../scrum/sprints/sprint-06.md) with plan decisions S6-Q1–Q12 for the PO. Marked Sprint 5 Done (PR 6) and its PBIs Done. Backlog estimates and new PBIs (PB-058, PB-059) wait for the PO's answers | Start Sprint 6 at the PO's request |
| 2026-12-12 | **Sprint 6 plan approved (D-046).** The PO approved S6-Q1–Q12 as recommended. PB-020 13 → 8; new PB-058 (3) and PB-059 (3); PB-022 5 → 8; total 259 → 263 | PO approval |
| 2026-12-13 | **Sprint 6 implemented, except the freeze.** Tier-1 truncation rules (b)–(h), `context_release` and `context_recall` with hold and hysteresis, the pressure ladder, compaction with validation, fallback, and rollback, the server-overflow retry, the product policy in the desktop chat with a "Context compacted" note, Arms A, B, and D with the experiment-only sliding window and night batching, the product-policy soak, the `CX-9` cap, and the Tidewater frontend foundation. PB-020, PB-058, PB-022, PB-059, PB-060, PB-061 moved to In review; PB-054 stays In Progress until the re-pilot results are reviewed and the subjects frozen (S6-13, S6-14). Model switched to Qwen4 (D-047); subjects revised (D-048); 10-hour nights (D-049); PB-060 (D-050), PB-061 (D-051, D-053), the refactor sprint (D-052), and PB-066 (D-054) added by the PO. Known issues: K-020, K-024, K-026, K-029, K-030, K-031, K-032, K-034, K-035 resolved; K-025 mitigated (required in CI); K-033 partly resolved (total pinned user content is an open PO question). The first night of the re-pilot was lost to a launcher hang (K-035, fixed). | Sprint 6 implementation |
| 2026-12-14 | **System prompts and completion protocol specified (D-055, spec v3.4).** Nine prompts (Plan, Code, Debug × Small, Medium, Large) with the size set per provider profile; `SP-4` size targets; overrides in the app's data directory; project instruction files protected; `attempt_final` with an `awaiting_review` state. EXP-1 unchanged. PB-023 widened; PB-067, PB-068, PB-069, PB-070 added, unscheduled. Docs only | PO review of a Codex proposal |
| 2026-12-14 | **Plan mode may write Markdown files and project memory (D-056).** `SP-2`'s Plan posture adds `.md`-only `write_file`/`edit_file`; PB-023 updated | PO decision |
| 2026-12-16 | **Sprint 6 Review written** ([`plans/sprint-6.md`](../scrum/sprints/sprint-06.md), Sprint Review). Goal met; 35 points; EXP-1 subjects frozen (D-061) after three pilot rounds; proposed: PB-020, PB-058, PB-059, PB-060, PB-054 accepted, PB-022 and PB-061 once the PO has checked them in the app. Sprint 6 closes when its pull request merges; Sprint 7 (folding, Arm C, scored runs) needs the PO's authorization. | Sprint 6 review |
| 2026-12-16 | **Sprint 6 Done; Sprint 7 authorized by the PO (D-063).** Sprint 6 merged to `main` via PR 8; its PBIs marked Done. Cut `sprint/sprint-7` from `main` at `493ceea`; drafted [`plans/sprint-7.md`](../scrum/sprints/sprint-07.md) with plan decisions S7-Q1–Q10 for the PO. Backlog estimates and new PBIs (PB-073, PB-071, PB-072) wait for the PO's answers | PO authorization |
| 2026-12-16 | **Sprint 7 plan approved (D-064).** The PO approved S7-Q1–Q10 as recommended. PB-021 13 → 8; new PB-073 (3, gated), PB-071 (3), PB-072 (3); PB-053 (5) pulled forward from Sprint 9; Sprint 7 24 points; total 292 → 296 | PO approval |
| 2026-12-17 | **Sprint 7 built up to the scored runs.** Branch operations, segmentation, folding, the ladder's fold actions (PB-021), Arm C and M6 with the A/B/D equivalence check (PB-071), offline retention probes (PB-072), the agent soak, and safe chat rendering (PB-053) are in review. Smokes found two defects (fold summaries over an unstated cap; compaction thrash from summaries kept forever), fixed by D-065; AC-EX-4's decision part is measured by probes (D-066); the freeze is amended for Arm C (D-067, proposed). PB-044 waits for the PO's go-ahead for the scored nights | Sprint 7 progress |
| 2026-12-17 | **EXP-1 analysis tool added** (`catalysta-exp analyze`): `AC-EX-1` to `AC-EX-7` as the freeze's run counts and the decision rule, ready for after the nights. Sprint 7 now waits only on the PO: D-067's confirmation and the go-ahead for the scored nights | Sprint 7 progress |
| 2026-12-18 | Approved research consolidation (D-069): RX-1–8, PB-074–082, EXP-2–6 and Compact-Bench plan. No implementation or changes to EXP-1, existing estimates or sprint commitments. | PO approval of docs and research roadmap |
| 2026-12-18 | D-070 approved CompAct-Bench, BFCL and LongMemEval-V2, plus release benchmark reporting policy and PB-083–086. EXP-1 unchanged; no implementation or new sprint commitments. | PO approval |
| 2026-12-18 | **`main`'s research roadmap merged into `sprint/sprint-7`.** Its D-063/D-064 renumbered D-069/D-070 and its PB-071–083 renumbered PB-074–086 (Sprint 7's D-063–D-068, PB-071, PB-072 came first); Sprint 7's branch-tools item PB-070, which collided with D-055's PB-070, renumbered PB-073. Sprint 7's scope, points and scored runs unchanged | Merge reconciliation |
| 2026-12-21 | Recorded the PO's deferred direction (D-074, then numbered D-071): PB-051 re-scoped to a SQLite scrum record store and Scrum tab; new PB-087 (Coordinator projects, one request at a time), PB-088 (parallel threads), PB-089 (Markdown project memory, before project memory starts), PB-090 (project and sprint progress bars). Spec §4.6 marked for revision, §8.1.4 added, §8.2 rewritten. No estimates, no sprint commitments | PO direction |
| 2026-12-23 | **EXP-1 complete; gate proposed as ITERATE (D-071).** All 60 scored runs and probes done; [`exp-1-results.md`](../experiments/exp-1-results.md) written. `AC-EX-1`, `AC-EX-4`, `AC-EX-7` pass; `AC-EX-2`, `AC-EX-3`, `AC-EX-5`, `AC-EX-6` fail; B in C's place fails `AC-EX-2`, `AC-EX-3`. PB-044 in review pending the PO's confirmation; K-040–K-043 logged from the runs. Project memory stays gated; the remediation sprint needs authorization (Sprint 08, the dev-standards migration, starts once Sprint 7 merges) | Sprint 7 results |
| 2026-12-23 | **D-071 confirmed: EXP-1 gate ITERATE.** The PO confirmed the outcome and its remediation focus (K-041, K-040, K-042, the early-requirement regressions) and approved Sprint 7 for push and pull request. Sprint 7's PBIs close when it merges | PO confirmation |
