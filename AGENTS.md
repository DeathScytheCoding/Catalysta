# AGENTS.md — Catalysta

<!-- dev-standards: v1.3.1 -->
<!--
This file was built from the dev-standards template.
FIXED sections are copied exactly from the template and must not be edited in this project.
FILL sections are written for this project and may be edited as the project changes.
To change a FIXED section, change dev-standards and run UPGRADE.md.
-->

Every AI agent working in this repository must read this whole file before doing anything,
and must follow it exactly. When a rule here conflicts with your own habits or defaults, this file wins.

<!-- BEGIN FILL: project -->
## Project

- **Name:** Catalysta
- **Description:** A local-first, Windows-first AI coding environment built around proactive context management, project memory, and a light IDE with Git tools.
- **Languages and stack:** Rust (core, experiment runner, mock endpoint), Tauri 2 (desktop adapter), React, TypeScript and Vite (frontend), SQLite
- **Version is stored in:** `Cargo.toml` (`[workspace.package] version`), `apps/desktop/frontend/package.json` and `apps/desktop/src-tauri/tauri.conf.json`; keep all three the same
- **Repository:** https://github.com/DeathScytheCoding/Catalysta

## Commands

Run the Rust commands from the repository root and the `npm` commands from `apps/desktop/frontend`.

| Task | Command |
| --- | --- |
| Install dependencies | `cargo fetch`; `npm install` |
| Run the project | `run_app.bat` (Windows, Tauri development mode) |
| Run tests | `cargo build --workspace`, then `cargo test --workspace`; `npm test` |
| Format | `cargo fmt --all`; `npm run format` |
| Lint | `cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings`; `npm run lint && npm run typecheck`, `npm run format:check` |
| Security audit | `cargo audit`; `npm audit --audit-level=moderate` |

`npm run lint` does not type check, so run `npm run typecheck` with it. Install the audit tool once with `cargo install cargo-audit --locked`.

## Layout

| Path | What it holds |
| --- | --- |
| `crates/catalysta-core/` | The UI-independent core: context ledger and pipeline (`context/`), agent loop (`agent/`), tools (`tools/`), providers (`provider/`), request queue, settings, credentials, event log |
| `crates/catalysta-exp/` | The headless EXP-1 experiment runner; never linked into the desktop app |
| `crates/catalysta-mock/` | The deterministic OpenAI-compatible mock endpoint used by tests |
| `apps/desktop/src-tauri/` | The Tauri adapter: translates commands and events, holds no business logic |
| `apps/desktop/frontend/` | The React frontend: a pure view |
| `docs/` | Specification, decisions, known issues, lessons, and `docs/scrum/` (backlog, board, sprints) |
| `docs/archive/` | Dated records that are no longer updated: old scrum document, project context (with a file-by-file map of the code as of Sprint 7), Sprint 1 item plans |
| `docs/design/`, `docs/research/`, `docs/experiments/`, `docs/system prompts/` | Design concepts, research notes, experiment protocols and results, the bundled prompt set |
| `experiments/exp-1/` | EXP-1's plans, subjects, freeze record and launchers |
<!-- END FILL: project -->

<!-- BEGIN FIXED: session-start -->
## Start of every session

Do these in order before any other work:

1. Read this file, then `docs/HANDOFF.md`, `docs/LESSONS.md`, `docs/KNOWN_ISSUES.md`, `docs/scrum/KANBAN.md`
   and the newest file in `docs/scrum/sprints/`. Read the parts of `docs/SPEC.md` and `docs/scrum/BACKLOG.md` that the current work touches.
2. Run `git fetch --all --tags` and `git status`. Do not start work with uncommitted changes you did not make; ask the user about them.
3. Run the **release tagging check** (see "Releases and tags").
4. Work out where the project is in the scrum cycle from the newest sprint file's `Status` and the handoff, and continue from there.
   If the status is `Planned`, the plan is waiting for approval: do not start work.

## End of every session

Before you stop working, whenever a sprint branch exists:

1. Add a row to the sprint file's **Checkpoints** table.
2. Rewrite `docs/HANDOFF.md` so another agent, in any tool, can carry on without asking.
3. Record any new decisions in `docs/DECISIONS.md` and any new problems in `docs/KNOWN_ISSUES.md`.
4. Commit `docs: sprint NN checkpoint` on the sprint branch and push.

When no sprint branch exists, skip this: the newest sprint file's status already says where things stand.
<!-- END FIXED: session-start -->

