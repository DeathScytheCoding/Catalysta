# Sprint 09: EXP-1 Remediation

| Field | Value |
| --- | --- |
| Status | Merged (2026-12-24, `8c17354`); Released once the tag `0.8.0` is pushed |
| Branch | `sprint/09-exp-1-remediation`, cut from `main` at `b891f0d` |
| Planned | 2026-12-24 |
| Approved | 2026-12-24 (D-081), S09-Q1 to S09-Q10 as recommended |
| Review passed | 2026-12-24 |
| Version | 0.7.0 → 0.8.0 |
| Points | planned 25, 28 since 2026-12-24 with B-016 (capacity 26: Sprints 6 to 8 completed 35, 24 and 20); completed: 28 |
| Sprint goal | At a 32k window, compaction keeps the plan and the work in progress and leaves room to work, fold summaries are no longer rejected for small overshoots, and the EXP-1 re-run has a design in which every threshold can be reached and every probe can tell the arms apart |
| Traceability | D-071 (ITERATE and its confirmed focus); spec §6.10; `CX-4c`, `CX-7`, `CX-13`; `AC-EX-2` to `AC-EX-6`; K-040, K-041, K-042, K-047 |
| Carried in | Retro action from Sprints 7 and 8: check that every threshold is reachable and every probe can discriminate before freezing (B-013, B-014). From Sprint 8: the user decides when to update the dependencies in K-044 and K-045 (still open, not in this sprint) |
| Not in this sprint | Writing the re-run's new tasks and apps, its pilot, freeze and scored runs (S09-Q1); K-044 and K-045; the refactor sprint (D-052); typed execution state and other compaction strategies (PB-074 to PB-076, which belong to EXP-2); project memory (gated); turning folding on in the app |

## Why this sprint

EXP-1 ended in ITERATE. Spec §6.10 allows one remediation sprint and then one re-run. If the re-run does not reach a GO row, the rule gives NO-GO: project memory is not built and context work stops beyond the safety guarantees. The fixes and the re-run's design therefore both have to be right before any model time is spent.

## What the planning found

Checked on 2026-12-24 against the code at `b891f0d` and the results file. The run records are on the user's machine and were not read.

1. **The summarizer request can be impossible to shrink.** `compaction::transcript_of` caps each item's text, but the heading of a tool result repeats the call's arguments without a cap. For `write_file` that is the whole file. In a throwaway test with three 300-line writes, lowering the item cap from 1,500 to 93 tokens only took the transcript from 13,998 to 10,272 tokens. This is the likely cause of the "request did not fit" fallback in K-041.
2. **A good summary is thrown away for a missing file name.** `compaction::validate` rejects a digest that leaves out a changed file, although the next step (`absorb`) adds every changed file from the ledger anyway.
3. **The fallback looks for intent in the wrong place.** It keeps the first line of the last assistant text among the replaced items. Many steps are tool calls with no text, so that line can be old. Nothing in it says which files were being written.
4. **Compaction has no target.** It triggers above 85% of the input budget and accepts any result that fits in 100%, so it can fire again on the next step. EXP-1's rates per 100 steps were A 15.3, B 14.9 and C 6.2 overall, and B reached 29.6 on the apps. The carried summary is already capped at 15% of the budget; the missing piece is room after the compaction.
5. **The fold retry already states the overshoot**, so that candidate from K-040 is done. A function that trims a digest to its cap (`folding::fit`) also exists, but it runs only after validation has rejected the reply.
6. **All four of Arm C's lost early requirements come from one run**, ledgerly r0, the K-041 collapse (0 of 4). Its other three app runs kept every one. Arm B lost three, all in mdsite r1, a run with 45 compactions in 125 steps.
7. **Two W2 bars could not be reached in EXP-1, not one.** Besides `AC-EX-2` (111 of 102), `AC-EX-5` needed B's 97 + 11 = 108 of 102. It could only pass through W1, where one run decides it.
8. **Planting needles in later user messages would not help.** Results §5 suggests it, but every user message is pinned in every arm (`CX-9`), and neither compaction nor the sliding window may remove one. Needles have to sit in content that context management can remove: files and command output.

## Plan decisions for the user

