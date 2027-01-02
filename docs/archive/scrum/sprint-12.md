# Sprint 12: Dev Standards 1.5.0

| Field | Value |
| --- | --- |
| Status | Merged 2026-12-30 (pull request 18, `fad4713`) |
| Branch | `claude/project-thread-oxi7z9`, cut from `main` at `5684f46` (S12-Q1) |
| Planned | 2026-12-30 |
| Approved | 2026-12-30 (D-120), S12-Q1 to S12-Q6 as recommended |
| Review passed | 2026-12-30 |
| Version | 0.8.0 → no release |
| Points | planned 12 (capacity about 24: Sprints 7 to 9 completed 24, 20 and 28); completed: 12 |
| Sprint goal | Catalysta follows dev-standards v1.5.0: a short `AGENTS.md` that points to rule files read when needed, named commands, a handoff that survives compaction, one local check script and a shorter CI, with every project exception kept |
| Traceability | UPGRADE.md (dev-standards v1.5.0); D-073, D-075, D-077 |
| Carried in | none; the open retro actions of Sprint 09 belong to the EXP-1 re-run (Sprint 10) |
| Not in this sprint | Moving planning to Jira; container publishing; any product code; any file of the folding test (loop, tools, prompts, plans); Sprints 10 and 11, which stay on their own branches |

## Why this sprint

The user asked for the new standards on 2026-12-26 and approved starting on 2026-12-29 ("Both, plus standards").
The installed version is 1.3.1; versions 1.4.0, 1.4.1 and 1.5.0 came out since.

## What changes in the project

| Version | Change | Effect here |
| --- | --- | --- |
| 1.4.0 | Optional Jira planning | None: planning stays in Markdown. Small wording changes in the templates |
| 1.4.0, 1.4.1 | Optional container publishing | None: Catalysta publishes no container |
| 1.5.0 | Rules split into files | `AGENTS.md` shrinks from about 570 lines to a page or two; the rules move to `docs/dev-standards/rules/` |
| 1.5.0 | Named commands | Seven commands: `capture-ideas`, `triage-backlog`, `plan-next`, `verify-work`, `commit`, `pr`, `standards` |
| 1.5.0 | Handoff skill and hooks | Work state is saved and restored around compaction and new sessions |
| 1.5.0 | Local checks before every push, leaner CI | One check script, used on the PC and by CI; see "CI today" |
| 1.5.0 | Merged branch cleanup | GitHub deletes a pull request's branch after its merge |

## Plan decisions for the user

| ID | Question | Recommendation |
| --- | --- | --- |
| S12-Q1 | Sprint 10 is still in progress, and the standards say to finish it first or ask. Where does the upgrade go? | Its own sprint from `main`, on this thread's branch. It touches no file the folding test uses. Sprint 10 merges `main` in when its runs allow; expected conflicts are a few rows in `HANDOFF.md`, `KANBAN.md`, `BACKLOG.md` and `DECISIONS.md` |
| S12-Q2 | Which tools get the commands: Claude Code, Codex, another folder (for example `.zoo/commands/`)? | Claude Code. The plain Markdown versions in `docs/dev-standards/commands/` are always installed, so any other tool can be pointed at them, and a layout can be added later |
| S12-Q3 | `HANDOFF.md` stays in the root since Sprint 08 (S08-Q1). The new hooks read only `docs/HANDOFF.md`. | Move it to `docs/HANDOFF.md`, drop the exception, and turn on the hooks for Claude Code. They need Node.js, which the frontend needs anyway |
| S12-Q4 | May CI change? | Yes, as under "Proposed CI" |
| S12-Q5 | May GitHub delete merged branches? | Yes, with GitHub's own setting. `main` is already protected against deletion and every other branch is temporary. You switch it on after the merge: Settings, General, Pull Requests, "Automatically delete head branches". Existing branches are not touched |
| S12-Q6 | Which project exceptions stay? | All: no `v` in version names (D-075), crediting Claude is allowed (D-077), Prettier and its style for the frontend, 100-character Rust lines. One is added: cloud threads use `claude/...` branches in place of `sprint/NN-...`, as Sprints 11 and 12 do |

## CI today

Measured on the last full runs (51980131835 and 51681645498, 2026-12-24 and 2026-12-26).

| Job | Time | Longest step |
| --- | --- | --- |
| Rust on Linux | 16 to 17 min | tests, 15 min in run 51980131835 |
| Rust on Windows | 8 to 10 min | tests, about 5 min in run 51980131835 |
| Frontend on Windows | about 1 min | |

