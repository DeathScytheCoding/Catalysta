# EXP-1 re-run: pilot (B-023)

Pilot runs are never scored. Records: `Catalysta-pilot\out-rerun-pilot` (round 1) and `out-rerun-pilot-2` (round 2) on the user's PC.

## Round 1, Arm R (2026-12-25)

15 runs from build `1b2bd86`. **No candidate was admitted:** Arm R solved none of the 12 task runs and reached 0 to 27% of the apps' requirements
(needed: one of two runs per task, 85% per app). No graphics memory errors, warnings or hidden-material flags.

| Task (two runs each) | Steps | Stopped by | How far it got |
| --- | --- | --- | --- |
| t7-fork | 33, 42 | time | all parts written; both runs locked the store's connection twice and hung on it |
| t8-timeline | 58, 43 | time | all parts written; one did not compile, one passed 5 of 6 hidden tests |
| t9-repeat-guard | 59, 58 | time | all parts written; one passed 6 of 7 hidden tests |
| t10-outline | 33, 36 | time | only the first part, never built |
| t11-mock-faults | 71, 63 | full 128k context | the last part not reached |
| t12-ledger-search | 55, 45 | time | the command missing; 2 of 8 and 0 of 8 hidden tests |

| App | Requirements passed | Steps | Stopped by | Main cause |
| --- | --- | --- | --- | --- |
| a3-gridcalc | 7 of 26 | 141 | full 128k context | many separate faults |
| a4-pipesim | 0 of 26 | 201 | full 128k context | the program never calls its main function |
| a5-ticketdesk | 4 of 26 | 310 | full 128k context | changes to tickets are not saved |

In ten of the twelve task runs the 40 minutes ran out; model time was 38 to 99% of them, at about 28 tokens per second.

**Correction (2026-12-26):** one check in t8's hidden suite and one in t9's asked for more than the prompts say, against the design's rule. Both were loosened during
round 2, between two scorings. One of them alone decided t8-timeline's second run, so its result is open (its existing suites never ran). No finished run of
round 2 changes: each of the three that failed on such a check also failed on a clear one or on a different part.

## Changes for round 2

- **Tasks:** t7b to t12b leave out a part each, but still need changes in three files in two directories. t7b warns of the lock that both runs fell for.
  The time cap goes from 40 to 60 minutes; a run that finishes earlier costs no more. The freeze sets the final cap.
- **Apps:** a3b to a5b have 20 requirements in place of 26 (the least that §6.10 allows), and their reference files are shorter. Left out are, among others, row
  operations, dates and lookups (gridcalc), variables, variants, limits, groups and formatting (pipesim), and working time, undo and import (ticketdesk).
- **Order and rules** stay: the first four tasks and two apps that Arm R solves go on. If round 2 does not admit enough, the user decides (design, section 3).

## Round 2, Arm R (2026-12-25 to 2026-12-26)

15 runs from build `368a194`, all with a record. **Four tasks are admitted: t7b, t8b, t11b and t12b. No app is.** Records: `Catalysta-pilot\out-rerun-pilot-2`.
One graphics memory warning (a4b, the run went on); no context overflow, no hidden-material flag, no interrupted run.

| Task (runs r0, r1) | Solved | Why the other run failed |
| --- | --- | --- |
| t7b-fork | 2 of 2 | |
| t8b-timeline | 1 of 2 | r1: 3 of 4 hidden tests; a start time is wrong |
| t9b-repeat-guard | 0 of 2 | 4 of 6 and 5 of 6 hidden tests |
| t10b-outline | 0 of 2 | r0: 2 of 7 hidden tests, last lines and nesting of definitions are wrong. r1: does not compile, because only the core library's tests were run. Both ran out of time |
| t11b-mock-faults | 1 of 2 | r1: 4 of 5 hidden tests; an attribute that the prompt gives (`deny_unknown_fields`) was not copied |
| t12b-ledger-search | 1 of 2 | r1: 5 of 6 hidden tests; the one failed check went beyond the prompt (see the corrections) |

