# Handoff

_Last updated: 2026-12-24T03:40-05:00 · Tool: Claude Code · Branch: sprint/08-standards-migration_

Rewritten at the end of every working session, so the next session (in any tool) can carry on.
History lives in the sprint file's checkpoints; this file only says where things stand now.

## Active task

Sprint 08, the dev-standards v1.3.1 migration ([sprint-08.md](docs/scrum/sprints/sprint-08.md)). All seven items are done and the review passed.

## Current state

- Everything is on `sprint/08-standards-migration`. The pull request into `main` is for the user to merge, with a merge commit. No release: the manifests now say 0.7.0, matching the existing tag.
- Tags are `0.1.0` to `0.7.0`, without a `v` (D-075).
- EXP-1's gate is ITERATE (D-071): one remediation sprint, then one re-run. Project memory waits for that.

## In flight

- nothing

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).

## Next steps

1. After the merge, set Sprint 08's status to `Merged` in the next sprint's plan and move the checked items to Done.
2. Plan the next sprint. The EXP-1 remediation sprint and the refactor sprint (D-052) both need the user's authorization and an order.

## Waiting on the user

- Merge the Sprint 08 pull request.
- Confirm that the 2026-12-21 decision may be D-074 instead of a second D-071.
- Decide the order of the remediation and refactor sprints, and the re-run design questions in D-071.
- Decide when to update the dependencies in K-044 and K-045.

## Useful to know

- EXP-1's model endpoint and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them. Details: "Resume Here" in [docs/archive/project-context.md](docs/archive/project-context.md).