| ID | Question | Recommendation |
| --- | --- | --- |
| S09-Q1 | Does this sprint include the re-run? | No. This sprint fixes the problems and settles the design. The next one writes the new subjects, pilots them, freezes and runs. Refactoring can go on beside the re-run's nights, because the runs use a frozen build, as long as no heavy build runs on the same machine at the time |
| S09-Q2 | How is the lost plan fixed (K-041)? | Four small changes: cap the arguments in the summarizer's transcript; fill in missing changed files from the ledger instead of rejecting the digest; add a "Work in progress" section built from the ledger (files written since the last summary, the last command and its result, the latest non-empty assistant text); drop that section last when trimming. The full typed state of PB-074 stays in EXP-2 |
| S09-Q3 | How is the repeated compaction fixed (K-041)? | Give compaction a target of 70% of the input budget, the figure the sliding window already uses. It keeps fewer recent steps (down to two) and then trims the carried summary to reach it. If 70% cannot be reached, it accepts what fits, as today |
| S09-Q4 | How are length rejections fixed (K-040)? | Ask for 75% of the real cap, and trim a reply that is at most 25% over instead of asking again. **`AC-EX-6` stays strict:** a trimmed summary still counts as failing on the first reply, so the threshold is not weakened |
| S09-Q5 | How is large-file writing finished (K-042)? | Name append mode in a new system prompt for the re-run, the same for every arm, and count appends and cut-off writes in the run records. No app prompt yet, because the app has none |
| S09-Q6 | Do the early-requirement regressions need their own fix? | No. C's are the K-041 collapse. Review the four affected runs to confirm it, and add a fix only if a trace shows another cause. This needs four run folders from your machine (see "Needed from you") |
| S09-Q7 | How do the re-run's thresholds become reachable? | Keep every threshold as written and choose subjects that leave room. A subject is admitted only if, in the pilot, Arm R solves it (W1: at least half its runs; W2: at least 85% of requirements) and Arms A and D leave room (W1: each solves at most 60% of runs over all tasks; W2: each passes at most 75% of requirements). Pilot runs are never reused as scored runs. The alternative is a lower bar, which would be a weakened threshold |
| S09-Q8 | Where do the retention needles go? | In files the agent has to read early, and in command output. For the apps this means starting from a repository that holds a short notes file instead of an empty one, which changes a sentence of spec §6.10. A needle is scored only if the run actually read it |
| S09-Q9 | Which arms and how many repeats? | All five arms from one new build, with no reused runs (D-080 forbids mixing), and three repeats. The compaction fixes also improve Arms A and B, which keeps the comparison fair. **Cost:** EXP-1's 60 runs took 39 hours, so 90 runs at the same caps take about 59 to 68 hours, or 7 to 8 nights of 9 hours, and more if larger apps need a longer cap. The final number is set at the freeze |
| S09-Q10 | Is there a live check before the re-run is designed around these fixes? | Yes: four unscored runs on your machine, Arms A and C on ledgerly r0 and t3 r0, at most about 4 hours. Both subjects are used up for scoring, so nothing is spoiled. It starts only when you say so |

On S09-Q9: if C and R truly solve 85% of W1 tasks and A and D 50%, the W1 part of `AC-EX-2` passes about 61% of the time with two repeats and 79% with three (binomial estimate, four tasks, independent runs).

## Items

Work in this order. Status is tracked on `KANBAN.md`; this table records what proves each item is done.

