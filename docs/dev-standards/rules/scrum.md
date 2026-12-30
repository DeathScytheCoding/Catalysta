# Markdown Scrum

## Planning process

For registry-publishing Docker projects, apply the container profile first: sprint/delivery branches
start from development; implementation PRs target development; a separate approved development-to-main
promotion PR triggers a stable build only when the version increases. Complete the chosen Markdown/Jira planning steps with those
substitutions. Development CI publishes the configurable prerelease channel, not latest. An issue
is Done after verified development merge and successful prerelease publication, not before.
See `docs/docker/WORKFLOW.md` for versioning and release overrides.

Jira projects use `docs/jira/WORKFLOW.md` for Scrum or Kanban; Jira alone owns live planning,
issue tracking and release status. Do not create IDEAS.md, BACKLOG.md, KANBAN.md or SPRINT_TEMPLATE.md
in Jira mode. The following Scrum process applies to Markdown projects only.

### Scrum process

All planning lives in `docs/scrum/`:

- `IDEAS.md` — raw ideas from the user, unsorted.
- `BACKLOG.md` — what each item is: description, acceptance criteria, priority, estimate. No status.
- `KANBAN.md` — where each item stands. The only place status is recorded. Every item is on the board exactly once.
- `SPRINT_TEMPLATE.md` — the layout every sprint file is copied from.
- `sprints/sprint-NN.md` — one plan, log, review and retro per sprint (two-digit number: `sprint-01.md`, `sprint-02.md`).

Keep the board current: move an item's row the moment its state changes, and commit the move with the work it belongs to.
Ideas and backlog changes that come up while no sprint branch exists are written down and committed
with the next sprint's plan.

### 1. Backlog

When the user asks to process ideas (in chat or in IDEAS.md):

1. Turn each idea into one or more items in `BACKLOG.md` using the item format in that file, meeting its
   **Definition of Ready**, with a story point estimate. Split any item estimated at 13 points or more before it becomes Ready.
   If an idea is not covered by `docs/SPEC.md`, also propose the spec change and a `Proposed` decision for it.
2. New items get the next free `B-` ID (`B-001`, `B-002`, ...). IDs are never reused or renumbered.
3. The item title is a short noun phrase naming the feature or fix (`Login page`, `Crash on empty export`).
   It becomes the branch name and the commit title, so write it carefully.
4. Add each new item to **Proposed** on `KANBAN.md`, and mark the processed ideas in `IDEAS.md` with the IDs they became.
5. **Stop and show the user the new and changed items. Wait for approval.** Move approved items to **Ready**, in priority order,
   and mark any approved spec change and its decision `Accepted`. Move rejected items to **Dropped** with the user's reason,
   or to **Deferred** if the user wants them kept for later.

### 2. Sprint planning

1. Create the sprint branch from the latest `main`: `git switch main && git pull && git switch -c sprint/NN-<summary>`.
   If the previous sprint was merged into `main` without a release, set its `Status` to `Merged` as part of this plan.
2. Pick **Ready** items in priority order until the sprint's points reach its capacity: the average points completed in the
   last three sprints, or about 20 points until there are three. Never pull in an item estimated at 13 points or more; split it first.
   Items still in **Verify** from earlier sprints that the user has now checked move to **Done** first.