- Every merge runs all jobs again on `main`, after the pull request passed them.
- A change to documents alone runs everything.
- CI installs the newest stable Rust, not the pinned 1.100.1. On 2026-12-24 Rust 1.101 broke `main` with no change of ours.
- The repository is public, so what is saved is mostly waiting time, not money.

## Proposed CI

- Run on pull requests only; no second run after the merge
- Use the Rust version pinned in `rust-toolchain.toml`
- Skip the builds when only documents changed: `docs/**`, `README.md`, `CHANGELOG.md` and `AGENTS.md`. Anything else, `experiments/` included, runs everything
- Add one last job, "CI result", that fails if a needed job failed or was cancelled, so it can be made the required check
- Run the two context soaks as separate processes, which `docs/LESSONS.md` records as faster
- Move the frontend job to Linux; the Windows Rust job stays, because the app is Windows-first
- Pin actions to commit SHAs, and give every job a time limit

## Items

Work in this order. Status is tracked on `KANBAN.md`; this table records what proves each item is done.

| ID | Title | Type | Points | Branch | Evidence of done |
| --- | --- | --- | --- | --- | --- |
| B-080 | Dev standards v1.5.0 | chore | 5 | `chore/dev-standards-v1-5-0` | By script: 2 of 2 FIXED sections identical, 25 of 25 managed files match their fingerprints, every old FILL line kept or reworded on purpose (9 lines), no broken links but one in a test prompt. Hooks answered start, both compaction events and stop on Linux, run from a subfolder. The commit hook rejected 2 bad messages and accepted 2 good ones, one with credit lines. `setup.cjs route`: `current` |
| B-081 | Local check script | build | 3 | `build/local-check-script` | On Linux, the desktop crate included: `rust` passes (469 tests, both context soaks among them, in one process each: 6 min 25 s and 8 min 50 s), `frontend` passes in 22 s, `docs` passes. Broken on purpose, each once: a badly formatted Rust file and a link to a missing file, both exit 1 |
| B-082 | Efficient CI | ci | 3 | `ci/efficient-ci` | Run 52670336213 on pull request 18: all five jobs pass with Rust 1.100.1 and the pinned actions; 10 min 43 s from first to last job, against 16 to 17 min before. The classifier passes its 10 tests (documents only, mixed, renamed, unknown path, changed mode, missing commit) and `actionlint` finds nothing. A documents-only pull request has not run yet |
| B-083 | Merged branch cleanup | chore | 1 | `chore/merged-branch-cleanup` | Inventory and mechanism in D-121; read from GitHub on 2026-12-30. Steps for the user on the board. The live check is pending |

IDs start at B-080, D-120 and K-075, because Sprints 10 and 11 use the ones before on their own branch.

## Acceptance criteria

### B-080 Dev standards v1.5.0

- [x] `AGENTS.md` built from the v1.5.0 template: FIXED sections identical, FILL sections filled, no `{{` left; planning backend Markdown, container publishing none
- [x] Every rule in the old FILL sections is in the new `AGENTS.md`, in `docs/dev-standards/rules/language.md` or in a linked project notes file; compared by script
- [x] Rule files, commands and the handoff skill are identical to the standards' copies, and `docs/dev-standards/install.json` lists them with matching fingerprints
- [x] The chosen command layouts are installed (S12-Q2)
- [x] `HANDOFF.md` is at `docs/HANDOFF.md`, every current link to it is updated, and the hooks answer start, compaction and stop events in a test (S12-Q3)
- [x] The commit hook, pull request template and sprint template carry the 1.5.0 changes and keep the project's exceptions; the hook still accepts Claude credit lines and rejects `bad message`
- [x] `setup.cjs route` reports `current`

### B-081 Local check script

- [x] One script runs format check, lint, type check, build and tests for Rust and the frontend, in Git Bash on Windows and on Linux
- [x] It fails when any check fails, shown by breaking one on purpose
- [x] `docs/CI.md` holds the policy, the commands and what cannot run on Linux

### B-082 Efficient CI

- [x] The points under "Proposed CI" are in the workflow, and its jobs call the check script
- [x] The change classifier is tested for documents only, mixed, renamed and unknown changes, and runs everything when in doubt
- [x] This sprint's pull request passes, and its times are recorded beside the ones above