| ID | Title | Type | Points | Branch | Evidence of done |
| --- | --- | --- | --- | --- | --- |
| B-008 | Plan loss during compaction | fix | 5 | `fix/plan-loss-during-compaction` | Tests for the capped transcript, the completed file list, the carried section and the rebuilt-from-drafts session; 335 core tests and both context soaks pass on Linux |
| B-009 | Repeated compaction under pressure | fix | 3 | `fix/repeated-compaction-under-pressure` | A scripted 32k session with large steps compacted on every step before and on every third step now, each time to at most 70%; both context soaks pass with zero overflows |
| B-010 | Fold summary length rejections | fix | 3 | `fix/fold-summary-length-rejections` | Tests for the size asked for, the 25% limit, the trimming order and a trimmed fold with no second request; both context soaks pass; Arm A's recorded requests renewed after the test ran on Linux with its Windows guard lifted, Arms B and D unchanged |
| B-011 | Large-file write guidance | feat | 2 | `feat/large-file-write-guidance` | `exp-1-rerun/system.md` differs from EXP-1's in one line; a test counts one append and one cut-off write |
| B-012 | Early-requirement regression review | docs | 2 | `docs/early-requirement-regression-review` | Four runs traced in [results §4.5](../../experiments/exp-1-results.md): two were ordinary bugs unrelated to context, one a test the prompt does not support, and one (B mdsite r1) lost its repairs to compaction. K-041's count of fallbacks is corrected. **New cause, not covered by this sprint: K-048** |
| B-013 | Experiment threshold check | feat | 3 | `feat/experiment-threshold-check` | `catalysta-exp thresholds` on EXP-1's scores reports `AC-EX-2` (111 of 102) and `AC-EX-5` (108 of 102) on W2 and exits with an error; four tests; the design is in `exp-1-rerun-plan.md` |
| B-014 | Retention needles in files | feat | 5 | `feat/retention-needles-in-files` | The same session under Arms R and D: the needle in a file stays in R's context and leaves D's, and an unread needle is not scored; older probe records are tallied as before |
| B-015 | Remediation smoke runs | test | 2 | `test/remediation-smoke-runs` | Prepared: `smoke.json` and `run-smoke.ps1`; the four runs finish on the mock on Linux with stand-in suites. The live runs were made on 2026-12-24 and are reported in [exp-1-rerun-smoke.md](../../experiments/exp-1-rerun-smoke.md) |
| B-016 | Decisions lost from reasoning | fix | 3 | `fix/decisions-lost-from-reasoning` | Test of a repair decided only in a long reasoning. Replayed on mdsite r1's ledger: both error classes in 15 of 45 summarizer inputs (4 before), and the lost repair present at step 74. Arms B and D unchanged; Arm A differs in its compaction prompt only |

_2026-12-24: B-016 added at the user's decision (D-082), after B-012 found K-048._

## Acceptance criteria

### B-008 Plan loss during compaction

- [x] Tool-call arguments in the summarizer's transcript are capped with the item, for compaction and for folds; a test with three 300-line `write_file` calls fits a 32k budget's summarizer request, and fails without the fix
- [x] A compaction digest that leaves out a changed file is accepted with the file added from the ledger; other validation failures are still rejected
- [x] Every compaction summary, model-written or fallback, has a "Work in progress" section taken from the ledger: files written since the last summary, the last command and its result, and the latest non-empty assistant text
- [x] The section survives being absorbed by a later compaction, where it is replaced by the newer one, and is the last thing trimming removes
- [x] A scripted version of ledgerly r0 (one file being rebuilt from two drafts, then compacted through the fallback) names the drafts and the target file in the next request
- [x] `CX-4c` and `CX-7` in the spec describe the new behaviour

### B-009 Repeated compaction under pressure

- [x] After a committed compaction the request is at or below 70% of the input budget whenever keeping two recent steps allows it; the target is a setting
- [x] When the target cannot be reached, a result that fits is still committed; nothing over budget is ever sent
- [x] A scripted session with large steps that compacts on nearly every step today has at least three steps between compactions
- [x] The context soaks still pass with zero overflows

### B-010 Fold summary length rejections

- [x] The fold and compaction prompts ask for 75% of the cap; validation still uses the real cap
- [x] A reply at most 25% over the cap and otherwise valid is trimmed and used without a second request; a longer one gets the one retry
- [x] Trimming removes commands and files read before key findings and decisions, and never changed files or unresolved errors while anything else is left
- [x] A trimmed summary is not counted as valid on the first reply (`AC-EX-6`); trims are counted separately in the run report

### B-011 Large-file write guidance

- [x] `experiments/exp-1-rerun/system.md` tells the model to write a large file in blocks with `mode: "append"`; EXP-1's frozen `system.md` is unchanged
- [x] The run metrics count append writes and writes cut off at the output limit

### B-012 Early-requirement regression review

- [x] For C ledgerly r0, B mdsite r1, D ledgerly r1 and D mdsite r0: which early requirement failed, the step at which it was lost, and the cause, each with a reference to the run's ledger or log
- [x] The reason for each of ledgerly r0's seven fallbacks _(2026-12-24: there was one, not seven; results §4.5)_
- [x] The findings are a dated addition to the results file; no verdict or score changes
- [x] A cause that B-008 to B-011 do not cover is reported to the user before anything is built for it

### B-013 Experiment threshold check

