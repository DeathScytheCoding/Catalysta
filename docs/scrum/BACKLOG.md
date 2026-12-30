# Catalysta Backlog

Every piece of planned work, and what "done" means for each one. Items are never deleted or renumbered.
**Status is not kept here**: it lives only on [KANBAN.md](KANBAN.md).

**IDs:** new items use `B-001`, `B-002`, and so on. Items brought in from older planning files keep their original IDs.

**Priority:** `P1` next, `P2` soon, `P3` someday. Items brought in from the old backlog keep its scale:
`P0` foundational or release-critical, `P1` required for the MVP, `P2` supports the MVP, `P3` post-MVP or optional.

**Estimate:** story points on the scale 1, 2, 3, 5, 8, 13, comparing items with each other, not hours.
`13` means the item must be split before a sprint takes it. `TBD` means investigation is needed first (make that an item).
Re-estimate when you learn something that changes the work, and keep a dated note of the old estimate.

**Type:** the commit type the item will be squash merged as: `feat`, `fix`, `refactor`, `perf`, `style`, `docs`, `test`, `build`, `ci`, `chore`.

**Title:** a short noun phrase naming the feature or fix. It becomes the branch name (`feat/login-page`) and the commit title (`feat: login page`).

**Requirements:** each item names the spec IDs it delivers (`F-2`, `AC-4`) from [../SPEC.md](../SPEC.md).
Work that is not in the spec yet gets a spec change and a decision first.

## Related documents

- [SPEC.md](../SPEC.md): requirements, acceptance criteria and phases
- [Orchestration and context management plan](../design/orchestration-and-context-management-plan.md), cited as `OCM`
- [The rest of the old scrum document](../archive/dynamic-scrum.md): product vision, refinement notes, sprint roadmap, risks and questions (`R-`, `Q-`), milestones, change log
- [Sprint 1 item plans](../archive/plans/)
- [Experiment protocols and results](../experiments/), [EXP-1 subjects and freeze record](../../experiments/exp-1/), [research](../research/), [design concepts](../design/pb-061/), [system prompts](../system%20prompts/)

## Definition of Ready

An item may move from Proposed to Ready only when:

- Its outcome for the user is clear.
- It has an ID, type, priority, estimate and spec references.
- Its acceptance criteria are observable and testable.
- Its dependencies and known risks are written down.
- It is estimated at 8 points or fewer, or has been split.
- An agent could start it without inventing major requirements. (Investigation can itself be an item.)

## Index

