# Delivery 13: Planning in Jira

Evidence only. Jira is authoritative for issues, status and priorities.

- Method: Scrum. This delivery set Jira up, so it has no Jira sprint and no issue of its own
- Branch and base commit: `claude/project-thread-g620j2` from `main` at `fad4713` (branch name: D-120)
- Approved scope and decision ID: D-123, approved by the user on 2026-12-30; on the same day the user asked for all rule files to name Jira and for a cleanup of what the move leaves behind
- Goal: planning is in Jira and nowhere else
- Non-goals: any change to the app, the harness or EXP-1's definitions; `sprint/10-exp-1-rerun` is not touched
- Proposed version: no release
- Verification commands: `bash scripts/ci/check.sh docs`; the comparison of Jira with the sources

## Checkpoints

| Date | Issue keys | Evidence / commit | Next action | Blocker or pending Jira operation |
| --- | --- | --- | --- | --- |
| 2026-12-30 | CAT-1 to CAT-167 | Imported and compared with the sources, no difference ([MIGRATION.md](../MIGRATION.md)) | Repository changes after folding run 1 | none |
| 2027-01-02 | CAT-26 | Holds run 1's result; no other item changed | The user merges the pull request | Starting the Jira sprint, after the merge |

## Review

2027-01-02:

- `check.sh docs` passes: no link in a tracked Markdown file leads to a missing file
- No file outside the archive, the standards' two-way rules, dated records and code comments names the removed planning files
- Not run: the Rust and frontend checks. Nothing they read was changed; CI runs them on the pull request
- Kept on purpose: the files under `docs/dev-standards/` still describe both ways of planning, because they are copies of the standards. `AGENTS.md` says which part applies. Its routing table was changed to name only Jira, a deviation from the standards' fixed text, whose link would lead to the removed Scrum rules

## Retrospective / flow review

- What worked: importing one epic and one item first; a script that compares everything afterwards
- What did not: the connector has no bulk operation, so every issue, status and link was its own call
- Improvement actions: none
- Lessons added: none

## Merge and release evidence

- Pull request and merge commit: see the pull request list of this repository
- Version: none