- [x] `catalysta-exp` has a command that takes a plan and pilot scores and lists, for each `AC-EX-*` count, the number needed and the most that can be scored
- [x] It exits with an error when a threshold cannot be reached; run on EXP-1's numbers it reports `AC-EX-2` and `AC-EX-5` on W2
- [x] It applies S09-Q7's admission rule to each subject
- [x] `docs/experiments/exp-1-rerun-plan.md` holds the re-run's design: arms, repeats, caps, admission rule, needle rule, nights and what each outcome leads to

### B-014 Retention needles in files

- [x] A plan can give an app a starting folder, copied into the empty repository before the run
- [x] A needle can name the file or command that holds it, and is scored only if the run's ledger shows that it was read before the checkpoint; the rest are reported as not seen
- [x] The analysis reports retention over the needles seen, per arm, and existing EXP-1 records give the same result as before
- [x] On a scripted session, a needle in a file is absent from the context of an arm that dropped it and present in Arm R's
- [x] Spec §6.10 says where needles are planted and that an app may start from a repository with notes

### B-015 Remediation smoke runs

- [x] A plan and a launcher for the four runs, tested on the mock, with the exact command for the user
- [x] The results next to the same blocks in EXP-1: compactions per 100 steps (then: ledgerly r0 A 27.3, C 21.5; t3 r0 A 21.1, C 10.9), fallbacks and their reasons, first-reply validity, appends and cut-off writes
- [x] Zero over-limit requests
- [x] Four runs cannot prove an improvement, so the report says what they show and recommends whether to go on to the re-run

### B-016 Decisions lost from reasoning

- [x] The summarizer sees the end of the reasoning behind each replaced reply, and only of those; it shrinks with the other items
- [x] It is asked to list faults found and changes decided but not made
- [x] The work-in-progress section carries the end of the latest reasoning, also when the fallback is used
- [x] Reasoning still never enters the working context, and folding is unchanged
- [x] On the stored ledger of mdsite r1, the repair lost at step 74 reaches the summarizer

## Needed from you

| What | For | When |
| --- | --- | --- |
| Approval of this plan and answers to S09-Q1 to S09-Q10 | everything | now |
| The folders of four runs from `Catalysta-pilot\out-scored\runs` (C ledgerly r0, B mdsite r1, D ledgerly r1, D mdsite r0) and `runner.log` | B-012 | during the sprint |
| Your go-ahead and up to about 4 hours of the model server | B-015 | after B-008 to B-011 |

## Risks and dependencies

| Risk or dependency | Effect | Plan |
| --- | --- | --- |
| New dependencies | none | |
| The re-run is the only one allowed | A weak design ends in NO-GO | B-013 and B-014 come before any subject is written; B-015 checks the fixes live |
| Choosing subjects on which Arms A and D do badly favours Arm C | The result could be questioned | The rule is fixed before the pilot, scored runs are fresh, and the report states the rule |
| The fixes also make Arm A stronger | C's margin may shrink | Accepted: the comparison should be with a sound baseline |
| `arm_equivalence.rs` runs only on Windows, and Arm A's requests change | Its recorded values must be renewed, which a cloud session cannot do | Renew them on Windows, from CI output or on the user's machine; B and D must not change |
| More room after compaction means fewer recent steps kept | The model may re-read files | Two steps are always kept; re-reads are already counted (M8) and reported in B-015 |
| The run folders do not arrive | B-012 is blocked | It goes to Blocked; the other items do not depend on it |

## Expected version bump

0.7.0 → 0.8.0: the sprint has `feat` items, and `write_file`'s append mode (pull request 12) has been merged without a release. The compaction fixes also reach the desktop chat, which uses the same code.

