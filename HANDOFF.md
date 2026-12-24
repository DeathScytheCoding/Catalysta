# Handoff

_Last updated: 2026-12-24 · Tool: Claude Code · Branch: sprint/09-exp-1-remediation_

Rewritten at the end of every working session, so the next session (in any tool) can carry on.
History lives in the sprint file's checkpoints; this file only says where things stand now.

## Active task

Sprint 09, the EXP-1 remediation sprint ([sprint-09.md](docs/scrum/sprints/sprint-09.md)). The plan is approved (D-081) and B-008 is in progress.

## Current state

- Sprint 08 is merged (pull request 13), and so are pull requests 12 (`write_file` append mode) and 14 (K-043). None of them made a release; the version is 0.7.0.
- Everything is on `sprint/09-exp-1-remediation`, cut from `main` at `b891f0d`.
- EXP-1's gate is ITERATE (D-071): one remediation sprint, then one re-run. Project memory waits for that.

## In flight

- nothing

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).
- Planting retention needles in later user messages: they are pinned in every arm (K-047).

## Next steps

1. Work through B-008 to B-015 in order.
2. After Sprint 09: write the re-run's subjects, pilot, freeze and run. The refactor sprint (D-052) still needs an order.

## Waiting on the user

- Four EXP-1 run folders and `runner.log` for B-012, and later a go-ahead for B-015's smoke runs.
- Confirm that the 2026-12-21 decision may be D-074 instead of a second D-071.
- Decide when to update the dependencies in K-044 and K-045.

## Useful to know

- EXP-1's model endpoint, its run records and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them. Details: "Resume Here" in [docs/archive/project-context.md](docs/archive/project-context.md).
