# AGENTS.md — Catalysta

<!-- dev-standards: v1.5.0 -->
<!-- FIXED sections belong to dev-standards. Keep the markers. Edit FILL sections for this project. -->

Read this file first. Before taking an action listed below, read the matching local rule files and follow their gates. Apply project notes and the selected profiles.

<!-- BEGIN FILL: project -->
## Project

- **Name:** Catalysta
- **Description:** A local-first, Windows-first AI coding environment built around proactive context management, project memory, and a light IDE with Git tools.
- **Languages and stack:** Rust (core, experiment runner, mock endpoint), Tauri 2 (desktop adapter), React, TypeScript and Vite (frontend), SQLite
- **Version is stored in:** `Cargo.toml` (`[workspace.package] version`), `apps/desktop/frontend/package.json` and `apps/desktop/src-tauri/tauri.conf.json`; keep all three the same
- **Repository:** https://github.com/DeathScytheCoding/Catalysta
- **Planning backend:** Jira, project CAT ([workflow](docs/jira/WORKFLOW.md), [IDs](docs/jira/CONFIG.yml))
- **Planning methodology:** Scrum
- **Container publishing:** none

## Commands

Run the Rust commands from the repository root and the `npm` commands from `apps/desktop/frontend`.

| Task | Command |
| --- | --- |
| Install dependencies | `cargo fetch`; `npm install` |
| Run the project | `run_app.bat` (Windows, Tauri development mode) |
| Run every check | `bash scripts/ci/check.sh` (Git Bash on Windows); parts and rules in [docs/CI.md](docs/CI.md) |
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
| `scripts/ci/` | The checks that developers and CI run |
| `docs/` | Specification, decisions, known issues and lessons |
| `docs/jira/` | How planning works in Jira, the project's Jira IDs, dated delivery records, and [which old ID became which issue](docs/jira/MIGRATION.md) |
| `docs/archive/` | Dated records that are no longer updated: finished sprints (`scrum/`), old scrum document, project context (with a file-by-file map of the code as of Sprint 7), Sprint 1 item plans |
| `docs/design/`, `docs/research/`, `docs/experiments/`, `docs/system prompts/` | Design concepts, research notes, experiment protocols and results, the bundled prompt set |
| `experiments/exp-1/` | EXP-1's plans, subjects, freeze record and launchers |
<!-- END FILL: project -->

<!-- BEGIN FIXED: routing -->
## Read before acting