| App | Requirements passed (needed: 17) | Main cause |
| --- | --- | --- |
| a3b-gridcalc | 2 of 20 | built, but with many separate faults; no change after step 34 of 400, one command repeated 112 times |
| a4b-pipesim | 0 of 20 | reads a pipeline file but has no commands and no start of the program; no change after step 44 of 400, 305 slightly different trials of small helpers |
| a5b-ticketdesk | 4 of 20 (5 with the corrected suite) | worked until its time limit; three faults break two requirements each |

Two of the three apps got stuck early and spent the rest of the run without a change, so more time would not have helped them. A guard for identical calls
would have caught a3b, but probably not a4b.

**Corrections (2026-12-26):** four more checks asked for more than the prompts say and were loosened after they had been used: the wording for a bad turn range (t12b),
the form of an argument, the order of links and the time form of the export (a5b). None changes who is admitted: t12b had already been solved in r0,
and a5b stays far below 17.

**Rescored (2026-12-26):** two runs that only such checks had failed were rebuilt from their ledgers on `3a9f1c4` and scored again with the corrected
suites. Both pass all hidden and existing tests: t12b-ledger-search r1 (round 2) and t8-timeline r1 (round 1). The size of each rebuilt change equals the record;
its contents cannot be compared, because the copies are deleted after scoring. The records stay as they are. With the corrected checks, t12b is solved in 2 of 2 runs,
round 2 has 6 solved runs in place of 5, and round 1 has one in place of none. t8 would therefore have been admitted in round 1. Its smaller version t8b is kept,
because it is the one that the current plans use; both met the rule.

**What follows.** Section 3 of the design gives the choice to the user when no app passes after two rounds. The experiment's system prompt also changes before the
freeze (D-097), so the Arm R runs of every admitted subject are repeated on the final build.

## After round 2: the harness fixes (2026-12-26)

Development subjects, never scored. The cause of the stalls and the fixes are in [`2026-12-26-harness-loops.md`](../research/2026-12-26-harness-loops.md).

| Same model, 128k, 75 minutes | a4b-pipesim | a3b-gridcalc |
| --- | --- | --- |
| Round 2 | 0 of 20 | 2 of 20 |
| Proof runs with the fixes (build `8b29533`) | 11 of 20 | 12 of 20 |
| OpenCode, the yardstick | 0 of 20 | not run |

One run each. OpenCode wrote 101,091 tokens in 36 steps and was stopped at the time limit before it wrote the command-line part, so its 0 says nothing about its other code; Catalysta's run
wrote about as much (101,107). Both proof runs were still editing at the limit.

### The prompt size test

Nine runs on build `cffeafe`, 128k, 75 minutes, 2026-12-26 18:14 to 2026-12-27 07:45 (PC time). Records: `Catalysta-pilot\out-prompt-size-small`, `-medium` and `-large`.

| Requirements passed (17 needed) | Small (591 tokens) | Medium (3,211) | Large (5,935) |
| --- | ---: | ---: | ---: |
| a4b-pipesim | 17 | 16 | 17 |
| a3b-gridcalc | 17 | 19 | 9 |
| a5b-ticketdesk | 18 | 19 | 14 |
| Total of 60 | 52 | 54 | 40 |

**Decision by the rule fixed before the test:** no longer prompt leads by 3 requirements per app, and none gets an app to 17 that Small does not. Small stays, and the second round is dropped.

- **Every app reaches the pass mark with Small, for the first time.** It is one run each. The two proof runs had the same code, prompt and limit and reached 11 and 12, so single runs differ by 5 to 6
  requirements. The harness check, with two runs each, has to confirm it.
- No run got stuck: the longest stretch without a changed file was 8 steps, reasoning went on to the last or second last step in every run, and no repeat note was needed.
- Seven of nine runs ended at the time limit, after 91,000 to 104,000 written tokens. The largest prompt was 98,729 tokens.
- Medium's pipesim run lost 3 to 4 minutes to K-067 and may be scored slightly low. The first attempt at it hung for two hours and was started over; its files are in `abandoned-prompt-size-20261226`.
- Medium and Large were tested without the parts on tools that do not exist yet, so this says nothing about them with those tools.

