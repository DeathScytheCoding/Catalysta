# Move from the Markdown backlog to Jira

A one-time record of the move, not a live list. Jira (project CAT) is the only place for planning: see [WORKFLOW.md](WORKFLOW.md) and [CONFIG.yml](CONFIG.yml).
The user approved the move on 2026-12-30 (D-123).

## Sources

| Source | Commit | What it gave |
| --- | --- | --- |
| `docs/scrum/` on `sprint/10-exp-1-rerun` | `6ce1fc5` | 139 backlog items with their board status, 3 ideas |
| `docs/scrum/` on `main` | `fad4713` | 4 items of Sprint 12 (B-080 to B-083), 1 idea |
| `docs/KNOWN_ISSUES.md` on `sprint/10-exp-1-rerun` | `6ce1fc5` | 8 open problems that no backlog item covered |

The removed files `BACKLOG.md`, `KANBAN.md`, `IDEAS.md` and `SPRINT_TEMPLATE.md` can be read at those commits. The finished sprints' files are in [docs/archive/scrum/](../archive/scrum/).
After the import, only B-023 changed in the sources (folding check, run 1, commit `bda0f2c`); CAT-26 has the result.

## How things were mapped

- Every issue has the label `migrated-<old ID>`, and the old ID starts its title. Its description names the source commit.
- `feat` became Story, `fix` became Bug, everything else Task. P0 to P3 became Highest, High, Medium and Low.
- "Depends on" entries became 36 "Blocks" links. Versions 0.1.0 to 0.8.0 are released, 0.9.0 is not.
- Open items of Sprints 10 and 11 are in one Jira sprint. Earlier sprints were not recreated in Jira.
- The eight known issues were shortened; their full entries stay in [KNOWN_ISSUES.md](../KNOWN_ISSUES.md).

## Check

On 2026-12-30 a script compared all 143 backlog items with the sources: title, text, status, type, priority, points, epic, label and dependency links. It found no difference and no duplicate.

| Status | Issues |
| --- | --- |
| Done | 43 |
| Ready | 39, 5 of them epics |
| Deferred | 28, 3 of them epics |
| In Progress | 19, 4 of them epics |
| Verify | 18 |
| Proposed | 16 |
| Sprint Planned | 3 |
| Dropped | 1 |
| **Total** | **167**: 143 items, 4 ideas, 8 known issues, 12 epics |

## Epics

All twelve are new. They hold 87 of the 99 unfinished items.

