# Sprint 6 — Truncation, Compaction, and the Arm R Pilot (Plan)

| Field | Value |
|---|---|
| Branch | `sprint/sprint-6` (cut from `main` at `5ceaa6e`) |
| Sprint | 6 |
| State | **Done: merged to `main` 2026-12-16 via PR 8.** Authorized by the PO 2026-12-12 (D-045); S6-Q1–Q12 approved as recommended (D-046). Each feature or fix is built on its own branch and squash-merged into `sprint/sprint-6`; nothing is pushed until the PO approves |
| Sprint Goal | The working context stays inside a small window without the model losing what it needs: Tier-1 truncation (`CX-5` b–g) with explicit release and recall, a pressure ladder that applies them before falling back to last-resort compaction with rollback, and the server-overflow retry, all on the one pipeline; EXP-1 Arms A, B, and D run end to end on the mock; and the Arm R pilot on the model server filters W1 tasks, checks W2 sizes, prices a run, and freezes the subjects |
| Selected PBIs (D-046, D-050, D-051) | PB-020 (Tier-1 truncation rules, 8), PB-058 (`context_release`, `context_recall`, anti-thrash, 3), PB-022 (pressure ladder, assembly, compaction, overflow retry, 8), PB-059 (EXP-1 Arms A, B, D in the harness, 3), PB-054 (Arm R pilot and subject freeze, 3), PB-060 (`CX-9` cap, 2, D-050), PB-061 (frontend design foundation, 8, D-051): **35 points**, against observed velocity of 29 (S2), 34 (S3), 29 (S4), and 34 (S5) |
| Traceability | `MASTER-SPEC.md` CX-1, CX-2, CX-5, CX-5a, CX-5b, CX-5c, CX-6, CX-7, CX-8 (server-overflow defense), CX-9, CX-10, CX-11, CX-13, AC-CX-1, AC-CX-3, AC-CX-4, AC-CX-9, §6.10 (Arms A, B, D; pilot; freeze; Cost); D-025, D-026, D-027, D-029(5), D-032, D-041(2), D-043(6) |
| Carry-overs | K-020 (server-overflow retry, deferred from PB-012 by D-029), K-024 (send the block seed), K-026 (contract-test port race), K-025 (symlink and 8.3 confinement tests on a machine that allows them), K-028 (hidden-suite isolation decision before the freeze), K-029 (estimator cost on long single-class runs), the W1 re-pin to a commit on `main` (D-043(6)) |
| Not in this sprint | Folding, branches, summaries of closed branches, and the `context_branch_*` tools (PB-021, S7); Arm C (S7); the context inspector UI (PB-052, S10); the policy engine and permission modes (PB-016, S9, D-044); tool calls in the chat UI (PB-053, S9); the refactor sprint (S8, D-052); the 16k secondary tier; scored EXP-1 runs (PB-044, S7) |

## Why this sprint

Arm A needs compaction, Arm B needs truncation and release, and Arm D needs a sliding window (§6.10). With those, every arm except C exists, so the scored runs can start as soon as folding lands in Sprint 7. Model time remains the critical path (D-025), so the Arm R pilot runs on the model server **while** this sprint's code is written: it freezes the subjects, and its cost per run decides whether the design's run count fits (a Decisions Log entry before any scored run if it does not).

Sprint 4 left two promises open that this sprint keeps: a request over budget is "refused now and will trigger compaction once it exists" (D-032), and a server overflow is retried once with a smaller view (`CX-8`, deferred by D-029, K-020). After this sprint the chat path no longer dead-ends at a full window.

```text
after each step (turn end, CX-10 batch)            before each request (preflight, CX-8)
        │                                                     │
        ▼                                                     ▼
 Tier-1 rules (b)–(g) ──▶ context ops ──▶ view ──▶ estimate ≤ InputBudget? ── yes ─▶ send
 + context_release          (truncate,              │ no / U above the level threshold
                             restore, compact)      ▼
                                             pressure ladder (CX-6)
                                             L1: aggressive stale truncation
                                             L2: shrink the recency window
                                             L3: compaction (CX-7) ── fails ─▶ roll back, refuse, never send
                                                     │ fits
                                                     ▼
                                                    send ── server overflow ─▶ shrink using reported limit, retry once, defect event
```

## Proposed design (for PO review)

**Operations, not edits (`CX-1`, `CX-2`, `CX-11`).** Three new operation kinds join `drop` and `pin`: `truncate` (the item is shown as a `CX-5b` stub), `restore` (a truncated item is live again, used by the anti-thrash hold), and `compact` (a range of items is replaced in the view by one summary item). Each records who decided (`harness:CX-5b`, `harness:ladder-L2`, `model:context_release`, …) and why. The ledger never changes; every view is rebuilt from ledger plus operations, so AC-CX-3 stays a property test over random operation sequences. One new item kind, `summary`, holds compaction digests; it is `untrusted`-derived when any source item was (`PI-7`), and records its source item ids. Migration 9 adds the kinds and a `context_policy` record per conversation.

**Stubs keep requests well formed.** A truncated tool result stays a `role: "tool"` message paired with its call, with the stub as content: `[elided: read_file, src/lib.rs, 4,812 tokens, handle=ctx_8f2a; use context_recall]`. A truncated tool call keeps its id and name and elides only large argument values (a `write_file` with a whole file is the main case). The guard's estimate counts stubs, not originals.

**Tier-1 rules (PB-020).** Applied after each step, in one batch per step (`CX-10`), never to pinned items or to the recency window (the last K steps, `CX-5a`):

| Rule | Trigger | Result |
|---|---|---|
| (b) Superseded | A `read_file` result whose file is later edited, written, deleted, or re-read in full | Truncate the older read |
| (c) Duplicates | A tool result whose content hash equals an earlier live result's | Truncate the earlier one (the newest stays, so a fresh read is never hidden) |
| (d) Stale large | A result or call ≥ `stale_min_tokens` not referenced for `stale_steps` steps | Truncate |
| (e) Reasoning | Already done each step since Sprint 4 (`PR-7`) | Unchanged; covered by the new property tests |
| (f) Retry noise | A failed call followed, within the same tool and target, by a later success | Truncate the failed attempts' calls and results |
| (g) Command output | A `run_command` result outside the recency window | Reduce to exit code, error lines (by pattern), and a tail; the full output stays behind the handle |

"Referenced" means the item's path, handle, or tool-call id appears in a later call's arguments or in the assistant's text (`CX-5a` last-referenced tracking).