### The harness check

18 runs of Arm R (128k) on build `515f30c`, 2026-12-27 10:52 to 2026-12-28 05:03 (PC time), development subjects, never scored. Records: `Catalysta-pilot\out-harness-check`.
**The tasks pass, the apps do not.**

| Measure (fixed on 2026-12-26) | Needed | Result | |
| --- | --- | --- | --- |
| Apps that average 17 of 20 | 2 of 3 | 0 of 3 | fails |
| Task runs solved | 9 of 12 | 10 of 12 | passes |
| Runs with 30 or more quiet steps | at most 1 of 18 | 0 (longest: 24, reading at the start) | passes |
| Runs that end by themselves | 14 of 18 | 8 of 18 | fails |
| Yardstick, OpenCode on a4b | as many requirements, at most 25% slower | OpenCode 0, Catalysta 10 and 11, both at the limit | passes, one run |

| App | r0 | r1 | Average | With the size test's and the proof runs |
| --- | ---: | ---: | ---: | --- |
| a3b-gridcalc | 17 | 16 | 16.5 | 12, 17, 17, 16 |
| a4b-pipesim | 10 | 11 | 10.5 | 11, 17, 10, 11 |
| a5b-ticketdesk | 12 | 14 | 13.0 | 18, 12, 14 |

- Tasks: t7b, t8b, t9b, t11b and t12b are solved in both runs, t10b in none (5 and 6 of 7 hidden tests).
- Five of six app runs ended at 75 minutes; ticketdesk r1 filled the context (110,625 tokens). The first-round scores of the size test (17, 17, 18) were at the lucky end.
- Repeated reasoning (K-068) appeared in gridcalc r1. No repeat note and no leftover process in any run.

By the plan's first point to stop at, the result went to the user with a recommendation.

**Why the points were lost.** Small faults, not missing parts: with them fixed in scratch copies, all five app results below 17 reach 20 of 20. Nearly every fault breaks a rule that the prompt or a notes file
states. Event lines without their last tab cost 7 requirements in each pipesim run; the exception for a reporter who is also the assignee is missing in both ticketdesk runs.

**Correction (2026-12-28).** Three pipesim checks and one of t10b's went beyond their texts or settled a wording that can be read in two ways. They were loosened after the runs had been seen, so the old
scores stay and the new ones stand beside them. The verdict of the harness check does not change.

| a4b-pipesim | Recorded | Corrected |
| --- | ---: | ---: |
| Harness check r0, r1 | 10, 11 | 13, 12 |
| Size test: Small, Medium, Large | 17, 16, 17 | 20, 18, 19 |
| Proof run | 11 | 13 |

t10b's r1 failed only on such a check (what "at this depth or above" means); it still has to be scored again. The suites of the fresh subjects were read once more for the same kind of fault, and five
checks were loosened before any run was made on them.

### After the harness check

- **The reminder (D-102) failed its trial:** a4b passed 2, 5 and 18 requirements with it, 8.3 on average against 12.3 without. It stays off. The spread is larger than any effect three runs could
  show, and the run with 2 had gone wrong before its first reminder. The gridcalc runs were stopped when the user needed the PC.
- **Next, chosen by the user on 2026-12-28: low instead of high reasoning.** In the first of those runs, about 74,000 of 113,000 written tokens went into thoughts that were cut off at their limit, and
  written tokens are what the apps run out of. The harness check's six app runs are made again on the same build (`515f30c`) with the same seeds and prompts; only the effort differs.
  Rule, fixed before the runs: low goes in if at least 2 of 3 apps average 17 by the corrected checks and the average of all six runs is above high's 14.0 (corrected). Also counted: thoughts cut off at
  the limit, the share of steps with reasoning, and quiet stretches.

