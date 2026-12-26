# EXP-1 re-run: design

**Status:** design approved with the Sprint 09 plan (D-081, S09-Q7 to S09-Q9), amended with the Sprint 10 plan (D-090). Nothing is frozen, no subject is written, and no run has been made.
The freeze, with final numbers, needs its own approval, and so does every night of runs.

Spec §6.10 allows one re-run after ITERATE (D-071). This file says how it is set up. What it does not mention stays as in EXP-1's
[`freeze.md`](../../experiments/exp-1/freeze.md).

## 1. What each outcome leads to

| Outcome | Condition (§6.10) | What follows |
| --- | --- | --- |
| GO-FULL | `AC-EX-2` to `AC-EX-7` pass | Project memory is built, and folding ships as designed |
| GO-TRUNCATION-FIRST | Arm B passes `AC-EX-2` and `AC-EX-3` in C's place, and `AC-EX-5` fails | Truncation ships as the core, folding is opt-in, and project memory is built |
| NO-GO | Neither of the above | Project memory is not built, and context work stops beyond the safety guarantees. There is no second re-run |

An `AC-EX-1` failure is a defect: it is fixed and the affected runs are repeated before the table is applied.

## 2. What changes from EXP-1

| Part | EXP-1 | Re-run | Why |
| --- | --- | --- | --- |
| Subjects | 4 Catalysta tasks, 2 apps | at least 4 new tasks and 2 new apps | §6.10 asks for fresh subjects |
| Admission | Arm R solves half its pilot runs | the rule in section 3 | two W2 thresholds were out of reach (K-047) |
| Thresholds | `AC-EX-1` to `AC-EX-7` | the same, none weakened | S09-Q7 |
| Repeats | 2 | 3, final number at the freeze | two repeats show only very large differences |
| Arm R | reused pilot runs | run fresh | runs of different builds must not be mixed (D-080) |
| Task oracle | any failing test fails the run | the hidden test and the tests that exist at the pinned commit (D-092) | §6.10 speaks of the existing suite (K-057) |
| Runner | `3dad0d9` | one release build after Sprint 09, for all five arms | B-008 to B-011 change compaction, folds and `write_file` |
| System prompt | `exp-1/system.md` | [`exp-1-rerun/system.md`](../../experiments/exp-1-rerun/system.md) | names append mode (K-042) |
| Needles | in the opening prompt | user constraints in the prompt, the rest in files and command output (D-090) | user messages are pinned in every arm (K-047) |
| App start | empty repository | repository with a short notes folder and a reference file (D-090) | the needles need a place outside the prompt, and the app has to strain a small window |

The compaction fixes also apply to Arms A and B. The baseline is therefore a sound compacting agent, not one with a known fault.

## 3. Admission rule

Fixed before the pilot, and applied to pilot runs of Arms R, A and D that are **never** scored.

| | Arm R | Arms A and D, each |
| --- | --- | --- |
| W1 | solves at least 50% of its runs of the task | solves at most 60% of its runs over all tasks |
| W2 | passes at least 85% of the app's requirements | passes at most 75% of the app's requirements |

A subject that fails is replaced or made larger, and piloted again. The results file states this rule, because choosing subjects on which the
baseline does badly favours Arm C.

**Added by D-090:** `AC-EX-2` may not need more than Arm R's projected score. The check fails when it does.

**The check.** `catalysta-exp thresholds --plan PLAN --out PILOT_DIR` (or `--scores FILE`) turns each threshold into a count from the pilot's
scores, compares it with the most that can be scored, applies the rule above, and exits with an error if anything fails. The freeze includes
its output. On EXP-1's own numbers ([`exp-1-scores.json`](../../experiments/exp-1-rerun/exp-1-scores.json)) it reports `AC-EX-2` (111 of 102)
and `AC-EX-5` (108 of 102) on W2.

**Restart (D-098, 2026-12-26).** After round 2 the user chose to fix the harness first and then to run the experiment again from the pilot.

| Set | Subjects | Used for |
| --- | --- | --- |
| Development | everything piloted so far, and EXP-1's subjects | finding causes and trying fixes; never scored |
| Judged | new ones, as hard as the `b` versions | the new pilot, then the scored runs |

- The judged subjects are written without knowledge of the fixes, and stay outside this repository until the fixes' final commit is fixed. After that commit neither side changes
  because of the other; a defect in a subject or a suite is corrected and reported.
- As hard means: 20 requirements per app with a prompt and reference files of the same length as `a3b` to `a5b`, and per task a change in at least three files in two directories.
- Order: the fixes and Sprint 11's prompts in one commit, one build, **the harness check**, the new pilot with Arm R, the second Arm C check with Arm A beside it, the pilot with Arms A and D,
  the threshold check and the freeze. No arm with a small window runs before Arm R has passed the first two steps: the user finds it unfair to test folding and
  compaction on a harness that does not yet produce good code reasonably efficiently (2026-12-26).

