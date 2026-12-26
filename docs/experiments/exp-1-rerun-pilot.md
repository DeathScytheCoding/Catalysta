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
