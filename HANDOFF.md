# Handoff

_Last updated: 2026-12-24 · Tool: Claude Code · Branch: sprint/10-exp-1-rerun_

Rewritten at the end of every working session, so the next session (in any tool) can carry on.
History lives in the sprint file's checkpoints; this file only says where things stand now.

## Active task

Sprint 10, the EXP-1 re-run ([sprint-10.md](docs/scrum/sprints/sprint-10.md)). Approved on 2026-12-24 (D-090). B-020 to B-022 are written and checked on Linux and Windows; the hidden half is on the user's PC, committed there as `e2b5525`. No run starts without the user's go-ahead.

## Current state

- Sprint 09 is merged (pull request 15, `8c17354`, version 0.8.0). The tag `0.8.0` is not pushed yet.
- EXP-1's gate is ITERATE (D-071). The re-run is the only one allowed. Project memory waits for it.

## In flight

- The folding check at 64k. Run 1 (tasks) is over: folding wins by the rule, narrowly ([report](docs/experiments/exp-1-rerun-pilot.md)). Next: run 2 with the apps (`run-folding-check.ps1 -Part Apps`), and Arm A on the tasks. Both
  wait for the user to release the PC. `main` (Sprint 12, and the move of the backlog to Jira) has to be merged in while no run is going.

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).
- Planting retention needles in later user messages: they are pinned in every arm (K-047).

## Next steps

1. Pilot round 2 admitted four tasks and no app ([report](docs/experiments/exp-1-rerun-pilot.md)). The user wants the harness fixed first, then the whole experiment again (D-098). Everything piloted so far is now development material.
2. The fresh subjects (B-034: six tasks, three apps) are written and lie in `Catalysta-exp1-hidden/exp-1-rerun` on the user's PC, their public half in `public-r3`. All are checked on Windows (committed there as `f8e0919`). Publish the public half only when the fixes' final commit is fixed.
3. The harness check passed on tasks and failed on apps (2026-12-28). The user chose to test folding on development subjects at 64k before anything else.
4. If folding shows a gain: decide on the window (64k), the win rule and the apps, then the new pilot on the fresh subjects and the freeze (B-024). If not: recommend stopping.

## Waiting on the user

- The tag `0.8.0` on `8c17354`.
- Confirm that the 2026-12-21 decision may be D-074 instead of a second D-071.

## Useful to know

- EXP-1's model endpoint, its run records and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them without folder access. Details: "Resume Here" in [docs/archive/project-context.md](docs/archive/project-context.md).
- This repository is public. Hidden suites, needle answers and reference solutions never go into it.