| ID | Title | Type | Priority | Points | Requirements |
| --- | --- | --- | --- | --- | --- |
| PB-001 | Establish repository/workspace structure and a buildable Windows-first Tauri + React/TypeScript + Rust application shell | build | P0 | 5 | Phase 0; ARCH-1–5; PD-02 |
| PB-002 | Define the UI-agnostic Rust core command/event contract and Tauri IPC adapter boundary | feat | P0 | 8 | ARCH-1–5 |
| PB-003 | Implement append-only, sequence-numbered, persisted event log from the first milestone | feat | P0 | 8 | ARCH-3; DA-3 |
| PB-004 | Add SQLite persistence foundation, WAL configuration, migrations, and persistence trait | feat | P0 | 8 | DA-1; PD-12 |
| PB-005 | Add structured logging, diagnostics foundation, and secret-redaction conventions | feat | P0 | 3 | NF-4; DA-5 |
| PB-006 | Add persisted application settings framework and initial settings model | feat | P0 | 5 | Phase 0; §4.10 |
| PB-007 | Implement provider abstraction and OpenAI-compatible endpoint connectivity / ping | feat | P0 | 8 | PR-1–3; Phase 0 |
| PB-008 | Build deterministic OpenAI-compatible mock endpoint for provider and context tests | test | P0 | 8 | TI-1 |
| PB-009 | Implement normalized internal message, response, usage, and tool-call data model | feat | P0 | 8 | PR-3; TL-1 |
| PB-010 | Implement streaming OpenAI-compatible chat transport, cancellation, error mapping, and retries | feat | P0 | 13 | PR-1; PR-8; AC-PR-1 |
| PB-011 | Implement immutable context ledger and computed working-context view | feat | P0 | 13 | CX-1–3; DA-1; ARCH-2; CH-4 |
| PB-012 | Implement token estimation, output/reasoning reservation, calibration model, and request preflight guard (single invariant `estimate ≤ InputBudget`) | feat | P0 | 13 | CX-6; CX-8; PR-10; PR-12; AC-CX-1 |
| PB-013 | Implement serialized request queue and priority policy for foreground / summarization / folding requests | feat | P0 | 8 | ARCH-7; PR-9 |
| PB-014 | Build basic chat UI with streaming output, context meter, cancellation, and persisted conversation resume | feat | P0 | 13 | CH-1; CH-3; CH-4; CH-6 |
| PB-042 | Integrate the OS credential store (`keyring`) for provider API keys | feat | P0 | 3 | DA-5; §3.4; D-015; K-009 |
| PB-015 | Implement tool registry, built-in workspace tools (read/search/edit/run), structured results, output caps, and tool execution lifecycle | feat | P0 | 8 | TL-1–6; CX-5a; PI-6 |
| PB-057 | Write tools `edit_file` (exact single-match replace with a version check), `write_file`, `delete_file`, and `run_command` (child process, timeout, cancellation, Job Object tree kill, configurable shell, capped output) | feat | P0 | 5 | TL-2; TL-5; PI-6 |
| PB-024 | Implement the direct-mode agent tool loop, headless (the EXP-1 runner depends on it), with per-run autonomy limits | feat | P0 | 8 | TL-*; PM-7 |
| PB-043 | Build the EXP-1 headless harness | test | P0 | 8 | §6.10; TI-10 |
| PB-020 | Implement context ingestion caps, deduplication, stale/reasoning/retry truncation, and explicit release | feat | P0 | 8 | CX-5–5c |
| PB-058 | `context_release` and `context_recall` tools (arms B and C, and the product), recall hold period and hysteresis (`CX-5c`), M8 thrash counters | feat | P0 | 3 | CX-5a; CX-5c; CX-4d |
| PB-022 | Implement pressure ladder, budgeting and context assembly, and last-resort compaction with rollback | feat | P0 | 8 | CX-6–7; CX-11; OCM §9 |
| PB-054 | EXP-1 pilot: Arm R runs to keep only W1 tasks the model can solve, check W2 apps exceed 3× W, measure wall-clock cost per run, and freeze the subjects and run count | test | P0 | 3 | §6.10; Q-004; R-009 |
| PB-059 | EXP-1 Arms A, B, and D in the harness | test | P0 | 3 | §6.10 |
| PB-060 | `CX-9` per-message cap | feat | P0 | 2 | CX-9; K-033 |
| PB-061 | Frontend design foundation | feat | P1 | 8 | NF usability; K-010 |
| PB-055 | Author the EXP-1 subjects | test | P0 | 5 | §6.10 |
| PB-021 | Implement branch lifecycle, harness segmentation, validated structured summaries, folding, and reversible recall | feat | P0 | 8 | CX-3–4d; OCM §6.2, §9.4, §11 |
| PB-073 | Model-declared branches | feat | P1 | 3 | CX-3 source 3; CX-4b (1) |
| PB-071 | EXP-1 Arm C in the harness | test | P0 | 3 | §6.10 Arm C, M6; TI-10 |
| PB-072 | EXP-1 retention probes (M7) | test | P0 | 3 | §6.10 needles, M7, AC-EX-4; TI-3 |
| PB-074 | Mechanical execution-state extractor | feat | P0 | 5 | RX-1; PB-021; PB-022 |
| PB-075 | Transparent and hybrid compaction policies | feat | P0 | 8 | RX-2; PB-074; PB-021; PB-022 |
| PB-076 | EXP-2 continuation and Compact-Bench | test | P0 | 5 | RX-7; PB-074–075; PB-030; PB-043 |
| PB-083 | CompAct-Bench secondary suite | test | P0 | 5 | RX-7; PB-074–076 |
| PB-044 | Run EXP-1 on the reference models, analyze against `AC-EX-*`, write `docs/experiments/exp-1-results.md`, and log the gate decision | test | P0 | 5 | §6.10; D-022 |
| PB-062 | Refactor baseline measurements | perf | P1 | 3 | NF performance; D-052 |
| PB-063 | Redundant code reduction | refactor | P1 | 8 | ARCH-1–5; D-052 |
| PB-064 | Hot path efficiency | perf | P1 | 8 | NF performance; D-052 |
| PB-035 | Project memory store | feat | P0 | 8 | MEM-1–6, MEM-10, MEM-12–15; AC-MEM-1–3, 5–6 |
| PB-045 | Memory tools and context digest | feat | P0 | 8 | MEM-7–9; CX-4e; PI-11; AC-MEM-4 |
| PB-016 | Permission policy engine | feat | P0 | 13 | PM-1–13; PJ-1–5; PI-2–6; PI-9; AC-SF-* |
| PB-053 | Chat tool-call display and safe rendering | feat | P0 | 5 | CH-1; CH-7; PI-8; AC-SF-4 |
| PB-065 | Message timestamps | feat | P2 | 2 | CH-1; CH-4 |
| PB-066 | Loading messages | feat | P2 | 2 | CH-1 |
| PB-046 | Project Memory panel | feat | P1 | 5 | MEM-11 |
| PB-017 | Manual-mode editor workspace | feat | P0 | 13 | ED-1; ED-3–5; WIN-1–2; §3.5 |
| PB-018 | Integrated terminal | feat | P1 | 8 | ED-12–13; AC-ED-5 |
| PB-052 | Context inspector | feat | P1 | 3 | CX-12; CH-6 |
| PB-019 | Document service and checkpoints | feat | P0 | 13 | ED-6, ED-9–10; AC-ED-2/3/6 |
| PB-047 | Git service | feat | P0 | 8 | GIT-1–2, GIT-4–6; AC-GIT-1–4 |
| PB-048 | Git panel | feat | P1 | 5 | GIT-3 |
| PB-025 | Changed-files panel | feat | P1 | 8 | ED-7–8, ED-11 |
| PB-023 | Mode manifests and prompts | feat | P1 | 5 | SP-1–9; AC-SP-1, AC-SP-3 |
| PB-067 | Completion protocol | feat | P1 | 5 | TL-2; TL-7; CH-9; AC-SP-4–6; AC-SF-9 |
| PB-068 | Prompt sizes and overrides | feat | P1 | 3 | SP-3; SP-4; SP-9; PR-2; AC-SP-1–3 |
| PB-069 | System Prompts settings page | feat | P2 | 5 | §4.10; SP-3; SP-4; AC-SP-2 |
| PB-070 | Prompt experiment | test | P2 | TBD | SP-1; SP-4; TL-7 |
| PB-077 | Safe tool-call recovery | feat | P1 | 5 | RX-3; PB-015; PB-024; PB-031 |
| PB-078 | Evidence-gated completion experiment | test | P1 | 5 | RX-4; PB-070; TL-7 |
| PB-079 | Context and recovery profiles | feat | P1 | 3 | RX-5; PB-070; TI-8 |
| PB-080 | Cross-model configuration matrix | test | P1 | 5 | RX-5; PB-079; PB-032 |
| PB-084 | BFCL tool-calling suite | test | P1 | 5 | RX-7; PB-077; PB-080 |
| PB-085 | LongMemEval-V2 memory suite | test | P1 | 5 | RX-6–7; PB-035; PB-045 |
| PB-029 | Crash recovery and replay | feat | P0 | 13 | ARCH-6; DA-4; AC-RL-1 |
| PB-030 | Synthetic sessions and retention harness | test | P0 | 13 | TI-2–7; AC-CX-* |
| PB-031 | Security injection corpus | test | P0 | 8 | PI-10; AC-SF-* |
| PB-032 | Reference-model validation matrix | test | P1 | 8 | TI-8–9; PD-19–PD-20 |
| PB-033 | Release hardening | chore | P0 | 13 | NF-*; WIN-5; AC-RL-*; §6.9 |
| PB-086 | Benchmark reports | docs | P1 | 3 | RX-9; PB-076; PB-083–085 |
| PB-026 | Orchestrator delegation | feat | P3 | 13 | OR-1–8; OCM §4, §5.3 |
| PB-027 | Stuck detection and escalation | feat | P3 | 13 | OR-9–14; OCM §5.5, §12.5, §16 |
| PB-028 | Three-pane orchestrator layout | feat | P3 | 8 | OR-14; §8.1 |
| PB-037 | Structured task data model | feat | P3 | 8 | OCM §5, §5.3, §5.4 |
| PB-038 | Persistent Manager state | feat | P3 | 8 | OCM §3.3, §9.7, §15.1 |
| PB-039 | Dependency-aware task scheduling | feat | P3 | 8 | OCM §7; ARCH-7; PR-9 |
| PB-040 | Worker profiles and isolated execution | feat | P3 | 8 | OCM §4, §5.3 |
| PB-041 | Task approval and rollover | feat | P3 | 8 | OCM §12, §16 |
| PB-049 | Persistent knowledge base | feat | P3 | TBD | `docs/SPEC.md` §8.3 Phases 8–10; OCM §10 |
| PB-081 | Hierarchical memory consolidation | feat | P3 | TBD | RX-6; PB-049 |
| PB-082 | EXP-6 worker isolation comparison | test | P3 | TBD | RX-8; PB-026; PB-037–041 |
| PB-050 | Multi-agent orchestration | feat | P3 | TBD | `docs/SPEC.md` §8.1; OCM |
| PB-051 | Scrum record store | feat | P3 | TBD | `docs/SPEC.md` §8.2; D-074 |
| PB-090 | Project progress bars | feat | P3 | TBD | `docs/SPEC.md` §8.2; D-074 |
| PB-089 | Markdown project memory | feat | P1 | TBD | `docs/SPEC.md` §4.6 note; D-074 |
| PB-087 | Coordinator projects | feat | P3 | TBD | `docs/SPEC.md` §8.1.4 (`OR-15`–`OR-17`); D-074 |
| PB-088 | Parallel threads | feat | P3 | TBD | `docs/SPEC.md` §8.1.4 (`OR-17`); D-074 |
| PB-034 | PWA companion | feat | P3 | TBD | Post-MVP Phase 7 |
| PB-036 | Later provider and agent extensions | feat | P3 | TBD | `docs/SPEC.md` §8 |
| PB-056 | Server-specific thinking detection | feat | P2 | 3 | PR-12; D-036 |
| B-001 | Dev standards setup | chore | P1 | 3 | none (process) |
| B-002 | Project documents | docs | P1 | 8 | none (process) |
| B-003 | Formatter and linter setup | build | P1 | 3 | none (process) |
| B-004 | Code formatting | style | P1 | 1 | none (process) |
| B-005 | README layout | docs | P1 | 2 | none (process) |
| B-006 | Changelog | docs | P1 | 2 | none (process) |
| B-007 | Version tag names | chore | P1 | 1 | none (process) |
| B-008 | Plan loss during compaction | fix | P1 | 5 | CX-4c; CX-7; CX-13; D-071 |
| B-009 | Repeated compaction under pressure | fix | P1 | 3 | CX-7; AC-CX-2; D-071 |
| B-010 | Fold summary length rejections | fix | P1 | 3 | CX-4c; AC-EX-6; D-071 |
| B-011 | Large-file write guidance | feat | P1 | 2 | TL-2; D-058; D-080 |
| B-012 | Early-requirement regression review | docs | P1 | 2 | AC-EX-3; D-071 |
| B-013 | Experiment threshold check | feat | P1 | 3 | §6.10; AC-EX-2; AC-EX-5; D-071 |
| B-014 | Retention needles in files | feat | P1 | 5 | §6.10; M7; AC-EX-4; D-071 |
| B-015 | Remediation smoke runs | test | P1 | 2 | §6.10; D-071 |
| B-016 | Decisions lost from reasoning | fix | P1 | 3 | CX-7; PR-7; D-082 |
| B-020 | Re-run launchers and checks | test | P1 | 3 | §6.10; AC-EX-2; K-055 |
| B-021 | Re-run repository tasks | test | P1 | 5 | §6.10 (W1); D-081 |
| B-022 | Re-run apps | test | P1 | 5 | §6.10 (W2); D-081 |
| B-023 | Re-run build check and pilot | test | P1 | 3 | §6.10; D-081; AC-EX-6 |
| B-024 | Re-run subject freeze | test | P1 | 2 | §6.10 (Evidence rule) |
| B-025 | Re-run scored runs | test | P1 | 3 | §6.10; M1 to M13 |
| B-026 | Re-run results and gate decision | docs | P1 | 3 | §6.10; AC-EX-1 to AC-EX-7 |
| B-027 | Fold summaries slightly too long | fix | P1 | 1 | CX-4c; AC-EX-6; D-093 |
| B-028 | Unreachable items behind summaries | fix | P1 | 2 | CX-4d; CX-7; D-094 |
| B-029 | Summary replay check | test | P1 | 3 | CX-4c; CX-7; TI-3 |
| B-030 | Shared system prompt | feat | P1 | 3 | SP-1; SP-5; SP-8; §6.10 |
| B-031 | Summaries that miss the task | fix | P1 | 3 | CX-4b; CX-7; SP-6; K-061 |
| B-032 | Outdated entries in summaries | fix | P1 | 3 | CX-7; D-065; K-062 |
| B-033 | Summary heading and recall wording | fix | P1 | 2 | CX-4d; CX-7; K-041 |
| B-034 | Fresh subjects for the new pilot | test | P1 | 8 | §6.10; D-098 |
| B-050 | Command output that never ends | fix | P0 | 2 | TL-5; K-067 |
| B-035 | Reasoning lost during a run | fix | P0 | 3 | PR-7; CX-5; D-099 |
| B-036 | Note for repeated calls | feat | P0 | 2 | D-100 |
| B-037 | Edits refused after own changes | fix | P0 | 2 | ED-6; D-101 |
| B-038 | Check against the request | feat | P0 | 2 | RX-4; D-102 |
| B-039 | Repeated thoughts | fix | P0 | 2 | PR-7; D-103 |
| B-060 | Todo list | feat | P0 | 3 | TL-8; D-104 |
| B-061 | Submitting finished work | feat | P0 | 3 | TL-7; D-105 |
| B-062 | Goal check | feat | P0 | 5 | TL-9; RX-4; D-106 |
| B-063 | Reviewer model setting | feat | P2 | 3 | TL-9; D-110 |
| B-064 | Todo list in the app | feat | P1 | 3 | TL-8; D-110 |
| B-070 | Goal check sees all work | fix | P0 | 5 | TL-9; D-112 |
| B-071 | Goal check that cannot tell | fix | P0 | 3 | TL-9; D-113 |
| B-072 | Time kept for a last check | feat | P0 | 2 | TL-9; PM-7; D-115 |
| B-073 | Check results that outlast compaction | fix | P0 | 3 | CX-4c; CX-7; D-114 |
| B-074 | Run endings and costs | feat | P0 | 2 | §6.10; D-116 |
| B-075 | Reasoning effort of the goal check | feat | P1 | 2 | TL-9; PR-12 |
| B-076 | Goal reviewer, second version | fix | P1 | 5 | TL-9; K-069 |

## Items

<!--
### B-001 Login page

- **Type:** feat
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** F-1, AC-1
- **From idea:** Users should be able to sign in
- **Depends on:** none
- **Description:** A page where existing users sign in with email and password.
- **Acceptance criteria:**
  - A user with a valid email and password reaches the dashboard
  - A wrong password shows an error and does not say which field was wrong
  - The form works with the keyboard alone
- **Notes:** dated notes when the item changes (re-estimated, split, reworded), never erased
-->

### PB-001 Establish repository/workspace structure and a buildable Windows-first Tauri + React/TypeScript + Rust application shell

- **Type:** build
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** Phase 0; ARCH-1–5; PD-02
- **Description:** Establish repository/workspace structure and a buildable Windows-first Tauri + React/TypeScript + Rust application shell
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 1, target S1).

### PB-002 Define the UI-agnostic Rust core command/event contract and Tauri IPC adapter boundary

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** ARCH-1–5
- **Description:** Define the UI-agnostic Rust core command/event contract and Tauri IPC adapter boundary
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 2, target S1).

### PB-003 Implement append-only, sequence-numbered, persisted event log from the first milestone

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** ARCH-3; DA-3
- **Description:** Implement append-only, sequence-numbered, persisted event log from the first milestone
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 3, target S1).

### PB-004 Add SQLite persistence foundation, WAL configuration, migrations, and persistence trait

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** DA-1; PD-12
- **Description:** Add SQLite persistence foundation, WAL configuration, migrations, and persistence trait
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 4, target S1).

### PB-005 Add structured logging, diagnostics foundation, and secret-redaction conventions

- **Type:** feat
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** NF-4; DA-5
- **Description:** Add structured logging, diagnostics foundation, and secret-redaction conventions
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 5, target S1).

