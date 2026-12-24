# Handoff — sprint/08-standards-migration
_Last updated: 2026-12-24T03:05:41-05:00 · Tool: claude-code · Session: default_

## Active Task
Sprint 08: migrate Catalysta to dev-standards v1.3.1 (plan: `docs/scrum/sprints/sprint-08.md`). The PO approved the plan and S08-Q1 to S08-Q6 as recommended on 2026-12-24 (D-073). Work was stopped at the PO's request at the very start of B-001.

## Current State
**Done:**
- Sprint 7 merged to `main` (PR 11, `34602fe`) and tagged `v0.7.0` (tag pushed, no GitHub release).
- Sprint 08 plan, `docs/scrum/` skeleton, D-073 and the approval are committed and pushed (`8f19c1f`, `dd78521`, `7417e7b`).

**In flight:**
- B-001 Dev standards setup is In progress on `docs/scrum/KANBAN.md`, but none of its files exist yet. The script that would have written them was cancelled before it ran. The empty task branch was deleted.
- `cargo install cargo-audit --locked` was running and was stopped; whether it finished is unknown. Check with `cargo audit --version`.

**Tried and rejected:**
- none this sprint

## Next Steps
1. `git switch sprint/08-standards-migration && git switch -c chore/dev-standards-setup`.
2. Get dev-standards v1.3.1: the clone is in `C:\Users\popcheese\AppData\Local\Temp\claude\s\300659624279\scratchpad\dev-standards-src`; if it is gone, clone github.com/DeathScytheCoding/dev-standards again. Delete the clone when the sprint is handed off.
3. Build `AGENTS.md` from `AGENTS.template.md`: FIXED sections byte for byte, the rules part of `languages/rust.md` and `languages/javascript-typescript.md` pasted, and the FILL sections as B-001's criteria list. Points settled while drafting:
   - Rust commands run from the root, `npm` commands from `apps/desktop/frontend`; `npm run lint` does not type check, so list `npm run typecheck` too.
   - Project notes also keep: Rust width 100; every model request goes through `context::pipeline`; API keys only in the credential store; auto-approve only in `catalysta-exp`; the issue title prefixes from `style-guide.md` §7.1 (the only project-usable rule there that dev-standards lacks).
4. Add `.editorconfig` (template, plus `[*.rs]` width 100 and `[apps/desktop/frontend/**]` indent 2, width 100), `.gitattributes` (template plus the existing webm, mov, mxf, avi, mkv lines), the PR template and the commit hook. `.gitignore` already covers `.env`, `.env.*` and `!.env.example`. The template makes `.bat` files CRLF, so the comment in `run_app.bat` saying it is LF-ended must change.
5. Remove the files B-001 lists. `Projects/` is not empty as the plan says: it holds ignored files under `Projects/Catalysta/tmp/` (cargo.txt, clippy.txt, done.txt, fmt.txt, git.txt, node.txt, npm.txt and possibly more; the listing was cut at 10 lines). Look at them before deleting. `envcheck/` also holds an ignored `rustup-init.exe`; `tmp/rustup.txt` is ignored, not tracked.
6. Finish B-001 (hook test, gates), squash merge, then B-002 to B-006 in order.

## Key Decisions
- **Decision:** S08-Q1 to S08-Q6 as recommended (D-073) · **Why:** PO approval · **Alternative considered:** listed per question in the sprint file
- **Decision:** commits this sprint carry no AI attribution · **Why:** dev-standards rule the PO adopted; the new hook rejects such lines · **Alternative considered:** the earlier Co-Authored-By trailer

## Open Questions
- [ ] Two decisions share the ID D-071 in `docs/DECISIONS.md`: the EXP-1 gate ITERATE (2026-12-23) and the deferred coordinator projects, scrum store and Markdown memory direction (2026-12-21, commit `fc72575`). `docs/MASTER-SPEC.md`, D-021, D-024 and PB-051, PB-087 to PB-090 cite the second one. Suggested fix in B-002: renumber the 2026-12-21 entry to D-074 with a renumbering note. The PO has not been asked.
- [ ] The backlog runs to PB-090, not PB-086 as `docs/scrum/BACKLOG.md`'s notes on B-001 to B-006 say. Correct it in B-002.
- [ ] The PO asked whether the project can move to the new Claude Projects (cloud workspace with a coordinator and threads). Findings are below; the PO has not decided.

## Working Environment
- Branch: `sprint/08-standards-migration` · Base: `main`
- Commands to run: see "Verification commands" in the sprint file
- Known broken / skipped: no gates run this sprint; only docs have changed
- Changed files (`git diff --stat HEAD`):
  ```
  (clean after this checkpoint commit)
  ```

## Context for the next tool (3-5 sentences)
Catalysta is a Rust/Tauri coding agent whose differentiator is context management. Sprint 08 changes documents, repository settings and version numbers only, never product code, and keeps every existing ID and history entry. Until B-001 lands, `CLAUDE.md` is still the instruction file, but its Sprint 7 lines and its push rule are out of date for this sprint: the approved dev-standards process pushes the sprint branch and keeps task branches local. On Claude Projects, per code.claude.com/docs/en/claude-projects.md (public beta): the PO must start the move (`/send-to-project`, or the session menu's "Move to project"); cloud threads see only the pushed GitHub repo, start from the default branch, and cannot reach the local model server or the sibling `Catalysta-pilot` and `Catalysta-exp1-hidden` folders; threads run on the PO's computer through Remote Control probably can, though the docs do not confirm localhost access. Written by Claude Code; any tool may pick it up.
