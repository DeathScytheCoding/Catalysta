# Sprint 08: Standards Migration

| Field | Value |
| --- | --- |
| Status | Merged |
| Branch | `sprint/08-standards-migration`, cut from `main` at `34602fe` (the Sprint 7 merge, tagged `v0.7.0`) |
| Planned | 2026-12-23 |
| Approved | 2026-12-24 (D-073), S08-Q1 to S08-Q6 as recommended |
| Review passed | 2026-12-24 |
| Version | v0.7.0 → no release (the manifests are brought up to 0.7.0 to match the existing tag; see "Expected version bump") |
| Points | planned 19, 20 since 2026-12-24 with B-007 (capacity 31: Sprints 5 to 7 completed 34, 35 and 24); completed: 20 |
| Sprint goal | Catalysta follows dev-standards v1.3.1: one `AGENTS.md`, the standard project documents and `docs/scrum/` board, the formatter and linter set up as the language notes say, a README and changelog in the standard layout, with every existing ID, decision, criterion and history entry kept |
| Traceability | MIGRATE.md (dev-standards v1.3.1) steps 5 and 6; the PO's migration answers of 2026-12-20 (recorded with this plan's approval); D-071 (EXP-1 ITERATE: project memory stays gated) |
| Carried in | Sprint 7's retro actions: check that every threshold is reachable and every probe can discriminate before freezing (applies to the EXP-1 re-run, not this sprint; carried in `docs/scrum/IDEAS.md` until the remediation sprint is planned) |
| Not in this sprint | Any product code change; the EXP-1 remediation sprint and re-run (D-071); the refactor sprint (D-052); new backlog ideas (the PO asked for none); switching the frontend from Prettier to ESLint formatting (kept as a project exception) |

## Why this sprint

The PO authorized the dev-standards migration as Sprint 08, to start once Sprint 7 merged (2026-12-20). Sprint 7 is merged and EXP-1's gate is decided, so no planning file is in flight. Doing it now, before the remediation sprint, means the remediation sprint is the first one planned on the new board.

## Plan decisions for the user

