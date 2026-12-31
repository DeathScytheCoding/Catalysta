# Catalysta Kanban

This board shows where every backlog item stands. It is the only place an item's status is recorded.
Item details (description, acceptance criteria, priority, estimate) live in [BACKLOG.md](BACKLOG.md).

Move an item by cutting its row from one table and pasting it into another, then update its Detail column.
Every backlog item is on this board exactly once. Keep "Nothing here" rows only when a table is empty.

## Proposed

Written by the agent, waiting for the user's approval.

| ID | Backlog item | Detail |
| --- | --- | --- |
| B-063 | Reviewer model setting | the user, 2026-12-29: "eventually we can have a setting" |
| B-064 | Todo list in the app | comes with the agent (PB-016) |
| B-075 | Reasoning effort of the goal check | before the test of low effort for the work and high effort for the check |
| B-076 | Goal reviewer, second version | after the folding check |

## Ready

Approved and waiting for a sprint, in priority order.

| ID | Backlog item | Detail |
| --- | --- | --- |
| PB-074 | Mechanical execution-state extractor | P0; 5 points; old target: After EXP-1 |
| PB-075 | Transparent and hybrid compaction policies | P0; 8 points; old target: After EXP-1 |
| PB-076 | EXP-2 continuation and Compact-Bench | P0; 5 points; old target: After EXP-1 |
| PB-083 | CompAct-Bench secondary suite | P0; 5 points; old target: After EXP-1; PB-076 pilot |
| PB-062 | Refactor baseline measurements | P1; 3 points; old target: S8 (the refactor sprint, D-052) |
| PB-063 | Redundant code reduction | P1; 8 points; old target: S8 (the refactor sprint, D-052) |
| PB-064 | Hot path efficiency | P1; 8 points; old target: S8 (the refactor sprint, D-052) |
| PB-016 | Permission policy engine | P0; 13 points; old target: S9; split before a sprint takes it |
| PB-065 | Message timestamps | P2; 2 points; old target: TBD |
| PB-066 | Loading messages | P2; 2 points; old target: TBD |
| PB-017 | Manual-mode editor workspace | P0; 13 points; old target: S10; split before a sprint takes it |
| PB-018 | Integrated terminal | P1; 8 points; old target: S10 |
| PB-052 | Context inspector | P1; 3 points; old target: S10 |
| PB-019 | Document service and checkpoints | P0; 13 points; old target: S11; split before a sprint takes it |
| PB-047 | Git service | P0; 8 points; old target: S11 |
| PB-048 | Git panel | P1; 5 points; old target: S11 |
| PB-025 | Changed-files panel | P1; 8 points; old target: S12 |
| PB-023 | Mode manifests and prompts | P1; 5 points; old target: S12 |
| PB-067 | Completion protocol | P1; 5 points; old target: Unscheduled |
| PB-068 | Prompt sizes and overrides | P1; 3 points; old target: Unscheduled |
| PB-069 | System Prompts settings page | P2; 5 points; old target: Unscheduled |
| PB-070 | Prompt experiment | P2; TBD points; after the EXP-1 re-run, the tools it supports, and the updated Medium and Large prompts (D-096) |
| PB-077 | Safe tool-call recovery | P1; 5 points; old target: After EXP-1 |
| PB-078 | Evidence-gated completion experiment | P1; 5 points; old target: After EXP-1 |
| PB-079 | Context and recovery profiles | P1; 3 points; old target: After EXP-1 |
| PB-080 | Cross-model configuration matrix | P1; 5 points; old target: After EXP-1 |
| PB-084 | BFCL tool-calling suite | P1; 5 points; old target: After EXP-1; PB-077 |
| PB-029 | Crash recovery and replay | P0; 13 points; old target: S12; split before a sprint takes it |
| PB-030 | Synthetic sessions and retention harness | P0; 13 points; old target: S13; split before a sprint takes it |
| PB-031 | Security injection corpus | P0; 8 points; old target: S13 |
| PB-032 | Reference-model validation matrix | P1; 8 points; old target: S13 |
| PB-033 | Release hardening | P0; 13 points; old target: S14; split before a sprint takes it |
| PB-086 | Benchmark reports | P1; 3 points; old target: Before first scored public release report |
| PB-056 | Server-specific thinking detection | P2; 3 points; old target: Unscheduled |

