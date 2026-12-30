# Handoff

_Last updated: 2026-12-30 · Tool: Claude Code · Branch: claude/project-thread-oxi7z9_

Update this file through the project-handoff skill when meaningful work finishes or pauses.
History lives in the sprint file's checkpoints; this file only says where things stand now.

## Active task

Sprint 12, the upgrade to dev-standards v1.5.0 ([sprint-12.md](scrum/sprints/sprint-12.md)), approved as D-120. B-080 to B-083 are built; the pull request into `main` waits for the user.

Sprints 10 and 11 (EXP-1 re-run, prompts) go on at the same time on `sprint/10-exp-1-rerun`, with their own version of this file. When that branch merges `main`,
keep its text under this file's new place, `docs/HANDOFF.md`.

## Current state

- `main` is at 0.8.0 (Sprint 09, pull request 15), tagged `0.8.0`, plus pull requests 16 and 17. Sprint 12 makes no release.
- All checks pass on Linux through `scripts/ci/check.sh`, the desktop crate included. The Windows checks run in the pull request.
- The security audits report new advisories in dependencies this sprint did not touch (K-076).

## In flight

- nothing

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).

## Next steps

1. The user merges the pull request, then switches on "Automatically delete head branches" (B-083).
2. Sprint 10 merges `main` into its branch once its runs allow. IDs B-080 to B-083, D-120 to D-122, K-075 and K-076 are taken here.
3. The next sprint plan sets Sprint 12's status to `Merged` and takes up K-076.

## Waiting on the user

- Merge the Sprint 12 pull request.
- The checks listed in the board's Verify table.

## Useful to know

- EXP-1's model endpoint, its run records and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them without folder access. Details: "Resume Here" in [archive/project-context.md](archive/project-context.md).
- This repository is public. Hidden suites, needle answers and reference solutions never go into it.
