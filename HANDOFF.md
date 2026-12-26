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

- The pilot (B-023) on the user's PC. Run nothing heavy there.

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).
- Planting retention needles in later user messages: they are pinned in every arm (K-047).

## Next steps

1. Pilot round 1 admitted no candidate ([report](docs/experiments/exp-1-rerun-pilot.md)). Round 2: move the hidden halves of `t7b` to `t12b` and `a3b` to `a5b` to the user's PC, check them there, build from the sprint branch (B-028 changes Arms A to C), and run `run-pilot.ps1 -Stage R2` from `E:\Software Projects\Catalysta-rerun`.
2. Take the first four tasks and two apps that Arm R solves, write `pilot-ad.json`, and run stage AD (approved, D-091). If fewer pass, the user decides.
3. The second Arm C check on used-up subjects (D-093), then the threshold check, the pilot report and the freeze (B-024), which needs the user's approval. Settle K-059 there.

## Waiting on the user

- The tag `0.8.0` on `8c17354`.
- Confirm that the 2026-12-21 decision may be D-074 instead of a second D-071.

## Useful to know

- EXP-1's model endpoint, its run records and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them without folder access. Details: "Resume Here" in [docs/archive/project-context.md](docs/archive/project-context.md).
- This repository is public. Hidden suites, needle answers and reference solutions never go into it.