| When | Read and apply |
| --- | --- |
| Start or finish project work, or resume after context loss | [Session rules](docs/dev-standards/rules/session.md) and [project handoff skill](docs/dev-standards/handoff/SKILL.md) |
| Capture, triage, plan or execute delivery work | [Jira workflow](docs/jira/WORKFLOW.md) and [Jira configuration](docs/jira/CONFIG.yml). Use only Jira. |
| Change code or documentation | [Engineering rules](docs/dev-standards/rules/engineering.md) and [this project's language rules](docs/dev-standards/rules/language.md) |
| Verify acceptance or review delivery work | [Shared Definition of Done](docs/dev-standards/rules/delivery-review.md), engineering rules and the review procedure for the configured backend |
| Create or clean up a branch, commit, squash merge or push | [Git rules](docs/dev-standards/rules/git.md) |
| Prepare or open a pull request | [Pull request rules](docs/dev-standards/rules/pull-requests.md) and Git rules |
| Decide a version bump, tag or finalize a release | [Release rules](docs/dev-standards/rules/releases.md) |
| Run a named command | [Project command files](docs/dev-standards/commands/) and the rules that command names |
| Check or update these standards on request | [Standards maintenance](docs/dev-standards/rules/maintenance.md) |

When container publishing is `registry`, read `docs/docker/WORKFLOW.md` and `docs/docker/CONFIG.yml` first for session start, delivery, branching, PRs, merge acceptance and releases. Their branch, completion and release rules take precedence. Use the active planning backend for its approvals and records. A missing Jira connection blocks Jira work. Keep Jira as the source of truth.
<!-- END FIXED: routing -->

<!-- BEGIN FIXED: agent-rules -->
## Always follow these rules

- Work within approved sprint or delivery scope or the user's direct request. Capture new ideas, bugs and improvements in the configured intake for later approval.
- Ask before unplanned dependencies, deleting files you did not create in this sprint, public interface or CI changes, Jira administration, material changes to scope, security, stored data or the spec, and irreversible actions. Make small decisions within scope and record them with Author `Agent`.
- Treat `docs/SPEC.md` as authoritative. Record a decision and update the spec in the same change when approved scope changes. Preserve decisions and evidence as history.
- Never fake completion, stub functionality to make it look done, or claim a check passed without running it. Run tests, formatter and linter before squash merges. Report unverified work in the summary and environment limits in `docs/KNOWN_ISSUES.md`. Record Jira product bugs in Jira.
- Keep credentials out of commits and handoffs. Never add AI attribution to commits, PRs or files.
- Never commit directly to `main` or registry `development`, force-push those branches or any sprint or delivery branch, rewrite pushed history, delete, move or rename a tag, or merge the integration or promotion PR. Bootstrap's approved first commit is the only main exception.
- Read `docs/LESSONS.md` before planning or starting a sprint or delivery. Tell the user immediately if a rule was broken.
- Read `docs/HANDOFF.md` through the handoff skill when current work state is missing. Update it before finishing a work session. Apply the configured checkpoint workflow for commits, pushes and planning records.
<!-- END FIXED: agent-rules -->

<!-- BEGIN FILL: language-style -->
## Language rules

Read [the project language rules](docs/dev-standards/rules/language.md) for the applicable stack.
<!-- END FILL: language-style -->

<!-- BEGIN FILL: notes -->
## Project notes

**All tracking is in Jira.** Ideas, backlog items, bugs, sprints, status and releases are tracked in the Jira project CAT and nowhere else (D-123).
Do not create a backlog, board, idea list or sprint plan in Markdown. Where a file under `docs/dev-standards/` describes both ways, follow the Jira part and ignore the Markdown part.
Without a Jira connection, say so and stop planning; do not fall back to files. `docs/KNOWN_ISSUES.md` takes environment limits and experiment findings; new product bugs go to Jira.
Old IDs such as `B-062` or `PB-016` start the title of their issue and are its label (`migrated-PB-016`).

**Version names have no `v`.** This project's tags are plain semantic versions: `0.7.0`, not `v0.7.0` (D-075). Wherever these rules
write `vX.Y.Z` (tags, GitHub releases, Jira versions, release commits, PR titles), leave out the `v`. In the release tagging check, a changelog version
`X.Y.Z` is tagged when the tag `X.Y.Z` exists. Never create a tag that starts with `v`.

**Old file names.** Older entries and archived files use the names from before Sprint 08; [docs/archive/README.md](docs/archive/README.md) maps them.
[docs/archive/project-context.md](docs/archive/project-context.md) and [docs/archive/dynamic-scrum.md](docs/archive/dynamic-scrum.md) hold what was left of the two old overview documents.

**Crediting Claude is allowed.** This replaces the "Never add AI attribution" rule under "Always follow these rules", the "no other text in the body"
rule in `git.md` for these lines, and "no AI attribution" in `pull-requests.md` (D-077). A commit may end with `Co-Authored-By:` and `Claude-Session:` lines, after a blank line
that follows the bullets; the commit hook accepts them. A pull request may end with a "Generated with Claude Code" line. Credit is optional.

**Branches of cloud threads.** A cloud session may only push to its own `claude/...` branch, which then takes the place of `sprint/NN-<summary>` (D-120).
The rules for sprint branches apply to it: commits have a body, history is not rewritten, and it reaches `main` only by a pull request the user merges.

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

**Formatting exceptions.** The frontend keeps Prettier, and Rust lines are at most 100 characters: see the [language rules](docs/dev-standards/rules/language.md).

**Commit scopes.** `context`, `exp`, `core`, `desktop`, and `sprint-N` for documents of one sprint (for example `docs(sprint-8)`).

**Issue titles.** GitHub issues start with `[Feature]`, `[Bug]`, `[Refactor]` or `[Documentation]`, then a descriptive title.
<!-- END FILL: notes -->