**Release and recall (PB-058).** `context_release(handles, reason)` truncates the named items (never pinned ones, never the current step's results). `context_recall(handle, start_line?, max_lines?)` returns the original content of a truncated item, a capped output's full blob, or (after compaction) a replaced item, as a new tool result under the ingestion cap; nothing old is un-truncated, which keeps the prefix stable (`CX-10`). A recalled item gets a hold of `recall_hold_steps` steps during which no rule truncates it, and rules use hysteresis: an item restored by a hold is not truncated again by the same rule until it has been unreferenced for twice `stale_steps` (`CX-5c`). Recalls and re-reads of elided content are counted for M8.

**Pressure ladder and compaction (PB-022).** Utilization `U = view_tokens / InputBudget` with `CX-6` thresholds per profile (50 / 70 / 85%). Level 0 is the Tier-1 batch. Level 1 halves `stale_steps`. Level 2 shrinks the recency window to 1 step. Level 3, only if the view is still over 85% or preflight still fails, compacts (`CX-7`): a fresh, minimal summarizer request (through the guard, `CX-13`) receives the items being replaced and returns a structured state digest (task, decisions, files read and modified, commands and results, errors and their status, open issues, facts labeled confirmed or assumed); the digest is validated mechanically (required fields, every modified file listed against the ledger, size cap) with one retry, then a deterministic fallback digest built from the ledger. The `compact` operation commits in one transaction with the summary item, so a failure leaves the last valid view untouched and the turn is refused with an actionable error (AC-CX-9); the over-limit request is never sent. Kept verbatim: pinned items, earlier summaries, and the last `compaction_keep_steps` steps. Compactions emit an event the chat shows as a notable marker and the harness counts (M5). Folding's level actions ("fold sub-spans", "fold outside the active branch") are no-ops until PB-021.

**Server-overflow retry (`CX-8`, K-020).** On `ProviderError::ContextOverflow`, parse the server's reported limit if present, lower this request's budget to it (minus the margin), run the ladder, and retry once; record a `catalysta::defect` event either way. A second overflow surfaces the error. Calibration is not changed by the retry (the overflow usually means the server counts differently, which calibration learns from the next usage report).

**Arms in the harness (PB-059).** A `ContextPolicy` chosen per conversation selects the machinery, so the pipeline has one path and the arms differ only in configuration:

| Arm | Truncation (b)–(g) | Release / recall tools | Ladder L1–L2 | Compaction | Sliding window |
|---|---|---|---|---|---|
| R (128k) | – | – | – | – | – |
| A | – | – | – | yes (at > 85% or preflight failure) | – |
| D | – | – | – | – | yes: drop the oldest unpinned steps until `U ≤` the target, no summary |
| B | yes | yes | yes | yes | – |
| C (S7) | yes | yes | yes | yes | – (+ folding) |

The chat path uses the full product policy (B's row; C's once folding exists). The sliding window is experiment-only and lives behind `ContextPolicy::SlidingWindow`, which the app never selects.

**Pilot (PB-054).** On the PO's server, with a runner binary built once and copied outside `target/` so development builds cannot change it mid-pilot: each W1 task runs under Arm R at full caps (S6-Q8), each W2 app runs once. Outputs: the kept W1 tasks (≥ 50% Arm R success), the W2 size check (finished code plus session ≥ 3× W), measured wall clock and tokens per step and per run, the projected total for the scored design, and the freeze: W1 re-pinned to a commit on `main`, prompts, hidden suites, needles, seeds, caps, and the run count, recorded in `experiments/exp-1/freeze.md` with a Decisions Log entry. If the projected total is too large, the repeats or the W2 app count are reduced by that entry, before any scored run (§6.10 Cost).

## Plan decisions for the PO

| ID | Question | Recommendation |
|---|---|---|
| S6-Q1 | PB-020 is a 13-point epic; the refinement rule says split 13-point items before pulling them in, and S5-Q6 already moved the ingestion caps out of it | Re-estimate PB-020 to **8** (rules (b)–(g), stubs, recency window, hysteresis) and split release, recall, and the hold period into **PB-058** (3). 11 points instead of 13, because caps and the blob store already exist |
| S6-Q2 | PB-022 (5) now also carries the server-overflow retry deferred from PB-012 (D-029(5)) and the chat path's compaction marker | Re-estimate PB-022 to **8** |
| S6-Q3 | Arms A, B, and D are not in any PBI (the harness is Done, and it refuses A/B/D until "Sprint 6") | New **PB-059** (3): `ContextPolicy`, the experiment-only sliding window, arm configs, M5 and M8 measured, and a mock dry run of R, A, B, D |
| S6-Q4 | In a headless run the whole run is one user turn, so "last K turns" and "older than `stale_turns`" would never trigger | Count **steps** (one request/response cycle, the ledger's `run_id`) for the recency window, staleness, holds, and `compaction_keep_steps`. In chat, where each step is a turn, nothing changes |
| S6-Q5 | Defaults the spec leaves open | Recency window K = 3 steps (1 at level 2); `stale_steps` = 8 (4 at level 1); `stale_min_tokens` = 1,000; `recall_hold_steps` = 5; `compaction_keep_steps` = 4; summary cap 15% of `InputBudget`. Per-profile, recorded in the freeze, changed after it only by a Decisions Log entry |
| S6-Q6 | Which arms get `context_recall`? Stubs tell the model to use it, but D-041(2) names only `context_release` for B and C | Both tools in **B and C** only. A and D get no context tools (a conventional agent has none), so A's compaction is not recallable by the model; the harness can still restore it (AC-CX-3) |
| S6-Q7 | Truncation and compaction in the desktop chat now, or experiment-only until PB-052's inspector? | **In chat now**, full policy: otherwise a full window still dead-ends (D-032's promise). Chat shows a "context compacted" marker; the inspector stays PB-052 |
| S6-Q8 | Pilot size | **2 runs per W1 task** at full caps (keep a task at ≥ 1 of 2) and **1 run per W2 app**: about 8 × 1.4 h + 2 × 1.8 h ≈ 15 h of model time from the S5-16 figures. A third W1 run only for a task at 1 of 2, if time allows |
| S6-Q9 | Hidden-suite isolation before the freeze (K-028) | Move hidden suites and needles **out of the repository** into a sibling directory outside any W1 copy's path, referenced by the plan, and leave the path-bearing files (`PROJECT_CONTEXT.md`, `build_test.bat`, `out*.txt`, `plans/`, `docs/KNOWN_ISSUES.md`) out of W1 copies at the freeze. Keep the detection flags. A separate Windows account is stronger but costs setup time; revisit only if a flag fires in the pilot |
| S6-Q10 | Seed (K-024) | Add `seed` to `ChatOptions` and the request body with the reject-and-remember fallback used for `reasoning_effort`; the harness sends the block seed. First task of the sprint, so the pilot runs with it |
| S6-Q11 | Running the pilot on the same machine as development skews wall-clock cost (cargo builds compete with the model server) | Run pilot batches when development is idle (overnight), record each run's start and end beside the development log, and report per-step **prefill and generation times from the server** next to wall clock |
| S6-Q12 | K-029 (estimator stalls on long single-class runs) affects every item the ledger records, and long runs make it likelier | Fix in this sprint as a small task: estimate in bounded pieces (as the ingestion cap already does) for any text over a threshold, with a test that 64 KB of spaces estimates in under 100 ms in a debug build (as built: a 64 KB run must cost no more than about five times 64 KB of prose; the debug tokenizer's floor is about 1.3 µs per byte, so 100 ms flat was too tight for a parallel test run) |

## Sprint Backlog

Work in this order; each task builds and passes its tests before the next starts. The pilot (S6-03) runs in the background from early in the sprint.

| ID | Task | PBI | Evidence of done | Status |
|---|---|---|---|---|
| S6-01 | Carry-overs that the pilot needs: send the block seed (K-024); contract tests on `--port 0` (K-026); estimator in bounded pieces (K-029) | PB-054, PB-012 | Tests: seed in the request body and the rejection fallback; contract tests read the bound port; 64 KB single-class text estimates under 100 ms | Done 2026-12-12: seed `6324b13`, estimator `8762376`, contract-test ports (this commit) |
| S6-02 | Freeze preparation: hidden suites and needles moved outside the repository, path-bearing files left out of W1 copies (K-028), W1 re-pinned to a commit on `main` and oracles re-validated against the reference solutions | PB-054 | Copy test: none of the listed files or suite paths exist in a W1 copy; each oracle fails before and passes after on the new pin | Done 2026-12-12. No re-pin needed: `3a9f1c4` is already reachable from `main` (Sprint 5 was merged, not squashed), so the oracles validated there stay valid and D-043(6)'s reason is met. Hidden material in `../Catalysta-exp1-hidden/` (`8cf62c5` there). The dry run of all 18 runs found a copy bug (excluding a file that changed since the pin failed), fixed and tested |
| S6-03 | Arm R pilot on the PO's server (S6-Q8), run in the background with a frozen runner binary | PB-054 | Run records and a pilot summary in this plan: per-task success, W2 size check, cost per step and run, hidden-material flags | Done 2026-12-12 (attempt 2, 10 runs, 5 h 57 min): see *Arm R pilot results* below. The freeze (S6-14) waits for the PO's decisions on the W1 task count, the context need, and the W2 size |
| S6-04 | Operations `truncate`, `restore`, `compact`; item kind `summary`; migration 9; stub rendering with paired tool messages; view property tests | PB-020 | Property tests: random operation sequences keep ledger hashes (AC-CX-3), pinned items always sent (AC-CX-4), no unpaired tool call in any request | Done 2026-12-12: `truncate`/`restore`/`compact` operations, `summary` items placed where the first replaced item was and sent as user messages (Qwen's template refuses a later system message), stubs with handles (`ctx_…`), truncated calls keep ids and elide long arguments, atomic `append_operations`/`append_compaction`. No migration was needed (kinds are text columns); the per-conversation policy record moves to S6-11 |
| S6-05 | Tier-1 rules (b), (c), (d), (f), (g) with last-referenced tracking and the recency window, applied in one batch per step | PB-020 | Unit test per rule, including "never pinned, never in the recency window"; a scripted loop run shows the expected operations | Done 2026-12-12: `context/truncation.rs` (`plan`, one batch per step, recorded atomically and reported as `TurnEvent::ContextOperations`); rule (g) uses a new `reduce` operation (exit code, error lines, tail); `StepOptions.truncation`/`RunConfig.truncation` turn it on (off in chat until S6-10 and in Arms R, A, D) |
| S6-06 | `context_release` and `context_recall` tools; hold period and hysteresis; M8 counters | PB-058 | Tests: release refuses pinned items; recall returns originals, capped blobs, and compacted items; a held item is not re-truncated; an oscillation scenario settles | Done 2026-12-12: `agent/context_tools.rs`; the loop runs both tools itself (they need the ledger), offers them only with `RunConfig.context_tools`, caps recalls, holds a recall's result for `recall_hold_steps` (5), and counts `recalls` and `rereadsOfElided` (M8); a recalled copy goes stale only after twice `stale_steps`. Recall appends the original as a new result rather than un-truncating, so the prefix stays stable. Context-tool calls are not in the tool execution log (they run no workspace tool) |
| S6-07 | Pressure ladder L0–L2 in the preflight path; utilization per step recorded | PB-022 | Tests: each level's action at its threshold; a view that fits after L2 does not compact | Done 2026-12-13: `context/pressure.rs` (levels at 50/70/85%, `adjusted` settings: L1 halves `stale_steps`, L2 shrinks the recency window to 1); with `StepOptions.ladder` the step-end batch runs at the current level and levels 1–2 run before the guard refuses; each usage record carries `utilization` and `pressure_level`. The "does not compact" half is tested with compaction in S6-08 |
| S6-08 | Compaction (L3): summarizer request through the guard, digest validation with one retry, deterministic fallback, atomic commit, rollback and refusal on failure; compaction event | PB-022 | Fault-injection tests (AC-CX-9): summarizer error, invalid digest twice, digest still over budget → rollback, refusal, no over-limit request; success replaces the range in one transaction | Done 2026-12-13: `context/compaction.rs` (range selection that keeps pinned items, summaries, the last 4 steps, and tool pairs; summarizer transcript shrunk until it passes the guard; validation of fields, changed files against the ledger, labels, and the 15% cap; deterministic fallback; fit-to-cap) and `compact_now` in the pipeline (`StepOptions.compaction`): triggered above 85% or on a refusal after levels 0–2, one retry, the fit checked on a trial view before an atomic commit, `TurnEvent::Compacted`, a `purpose: compaction` usage record, and compactions, fallbacks, first-pass validity, and summarizer tokens in `RunReport` |
| S6-09 | Server-overflow retry (K-020): parse reported limits, shrink, retry once, defect event | PB-022 | Mock overflow modes (with and without a reported limit): one retry, then a surfaced error; defect events recorded | Done 2026-12-13: `overflow_limit`/`overflow_target` and a retry loop around the request; the guard's relief steps are now one function (`relieve`) shared by the preflight path and the retry; the input is recorded once; `TurnWarning::ServerOverflowRetried { limit }` tells the user; K-020 resolved. Tested with scripted providers (with and without a reported limit, a second overflow, no relief); the real provider's mapping of overflow bodies is covered by the existing contract tests |
| S6-10 | Chat integration: the desktop chat runs the product policy; a refused-for-budget turn now compacts; "context compacted" marker | PB-022 | Frontend test for the marker; manual check in the desktop app on a small-window profile | Done 2026-12-13 except the manual check: `context/policy.rs` (`ContextPolicy`, `product()`, `none()`, `step_options`); the desktop chat runs `run_turn_in_slot_with` with the product policy and emits `chat-compacted`; the chat shows a "Context compacted" note before the turn it made room for, and one per summary item in resumed history. Tests: three frontend tests and a core test where a long chat compacts old answers, keeps every user message, and sends. **Manual check pending (PO):** a small-window profile in the desktop app should show the note instead of a refusal |
| S6-11 | `ContextPolicy` and arms A, B, D in `catalysta-exp`; sliding window; M5 and M8 reported; mock dry run of R, A, B, D | PB-059 | `tests/dry_run.rs` covers all four arms with complete records; the app cannot select the sliding window | Done 2026-12-13: arms R, A, B, D are `ContextPolicy` values in `catalysta-exp` (`plan::arm`); `RunConfig.policy` replaces the separate context options; the sliding window (`SlidingWindowSettings`: act above 85% or on a refusal, drop the oldest whole steps until at or below 70%, keep at least the latest step, no summary) lives in the shared relief path and only the experiment selects it (`product()` never does; tested); M5 (compactions, fallbacks, first-pass valid) and M8 (recalls, re-reads) are in the run metrics and CSV; `--max-hours` with `--expect-w1-mins`/`--expect-w2-mins` runs whole blocks per night and a rerun with the same `--out` resumes (D-049). The four-arm mock dry run passes. The 85/70% sliding-window thresholds are the agent's choice, mirroring compaction's trigger, and are recorded in the freeze |
| S6-12 | Soak extension: AC-CX-1 soak with truncation, the ladder, and compaction active at every tier; compactions per 100 turns reported (AC-CX-2 is measured, not claimed, until folding) | PB-022 | 0 over-limit requests and 0 app-caused truncation warnings across the D-040 matrix | Done 2026-12-13: `tests/context_soak.rs` runs the matrix with no policy and with the product policy; every rejection counts, including retried ones and summarizer requests (`CompactionReport.summarizer_overflow`). Product-policy result: 0 overflows and 0 false truncation warnings in all 26 runs; estimate error median ≤ 0.4%, p95 ≤ 4.2% where usage is reported correctly. **AC-CX-2, measured only:** 10.96 compactions per 100 turns at 8k, 9.04 at 16k, 8.93 at 32k, far above the target (0 at 32k+, ≤ 1/100 at 8k), which assumes folding (Sprint 7) and ordinary sessions; this soak's message mix is hostile (10% are 300–1,500-word pastes). Restarts were 219 with the policy against 220 without it, because pinned pastes cannot be compacted (K-033). Found and fixed port exhaustion from a new HTTP client per request (K-034) |
| S6-13 | Live smoke of Arms A, B, D: one W2 run each at 32k on the PO's server, short caps | PB-059 | Run records; issues logged. Not scored | Done 2026-12-14 (results below, section "Re-pilot and A/B/D smoke results"): D refused at step 2 after one large write (27/36), B held its context for 80 steps but scored 0/36 (cut-off write, no `main()`), A refused at step 16 after two valid compactions (0/36). No overflows or defects in the context machinery; the large-step weakness is K-036 and S6-Q15. **Re-run 2026-12-15 on the final settings:** no early refusals; A refused at step 76 when compaction's fixed tail no longer fit (fixed, D-060); see "Re-pilot 3 results" |
| S6-14 | Freeze: kept tasks, caps, seeds, run count, and the projected cost recorded in `experiments/exp-1/freeze.md` and the Decisions Log | PB-054 | Freeze manifest with hashes of prompts, suites, and needles; Decisions Log entry; any run-count reduction recorded before scored runs | **Done 2026-12-15:** [`experiments/exp-1/freeze.md`](../../../experiments/exp-1/freeze.md) frozen (D-061) with S6-Q16 to S6-Q18 approved as recommended; `plan.json` updated (t5 removed, W2 token cap 40 M, arms R, A, B, D). Arm R's mdsite r1 re-run done 2026-12-15 (16/21, now the scored run; see "Arm R re-run of mdsite r1") |
| S6-16 | `CX-9` cap on pinned user messages (added by the PO, D-050): pinned head of 2,000 tokens, truncatable and recallable attachment, rule (h), release, restore to pinned | PB-060 | Tests: a large message sends its head and a stub once truncated, recall returns all of it, small messages are never stubbed, the head is in every request; the soak re-run shows the effect on restarts | Done 2026-12-13: `view::USER_PIN_CAP_TOKENS` (2,000), `has_attachment`, `pinned_head`; a large user message can be truncated (head plus stub with its handle), nothing but a restore changes a truncated one, and a restore pins it again; rule (h) (`harness:CX-9-attachment`); `context_release` accepts large user messages. Soak re-run: 0 overflows, compactions unchanged, restarts still 219 because the soak's pastes are below the cap (K-033 partly resolved; total pinned user content is unbounded by the spec) |
| S6-17 | Frontend design foundation (added by the PO, D-051). Step 1: five distinct whole-app design concepts made with the frontend-design skill, each a mockup of Chat, Provider settings, and the shell, for the PO to compare and pick; no code before the pick. Step 2, from the chosen concept: tokens for light and dark, app shell with a navigation rail, shared control styles, Chat and Provider settings on them, `Chat.tsx` split, the event-log demo in development builds only | PB-061 | Frontend typecheck, lint, format, tests, and build green with no behaviour change; checked by eye in light and dark at the window's minimum and a wide size | Step 1 done: five concepts in [`docs/design/pb-061/`](../../design/pb-061/README.md); the PO picked Tidewater (D-053). Step 2 done: tokens for light and dark (`src/styles/`), bundled Atkinson Hyperlegible fonts, the app shell with a labelled rail and named grid areas for the IDE panes (`components/shell/`), shared control styles, Chat split into `components/chat/` with the tide-line meter, the growing message box, bare Send and Cancel icons, and the live line under a streaming reply; Provider settings regrouped into sections; the event log in development builds only. Typecheck, lint, format, 46 tests, and build green; checked by eye in light and dark at 1280 × 800 and 800 × 600 with a mock backend. Awaits the PO's look in the app |
| S6-15 | Docs: `PROJECT_CONTEXT.md`, `DECISIONS.md`, `KNOWN_ISSUES.md`, `DYNAMIC-SCRUM.md`, this plan; K-025 run in CI if a runner allows symlinks and 8.3 names | All | Docs match the code | Done 2026-12-13 except what waits for tonight's runs: `PROJECT_CONTEXT.md` brought to Sprint 6 (where things live, pitfalls, resume point), `DYNAMIC-SCRUM.md` statuses (PB-020, PB-058, PB-022, PB-059, PB-060, PB-061 In review; PB-054 In Progress) and a change-log row, `KNOWN_ISSUES.md` (K-031, K-032 resolved; K-025 required in CI; K-035 added and resolved). The S6-13 and S6-14 results and the Sprint Review are written after the re-pilot |

## Acceptance summary

Sprint 6 is successful when:

1. Every truncation, restore, and compaction is a persisted operation; any sequence keeps ledger hashes unchanged and every truncated or compacted item is restorable (AC-CX-3); pinned items are in every request (AC-CX-4).
2. Tier-1 rules (b)–(g) apply after each step without touching pinned items or the recency window, and every stub has kind, original token count, and handle (`CX-5b`).
3. The ladder applies levels 0–2 before compacting; compaction failure rolls back to the last valid view and refuses the turn, and no request is sent with `estimate > InputBudget` (AC-CX-9, `CX-8`).
4. A server overflow is retried once with a smaller view and recorded as a defect.
5. The AC-CX-1 soak passes with the new machinery active at every tier.
6. Arms R, A, B, and D run end to end on the mock with complete records, and the app cannot select the experiment-only sliding window.
7. The pilot results and the freeze are recorded, with any change to the run count made by a Decisions Log entry before the first scored run.
8. `cargo fmt --check`, clippy with `-D warnings`, all Rust tests (after `cargo build --workspace`, K-019), and the frontend gates pass; Sprint 1–5 behavior is intact.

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

## Dependencies on the PO

- ~~Answers to S6-Q1–Q12.~~ Approved as recommended 2026-12-12 (D-046).
- The Polystrata server (`qwen4-35b-a3b-ud-q3_k_xl`, 131,072 tokens, reasoning level high; D-047) available for about 15 hours of pilot runs, preferably overnight, and for the 32k smoke of Arms A, B, D.
- Review of the pilot results and the freeze before the first scored run (Sprint 7).

## Risks

| ID | Risk | Mitigation |
|---|---|---|
| R-038 | Truncation hides content the model still needs, and it thrashes (re-reads, recalls) | Recency window, reference tracking, holds and hysteresis (`CX-5c`); M8 counted in the A/B/D smoke; defaults tunable until the freeze |
| R-039 | Compaction digests from a 35B-A3B model fail validation often | One retry, then the deterministic fallback; first-pass validation rate reported (feeds AC-EX-6 in S7) |
| R-040 | Pilot wall-clock figures are skewed by development on the same machine | S6-Q11: idle-time batches and server-side prefill/generation times |
| R-041 | Pilot shows the scored design does not fit the available model time | Reduce repeats or W2 apps by a Decisions Log entry before any scored run (§6.10 Cost); never after |
| R-042 | Changing the view breaks prefix caching and slows every arm but R | Batches only at step end (`CX-10`); stubs replace in place, recall appends; prefix-cache hit rate reported by the server is recorded where available |
| R-036 | Hidden suites leak into the agent's view (K-028) | S6-Q9 moves them outside the repository and removes path-bearing files from W1 copies before the freeze; detection flags stay |

## Arm R pilot results (S6-03, 2026-12-12)

Attempt 2, from a build of `c5a889a`, on Qwen4 35B-A3B (D-047) at 131,072 tokens, reasoning high, plan `experiments/exp-1/pilot.json`: 10 runs in 5 h 57 min. No empty replies, no in-stream errors, no server overflows, no seed rejections, no hidden-material flags. `ledger` is the sum of the run's item estimates (what the session would occupy with nothing truncated).

| Run | Stop | Score | Steps | Wall clock | Tokens | Peak estimate | Ledger | Failed calls |
|---|---|---|---:|---:|---:|---:|---:|---:|
| t1-export r0 | completed | pass | 42 | 23 min | 1.0 M | 34,932 | 35,778 | 8 |
| t1-export r1 | completed | pass | 27 | 18 min | 0.8 M | 37,595 | 34,757 | 5 |
| t2-env-scrub r0 | completed | pass | 34 | 16 min | 0.8 M | 30,781 | 30,860 | 2 |
| t2-env-scrub r1 | **guard refused** (estimate 106,977 > budget 106,905) | fail | 77 | 34 min | 5.2 M | 106,468 | 93,723 | 7 |
| t3-guard-breakdown r0 | completed | pass | 33 | 18 min | 1.2 M | 51,312 | 50,177 | 1 |
| t3-guard-breakdown r1 | completed | pass | 49 | 24 min | 2.1 M | 55,544 | 48,185 | 7 |
| t4-json-repair r0 | step cap (200) | fail | 200 | 65 min | 13.4 M | 104,362 | 113,404 | 50 |
| t4-json-repair r1 | completed | fail | 96 | 60 min | 4.3 M | 67,306 | 87,875 | 19 |
| a1-ledgerly | completed | **24/24** | 47 | 26 min | 1.4 M | 42,338 | 66,757 | 7 |
| a2-mdsite | token cap (20 M) | 1/24 | 317 | 58 min | 20.1 M | 99,930 | 130,143 | 24 |

**What it shows (for the PO's decision before the freeze):**

- **W1 filter (≥ 50% Arm R success):** t1 (2/2), t2 (1/2), and t3 (2/2) are kept; **t4 fails it (0/2)**. That leaves 3 W1 tasks against the design's ≥ 4.
- **W1 context need (> 1.5 × W = 49,152 tokens):** the kept tasks mostly finish inside it: t1 used about 35k, t2 31k when it succeeded, t3 about 48–50k. At W = 32k they would barely exercise truncation or folding.
- **W2 size (≥ 3 × W = 98,304 tokens of finished code plus session):** a1-ledgerly finished all 24 requirements in 47 steps with a 67k-token session and a 1,268-line app, about 80k together: under the bar. a2-mdsite hit the 20 M-token cap (S5-Q10) after 317 steps with 1 of 24 requirements, stuck in failing calls; the token cap bound, which S5-Q10 says needs a Decisions Log entry.
- **Cost:** 16–65 min per run (median about 25 min), far below the planning ceiling (§6.10 Cost: 1.8 h per W1 and 3.6 h per W2 run). At this rate the scored design (90 runs) is roughly 40–50 h of model time; the small-window arms should be cheaper per step.
- **Budget at reasoning high:** the reserve is 12,288 tokens (4,096 output + 8,192 reasoning allowance), so at W = 32k the input budget is `(32,768 − 12,288) × 0.9 = 18,432` tokens, against about 2.5k of fixed overhead (system prompt, tool schemas, task). A 16k tier is impossible at this reasoning level.
- **Harness finding:** `diffStat` compares the copy with its HEAD, so a run whose agent commits its work (t2 r0) reports an empty diff; scoring is unaffected (K-032).

### Subject revision and re-pilot (2026-12-12, D-048)

The PO chose harder subjects: t4 dropped; t5-server-timings and t6-move-copy added; ledgerly extended to 36 requirements. Each oracle was validated against a kept reference solution. The re-pilot runs tonight from the same build (`run-pilot-2.ps1`, plan `pilot-2.json`, output `Catalysta-pilot\out-2`): t5 and t6 twice each, ledgerly and mdsite once.

**Run budget.** The PO can give the scored runs about 10 hours of model time, not the 40–50 hours the full design (90 runs) would take at pilot speed. A reduced design needs a Decisions Log entry before the first scored run (§6.10 Cost). The PO clarified that the budget is **about 10 hours per night, over several nights**.

**S6-Q13 (approved by the PO 2026-12-13, D-049):**

| Item | Full design (§6.10) | Proposed |
|---|---|---|
| Repeats per subject | ≥ 3 | **2** |
| Arms run at 32k | A, D, B, C | A, D, B, C (all kept) |
| Arm R (128k) | run with every block | **reuse the pilot's Arm R runs** (same model, settings, and build): 2 per W1 task already exist after tonight; add 1 more per W2 app on night 1 (about 2 h) |
| Runs | W1 ≥ 4 × 3 × 5 = 60, W2 ≥ 2 × 3 × 5 = 30 | W1 4 × 2 × 4 = 32, W2 2 × 2 × 4 = 16: **48** |
| Expected time | 40–50 h | about 25 h at pilot speed (W1 ≈ 22 min, W2 ≈ 50 min per run; the 32k arms read far shorter prompts per step) |
| Per-run caps | 4 h (W1), 8 h (W2) wall clock | **40 min (W1), 75 min (W2)** wall clock, step and token caps unchanged; a run that hits a cap counts as it ends (§6.10 includes aborted runs) |
| Schedule | randomized, interleaved | randomized and interleaved **by whole blocks per night**: each night runs complete blocks (every arm of a task or app), planned to about 9 h of expected time; blocks a night does not reach move to the next night, with a fourth night in reserve |
| Analysis | paired by block | unchanged; each percentage-point threshold is applied as its run-count equivalent for 2 repeats, recorded at the freeze |

Two repeats keep the paired, every-arm design and roughly halve the work; the cost is power: with 12 blocks (8 W1, 4 W2), only large differences between arms will show, which §6.10 already accepts ("a gate against building the wrong thing"). The runner needs `--night N` batching by blocks (S6-11).


## Re-pilot and A/B/D smoke results (S6-03, S6-13, 2026-12-14)

**How it ran.** The first night (2026-12-13) was lost to the launcher hang (K-035) after one run (t6 r0, passed; kept in `Catalysta-pilot\out-2-attempt-1`). The second night (`run-tonight.ps1`, `out-2`) finished runs 0, 2, and 3; run 1 (ledgerly) failed on start because a copy abandoned by the hang was still in the copy root, and a Windows update stopped run 4 at step 74 (its partial ledger is in `out-2\interrupted`). `run-rest.ps1` then ran the missing subjects with `--only` from the same build (`c5a889a`), which keeps each run's index and block seed, into `out-2b-ledgerly`, `out-2b-t5`, and `out-2b-t6` (t5 r1 and t6 r0 ran a second time; the repeats are extra data), and the A/B/D smoke from `e5b7c4a` into `out-smoke`. Every job exited 0. No empty replies, no server overflows, no truncation warnings, no seed rejections, no hidden-material flags. `Ledger` is the sum of item estimates, as above.

**Re-pilot, Arm R at 131,072 tokens (input budget 106,905):**

| Run | Stop | Score | Steps | Wall clock | Tokens | Peak estimate | Ledger | Failed calls |
|---|---|---|---:|---:|---:|---:|---:|---:|
| t6-move-copy r0 (first night) | completed | pass | 31 | 17 min | 0.9 M | 39,751 | 45,490 | 6 |
| t6-move-copy r0 | completed | pass | 39 | 24 min | 1.5 M | 50,379 | 58,450 | 3 |
| t6-move-copy r0 (repeat) | completed | pass | 38 | 21 min | 1.4 M | 53,071 | 76,850 | 2 |
| t6-move-copy r1 | completed | pass | 37 | 10 min | 1.3 M | 47,556 | 41,323 | 7 |
| t5-server-timings r1 | **guard refused** | fail | 40 | 10 min | 2.7 M | 106,847 | 89,797 | 0 |
| t5-server-timings r1 (repeat) | **guard refused** | fail | 82 | 18 min | 5.6 M | 106,533 | 91,617 | 8 |
| t5-server-timings r0 | **guard refused** | fail | 144 | 17 min | 11.3 M | 106,625 | 92,541 | 28 |
| a1-ledgerly (36 requirements) | **guard refused** | 25/36 | 156 | 27 min | 11.0 M | 106,843 | 111,883 | 38 |
| a2-mdsite | **guard refused** | 20/24 | 272 | 47 min | 18.4 M | 106,786 | 127,314 | 165 |

- **W1 filter:** t6 passes (3/3, plus the first night); **t5 fails it (0/3)**: every run filled Arm R's window. With t1, t2, t3 from pilot attempt 2 that keeps **exactly 4 W1 tasks** (t1, t2, t3, t6), the design's minimum.
- **W1 context need (> 49,152):** t6 peaks at 40–53k with ledgers of 41–77k; with t1 (about 35k), t2 (about 31k), and t3 (about 48–55k), only t3 and t6 reach the bar, and only just; t1 and t2 stay below it.
- **W2 size:** both apps now exceed 98,304 (ledgers 112k and 127k), **but Arm R can no longer finish either**: it fills its own 107k budget (ledgerly at 25/36, mdsite at 20/24). At 24 requirements (pilot attempt 2) ledgerly finished 24/24 with a 67k ledger. mdsite also spent 165 of its calls failing.
- **Cost:** 10–27 min per W1 run, 27–47 min per W2 run, inside the D-049 caps (40 and 75 min).

**A/B/D smoke, ledgerly at 32,768 tokens (input budget 18,432; reserve 12,288), 80 steps, 45 min:**

| Arm | Stop | Score | Steps | Wall clock | Peak estimate | Ledger | Compactions | What happened |
|---|---|---|---:|---:|---:|---:|---:|---|
| D (sliding window) | **guard refused** at step 2 (18,491) | 27/36 | 2 | 6 min | 5,055 | 24,401 | — | The model wrote almost the whole app in one call; the next request, mostly that one step, could not be made smaller: the window never drops the newest step |
| B (truncation, ladder, compaction, tools) | step cap (80) | 0/36 | 80 | 20 min | 15,418 | 83,149 | 4 (all first-pass valid) | Context held all run (ledger 4.5 × the budget), 0 recalls. Its first whole-file write hit the 12,288-token reply cap and was cut off (malformed JSON); the model rebuilt the file in pieces with `# APPEND-MARKER` placeholders and ran out of steps before writing `main()`, so every command did nothing. Checked by replaying its 25 applied edits from the ledger and running the hidden suite: 0/36, the score is right |
| A (compaction) | **guard refused** at step 16 (18,795) | 0/36 | 16 | 11 min | 16,244 | 41,307 | 2 (both first-pass valid; once the summarizer request did not fit and the deterministic fallback was used) | "Compaction would not bring the request within budget; nothing committed": the kept tail plus the newest step did not fit. It never created `ledgerly.py` (its code went into other files) |

- **The machinery works:** compaction validated every summary, rolled back cleanly when it could not fit, B managed a ledger 4.5 times its budget for 80 steps, and nothing overflowed the server.
- **The weak spot is one large step at 32k:** a single reply can be 12,288 tokens, two thirds of the 18,432 input budget, so one big write can make the next request impossible to shrink (A, D), and a write longer than the reply cap is cut off (B). Logged as K-036.

### Decisions before the freeze (for the PO)

**S6-Q14: W2 is now too big for Arm R.** D-048 grew the apps so they exceed 3 × W, and they do, but Arm R (the 128k reference) now fills its own window on both. If R cannot finish, "the small window does as well as the large one" is compared against a reference that fails, which favours the product.

| Option | Effect | Cost |
|---|---|---|
| A. Accept R's refusals; score what R reached | The reference is weaker than intended; W2 comparisons lean toward the 32k arms | None |
| B. **Trim the apps so R finishes inside 107k** (ledgerly to about 30 requirements, mdsite to about 20), check with one Arm R run each | Keeps R a real upper reference; W2 stays near or above 3 × W | Editing prompts and suites (hidden repo), about 1.5 h of model time |
| C. Relax the W2 size bar (for example 2.5 × W) with a Decisions Log entry and use pilot-2 ledgerly (24 requirements) | R finishes easily; weaker W2 pressure | A threshold weakened (DL entry) |

**Recommendation: B.** It is the only option that keeps both the size pressure and a reference that can finish.

**Approved by the PO 2026-12-14 (D-057):** ledgerly trimmed to 30 requirements and mdsite to 21, suites trimmed and re-validated (ledgerly reference 30/30; mdsite verdicts consistent on Arm R's rebuilt pilot app). Next: one Arm R run per app with `run-w2-check.ps1` (`w2-check.json`, output `Catalysta-pilot\out-w2-check`), about 1–1.5 h. S6-Q15 and S6-Q16 are still open; if S6-Q15 changes the system prompt, the check should run after that change.

**S6-Q15: one large step at 32k.** The reserve (4,096 output + 8,192 reasoning at reasoning `high`) is fixed by the model settings, so it cannot shrink without changing D-047.

| Option | Effect | Cost |
|---|---|---|
| A. **Add one line to the EXP-1 system prompt** for every arm: write files in parts of at most about 300 lines | Same instruction for all arms (R included), avoids both the cut-off write and the unshrinkable step; it is what the product would tell the model too | A prompt change before the freeze; the pilot's Arm R runs were made without it, so R's reuse (D-049) would need the same check |
| B. Accept it as part of what is measured | No change; A and D lose runs to one step regardless of their context policy, which measures the model's habits, not the policies | Noisier results |
| C. Lower reasoning to `low` (smaller reserve) | Larger input budget at 32k | Reverses D-047; R and every pilot run would need re-running |

**Recommendation: A**, with the reused Arm R runs re-checked on the changed prompt only if the PO wants strict equality (otherwise logged in the freeze as a known difference).

**Decided by the PO 2026-12-14 (D-058):** option A plus a thinking budget sent to the server (`reasoning_budget_tokens`), a plain message when a reply is cut off, and a reply reserve that scales with the window (thinking at High: 4,096 at 32k, 8,192 at 128k; 32k input budget 22,118). The W2 check runs on a runner built with these changes.

**Then (D-059):** for EXP-1 every arm, Arm R included, uses the 32k reply budget: 4,096 thinking and 4,096 output tokens (`thinking_budget_tokens` in the plan's endpoint), so the arms differ in context handling only. Arm R's input budget becomes 110,592. The pilot's Arm R runs were made with 8,192 thinking tokens and without the prompt line, so **D-049's reuse of the pilot's Arm R runs no longer holds**: Arm R needs 8 W1 and 4 W2 scored runs of its own (about 5–6 h), to be planned at the freeze.

**S6-Q16: W1 keeps exactly 4 tasks, with modest context need.** t1, t2, t3, t6 meet the minimum count; their peaks (31–55k) are mostly below or just above 1.5 × W (49,152).

| Option | Effect | Cost |
|---|---|---|
| A. **Keep the 4 tasks**; record the context-need shortfall in the freeze's Decisions Log entry | Freeze can proceed now | W1 differences between arms may be small |
| B. Write a t7 and re-pilot it | A margin of one task, maybe a harder one | A day of authoring plus about 1 h of model time |

**Recommendation: A**: W2 carries most of the context pressure; t5 showed that a harder W1 task can exceed even R's window.


### Re-pilot 3 on the final settings (2026-12-14, set up for the night)

The PO asked to redo the pilot before the freeze, since every result above was made under conditions the scored runs will not use (thinking 8,192 instead of 4,096, no write-in-parts line, the untrimmed apps, the older build). `run-tonight-3.ps1` runs, from a runner frozen in `Catalysta-pilot\bin-pilot3`:

1. **Arm R on every candidate** (`pilot-3.json`, 14 runs into `out-3`): t1, t2, t3, t6, t5 and ledgerly (30 requirements) and mdsite (21), 2 repeats each. `pilot-3.json` is `plan.json` with only its name changed, so its runs have the scored plan's seeds and caps and can serve as Arm R's scored runs if the freeze keeps this build and these settings (recovering D-049's reuse; a Decisions Log line at the freeze). `--max-hours 7.75` with expectations of 20 min (W1) and 45 min (W2) keeps it to the night; blocks not reached resume later.
2. **The A/B/D live check again** (`smoke-abd-2.json`, 3 runs into `out-smoke-2`): ledgerly once per arm at 32k, 80 steps and 45 min each, to see whether D-058 and D-059 stop the early refusals and cut-off writes.

`plan.json` now carries D-049's approved settings: 2 repeats and wall-clock caps of 40 min (W1) and 75 min (W2). t5 is listed last, so dropping it at the freeze leaves every other block's seed unchanged (checked: the 12 other blocks keep their seeds). The arms (A, B, C, D) are added at the freeze; arms do not affect seeds. `run-w2-check.ps1` is superseded by this night. Expected about 6.3 h for Arm R plus up to 2.25 h for the smoke. Both plans were dry-run end to end on the mock with the frozen runner (every request: `max_tokens` 8,192, thinking budget 4,096).


### Re-pilot 3 results (2026-12-14/15)

Run from `bin-pilot3` (`559176f`): the Arm R part took 7 h 10 min for 14 runs, the smoke 1 h 27 min. Both jobs exited 0. No empty replies, no server overflows, no truncation warnings, no seed rejections, no hidden-material flags. Every request sent `max_tokens` 8,192 and a thinking budget of 4,096. "Cut off" counts calls the server stopped at `max_tokens` (each was told so, D-058).

**Arm R at 131,072 tokens (input budget 110,592):**

| Run | Stop | Score | Steps | Wall clock | Tokens | Peak estimate | Ledger | Failed calls | Cut off |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| t1-export r0 | completed | pass | 41 | 23 min | 0.8 M | 27,799 | 26,797 | 10 | 0 |
| t1-export r1 | completed | pass | 36 | 20 min | 1.1 M | 49,578 | 47,614 | 5 | 0 |
| t2-env-scrub r0 | completed | pass | 36 | 21 min | 0.8 M | 30,331 | 32,226 | 5 | 0 |
| t2-env-scrub r1 | **guard refused** | fail | 94 | 11 min | 5.3 M | 110,456 | 97,411 | 0 | 0 |
| t3-guard-breakdown r0 | completed | pass | 56 | 29 min | 2.6 M | 63,685 | 61,186 | 13 | 0 |
| t3-guard-breakdown r1 | completed | fail | 38 | 22 min | 1.8 M | 60,514 | 57,997 | 4 | 0 |
| t6-move-copy r0 | completed | pass | 28 | 14 min | 0.6 M | 29,966 | 26,584 | 3 | 0 |
| t6-move-copy r1 | completed | pass | 62 | 26 min | 2.0 M | 50,815 | 47,770 | 8 | 0 |
| t5-server-timings r0 | **guard refused** | fail | 110 | 27 min | 8.5 M | 110,397 | 96,151 | 10 | 0 |
| t5-server-timings r1 | **guard refused** | fail | 101 | 26 min | 7.1 M | 110,548 | 93,851 | 5 | 0 |
| a1-ledgerly r0 | guard refused (after finishing) | **30/30** | 153 | 48 min | 9.7 M | 110,295 | 118,480 | 28 | 2 |
| a1-ledgerly r1 | guard refused | 28/30 | 242 | 66 min | 17.3 M | 110,543 | 132,733 | 52 | 1 |
| a2-mdsite r0 | completed | **21/21** | 165 | 36 min | 6.7 M | 72,196 | 85,110 | 38 | 1 |
| a2-mdsite r1 | **token cap (20 M)** | 20/21 | 356 | 42 min | 20.0 M | 88,240 | 99,894 | 42 | 0 |

- **W1 filter (≥ 1 of 2):** t1 (2/2), t2 (1/2), t3 (1/2), t6 (2/2) are kept; **t5 fails it again (0/2)**. Four tasks, the design's minimum (S6-Q16).
- **W1 context need (> 49,152):** t1 r1, t3 (both), and t6 r1 reach it; t1 r0, t2 r0, and t6 r0 finish at 27–32k.
- **W2:** after the trim Arm R meets nearly every requirement (30/30, 28/30, 21/21, 20/21). ledgerly's sessions exceed 3 × W (118k, 133k); mdsite is at the bar (85k when it finished, 100k when the token cap stopped it).
- **The W2 token cap bound once** (mdsite r1, 20 M tokens in 42 min, inside its 75-minute cap). S5-Q10 requires a Decisions Log entry when it binds.
- **Cost:** W1 11–29 min, W2 36–66 min per run, inside the D-049 caps.

**A/B/D smoke, ledgerly at 32,768 tokens (input budget 22,118), 80 steps, 45 min:**

| Arm | Stop | Score | Steps | Wall clock | Peak estimate | Ledger | Compactions | Notes |
|---|---|---|---:|---:|---:|---:|---:|---|
| A | **guard refused** at step 76 (23,572) | 0/30 | 76 | 30 min | 19,657 | 84,189 | 10 | "Compaction would not bring the request within budget": the four kept steps plus the newest no longer fit. It never wrote `ledgerly.py` (code in 14 other files), as in the first smoke |
| D | step cap | 1/30 | 80 | 30 min | 18,693 | 84,173 | — | Runnable from step 10; one cut-off call, told so |
| B | step cap | 0/30 | 80 | 27 min | 18,750 | 81,699 | 2 | Runnable from step 10; 0 recalls |

- **D-058 and D-059 worked:** no arm was refused in its first steps (first smoke: D at step 2, A at step 16), and cut-off writes dropped to one.
- **The 80-step cap is far below what the app needs** (Arm R took 153–242 steps), so the scores say nothing about the arms; the smoke checks the machinery.
- **Defect:** compaction keeps a fixed tail of four steps and refuses when that tail alone no longer fits (Arm A). Fixed before the freeze (D-060).


### Arm R re-run of mdsite r1 under the 40 M cap (2026-12-15, S6-Q17)

Started by the PO with `run-r-rerun.ps1` from `bin-scored` (`fcd5863`), into `Catalysta-pilot\out-r-rerun`; only r1 ran (r0's record was reused through resume). The job exited 0.

| Run | Stop | Score | Steps | Wall clock | Tokens | Peak estimate | Ledger | Failed calls | Last file change |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| a2-mdsite r1, re-pilot 3 (old 20 M cap) | token cap | 20/21 | 356 | 42 min | 20.0 M | 88,240 | 99,894 | 42 | step 60 |
| a2-mdsite r1, re-run (40 M cap) | guard refused | **16/21** | 378 | 54 min | 24.8 M | 110,128 | 120,250 | 97 | step 163 |

- The re-run is Arm R's scored mdsite r1 (D-061). The 40 M cap did not bind; the window did.
- Both runs stalled for a long time (no file change in the last 296 and 215 steps) and neither declared itself done (M13).
- **Same seed, different run:** the two took different paths, so PolyStrata does not reproduce a run from its seed (K-037). Arm R's W2 reference is ledgerly 58/60 and mdsite 37/42.


## Sprint Review

**Review date:** 2026-12-16 (on `sprint/sprint-6`, 69 commits ahead of `main`, nothing pushed; written for the PO's review)

**Increment reviewed:** PB-020 (8), PB-058 (3), PB-022 (8), PB-059 (3), PB-054 (3), PB-060 (2, added by D-050), PB-061 (8, added by D-051): **35 points**, against 34 in Sprint 5.

**Sprint Goal:** the working context stays inside a small window without the model losing what it needs, on one pipeline; Arms A, B, and D run end to end; the Arm R pilot freezes the subjects. **Met.** The freeze happened after three pilot rounds instead of one (below).

**Demonstration checklist**

- [x] Tier-1 truncation, release and recall, the pressure ladder, compaction with rollback, and the server-overflow retry, all through `context/pipeline.rs` configured by `ContextPolicy`. *Unit, property, and fault-injection tests; the A/B/D live smoke on the PO's server.*
- [x] Zero overflow with the product policy (AC-CX-1). *Both soaks pass at 8k, 16k, and 32k: 0 overflows and 0 app-caused truncation warnings in every case (one case's allowance raised from 80% to 100%, D-062).*
- [x] Arms R, A, B, D end to end on the mock and live; the sliding window cannot be selected in the app. *`tests/dry_run.rs`; re-pilot 3 and its smoke.*
- [x] Pilot, subject revision, and freeze. *`experiments/exp-1/freeze.md` (D-061).*
- [x] Rust and frontend verification commands. *All green (below).*
- [ ] The desktop chat shows "Context compacted" instead of refusing on a small-window profile (S6-10). *Needs the PO in the app.*
- [ ] The Tidewater frontend checked in the app in light and dark (S6-17). *Checked by eye with a mock backend; needs the PO's look in the real app.*

**Acceptance criteria**

| # | Criterion | Finding |
|---|---|---|
| 1 | Operations persisted, hashes unchanged, everything restorable (AC-CX-3); pinned items always sent (AC-CX-4) | Met (S6-04 property tests) |
| 2 | Tier-1 rules (b)–(g) after each step, never touching pinned items or the recency window; stubs carry kind, size, handle | Met, plus rule (h) for large user messages (S6-16, `CX-9`) |
| 3 | Ladder before compaction; failed compaction rolls back and refuses; nothing sent over budget (AC-CX-9, `CX-8`) | Met. Re-pilot 3 found compaction refusing when its fixed four-step tail no longer fit; fixed by keeping fewer steps (D-060) |
| 4 | A server overflow retried once with a smaller view, recorded as a defect | Met (S6-09); K-020 resolved |
| 5 | AC-CX-1 soak passes with the machinery active at every tier | Met, after D-062 raised one beyond-the-bound case's allowance from 80% to 100% (the guard never sent a request over its own estimate) |
| 6 | Arms R, A, B, D end to end on the mock; sliding window not selectable in the app | Met |
| 7 | Pilot results and freeze recorded; run-count changes by a Decisions Log entry before the first scored run | Met: D-049 (10-hour nights, 2 repeats), D-061 (freeze) |
| 8 | fmt, clippy, all Rust tests, frontend gates; Sprint 1–5 behavior intact | Met in tests; the app itself is not yet checked by the PO (above) |

**Measured, not claimed (AC-CX-2):** compactions per 100 turns in the product-policy soak: 5.67 (8k), 4.81 (16k), 3.67 (32k). At S6-12 they were about 9–11; later changes made each compaction free more room (D-058, D-060). AC-CX-2's target applies once folding exists (Sprint 7).

**EXP-1 at the freeze (D-061):** W1 t1, t2, t3, t6 (t4 and t5 dropped); W2 ledgerly (30 requirements) and mdsite (21); arms R, A, B, C, D at 2 repeats, 60 runs, 12 of them Arm R's runs already made and reused, so 48 remain; every arm at 4,096 thinking + 4,096 output tokens (D-059); caps 40 min (W1) and 75 min (W2), W2 token cap 40 M; projected about 32 h over four nights. Arm R's reference: W1 6 of 8 passes; W2 ledgerly 58/60, mdsite 37/42.

**How the pilot went:** three rounds. Pilot attempt 2 (2026-12-12) led to harder subjects (D-048) and the switch to Qwen4 (D-047). The first re-pilot night was lost to a launcher hang (K-035), the second lost two runs to a copy abandoned by that hang and a Windows update. Its smoke exposed the large-step weakness at 32k (K-036), which led to the window-scaled reply budget, the thinking budget sent to the server, and cut-off notices (D-058), then the PO's choice of one shared thinking budget for every arm (D-059) and trimmed W2 apps (D-057). Re-pilot 3 (2026-12-14/15) ran on the final settings, and one Arm R run was repeated under the raised token cap.

**Decisions this sprint:** D-045 to D-062 (`docs/DECISIONS.md`).

**Known issues:** resolved K-020, K-024, K-026, K-029, K-030, K-031, K-032, K-034, K-035, K-010 (by PB-061); mitigated K-025 (now required in CI; first checked when the PR runs CI), K-028, K-036 (one step larger than the room left can still end a run); partly resolved K-033 (whether to bound the total pinned user content is the PO's open question); open K-037 (the server does not reproduce a run from its seed, so results are noisier than fixed seeds suggest).

**Verification (2026-12-16):** `cargo fmt --check` and `clippy -D warnings` clean (rustc 1.100.1, msvc). Rust: 289 core unit, 12 agent-loop, 36 provider-contract, 2 soak, 34 experiment-runner unit, 2 dry-run, and 17 mock tests pass. Frontend: typecheck, lint, format, 48 tests, and build pass.

**Still open**

- The two manual checks above (S6-10, S6-17).
- The PO's review, then the pull request into `main` (K-025's CI result comes with it).
- K-033's open question.

**Outcome (proposed):** PB-020, PB-058, PB-059, PB-060, and PB-054 accepted. PB-022 accepted once the PO sees the "Context compacted" note in the app, and PB-061 once the PO has looked at Tidewater in the app. Sprint 6 closes when its pull request merges.

**Next (Sprint 7, needs the PO's authorization):** folding and its tools (PB-021) to build Arm C, then the scored EXP-1 runs (PB-044) on the frozen design: about 32 h of model time. Before the first scored night, the reused Arm R records go into the scored output folder under the scored plan's run names (`freeze.md` §6).

**Retrospective**

- *Went well:* one pipeline and one policy type served the product chat and every arm; fault-injection and property tests caught the rollback cases before live runs did; the live runs found real defects (empty replies, cut-off writes, the fixed tail, port exhaustion) that the mock did not.
- *Did not go well:* two nights of model time were lost to the harness, not the model: a launcher whose background part had only been parse-checked (K-035), and an abandoned copy left behind after killing the hung runner. The pilot was repeated twice because settings changed after it ran.
- *Try next:* dry-run every launcher's background path on the mock before a night; clean the copy root whenever a runner is stopped by hand; settle model settings before a pilot, so one pilot round is enough.
