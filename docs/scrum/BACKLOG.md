# Catalysta Backlog

Every piece of planned work, and what "done" means for each one. Items are never deleted or renumbered.
**Status is not kept here**: it lives only on [KANBAN.md](KANBAN.md).

**IDs:** new items use `B-001`, `B-002`, and so on. Items brought in from older planning files keep their original IDs.

**Priority:** `P1` next, `P2` soon, `P3` someday.

**Estimate:** story points on the scale 1, 2, 3, 5, 8, 13, comparing items with each other, not hours.
`13` means the item must be split before a sprint takes it. `TBD` means investigation is needed first (make that an item).
Re-estimate when you learn something that changes the work, and keep a dated note of the old estimate.

**Type:** the commit type the item will be squash merged as: `feat`, `fix`, `refactor`, `perf`, `style`, `docs`, `test`, `build`, `ci`, `chore`.

**Title:** a short noun phrase naming the feature or fix. It becomes the branch name (`feat/login-page`) and the commit title (`feat: login page`).

**Requirements:** each item names the spec IDs it delivers (`F-2`, `AC-4`) from [../SPEC.md](../SPEC.md).
Work that is not in the spec yet gets a spec change and a decision first.

## Definition of Ready

An item may move from Proposed to Ready only when:

- Its outcome for the user is clear.
- It has an ID, type, priority, estimate and spec references.
- Its acceptance criteria are observable and testable.
- Its dependencies and known risks are written down.
- It is estimated at 8 points or fewer, or has been split.
- An agent could start it without inventing major requirements. (Investigation can itself be an item.)

## Index

| ID | Title | Type | Priority | Points | Requirements |
| --- | --- | --- | --- | --- | --- |
| B-001 | Dev standards setup | chore | P1 | 3 | none (process) |
| B-002 | Project documents | docs | P1 | 8 | none (process) |
| B-003 | Formatter and linter setup | build | P1 | 3 | none (process) |
| B-004 | Code formatting | style | P1 | 1 | none (process) |
| B-005 | README layout | docs | P1 | 2 | none (process) |
| B-006 | Changelog | docs | P1 | 2 | none (process) |
| B-007 | Version tag names | chore | P1 | 1 | none (process) |

## Items

<!--
### B-001 Login page

- **Type:** feat
- **Priority:** P1
- **Estimate:** 5
- **Requirements:** F-1, AC-1
- **From idea:** Users should be able to sign in
- **Depends on:** none
- **Description:** A page where existing users sign in with email and password.
- **Acceptance criteria:**
  - A user with a valid email and password reaches the dashboard
  - A wrong password shows an error and does not say which field was wrong
  - The form works with the keyboard alone
- **Notes:** dated notes when the item changes (re-estimated, split, reworded), never erased
-->

### B-001 Dev standards setup

- **Type:** chore
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** none
- **Description:** `AGENTS.md` from the dev-standards template, `.editorconfig`, `.gitattributes`, commit hook, PR template and `.gitignore` additions; `CLAUDE.md` and `style-guide.md` folded in and removed; stray files removed.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-001 Dev standards setup"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-086) are converted into this file by B-002.

### B-002 Project documents

- **Type:** docs
- **Priority:** P1
- **Estimate:** 8
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** B-001
- **Description:** `docs/SPEC.md`, `DECISIONS.md`, `KNOWN_ISSUES.md`, `LESSONS.md`, `HANDOFF.md` and `docs/scrum/` converted from the old planning files, keeping every ID, decision, criterion and history entry.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-002 Project documents"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-086) are converted into this file by B-002.

### B-003 Formatter and linter setup

- **Type:** build
- **Priority:** P1
- **Estimate:** 3
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** B-001
- **Description:** rustfmt, toolchain and workspace lints as the Rust note says; the frontend keeps Prettier and ESLint (project exception).
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-003 Formatter and linter setup"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-086) are converted into this file by B-002.

### B-004 Code formatting

- **Type:** style
- **Priority:** P1
- **Estimate:** 1
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** B-001
- **Description:** The formatters run over the whole codebase; formatting changes only.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-004 Code formatting"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-086) are converted into this file by B-002.

### B-005 README layout

- **Type:** docs
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** B-001
- **Description:** `readme.md` rewritten as `README.md` in the dev-standards layout, keeping all its real content.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-005 README layout"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-086) are converted into this file by B-002.

### B-006 Changelog

- **Type:** docs
- **Priority:** P1
- **Estimate:** 2
- **Requirements:** none (process work; MIGRATE.md, dev-standards v1.3.1)
- **From idea:** the PO's dev-standards migration request (2026-12-20)
- **Depends on:** B-001
- **Description:** `CHANGELOG.md` with a section per tag, and every manifest at 0.7.0 to match the `v0.7.0` tag.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-006 Changelog"
- **Notes:** 2026-12-23: created with the Sprint 08 plan. The older items (PB-001 to PB-086) are converted into this file by B-002.

### B-007 Version tag names

- **Type:** chore
- **Priority:** P1
- **Estimate:** 1
- **Requirements:** none (process work; D-075)
- **From idea:** the PO's request of 2026-12-24 to fix the incorrect tags
- **Depends on:** none
- **Description:** The tags `v0.3.0` to `v0.7.0` replaced by `0.3.0` to `0.7.0` on the same commits.
- **Acceptance criteria:** in [sprints/sprint-08.md](sprints/sprint-08.md), section "B-007 Version tag names"
- **Notes:** 2026-12-24: created during Sprint 08.
