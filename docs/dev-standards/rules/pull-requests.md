# Pull request workflow

## Pull requests

For registry-publishing Docker projects, implementation PRs come from sprint/delivery branches
into development; stable promotion PRs come only from development into main. The user personally
merges both. Include CI build, channel, image/digest and promotion evidence as applicable.

For other projects, PRs into `main` come only from `sprint/NN-<summary>` or Jira Kanban `delivery/NN-<summary>`, opened by the agent after review passes, merged by the user.

**Title:** `Sprint NN: <Sprint goal in title case> (vX.Y.Z)`.
For Jira Kanban use `Delivery NN: <Goal in title case> (vX.Y.Z)`. Leave out the version in brackets if there is no release. Example: `Sprint 03: Login and Accounts (v1.3.0)`.

**Body:** use `.github/pull_request_template.md` exactly. Fill every section; write `None` for an empty section, never delete one.
Remove the template's guidance comments.
For Jira projects list all associated Jira keys and links in the template and link the PR in each issue. Write in plain, short sentences. No emoji, no marketing language, no AI attribution.

## Sprint summary

The summary given to the user in chat at hand-off (use Delivery NN in Kanban; include Jira board/sprint and issue links in Jira mode):

```
Sprint NN — <goal> is ready for your review.

Version: vX.Y.Z (or: no release)
Done: <n> items — <comma-separated item titles>
Carried over: <items, or none>
Review: all checks passed
Lessons added: <count, one-line gist each>
Needs your attention: <items to verify with steps, blocked items with questions, or nothing>

PR: <link or "text below to paste">
```