<!-- BEGIN FIXED: agent-rules -->
## Rules for agents

- Only do work that belongs to an approved sprint item, or that the user asks for directly.
- New ideas, bugs or improvements you notice go into `docs/scrum/IDEAS.md` as a one-line entry. Do not build them unasked.
- Ask the user before: adding a new dependency that was not in the sprint plan, deleting files you did not create in this sprint,
  changing public interfaces, changing build or CI setup, or anything that cannot be undone.
- Ask only when a choice materially affects scope, what the user sees, security, stored data, or the spec.
  Otherwise choose the simplest option that follows the spec and this file, record it as a decision with Author `Agent`, and carry on.
- `docs/SPEC.md` is authoritative. Never silently build something different from it: record a decision and update the spec in the same change.
- Never fake completion. Do not stub, mock or hard-code something so it only looks done. If it cannot be done properly,
  split it, keep what works, and report exactly what is missing.
- Report anything you could not check (a missing toolchain, no network, a UI you cannot see) in `docs/KNOWN_ISSUES.md`
  and in your summary. Never claim a check passed unless you ran it and saw it pass.
- Preserve history: add dated notes instead of erasing decisions, review outcomes, estimates or acceptance criteria.
- Never commit secrets, keys, tokens, passwords or `.env` files.
- Never commit to `main`. Never force-push `main` or any `sprint/` branch. Never rewrite history that has been pushed.
- Never delete, move or rename an existing git tag.
- Never add AI attribution to commits, PRs or files. No `Co-Authored-By` trailers, no "Generated with" lines, no emoji signatures.
  Commits and PRs must look like the user wrote them.
- Prove your work by running it. Run tests, the formatter and the linter before every squash merge. Never claim something works without having run it.
- If you break one of these rules by accident, stop and tell the user exactly what happened.
- Before planning or starting a sprint, read `docs/LESSONS.md` and avoid every pitfall listed there.
<!-- END FIXED: agent-rules -->

<!-- BEGIN FIXED: scrum -->
## Scrum process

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

When the user gives ideas (in chat or in `IDEAS.md`):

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

### Definition of done

An item may leave **In progress** only when all of these are true:

- Every acceptance criterion in the sprint file is met, as far as the agent can check it.
- New or changed behaviour has tests, and a bug fix has a test that fails without the fix (where the project has tests).
- The full test suite, formatter and linter pass.
- Public functions, classes and modules you added or changed have doc comments.
- `README.md` is updated if a user would notice the change.
- `docs/SPEC.md`, `docs/DECISIONS.md` and `docs/KNOWN_ISSUES.md` are updated wherever the work changed or found something.
- There is no debug output, commented-out code, or `TODO` without a backlog ID.

### 4. Sprint review

When every sprint item is in **Verify**, **Blocked**, or explicitly carried over:

1. Set the sprint `Status` to `In review`.
2. Fill the review section of the sprint file by actually checking each point:
   - Each item against each of its acceptance criteria, by running the project or tests, not by reading code.
   - Full test suite, formatter and linter on the sprint branch.
   - `git diff main...HEAD`, read in full, for style rules, leftover debug code, secrets and security problems (see "Security").
   - Security audit command from "Commands".
   - Branch and commit history (`git log --oneline main..HEAD`) against the git rules in this file.
   - `KANBAN.md` matches reality: every sprint item is in the right table.
3. For each problem found: fix it on a `fix/<title>` task branch and squash merge it like any other item, then check again.
4. Move each item that passed every check to **Done** with the sprint number. Items with a check only the user can do
   (real hardware, a packaged build, how something looks) stay in **Verify** with exact steps for the user.
5. Unfinished items go back to **Ready** and are listed under "Carried over".
6. Checks that could not run in this environment are listed in the review and recorded in `docs/KNOWN_ISSUES.md`.
7. The review passes only when every check the agent can run passes. Record the outcome and date in the sprint file:
   `Accepted`, or `Accepted with items left to verify` when some items are waiting on the user. Fill in the points completed
   (items in Done or Verify), which sets the capacity for later sprints.
   If an acceptance criterion had to be weakened, that needs a decision the user approved; never weaken one quietly.

### 5. Retrospective

Right after the review passes:

1. Fill the retro section of the sprint file: what worked, what did not, and **improvement actions** with an owner.
   Open improvement actions are carried into the next sprint's plan.
