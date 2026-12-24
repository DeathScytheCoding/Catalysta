# Sprint 7: Folding and the Experiment (Plan)

| Field | Value |
|---|---|
| Branch | `sprint/sprint-7` (cut from `main` at `493ceea`, the Sprint 6 merge) |
| Sprint | 7 |
| Status | Merged into `main` on 2026-12-23 (PR 11, `34602fe`), tagged `0.7.0` _(added 2026-12-24, Sprint 08)_ |
| State | **Authorized by the PO 2026-12-16 (D-063); S7-Q1 to S7-Q10 approved as recommended (D-064); in progress.** Each feature or fix is built on its own branch and squash-merged into `sprint/sprint-7`; nothing is pushed until the PO approves |
| Sprint Goal | Folding works on the one pipeline: branches found by harness segmentation, replaced by validated structured summaries, and recallable. With folding, Arm C runs, retention probes measure M7, the scored EXP-1 runs finish on the frozen design, and the gate decision is recorded with the PO's confirmation |
| Selected PBIs (D-064) | PB-021 (folding, 13 → **8**), PB-071 (Arm C in the harness, M6, live smoke, **3**, new), PB-072 (retention probes, M7, **3**, new), PB-044 (scored runs, analysis, gate decision, 5), PB-053 (chat tool-call display and safe rendering, 5, pulled forward): **24 points**. Observed velocity: 29 (S2), 34 (S3), 29 (S4), 34 (S5), 35 (S6) |
| Traceability | `MASTER-SPEC.md` CX-1 to CX-4d, CX-5c, CX-6, CX-10, AC-CX-2, AC-CX-3, AC-CX-5 to AC-CX-9, §6.10 (Arm C, needles, M6, M7, AC-EX-1 to AC-EX-7, decision rule, evidence rule), TI-3, TI-10; D-025, D-026, D-027, D-049, D-055, D-059, D-061 |
| Carry-overs | The Arm R records to place in the scored output folder (`freeze.md` §6); M6 and M7, reported as absent until now (`metrics.rs`); K-036 (one step larger than the room left can still end a run), K-037 (the server does not reproduce a run from its seed), K-033's open question (whether to bound total pinned user content) |
| Not in this sprint | Model-declared branch tools (`context_branch_open`/`close`, S7-Q1), promotion to project memory (`CX-4e`, gated with PB-045), the refactor sprint (S8, D-052, starts once the gate decision is recorded), project memory (gated), the context inspector (PB-052), the policy engine (PB-016) |

## Why this sprint

Every EXP-1 arm except C exists, and the subjects are frozen (D-061). Folding is the last piece of context machinery the experiment needs, and it is the feature the product's central claim rests on. Model time remains the critical path (D-025): 48 scored runs at about 32 to 39 hours, four to five nights plus one in reserve (`freeze.md` §8). The sprint therefore builds folding and the probes first, checks Arm C live once, amends the freeze for the parts that did not exist when it was written (Arm C's settings, the runner build, the probe method), and then runs the nights. The sprint's exit is the gate decision (§6.10 decision rule), which decides whether project memory is built and how folding ships.

```text
after each step (CX-10 batch)
        │
        ▼
 Tier-1 rules (b)–(h) ──▶ segmentation (H1–H4) ──▶ closed branch worth folding? ── no ─▶ view
                           opens / closes branches        │ yes (eager: always; savings ≥ 800, ratio ≤ 0.25)
                                                          ▼
                                       summarizer request through the guard (CX-4b, chunked if large)
                                       validate (CX-4c) ── fail ─▶ retry once ── fail ─▶ deterministic digest
                                                          │
                                                          ▼
                                       `fold` operation + summary item, one transaction ─▶ view
before each request: pressure ladder (CX-6): L1 also folds smaller closed branches, L2 closes stale open ones, L3 compacts
```

## Proposed design (for PO review)