## Verification commands

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace
cargo test --workspace
cargo audit
cd apps/desktop/frontend
npm run lint
npm run typecheck
npm run format:check
npm test
```

---

## Checkpoints

One row per working session. Keep entries short and factual.

| Date | Done since last checkpoint | Next | Blockers / decisions needed | Goal confidence |
| --- | --- | --- | --- | --- |
| 2026-12-24 | Sprint planned | Waiting for approval | Plan approval, S09-Q1 to S09-Q10 | Not assessed |
| 2026-12-24 | Plan approved (D-081) | B-008 | none | High |
| 2026-12-24 | B-008 to B-011 and B-013 to B-015 done, review and retro written | Pull request, then the run folders (B-012) and the smoke runs (B-015) | Four run folders; go-ahead for the smoke runs | High for the fixes, not yet measured live |
| 2026-12-24 | B-012 done from the run records; two review findings fixed | Decision on K-048, then the smoke runs | K-048; go-ahead for the smoke runs | Medium: K-048 is a cause the fixes do not cover |
| 2026-12-24 | B-016 done | The smoke runs | Go-ahead for the smoke runs | High for the fixes, not yet measured live |

## Review

- **Date:** 2026-12-24
- **Outcome:** Accepted with items left to verify

| Check | Result | Notes |
| --- | --- | --- |
| Acceptance criteria, every item | Pass, except the open boxes | B-015's live results wait for the smoke runs. EXP-1's stored probe records are on the user's machine, so "the same result as before" was checked on a record in the old format |
| Test suite | Pass on Linux | 340 core unit tests, 12 agent loop, 36 provider contract, 56 + 1 experiment, 19 mock and 1 desktop test, and 55 frontend tests. Both context soaks ran after B-008, B-009 and B-010 with zero overflows; later commits change no context code |
| Windows-only tests | Mostly run on Linux | `arm_equivalence.rs`, `probe.rs` and `agent_soak.rs` pass with their Windows guard lifted for the run. `dry_run.rs` needs PowerShell; CI runs it |
| Formatter | Pass | `cargo fmt --all --check`, `npm run format:check` |
| Linter | Pass | clippy with `-D warnings`, `npm run lint`, `npm run typecheck` |
| Full diff read (style, debug code, secrets) | Pass | |
| Security audit | Findings unchanged | `cargo audit`: the 4 of K-044. `npm audit`: the 13 of K-045, development tools only. No dependency changed |
| Branch and commit rules | Pass | The plan commit was first pushed on `claude/project-thread-7wlw8v` |
| README and docs up to date | Pass | The README needed no change |
| KANBAN.md matches reality | Pass | 105 items, each once |
| Checks that could not run here | Listed | The app was not started (K-046), and nothing ran against the real model |

**Effect on EXP-1's record:** none. Compaction, fold prompts and `write_file` now differ from the frozen runner, so new runs must not be mixed with the stored ones.
Arms B and D send the same requests as before in the recorded session. Arm A's differ from its compaction on, only in the size asked for and the new section.

**Soak at 8k (K-039):** 2.65 compactions per 100 steps with folding, 3.31 in Sprint 7. The target of 1 is still missed.

### Problems found and fixed

- the first version of the compaction test taught the calibration a wrong token factor, so it measured nothing; the scripted provider no longer reports usage
- after the pull request opened, its automated review found two faults, both fixed with a test: the summary was trimmed too little when the server counts fewer tokens than the app, and `AC-EX-4` could pass when the baseline had seen no needle
- `AC-EX-4` compared counts of right answers, which would have been unfair once arms see different numbers of needles; it now compares over the needles seen

### Left for the user to verify

- B-013: read [the re-run's design](../../experiments/exp-1-rerun-plan.md)
- B-015: give the go-ahead and run the three commands in [`experiments/exp-1-rerun/README.md`](../../../experiments/exp-1-rerun/README.md)
- B-008, B-011, B-014: the pull request's Windows CI job is green
- B-009, B-010: judged from the smoke runs

### Carried over

- none. B-012 was blocked at first and was finished on this branch once the user connected their machine

## Retrospective

### What worked

- Reading the code before planning: three of the four causes of K-041 were found there, not in the traces
- Lifting the Windows guard to compare recorded requests on Linux, which showed exactly which arm changed and where

### What did not work

- The test for repeated compaction took many attempts, because its budget and calibration were guessed instead of printed first
- The plan asked for "three steps between compactions" without saying for which step sizes. With results of 11% of the budget each, it now compacts on every third step; larger steps will compact more often

- K-041 and the plan repeated "seven fallbacks" from an earlier note; the run's ledger shows one. The traces should have been read before the plan, not after

### Improvement actions

| Action | Owner | Due | Status |
| --- | --- | --- | --- |
| Decide on K-048 before the smoke runs | User | Before B-015 | Done: added as B-016 (D-082) |
| State the workload in any criterion that names a rate | Agent | Next sprint plan | Done 2026-12-24 in the Sprint 10 plan |
| Decide when to update the dependencies in K-044 and K-045 (from Sprint 08) | User | Next sprint plan | Done 2026-12-24: the user chose to update them now, beside the re-run plan |

### Added to LESSONS.md

- which `cfg(windows)` tests also run on Linux
- scripted providers that report usage skew the calibration
- `cargo audit` needs 0.22 or later