2. Add every pitfall and lesson worth remembering to `docs/LESSONS.md`, using the format in that file.
   A lesson is anything a future agent would get wrong again without being told (a tricky API, a flaky test,
   a command that needs a flag, a wrong assumption about the code).
3. Commit `docs: sprint NN review and retro`.

### 6. Release prep

1. Decide the version bump using "Versioning". If nothing user-facing changed, skip the bump and say so in the sprint file.
2. Update the version in the place listed under "Project", and add a section to `CHANGELOG.md`.
3. Commit `chore: release vX.Y.Z` with a bullet body. Push.
4. Set the sprint `Status` to `Ready to merge`, commit `docs: sprint NN ready to merge`, push.

### 7. Hand-off

1. Give the user the final summary in chat (format under "Sprint summary"). List every item still in **Verify**
   with its steps, and every item in **Blocked** with its question, under "Needs your attention".
2. Open the pull request from `sprint/NN-<summary>` into `main` using "Pull requests". If you cannot open PRs, give the user the title and body to paste.
3. Stop. The user reviews and merges the PR themselves with a merge commit. Never merge it yourself.
<!-- END FIXED: scrum -->

<!-- BEGIN FIXED: git -->
## Branches

| Branch | Comes from | Merges into | How | Pushed |
| --- | --- | --- | --- | --- |
| `main` | — | — | — | yes |
| `sprint/NN-<summary>` | `main` | `main` | PR, merge commit, by the user only | yes |
| `<type>/<title>` | the sprint branch | the sprint branch | squash merge, by the agent | no |

- `NN` is the two-digit sprint number, the same as the sprint file's.
- `<summary>` and `<title>` are lowercase kebab-case, at most 5 words: `sprint/07-login-and-accounts`, `feat/login-page`, `fix/crash-on-empty-export`.
- The task branch name is the backlog item title in kebab-case.
- Task branch types are the same as commit types: `feat`, `fix`, `refactor`, `perf`, `style`, `docs`, `test`, `build`, `ci`, `chore`.
- A task branch never lives inside the sprint name (`sprint/07-login/feat-x` is not allowed).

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
- For squash commits of sprint items, the title is the backlog item title, lowercase except for proper nouns.
- At most 72 characters. No period at the end.

Body rules:

- Required on every squash commit and every commit made on a sprint branch. Optional on task-branch work commits.
- One blank line after the title, then a bulleted list using `- `.
- Each bullet starts with a lowercase past-tense verb: `added`, `changed`, `fixed`, `removed`, `moved`, `renamed`, `updated`.
- One change per bullet, no period at the end, no other text in the body.
- Mark breaking changes in a bullet ending with `(breaking)`.
- Write the message from the actual staged diff (`git diff --cached`), never from the task description.
  Do not describe files that are not part of the commit.

The `.githooks/commit-msg` hook checks this format. Keep it installed with `git config core.hooksPath .githooks`.
<!-- END FIXED: git -->

<!-- BEGIN FIXED: versioning -->
## Versioning

The project uses semantic versioning: `MAJOR.MINOR.PATCH`.

From `1.0.0` on, for each sprint:

- Any breaking change (`!` commits) → bump MAJOR, reset the others to 0.
- Otherwise, any `feat` → bump MINOR, reset PATCH to 0.
- Otherwise, any `fix` or `perf` → bump PATCH.
- Only `docs`, `test`, `style`, `refactor`, `build` or `chore` → no bump and no release.

Before `1.0.0` (`0.y.z`): breaking changes and features bump MINOR, fixes bump PATCH.
Moving to `1.0.0` is the user's decision only.

Pre-releases (`1.0.0-rc.1`, `1.0.0-rc.2`, ...) are used only when the user asks for them. Each sprint before the
real release bumps only the last number (`-rc.2` → `-rc.3`). Dropping the suffix is the user's decision.

`CHANGELOG.md` follows the format in that file: newest version first, with `Added`, `Changed`, `Fixed`, `Removed` sections
written for a user of the project, not a developer.

## Releases and tags

The user merges sprint PRs, so tags are made after the merge, in a later session.

**Release tagging check** (every session start):

1. `git fetch --all --tags`, then list existing tags: `git tag --list --sort=-v:refname`.
2. Read the versions in the `## [X.Y.Z]` (or `## [X.Y.Z-rc.N]`) headings of `CHANGELOG.md` on `origin/main` (`git show origin/main:CHANGELOG.md`).
3. For each version in the changelog with no matching `vX.Y.Z` tag, find the merge commit on `main` that brought it in:
   `git log origin/main --first-parent --merges --format="%H %s"`, and confirm that commit contains that version.
