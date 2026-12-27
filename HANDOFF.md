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

- The user's PC: Windows checks of the six new tasks and of K-067's fix, then the harness thread's trial of a reminder (B-038), then Sprint 11's replay of summaries. One job at a time.

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).
- Planting retention needles in later user messages: they are pinned in every arm (K-047).

## Next steps

1. Pilot round 2 admitted four tasks and no app ([report](docs/experiments/exp-1-rerun-pilot.md)). The user wants the harness fixed first, then the whole experiment again (D-098). Everything piloted so far is now development material.
2. The fresh subjects (B-034: six tasks, three apps) are written and lie in `Catalysta-exp1-hidden/exp-1-rerun` on the user's PC, their public half in `public-r3`. Still to do there: check the six tasks on Windows (the apps are checked; committed there as `f8e0919`). Publish the public half only when the fixes' final commit is fixed.
3. Merge the final commit with Sprint 11's prompts and the harness fixes, build once, then the harness check with the 128k window on development subjects (plan, section 3). No small-window arm runs before it passes.
4. New pilot: Arm R on the fresh subjects, then the second Arm C check with Arm A beside it, then Arms A and D. Then the threshold check, K-059 and the freeze (B-024), which needs the user's approval.

## Waiting on the user

- The tag `0.8.0` on `8c17354`.
- Confirm that the 2026-12-21 decision may be D-074 instead of a second D-071.

## Useful to know

- EXP-1's model endpoint, its run records and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them without folder access. Details: "Resume Here" in [docs/archive/project-context.md](docs/archive/project-context.md).
- This repository is public. Hidden suites, needle answers and reference solutions never go into it.