**Result of the low effort test** (six runs, build `515f30c`, 2026-12-28 22:56 to 2026-12-29 02:49 PC time; `Catalysta-pilot\out-low-effort`). **The rule is not met:** no app averages 17.

| Corrected checks | High r0, r1 | Low r0, r1 | Low's average |
| --- | ---: | ---: | ---: |
| a4b-pipesim | 13, 12 | 14, 11 | 12.5 |
| a5b-ticketdesk | 12, 14 | 16, 16 | 16.0 |
| a3b-gridcalc | 17, 16 | 19, 13 | 16.0 |
| Average of six | 14.0 | 14.8 | |

- Low took 39 minutes and 41,300 written tokens per run on average, high 75 minutes and 96,600. All six low runs ended by themselves, none of the high ones did. The difference in the score is within the noise.
- Every low run stopped with 1 to 9 requirements missing and time left. No repeated reasoning, no repeat note, no leftover process.
- No further fixes are proposed for the apps. The user has the choice between testing folding on the tasks, smaller apps, and stopping.

### The folding check at 64k (rules fixed on 2026-12-29, before any run)

The user moved the check from 32k to 64k, wants the harness tools (todo list, goal, `attempt_final`) finished first, and set the order: tasks first, then the apps as a second run that can be repeated.
Arm C runs beside Arm B with the same build, tools, prompts and seeds; high reasoning; development subjects, never scored for EXP-1. The two differ only in folding: B truncates, recalls, uses the pressure ladder
and compacts, C does all that and folds. The first version compared C with Arm A (compaction only), where a gain could have come from truncation alone; the user approved the change on 2026-12-29, before any
run. **Arm A runs on the same work only if folding wins**, to show whether the whole context handling beats plain compaction, for up to 5.75 hours more per run.

**Does the work fill 64k?** The input budget at 64k is 51,609 tokens (from a dry run). The largest requests of the harness check at 128k were 71,808 to 110,504 (tasks) and 80,733 to 110,625 (apps), 1.4 to 2.1 times as
much, so one task alone would compact about once. The first run therefore puts several tasks into one conversation.

| | Work | Runs | Time at most |
| --- | --- | --- | --- |
| Run 1, tasks | One conversation with t7b, t8b and t11b (195 minutes), one with t9b and t12b (130 minutes) | 2 per arm, 4 | 11.5 h |
| Run 2, apps | a3b, a4b and a5b, 110 minutes each | 3 per arm, 6 | 11.5 h |
| Run 2 again, if needed | the same with other seeds | 6 | 11.5 h |

**With the harness tools** (D-104 to D-107), in both arms alike: the todo list and `attempt_final`, and one goal for every run: "Every requirement in the request holds, and every rule in the documents
it names." With it go commands that the harness runs itself before each check (D-112 to D-116): for the tasks a build and the unit tests without the long soak tests, for the apps their start command.
The commands are run once on an untouched copy on Windows first, because one that fails there would leave every goal unmet. A run ends when `attempt_final` is accepted; a goal that is unmet, or not shown to be
met, sends the agent back at most five times. When 15% of a run's time is left, the goal is checked once although the agent still works. The time limits are 10 to 15 minutes longer than first planned, because each goal check takes time.

**First, a short step without agent runs:** the goal check judges the final state of recorded runs whose scores are known, so that its errors are known before it steers the runs. 48 checks
(16 results, three tries each) with `catalysta-exp goal-check`, about 2 to 4 hours at the 22 written tokens per second that this PC reached in the app runs, after up to 2 hours of light preparation. When the check counts as unfit is fixed in
the tools' research note. An unfit check is left out of the folding check, in both arms: the goals then keep their commands and lose their words.

**Result of that step (2026-12-30, build `415418a`): the goal check is unfit, so the goals of the folding check keep their commands and lose their words, in both arms.**

| Count of the rule | Result | Unfit from |
| --- | --- | --- |
| Faulty results accepted | 0 of 8 | 3 |
| Correct results refused | 5 of 8 | 2 |
| Refusals of faulty results that name a real fault | 18 of 23 | below half |