| ID | Question | Recommendation |
| --- | --- | --- |
| S08-Q1 | You decided `HANDOFF.md` stays in the repository root (the session-handoff skill expects it there). The FIXED "Start of every session" section of `AGENTS.md`, which cannot be edited, tells agents to read `docs/HANDOFF.md`. | Keep it in the root as you decided, and add a Project note: "`HANDOFF.md` is at the repository root (session-handoff skill); wherever this file says `docs/HANDOFF.md`, use it." |
| S08-Q2 | How do the old statuses map onto the board? | Done → **Done**. Sprint 7's five items (in review, now merged after your review) → **Done**. Backlog items that are unscheduled or "After EXP-1" → **Ready**, in the old backlog's order. Items gated by EXP-1 (project memory PB-035, PB-045, PB-046; branch tools PB-073; LongMemEval-V2 PB-085, which needs project memory) → **Deferred**, "gated by the EXP-1 re-run (D-071)". Post-MVP and v2 items → **Deferred**. |
| S08-Q3 | `DYNAMIC-SCRUM.md` §2 (operating rules, accountabilities, events, working agreements), §3 (Definition of Ready), §4 (Definition of Done), §9's maintenance rules and §10 (agent startup procedure) restate what `AGENTS.md` now covers. | Drop them in favour of `AGENTS.md`, except the project-specific rules, which move to "Project notes": no scored EXP-1 run without your go-ahead; a Decisions Log entry for any weakened threshold; LF endings; the EXP-1 gate's hold on project memory. The full text stays readable in git history and in `docs/archive/dynamic-scrum.md` (below). |
| S08-Q4 | Where do the files that are not backlog, board, sprint, spec, decisions or issues go? | `plans/orchestration-and-context-management-plan.md` → `docs/design/orchestration-and-context-management-plan.md` (cited as OCM). `plans/pb-001…pb-005-*.md` (Sprint 1 item plans) → `docs/archive/plans/`. What is left of `DYNAMIC-SCRUM.md` after the split (vision, refinement notes §5.2–5.2e, roadmap §5.3, risks §7b, milestones §8, change log) → `docs/archive/dynamic-scrum.md`, linked from `BACKLOG.md` and `AGENTS.md`. `docs/experiments/`, `docs/research/`, `docs/design/`, `docs/system prompts/` and `experiments/` stay where they are and are linked from `BACKLOG.md`. |
| S08-Q5 | `envcheck/` (a `rustup-init` installer script and notes from Sprint 1's toolchain setup) and `tmp/rustup.txt` are tracked but were not in your list of stray files. | Delete both: they only recorded the first toolchain install, which `rust-toolchain.toml` now pins. Keep them if you want the record. |
| S08-Q6 | The workspace lints the Rust note asks for include `unsafe_code = "warn"`. `tools/command.rs` uses `unsafe` for the Windows job object that kills a command's whole process tree (there is no safe API), and clippy runs with `-D warnings`. | Turn the lint on and allow `unsafe_code` on that one module, with a comment saying why, and a `// SAFETY:` comment on each `unsafe` block as the Rust note requires. |

## Items

Work in this order. Status is tracked on `KANBAN.md`; this table records what proves each item is done.

| ID | Title | Type | Points | Branch | Evidence of done |
| --- | --- | --- | --- | --- | --- |
| B-001 | Dev standards setup | chore | 3 | `chore/dev-standards-setup` | FIXED sections compared with the template by script: 10 of 10 identical; no `{{` left; the hook rejected `bad message` and a `Co-Authored-By` line and accepted `chore: project setup` with a bullet body. `Projects/` and `tmp/rustup.txt` were never tracked, so they remain on the PO's machine |
| B-002 | Project documents | docs | 8 | `docs/project-documents` | Script checks: 97 items, each once in the backlog and once on the board; every old backlog text, estimate and priority found in `BACKLOG.md`; no `D-`, `PD-`, `OD-` or `K-` ID lost or repeated; every relative link resolves (`README.md` with B-005). Code changes are comments only. The two-commit history (moves, then conversion) was on the task branch |
| B-003 | Formatter and linter setup | build | 3 | `build/formatter-and-linter-setup` | `rustfmt.toml`, `rust-toolchain.toml`, the workspace lints and the `SAFETY` comments already matched the Rust note; the workspace version was the missing part. On Linux: fmt, clippy, `npm run lint`, `npm run typecheck` and `npm run format:check` clean; 443 Rust tests (both context soaks included) and 55 frontend tests pass |
| B-004 | Code formatting | style | 1 | `style/code-formatting` | 2026-12-24: `cargo fmt --all` and `npm run format` changed no file, so there is no `style: code formatting` commit; the test results are B-003's |
| B-005 | README layout | docs | 2 | `docs/readme-layout` | Script check: every line of the old file is in the new one, apart from headings, status notes brought up to date and the replaced Getting Started text; the Benchmarks section is word for word; the diagram is now a `mermaid` block |
| B-006 | Changelog | docs | 2 | `docs/changelog` | Seven sections, one per tag, dated by the tagged commits; `git ls-remote --tags origin` compared. The workspace, `package.json`, `package-lock.json` and `tauri.conf.json` are all at 0.7.0; frontend tests, build, clippy and fmt pass |
| B-007 | Version tag names | chore | 1 | none (tags only; the documents change with B-001, B-002 and B-006) | 2026-12-24: the PO pushed the new tags and deleted the old ones; `git ls-remote --tags origin` lists `0.1.0` to `0.7.0`, each on the listed commit, and no `v` tag |

_2026-12-24: B-007 added at the PO's request (D-075). Version tags have no `v`: wherever this plan, written before that decision, names a tag `v0.N.0`, read `0.N.0`._

No test setup item: the workspace already has 461 Rust tests and 55 frontend tests.

## Where each old planning file goes

| Old file | Goes to | Item |
| --- | --- | --- |
| `CLAUDE.md` | `AGENTS.md` (kept rules in Project notes), then removed | B-001 |
| `style-guide.md` | `AGENTS.md` (dev-standards wins; project-specific rules in Project notes), then removed | B-001 |
| `docs/MASTER-SPEC.md` | `docs/SPEC.md` | B-002 |
| `docs/DECISIONS.md` | stays, template layout | B-002 |
| `docs/KNOWN_ISSUES.md` | stays, template layout | B-002 |
| `docs/DYNAMIC-SCRUM.md` §5.1 (ordered backlog) | `docs/scrum/BACKLOG.md` (items) and `docs/scrum/KANBAN.md` (status, S08-Q2) | B-002 |
| `docs/DYNAMIC-SCRUM.md` §2, §3, §4, §9 rules, §10 | `AGENTS.md` (dropped where it already covers them; project rules to Project notes, S08-Q3) | B-001, B-002 |
| `docs/DYNAMIC-SCRUM.md` §6, §7, §7a (Sprints 1 to 3) | appended unchanged to `docs/scrum/sprints/sprint-01.md` … `sprint-03.md` | B-002 |
| `docs/DYNAMIC-SCRUM.md` §1, §5.2–§5.2e, §5.3, §7b, §8, change log | `docs/archive/dynamic-scrum.md` (S08-Q4) | B-002 |
| `plans/sprint-1.md` … `plans/sprint-7.md` | `docs/scrum/sprints/sprint-01.md` … `sprint-07.md`, renamed only (Sprint 7 marked Merged, tagged `v0.7.0`) | B-002 |
| `plans/orchestration-and-context-management-plan.md` | `docs/design/orchestration-and-context-management-plan.md` | B-002 |
| `plans/pb-001-*.md`, `pb-002-*.md`, `pb-003-*.md`, `pb-005-*.md` | `docs/archive/plans/` | B-002 |
| `PROJECT_CONTEXT.md` | `docs/LESSONS.md` (landmines, pitfalls, dead ends), `AGENTS.md` (commands, layout), `HANDOFF.md` (resume point), rest to `docs/archive/`; then removed | B-002 |
| `HANDOFF.md` | stays in the root (S08-Q1), template layout | B-002 |
| `readme.md` | `README.md` | B-005 |

## Acceptance criteria

### B-001 Dev standards setup

- [x] `AGENTS.md` built from the template: every FIXED section copied exactly with its markers, every FILL section filled, the Rust and the JavaScript and TypeScript language rules pasted, `{{STANDARDS_VERSION}}` set to 1.3.1, no `{{` left
- [x] Commands table filled with commands that run in this project: `cargo fetch` and `npm install` (in `apps/desktop/frontend`), `run_app.bat`, `cargo test --workspace` and `npm test`, `cargo fmt --all` and `npm run format`, the Rust lint pair and `npm run lint && npm run typecheck`, `cargo audit` and `npm audit --audit-level=moderate`
- [x] Project notes keep: the EXP-1 rules (no scored run without the PO's go-ahead; project memory gated by the re-run, D-071), a Decisions Log entry for any weakened threshold, LF endings, the HANDOFF location (S08-Q1), the Prettier exception (single quotes, 2-space indent), the commit scopes in use (`context`, `exp`, `core`, `desktop`, `sprint-N` docs), and the K-019 rule (build the workspace before tests)
- [x] `CLAUDE.md` removed once `AGENTS.md` holds everything in it
- [x] `style-guide.md` folded into `AGENTS.md` (dev-standards wins where they conflict; what is project-specific goes in Project notes) and removed
- [x] `.editorconfig` (template plus the language notes' lines), `.gitattributes` merged with the template (the existing LF rule kept), `.github/pull_request_template.md`, `.githooks/commit-msg` (executable), `.gitignore` additions (`.env`, `.env.*`, `!.env.example`)
- [x] `git config core.hooksPath .githooks`; the hook rejects `bad message` and accepts `chore: project setup` with a bullet body
- [x] Stray files removed: `out.txt`, `out2.txt`, `out3.txt`, the empty `Projects/` folder, `build_test.bat`, `cargo_env.bat` (and `envcheck/`, `tmp/` if S08-Q5 is approved); `run_app.bat` kept

### B-002 Project documents

- [x] Two commits on the task branch: first every move with `git mv` and nothing changed inside, then the conversion
- [x] Moves: `docs/MASTER-SPEC.md` → `docs/SPEC.md`; `docs/DECISIONS.md` and `docs/KNOWN_ISSUES.md` stay; `docs/DYNAMIC-SCRUM.md` → `docs/scrum/BACKLOG.md` (the part holding most of it), then split; `plans/sprint-1.md` … `plans/sprint-7.md` → `docs/scrum/sprints/sprint-01.md` … `sprint-07.md`; the other files as S08-Q4
- [x] `BACKLOG.md` in the template layout: every PB item kept with its ID, estimate, priority and acceptance criteria word for word; titles of items not done rewritten as noun phrases with the old title in Notes; spec references kept
- [x] `KANBAN.md`: every backlog item exactly once, placed as S08-Q2; this sprint's B-001 to B-006 in **Sprint planned** until each moves
- [x] `sprints/sprint-01.md` … `sprint-07.md` moved and renamed only; Sprints 1, 2 and 3, which also have sections in `DYNAMIC-SCRUM.md` §6, §7 and §7a, get those sections appended unchanged; `SPRINT_TEMPLATE.md` copied unchanged; `IDEAS.md` from the template
- [x] `SPEC.md` keeps its structure and every ID; a "How to use this document" section added
- [x] `DECISIONS.md` and `KNOWN_ISSUES.md` in the template layout with every entry and ID kept; new entries continue at D-073 and K-044
- [x] `docs/LESSONS.md` from `PROJECT_CONTEXT.md`'s landmines, pitfalls and dead ends; build commands and layout to `AGENTS.md`; "Resume here" to `HANDOFF.md`; anything left to `docs/archive/`; then `PROJECT_CONTEXT.md` removed
- [x] Every link to a moved file updated, in docs and in code comments (for example `docs/MASTER-SPEC.md §3.6` in `Cargo.toml`)
- [x] `plans/` removed once empty

### B-003 Formatter and linter setup

- [x] `rustfmt.toml` and `rust-toolchain.toml` checked against the Rust note (both already match: stable options, `1.100.1` pinned)
- [x] Workspace `Cargo.toml`: `[workspace.package] version`, `[workspace.lints.rust] unsafe_code = "warn"`, `[workspace.lints.clippy] all = "warn"`; every member uses `version.workspace = true`, `edition.workspace = true` and `[lints] workspace = true`
- [x] `unsafe_code` allowed on `tools/command.rs` only, with a comment, and a `// SAFETY:` comment on each `unsafe` block (S08-Q6)
- [x] Frontend keeps Prettier (project exception) and its existing ESLint config; nothing removed
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `npm run lint`, `npm run format:check` and both test suites pass

### B-004 Code formatting

- [x] `cargo fmt --all` and `npm run format` run over the whole codebase; the commit holds formatting changes only (or none, which is recorded)
- [x] Full test suites pass after it

### B-005 README layout

- [x] `readme.md` → `README.md` in the dev-standards layout, keeping all its real content, including the Benchmarks section and its reporting rules (D-070)

### B-006 Changelog

- [x] `CHANGELOG.md` with one section per tag: v0.7.0 (Sprint 7, PR 11), v0.6.0 (Sprint 6, PR 8), v0.5.0 (Sprint 5, PR 6), v0.4.0 (Sprint 4, PR 5), v0.3.0 (Sprint 3, PR 4), 0.2.0 and 0.1.0 (written for a user, from the sprint reviews, tags and commits); `Earlier changes were not recorded.` where history is missing
- [x] Every manifest at 0.7.0: the workspace version (B-003), `apps/desktop/frontend/package.json` (with `npm version 0.7.0 --no-git-tag-version`), `apps/desktop/src-tauri/tauri.conf.json`

### B-007 Version tag names

Added 2026-12-24 at the PO's request (D-075).

- [x] Tags `0.3.0` to `0.7.0` exist on GitHub, each on the commit its `v`-prefixed tag pointed to: `379433b`, `b5b1a22`, `a4a2082`, `493ceea`, `34602fe`; `0.1.0` and `0.2.0` are unchanged
- [x] Tags `v0.3.0` to `v0.7.0` are deleted, only after the new ones are confirmed
- [x] `AGENTS.md` Project notes record the exception to dev-standards, and `CHANGELOG.md` names versions without the `v`

## Risks and dependencies

| Risk or dependency | Effect | Plan |
| --- | --- | --- |
| New dependencies | none (`cargo-audit` is a tool installed once, not a project dependency) | |
| Moving about 20 files breaks links in docs and code comments | Readers land on missing files | Search for every old path after the moves; part of B-002's criteria |
| The board has about 90 items to place | A misplaced or duplicated row | Check that every ID in `BACKLOG.md` appears once on `KANBAN.md` with a script before the review |
| The commit hook rejects the trailer this repository's commits used so far | Earlier habits fail the hook | The new `AGENTS.md` forbids AI attribution; this sprint's commits carry none. _2026-12-24: the PO allowed crediting Claude again (D-077), so commits from then on may carry it_ |
| Workspace lints surface new warnings under `-D warnings` | Clippy fails | Fix each one in B-003; `clippy::all` is already the default set, so few are expected |

## Expected version bump

None: nothing a user would notice changes, so the migration makes no release. The manifests still say 0.1.0 although `v0.7.0` is tagged (all sprint tags were added on 2026-12-20 without bumping them); B-003 and B-006 set them to 0.7.0, which is a correction, not a new version.

## Verification commands

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace
cargo test --workspace
cd apps/desktop/frontend
npm run lint
npm run typecheck
npm run format:check
npm test
npm run build
```

---

## Checkpoints

| Date | Done since last checkpoint | Next | Blockers / decisions needed | Goal confidence |
| --- | --- | --- | --- | --- |
| 2026-12-23 | Sprint planned | Waiting for approval | Plan approval, S08-Q1 to S08-Q6 | Not assessed |
| 2026-12-24 | Plan approved (D-073) | B-001 | none | High |
| 2026-12-24 | Stopped at the PO's request; B-001 started, no files written yet | B-001 from the start | Duplicate ID D-071 to resolve in B-002 (see `HANDOFF.md`) | High |
| 2026-12-24 | B-001 to B-007 done, review and retro written | Pull request, then the PO's merge | D-074 renumbering to confirm | High |

## Review

- **Date:** 2026-12-24
- **Outcome:** Accepted with items left to verify

| Check | Result | Notes |
| --- | --- | --- |
| Acceptance criteria, every item | Pass | Evidence per item in the Items table. The ignored files on the PO's machine are left for the PO |
| Test suite | Pass on Linux | 443 Rust tests, both context soaks included, and 55 frontend tests. The Windows-only tests run in the pull request's CI. The soaks ran on the B-003 code; later commits change no Rust code |
| Formatter | Pass | `cargo fmt --all --check`, `npm run format:check` |
| Linter | Pass | clippy on the whole workspace with `-D warnings`, `npm run lint`, `npm run typecheck`; `npm run build` also passes |
| Full diff read (style, debug code, secrets) | Pass | Code changes are comments only; the rest is documents, settings and version numbers. Moved documents were compared with the old ones by script |
| Security audit | Findings reported | `cargo audit`: 4 (K-044). `npm audit`: 13, development tools only (K-045). They were there before this sprint; dependency changes were not in its scope |
| Branch and commit rules | Pass, one old exception | The plan commit `8f19c1f`, pushed before the hook existed, has bullets that start with a capital letter and end with a period |
| README and docs up to date | Pass | Every relative link resolves |
| KANBAN.md matches reality | Pass | 97 items, each once in the backlog and once on the board |
| Checks that could not run here | Listed | Windows-only tests and launching the app (K-046) |

### Problems found and fixed

- `v` tags `v0.3.0` to `v0.7.0` replaced at the PO's request (B-007)
- two decisions with the ID D-071; the older one is now D-074
- three statements in `PROJECT_CONTEXT.md` that were no longer true (the only stylesheet, the `tokio-util` warning, the database version) went to the archive instead of `docs/LESSONS.md`
- the ban on crediting Claude, which came in with dev-standards, was lifted at the PO's request (D-077)

### Left for the user to verify

- B-001: delete the ignored leftovers on your machine (`Projects/`, `envcheck/`, `tmp/rustup.txt`), and run `git config core.hooksPath .githooks` in your clone
- B-002: confirm the D-074 renumbering
- B-003: the pull request's Windows CI job is green
- B-005: look at the rendered README on GitHub
- start the app once with `run_app.bat`, whose line endings are now CRLF

### Carried over

- none

## Retrospective

### What worked

- Checking the converted documents against the old ones by script: every ID, estimate and text was compared, not sampled

### What did not work

- The migration tags were created with a `v` that the PO did not want; the naming was never asked before they were pushed

### Improvement actions

Carried into the next sprint's plan.

| Action | Owner | Due | Status |
| --- | --- | --- | --- |
| Before freezing the EXP-1 re-run, check that every threshold is reachable and every probe can discriminate (from Sprint 7) | Agent | EXP-1 re-run | Carried into Sprint 09 (B-013, B-014) |
| Decide when to update the dependencies in K-044 and K-045 | User | Next sprint plan | Open |

### Added to LESSONS.md

- building the desktop app on Linux writes a `linux-schema.json` that must not be committed
- the two context soaks run in half the time as separate processes