### PB-006 Add persisted application settings framework and initial settings model

- **Type:** feat
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** Phase 0; §4.10
- **Description:** Add persisted application settings framework and initial settings model
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 6, target S2).

### PB-007 Implement provider abstraction and OpenAI-compatible endpoint connectivity / ping

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** PR-1–3; Phase 0
- **Description:** Implement provider abstraction and OpenAI-compatible endpoint connectivity / ping
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 7, target S2).

### PB-008 Build deterministic OpenAI-compatible mock endpoint for provider and context tests

- **Type:** test
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** TI-1
- **Description:** Build deterministic OpenAI-compatible mock endpoint for provider and context tests
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 8, target S2).

### PB-009 Implement normalized internal message, response, usage, and tool-call data model

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** PR-3; TL-1
- **Description:** Implement normalized internal message, response, usage, and tool-call data model
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 9, target S2).

### PB-010 Implement streaming OpenAI-compatible chat transport, cancellation, error mapping, and retries

- **Type:** feat
- **Priority:** P0
- **Estimate:** 13
- **Requirements:** PR-1; PR-8; AC-PR-1
- **Description:** Implement streaming OpenAI-compatible chat transport, cancellation, error mapping, and retries
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 10, target S3).

### PB-011 Implement immutable context ledger and computed working-context view

- **Type:** feat
- **Priority:** P0
- **Estimate:** 13
- **Requirements:** CX-1–3; DA-1; ARCH-2; CH-4
- **Description:** Implement immutable context ledger and computed working-context view. *Includes (plan review 2026-12-09):* move conversation state from the frontend into the core, persist user messages (today only assistant turns are saved, K-015), route the existing Sprint 3 chat path through the ledger, and define how the ledger relates to the event log. Estimate to be revisited at Sprint 4 planning
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 11, target S4).

### PB-012 Implement token estimation, output/reasoning reservation, calibration model, and request preflight guard (single invariant `estimate ≤ InputBudget`)

- **Type:** feat
- **Priority:** P0
- **Estimate:** 13
- **Requirements:** CX-6; CX-8; PR-10; PR-12; AC-CX-1
- **Description:** Implement token estimation, output/reasoning reservation, calibration model, and request preflight guard (single invariant `estimate ≤ InputBudget`); request streamed usage (`stream_options.include_usage`) and handle servers that send none (K-016)
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 12, target S4).

### PB-013 Implement serialized request queue and priority policy for foreground / summarization / folding requests

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** ARCH-7; PR-9
- **Description:** Implement serialized request queue and priority policy for foreground / summarization / folding requests
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 13, target S3).

### PB-014 Build basic chat UI with streaming output, context meter, cancellation, and persisted conversation resume

- **Type:** feat
- **Priority:** P0
- **Estimate:** 13
- **Requirements:** CH-1; CH-3; CH-4; CH-6
- **Description:** Build basic chat UI with streaming output, context meter, cancellation, and persisted conversation resume. *Note (2026-12-09):* resume restores assistant turns only; user messages are not persisted (K-015, fixed under PB-011) *Update (2026-12-10):* chat bubbles for user turns with plain assistant replies, a collapsed grey "Thought" block fed by `reasoning_content`/`reasoning`/`<think>` (display and persistence of the text only; ledger and context exclusion stay in PB-011), minimal safe markdown, and a "User cancelled." note.
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 14, target S3).

### PB-042 Integrate the OS credential store (`keyring`) for provider API keys

- **Type:** feat
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** DA-5; §3.4; D-015; K-009
- **Description:** **New.** Integrate the OS credential store (`keyring`) for provider API keys; resolves K-009. Prerequisite before any real API key is used
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 15, target S4).

### PB-015 Implement tool registry, built-in workspace tools (read/search/edit/run), structured results, output caps, and tool execution lifecycle

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** TL-1–6; CX-5a; PI-6
- **Description:** Implement tool registry, built-in workspace tools (read/search/edit/run), structured results, output caps, and tool execution lifecycle. *Includes (D-026):* path canonicalization and confinement to the workspace root (`PI-6`, moved from PB-016); re-estimate at Sprint 5 planning. *Split 2026-12-11 (D-041):* write tools and `run_command` moved to PB-057; ingestion caps `CX-5`(a) moved here from PB-020 because every EXP-1 arm shares them
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 16, target S5).

### PB-057 Write tools `edit_file` (exact single-match replace with a version check), `write_file`, `delete_file`, and `run_command` (child process, timeout, cancellation, Job Object tree kill, configurable shell, capped output)

- **Type:** feat
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** TL-2; TL-5; PI-6
- **Description:** **New (split from PB-015, D-041).** Write tools `edit_file` (exact single-match replace with a version check), `write_file`, `delete_file`, and `run_command` (child process, timeout, cancellation, Job Object tree kill, configurable shell, capped output)
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 16a, target S5).

### PB-024 Implement the direct-mode agent tool loop, headless (the EXP-1 runner depends on it), with per-run autonomy limits

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** TL-*; PM-7
- **Description:** Implement the direct-mode agent tool loop, headless (the EXP-1 runner depends on it), with per-run autonomy limits. *Re-scoped (was 13):* chat tool-call rendering split out to PB-053
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 17, target S5).

### PB-043 Build the EXP-1 headless harness

- **Type:** test
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** §6.10; TI-10
- **Description:** **New.** Build the EXP-1 headless harness: disposable-working-copy runner for W1 tasks and W2 build-from-a-prompt sessions, hidden-suite scoring, metrics M1–M13, mock-endpoint dry run. Arms are added as their features land (R first, then A, D, B, C). *Moved earlier (was S7)* so the Arm R pilot can start. *Sprint 5 planning:* lives in a new crate `catalysta-exp` so experiment-only auto-approve never ships in the app (D-041)
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 18, target S5).

### PB-020 Implement context ingestion caps, deduplication, stale/reasoning/retry truncation, and explicit release

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** CX-5–5c
- **Description:** Implement context ingestion caps, deduplication, stale/reasoning/retry truncation, and explicit release. *Split 2026-12-12 (D-046):* `context_release`, `context_recall`, and the anti-thrash hold moved to PB-058; ingestion caps already moved to PB-015 (D-041)
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 19, target S6).

### PB-058 `context_release` and `context_recall` tools (arms B and C, and the product), recall hold period and hysteresis (`CX-5c`), M8 thrash counters

- **Type:** feat
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** CX-5a; CX-5c; CX-4d
- **Description:** **New (split from PB-020, D-046).** `context_release` and `context_recall` tools (arms B and C, and the product), recall hold period and hysteresis (`CX-5c`), M8 thrash counters
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 19a, target S6).

### PB-022 Implement pressure ladder, budgeting and context assembly, and last-resort compaction with rollback

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** CX-6–7; CX-11; OCM §9
- **Description:** Implement pressure ladder, budgeting and context assembly, and last-resort compaction with rollback. *Re-scoped (was 8; 13 before the rescope):* the inspector UI is split out to PB-052. *Moved earlier (was S7):* Arm A needs compaction. *Re-estimated 2026-12-12 (D-046, 5 → 8):* gains the server-overflow retry deferred from PB-012 (D-029) and the chat's compaction marker
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 20, target S6).

### PB-054 EXP-1 pilot: Arm R runs to keep only W1 tasks the model can solve, check W2 apps exceed 3× W, measure wall-clock cost per run, and freeze the subjects and run count

- **Type:** test
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** §6.10; Q-004; R-009
- **Description:** **New.** EXP-1 pilot: Arm R runs to keep only W1 tasks the model can solve, check W2 apps exceed 3× W, measure wall-clock cost per run, and freeze the subjects and run count
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 21, target S6).

### PB-059 EXP-1 Arms A, B, and D in the harness

- **Type:** test
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** §6.10
- **Description:** **New (D-046).** EXP-1 Arms A, B, and D in the harness: per-conversation `ContextPolicy`, the experiment-only sliding window, M5 and M8 measured, mock dry run of R, A, B, D, and a live 32k smoke
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 21a, target S6).

### PB-060 `CX-9` per-message cap

- **Type:** feat
- **Priority:** P0
- **Estimate:** 2
- **Requirements:** CX-9; K-033
- **Description:** **New (D-050).** `CX-9` per-message cap: a user message over 2,000 tokens keeps its first 2,000 tokens pinned and the rest becomes a truncatable, recallable attachment (rule (h), `context_release`)
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 21b, target S6).

### PB-061 Frontend design foundation

- **Type:** feat
- **Priority:** P1
- **Estimate:** 8
- **Requirements:** NF usability; K-010
- **Description:** **New (D-051).** Frontend design foundation. *First, design concepts:* five distinct whole-app designs made with the frontend-design skill, each shown as a mockup of the same screens (Chat with a streamed reply, thinking, and the context meter; Provider settings; the shell with room for the later IDE panes), for the PO to compare and pick one; nothing is built before the pick. *Then, from the chosen design:* design tokens (colour for light and dark, type, spacing, radius, motion) as CSS custom properties; an app shell with a navigation rail and grid areas for the IDE panes of Sprints 10–11; shared control styles (buttons, fields, selects, checkboxes, notices, sections, the context meter); Chat and Provider settings moved onto them; `Chat.tsx` split into smaller components; the Sprint 1 event-log demo shown in development builds only. No behaviour change. Resolves K-010
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 21c, target S6).

### PB-055 Author the EXP-1 subjects

- **Type:** test
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** §6.10
- **Description:** **New (D-027).** Author the EXP-1 subjects: measure Catalysta's repository against the W1 size rule and pick W1 tasks; write ≥ 2 W2 app prompts (≥ 20 numbered requirements each) with hidden acceptance suites, stored under `experiments/exp-1/` and excluded from working copies (D-041)
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 22, target S5).

### PB-021 Implement branch lifecycle, harness segmentation, validated structured summaries, folding, and reversible recall

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** CX-3–4d; OCM §6.2, §9.4, §11
- **Description:** Implement branch lifecycle, harness segmentation, validated structured summaries, folding, and reversible recall. *Re-scoped:* no Manager review and no subagent/escalation branch sources. *Split 2026-12-16 (D-064):* the model-declared branch tools move to PB-073; promotion to memory (`CX-4e`) stays with PB-045
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 23, target S7).

### PB-073 Model-declared branches

