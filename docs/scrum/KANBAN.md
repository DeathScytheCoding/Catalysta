# Catalysta Kanban

This board shows where every backlog item stands. It is the only place an item's status is recorded.
Item details (description, acceptance criteria, priority, estimate) live in [BACKLOG.md](BACKLOG.md).

Move an item by cutting its row from one table and pasting it into another, then update its Detail column.
Every backlog item is on this board exactly once. Keep "Nothing here" rows only when a table is empty.

## Proposed

Written by the agent, waiting for the user's approval.

| ID | Backlog item | Detail |
| --- | --- | --- |
| — | Nothing here | |

## Ready

Approved and waiting for a sprint, in priority order.

| ID | Backlog item | Detail |
| --- | --- | --- |
| — | Nothing here | |

## Sprint planned

In the current sprint plan, not started yet.

| ID | Backlog item | Sprint |
| --- | --- | --- |
| B-003 | Formatter and linter setup | Sprint 08 |
| B-004 | Code formatting | Sprint 08 |
| B-005 | README layout | Sprint 08 |
| B-006 | Changelog | Sprint 08 |

## In progress

Being worked on its task branch.

| ID | Backlog item | Detail |
| --- | --- | --- |
| B-002 | Project documents | `docs/project-documents` |

## Blocked / needs decision

Cannot continue until the user answers or something outside the project changes.

| ID | Backlog item | Blocker or decision |
| --- | --- | --- |
| — | Nothing here | |

## Verify

Squash merged into the sprint branch. Waiting for the sprint review, or for a check only the user can do
(real hardware, a packaged build, how something looks or feels).

| ID | Backlog item | Verification needed |
| --- | --- | --- |
| B-007 | Version tag names | Nothing left: the tags were checked on GitHub on 2026-12-24 |
| B-001 | Dev standards setup | Left for the PO: delete the ignored leftovers on your machine (`Projects/`, `envcheck/`, `tmp/rustup.txt`) and run `git config core.hooksPath .githooks` there |

## Done

Passed verification. Newest first.

| ID | Backlog item | Sprint / evidence |
| --- | --- | --- |
| — | Nothing here | |

## Deferred

Kept for later, deliberately not planned (for example **[LATER]** spec items). Moving one back to Ready needs the user.

| ID | Backlog item | Why deferred |
| --- | --- | --- |
| — | Nothing here | |

## Dropped

Will not be done. Kept so the ID is never reused.

| ID | Backlog item | Reason |
| --- | --- | --- |
| — | Nothing here | |
