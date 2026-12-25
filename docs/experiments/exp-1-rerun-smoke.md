# EXP-1 re-run: smoke runs (B-015)

**Status:** the four unscored runs were made on 2026-12-24, from `8c17354` (0.8.0), in 3 h 52 min with scoring. They were approved by the user the same day.
Records: `Catalysta-pilot\out-rerun-smoke` on the user's PC. They check whether the Sprint 09 fixes work live. One run per arm says nothing about which arm is better (K-037).

## Verdict

By the table in the [Sprint 10 plan](../scrum/sprints/sprint-10.md) ("If the smoke runs go badly"), the re-run can **go on to the build**: all four runs finished, no request
went over the limit, no compaction used the fallback, and no run compacted on three steps in a row (at most two). Two observations are left, below.

## Results

Each cell: smoke run / EXP-1's run of the same block.

| Measure | ledgerly C | ledgerly A | t3 C | t3 A |
| --- | --- | --- | --- | --- |
| Score | 24 of 30 / 1 of 30 | 27 of 30 / 30 of 30 | fail / pass | fail / fail |
| Stop | time cap / time cap | completed / time cap | time cap / time cap | time cap / time cap |
| Steps | 251 / 79 | 135 / 99 | 82 / 101 | 62 / 95 |
| Compactions | 6 / 17 | 19 / 27 | 3 / 11 | 17 / 20 |
| Compactions per 100 steps | 2.4 / 21.5 | 14.1 / 27.3 | 3.7 / 10.9 | 27.4 / 21.1 |
| Longest row of steps with a compaction | 1 / 5 | 2 / 10 | 1 / 4 | 2 / 6 |
| Mean request size after a compaction, of the input budget | 50% / 75% | 60% / 71% | 54% / 70% | 60% / 64% |
| Compactions that used the fallback | 0 / 1 | 0 / 0 | 0 / 0 | 0 / 0 |
| Compaction summaries valid on the first reply | 6 of 6 / 15 of 17 | 19 of 19 / 26 of 27 | 3 of 3 / 10 of 11 | 17 of 17 / 19 of 20 |
| Fold summaries valid on the first reply | 3 of 4 / 4 of 5 | – | 3 of 4 / 2 of 5 | – |
| Appends, writes cut off | 4, 1 / not counted | 3, 0 / not counted | 0, 0 / not counted | 0, 0 / not counted |
| Early requirements kept | 4 of 4 / 0 of 4 | 4 of 4 / 4 of 4 | – | – |
| Over-limit requests, lost items, hidden-material flags | 0, 0, 0 | 0, 0, 0 | 0, 0, 0 | 0, 0, 0 |

## What the runs show

- **The fixes work live.** All 45 compactions had a valid summary on the first reply, all 25 in ledgerly had a "Work in progress" section that names the file being written, and append mode was used seven times.
- **Fold summaries are still open.** 6 of 8 were valid on the first reply (75%; `AC-EX-6` needs 80%). Eight say little; the build check adds more, and the two are judged together. One was trimmed for length and one left out an unresolved error.
- **Arm A still goes in circles.** In ledgerly it read parts of one file 62 times without an edit (steps 23 to 68, 15 compactions), then recovered. In t3 it only read for 49 steps and never built its change. In t3 it also compacted more often than in EXP-1. No run deleted its work, as in K-041. Arm A is the baseline, and the same fixes apply to it (K-056).
- **ledgerly C was stuck for a while for another reason.** Its script never called its main function; it probed the file from step 14 to 121 before it saw why, and the first compaction came at step 73. The small steps of that stretch lower its compaction rate, so 2.4 looks better than it is.
- **t3 C failed on a test that it had written itself.** The hidden test passed, and all tests that existed before passed as far as they ran; the oracle stops at the first failing suite (K-057).

## Build check (B-023, 2026-12-24)

Arm C once each on four used-up EXP-1 subjects, from the re-run's first build (`00cc9d7`, `catalysta-exp.exe` SHA-256 `d1ce53eb…a5fa`), unscored, 3 h 16 min.

| Measure | t1-export | t2-env-scrub | t6-move-copy | mdsite |
| --- | --- | --- | --- | --- |
| Score | pass | pass | fail | 21 of 21 |
| Steps, minutes | 60, 40 | 60, 37 | 42, 40 | 400, 72 |
| Compactions (all valid on the first reply), fallbacks | 0, 0 | 1, 0 | 3, 0 | 6, 0 |
| Fold summaries valid on the first reply | 4 of 5 | 4 of 5 | 1 of 2 | 3 of 4 |
| Trimmed for length | 1 | 1 | 1 | 0 |
| Over-limit requests, lost items, hidden-material flags | 0, 0, 0 | 0, 0, 0 | 0, 0, 0 | 0, 0, 0 |

- **Fold summaries:** 12 of 16 here and 6 of 8 in the smoke runs make 18 of 24, or 75%. That is under the plan's 80%, so the user decides before the pilot (K-058).
- **Recall of facts read in files:** 4 of 7, all 4 that were still in the context (K-059).
- **t6** ended at its time cap with code that did not compile. **mdsite** checked one escaping bug again and again from step 18 to 329 before it fixed it.
- The model server reported a shortage of graphics memory once, at the start; the retry worked.