- **Type:** feat
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** CX-3 source 3; CX-4b (1)
- **Description:** **New (split from PB-021, D-064).** Model-declared branches: `context_branch_open(label)` and `context_branch_close(outcome, summary)`, per-profile exposure, model-supplied summaries validated by `CX-4c`. **Gated** with project memory: not built under GO-TRUNCATION-FIRST
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 23a, target After the gate). Old title: "Model-declared branches: `context_branch_open(label)` and `context_branch_close(outcome, summary)`, per-profile exposure, model-supplied summaries validated by `CX-4c`".

### PB-071 EXP-1 Arm C in the harness

- **Type:** test
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** §6.10 Arm C, M6; TI-10
- **Description:** **New (D-064).** EXP-1 Arm C in the harness: `plan::arm("C")`, M6 (folds, compression, first-pass validity), a check that A, B, D send the same requests as the frozen runner's commit, a five-arm mock dry run, and a live smoke of C at 32k
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 23b, target S7).

### PB-072 EXP-1 retention probes (M7)

- **Type:** test
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** §6.10 needles, M7, AC-EX-4; TI-3
- **Description:** **New (D-064).** EXP-1 retention probes (M7): offline after each run from its ledger, at the middle and last step, one request per checkpoint, scored by containment; the decision-needle-in-summary check (`AC-CX-5`)
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 23c, target S7).

### PB-074 Mechanical execution-state extractor

- **Type:** feat
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** RX-1; PB-021; PB-022
- **Description:** Experimental mechanical execution-state extractor (RX-1); extend existing CX-4/7 paths without changing EXP-1; deterministic evidence, conflict protection and recall tests
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 23d, target After EXP-1). Old title: "Experimental mechanical execution-state extractor (RX-1)".

### PB-075 Transparent and hybrid compaction policies

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** RX-2; PB-074; PB-021; PB-022
- **Description:** Experimental transparent and hybrid compaction policies; atomic preflight, validation/rollback, trust and audit; keep model-summary baseline
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 23e, target After EXP-1). Old title: "Experimental transparent and hybrid compaction policies".

### PB-076 EXP-2 continuation and Compact-Bench

- **Type:** test
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** RX-7; PB-074–075; PB-030; PB-043
- **Description:** EXP-2 paired continuation and Compact-Bench integration: pin upstream code/data, run production/mechanical controls, retention and isolated task pilot; adapter and provenance; compare strategies using task success, damage and retention
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 23f, target After EXP-1). Old title: "EXP-2 paired continuation and Compact-Bench integration".

### PB-083 CompAct-Bench secondary suite

- **Type:** test
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** RX-7; PB-074–076
- **Description:** Evaluate and integrate CompAct-Bench as a distinct EXP-2 secondary suite: confirm runnable public subset/licensing, pin cutoff/retention protocol and measure paired continuation; preserve upstream vs adapted results
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 23g, target After EXP-1; PB-076 pilot). Old title: "Evaluate and integrate CompAct-Bench as a distinct EXP-2 secondary suite".

### PB-044 Run EXP-1 on the reference models, analyze against `AC-EX-*`, write `docs/experiments/exp-1-results.md`, and log the gate decision

- **Type:** test
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** §6.10; D-022
- **Description:** **New.** Run EXP-1 on the reference models, analyze against `AC-EX-*`, write `docs/experiments/exp-1-results.md`, and log the gate decision
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 24, target S7).

### PB-062 Refactor baseline measurements

- **Type:** perf
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** NF performance; D-052
- **Description:** **New (D-052).** Refactor sprint baseline: measure before changing anything. Benchmarks and timings for the hot paths (preflight and token estimation, view rebuild, Tier-1 batch, compaction, ledger reads and writes, tool execution, streaming, the chat UI under long conversations), a duplication and size survey, and the targets each later item is judged against
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 24a, target S8). Old title: "Refactor sprint baseline".

### PB-063 Redundant code reduction

- **Type:** refactor
- **Priority:** P1
- **Estimate:** 8
- **Requirements:** ARCH-1–5; D-052
- **Description:** **New (D-052).** Reduce redundant code across the workspace: shared helpers for repeated patterns (error mapping, test fixtures and mocks, IPC wiring, the frontend's event handling), long functions split (for example `run_step_in_slot`, `relieve`, `compact_now`), crate boundaries decided where they ease testing, dead code removed. Code the gate decision retires is removed, not refactored. No behaviour change: every gate green and the soak unchanged
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 24b, target S8). Old title: "Reduce redundant code across the workspace".

### PB-064 Hot path efficiency

- **Type:** perf
- **Priority:** P1
- **Estimate:** 8
- **Requirements:** NF performance; D-052
- **Description:** **New (D-052).** Efficiency and performance: fix what PB-062 measured as slow or wasteful (allocations and clones, repeated token counting, SQLite query and transaction shape, re-renders in long chats), each change judged against its baseline and kept only if it helps
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 24c, target S8). Old title: "Efficiency and performance".

### PB-035 Project memory store

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** MEM-1–6, MEM-10, MEM-12–15; AC-MEM-1–3, 5–6
- **Description:** Implement the project memory store: typed entries, status vocabularies, links, provenance, append-only revisions, SQLite schema with forward migrations, and the scrum-compatible schema fixture. *Re-scoped* from "persistent knowledge records + task checkpoints"
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 25, target S9). Old title: "Implement the project memory store".

### PB-045 Memory tools and context digest

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** MEM-7–9; CX-4e; PI-11; AC-MEM-4
- **Description:** **New.** Implement memory tools, prompt conventions, context digest, and fold-to-memory promotion
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 26, target S9). Old title: "Implement memory tools, prompt conventions, context digest, and fold-to-memory promotion".

### PB-016 Permission policy engine

- **Type:** feat
- **Priority:** P0
- **Estimate:** 13
- **Requirements:** PM-1–13; PJ-1–5; PI-2–6; PI-9; AC-SF-*
- **Description:** Implement permission policy engine, approval UI, workspace trust, protected paths, and path confinement. *Reduced:* the reviewer-subagent auto-approve mode is deferred. Path canonicalization and workspace confinement moved to PB-015 (D-026); protected paths stay here. *Re-scoped 2026-12-11 (D-044):* per-chat modes Ask / Custom / Unchained replace Ask me / DCG / Full-send; adds the scope model (sandbox per chat, project root, trusted folders), read-anywhere with sensitive-path prompts, hard-denied paths, saved command-prefix rules with a chain-splitting parser for PowerShell, cmd, and POSIX shells, reply-to-deny, catastrophic-command prompts, and projects with a trust dialog (overlaps PB-017's project open). Estimate to be revisited at planning; likely to split. *D-055:* project instruction files loaded as trusted instructions are protected paths
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 27, target S9). Old title: "Implement permission policy engine, approval UI, workspace trust, protected paths, and path confinement". 13 points: must be split before a sprint takes it.

### PB-053 Chat tool-call display and safe rendering

- **Type:** feat
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** CH-1; CH-7; PI-8; AC-SF-4
- **Description:** *Pulled forward to Sprint 7 (D-064, S7-Q9).* **New (split from PB-024).** Chat tool-call display and safe rendering: collapsible tool calls and results, sanitized markdown, no remote resources, Unicode tricks flagged *Partly delivered early (2026-12-10):* minimal safe markdown (no raw HTML, images blocked, links shown as text with their destination). Remaining: link click-through, Unicode-trick flagging, tool-call display. *Done in S7 (2026-12-17), in review.*
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 28, target S7).

### PB-065 Message timestamps

- **Type:** feat
- **Priority:** P2
- **Estimate:** 2
- **Requirements:** CH-1; CH-4
- **Description:** **New (D-053).** Message timestamps: each message shows when it was sent or finished on the line under it (the line where the live "Writing…" state shows while a reply streams). A user setting shows or hides them (default to be decided); resumed conversations show the stored times
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 28a, target TBD). Old title: "Message timestamps".

### PB-066 Loading messages

- **Type:** feat
- **Priority:** P2
- **Estimate:** 2
- **Requirements:** CH-1
- **Description:** **New (D-054).** Loading messages while a reply is written: the status line under a streaming message (D-053) rotates through short, varied messages instead of a fixed "Writing…", as Claude's apps do. The list of messages is written later with the PO; respects reduced motion
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 28b, target TBD). Old title: "Loading messages while a reply is written".

### PB-046 Project Memory panel

- **Type:** feat
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** MEM-11
- **Description:** **New.** Build the Project Memory panel: list/filter, detail with links and provenance, edit (revision), create, archive
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 29, target S10). Old title: "Build the Project Memory panel".

### PB-017 Manual-mode editor workspace

- **Type:** feat
- **Priority:** P0
- **Estimate:** 13
- **Requirements:** ED-1; ED-3–5; WIN-1–2; §3.5
- **Description:** Deliver manual-mode workspace on an embedded editor component: CodeMirror spike first, then project open, file explorer, tabs, save, search, and file watching
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 30, target S10). Old title: "Deliver manual-mode workspace on an embedded editor component: CodeMirror spike first, then project open, file explorer, tabs, save, search, and file watching". 13 points: must be split before a sprint takes it.

### PB-018 Integrated terminal

- **Type:** feat
- **Priority:** P1
- **Estimate:** 8
- **Requirements:** ED-12–13; AC-ED-5
- **Description:** Implement terminal integration with ConPTY, streaming output, cancellation, and command timeouts
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 31, target S10). Old title: "Implement terminal integration with ConPTY, streaming output, cancellation, and command timeouts".

### PB-052 Context inspector

- **Type:** feat
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** CX-12; CH-6
- **Description:** **New (split from PB-022).** Basic context inspector UI: usage bar by category, item list with states and token counts, operations timeline, pin/fold/drop/recall controls
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 32, target S10). Old title: "Basic context inspector UI: usage bar by category, item list with states and token counts, operations timeline, pin/fold/drop/recall controls".

### PB-019 Document service and checkpoints

- **Type:** feat
- **Priority:** P0
- **Estimate:** 13
- **Requirements:** ED-6, ED-9–10; AC-ED-2/3/6
- **Description:** Implement document service, optimistic concurrency, checkpoints, diff view, and file/task revert
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 33, target S11). Old title: "Implement document service, optimistic concurrency, checkpoints, diff view, and file/task revert". 13 points: must be split before a sprint takes it.

### PB-047 Git service

- **Type:** feat
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** GIT-1–2, GIT-4–6; AC-GIT-1–4
- **Description:** **New.** Implement the `GitService` trait and git CLI backend: status, diff, stage/unstage, commit, branch list/create/switch; read-only model tools
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 34, target S11). Old title: "Implement the `GitService` trait and git CLI backend".

### PB-048 Git panel

