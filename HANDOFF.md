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

- The dependency update for K-044 and K-045, in its own thread: pull request 16, open. It may use B-017 to B-019, D-083 to D-089 and K-049 to K-054.

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).
- Planting retention needles in later user messages: they are pinned in every arm (K-047).

## Next steps

1. The smoke runs are done and judged: go on ([report](docs/experiments/exp-1-rerun-smoke.md)).
2. After pull request 16 is merged: merge `main` into the sprint branch, run `build.ps1`, then the build check and the pilot, with the user's go-ahead.
3. Settle K-057 (which tests a task's oracle counts) before the pilot.

## Waiting on the user

- A go-ahead for the build check and the pilot, and the decision on K-057.
- Merge of pull request 16 before the build.
- The tag `0.8.0` on `8c17354`.
- Confirm that the 2026-12-21 decision may be D-074 instead of a second D-071.

## Useful to know

- EXP-1's model endpoint, its run records and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them without folder access. Details: "Resume Here" in [docs/archive/project-context.md](docs/archive/project-context.md).
- This repository is public. Hidden suites, needle answers and reference solutions never go into it.
