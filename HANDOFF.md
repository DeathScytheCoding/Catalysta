# Handoff

_Last updated: 2026-12-24 · Tool: Claude Code · Branch: sprint/09-exp-1-remediation_

Rewritten at the end of every working session, so the next session (in any tool) can carry on.
History lives in the sprint file's checkpoints; this file only says where things stand now.

## Active task

Sprint 09, the EXP-1 remediation sprint ([sprint-09.md](docs/scrum/sprints/sprint-09.md)). All items are done and the review passed; B-015 still waits for its live runs. B-012 found a cause the sprint does not cover: K-048.

## Current state

- Sprint 08 is merged (pull request 13), and so are pull requests 12 (`write_file` append mode) and 14 (K-043). The version is now 0.8.0; after the merge, tag `0.8.0` on the merge commit (no `v`).
- Everything is on `sprint/09-exp-1-remediation`, cut from `main` at `b891f0d`.
- EXP-1's gate is ITERATE (D-071): one remediation sprint, then one re-run. Project memory waits for that.

## In flight

- nothing

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).
- Planting retention needles in later user messages: they are pinned in every arm (K-047).

## Next steps

1. When the user has decided on K-048, build it as a new item if they want it, before the smoke runs.
2. When the smoke runs are done, compare them with EXP-1 (table in `experiments/exp-1-rerun/README.md`) and recommend whether to go on.
3. Then plan the re-run sprint from `docs/experiments/exp-1-rerun-plan.md`: subjects, pilot, threshold check, freeze, runs. The refactor sprint (D-052) still needs an order.

## Waiting on the user

- Merge the Sprint 09 pull request.
- Decide on K-048 (keep decisions made in reasoning across a compaction).
- A go-ahead for B-015's smoke runs.
- Confirm that the 2026-12-21 decision may be D-074 instead of a second D-071.
- Decide when to update the dependencies in K-044 and K-045.

## Useful to know

- EXP-1's model endpoint, its run records and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them. Details: "Resume Here" in [docs/archive/project-context.md](docs/archive/project-context.md).