- **Type:** feat
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** GIT-3
- **Description:** **New.** Build the Git panel: grouped changes, diff view, commit box, branch switcher
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 35, target S11). Old title: "Build the Git panel".

### PB-025 Changed-files panel

- **Type:** feat
- **Priority:** P1
- **Estimate:** 8
- **Requirements:** ED-7–8, ED-11
- **Description:** Implement changed-files panel and agent edit visualization. *Re-scoped (was 13):* per-hunk revert, follow-agent, and review-before-apply are SHOULD
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 36, target S12). Old title: "Implement changed-files panel and agent edit visualization".

### PB-023 Mode manifests and prompts

- **Type:** feat
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** SP-1–9; AC-SP-1, AC-SP-3
- **Description:** Implement mode manifests and preliminary Plan / Code / Debug prompts. *Re-scoped (was 8):* Orchestrator prompt deferred. *Widened (D-055):* nine bundled prompts (three modes × Small / Medium / Large) starting from the PO's V3 set, reviewed against the tools actually registered; one prompt per request chosen by the profile's size and the chat's mode; a default describes only the mode's allowlisted tools. *D-056:* Plan's write tools limited to `.md` files in code. Estimate to be revisited at planning
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37, target S12). Old title: "Implement mode manifests and preliminary Plan / Code / Debug prompts".

### PB-067 Completion protocol

- **Type:** feat
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** TL-2; TL-7; CH-9; AC-SP-4–6; AC-SF-9
- **Description:** **New (D-055).** Completion protocol: the `attempt_final` control tool, the `awaiting_review` and `replied` run states, Accept & Finish in chat, typed feedback starting a new run, rejection of mixed, empty, duplicate, and stale calls, pending reviews kept across restarts, headless auto-accept, and the bounded corrective note. Not used by EXP-1
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37a, target Unscheduled). Old title: "Completion protocol".

### PB-068 Prompt sizes and overrides

- **Type:** feat
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** SP-3; SP-4; SP-9; PR-2; AC-SP-1–3
- **Description:** **New (D-055).** Prompt size per provider profile (default from the context window, never silently overridden, fixed-overhead warning) and prompt overrides in the app's data directory with fallback, restore, and run records (size, mode, source, hash); storage keyed by prompt set so profiles can follow
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37b, target Unscheduled). Old title: "Prompt size per provider profile (default from the context window, never silently overridden, fixed-overhead warning) and prompt overrides in the app's data directory with fallback, restore, and run records (size, mode, source, hash)".

### PB-069 System Prompts settings page

- **Type:** feat
- **Priority:** P2
- **Estimate:** 5
- **Requirements:** §4.10; SP-3; SP-4; AC-SP-2
- **Description:** **New (D-055).** System Prompts settings page: size and mode pickers, prompt editor (embedded editor component where available), save, discard, restore default, customised marker, unsaved-changes warning, live token estimate and size warnings. Builds on PB-061's controls and PB-068's storage
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37c, target Unscheduled). Old title: "System Prompts settings page".

### PB-070 Prompt experiment

- **Type:** test
- **Priority:** P2
- **Estimate:** TBD
- **Requirements:** SP-1; SP-4; TL-7
- **Description:** **New (D-055).** Prompt experiment after the EXP-1 gate: V3 prompts against shorter variants, and `attempt_final` with and without the corrective note, measured by completion rate, correctness, tokens per completed task, redundant reads, invalid calls, early stops, context exhaustion, and revisions. Uses the `catalysta-exp` harness; does not change EXP-1's frozen conditions
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37d, target Unscheduled). Old title: "Prompt experiment after the EXP-1 gate: V3 prompts against shorter variants, and `attempt_final` with and without the corrective note, measured by completion rate, correctness, tokens per completed task, redundant reads, invalid calls, early stops, context exhaustion, and revisions". 2026-12-26 (D-096): the order is the EXP-1 re-run, then the tools that its result supports, then the Medium and Large prompts updated to match those tools (guidance for a dropped tool comes out), then this experiment. It runs the same tasks with Small against Medium at 60k to 128k, and with Small against Large at 128k and up. The app uses Small at every size until then. Not part of Sprint 11. Later the same day the user moved an early version forward: Small, Medium and Large at 128k, without the missing tools, run with the re-run's harness (`experiments/exp-1-rerun/prompt-size/`). Result 2026-12-27: Small 52, Medium 54, Large 40 of 60, one run each; Small stays. Single runs differ by 5 to 6 requirements, so Medium's lead of 2 says nothing, and Large's failed edits (9 to 17 per run) are worth a look when it is tested with its tools.

### PB-077 Safe tool-call recovery

- **Type:** feat
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** RX-3; PB-015; PB-024; PB-031
- **Description:** Structured safe tool-call recovery: classify, repair unambiguous syntax only, validate again, bound retry; scripted fault injection and live EXP-4 comparison
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37e, target After EXP-1). Old title: "Structured safe tool-call recovery".

### PB-078 Evidence-gated completion experiment

- **Type:** test
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** RX-4; PB-070; TL-7
- **Description:** EXP-3 optional evidence-gated completion experiment; compare prompt-only workflow with mechanical verifier using recorded tool evidence; preserve user review and mode permissions
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37f, target After EXP-1). Old title: "EXP-3 optional evidence-gated completion experiment".

### PB-079 Context and recovery profiles

- **Type:** feat
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** RX-5; PB-070; TI-8
- **Description:** Extend provider profiles with experimental context/recovery configuration; record model/backend/version, quantization and profile provenance; keep guards and permissions invariant
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37g, target After EXP-1). Old title: "Extend provider profiles with experimental context/recovery configuration".

### PB-080 Cross-model configuration matrix

- **Type:** test
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** RX-5; PB-079; PB-032
- **Description:** EXP-5 cross-model configuration matrix: extend PB-070/PB-032 rather than duplicate their existing prompt experiments; measure paired task success, retention, recovery and cost
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37h, target After EXP-1). Old title: "EXP-5 cross-model configuration matrix".

### PB-084 BFCL tool-calling suite

- **Type:** test
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** RX-7; PB-077; PB-080
- **Description:** Integrate BFCL V4 selected function-call and multi-turn cases for EXP-4/5; compare same model before/after recovery, preserve tool authorization, distinguish upstream vs adapted scores
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37i, target After EXP-1; PB-077). Old title: "Integrate BFCL V4 selected function-call and multi-turn cases for EXP-4/5; compare same model before/after recovery, preserve tool authorization, distinguish upstream vs adapted scores".

### PB-085 LongMemEval-V2 memory suite

- **Type:** test
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** RX-6–7; PB-035; PB-045
- **Description:** Evaluate LongMemEval-V2 (agent experience and reuse) with typed lexical project memory; pin public tasks and compare matched memory-enabled/disabled runs, with provenance and abstention
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 37j, target After EXP-1 GO; PB-035/045). Old title: "Evaluate LongMemEval-V2 (agent experience and reuse) with typed lexical project memory".

### PB-029 Crash recovery and replay

- **Type:** feat
- **Priority:** P0
- **Estimate:** 13
- **Requirements:** ARCH-6; DA-4; AC-RL-1
- **Description:** Implement crash recovery, interrupted-run handling, and event/context/memory replay
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 38, target S12). Old title: "Implement crash recovery, interrupted-run handling, and event/context/memory replay". 13 points: must be split before a sprint takes it.

### PB-030 Synthetic sessions and retention harness

- **Type:** test
- **Priority:** P0
- **Estimate:** 13
- **Requirements:** TI-2–7; AC-CX-*
- **Description:** Build synthetic session generator, retention harness, fault injection, and context-tier test suite
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 39, target S13). Old title: "Build synthetic session generator, retention harness, fault injection, and context-tier test suite". 13 points: must be split before a sprint takes it.

### PB-031 Security injection corpus

- **Type:** test
- **Priority:** P0
- **Estimate:** 8
- **Requirements:** PI-10; AC-SF-*
- **Description:** Build security injection corpus (including Git and memory payloads) and permission/path-scope regression suite
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 40, target S13). Old title: "Build security injection corpus (including Git and memory payloads) and permission/path-scope regression suite".

### PB-032 Reference-model validation matrix

- **Type:** test
- **Priority:** P1
- **Estimate:** 8
- **Requirements:** TI-8–9; PD-19–PD-20
- **Description:** Run reference-model validation matrix and record measured provider/model profiles, including the project-memory checks (dead-end re-exploration, decision recall after restart; SHOULD, D-026)
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 41, target S13). Old title: "Run reference-model validation matrix and record measured provider/model profiles, including the project-memory checks (dead-end re-exploration, decision recall after restart".

### PB-033 Release hardening

- **Type:** chore
- **Priority:** P0
- **Estimate:** 13
- **Requirements:** NF-*; WIN-5; AC-RL-*; §6.9
- **Description:** Complete performance, 8-hour soak, Windows packaging, documentation, and release hardening
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 42, target S14). Old title: "Complete performance, 8-hour soak, Windows packaging, documentation, and release hardening". 13 points: must be split before a sprint takes it.

### PB-086 Benchmark reports

- **Type:** docs
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** RX-9; PB-076; PB-083–085
- **Description:** Implement benchmark reporting and release workflow: versioned reports, README best released results, historical release-note deltas/regressions, missing-data labels and comparison provenance
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 42a, target Before first scored public release report). Old title: "Implement benchmark reporting and release workflow".

### PB-026 Orchestrator delegation

- **Type:** feat
- **Priority:** P3
- **Estimate:** 13
- **Requirements:** OR-1–8; OCM §4, §5.3
- **Description:** Implement orchestrator delegation, worker profiles, scoped execution packages, isolated subagent contexts, Manager-reviewed completion, and run state
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 43, target Post-MVP). Old title: "Implement orchestrator delegation, worker profiles, scoped execution packages, isolated subagent contexts, Manager-reviewed completion, and run state". 13 points: must be split before a sprint takes it.

### PB-027 Stuck detection and escalation

- **Type:** feat
- **Priority:** P3
- **Estimate:** 13
- **Requirements:** OR-9–14; OCM §5.5, §12.5, §16
- **Description:** Implement loop/stuck detection, escalation report, bounded resolution, task revision tracking, and recovery after interruptions
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 44, target Post-MVP). Old title: "Implement loop/stuck detection, escalation report, bounded resolution, task revision tracking, and recovery after interruptions". 13 points: must be split before a sprint takes it.

### PB-028 Three-pane orchestrator layout