- **The test had a flaw of its own:** all five app results that counted as correct break written rules that the hidden suites don't test, so some refusals were right. The three tasks have no known fault; one of
  them was refused. The rule stays as fixed, because changing it after the answers would make it worthless.
- **Weak points of the check:** 6 of 16 cases got different verdicts from the same material; wrong claims stand in at least 12 of 48 answers; 9 of 10 `met` answers came when the thinking ran into its limit; for tasks it
  sees only the changed lines. In both pipesim runs it never named the missing last tab.
- One check read 21,773 tokens, wrote 4,740 and took 228 seconds.
- **For later:** a new test needs correct results that were compared with the reference programs, not only with the suites. "20 of 20" means that the suite passed, not that the app is correct. The rules that the
  suites miss are listed in the check's folder and should be tested in the suites before the freeze.

**What counts as a win** (the user's words: it meets the targets, equals compaction without folding, and does fewer full compactions):

| | Run 1, tasks | Run 2, apps |
| --- | --- | --- |
| Meets the targets | C solves at least 4 of 5 | C averages at least 17 of 20 |
| Equal results | C solves as many as B or more | C's average is at most 1 point below B's |
| Fewer full compactions | C has at most two thirds of B's, all runs added up | the same |
| No hidden price | C uses at most 150% of B's tokens, without the goal reviewer's in both; at least 80% of folds valid on the first reply; no ledger item lost | the same |

- **How full compactions are counted:** `m5_compactions` of each run, which goes up by one each time the older part of the conversation is replaced by one summary. Folds of single branches are not counted there; they are
  reported beside it, because each costs a model call too. Runs differ in length, so compactions per 100 steps are shown as well.
- **The todo list** is kept outside the conversation and sent at the end of every request, in both arms. The prompt time per step is looked at early in run 1, in case this server loses its prompt cache over it (K-070).
- **Also reported for each run** (`metrics.csv`): how it ended (verified, unverified, goal unmet, out of time or tokens, failed), prompt and written tokens apart, the time that summaries and goal checks took, recalls and
  repeated reads of folded content, and severe failures: final work that does not build, or an app below 10 of 20.
- **The check says nothing about folding if B compacts fewer than 4 times in a run's work added up:** the window was then not under pressure.
- **Run 1, other outcomes.** C solves 2 or more fewer than B, or has as many compactions as B or more: no gain, and I recommend stopping. Anything between that and a win: open, and the apps decide.
- **Run 2 is repeated once** when it is neither a win nor clear against folding: C's average 1 to 4 points below B's, or C between two thirds and all of B's compactions, or only the target of 17 is missed
  while the rest holds. It is not repeated after a win, or when C is more than 4 points behind or compacts as often. After the repeat, both rounds are added up and there is no third.

**What these numbers can show.** Fewer compactions can be shown, since each run gives several. "Equal" cannot be proved with five tasks per side: if folding truly solved 60% where compaction solves 80%, it would
still look equal or better in about one of three such runs. The honest wording after a win is "no loss seen". One app has scored from 2 to 18 on the same setup, so an app average can also mislead.

**EXP-1's gate stays as it is.** `AC-EX-2` asks for results 15 points better than the baseline, not for fewer compactions. Whether the user's definition replaces it is a decision for before the freeze.

**Scoring a conversation with several tasks.** Each task's hidden test runs on the final state, one after the other; a task is solved when its test and the tests that existed at the pinned commit pass. The prompt asks
for a commit after each finished change. If the final state does not build, because the run was cut off in the middle of a change, the last commit is scored instead. Checked on Linux with the reference
solutions of all five tasks in one tree each.

#### Run 1, the tasks: folding wins by the rule (2026-12-30 17:50 to 2026-12-31 02:32, PC time)

Build `6ce1fc5`, 4 runs, no runner errors, no leftover processes. Records: `Catalysta-pilot\out-folding-tasks-64k`.

| Part of the rule | B, no folding | C, folding | |
| --- | ---: | ---: | --- |
| C solves at least 4 of 5 | 4 | 4 | holds |
| C solves as many as B or more | 4 | 4 | holds |
| C has at most two thirds of B's full compactions | 9 | 3 | holds |
| C uses at most 150% of B's tokens | 12,371,252 | 12,265,828 | holds (99%) |
| At least 80% of folds valid on the first reply | | 22 of 24 (92%) | holds |
| No ledger item lost | 0 | 0 | holds |
| B compacts at least 4 times | 9 | | holds |

| | chain-2, B | chain-2, C | chain-1, B | chain-1, C |
| --- | ---: | ---: | ---: | ---: |
| Tasks solved | t9 of t9, t12 | t9 of t9, t12 | all of t7, t8, t11 | all of t7, t8, t11 |
| Steps | 129 | 157 | 267 | 221 |
| Minutes | 97.5 | 98.4 | 171.7 | 143.0 |
| Full compactions (per 100 steps) | 3 (2.33) | 1 (0.64) | 6 (2.25) | 2 (0.90) |
| Folds | 0 | 8 | 0 | 14 |
| Minutes spent on summaries | 9.2 | 13.7 | 16.3 | 18.6 |
| Tokens written | 102,851 | 99,940 | 156,746 | 130,717 |

- **All four runs worked through every task and ended with `attempt_final`**, with nothing open in the todo list. The harness tools did what they were built for.
- **Folding is not free:** C spent 32.3 minutes on summaries, B 25.5. C's runs were still shorter in all, 241 against 269 minutes, but that is one run each.
- **The win is thinner than the table looks.** Both arms failed t12 on one point: phrases in a search do not ignore upper and lower case. The prompt says so for words, not for phrases, so the hidden test asks for more than
  the text states. B's program is a consistent reading of the text. C's has a real fault: a phrase with a capital letter is never found. A fair test would probably pass B and fail C, so 5 against 4 tasks, and the rule would then
  read "open", not "win". The recorded result stays, because the test was fixed before the run.
- C read content again 83 times that it had folded, and recalled none of it.
- **What this shows:** two thirds fewer full compactions at the same tokens. It does not show equal results: five tasks are too few, and the one task that decides it is unclear.

What follows by the rules: run 2 with the apps, and Arm A on the same tasks (up to 5.75 hours), because folding won.

#### Run 2, the apps (2027-01-01 to 2027-01-02): it says nothing about folding

Build `6ce1fc5`, 6 runs. Records: `Catalysta-pilot\out-folding-apps-64k`. The first start stopped on 2027-01-01 at 10:15 for an unknown reason; the run it cut off (pipesim, C) was made again in full.

| Requirements passed, of 20 | B, no folding | C, folding |
| --- | ---: | ---: |
| a3b-gridcalc | 0 | 8 |
| a5b-ticketdesk | 15 | 11 |
| a4b-pipesim | 0 | 0 |
| Total of 60 | 15 | 19 |
| Full compactions | 2 | 1 |
| Folds (valid on first reply) | 0 | 13 (20 of 24 attempts) |
| Tokens in total | 7,501,712 | 9,412,995 |

- **By the rules this run says nothing about folding:** B compacted only 2 times in all, fewer than the 4 that the rule needs. All six runs ended at the 110-minute limit, none with `attempt_final`.
- **The three zeros:** the programs never had an entry point. One run never ran its program; two cut or overwrote their own file while rewriting it. No scoring fault, no check beyond the prompt.
- **A fault of the test (K-073):** the goal's command could not fail on such a program, so both pipesim runs were told that it succeeds.
- **Maybe the 64k window:** the programs were read again 22 to 48 times per run, against 2 to 22 in the 128k runs. The build also changed, so the two can't be told apart.

**Repeat.** The user asked to fix what is broken in the test and run it again. The app plans' commands now compare the printed line; nothing else changes. All six runs are made again
(`-Part Apps -Round 2`, other seeds), as the one repeat that the rules allow.