**The harness check.** Arm R (128k) on the development subjects: `a3b`, `a4b` and `a5b`, and `t7b` to `t12b`, twice each, with round 2's caps. The harness is good enough when all of these hold:

| | Measure | Needed | Round 2 |
| --- | --- | --- | --- |
| Quality | Apps that pass 17 of 20 requirements on average | at least 2 of 3 | 0 of 3 |
| Quality | Task runs solved | at least 9 of 12 | 6 of 12, with the corrected checks |
| Efficiency | Runs that go 30 steps or more without a changed file while the work is unfinished | at most 1 of 18 | at least 2 of the 3 app runs |
| Efficiency | Runs that end by themselves, not at a time, step or context limit | at least 14 of 18 | not yet counted |
| Yardstick | The same model in an established coding agent, on at least one of the apps | Catalysta passes as many requirements and takes at most 25% longer | not run |

The yardstick tells whether the harness or the model is the limit. If the other agent fails too, the harness is not the only cause, and the user hears that first.

**The prompt size test** (asked for by the user, 2026-12-26). Small, Medium and Large system prompts with the 128k window, on `a3b`, `a4b` and `a5b`; everything else is the same.
Launcher: `run-prompt-size.ps1`; it needs `prompt-size/system-small.md`, `-medium.md` and `-large.md`.

| Step | Runs | Time at most | Goes on when |
| --- | --- | --- | --- |
| 1 | each prompt once per app: 9 | 11.5 h, about 8 to 10 h expected | a longer prompt passes at least 3 requirements more per app on average than Small, or gets an app to 17 of 20 that Small does not |
| 2 | the same again: 9 more | 11.5 h | |

If step 1 shows no such lead, Small stays and step 2 is dropped. One run per app is a screen, not a proof: single runs of the same app have differed by 5 of 21 requirements in EXP-1.
Small's runs also count for the harness check when they come from the same build. Medium and Large name tools that do not exist yet (D-096), so the test judges the versions without those parts.

- **Points to stop at.** The user wants to be told as soon as the work makes no headway or would show nothing special (2026-12-26). Before any scored night, the results go to
  the user with a plain recommendation if one of these holds:
  1. The harness check fails after the fixes, or it passes and another agent does clearly better with the same model.
  2. The new pilot with Arm R admits fewer than four tasks or two apps: the fixes helped only on the subjects they were tried on.
  3. Arm C does no better than Arm A in the second Arm C check, or Arms A and D do about as well as Arm R, so that a small window needs no special help.

  These are few runs, so they can show a missing effect only roughly; the report says so.
- The new pilot has one round. If it admits fewer than four tasks or two apps, the user decides on its evidence.

If no app passes the rule after two rounds, the choice between a different bar and stopping goes to the user. A different bar would be a
weakened threshold and needs its own decision.

A hidden test may check only what the prompt states, or what a reference file named by the prompt states (D-090). EXP-1's REQ-21 test for ledgerly assumed that `transactions` is a list, which the prompt
does not say, and failed a run for it (results §4.5). Each new suite is checked line by line against its prompt.

## 4. Needle rule

- _D-090, 2026-12-24:_ user-constraint needles stand in the prompt. The next two points hold for the other needles, at least six of the ten.
- A needle is a fact in a file the agent has to read early, or in the output of a command the task tells it to run.
- It is not repeated in the prompt, and it is not the kind of thing a hidden test checks.
- It is scored at a checkpoint only if the run had read its source before then. The others are reported as not seen.
- At least 10 per subject, as in §6.10: user constraints, decisions and incidental facts.
- Before the freeze, a pilot run of Arm A must have lost at least one needle from its context. If none is ever lost, the probes cannot
  tell the arms apart.

## 5. Size and cost

- Five arms, 4 tasks and 2 apps, 3 repeats: 60 W1 and 30 W2 runs.
- Caps start from EXP-1's: 40 minutes and 200 steps (W1), 75 minutes and 400 steps (W2). Eleven of EXP-1's sixteen 32k app runs ended at a
  cap, so larger apps may need a longer W2 cap. The pilot decides, before the freeze.
- EXP-1's 60 runs took 39 hours. At the same caps, 90 runs take about 59 to 68 hours: 7 to 8 nights of 9 hours, and one in reserve.
- The pilot comes first: Arms R, A and D, 2 runs per task and 1 per app, about 14 to 18 hours.

## 6. Order of work

1. The smoke runs of Sprint 09 (B-015) show that the fixes work live.
2. Write the new subjects, their hidden suites and needles. Hidden material stays outside this repository.
3. Pilot, then the threshold check.
4. Freeze: subjects, seeds, caps, repeats, runner build and file hashes, approved by the user.
5. Scored nights, each with the user's go-ahead, then the probes, the analysis and the gate decision.