- **Type:** feat
- **Priority:** P3
- **Estimate:** 8
- **Requirements:** OR-14; §8.1
- **Description:** Implement three-pane orchestrator / subagent / editor layout and run controls
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 45, target Post-MVP). Old title: "Implement three-pane orchestrator / subagent / editor layout and run controls".

### PB-037 Structured task data model

- **Type:** feat
- **Priority:** P3
- **Estimate:** 8
- **Requirements:** OCM §5, §5.3, §5.4
- **Description:** Implement structured task, subtask, and todo data model with native task tools, acceptance criteria, and task amendments
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 46, target Post-MVP). Old title: "Implement structured task, subtask, and todo data model with native task tools, acceptance criteria, and task amendments".

### PB-038 Persistent Manager state

- **Type:** feat
- **Priority:** P3
- **Estimate:** 8
- **Requirements:** OCM §3.3, §9.7, §15.1
- **Description:** Implement persistent Manager state and context epochs for reconstructable orchestration continuity
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 47, target Post-MVP). Old title: "Implement persistent Manager state and context epochs for reconstructable orchestration continuity".

### PB-039 Dependency-aware task scheduling

- **Type:** feat
- **Priority:** P3
- **Estimate:** 8
- **Requirements:** OCM §7; ARCH-7; PR-9
- **Description:** Implement dependency-aware task scheduling with a dependency graph and sequential execution
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 48, target Post-MVP). Old title: "Implement dependency-aware task scheduling with a dependency graph and sequential execution".

### PB-040 Worker profiles and isolated execution

- **Type:** feat
- **Priority:** P3
- **Estimate:** 8
- **Requirements:** OCM §4, §5.3
- **Description:** Implement worker profiles, scoped execution packages, and isolated worker execution
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 49, target Post-MVP). Old title: "Implement worker profiles, scoped execution packages, and isolated worker execution".

### PB-041 Task approval and rollover

- **Type:** feat
- **Priority:** P3
- **Estimate:** 8
- **Requirements:** OCM §12, §16
- **Description:** Implement explicit user approval, task completion review, task rollover, and task revision tracking
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 50, target Post-MVP). Old title: "Implement explicit user approval, task completion review, task rollover, and task revision tracking".

### PB-049 Persistent knowledge base

- **Type:** feat
- **Priority:** P3
- **Estimate:** TBD
- **Requirements:** `docs/SPEC.md` §8.3 Phases 8–10; OCM §10
- **Description:** **New placeholder.** Full persistent knowledge base: semantic/hybrid search, source indexing, historical conversation retrieval, consolidation
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 51, target Post-MVP). Old title: "Full persistent knowledge base".

### PB-081 Hierarchical memory consolidation

- **Type:** feat
- **Priority:** P3
- **Estimate:** TBD
- **Requirements:** RX-6; PB-049
- **Description:** Advanced hierarchical memory consolidation and hybrid retrieval experiments; no separate compactor required initially
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 51a, target Post-MVP). Old title: "Advanced hierarchical memory consolidation and hybrid retrieval experiments".

### PB-082 EXP-6 worker isolation comparison

- **Type:** test
- **Priority:** P3
- **Estimate:** TBD
- **Requirements:** RX-8; PB-026; PB-037–041
- **Description:** EXP-6 compare single-agent, shared-history workers, isolated workers and structured handoffs with verified evidence; sequential same-model first
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 51b, target Post-MVP). Old title: "EXP-6 compare single-agent, shared-history workers, isolated workers and structured handoffs with verified evidence".

### PB-050 Multi-agent orchestration

- **Type:** feat
- **Priority:** P3
- **Estimate:** TBD
- **Requirements:** `docs/SPEC.md` §8.1; OCM
- **Description:** **New placeholder.** Multi-agent orchestration umbrella (Manager mode, workers, scheduler, escalation); reinstating it needs a Decisions Log entry
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 52, target Post-MVP). Old title: "Multi-agent orchestration umbrella (Manager mode, workers, scheduler, escalation)".

### PB-051 Scrum record store

- **Type:** feat
- **Priority:** P3
- **Estimate:** TBD
- **Requirements:** `docs/SPEC.md` §8.2; D-074
- **Description:** **Re-scoped (D-074).** Scrum record store: backlog items, sprints, and each sprint's todo items as SQLite rows with recorded statuses, links, and revisions; agent tools to create and update them instead of keeping backlogs and todo lists in files; a Scrum (project management) tab with backlog, board, sprint, and todo views. Gated with project memory (EXP-1)
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 53, target v2). Old title: "Scrum record store".

### PB-090 Project progress bars

- **Type:** feat
- **Priority:** P3
- **Estimate:** TBD
- **Requirements:** `docs/SPEC.md` §8.2; D-074
- **Description:** **New (D-074).** Progress bars along the top of a project: a long project bar (done backlog items over the whole backlog) above a shorter bar per sprint (done todo items over that sprint's list), computed only from PB-051's recorded statuses, weighted by estimate when every item has one and otherwise by count, labeled as an estimate; clicking a sprint's bar opens its plan
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 53a, target v2; after PB-051). Old title: "Progress bars along the top of a project".

### PB-089 Markdown project memory

- **Type:** feat
- **Priority:** P1
- **Estimate:** TBD
- **Requirements:** `docs/SPEC.md` §4.6 note; D-074
- **Description:** **New (D-074).** Markdown project memory: rewrite spec §4.6 and `AC-MEM-*` so memory is Markdown files with an index loaded each session and free-form entries the agent writes for anything it needs to remember; decide where the files live (project folder or app data, given D-027's Git-conflict concern), how revisions and crash safety work for files, and how `PI-11` covers hand-edited files. Must land before PB-035/PB-045 start; any weakened `AC-MEM-*` threshold needs its own Decisions Log entry
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 53b, target Before project memory; gated by EXP-1). Old title: "Markdown project memory".

### PB-087 Coordinator projects

- **Type:** feat
- **Priority:** P3
- **Estimate:** TBD
- **Requirements:** `docs/SPEC.md` §8.1.4 (`OR-15`–`OR-17`); D-074
- **Description:** **New (D-074).** Coordinator projects, one request at a time: a per-project mode setting (Classic: one agent in the project folder; Coordinator: a coordinator chat that opens threads with subagents, each with a fresh context); threads forward errors to the coordinator, and the coordinator can forward the user's coordinator-chat messages to a thread; a concurrency setting that ships supporting only one request at a time. First delivery of PB-026/PB-028; reconcile scope and estimates with them when planned
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 53c, target Post-MVP). Old title: "Coordinator projects, one request at a time".

### PB-088 Parallel threads

- **Type:** feat
- **Priority:** P3
- **Estimate:** TBD
- **Requirements:** `docs/SPEC.md` §8.1.4 (`OR-17`); D-074
- **Description:** **New (D-074).** Parallel threads: raise the concurrency setting above one, with a scheduler that keeps two threads from editing the same files and a request queue within provider limits. A later sprint than PB-087
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 53d, target Post-MVP; after PB-087). Old title: "Parallel threads".

### PB-034 PWA companion

- **Type:** feat
- **Priority:** P3
- **Estimate:** TBD
- **Requirements:** Post-MVP Phase 7
- **Description:** PWA companion, LAN access, authentication, and remote approvals (mobile / remote agent supervision)
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 54, target Post-MVP). Old title: "PWA companion, LAN access, authentication, and remote approvals (mobile / remote agent supervision)".

### PB-036 Later provider and agent extensions

- **Type:** feat
- **Priority:** P3
- **Estimate:** TBD
- **Requirements:** `docs/SPEC.md` §8
- **Description:** Anthropic provider, per-subagent model selection, MCP, concurrent subagents, LSP/debugger, and other later extensions
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 55, target Post-MVP). Old title: "Anthropic provider, per-subagent model selection, MCP, concurrent subagents, LSP/debugger, and other later extensions".

### PB-056 Server-specific thinking detection

- **Type:** feat
- **Priority:** P2
- **Estimate:** 3
- **Requirements:** PR-12; D-036
- **Description:** **New (D-036).** Detect thinking capability from server-specific metadata where available: Ollama `/api/show` capabilities (`thinking`), llama.cpp `/props` chat template (`enable_thinking`), and LM Studio's native model API if it reports it (to be checked). Fills "can think" only while unknown, as reply-based detection does
- **Acceptance criteria:** the requirement and criterion IDs under Requirements, as [../SPEC.md](../SPEC.md) states them, and the outcomes in the description; the old backlog listed no others
- **Notes:** 2026-12-24: brought in from `docs/DYNAMIC-SCRUM.md` §5.1 (order 56, target Unscheduled). Old title: "Detect thinking capability from server-specific metadata where available: Ollama `/api/show` capabilities (`thinking`), llama.cpp `/props` chat template (`enable_thinking`), and LM Studio's native model API if it reports it (to be checked)".

### B-001 Dev standards setup

- **Type:** chore
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** none
- **Description:** `AGENTS.md` from the dev-standards template, `.editorconfig`, `.gitattributes`, commit hook, PR template and `.gitignore` additions; `CLAUDE.md` and `style-guide.md` folded in and removed; stray files removed.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-001 Dev standards setup"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-090) are converted into this file by B-002.

### B-002 Project documents

- **Type:** docs
- **Priority:** P1
- **Estimate:** 8
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** B-001
- **Description:** `docs/SPEC.md`, `DECISIONS.md`, `KNOWN_ISSUES.md`, `LESSONS.md`, `HANDOFF.md` and `docs/scrum/` converted from the old planning files, keeping every ID, decision, criterion and history entry.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-002 Project documents"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-090) are converted into this file by B-002.

### B-003 Formatter and linter setup

- **Type:** build
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** B-001
- **Description:** rustfmt, toolchain and workspace lints as the Rust note says; the frontend keeps Prettier and ESLint (project exception).
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-003 Formatter and linter setup"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-090) are converted into this file by B-002.

### B-004 Code formatting

- **Type:** style
- **Priority:** P1
- **Estimate:** 1
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** B-001
- **Description:** The formatters run over the whole codebase; formatting changes only.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-004 Code formatting"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-090) are converted into this file by B-002.

### B-005 README layout

- **Type:** docs
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** B-001
- **Description:** `readme.md` rewritten as `README.md` in the dev-standards layout, keeping all its real content.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-005 README layout"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-090) are converted into this file by B-002.

### B-006 Changelog

- **Type:** docs
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** B-001
- **Description:** `CHANGELOG.md` with a section per tag, and every manifest at 0.7.0 to match the `v0.7.0` tag.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-006 Changelog"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-090) are converted into this file by B-002.

### B-007 Version tag names

