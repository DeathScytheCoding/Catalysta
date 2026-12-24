# Handoff

_Last updated: 2026-12-24 · Tool: Claude Code · Branch: claude/project-thread-38tsap_

Rewritten at the end of every working session, so the next session (in any tool) can carry on.
History lives in the sprint file's checkpoints; this file only says where things stand now.

## Active task

Sprint 10, the EXP-1 re-run ([sprint-10.md](docs/scrum/sprints/sprint-10.md)). It is **planned and waits for the user's approval**. Do not write tasks, apps or code, and start no runs, before that.

## Current state

- Sprint 09 is merged (pull request 15, `8c17354`, version 0.8.0). The tag `0.8.0` is not pushed yet.
- EXP-1's gate is ITERATE (D-071). The re-run is the only one allowed. Project memory waits for it.

## In flight

- The dependency update for K-044 and K-045, in its own thread and pull request. It may use B-017 to B-019, D-083 to D-089 and K-049 to K-054.

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).
- Planting retention needles in later user messages: they are pinned in every arm (K-047).

## Next steps

1. On approval: record D-090, cut `sprint/10-exp-1-rerun` from `main`, bring the plan over, set the status to In progress, and update §6.10 and `docs/experiments/exp-1-rerun-plan.md` for the answers to S10-Q3 to S10-Q6.
2. B-020, B-021 and B-022, which need no model runs.
3. When the smoke runs are done, compare them with EXP-1 (table in `experiments/exp-1-rerun/README.md`) and judge them by the table in the sprint plan.

## Waiting on the user

- Approval of the Sprint 10 plan and answers to S10-Q1 to S10-Q8.
- A go-ahead for B-015's smoke runs.
- The tag `0.8.0` on `8c17354`.
- Confirm that the 2026-12-21 decision may be D-074 instead of a second D-071.

## Useful to know

- EXP-1's model endpoint, its run records and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them without folder access. Details: "Resume Here" in [docs/archive/project-context.md](docs/archive/project-context.md).
- This repository is public. Hidden suites, needle answers and reference solutions never go into it.