| Epic | Title | Items |
| --- | --- | --- |
| [CAT-1](https://deathscythecoding.atlassian.net/browse/CAT-1) | An agent that finishes its work | B-035, B-036, B-037, B-038, B-039, B-050, B-060, B-061, B-062, B-063, B-070, B-071, B-072, B-073, B-074, B-075, B-076, PB-067, PB-077, PB-078 |
| [CAT-3](https://deathscythecoding.atlassian.net/browse/CAT-3) | EXP-1 re-run and gate decision | B-012, B-013, B-020, B-021, B-022, B-023, B-024, B-025, B-026, B-034 |
| [CAT-4](https://deathscythecoding.atlassian.net/browse/CAT-4) | Long sessions in small context windows | B-010, B-027, B-028, B-029, B-031, B-033, PB-052, PB-073, PB-074, PB-075 |
| [CAT-5](https://deathscythecoding.atlassian.net/browse/CAT-5) | System prompts by size and mode | B-030, PB-023, PB-068, PB-069, PB-070 |
| [CAT-6](https://deathscythecoding.atlassian.net/browse/CAT-6) | Benchmarks and model profiles | PB-032, PB-076, PB-079, PB-080, PB-083, PB-084, PB-086 |
| [CAT-7](https://deathscythecoding.atlassian.net/browse/CAT-7) | Safe agent in the app | PB-016, PB-031, B-064 |
| [CAT-8](https://deathscythecoding.atlassian.net/browse/CAT-8) | Coding workspace | PB-017, PB-018, PB-019, PB-025, PB-047, PB-048 |
| [CAT-9](https://deathscythecoding.atlassian.net/browse/CAT-9) | Reliable first release | PB-029, PB-030, PB-033 |
| [CAT-10](https://deathscythecoding.atlassian.net/browse/CAT-10) | Project memory | PB-035, PB-045, PB-046, PB-081, PB-085, PB-089 |
| [CAT-11](https://deathscythecoding.atlassian.net/browse/CAT-11) | Orchestration and subagents | PB-026, PB-027, PB-028, PB-037, PB-038, PB-039, PB-040, PB-041, PB-050, PB-082, PB-087, PB-088 |
| [CAT-12](https://deathscythecoding.atlassian.net/browse/CAT-12) | Scrum views in the app | PB-051, PB-090 |
| [CAT-13](https://deathscythecoding.atlassian.net/browse/CAT-13) | Simpler and faster code | PB-062, PB-063, PB-064 |

Without an epic: B-001, B-002, B-005, B-080, B-081, B-083, PB-034, PB-036, PB-049, PB-056, PB-065, PB-066, the ideas, the known issues and everything finished.

## Old IDs and Jira keys

| Old ID | Jira | Title |
| --- | --- | --- |
| B-001 | [CAT-28](https://deathscythecoding.atlassian.net/browse/CAT-28) | Dev standards setup |
| B-002 | [CAT-30](https://deathscythecoding.atlassian.net/browse/CAT-30) | Project documents |
| B-003 | [CAT-125](https://deathscythecoding.atlassian.net/browse/CAT-125) | Formatter and linter setup |
| B-004 | [CAT-128](https://deathscythecoding.atlassian.net/browse/CAT-128) | Code formatting |
| B-005 | [CAT-29](https://deathscythecoding.atlassian.net/browse/CAT-29) | README layout |
| B-006 | [CAT-127](https://deathscythecoding.atlassian.net/browse/CAT-127) | Changelog |
| B-007 | [CAT-126](https://deathscythecoding.atlassian.net/browse/CAT-126) | Version tag names |
| B-008 | [CAT-165](https://deathscythecoding.atlassian.net/browse/CAT-165) | Plan loss during compaction |
| B-009 | [CAT-164](https://deathscythecoding.atlassian.net/browse/CAT-164) | Repeated compaction under pressure |
| B-010 | [CAT-38](https://deathscythecoding.atlassian.net/browse/CAT-38) | Fold summary length rejections |
| B-011 | [CAT-163](https://deathscythecoding.atlassian.net/browse/CAT-163) | Large-file write guidance |
| B-012 | [CAT-31](https://deathscythecoding.atlassian.net/browse/CAT-31) | Early-requirement regression review |
| B-013 | [CAT-32](https://deathscythecoding.atlassian.net/browse/CAT-32) | Experiment threshold check |
| B-014 | [CAT-124](https://deathscythecoding.atlassian.net/browse/CAT-124) | Retention needles in files |
| B-015 | [CAT-162](https://deathscythecoding.atlassian.net/browse/CAT-162) | Remediation smoke runs |
| B-016 | [CAT-161](https://deathscythecoding.atlassian.net/browse/CAT-161) | Decisions lost from reasoning |
| B-020 | [CAT-33](https://deathscythecoding.atlassian.net/browse/CAT-33) | Re-run launchers and checks |
| B-021 | [CAT-34](https://deathscythecoding.atlassian.net/browse/CAT-34) | Re-run repository tasks |
| B-022 | [CAT-35](https://deathscythecoding.atlassian.net/browse/CAT-35) | Re-run apps |
| B-023 | [CAT-26](https://deathscythecoding.atlassian.net/browse/CAT-26) | Re-run build check and pilot |
| B-024 | [CAT-46](https://deathscythecoding.atlassian.net/browse/CAT-46) | Re-run subject freeze |
| B-025 | [CAT-47](https://deathscythecoding.atlassian.net/browse/CAT-47) | Re-run scored runs |
| B-026 | [CAT-48](https://deathscythecoding.atlassian.net/browse/CAT-48) | Re-run results and gate decision |
| B-027 | [CAT-36](https://deathscythecoding.atlassian.net/browse/CAT-36) | Fold summaries slightly too long |
| B-028 | [CAT-37](https://deathscythecoding.atlassian.net/browse/CAT-37) | Unreachable items behind summaries |
| B-029 | [CAT-40](https://deathscythecoding.atlassian.net/browse/CAT-40) | Summary replay check |
| B-030 | [CAT-39](https://deathscythecoding.atlassian.net/browse/CAT-39) | Shared system prompt |
| B-031 | [CAT-41](https://deathscythecoding.atlassian.net/browse/CAT-41) | Summaries that miss the task |
| B-032 | [CAT-167](https://deathscythecoding.atlassian.net/browse/CAT-167) | Outdated entries in summaries |
| B-033 | [CAT-42](https://deathscythecoding.atlassian.net/browse/CAT-42) | Summary heading and recall wording |
| B-034 | [CAT-27](https://deathscythecoding.atlassian.net/browse/CAT-27) | Fresh subjects for the new pilot |
| B-035 | [CAT-14](https://deathscythecoding.atlassian.net/browse/CAT-14) | Reasoning lost during a run |
| B-036 | [CAT-15](https://deathscythecoding.atlassian.net/browse/CAT-15) | Note for repeated calls |
| B-037 | [CAT-16](https://deathscythecoding.atlassian.net/browse/CAT-16) | Edits refused after own changes |
| B-038 | [CAT-101](https://deathscythecoding.atlassian.net/browse/CAT-101) | Check against the request |
| B-039 | [CAT-17](https://deathscythecoding.atlassian.net/browse/CAT-17) | Repeated thoughts |
| B-050 | [CAT-18](https://deathscythecoding.atlassian.net/browse/CAT-18) | Command output that never ends |
| B-060 | [CAT-19](https://deathscythecoding.atlassian.net/browse/CAT-19) | Todo list |
| B-061 | [CAT-20](https://deathscythecoding.atlassian.net/browse/CAT-20) | Submitting finished work |
| B-062 | [CAT-2](https://deathscythecoding.atlassian.net/browse/CAT-2) | Goal check |
| B-063 | [CAT-83](https://deathscythecoding.atlassian.net/browse/CAT-83) | Reviewer model setting |
| B-064 | [CAT-84](https://deathscythecoding.atlassian.net/browse/CAT-84) | Todo list in the app |
| B-070 | [CAT-21](https://deathscythecoding.atlassian.net/browse/CAT-21) | Goal check sees all work |
| B-071 | [CAT-22](https://deathscythecoding.atlassian.net/browse/CAT-22) | Goal check that cannot tell |
| B-072 | [CAT-23](https://deathscythecoding.atlassian.net/browse/CAT-23) | Time kept for a last check |
| B-073 | [CAT-24](https://deathscythecoding.atlassian.net/browse/CAT-24) | Check results that outlast compaction |
| B-074 | [CAT-25](https://deathscythecoding.atlassian.net/browse/CAT-25) | Run endings and costs |
| B-075 | [CAT-85](https://deathscythecoding.atlassian.net/browse/CAT-85) | Reasoning effort of the goal check |
| B-076 | [CAT-86](https://deathscythecoding.atlassian.net/browse/CAT-86) | Goal reviewer, second version |
| B-080 | [CAT-43](https://deathscythecoding.atlassian.net/browse/CAT-43) | Dev standards v1.5.0 |
| B-081 | [CAT-44](https://deathscythecoding.atlassian.net/browse/CAT-44) | Local check script |
| B-082 | [CAT-166](https://deathscythecoding.atlassian.net/browse/CAT-166) | Efficient CI |
| B-083 | [CAT-45](https://deathscythecoding.atlassian.net/browse/CAT-45) | Merged branch cleanup |
| PB-001 | [CAT-156](https://deathscythecoding.atlassian.net/browse/CAT-156) | Establish repository/workspace structure and a buildable Windows-first Tauri + React/TypeScript + Rust application shell |
| PB-002 | [CAT-157](https://deathscythecoding.atlassian.net/browse/CAT-157) | Define the UI-agnostic Rust core command/event contract and Tauri IPC adapter boundary |
| PB-003 | [CAT-158](https://deathscythecoding.atlassian.net/browse/CAT-158) | Implement append-only, sequence-numbered, persisted event log from the first milestone |
| PB-004 | [CAT-159](https://deathscythecoding.atlassian.net/browse/CAT-159) | Add SQLite persistence foundation, WAL configuration, migrations, and persistence trait |
| PB-005 | [CAT-160](https://deathscythecoding.atlassian.net/browse/CAT-160) | Add structured logging, diagnostics foundation, and secret-redaction conventions |
| PB-006 | [CAT-152](https://deathscythecoding.atlassian.net/browse/CAT-152) | Add persisted application settings framework and initial settings model |
| PB-007 | [CAT-153](https://deathscythecoding.atlassian.net/browse/CAT-153) | Implement provider abstraction and OpenAI-compatible endpoint connectivity / ping |
| PB-008 | [CAT-154](https://deathscythecoding.atlassian.net/browse/CAT-154) | Build deterministic OpenAI-compatible mock endpoint for provider and context tests |
| PB-009 | [CAT-155](https://deathscythecoding.atlassian.net/browse/CAT-155) | Implement normalized internal message, response, usage, and tool-call data model |
| PB-010 | [CAT-149](https://deathscythecoding.atlassian.net/browse/CAT-149) | Implement streaming OpenAI-compatible chat transport, cancellation, error mapping, and retries |
| PB-011 | [CAT-146](https://deathscythecoding.atlassian.net/browse/CAT-146) | Implement immutable context ledger and computed working-context view |
| PB-012 | [CAT-147](https://deathscythecoding.atlassian.net/browse/CAT-147) | Implement token estimation, output/reasoning reservation, calibration model, and request preflight guard (single invariant `estimate ≤ InputBudget`) |
| PB-013 | [CAT-150](https://deathscythecoding.atlassian.net/browse/CAT-150) | Implement serialized request queue and priority policy for foreground / summarization / folding requests |
| PB-014 | [CAT-151](https://deathscythecoding.atlassian.net/browse/CAT-151) | Build basic chat UI with streaming output, context meter, cancellation, and persisted conversation resume |
| PB-015 | [CAT-141](https://deathscythecoding.atlassian.net/browse/CAT-141) | Implement tool registry, built-in workspace tools (read/search/edit/run), structured results, output caps, and tool execution lifecycle |
| PB-016 | [CAT-56](https://deathscythecoding.atlassian.net/browse/CAT-56) | Permission policy engine |
| PB-017 | [CAT-59](https://deathscythecoding.atlassian.net/browse/CAT-59) | Manual-mode editor workspace |
| PB-018 | [CAT-60](https://deathscythecoding.atlassian.net/browse/CAT-60) | Integrated terminal |
| PB-019 | [CAT-62](https://deathscythecoding.atlassian.net/browse/CAT-62) | Document service and checkpoints |
| PB-020 | [CAT-134](https://deathscythecoding.atlassian.net/browse/CAT-134) | Implement context ingestion caps, deduplication, stale/reasoning/retry truncation, and explicit release |
| PB-021 | [CAT-129](https://deathscythecoding.atlassian.net/browse/CAT-129) | Implement branch lifecycle, harness segmentation, validated structured summaries, folding, and reversible recall |
| PB-022 | [CAT-136](https://deathscythecoding.atlassian.net/browse/CAT-136) | Implement pressure ladder, budgeting and context assembly, and last-resort compaction with rollback |
| PB-023 | [CAT-66](https://deathscythecoding.atlassian.net/browse/CAT-66) | Mode manifests and prompts |
| PB-024 | [CAT-143](https://deathscythecoding.atlassian.net/browse/CAT-143) | Implement the direct-mode agent tool loop, headless (the EXP-1 runner depends on it), with per-run autonomy limits |
| PB-025 | [CAT-65](https://deathscythecoding.atlassian.net/browse/CAT-65) | Changed-files panel |
| PB-026 | [CAT-105](https://deathscythecoding.atlassian.net/browse/CAT-105) | Orchestrator delegation |
| PB-027 | [CAT-106](https://deathscythecoding.atlassian.net/browse/CAT-106) | Stuck detection and escalation |
| PB-028 | [CAT-107](https://deathscythecoding.atlassian.net/browse/CAT-107) | Three-pane orchestrator layout |
| PB-029 | [CAT-76](https://deathscythecoding.atlassian.net/browse/CAT-76) | Crash recovery and replay |
| PB-030 | [CAT-77](https://deathscythecoding.atlassian.net/browse/CAT-77) | Synthetic sessions and retention harness |
| PB-031 | [CAT-78](https://deathscythecoding.atlassian.net/browse/CAT-78) | Security injection corpus |
| PB-032 | [CAT-79](https://deathscythecoding.atlassian.net/browse/CAT-79) | Reference-model validation matrix |
| PB-033 | [CAT-80](https://deathscythecoding.atlassian.net/browse/CAT-80) | Release hardening |
| PB-034 | [CAT-122](https://deathscythecoding.atlassian.net/browse/CAT-122) | PWA companion |
| PB-035 | [CAT-100](https://deathscythecoding.atlassian.net/browse/CAT-100) | Project memory store |
| PB-036 | [CAT-123](https://deathscythecoding.atlassian.net/browse/CAT-123) | Later provider and agent extensions |
| PB-037 | [CAT-108](https://deathscythecoding.atlassian.net/browse/CAT-108) | Structured task data model |
| PB-038 | [CAT-109](https://deathscythecoding.atlassian.net/browse/CAT-109) | Persistent Manager state |
| PB-039 | [CAT-110](https://deathscythecoding.atlassian.net/browse/CAT-110) | Dependency-aware task scheduling |
| PB-040 | [CAT-111](https://deathscythecoding.atlassian.net/browse/CAT-111) | Worker profiles and isolated execution |
| PB-041 | [CAT-112](https://deathscythecoding.atlassian.net/browse/CAT-112) | Task approval and rollover |
| PB-042 | [CAT-148](https://deathscythecoding.atlassian.net/browse/CAT-148) | Integrate the OS credential store (`keyring`) for provider API keys |
| PB-043 | [CAT-144](https://deathscythecoding.atlassian.net/browse/CAT-144) | Build the EXP-1 headless harness |
| PB-044 | [CAT-132](https://deathscythecoding.atlassian.net/browse/CAT-132) | Run EXP-1 on the reference models, analyze against `AC-EX-*`, write `docs/experiments/exp-1-results.md`, and log the gate decision |
| PB-045 | [CAT-102](https://deathscythecoding.atlassian.net/browse/CAT-102) | Memory tools and context digest |
| PB-046 | [CAT-103](https://deathscythecoding.atlassian.net/browse/CAT-103) | Project Memory panel |
| PB-047 | [CAT-63](https://deathscythecoding.atlassian.net/browse/CAT-63) | Git service |
| PB-048 | [CAT-64](https://deathscythecoding.atlassian.net/browse/CAT-64) | Git panel |
| PB-049 | [CAT-113](https://deathscythecoding.atlassian.net/browse/CAT-113) | Persistent knowledge base |
| PB-050 | [CAT-116](https://deathscythecoding.atlassian.net/browse/CAT-116) | Multi-agent orchestration |
| PB-051 | [CAT-117](https://deathscythecoding.atlassian.net/browse/CAT-117) | Scrum record store |
| PB-052 | [CAT-61](https://deathscythecoding.atlassian.net/browse/CAT-61) | Context inspector |
| PB-053 | [CAT-133](https://deathscythecoding.atlassian.net/browse/CAT-133) | Chat tool-call display and safe rendering |
| PB-054 | [CAT-137](https://deathscythecoding.atlassian.net/browse/CAT-137) | EXP-1 pilot: Arm R runs to keep only W1 tasks the model can solve, check W2 apps exceed 3× W, measure wall-clock cost per run, and freeze the subjects and run count |
| PB-055 | [CAT-145](https://deathscythecoding.atlassian.net/browse/CAT-145) | Author the EXP-1 subjects |
| PB-056 | [CAT-82](https://deathscythecoding.atlassian.net/browse/CAT-82) | Server-specific thinking detection |
| PB-057 | [CAT-142](https://deathscythecoding.atlassian.net/browse/CAT-142) | Write tools `edit_file` (exact single-match replace with a version check), `write_file`, `delete_file`, and `run_command` (child process, timeout, cancellation, Job Object tree kill, configurable shell, capped output) |
| PB-058 | [CAT-135](https://deathscythecoding.atlassian.net/browse/CAT-135) | `context_release` and `context_recall` tools (arms B and C, and the product), recall hold period and hysteresis (`CX-5c`), M8 thrash counters |
| PB-059 | [CAT-138](https://deathscythecoding.atlassian.net/browse/CAT-138) | EXP-1 Arms A, B, and D in the harness |
| PB-060 | [CAT-139](https://deathscythecoding.atlassian.net/browse/CAT-139) | `CX-9` per-message cap |
| PB-061 | [CAT-140](https://deathscythecoding.atlassian.net/browse/CAT-140) | Frontend design foundation |
| PB-062 | [CAT-53](https://deathscythecoding.atlassian.net/browse/CAT-53) | Refactor baseline measurements |
| PB-063 | [CAT-54](https://deathscythecoding.atlassian.net/browse/CAT-54) | Redundant code reduction |
| PB-064 | [CAT-55](https://deathscythecoding.atlassian.net/browse/CAT-55) | Hot path efficiency |
| PB-065 | [CAT-57](https://deathscythecoding.atlassian.net/browse/CAT-57) | Message timestamps |
| PB-066 | [CAT-58](https://deathscythecoding.atlassian.net/browse/CAT-58) | Loading messages |
| PB-067 | [CAT-67](https://deathscythecoding.atlassian.net/browse/CAT-67) | Completion protocol |
| PB-068 | [CAT-68](https://deathscythecoding.atlassian.net/browse/CAT-68) | Prompt sizes and overrides |
| PB-069 | [CAT-69](https://deathscythecoding.atlassian.net/browse/CAT-69) | System Prompts settings page |
| PB-070 | [CAT-70](https://deathscythecoding.atlassian.net/browse/CAT-70) | Prompt experiment |
| PB-071 | [CAT-130](https://deathscythecoding.atlassian.net/browse/CAT-130) | EXP-1 Arm C in the harness |
| PB-072 | [CAT-131](https://deathscythecoding.atlassian.net/browse/CAT-131) | EXP-1 retention probes (M7) |
| PB-073 | [CAT-99](https://deathscythecoding.atlassian.net/browse/CAT-99) | Model-declared branches |
| PB-074 | [CAT-49](https://deathscythecoding.atlassian.net/browse/CAT-49) | Mechanical execution-state extractor |
| PB-075 | [CAT-50](https://deathscythecoding.atlassian.net/browse/CAT-50) | Transparent and hybrid compaction policies |
| PB-076 | [CAT-51](https://deathscythecoding.atlassian.net/browse/CAT-51) | EXP-2 continuation and Compact-Bench |
| PB-077 | [CAT-71](https://deathscythecoding.atlassian.net/browse/CAT-71) | Safe tool-call recovery |
| PB-078 | [CAT-72](https://deathscythecoding.atlassian.net/browse/CAT-72) | Evidence-gated completion experiment |
| PB-079 | [CAT-73](https://deathscythecoding.atlassian.net/browse/CAT-73) | Context and recovery profiles |
| PB-080 | [CAT-74](https://deathscythecoding.atlassian.net/browse/CAT-74) | Cross-model configuration matrix |
| PB-081 | [CAT-114](https://deathscythecoding.atlassian.net/browse/CAT-114) | Hierarchical memory consolidation |
| PB-082 | [CAT-115](https://deathscythecoding.atlassian.net/browse/CAT-115) | EXP-6 worker isolation comparison |
| PB-083 | [CAT-52](https://deathscythecoding.atlassian.net/browse/CAT-52) | CompAct-Bench secondary suite |
| PB-084 | [CAT-75](https://deathscythecoding.atlassian.net/browse/CAT-75) | BFCL tool-calling suite |
| PB-085 | [CAT-104](https://deathscythecoding.atlassian.net/browse/CAT-104) | LongMemEval-V2 memory suite |
| PB-086 | [CAT-81](https://deathscythecoding.atlassian.net/browse/CAT-81) | Benchmark reports |
| PB-087 | [CAT-120](https://deathscythecoding.atlassian.net/browse/CAT-120) | Coordinator projects |
| PB-088 | [CAT-121](https://deathscythecoding.atlassian.net/browse/CAT-121) | Parallel threads |
| PB-089 | [CAT-119](https://deathscythecoding.atlassian.net/browse/CAT-119) | Markdown project memory |
| PB-090 | [CAT-118](https://deathscythecoding.atlassian.net/browse/CAT-118) | Project progress bars |
| K-021 | [CAT-91](https://deathscythecoding.atlassian.net/browse/CAT-91) | Cancelled reply missing after a restart |
| K-033 | [CAT-92](https://deathscythecoding.atlassian.net/browse/CAT-92) | Refusal in chats with many medium pastes |
| K-036 | [CAT-93](https://deathscythecoding.atlassian.net/browse/CAT-93) | Run ended by one oversized step |
| K-039 | [CAT-94](https://deathscythecoding.atlassian.net/browse/CAT-94) | Too many compactions at 8k |
| K-049 | [CAT-95](https://deathscythecoding.atlassian.net/browse/CAT-95) | Outdated minimum Rust version |
| K-056 | [CAT-96](https://deathscythecoding.atlassian.net/browse/CAT-96) | Repeated file reads under compaction alone |
| K-061 | [CAT-97](https://deathscythecoding.atlassian.net/browse/CAT-97) | Fold summaries that misstate the task |
| K-071 | [CAT-98](https://deathscythecoding.atlassian.net/browse/CAT-98) | Work the goal check cannot see |
| idea | [CAT-90](https://deathscythecoding.atlassian.net/browse/CAT-90) | Dependency updates for new security advisories |
| idea | [CAT-87](https://deathscythecoding.atlassian.net/browse/CAT-87) | Experiment tests on Linux |
| idea | [CAT-89](https://deathscythecoding.atlassian.net/browse/CAT-89) | Completed todo entries as a folding signal |
| idea | [CAT-88](https://deathscythecoding.atlassian.net/browse/CAT-88) | Web search without search smuggling |