3. Copy `docs/scrum/SPRINT_TEMPLATE.md` to `docs/scrum/sprints/sprint-NN.md` and fill everything above the line:
   goal, traceability, what is carried in (unfinished items and the last retro's improvement actions), what is not in this sprint,
   items, acceptance criteria, risks, new dependencies, the expected version bump and the verification commands.
   `NN` is the next number after the newest file in `sprints/`.
   Put every open question the plan depends on in **Plan decisions for the user**, each with your recommendation.
4. Move the chosen items to **Sprint planned** on `KANBAN.md`. Set the sprint `Status` to `Planned`.
5. Commit on the sprint branch: `docs: sprint NN plan` (bullet body as normal). Push the sprint branch.
6. **Stop and show the user the plan. Do not write any code until the user approves it.**
   If they ask for changes, update the plan, commit `docs: sprint NN plan changes`, and ask again.
7. On approval, add a decision to `docs/DECISIONS.md` (for example `Sprint 04 plan approved; S04-Q1 to S04-Q3 as recommended`,
   Author `User`), record its ID and the date in the sprint file, set `Status` to `In progress`, and commit `docs: sprint NN approved`.

### 3. Working the sprint

For each sprint item, in the planned order:

1. Move the item to **In progress** on `KANBAN.md` and commit `docs: sprint NN progress` on the sprint branch.
2. Create a local task branch from the sprint branch: `git switch sprint/NN-<summary> && git switch -c <type>/<item-title-kebab>`.
3. Do the work. Commit as often as you like on the task branch (titles still use `<type>: <title>`; body optional).
4. Make sure the item meets the **definition of done** (below).
5. Squash merge it into the sprint branch with a commit message in the exact format under "Commits":

   ```
   git switch sprint/NN-<summary>
   git merge --squash <type>/<item-title-kebab>
   git commit -F <message-file>
   git branch -D <type>/<item-title-kebab>
   git push
   ```

   Always write the message yourself with `-F` or `-m`. Never keep git's default squash message.
6. Move the item to **Verify** with what still needs checking, and fill its **Evidence of done** in the sprint file
   (the tests, commands or results that prove it).
   Commit `docs: sprint NN progress`. (Bookkeeping commits like this go straight on the sprint branch; code never does.)

If an item cannot continue without a decision from the user, move it to **Blocked / needs decision** with the exact question,
ask the user, and work on the next item meanwhile. If an item turns out much bigger than planned, ask whether to split it or carry it over.

Task branches stay local. Only `main` and `sprint/` branches are pushed.

Read delivery-review.md for the shared Definition of Done before moving an item.

### 4. Sprint review

When every sprint item is in **Verify**, **Blocked**, or explicitly carried over:

1. Set the sprint `Status` to `In review`.
2. Fill the review section of the sprint file by actually checking each point:
   - Each item against each of its acceptance criteria, by running the project or tests, not by reading code.
   - Full test suite, formatter and linter on the sprint branch.
   - Read the full diff from the integration base (main, or development for the registry profile). Check style, debug code, secrets and the engineering.md security rules.
   - Security audit command from "Commands".
   - Branch and commit history since the integration base against git.md.
   - `KANBAN.md` matches reality: every sprint item is in the right table.
3. For each problem found: fix it on a `fix/<title>` task branch and squash merge it like any other item, then check again.
4. Move each item that passed every check to **Done** with the sprint number (container profile: defer Done until development merge and verified prerelease CI). Items with a check only the user can do
   (real hardware, a packaged build, how something looks) stay in **Verify** with exact steps for the user.
5. Unfinished items go back to **Ready** and are listed under "Carried over".
6. Checks that could not run in this environment are listed in the review and recorded in `docs/KNOWN_ISSUES.md`.
7. The review passes only when every check the agent can run passes. Record the outcome and date in the sprint file:
   `Accepted`, or `Accepted with items left to verify` when some items are waiting on the user. Fill in the points completed
   (items in Done or Verify), which sets the capacity for later sprints. Exception: container projects count only verified
   Done points after development merge and successful prerelease CI; record the reconciliation on the next approved branch.
   If an acceptance criterion had to be weakened, that needs a decision the user approved; never weaken one quietly.

### 5. Retrospective

Right after the review passes:

1. Fill the retro section of the sprint file: what worked, what did not, and **improvement actions** with an owner.
   Open improvement actions are carried into the next sprint's plan.
2. Add every pitfall and lesson worth remembering to `docs/LESSONS.md`, using the format in that file.
   A lesson is anything a future agent would get wrong again without being told (a tricky API, a flaky test,
   a command that needs a flag, a wrong assumption about the code).
3. If a rule or reusable command would have prevented a recurring mistake, describe the gap and suggest an improvement in the normal intake workflow.
4. Commit `docs: sprint NN review and retro`.

### 6. Release prep

1. Read releases.md to decide the version bump. If nothing user-facing changed, skip the bump and say so in the sprint file.
2. Update the version in the place listed under "Project", and add a section to `CHANGELOG.md`.
3. Commit `chore: release vX.Y.Z` with a bullet body. Push.
4. Set the sprint `Status` to `Ready to merge`, commit `docs: sprint NN ready to merge`, push.

### 7. Hand-off

1. Give the user the final summary in chat (format in pull-requests.md). List every item still in **Verify**
   with its steps, and every item in **Blocked** with its question, under "Needs your attention".
2. Open the pull request from `sprint/NN-<summary>` into `main` using pull-requests.md. If you cannot open PRs, give the user the title and body to paste.
3. Stop. The user reviews and merges the PR themselves with a merge commit. Never merge it yourself.