## Sprint planned

In the current sprint plan, not started yet.

| ID | Backlog item | Sprint |
| --- | --- | --- |
| B-024 | Re-run subject freeze | Sprint 10 |
| B-025 | Re-run scored runs | Sprint 10 |
| B-026 | Re-run results and gate decision | Sprint 10 |

## In progress

Being worked on its task branch.

| ID | Backlog item | Detail |
| --- | --- | --- |
| B-050 | Command output that never ends | Done on Linux and Windows; leftovers of a command that ends normally stay open (K-067) |
| B-034 | Fresh subjects for the new pilot | Written and checked on Linux and Windows; published when the final commit is fixed (D-098) |
| B-035 | Reasoning lost during a run | Harness fix (D-098); proof runs and the prompt size test passed; next, the harness check on fresh subjects |
| B-036 | Note for repeated calls | Harness fix (D-098); tests pass; no run has needed it since the fix of B-035 |
| B-037 | Edits refused after own changes | Harness fix (D-098); tests pass on Linux; next, the harness check on fresh subjects |
| B-039 | Repeated thoughts | Harness fix (D-098); tests pass; waits for the next runs on the user's PC |
| B-060 | Todo list | built 2026-12-29 at the user's request; tests pass; waits for the next runs on the user's PC (K-069) |
| B-061 | Submitting finished work | built 2026-12-29 at the user's request; tests pass; waits for the next runs on the user's PC (K-069); the review in the app stays in PB-067 |
| B-062 | Goal check | built 2026-12-29 at the user's request; tests pass; waits for the next runs on the user's PC (K-069); `/goal` in the app comes with the agent (PB-016) |
| B-070 | Goal check sees all work | built 2026-12-29 after the user approved the plan; tests pass; waits for the next runs on the user's PC (K-069) |
| B-071 | Goal check that cannot tell | built 2026-12-29 after the user approved the plan; tests pass; waits for the next runs on the user's PC (K-069) |
| B-072 | Time kept for a last check | built 2026-12-29 after the user approved the plan; tests pass; waits for the next runs on the user's PC (K-069) |
| B-073 | Check results that outlast compaction | built 2026-12-29 after the user approved the plan; tests pass; waits for the next runs on the user's PC (K-069) |
| B-074 | Run endings and costs | built 2026-12-29 after the user approved the plan; tests pass; waits for the next runs on the user's PC (K-069) |
| B-023 | Re-run build check and pilot | Harness check: tasks pass, apps don't. Folding check at 64k, run 1: folding wins by the rule. Next: run 2 with the apps |

## Blocked / needs decision

Cannot continue until the user answers or something outside the project changes.

| ID | Backlog item | Blocker or decision |
| --- | --- | --- |
| — | Nothing here | |

## Verify

Squash merged into the sprint branch. Waiting for the sprint review, or for a check only the user can do
(real hardware, a packaged build, how something looks or feels).