### B-083 Merged branch cleanup

- [x] The branches, open pull requests and protection are listed, and the mechanism is recorded in `docs/DECISIONS.md`
- [x] The exact settings steps are given to the user; the live check is recorded as pending until the first merge after it

## Risks and dependencies

| Risk or dependency | Effect | Plan |
| --- | --- | --- |
| New dependencies | none | |
| Sprint 10 runs from its own branch | A change there would disturb the folding test | Nothing is pushed to it; no runs or builds on the user's PC |
| Your PC may hold untracked files in `.claude/` | Git refuses to overwrite them on the next pull | Named in the pull request, with what to do |
| No run on `main` after a merge | Two pull requests that pass alone could break together | Update a branch from `main` before merging when `main` has moved |
| Hooks on Windows cannot be tested in the cloud | A hook may not start there | It cannot block work: it reports the error and goes on. Left for the user to verify |

## Expected version bump

None: nothing a user of the app would notice changes.

## Verification commands

```
node <dev-standards>/setup.cjs route .
bash scripts/ci/check.sh
cargo audit
cd apps/desktop/frontend && npm audit --audit-level=moderate
```

---

## Checkpoints

| Date | Done since last checkpoint | Next | Blockers / decisions needed | Goal confidence |
| --- | --- | --- | --- | --- |
| 2026-12-30 | Sprint planned | Waiting for approval | Plan approval, S12-Q1 to S12-Q6 | Not assessed |
| 2026-12-30 | Plan approved (D-120) | B-080 | none | High |
| 2026-12-30 | B-080 to B-083 built, pull request 18 opened as a draft, review and retro written | The user's merge | The checks in the Verify table; K-076 | High |

## Review

- **Date:** 2026-12-30
- **Outcome:** Accepted with items left to verify

| Check | Result | Notes |
| --- | --- | --- |
| Acceptance criteria, every item | Pass | Evidence per item in the Items table |
| Test suite | Pass | Linux: 469 Rust tests, both context soaks included, and the frontend tests. Windows: the pull request's Rust job |
| Formatter | Pass | `cargo fmt --all --check`, `npm run format:check`, through the check script |
| Linter | Pass | clippy on the whole workspace, `npm run lint`, `npm run typecheck` |
| Full diff read (style, debug code, secrets) | Pass | No product code changes. The files copied from the standards match their fingerprints |
| Security audit | Findings reported | `cargo audit`: 2 advisories, both `tiny_http`; `npm audit`: 1, `minimatch` (K-076). This sprint changes no dependency |
| Branch and commit rules | Pass | The branch is `claude/...` (S12-Q6) |
| README and docs up to date | Pass | Every link between documents resolves |
| KANBAN.md matches reality | Pass | 110 items, each once in the backlog and once on the board |
| Checks that could not run here | Listed | The hooks and the check script on the user's Windows PC (K-075) |

### Problems found and fixed

- the check script made a Linux build write a schema file that must not be committed; `.gitignore` now leaves it out
- 2026-12-30, found by the Codex review of the pull request: two soaks in separate processes could pick the same port and share a mock. Each mock now picks its own port (`fix: shared mock port between soaks`), so both run side by side in a plain `cargo test`, and the separate processes planned under "Proposed CI" are no longer needed

### Left for the user to verify

- B-080: start a new Claude Code session on Windows and check that no hook error appears
- B-081: run `bash scripts/ci/check.sh` once in Git Bash on Windows, when no EXP-1 run is going
- B-083: after the merge, Settings, General, Pull Requests, "Automatically delete head branches"; the next merged branch disappears

### Carried over

- none

## Retrospective

### What worked

- Asking the plan's six questions on one card; the answer came within minutes
- Running the two context soaks side by side, which took about six minutes off CI

### What did not work

- The board, backlog, decisions and known issues are edited on two branches at once, so Sprint 10 will meet conflicts when it merges `main`. The rows only add up, but someone has to join them

### Improvement actions

Carried into the next sprint's plan.

| Action | Owner | Due | Status |
| --- | --- | --- | --- |
| Update `tiny_http` and `minimatch`, and decide about `chrono` (K-076) | User decides, agent does it | Next sprint plan | Open |
| Check that the first documents-only pull request skips the builds and still gets a passing "CI result" | Agent | That pull request | Open |

### Added to LESSONS.md

- none new; the notes on the context soaks and the Linux schema file were brought up to date