4. Create an annotated tag on that merge commit: `git tag -a vX.Y.Z <commit> -m "vX.Y.Z"`, then `git push origin vX.Y.Z`.
5. Create a GitHub release for the tag with that version's changelog section as the notes
   (for example `gh release create vX.Y.Z --title "vX.Y.Z" --notes-file <file>`).
6. Set the matching sprint file `Status` to `Released`. Since nothing is committed to `main`, make this change
   on the next sprint branch, as part of its `docs: sprint NN plan` commit.
7. If you cannot push tags or create releases, give the user the exact commands to run instead.

Never create a tag that already exists, and never touch a tag that is not in `vX.Y.Z` or `vX.Y.Z-<pre-release>` form.
List any odd tags for the user instead. Mark GitHub releases of pre-release versions as pre-releases (`gh release create --prerelease`).
<!-- END FIXED: versioning -->

<!-- BEGIN FIXED: pull-requests -->
## Pull requests

There is exactly one kind of PR: `sprint/NN-<summary>` into `main`, opened by the agent after the review passes, merged by the user.

**Title:** `Sprint NN: <Sprint goal in title case> (vX.Y.Z)`.
Leave out the version in brackets if the sprint has no release. Example: `Sprint 03: Login and Accounts (v1.3.0)`.

**Body:** use `.github/pull_request_template.md` exactly. Fill every section; write `None` for an empty section, never delete one.
Remove the template's guidance comments.
Write in plain, short sentences. No emoji, no marketing language, no AI attribution.

## Sprint summary

The summary given to the user in chat at hand-off:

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
<!-- END FIXED: pull-requests -->

<!-- BEGIN FIXED: style -->
## Code style

### Braces

Every block uses braces, and every opening brace goes on its own line, lined up with the statement that starts the block.
`else`, `else if`, `catch` and `finally` start on a new line after the closing brace.

```
if (isReady)
{
    start();
}
else if (isWaiting)
{
    wait();
}
else
{
    stop();
}
```

- Always use braces, even for a one-line body.
- This applies to functions, classes, loops, `switch`, `try` and every other block.
- Exceptions are listed in the language section below, only where the language or its only formatter does not allow this style.

### Formatting

- 4 spaces per indent, never tabs (unless the language section says otherwise).
- Lines at most 120 characters.
- UTF-8, LF line endings, one newline at the end of every file, no trailing whitespace.
- One blank line between functions. No more than one blank line in a row.
- The formatter and linter configs in the repo are the final word. Run them; do not format by hand.

### Code

- Follow the naming conventions of the language (see the language section).
- Names say what something is or does. No single-letter names except loop counters and well-known math.
- Keep functions short and doing one thing. Prefer early returns over deep nesting.
- No magic numbers or strings: give them a named constant.
- Never swallow errors. Handle them, or pass them up with context.
- No commented-out code. No debug output left behind.
- `TODO` comments must name a backlog item: `TODO(B-012): handle expired tokens`.
- Match the patterns already used in the project before adding a new one.
<!-- END FIXED: style -->

<!-- BEGIN FILL: language-style -->
## Language rules

### Rust

- **Exception to the brace rule:** Rust is formatted with the stable `rustfmt`, which cannot put braces on their own line.
  Opening braces stay on the same line, and `else` stays on the closing brace's line, exactly as `cargo fmt` writes them.
  Do not use nightly-only `rustfmt` options.
- Everything else in "Code style" applies. Rust already requires braces on every block.
- Functions, variables, modules and files: `snake_case`. Types, traits and enum variants: `PascalCase`.
  Constants and statics: `SCREAMING_SNAKE_CASE`. Crate names in `Cargo.toml`: `kebab-case`.
- Every public item gets a `///` doc comment. Add `# Errors` when it returns `Result`, and `# Panics` when it can panic.
  Every module and crate root starts with a `//!` comment saying what it is for; that is its one-line file comment.
- Return `Result` and use `?`. Library code defines its own error types (for example with `thiserror`);
  binaries and app layers may use `anyhow` with `.context(...)` on every error that crosses a boundary.
