# Git workflow

## Branches

For container publishing = registry, the two long-lived branches and merge destinations defined in
`docs/docker/WORKFLOW.md` replace the table's main-only integration rules. The user merges both the
integration PR to development and the promotion PR to main. Never commit directly to development
or main (except initial setup), force-push either branch, or delete a protected branch. Review the
integration diff against development; review promotion against main. Otherwise use this table:

| Branch | Comes from | Merges into | How | Pushed |
| --- | --- | --- | --- | --- |
| `main` | — | — | — | yes |
| `sprint/NN-<summary>` | `main` | `main` | PR, merge commit, by the user only | yes |
| `delivery/NN-<summary>` (Jira Kanban) | `main` | `main` | PR, merge commit, by the user only | yes |
| `<type>/<title>` (Markdown) / `<type>/<JIRA-KEY>-<title>` (Jira) | sprint/delivery branch | sprint/delivery branch | squash merge, by the agent | no |

- `NN` is the two-digit sprint or delivery number, the same as its evidence record. Jira sprint IDs need not match NN.
- `<summary>` and `<title>` are lowercase kebab-case, at most 5 words: `sprint/07-login-and-accounts`, `feat/login-page`, `fix/crash-on-empty-export`.
- The task branch name is the backlog item title in kebab-case. In Jira mode prefix it with the exact uppercase issue key; the key does not count toward the five-word title limit.
- Task branch types are the same as commit types: `feat`, `fix`, `refactor`, `perf`, `style`, `docs`, `test`, `build`, `ci`, `chore`.
- A task branch never lives inside the sprint or delivery name (`sprint/07-login/feat-x` is not allowed).

### Merged branch cleanup

Use the approved cleanup mechanism in `docs/DECISIONS.md` after verifying the PR merged
into the approved target. Only temporary remote sprint/delivery branches are eligible.
Retain main, the default branch, development (including after promotion), and other approved
long-lived branches. Keep unmerged work, fork branches, tags, branches with additional commits
and branches used by open dependent PRs. Use native GitHub cleanup with verified retained-branch
protection or the approved scoped workflow. Report failed or unavailable cleanup and retain
the branch. Do not sweep older branches or reuse a merged working branch name. Fetch with
pruning on the next session and remove local branches only after confirming the merge and that
no local-only work remains.

### Local CI before pushes and PR updates

Before pushing or opening/updating a PR, run the applicable local checks against the actual
changes. Use the check entry point in `docs/CI.md` where available, or Commands in AGENTS.md.
Verified docs-only changes need approved docs checks. Code, mixed and uncertain changes need
full checks. Keep known failures local and reproduce CI failures before pushing a fix.
Record hosted-only checks and obtain approval for the smallest necessary remote diagnostic.
CI still verifies the PR and required platforms.

## Commits

Format (the scope is optional):

```
<type>(<scope>): <title>

- <past tense change>
- <past tense change>
```

Example:

```
feat: login page

- added login form with email and password fields
- added server-side validation for both fields
- changed header to show a sign-in link
```

Title rules:

- `<type>` is one of: `feat` (new feature), `fix` (bug fix), `refactor` (code change with no behaviour change),
  `perf` (faster or lighter), `style` (formatting only), `docs`, `test`, `build` (build system, dependencies), `ci` (CI configuration),
  `chore` (everything else, releases).
- `(<scope>)` is optional: a short lowercase name for the part of the project the change is in (`feat(auth): login page`).
  Use a scope when the project has clear areas, and reuse the same scope names; list them under "Project notes".
  Leave it out for changes that span the whole project.
- Add `!` before the colon for a breaking change: `feat!: new settings format`, `feat(api)!: new settings format`.
- `<title>` names the thing, it does not describe the action. Write `feat: login page`, not `feat: add login page`.
  For fixes, name the problem that was fixed: `fix: crash on empty export`.
- For squash commits of sprint or delivery items, the title is the backlog item title, lowercase except for proper nouns. In Jira mode suffix it with the exact Jira key, e.g. `feat: context folding (CAT-42)` (inside the 72-character limit); include keys in task-branch commits where practical.
- At most 72 characters. No period at the end.

Body rules:

- Required on every squash commit and every commit made on a sprint or delivery branch. The hook also requires a body on development. Optional on task-branch work commits.
- One blank line after the title, then a bulleted list using `- `.
- Each bullet starts with a lowercase past-tense verb: `added`, `changed`, `fixed`, `removed`, `moved`, `renamed`, `updated`.
- One change per bullet, no period at the end, no other text in the body.
- Mark breaking changes in a bullet ending with `(breaking)`.
- Write the message from the actual staged diff (`git diff --cached`), never from the task description.
  Do not describe files that are not part of the commit.

The `.githooks/commit-msg` hook checks this format. Keep it installed with `git config core.hooksPath .githooks`.
