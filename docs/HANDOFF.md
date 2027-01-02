# Handoff

_Last updated: 2027-01-02 · Tool: Claude Code · Branch: claude/project-thread-g620j2_

Update this file through the project-handoff skill when meaningful work finishes or pauses.
This file only says where things stand now. Planning, status and priorities are in Jira, project [CAT](https://deathscythecoding.atlassian.net/jira/software/projects/CAT/boards/4).

## Active task

The move of planning from Markdown to Jira (D-123): [delivery record](jira/deliveries/sprint-13.md), [migration record](jira/MIGRATION.md). Its pull request into `main` waits for the user.

Sprints 10 and 11 (EXP-1 re-run, prompts) go on at the same time on `sprint/10-exp-1-rerun`, with their own version of this file. When that branch merges `main`,
keep its text under this file's place, `docs/HANDOFF.md`.

## Current state

- `main` is at 0.8.0 (Sprint 09, pull request 15), tagged `0.8.0`, plus pull requests 16, 17 and 18. Sprint 13 makes no release.
- All 167 issues are in Jira and were compared with the old files. The Jira sprint "Sprints 10-11: EXP-1 re-run" is filled but not started.
- The security audits report advisories in dependencies (K-076, CAT-90).

## In flight

- nothing

## Tried and rejected

- Pushing tags from a cloud session: GitHub answers 403, so the user pushes tags (K-046).

## Next steps

1. The user merges the pull request. From then on Jira is the only place for planning.
2. Start the Jira sprint.
3. Merge `main` into `sprint/10-exp-1-rerun` while no run is going. Take `main`'s side for the removed files in `docs/scrum/`, move `sprint-10.md` and `sprint-11.md` to `docs/jira/deliveries/`, and change links to `scrum/sprints/` accordingly.
   In `KNOWN_ISSUES.md`, set the owner of K-056, K-061 and K-071 to CAT-96, CAT-97 and CAT-98.
4. After the folding check, correct the comments in `crates/catalysta-core` that name `docs/scrum/sprints/`; the files are now in `docs/archive/scrum/`.

## Waiting on the user

- Merge the pull request.
- The issues in Verify in Jira.

## Useful to know

- EXP-1's model endpoint, its run records and the sibling folders `Catalysta-pilot` and `Catalysta-exp1-hidden` exist only on the user's machine; cloud sessions cannot reach them without folder access. Details: "Resume Here" in [archive/project-context.md](archive/project-context.md).
- This repository is public. Hidden suites, needle answers and reference solutions never go into it, nor into Jira.