- **Type:** chore
- **Priority:** P1
- **Estimate:** 1
- **Requirements:** none (process work; D-075)
- **From idea:** the PO's request of 2026-12-24 to fix the incorrect tags
- **Depends on:** none
- **Description:** The tags `v0.3.0` to `v0.7.0` replaced by `0.3.0` to `0.7.0` on the same commits.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-007 Version tag names"
- **Notes:** 2026-12-24: created during Sprint 08.

### B-008 Plan loss during compaction

- **Type:** fix
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** CX-4c; CX-7; CX-13; D-071
- **From idea:** K-041
- **Depends on:** none
- **Description:** Compaction keeps the model's plan and unfinished work: file contents no longer make the summarizer request too large, a missing file name no longer discards a summary, and every summary carries a work-in-progress section from the ledger.
- **Acceptance criteria:** in [sprints/sprint-09.md](sprints/sprint-09.md), section "B-008 Plan loss during compaction"
- **Notes:** 2026-12-24: created with the Sprint 09 plan.

### B-009 Repeated compaction under pressure

- **Type:** fix
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** CX-7; AC-CX-2; D-071
- **From idea:** K-041
- **Depends on:** B-008
- **Description:** A compaction aims for 70% of the input budget, so the next one is not due a step later.
- **Acceptance criteria:** in [sprints/sprint-09.md](sprints/sprint-09.md), section "B-009 Repeated compaction under pressure"
- **Notes:** 2026-12-24: created with the Sprint 09 plan.

### B-010 Fold summary length rejections

- **Type:** fix
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** CX-4c; AC-EX-6; D-071
- **From idea:** K-040
- **Depends on:** none
- **Description:** The summarizer is asked for less than the cap, and a small overshoot is trimmed instead of rejected. `AC-EX-6` keeps counting first replies strictly.
- **Acceptance criteria:** in [sprints/sprint-09.md](sprints/sprint-09.md), section "B-010 Fold summary length rejections"
- **Notes:** 2026-12-24: created with the Sprint 09 plan.

### B-011 Large-file write guidance

- **Type:** feat
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** TL-2; D-058; D-080
- **From idea:** K-042
- **Depends on:** none
- **Description:** The re-run's system prompt explains append mode, and the run metrics count its use and cut-off writes.
- **Acceptance criteria:** in [sprints/sprint-09.md](sprints/sprint-09.md), section "B-011 Large-file write guidance"
- **Notes:** 2026-12-24: created with the Sprint 09 plan.

### B-012 Early-requirement regression review

- **Type:** docs
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** AC-EX-3; D-071
- **From idea:** D-071, focus item 4
- **Depends on:** run folders from the user's machine
- **Description:** The runs that lost early requirements are traced, and the causes are added to the results file.
- **Acceptance criteria:** in [sprints/sprint-09.md](sprints/sprint-09.md), section "B-012 Early-requirement regression review"
- **Notes:** 2026-12-24: created with the Sprint 09 plan.

### B-013 Experiment threshold check

- **Type:** feat
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** §6.10; AC-EX-2; AC-EX-5; D-071
- **From idea:** the Sprint 7 retro action
- **Depends on:** none
- **Description:** A command that reports thresholds a plan cannot reach, and the re-run's design document.
- **Acceptance criteria:** in [sprints/sprint-09.md](sprints/sprint-09.md), section "B-013 Experiment threshold check"
- **Notes:** 2026-12-24: created with the Sprint 09 plan.

### B-014 Retention needles in files

- **Type:** feat
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** §6.10; M7; AC-EX-4; D-071
- **From idea:** the Sprint 7 retro action; K-047
- **Depends on:** none
- **Description:** Needles are planted in content that context management can remove, and scored only when the run read them.
- **Acceptance criteria:** in [sprints/sprint-09.md](sprints/sprint-09.md), section "B-014 Retention needles in files"
- **Notes:** 2026-12-24: created with the Sprint 09 plan.

### B-015 Remediation smoke runs

- **Type:** test
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** §6.10; D-071
- **From idea:** D-071
- **Depends on:** B-008 to B-011; the user's go-ahead and model server
- **Description:** Four unscored live runs that check the fixes before the re-run is prepared.
- **Acceptance criteria:** in [sprints/sprint-09.md](sprints/sprint-09.md), section "B-015 Remediation smoke runs"
- **Notes:** 2026-12-24: created with the Sprint 09 plan.

### B-016 Decisions lost from reasoning

- **Type:** fix
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** CX-7; PR-7; D-082
- **From idea:** K-048, found by B-012
- **Depends on:** B-008
- **Description:** Compaction carries what a thinking model found and decided in its reasoning, which the summarizer never saw.
- **Acceptance criteria:** in [sprints/sprint-09.md](sprints/sprint-09.md), section "B-016 Decisions lost from reasoning"
- **Notes:** 2026-12-24: added to Sprint 09 at the user's decision, after the review.

### B-020 Re-run launchers and checks

- **Type:** test
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** §6.10; AC-EX-2; K-055
- **From idea:** K-055
- **Depends on:** none
- **Description:** Launchers for the re-run's build, build check, pilot and nights, and a threshold check that also compares the bar with Arm R.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-020 Re-run launchers and checks"
- **Notes:** 2026-12-24: created with the Sprint 10 plan.

### B-021 Re-run repository tasks

- **Type:** test
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** §6.10 (W1); D-081
- **From idea:** D-071
- **Depends on:** folder access to the hidden material on the user's PC
- **Description:** Six new tasks on Catalysta's repository with hidden suites, reference solutions and needles; four are used and two are reserves.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-021 Re-run repository tasks"
- **Notes:** 2026-12-24: created with the Sprint 10 plan.

### B-022 Re-run apps

- **Type:** test
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** §6.10 (W2); D-081
- **From idea:** D-071
- **Depends on:** folder access to the hidden material on the user's PC
- **Description:** Three new app prompts with a starting notes folder, hidden suites, reference apps and needles; two are used and one is a reserve.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-022 Re-run apps"
- **Notes:** 2026-12-24: created with the Sprint 10 plan.

### B-023 Re-run build check and pilot

- **Type:** test
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** §6.10; D-081; AC-EX-6
- **From idea:** D-071
- **Depends on:** B-015's live runs; B-020 to B-022; the K-044 and K-045 update merged; the user's go-ahead and model server
- **Description:** The one build, an unscored Arm C check on used-up subjects, and the pilot that admits the new subjects.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-023 Re-run build check and pilot"
- **Notes:** 2026-12-24: created with the Sprint 10 plan.

### B-024 Re-run subject freeze

- **Type:** test
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** §6.10 (Evidence rule)
- **From idea:** D-071
- **Depends on:** B-023
- **Description:** The record that fixes everything before the first scored run.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-024 Re-run subject freeze"
- **Notes:** 2026-12-24: created with the Sprint 10 plan.

### B-025 Re-run scored runs

- **Type:** test
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** §6.10; M1 to M13
- **From idea:** D-071
- **Depends on:** B-024; the user's go-ahead for each night
- **Description:** The scored nights for five arms, and the retention probes.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-025 Re-run scored runs"
- **Notes:** 2026-12-24: created with the Sprint 10 plan.

### B-026 Re-run results and gate decision

- **Type:** docs
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** §6.10; AC-EX-1 to AC-EX-7
- **From idea:** D-071
- **Depends on:** B-025
- **Description:** The results file and the gate decision, which the user confirms.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-026 Re-run results and gate decision"
- **Notes:** 2026-12-24: created with the Sprint 10 plan.

### B-027 Fold summaries slightly too long

- **Type:** fix
- **Priority:** P1
- **Estimate:** 1
- **Requirements:** CX-4c; AC-EX-6; D-093
- **From idea:** K-058, found by B-023's build check
- **Depends on:** none
- **Description:** Folds are asked for at 60% of their size limit, so that fewer first replies run over it.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-027 Fold summaries slightly too long"
- **Notes:** 2026-12-25: added to Sprint 10 at the user's decision.

### B-028 Unreachable items behind summaries

- **Type:** fix
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** CX-4d; CX-7; D-094
- **From idea:** K-060, found by reading the code
- **Depends on:** none
- **Description:** The model can list and recall every item that a fold or compaction summary replaced, and is told about recall only when it has the tool.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-028 Unreachable items behind summaries"
- **Notes:** 2026-12-25: added to Sprint 10 at the user's decision.

### B-029 Summary replay check

- **Type:** test
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** CX-4c; CX-7; TI-3
- **From idea:** the prompt review
- **Depends on:** the model server
- **Description:** Recorded compactions and folds from used-up subjects are summarized again with the old and the new wording, and judged by a rule fixed beforehand.
- **Acceptance criteria:** in [sprints/sprint-11.md](sprints/sprint-11.md), section "B-029 Summary replay check"
- **Notes:** 2026-12-26: proposed with the Sprint 11 plan; waits for the user's approval.

### B-030 Shared system prompt

- **Type:** feat
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** SP-1; SP-5; SP-8; §6.10
- **From idea:** the user, 2026-12-26
- **Depends on:** none
- **Description:** The app and the experiments send one short system prompt from one file.
- **Acceptance criteria:** in [sprints/sprint-11.md](sprints/sprint-11.md), section "B-030 Shared system prompt"
- **Notes:** 2026-12-26: proposed with the Sprint 11 plan; waits for the user's approval.

### B-031 Summaries that miss the task

- **Type:** fix
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** CX-4b; CX-7; SP-6; K-061
- **From idea:** K-061, found by the prompt review
- **Depends on:** B-029
- **Description:** The summarizers are shown the user's request and asked for the next steps.
- **Acceptance criteria:** in [sprints/sprint-11.md](sprints/sprint-11.md), section "B-031 Summaries that miss the task"
- **Notes:** 2026-12-26: proposed with the Sprint 11 plan; waits for the user's approval.

### B-032 Outdated entries in summaries

- **Type:** fix
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** CX-7; D-065; K-062
- **From idea:** K-062, found by the prompt review
- **Depends on:** B-029; B-031
- **Description:** Entries that are done, wrong or repeated leave the summary and stay in the ledger.
- **Acceptance criteria:** in [sprints/sprint-11.md](sprints/sprint-11.md), section "B-032 Outdated entries in summaries"
- **Notes:** 2026-12-26: proposed with the Sprint 11 plan; waits for the user's approval.

### B-033 Summary heading and recall wording