**Branches are operations, like everything else (`CX-1` to `CX-3`).** Three new operation kinds: `branch_open` (label, source, start item), `branch_close` (outcome: `resolved`, `abandoned`, `failed`, `superseded`; end item), and `fold` (the branch's items are replaced in the view by one `summary` item). The ledger's `branch_id` column, unused until now, records membership for items appended while a branch is open; nesting goes to depth 3 (a fourth level is not opened, its items stay in the parent). The ledger never changes, so AC-CX-3 stays a property test, extended to random sequences that include folds. A folded branch is recallable with `context_recall` through its summary's handle, exactly as compacted items already are (`CX-4d`).

**Harness segmentation (`CX-3` source 2), in steps (S6-Q4).** Applied in the step-end batch, before Tier-1's operations are recorded, so one batch per step still holds (`CX-10`). Heuristics, each unit-tested and individually switchable:

| ID | Opens when | Closes when | Outcome |
|---|---|---|---|
| H1 Exploration burst | 3 or more consecutive steps whose calls are all read-only (`read_file`, `search_text`, `find_files`, `list_dir`, `git_status`, `git_diff`) | The first step with a write, edit, or `run_command` | `resolved` |
| H2 Fix cycle | A `run_command` exits non-zero | The same command (same program and arguments) exits zero | `resolved` |
| H3 Repeated error | The same tool fails on the same target twice | A later call to that tool and target succeeds; or 6 steps pass without one (`abandoned`) | `resolved` / `abandoned` |
| H4 Superseded work | — (retroactive) | Every file a closed branch wrote was later deleted or rewritten in full | `superseded` |

The recency window (last 3 steps) is never folded, and an open branch is never folded. H2 commonly contains H1 or H3, which is where nesting comes from. Defaults are in S7-Q3.

**Folding (`CX-4`, `CX-4a` to `CX-4c`).** A closed branch is folded when it is worthwhile: estimated savings (the branch's current view tokens minus the summary's estimate) at least `min_fold_savings` (800) and summary size at most `max_summary_ratio` (0.25) of the original. Eagerness: `eager` (the default) folds every worthwhile closed branch in the batch that closes it; `balanced` and `lazy` are implemented as settings and tested, but neither the experiment nor the app uses them in this sprint. Summary production follows `CX-4b` without its first source (no model-declared summaries, S7-Q5): a fresh, minimal summarizer request through the guard (`CX-13`), sharing compaction's request builder, with the branch's original items; a branch too large for one request is summarized in chunks and the chunk digests merged (map-reduce). The digest has the `CX-4` fields (goal, outcome, key findings, decisions and why, files read and modified, commands and results, errors and resolution, open issues, facts labeled `confirmed` or `assumed`), extending compaction's `Digest` rather than adding a second type. Validation (`CX-4c`): required fields, every file the branch modified listed (checked against the ledger), unresolved errors recorded, size within cap; one retry, then the deterministic digest built from the ledger. Folds are counted for M6 (count, compression ratio, first-pass validity) and summarizer tokens for M3. A fold event marks the step in the run log.

**The ladder's fold actions (`CX-6`).** These were no-ops until now. Level 1 also folds closed branches below `min_fold_savings` but at least 400 tokens; level 2 closes open branches with no item in the recency window as `superseded` and folds them. Level 3 compaction is unchanged, and summary items from folds are kept verbatim by it, as earlier summaries are.

**Where folding runs.** `ContextPolicy` gets a `folding` setting. Arm C is B plus folding and the ladder's fold actions (§6.10). Whether the desktop chat's product policy gets folding now is S7-Q6.

**Arm C in the harness (PB-071).** `plan::arm("C")` stops refusing; adding C to `plan.json` changes neither block seeds nor block order, only the order of arms within a block (`freeze.md` §2). M6 joins the run metrics and CSV. A five-arm mock dry run covers R, A, B, C, D with complete records. Because folding touches the shared pipeline, a test checks that Arms A, B, and D send the same request sequence on a scripted provider as the frozen runner's commit (`fcd5863`) does, so the build that adds C provably leaves the other arms alone (S7-Q8). One live smoke of Arm C on ledgerly at 32k (80 steps, 45 min, not scored) checks the machinery on the real model before the freeze amendment.

**Retention probes (PB-072, M7, `TI-3`).** Not built yet; every needle file exists in the hidden repository (`needles.json`, 10 per subject, kinds `user_constraint`, `decision`, `incidental`). Proposed method (S7-Q7): **probe offline, after the run**, from the run's own ledger database. For each checkpoint (the middle step and the last step), rebuild the arm's view as it was at that step from ledger plus the operations recorded by then, add one user message listing the run's probes as numbered questions, and send it as a fresh request (same model, settings, and thinking budget). Score each answer by normalized, case-insensitive containment of the needle's `answer`. The probe request is never written to the run's ledger, so probing cannot change the run, and it works for the reused Arm R records too. Two requests per run, about 120 in all: roughly 1 to 2 hours of model time. AC-EX-4's mechanical half ("decisions captured in folded branches ≥ 90% present in summaries", `AC-CX-5`) is checked from the ledger: for every decision needle whose source items were folded, does the summary that replaced them contain the answer. If a checkpoint's view plus the probe message would exceed the input budget, the probe uses the latest earlier step that fits and records which.

**Scored runs (PB-044).** Before night 1: a Decisions Log entry amending the freeze (Arm C's settings, the scored runner's build, the probe method; no threshold changes); the scored runner built once and frozen outside `target/`; the 11 reused Arm R records plus the mdsite r1 re-run placed under the scored plan's run names (`freeze.md` §6); every launcher's background path dry-run on the mock, and the copy root checked empty (Sprint 6 retrospective). Then about 9 hours of whole blocks per night with `--max-hours`, A, B, C, D in each block, only with the PO's go-ahead. An `AC-EX-1` failure is a defect, not an outcome: fix, re-run the affected runs, then decide (§6.10). After the last night: the probe pass, the summary, `docs/experiments/exp-1-results.md` (runs, prompts, suites, thresholds as run counts, Wilson intervals, aborted runs included), the decision rule applied, and a Decisions Log entry for the PO to confirm.

## Plan decisions for the PO

**Approved by the PO 2026-12-16 as recommended (D-064).**

| ID | Question | Recommendation |
|---|---|---|
| S7-Q1 | PB-021 is a 13-point epic (the refinement rule splits 13-point items before pulling them in), and its model-declared branch tools are an enhancement that the spec makes optional per model profile | Re-estimate PB-021 to **8** (branch operations, segmentation, folding with validation and fallback, ladder actions, recall) and split `context_branch_open`/`context_branch_close` with per-profile exposure into **PB-073** (3), **gated** with project memory: under GO-TRUNCATION-FIRST it would not be built at all |
| S7-Q2 | Arm C and retention probes are in no PBI (PB-059 covered A, B, D; M7 was left for "Sprint 7") | New **PB-071** (3): Arm C, M6, the A/B/D request-equality check, five-arm dry run, live smoke. New **PB-072** (3): offline retention probes, scoring, M7, the decision-needle check |
| S7-Q3 | Segmentation defaults the spec leaves open | H1 to H4 as above: exploration burst at 3 read-only steps, H3 abandoned after 6 steps, depth 3; `min_fold_savings` 800, `max_summary_ratio` 0.25 (AC-CX-6's 4:1), summary cap 15% of `InputBudget` as for compaction; recorded in the freeze amendment, changed afterwards only by a Decisions Log entry |
| S7-Q4 | What the summarizer reads | The branch's **original** items (the ledger, not the stubbed view), chunked when they do not fit one request. Better summaries; costs prefill, counted in M3 and bounded by AC-EX-7 |
| S7-Q5 | Should Arm C get the branch tools? | **No.** C is B plus folding and the ladder's fold actions, with the same tool set as B, so C − B (AC-EX-5) measures folding and not an extra tool a 35B-A3B model was never piloted with |
| S7-Q6 | Folding in the desktop chat now, or only in the experiment until the gate? | **Experiment only until the gate.** The chat keeps the product policy from Sprint 6 (B's row). Under GO-TRUNCATION-FIRST model-backed folding becomes opt-in and off by default, so turning it on in chat now could mean turning it off again; after GO-FULL it is one line in `ContextPolicy::product()` |
| S7-Q7 | How to probe retention (M7), which the freeze did not specify | **Offline after each run**, from its ledger, at the middle and last step, with all of a run's probes in one request per checkpoint, scored by containment. It cannot disturb the runs, covers the reused Arm R runs, and costs about 1 to 2 hours. Probing inside the run would change what the arms see and break Arm R's reuse |
| S7-Q8 | The freeze names the runner `bin-scored` (`fcd5863`) for A, B, C, D, but C cannot run on it | One **new scored runner** for all four arms, built after C and the probes land, with the request-equality test showing A, B, D unchanged from `fcd5863`; recorded in the freeze amendment. *Alternative:* start A, B, D tonight on `bin-scored` while C is built (saves about one night), at the cost of whole-block interleaving and the risk that a shared-machinery fix found while building folding puts B and C on different code. Not recommended |
| S7-Q9 | D-026 allows ungated work to be pulled forward while scored runs execute | Pull **PB-053** (5: chat tool-call display and safe rendering) forward from Sprint 9. It touches only the frontend and the chat path, which the frozen runner binary does not use. 24 points in all |
| S7-Q10 | AC-CX-2 (compactions rare), AC-CX-6 (fold efficiency), and AC-CX-8 (steady state) were waiting for folding | Re-run the Sprint 6 soak with folding on and **report** them as measured. They gate the release (§6.2), not the experiment; failures go to `KNOWN_ISSUES.md` and the refactor sprint, not into the frozen design |

## Sprint Backlog

Work in this order; each task builds and passes its tests before the next starts. Nights start only after S7-09 and with the PO's go-ahead; S7-12 runs during the nights.

| ID | Task | PBI | Evidence of done | Status |
|---|---|---|---|---|
| S7-01 | Operations `branch_open`, `branch_close`, `fold`; `branch_id` on items appended in an open branch; depth 3; folded branches rendered as summary items; recall through the summary's handle | PB-021 | Property tests: random sequences with folds keep ledger hashes (AC-CX-3), pinned items always sent (AC-CX-4), no unpaired tool call, every folded item recallable | Done 2026-12-16: `context/branch.rs` (`Branch`, `Status`, `Outcome`, `branches()` computed from operations; `open`, `close`, `fold` constructors that refuse anything outside the lifecycle, depth 3); operation kinds `branch_open`, `branch_close`, `fold`; `ContextOperation.branch_id` (migration 9); view state `Folded` (a fold is recorded with its summary through `append_compaction`, and the summary sits where the first folded item was). Membership is recorded by the branch operations, not the ledger's `branch_id` column, because segmentation decides it after the items exist. The view property test now includes branch and fold operations; tests for the lifecycle in both stores, nesting, ignored out-of-lifecycle operations, fold placement, pinned and dropped items untouched, and recall of a folded item |
| S7-02 | Harness segmentation H1 to H4 in the step-end batch | PB-021 | A unit test per heuristic, including nesting, "never the recency window", and "never an open branch"; a scripted loop run shows the expected branch operations | Done 2026-12-16: `context/segmentation.rs` (`plan`, `SegmentationSettings`, deciders `harness:segment-H1`…`H4`). The unit is a step's work: its assistant items plus the results of its calls (recorded in the next run), so a branch never splits a call from its result; user and system messages, summaries, and usage reports are never members. A new branch is disjoint from every branch or nested in an open one (depth 3); closing a branch closes its open children first ("closed with its parent"). `ContextPolicy.segmentation` and `StepOptions.segmentation` put the operations in the step-end batch before Tier-1's; off in `product()` and Arms R, A, B, D. Tests: one per heuristic (H1 needs three complete read-only steps; H2 nests an H1 and closes it first; H3 resolved and abandoned; H4 only when the steps wrote nothing else), overlap with a closed branch skipped, call/result pairing, product policy off, and `agent_loop::segmentation_opens_and_closes_an_exploration_branch_in_a_run`. The recency window and open branches are folding's rules (S7-03), not segmentation's |
| S7-03 | Folding: worthwhile check, eager/balanced/lazy, summarizer request through the guard (shared with compaction), chunked map-reduce, `CX-4` digest fields, `CX-4c` validation with one retry, deterministic fallback, atomic commit, fold event, M6 counters | PB-021 | Fault-injection tests: summarizer error, invalid digest twice, digest over cap, oversized branch → fallback or chunks, session continues (AC-CX-7, AC-CX-9); success replaces the branch in one transaction | Done 2026-12-16: `context/folding.rs` (`FoldSettings` with `Eagerness`, `candidates`, `FOLD_PROMPT`, `validate`, `unresolved_failures`, `fallback`, `chunks`, `merge`, `fit`, `render`) and `fold_branches`/`fold_one` in the pipeline after the step-end batch (`StepOptions.folding`, `ContextPolicy.folding`, off in `product()`). The summarizer reads originals (compaction's `transcript_of`); a branch that does not fit one request is chunked and the chunk digests merged mechanically; `Digest` gained `goal`, `outcome`, `key_findings`. Each attempt records a `purpose: fold` usage report naming the branch, so a branch is tried once; a fold commits with its summary through `append_compaction` only if it saves `min_fold_savings` and the summary is within the ratio. `TurnEvent::Folded`, `TurnOutcome.folds` (`FoldReport`), and the run report's M6 counters (folds, attempts, fallbacks, first-pass valid, original and summary tokens; summarizer tokens added to M3). A cancellation stops folding without recording the attempt. Tests: 9 in `folding.rs`; in the pipeline, a committed fold (fresh minimal request, summary in the branch's place, hashes kept), a failing summarizer, invalid twice, not worthwhile (recorded, not retried), a branch chunked into requests that each fit, and no folding when off |
| S7-04 | Ladder fold actions at levels 1 and 2; `ContextPolicy.folding`; the product policy unchanged unless S7-Q6 says otherwise | PB-021 | Tests: each level's fold action at its threshold; a view that fits after folding does not compact; `product()` is as decided | Done 2026-12-16: level 1 lowers the savings a fold needs to `folding::PRESSURE_MIN_SAVINGS` (400); level 2 closes open branches that started before the recency window as `superseded` (`segmentation::close_stale`, decider `harness:ladder-L2-stale-branch`, deepest first, members stopping two steps before the window so the closed branch can fold at once) and folds them. Both run at the step end (by the current level) and in `relieve` before the guard refuses, after that level's truncation and before compaction; `relieve` returns its folds into `TurnOutcome.folds`. `product()` leaves segmentation and folding off (D-064(6)). Tests: `close_stale` (deepest first, members, nothing left to close), level 0 vs level 1 on a 500-token branch, level 2 closing and folding an unresolved fix cycle, and a request that fits after folding is sent without compaction |
| S7-05 | Soak with folding on: AC-CX-1 still holds; AC-CX-2, AC-CX-6, AC-CX-8 measured (S7-Q10) | PB-021 | 0 overflows and 0 app-caused truncation warnings across the D-040 matrix; the three measures reported in this plan | Done 2026-12-17, as an **agent soak** (`tests/agent_soak.rs`): the chat soak has no tool calls, so it never forms a branch. A scripted 150-step session (ten-step cycles: four reads, an edit, a failing check, the fix, the passing check, a listing, a re-read) runs through the agent loop against the mock, which rejects any request over its window, at 8k, 16k, and 32k under the product policy with and without folding. Every run completed with 0 rejected requests and 0 summarizer overflows. The 8k-with-folding case runs in every `cargo test`; the full matrix is `--ignored` (about 2.5 min). Results in *Agent soak results* below; AC-CX-2 at 8k and AC-CX-8 at 8k are not met (K-039) |
| S7-06 | Arm C in `catalysta-exp`; M6 in metrics and CSV; A/B/D request-equality test against `fcd5863`; five-arm mock dry run | PB-071 | `tests/dry_run.rs` covers R, A, B, C, D with complete records; the equality test passes | Done 2026-12-16: `plan::arm("C")` is B's policy plus `SegmentationSettings::default()` and `FoldSettings::default()` (tested: C minus those two equals B; no other arm folds). M6 in `RunMetrics` (`m6_folds`, `m6_attempts`, `m6_fallbacks`, `m6_first_pass_valid`, `m6_compression`) and the CSV (`m6_folds` filled; M5's and M6's details appended as new columns); the summary now lists only M7 as not yet available. `tests/dry_run.rs` runs all five arms, plus an Arm C run that folds a three-read exploration on the mock (1 fold, first-pass valid, compression ≥ 4:1, all 9 scripted steps once). **The mock needed two fixes for this**: it chose its scripted step by counting assistant messages, which folding removes, so it now also continues after the highest step named in its own tool-call ids (`call_s{n}_{i}`); and it answers summarizer requests (system prompt starting "You compress" or "You summarize") with a digest that passes validation. **Equivalence (R-045):** `tests/arm_equivalence.rs` runs a deterministic 22-step session per arm (in-process scripted provider, usage counted from the request, the plan's endpoint settings through `profile_for`) and compares every request, messages and options, with golden files recorded by the same test on `fcd5863` in a temporary worktree: Arms A (24 requests, one compaction), B (23, truncation), and D (23, sliding window) are byte-identical to the frozen runner's. The goldens are kept as one fingerprint per request (`tests/golden/`, about 600 bytes each) |
| S7-07 | Retention probes: `catalysta-exp probe` over finished runs, view rebuilt at a step, one request per checkpoint, scoring, M7 in metrics and CSV, the decision-needle-in-summary check | PB-072 | Mock tests: probe requests are never in the run's ledger; scores on scripted answers; a run whose last view is full probes the latest step that fits; the reused Arm R records probe end to end on the mock | Done 2026-12-17: `catalysta-exp probe --plan PLAN --out DIR` (`src/probe.rs`): for each finished run without `probes/NAME.json`, rebuilds the request at the middle step and the conversation as it ended, adds one numbered message with every needle's question, sends it with the run's tools, settings, and block seed, and scores each numbered line (case-insensitive; whole words for letter-and-digit answers). A checkpoint that would not pass the guard falls back to the latest earlier step that does; nothing is written to the run's ledger. Needles are `needles.json` beside each subject's suite folder. Each step's usage report now records `sent_items`/`sent_operations`, which rebuild its request exactly; older runs are cut by time. M7 (`m7_retention` at the end, `m7_mid_retention`, and right/total for `user_constraint`, `decision`, `incidental`) is filled by `read_metrics` and written to the CSV (D-066 uses the decision counts). Tests: every request of a deterministic session in all five arms is rebuilt exactly; probing leaves the ledger unchanged; scoring rules; the probe pass on the mock (records unchanged, resumable, M7 filled). **Checked on the reused Arm R runs:** all 1,518 steps of `out-3` rebuilt by time reproduce the raw estimate their usage reports recorded |
| S7-08 | Live smoke of Arm C: ledgerly at 32k, 80 steps, 45 min, then its probes, on the PO's server. Not scored | PB-071 | Run record, fold counts and first-pass validity, probe scores; issues logged | Ready 2026-12-16, waiting for the PO's go-ahead: `experiments/exp-1/smoke-c.json` (the Sprint 6 smoke's plan, `smoke-abd-2.json`, with Arm C only: ledgerly once at 32k, 80 steps, 45 min, seed 20261214) and `run-smoke-c.ps1`, from a release runner frozen in `Catalysta-pilot\bin-smoke-c` (`278d40f`). The launcher's background path was dry-run on the mock with `-DryRun` (completed, exit 0, copy root left empty). **Ran 2026-12-16** (started by the agent on the PO's go-ahead); results in *Arm C smoke results* below. Probe scores follow once S7-07 exists |
| S7-09 | Freeze amendment: Arm C settings, scored runner frozen in `Catalysta-pilot\bin-scored-2`, `plan.json` with C, the probe method; reused Arm R records placed; launchers dry-run on the mock, background path included | PB-044 | Decisions Log entry; `freeze.md` amended with new hashes; the mock dry run of night 1's launcher completes | Done 2026-12-17, confirmed by the PO: `freeze.md` §11 and D-067; D-068 (`AC-EX-4` tolerates 2 wrong user-constraint answers); `plan.json` with arm C; runner `bin-scored-2` = release build of `3dad0d9` (two probe fixes before the build: `block_seed`, found while checking the placed records, and stem-based scoring, found by a live probe check of Arm R's 12 runs, which recalled 120 of 120 needles); `place-arm-r.ps1` placed Arm R's 12 records in `Catalysta-pilot\out-scored` under the new run names; `run-scored-night.ps1 -DryRun` and the probe pass ran on the mock with the frozen runner (exit 0) |
| S7-10 | Scored nights: 48 runs (A, B, C, D × 12 blocks), whole blocks per night, with the PO's go-ahead | PB-044 | Every run record present; M2 at 0 in every arm, or the defect fixed and the affected runs re-run (AC-EX-1) | Ready; the PO starts the nights (2026-12-17): Arm R's 12 records placed in `out-scored`, runner frozen in `bin-scored-2`, `run-scored-night.ps1` dry-run on the mock Done 2026-12-23: five nights (2026-12-18 to 2026-12-23; 8, 16, 8, 12, 4 runs), all 48 records written; 0 overflows, 0 unrecoverable items, 0 ledger integrity failures in every run; one false-positive hidden-material flag (K-043) |
| S7-11 | Probe pass over all 60 runs; summary; `docs/experiments/exp-1-results.md`; decision rule applied; Decisions Log entry for the PO to confirm | PB-044, PB-072 | The results file meets §6.10's evidence rule; the gate decision recorded and confirmed by the PO | In progress 2026-12-17: `catalysta-exp analyze --out DIR` (`src/analyze.rs`) applies `AC-EX-1` to `AC-EX-7` as the freeze's run counts and the decision rule, writing `analysis.json` and `analysis.md` (tables for the results file); it reports INCOMPLETE until every arm has every run. Definitions it fixes are listed in its output (baseline the better of A and D, an unrecoverable state is a guard refusal or failure, solved blocks for `AC-EX-7`). Tested on synthetic designs for each outcome (GO-FULL, GO-TRUNCATION-FIRST, ITERATE, DEFECT, incomplete) and on Arm R's 12 placed records (W1 6 of 8, W2 95 of 102, matching the freeze). It runs after the nights, so it is not part of the frozen runner. Waiting for the scored nights Done 2026-12-23 (D-071 confirmed by the PO): probes over all 60 runs (current build, about 45 minutes), `catalysta-exp analyze`, [`docs/experiments/exp-1-results.md`](../../experiments/exp-1-results.md) written; decision rule **ITERATE**, proposed as D-071 with a remediation focus and the re-run's design problems |
| S7-12 | (If S7-Q9) PB-053: collapsible tool calls and results in chat, sanitized markdown, no remote resources, Unicode tricks flagged | PB-053 | Frontend tests per rendering rule; the injection corpus's rendering cases | Done 2026-12-17: tool calls and results attached to the reply that made them when a conversation is resumed (`messagesFromItems`), shown as collapsed rows (name, target, done/failed/no result) that open to the arguments and result (`chat/ToolCalls.tsx`); hidden Unicode (invisible, bidi overrides, tag characters) shown as `⟦U+XXXX⟧` with a notice, in replies, tool arguments, results, and link destinations (`chat/unicode.ts`); links show their destination and open only after a click and a confirm, through a new `open_link` command that accepts `http`, `https`, and `mailto` only and refuses hidden or control characters (`src-tauri/src/links.rs`); `file:` and `javascript:` links are never clickable (react-markdown strips them). The live chat still offers no tools (PB-016), so tool rows appear in resumed conversations that hold tool items. Tests: 7 new frontend tests and a Rust test of the link rules; frontend typecheck, lint, format, 55 tests, and build green; checked by eye on the mock backend (tool rows, expanded result, hidden-character notice, link confirm). There is no injection corpus yet (`PI-10`, PB-016); the cases above stand in |
| S7-13 | Docs: `PROJECT_CONTEXT.md`, `DECISIONS.md`, `KNOWN_ISSUES.md`, `DYNAMIC-SCRUM.md`, `MASTER-SPEC.md` (if the gate changes scope), this plan and its Sprint Review | All | Docs match the code and the decision | In progress 2026-12-17: `PROJECT_CONTEXT.md` (Sprint 7 layout and resume point), `DECISIONS.md` (D-063 to D-067), `KNOWN_ISSUES.md` (K-038, K-039), `DYNAMIC-SCRUM.md` (statuses, change log), `MASTER-SPEC.md` (`AC-EX-4` note) and this plan match the code; the Sprint Review is drafted below; the results, the gate decision, and the review's outcome follow the nights |

## Arm C smoke results (S7-08, 2026-12-16)

`run-smoke-c.ps1` from `bin-smoke-c` (`278d40f`), ledgerly at 32,768 tokens (input budget 22,118), into `Catalysta-pilot\out-smoke-c`. Not scored. The job exited 0.

| Arm | Stop | Score | Steps | Wall clock | Tokens | p95 U | Compactions | Folds (first-pass valid) | Compression | Re-reads of elided files |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| C (this smoke) | wall clock (45 min) | 0/30 | 66 | 45 min | 1.04 M | 0.85 | 10 | 7 (3) | 7.8 : 1 | 31 |
| B (Sprint 6 smoke 2) | step cap (80) | 0/30 | 80 | 27 min | 1.12 M | 0.81 | 2 | — | — | 7 |
| A (Sprint 6 smoke 2) | guard refused | 0/30 | 76 | 30 min | 1.19 M | 0.83 | 10 | — | — | 18 |

- **Safety held:** 0 server overflows, 0 truncation warnings, 0 defect events, 0 unrecoverable items (M10), no hidden-material flags. Scores say nothing at 80 steps (Arm R needs 153–242).
- **Folding works mechanically:** 7 branches folded (3 H4 superseded writes, 2 H1 explorations, 1 H2 fix cycle, 1 closed by ladder level 2), every fold committed, 7.8 : 1 compression.
- **Defect 1, fold summaries too long:** 4 of 7 folds fell back to the deterministic digest, every time because the summary exceeded its cap (151–243 tokens; the model wrote 387–570, then 242–316 on retry). The cap is the smaller of 15% of the budget and 25% of the branch's original, and the fold prompt never states it. First-pass validity 3/7 (43%) against AC-EX-6's 80%.
- **Defect 2, compaction thrash from immortal summaries:** from step 57 C compacted on every step (57, 59–66), each time replacing 4 items with a 250–570-token digest. Summaries, from folds and from compactions, are kept verbatim and never compacted again, so they accumulate until the window holds little else and each compaction frees almost nothing. The mechanism is compaction's (PB-022), shared with Arms A and B; folding adds more summaries, so C reached it sooner than B. Arm A's 10 compactions in Sprint 6's smoke may be the same pattern.
- **Thrash:** 31 re-reads of elided files (B: 7), 0 recalls; the model re-reads rather than recalls.

**Fixes (2026-12-17):** defect 1, the fold prompt now states the summary's cap (`3e4fa46`); defect 2, compaction absorbs every shown summary and carries its content forward (D-065, the PO's option A), with a 30-round test that one summary is ever shown. Arms A and C are re-smoked before the freeze amendment: `smoke-ac.json` and `run-smoke-ac.ps1` from `Catalysta-pilot\bin-smoke-ac` (`fc8dff8`), dry-run on the mock (exit 0); waiting for the model server, which was not answering on 2026-12-17.

## Arm A and C re-smokes (2026-12-17)

**Re-smoke 1** (`run-smoke-ac.ps1`, `bin-smoke-ac` = `fc8dff8`, the first D-065 version, in which the model rewrote the carried digest), ledgerly at 32k, 80 steps, 45 min, into `Catalysta-pilot\out-smoke-ac`:

| Arm | Stop | Score | Steps | Compactions | Folds (first-pass valid) | Compression | p95 U | Re-reads | Summarizer completion tokens |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | wall clock (45 min) | 0/30 | 44 | 17 | — | — | 0.85 | 31 | 75,588 |
| C | step cap (80) | **21/30** | 80 | 0 | 1 (1) | 13.5 : 1 | 0.73 | 1 | 3,261 |

- Safety held in both: 0 overflows, 0 defects, 0 unrecoverable items.
- **Fold prompt fix confirmed** on C's one fold (first pass valid); C took a different path from S7-08's run and never needed compaction (K-037 noise).
- **New cost found in A:** absorption worked (one summary shown), but from step 30 A compacted on nearly every step and the model rewrote the carried digest each time at its 3.3k-token cap: 75.6k summarizer completion tokens in 44 steps (about 4,400 per compaction against about 1,100 in Sprint 6's smoke), roughly half the wall clock. D-065 was revised (`d8f6a60`): the model summarizes only the new items and the absorbed summaries are merged in mechanically.

**Re-smoke 2** (`run-smoke-ac.ps1 -Tag -2`, `bin-smoke-ac-2` = `d8f6a60`, D-065 as revised), into `Catalysta-pilot\out-smoke-ac-2`:

| Arm | Stop | Score | Steps | Wall clock | Compactions (first-pass valid) | Summarizer completion tokens per compaction | Folds committed / tried (first-pass valid) | p95 U | Re-reads |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | step cap (80) | 0/30 | 80 | 33 min | 26 (26) | about 1,190 | — | 0.82 | 62 |
| C | step cap (80) | 1/30 | 80 | 34 min | 26 (23; 1 fallback) | about 1,000 | 1 / 3 (3) | 0.87 | 55 |

- **The revision works:** summarizer cost per compaction is back to Sprint 6's level (about 1,100), and A reached 80 steps in 33 min instead of 44 steps in 45 min. One summary is shown at a time; it settles at its cap (about 3.4k tokens, 15% of the budget), with the oldest commands and reads trimmed first.
- **Safety held:** 0 overflows, 0 truncation warnings, 0 defect events, 0 unrecoverable items, no hidden-material flags.
- **Fold summaries:** 3 of 3 valid on the first reply; 2 folds were not worthwhile and were skipped (recorded, not retried).
- **Steady state at 32k:** in this ledgerly path both arms compacted about every third step after step 30, with steps of about 5k tokens against a 22k budget, and re-read elided files often (55-62 re-reads, no recalls). This is the frozen compaction trigger (85%, 4 kept steps) meeting large W2 steps; it is what the scored runs measure, not a defect. Scores at 80 steps say nothing (Arm R needs 150+).
- Decision: build the scored runner from this code (the freeze amendment, D-067).

## Agent soak results (S7-05, 2026-12-17)

`cargo test -p catalysta-core --test agent_soak -- --ignored --nocapture`; thinking off, reply cap 256, mock window enforced.

| Window | Policy | Stop | Steps | Compactions per 100 steps | Folds | Median compression (branches ≥ 2k) | p95 U after step 30 | Rejected requests |
|---|---|---|---:|---:|---:|---:|---:|---:|
| 8,192 | product | completed | 151 | 7.28 | 0 | — | 0.81 | 0 |
| 8,192 | product + folding | completed | 151 | 3.31 | 15 | 51.1 : 1 | 0.82 | 0 |
| 16,384 | product | completed | 151 | 0.66 | 0 | — | 0.73 | 0 |
| 16,384 | product + folding | completed | 151 | 0.00 | 15 | 95.1 : 1 | 0.62 | 0 |
| 32,768 | product | completed | 151 | 0.00 | 0 | — | 0.47 | 0 |
| 32,768 | product + folding | completed | 151 | 0.00 | 15 | 150.5 : 1 | 0.39 | 0 |

- **AC-CX-1:** held in every case (no request over the mock's window).
- **AC-CX-2** (0 full compactions at 32k+, ≤ 1 per 100 turns at 8k): met at 32k; at 8k folding halves compactions (7.28 → 3.31) but stays above 1 per 100 (K-039).
- **AC-CX-6** (median ≥ 4 : 1): met, but the ratios are inflated: the mock's summaries are a fixed few lines however large the branch. The Arm C smoke's 7.8 : 1 on the real model is the better figure.
- **AC-CX-8** (p95 ≤ 75% with eager folding): met at 16k (0.62) and 32k (0.39); not met at 8k (0.82) (K-039).

## Acceptance summary

Sprint 7 is successful when:

1. Branches open and close by harness segmentation, fold into validated summaries or the deterministic fallback, and every folded item is restorable; ledger hashes never change (AC-CX-3, AC-CX-7, AC-CX-9).
2. No request is sent over budget with folding on, in the soak or in any scored run (AC-CX-1, AC-EX-1).
3. Arms R, A, B, C, and D run end to end on the mock; A, B, and D send what they sent on the frozen runner's commit.
4. Retention probes run offline on every arm without touching the runs, and M6 and M7 are reported.
5. The freeze amendment is recorded before the first scored run; all 60 runs (12 reused, 48 new) are recorded, aborted ones included.
6. `docs/experiments/exp-1-results.md` exists, the decision rule is applied, and the PO has confirmed the gate decision in the Decisions Log.
7. `cargo fmt --check`, clippy with `-D warnings`, all Rust tests (after `cargo build --workspace`, K-019), and the frontend gates pass; Sprint 1 to 6 behavior is intact.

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

- ~~Answers to S7-Q1 to S7-Q10.~~ Approved as recommended 2026-12-16 (D-064).
- The PolyStrata server (`qwen4-35b-a3b-ud-q3_k_xl`, D-047) for the Arm C smoke (about 1 hour), then four to five nights of about 9 hours for the scored runs, one more in reserve, and 1 to 2 hours for the probe pass.
- The go-ahead before each scored night (`freeze.md`: no run is started without it).
- Confirmation of the gate decision (§6.10 decision rule), including what it switches on in the desktop chat now that the research roadmap orders EXP-2 before any default-strategy decision (see below).

## Risks

| ID | Risk | Mitigation |
|---|---|---|
| R-043 | Segmentation folds a span the model still needs, and it recalls or re-reads it (thrash) | Recency window, never folding open branches, recall holds and hysteresis (`CX-5c`); M8 counted; the smoke (S7-08) checks before the freeze amendment |
| R-044 | Eager folding's summarizer requests inflate C's tokens past AC-EX-7 or slow its runs into the wall-clock cap | `min_fold_savings`, the ratio cap, chunking only when needed; the smoke measures fold cost per step before the nights |
| R-045 | Building folding changes shared machinery, so A, B, or D no longer match the frozen design | The request-equality test against `fcd5863` (S7-06); one runner build for all four arms (S7-Q8) |
| R-046 | Nights are lost to the harness rather than the model (Sprint 6 lost two) | Dry-run every launcher's background path on the mock; clean the copy root after any manual stop; one reserve night |
| R-047 | An AC-EX-1 defect forces re-runs after some nights | Fix, re-run only the affected runs (§6.10), using the reserve night; report to the PO if it recurs |
| R-048 | Run-to-run noise (K-037) hides real differences between arms | Accepted by the design (only large effects count, Wilson intervals reported); paired blocks; noted in the results |
| R-049 | Offline probes at a rebuilt view differ from what the model would have answered mid-run | The view is rebuilt from the same ledger and operations, so the request is the same one the run would have sent with the probe added; recorded as the method in the freeze amendment |

## Research roadmap merged from `main` (2026-12-18)

The PO approved two docs-only changes on `main` during the sprint (PRs 9 and 10): the research roadmap (RX-1 to RX-8, EXP-2 to EXP-6, Compact-Bench) and the core benchmark suite with release reporting (CompAct-Bench, BFCL, LongMemEval-V2, RX-9). They were merged into `sprint/sprint-7` on 2026-12-18 and are D-069 and D-070 here.

- **No change to Sprint 7's scope, points or scored runs.** Every new item (PB-074 to PB-086) is unscheduled and starts after EXP-1. The roadmap forbids putting its behaviour into any EXP-1 arm, which the frozen runner (`bin-scored-2`, `3dad0d9`) already guarantees: the merge touched no code.
- **IDs renumbered** (Decisions Log note): `main`'s D-063 and D-064 are D-069 and D-070, its PB-071 to PB-083 are PB-074 to PB-086, and this sprint's gated branch-tools item, approved as PB-070 (a number D-055 had already used), is PB-073. This sprint's D-063 to D-068, PB-071 and PB-072 keep their numbers, which its commits and the freeze cite.
- **For the gate decision (S7-11):** `DYNAMIC-SCRUM.md` §5.2d orders EXP-2 before any default-strategy decision, and RX-2 keeps the product default until measured results and a recorded decision support a change. The proposal will therefore state separately (1) the gate outcome under §6.10's rule and (2) what, if anything, it changes in the desktop chat's policy (S7-Q6), leaving the choice of compaction strategy to EXP-2.
- D-065's mechanical merge of absorbed summaries is part of Arm A's compaction in EXP-1, not RX-1's typed execution state, and is not evidence for RX-1/RX-2.
- The release-reporting policy (`docs/experiments/benchmark-reporting.md`) covers external suites; EXP-1's results stay in `docs/experiments/exp-1-results.md` and do not go in the README's benchmark table.

## Sprint Review (2026-12-23)

**State:** on `sprint/sprint-7`, nothing pushed; `main`'s PRs 9 and 10 merged in on 2026-12-18. All 60 scored runs and their probes are complete; the results are in [`docs/experiments/exp-1-results.md`](../../experiments/exp-1-results.md) and the decision rule gives **ITERATE**, confirmed by the PO (D-071).

**Increment so far:** PB-021 (8, folding), PB-071 (3, Arm C), PB-072 (3, retention probes), PB-053 (5, safe chat rendering): 19 of the sprint's 24 points, all in review. PB-044 (5, scored runs, analysis, gate decision) is done: 24 of 24 points.

**Sprint Goal:** folding works on the one pipeline (met); Arm C runs (met: mock and three live smokes); retention probes measure M7 (met: live check on Arm R's 12 runs); the scored runs finish and the gate decision is recorded (met: ITERATE, D-071).

**Acceptance criteria**

| # | Criterion | Finding |
|---|---|---|
| 1 | Branches by segmentation, validated folds or fallback, every folded item restorable, hashes unchanged | Met (S7-01 to S7-04 tests; live smokes: 0 unrecoverable items) |
| 2 | No request over budget with folding on (AC-CX-1, AC-EX-1) | Met: agent soak, every smoke, and all 60 scored runs (AC-EX-1 passes) |
| 3 | R, A, B, C, D end to end on the mock; A, B, D as on the frozen commit | Met; B and D byte-identical to `fcd5863`, A differs by the D-065 prompt sentence only |
| 4 | Probes offline without touching runs; M6 and M7 reported | Met |
| 5 | Freeze amendment before the first scored run; all 60 runs recorded | Met (D-067 confirmed before night 1; 60 records, none aborted) |
| 6 | Results file, decision rule, PO's confirmation | Met (ITERATE, D-071, confirmed 2026-12-23) |
| 7 | fmt, clippy, Rust tests, frontend gates; Sprint 1-6 behavior intact | Met (2026-12-17) |

**Found and fixed this sprint:** fold summaries over an unstated cap; compaction thrash from summaries kept forever (D-065), then the model rewriting the carried digest on every compaction (D-065 revised); the mock replaying old script steps after a fold; probes reading the block seed under the wrong name; probe scoring that missed word forms; a load-sensitive process-tree test (K-038).

**Decided 2026-12-17:** D-067 confirmed; `AC-EX-4` relaxed to 54 of 56 (D-068); the PO starts the scored nights. **EXP-1 outcome (2026-12-23):** `AC-EX-1`, `AC-EX-4`, `AC-EX-7` pass; `AC-EX-2`, `AC-EX-3`, `AC-EX-5`, `AC-EX-6` fail; B in C's place fails `AC-EX-2` and `AC-EX-3`; ITERATE. Logged from the runs: K-040 (fold summaries rejected for length), K-041 (compaction loses the plan and thrashes), K-042 (no piecewise file writes; PO's direction and an append-mode recommendation), K-043 (hidden-material prefix false positive). **PO decisions 2026-12-23:** D-071 confirmed with its remediation focus; the sprint approved for push and pull request. **Open for the PO:** the re-run's design problems (D-071) and the order of the remediation and refactor sprints after Sprint 08 (the dev-standards migration); K-039 and K-033.

**Retrospective (so far)**

- *Went well:* live smokes and the live probe check found five defects the mock could not, each before any scored run; the A/B/D equivalence test made shared-machinery changes safe to judge.
- *Did not go well:* two of D-065's three versions reached the server before their cost showed; my first count of decision needles was wrong (checked one file, generalized), caught before it was committed.
- *Try next:* check every claim about frozen data against all files before proposing; estimate model-side cost (tokens generated per step) of any summarizer change before a smoke.
- *From the scored runs:* check, before freezing, that every threshold is reachable on the chosen subjects (`AC-EX-2`'s W2 margin was not) and that every probe can discriminate between arms (retention could not); trace any single collapsed run before reading an arm's total.