- No `unwrap()` or `expect()` outside tests. Where a value truly cannot be missing, use `expect("why this cannot fail")`.
- No `unsafe` unless there is no safe way. Every `unsafe` block gets a `// SAFETY:` comment explaining why it is sound.
- Clippy runs with `-D warnings`. Fix warnings instead of silencing them; an `#[allow(...)]` needs a comment saying why.
- Shared dependencies and lints are declared once in the workspace `Cargo.toml` (`[workspace.dependencies]`, `[workspace.lints]`)
  and used by every member with `dep.workspace = true` and `[lints] workspace = true`. `Cargo.lock` is committed.
- The toolchain is pinned in `rust-toolchain.toml`.
- The version lives in `Cargo.toml`: `[workspace.package] version` with `version.workspace = true` in each member,
  or `[package] version` for a single crate.
- Unit tests go in a `#[cfg(test)] mod tests` at the bottom of the file they test; integration tests go in `tests/`.

### JavaScript and TypeScript

- Opening braces go on their own line for functions, classes, methods, control statements, `try`/`catch` and arrow function bodies.
  Object literals, arrays and imports are not blocks: their `{` stays on the same line.
- Never put the value of a `return` on the next line. `return` followed by a new line returns `undefined`.
  Write `return {` on one line for object literals.
- Prettier is not used, because it cannot place braces this way. ESLint formats the code with `--fix`.
- Double quotes, semicolons always, trailing commas in multi-line lists.
- `const` by default, `let` only when the value is reassigned, never `var`. Always `===` and `!==`.
- Variables and functions: `camelCase`. Classes, types, interfaces and components: `PascalCase`. Constants: `UPPER_SNAKE_CASE`.
  File names: `kebab-case.ts`, except files that export a UI component, which use the component's `PascalCase` name.
- TypeScript runs with `"strict": true`. Do not use `any`; use `unknown` and narrow it. If `any` is truly needed, add a comment saying why.
- Every exported function, class and type gets a `/** ... */` doc comment with a one-line summary, `@param` for each parameter,
  `@returns`, and `@throws` where it applies. In TypeScript, do not repeat types in the doc comment; in JavaScript, include them (`@param {string} name`).
- Never insert untrusted text with `innerHTML`, `eval`, `new Function` or `document.write`.
- The version lives in `package.json` (`"version": "X.Y.Z"`). Use `npm version <x.y.z> --no-git-tag-version` to change it.
- Tests use Vitest unless the framework ships its own runner, and live next to the code as `<name>.test.ts` or in `tests/`.
- Commit the lock file of the package manager the project uses, and use only that package manager.
<!-- END FILL: language-style -->

<!-- BEGIN FIXED: docs -->
## Comments and documentation

- Every public function, method, class and module gets a doc comment in the language's normal format
  (docstrings, JSDoc, PHPDoc, XML doc comments, Doxygen, Go doc comments). Say what it does, its parameters,
  what it returns, and what errors it can raise.
- Every source file starts with a one-line comment saying what the file is for.
- Inline comments explain *why*, never *what*. If code needs a comment to explain what it does, rename or simplify it first.
- `README.md` follows the dev-standards README layout and is kept current at the end of every sprint.

### Project documents

| File | What it holds | Who updates it, and when |
| --- | --- | --- |
| `docs/SPEC.md` | What the project must do: requirements and acceptance criteria with IDs. Authoritative. | The agent, only with a decision, in the same change |
| `docs/DECISIONS.md` | Every decision and user approval, as `D-` entries | Whenever a decision is made |
| `docs/KNOWN_ISSUES.md` | Unresolved problems and environment limits, as `K-` entries | As soon as a problem is found, and when it changes |
| `docs/LESSONS.md` | Landmines, pitfalls and dead ends | Every retrospective, and whenever something bites |
| `docs/HANDOFF.md` | Where the current work stands | End of every session on a sprint branch |
| `docs/scrum/` | Ideas, backlog, Kanban board, sprint plans | See "Scrum process" |
| `CHANGELOG.md` | What changed in each release, for users | Release prep |

Never delete history from these files. Mark things superseded, resolved or done, with a date.
<!-- END FIXED: docs -->

<!-- BEGIN FIXED: testing -->
## Testing

- Use the test framework listed under "Commands". Do not add a second one.
- Test behaviour, not implementation details.
- Name tests after the behaviour they check: `rejects empty password`, `test_rejects_empty_password`.
- Every bug fix comes with a test that fails without the fix.
- Never delete or weaken a failing test to make it pass. Fix the code, or ask the user.
- Tests must not need network access or real credentials.
<!-- END FIXED: testing -->