| ID | Backlog item | Verification needed |
| --- | --- | --- |
| B-001 | Dev standards setup | Left for the PO: delete the ignored leftovers on your machine (`Projects/`, `envcheck/`, `tmp/rustup.txt`) and run `git config core.hooksPath .githooks` there |
| B-005 | README layout | Look at the rendered README on the sprint branch on GitHub, the architecture diagram included |
| B-002 | Project documents | Confirm the renumbering of the 2026-12-21 decision from D-071 to D-074 |
| B-012 | Early-requirement regression review | Read results §4.5 |
| B-013 | Experiment threshold check | Read the re-run's design |
| B-020 | Re-run launchers and checks | Dry run of the scored night's launcher, once the final plan exists (B-024) |
| B-021 | Re-run repository tasks | Read the six prompts; the sprint review |
| B-022 | Re-run apps | Read the three prompts and their notes; the sprint review |
| B-027 | Fold summaries slightly too long | The second Arm C check before the freeze |
| B-028 | Unreachable items behind summaries | Use of recall in the second Arm C check |
| B-010 | Fold summary length rejections | First-reply validity was 6 of 8 in the smoke runs; judged together with the build check (B-023) |
| B-030 | Shared system prompt | Sprint 11; start a new chat in the app and see that it answers as before |
| B-029 | Summary replay check | Sprint 11; Read the report and its two tables |
| B-031 | Summaries that miss the task | Sprint 11; The compactions of the folding check: does the model go on with the next steps? |
| B-033 | Summary heading and recall wording | Sprint 11; Use of recall in the folding check |

## Done

Passed verification. Newest first.

| ID | Backlog item | Sprint / evidence |
| --- | --- | --- |
| B-014 | Retention needles in files | Sprint 09; the Windows CI job passed on pull request 15 |
| B-003 | Formatter and linter setup | Sprint 08; the Windows CI job passed on pull request 13 |
| B-007 | Version tag names | Sprint 08 |
| B-006 | Changelog | Sprint 08 |
| B-004 | Code formatting | Sprint 08 |
| PB-021 | Implement branch lifecycle, harness segmentation, validated structured summaries, folding, and reversible recall | Sprint 07 |
| PB-071 | EXP-1 Arm C in the harness | Sprint 07 |
| PB-072 | EXP-1 retention probes (M7) | Sprint 07 |
| PB-044 | Run EXP-1 on the reference models, analyze against `AC-EX-*`, write `docs/experiments/exp-1-results.md`, and log the gate decision | Sprint 07 |
| PB-053 | Chat tool-call display and safe rendering | Sprint 07 |
| PB-020 | Implement context ingestion caps, deduplication, stale/reasoning/retry truncation, and explicit release | Sprint 06 |
| PB-058 | `context_release` and `context_recall` tools (arms B and C, and the product), recall hold period and hysteresis (`CX-5c`), M8 thrash counters | Sprint 06 |
| PB-022 | Implement pressure ladder, budgeting and context assembly, and last-resort compaction with rollback | Sprint 06 |
| PB-054 | EXP-1 pilot: Arm R runs to keep only W1 tasks the model can solve, check W2 apps exceed 3× W, measure wall-clock cost per run, and freeze the subjects and run count | Sprint 06 |
| PB-059 | EXP-1 Arms A, B, and D in the harness | Sprint 06 |
| PB-060 | `CX-9` per-message cap | Sprint 06 |
| PB-061 | Frontend design foundation | Sprint 06 |
| PB-015 | Implement tool registry, built-in workspace tools (read/search/edit/run), structured results, output caps, and tool execution lifecycle | Sprint 05 |
| PB-057 | Write tools `edit_file` (exact single-match replace with a version check), `write_file`, `delete_file`, and `run_command` (child process, timeout, cancellation, Job Object tree kill, configurable shell, capped output) | Sprint 05 |
| PB-024 | Implement the direct-mode agent tool loop, headless (the EXP-1 runner depends on it), with per-run autonomy limits | Sprint 05 |
| PB-043 | Build the EXP-1 headless harness | Sprint 05 |
| PB-055 | Author the EXP-1 subjects | Sprint 05 |
| PB-011 | Implement immutable context ledger and computed working-context view | Sprint 04 |
| PB-012 | Implement token estimation, output/reasoning reservation, calibration model, and request preflight guard (single invariant `estimate ≤ InputBudget`) | Sprint 04 |
| PB-042 | Integrate the OS credential store (`keyring`) for provider API keys | Sprint 04 |
| PB-010 | Implement streaming OpenAI-compatible chat transport, cancellation, error mapping, and retries | Sprint 03 |
| PB-013 | Implement serialized request queue and priority policy for foreground / summarization / folding requests | Sprint 03 |
| PB-014 | Build basic chat UI with streaming output, context meter, cancellation, and persisted conversation resume | Sprint 03 |
| PB-006 | Add persisted application settings framework and initial settings model | Sprint 02 |
| PB-007 | Implement provider abstraction and OpenAI-compatible endpoint connectivity / ping | Sprint 02 |
| PB-008 | Build deterministic OpenAI-compatible mock endpoint for provider and context tests | Sprint 02 |
| PB-009 | Implement normalized internal message, response, usage, and tool-call data model | Sprint 02 |
| PB-001 | Establish repository/workspace structure and a buildable Windows-first Tauri + React/TypeScript + Rust application shell | Sprint 01 |
| PB-002 | Define the UI-agnostic Rust core command/event contract and Tauri IPC adapter boundary | Sprint 01 |
| PB-003 | Implement append-only, sequence-numbered, persisted event log from the first milestone | Sprint 01 |
| PB-004 | Add SQLite persistence foundation, WAL configuration, migrations, and persistence trait | Sprint 01 |
| PB-005 | Add structured logging, diagnostics foundation, and secret-redaction conventions | Sprint 01 |
| B-016 | Decisions lost from reasoning | Sprint 09; the live smoke runs of 2026-12-24 |
| B-015 | Remediation smoke runs | Sprint 09; the live smoke runs of 2026-12-24 |
| B-011 | Large-file write guidance | Sprint 09; the live smoke runs of 2026-12-24 |
| B-009 | Repeated compaction under pressure | Sprint 09; the live smoke runs of 2026-12-24 |
| B-008 | Plan loss during compaction | Sprint 09; the live smoke runs of 2026-12-24 |