- **Type:** fix
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** CX-4d; CX-7; K-041
- **From idea:** the prompt review
- **Depends on:** none
- **Description:** A summary says that the work is the model's own, and context_recall says when to use it.
- **Acceptance criteria:** in [sprints/sprint-11.md](sprints/sprint-11.md), section "B-033 Summary heading and recall wording"
- **Notes:** 2026-12-26: proposed with the Sprint 11 plan; waits for the user's approval.

### B-034 Fresh subjects for the new pilot

- **Type:** test
- **Priority:** P1
- **Estimate:** 8
- **Requirements:** §6.10; D-098
- **Depends on:** none to write them; the fixes' final commit before they are published
- **Description:** Six repository tasks and three apps for the new pilot, on which no harness fix was tried, as hard as round 2's.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-034 Fresh subjects for the new pilot"
- **Notes:** 2026-12-26: added to Sprint 10 after pilot round 2 (D-098).

### B-035 Reasoning lost during a run

- **Type:** fix
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** PR-7; CX-5; D-099
- **From idea:** the user, 2026-12-26; K-063
- **Depends on:** none
- **Description:** The model keeps seeing its recent reasoning while it works on a request.
- **Acceptance criteria:** Reasoning goes back with its tool calls until the turn is complete; it never takes more than its share, except for the newest thought; it leaves with a reply that is compacted, folded or dropped; a3b and a4b go on thinking past step 50 in a run on the user's PC.
- **Notes:** 2026-12-26: asked for directly by the user, as the harness fixes of D-098.

### B-036 Note for repeated calls

- **Type:** feat
- **Priority:** P0
- **Estimate:** 2
- **Requirements:** D-100
- **From idea:** the user, 2026-12-26; K-064
- **Depends on:** none
- **Description:** The model is told when it goes in circles, and what to do next.
- **Acceptance criteria:** A note after the third identical call and after every 15 commands without a changed file; a changed file starts the count again; reading different places never triggers it; the run report counts the notes.
- **Notes:** 2026-12-26: asked for directly by the user, as the harness fixes of D-098.

### B-037 Edits refused after own changes

- **Type:** fix
- **Priority:** P0
- **Estimate:** 2
- **Requirements:** ED-6; AC-ED-6; D-101
- **From idea:** the user, 2026-12-26; K-065
- **Depends on:** none
- **Description:** An edit with the version from before the run's own last change goes through.
- **Acceptance criteria:** The edit and the append go through; a change from outside the run, an unknown version and the replacement of a whole file are treated as before; the run report counts the updated versions.
- **Notes:** 2026-12-26: part of the harness fixes of D-098.

### B-038 Check against the request

- **Type:** feat
- **Priority:** P0
- **Estimate:** 2
- **Requirements:** RX-4; D-102
- **From idea:** the user, 2026-12-26; K-066
- **Depends on:** none
- **Description:** The model is reminded to compare its real output with the request.
- **Acceptance criteria:** A plan can turn it on; it comes at its interval and once before the end, only after changed files; a trial with and without it on development subjects decides whether it stays.
- **Notes:** 2026-12-26: part of the harness fixes of D-098.

### B-050 Command output that never ends

- **Type:** fix
- **Priority:** P0
- **Estimate:** 2
- **Requirements:** TL-5; K-067
- **Depends on:** none
- **Description:** A process that survives its command cannot hold up the tool call or the run.
- **Acceptance criteria:** in [sprints/sprint-10.md](sprints/sprint-10.md), section "B-050 Command output that never ends"
- **Notes:** 2026-12-27: found when the prompt size test hung.

### B-039 Repeated thoughts

- **Type:** fix
- **Priority:** P0
- **Estimate:** 2
- **Requirements:** PR-7; D-103
- **From idea:** K-068, found by the harness check
- **Depends on:** B-035
- **Description:** A thought that starts over an earlier one is not there to be copied again.
- **Acceptance criteria:** The shared opening leaves the context; different thoughts are left alone; a long repeated thought brings a note; in the next runs no thought comes back more than once.
- **Notes:** 2026-12-28: part of the harness fixes of D-098.

### B-060 Todo list

- **Type:** feat
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** TL-8; D-104
- **From idea:** the user, 2026-12-29
- **Depends on:** none
- **Description:** The agent plans long work in a list that it cannot lose.
- **Acceptance criteria:** One call saves the list; a refused call leaves the earlier one; every request ends with the saved list in every kind of context handling; the list outlasts a restart; its size counts before the guard decides.
- **Notes:** 2026-12-29: built at the user's direct request, after [research](../research/2026-12-29-todo-goal-finish.md).

### B-061 Submitting finished work

- **Type:** feat
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** TL-7; D-105
- **From idea:** the user, 2026-12-29
- **Depends on:** B-060
- **Description:** The agent ends its work with `attempt_final`, and a plain reply is judged the same way.
- **Acceptance criteria:** A submission ends the run with its message and every call has a result; beside other calls nothing runs; open entries send the agent back at most twice; the prompt names the tools only when they are offered.
- **Notes:** 2026-12-29: built at the user's direct request, after [research](../research/2026-12-29-todo-goal-finish.md).

### B-062 Goal check

- **Type:** feat
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** TL-9; RX-4; D-106
- **From idea:** the user, 2026-12-29
- **Depends on:** B-061
- **Description:** Work with a goal goes on until the goal is met, or ends with the goal reported as unmet.
- **Acceptance criteria:** The harness runs the goal's commands; a separate request without tools judges the words; what is missing goes back to the agent; the refusals are limited; an unusable answer is reported as unverified; a command that names the hidden suite is refused. Waits for a try on recorded runs with the real model (K-069).
- **Notes:** 2026-12-29: built at the user's direct request, after [research](../research/2026-12-29-todo-goal-finish.md).

### B-063 Reviewer model setting

- **Type:** feat
- **Priority:** P2
- **Estimate:** 3
- **Requirements:** TL-9; D-110
- **From idea:** the user, 2026-12-29
- **Depends on:** B-062
- **Description:** The user chooses which model checks a goal: the same one, or one of another provider profile.
- **Acceptance criteria:** The same model stays the default, so one model server is enough; another profile can be chosen; its budget and guard apply to the check; a failing reviewer leaves the goal unverified.
- **Notes:** 2026-12-29: written down, not started.

### B-064 Todo list in the app

- **Type:** feat
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** TL-8; D-110
- **From idea:** the user, 2026-12-29
- **Depends on:** PB-016
- **Description:** The app shows the saved todo list of a chat while the agent works, and the user can change it.
- **Acceptance criteria:** The list shows after a restart; it follows each change by the agent; what the user changes is in the next request.
- **Notes:** 2026-12-29: written down, not started.

### B-070 Goal check sees all work

- **Type:** fix
- **Priority:** P0
- **Estimate:** 5
- **Requirements:** TL-9; D-112
- **From idea:** the user, 2026-12-29 (proposals from another model, sorted in a plan that the user approved)
- **Depends on:** B-062
- **Description:** Every change since the run began reaches the goal check, whoever made it, and outdated command output does not.
- **Acceptance criteria:** Edits by tool and by command, committed or not, new and deleted files are shown as changes; a passing result before a later change is not shown; the user's Git index and config and the hidden suites are untouched.
- **Notes:** 2026-12-29: built.

### B-071 Goal check that cannot tell

- **Type:** fix
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** TL-9; D-113
- **From idea:** the user, 2026-12-29 (proposals from another model, sorted in a plan that the user approved)
- **Depends on:** B-062
- **Description:** The goal check can say that it cannot tell, and missing evidence never counts as met.
- **Acceptance criteria:** No change at all, a file cut to size and two unusable replies cannot end as met; the agent is sent to show what is open, within 5 refusals.
- **Notes:** 2026-12-29: built.

### B-072 Time kept for a last check

- **Type:** feat
- **Priority:** P0
- **Estimate:** 2
- **Requirements:** TL-9; PM-7; D-115
- **From idea:** the user, 2026-12-29 (proposals from another model, sorted in a plan that the user approved)
- **Depends on:** B-062
- **Description:** A run that never tries to finish is checked while there is time for repairs.
- **Acceptance criteria:** No run with a goal ends as not checked because its time ran out; the share is a plan field.
- **Notes:** 2026-12-29: built.

### B-073 Check results that outlast compaction

- **Type:** fix
- **Priority:** P0
- **Estimate:** 3
- **Requirements:** CX-4c; CX-7; D-114
- **From idea:** the user, 2026-12-29 (proposals from another model, sorted in a plan that the user approved)
- **Depends on:** B-062
- **Description:** Open findings, changed files and open failures stay in view, or their number does.
- **Acceptance criteria:** Findings stand in every request after compaction; a summary trimmed to its cap says what it left out.
- **Notes:** 2026-12-29: built.

### B-074 Run endings and costs

- **Type:** feat
- **Priority:** P0
- **Estimate:** 2
- **Requirements:** §6.10; D-116
- **From idea:** the user, 2026-12-29 (proposals from another model, sorted in a plan that the user approved)
- **Depends on:** B-062
- **Description:** Reports tell verified work from unverified, unmet and cut-off runs, and what checks and summaries cost.
- **Acceptance criteria:** `metrics.csv` tells the endings apart; old records load.
- **Notes:** 2026-12-29: built.

### B-075 Reasoning effort of the goal check

- **Type:** feat
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** TL-9; PR-12
- **From idea:** the user, 2026-12-29 (proposals from another model, sorted in a plan that the user approved)
- **Depends on:** B-062
- **Description:** The goal check can think harder or less than the agent does.
- **Acceptance criteria:** A setting apart from the agent's effort; without it both are the same. Needed for the test of low effort for the work and high effort for the check, after the folding check's first run.
- **Notes:** 2026-12-29: written down, not started.

### B-076 Goal reviewer, second version

- **Type:** fix
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** TL-9; K-069
- **From idea:** the reviewer's test of 2026-12-30, which it failed
- **Depends on:** B-062
- **Description:** The goal reviewer recognises finished work, gives the same answer to the same material, and does not invent faults.
- **Acceptance criteria:** Fixed with the plan, before the first answer, and tried on results whose faults are known from the written rules, not only from the hidden suites.
- **Notes:** 2026-12-30: written down, not started; nothing in the loop changes before the folding check is over. What the test showed: 0 of 8 faulty results accepted, 5 of 8 "correct" ones refused, but the five apps among those broke written rules that the suites do not test; 6 of 16 cases got different verdicts from the same material; 9 of 10 "met" answers were ended by the thinking limit; at least 12 of 48 answers held an invented fault; one refusal came from seeing only the changed lines.
  To try, one at a time: let a finding count only when a command shows the fault; show more of the code around a change; more room for thinking; let unused room pass between the parts of the material.