<!-- BEGIN FIXED: security -->
## Security

Assume other people will download and run this project.

- Secrets live in environment variables or ignored local config files. `.gitignore` covers `.env` and similar files.
  Commit an `.env.example` with placeholder values instead.
- Validate all input from users, files and the network at the boundary. Reject what is not expected.
- Use parameterized queries. Never build SQL, shell commands or file paths by joining strings with user input.
- Escape output for where it goes (HTML, shell, SQL, URLs).
- Never use `eval` or its equivalents on outside input.
- Use well-known libraries for crypto, auth and password hashing. Never write your own.
- Add dependencies only when they save real work, from well-known sources, with versions pinned by a lock file.
- Run the security audit command in every sprint review and fix or report every finding.
- Give files, processes and tokens the least access they need.
<!-- END FIXED: security -->

<!-- BEGIN FILL: notes -->
## Project notes

**Handoff file.** `HANDOFF.md` is at the repository root (session-handoff skill); wherever this file says `docs/HANDOFF.md`, use it.

**Version names have no `v`.** This project's tags are plain semantic versions: `0.7.0`, not `v0.7.0` (D-075). Wherever this file
writes `vX.Y.Z` (tags, GitHub releases, release commits, PR titles), leave out the `v`. In the release tagging check, a changelog version
`X.Y.Z` is tagged when the tag `X.Y.Z` exists. Never create a tag that starts with `v`.

**Old file names.** Older entries and archived files use the names from before Sprint 08; [docs/archive/README.md](docs/archive/README.md) maps them.
[docs/archive/project-context.md](docs/archive/project-context.md) and [docs/archive/dynamic-scrum.md](docs/archive/dynamic-scrum.md) hold what was left of the two old overview documents.

**Crediting Claude is allowed.** This replaces the "Never add AI attribution" rule under "Rules for agents" the "no other text in the body"
rule under "Commits" for these lines, and "no AI attribution" under "Pull requests" (D-077). A commit may end with `Co-Authored-By:` and `Claude-Session:` lines, after a blank line
that follows the bullets; the commit hook accepts them. A pull request may end with a "Generated with Claude Code" line. Credit is optional.

**EXP-1.**

- Do not start a scored EXP-1 run without the user's go-ahead.
- Project memory (PB-035, PB-045, PB-046) stays gated by the EXP-1 re-run (D-071): do not build it before the re-run's decision is recorded.
- `experiments/exp-1/freeze.md` and the plan files beside it record frozen runs. Do not rewrite them to match later changes.
- Do not run heavy builds or tests while EXP-1 runs are going: they share the CPU with the model server.

**Rules the project adds.**

- Any change that weakens an acceptance threshold needs an entry in `docs/DECISIONS.md`.
- The Rust core owns application state and the agent and tool loops; the Tauri adapter only translates; the frontend is a view.
- Every model request goes through `context::pipeline` (the request queue and the preflight guard). Never build a chat path around it.
- API keys are stored only in the operating system's credential store.
- The agent loop is not exposed in the app before the permission policy engine (PB-016). Auto-approve exists only in `catalysta-exp`.
- Orchestration, subagents, the knowledge base and the scrum views are deferred. Reinstating one needs a decision and a spec change.
- A sprint starts only when the user has authorized it.

**Tests.** Run `cargo build --workspace` before `cargo test`: the contract tests launch the built `catalysta-mock` binary,
and `cargo test` alone does not rebuild it (K-019).

**Line endings.** Text files are LF, as `.gitattributes` and rustfmt's `newline_style` require. Only `.bat` and `.cmd` files are CRLF.

**Formatting exceptions.**

- The frontend keeps Prettier, so these replace the JavaScript and TypeScript rules above where they differ: braces on the same line,
  single quotes, 2-space indent, lines at most 100 characters. Prettier formats (`npm run format`); ESLint only lints. Do not remove either.
- Rust lines are at most 100 characters (`rustfmt.toml`).

**Commit scopes.** `context`, `exp`, `core`, `desktop`, and `sprint-N` for documents of one sprint (for example `docs(sprint-8)`).

**Issue titles.** GitHub issues start with `[Feature]`, `[Bug]`, `[Refactor]` or `[Documentation]`, then a descriptive title.
<!-- END FILL: notes -->