## Deferred

Kept for later, deliberately not planned (for example **[LATER]** spec items). Moving one back to Ready needs the user.

| ID | Backlog item | Why deferred |
| --- | --- | --- |
| PB-073 | Model-declared branches | gated by the EXP-1 re-run (D-071) |
| PB-035 | Project memory store | gated by the EXP-1 re-run (D-071) |
| B-038 | Check against the request | built, off by default; its trial on 2026-12-28 failed (D-102) |
| PB-045 | Memory tools and context digest | gated by the EXP-1 re-run (D-071) |
| PB-046 | Project Memory panel | gated by the EXP-1 re-run (D-071) |
| PB-085 | LongMemEval-V2 memory suite | gated by the EXP-1 re-run (D-071) |
| PB-026 | Orchestrator delegation | Post-MVP |
| PB-027 | Stuck detection and escalation | Post-MVP |
| PB-028 | Three-pane orchestrator layout | Post-MVP |
| PB-037 | Structured task data model | Post-MVP |
| PB-038 | Persistent Manager state | Post-MVP |
| PB-039 | Dependency-aware task scheduling | Post-MVP |
| PB-040 | Worker profiles and isolated execution | Post-MVP |
| PB-041 | Task approval and rollover | Post-MVP |
| PB-049 | Persistent knowledge base | Post-MVP |
| PB-081 | Hierarchical memory consolidation | Post-MVP |
| PB-082 | EXP-6 worker isolation comparison | Post-MVP |
| PB-050 | Multi-agent orchestration | Post-MVP |
| PB-051 | Scrum record store | v2 |
| PB-090 | Project progress bars | v2; after PB-051 |
| PB-089 | Markdown project memory | Before project memory; gated by EXP-1 |
| PB-087 | Coordinator projects | Post-MVP |
| PB-088 | Parallel threads | Post-MVP; after PB-087 |
| PB-034 | PWA companion | Post-MVP |
| PB-036 | Later provider and agent extensions | Post-MVP |

## Dropped

Will not be done. Kept so the ID is never reused.

| ID | Backlog item | Reason |
| --- | --- | --- |
| B-032 | Outdated entries in summaries | Missed its criterion in the replay of 2026-12-27; PB-074 and PB-075 take up the problem |
