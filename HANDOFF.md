# Handoff

_Last updated: 2027-01-01 · Tool: Codex · Branch: sprint/10-exp-1-rerun_

Rewritten at the end of every working session, so the next session (in any tool) can carry on.
History lives in the sprint file's checkpoints; this file only says where things stand now.

## Active task

Sprint 10, the EXP-1 re-run ([sprint-10.md](docs/scrum/sprints/sprint-10.md)). Approved on 2026-12-24 (D-090). B-020 to B-022 are written and checked on Linux and Windows; the hidden half is on the user's PC, committed there as `e2b5525`. No run starts without the user's go-ahead.

## Current state

- Sprint 09 is merged (pull request 15, `8c17354`, version 0.8.0). The tag `0.8.0` is not pushed yet.
- EXP-1's gate is ITERATE (D-071). The re-run is the only one allowed. Project memory waits for it.

- The unscored 64k folding task check finished December 31 at 02:32 PC time on build `6ce1fc5`. Arms B and C solved 4 of 5 tasks each. Arm C used 3 full compactions against B's 9, used 99% of B's tokens, and produced valid folds on the first reply 22 of 24 times. It met the preset rule. The ambiguous t12 check could change the verdict to open. [Run report](docs/experiments/exp-1-rerun-pilot.md#run-1-the-tasks-folding-wins-by-the-rule-2026-12-30-1750-to-2026-12-31-0232-pc-time)

## In flight

- The folding check at 64k. Run 2 (apps) said nothing about folding and had a fault in its app check (K-073, fixed in the plans). Its repeat (`run-folding-check.ps1 -Part Apps -Round 2`, build `6ce1fc5`) is on
  the user's PC. After it: apply the rules of the [report](docs/experiments/exp-1-rerun-pilot.md). Arm A on the tasks (up to 5 hours 45 minutes) still needs the user's release of the PC.
- Merge `main` (Sprint 12 and the move to Jira) while the runner is idle. Track the remaining pilot work in [CAT-26](https://deathscythecoding.atlassian.net/browse/CAT-26).

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).
- Planting retention needles in later user messages: they are pinned in every arm (K-047).

## Next steps

1. Pilot round 2 admitted four tasks and no app ([report](docs/experiments/exp-1-rerun-pilot.md)). The user wants the harness fixed first, then the whole experiment again (D-098). Everything piloted so far is now development material.
2. The fresh subjects (B-034: six tasks, three apps) are written and lie in `Catalysta-exp1-hidden/exp-1-rerun` on the user's PC, their public half in `public-r3`. All are checked on Windows (committed there as `f8e0919`). Publish the public half only when the fixes' final commit is fixed.
3. The harness check passed on tasks and failed on apps (2026-12-28). The user chose to test folding on development subjects at 64k before anything else.
4. Review the app check and Arm A comparison before deciding the window, win rule and apps. The scored rerun follows the fresh-subject pilot, the approved freeze ([CAT-46](https://deathscythecoding.atlassian.net/browse/CAT-46)), and the user's go-ahead for each scored night ([CAT-47](https://deathscythecoding.atlassian.net/browse/CAT-47)).

## Waiting on the user

- The tag `0.8.0` on `8c17354`.
- Confirm that the 2026-12-21 decision may be D-074 instead of a second D-071.

## Useful to know

- EXP-1's model endpoint, its run records and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them without folder access. Details: "Resume Here" in [docs/archive/project-context.md](docs/archive/project-context.md).
- This repository is public. Hidden suites, needle answers and reference solutions never go into it.
