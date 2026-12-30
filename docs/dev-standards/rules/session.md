# Session and checkpoint rules

## Start of project work

Do these in order before starting project work. For a standards check alone, follow maintenance.md.
If work state is missing or stale after startup, resume or compaction, follow the project-handoff skill.

If container publishing is registry, first read `docs/docker/WORKFLOW.md` and `docs/docker/CONFIG.yml`.
That profile overrides implementation base/PR target, release preparation, merge acceptance and
post-merge release checks: use development for integration, main for stable promotion. Check the
actual CI and registry results before recording Done or released. The selected planning backend,
approval, review, testing, security and Git history rules still apply.

If the planning backend is Jira, read and follow `docs/jira/WORKFLOW.md` and `docs/jira/CONFIG.yml`
instead of the Markdown-specific session, Scrum and release tagging steps below. Verify the
connector and project mapping, reconcile pending changes and inspect current Jira work. The
shared specification, decisions, Git, Definition of Done, review checks, style, testing and security rules still apply.
A missing Jira connection is a blocker, not permission to rebuild the Markdown board.

For Markdown projects:

1. Read AGENTS.md, then `docs/HANDOFF.md`, `docs/LESSONS.md`, `docs/KNOWN_ISSUES.md`, `docs/scrum/KANBAN.md`
   and the newest file in `docs/scrum/sprints/`. Read the parts of `docs/SPEC.md` and `docs/scrum/BACKLOG.md` that the current work touches.
2. Run `git fetch --all --tags --prune` and `git status`. Do not start work with uncommitted changes you did not make; ask the user about them.
3. Run the **release tagging check** (read releases.md → "Releases and tags").
4. Work out where the project is in the scrum cycle from the newest sprint file's `Status` and the handoff, and continue from there.
   If the status is `Planned`, the plan is waiting for approval: do not start work.

## End of project work

For Jira projects, follow the checkpoint and handoff requirements in `docs/jira/WORKFLOW.md`,
including any pending/uncertain Jira updates. Do not mirror the board in a file.

For Markdown projects, use the project-handoff skill to update `docs/HANDOFF.md` before stopping
after meaningful work. When a sprint branch exists:

1. Add a row to the sprint file's **Checkpoints** table.
2. Record any new decisions in `docs/DECISIONS.md` and any new problems in `docs/KNOWN_ISSUES.md`.
3. Commit `docs: sprint NN checkpoint` on the sprint branch and push.

Without a sprint branch, leave the handoff for the next approved branch. Ordinary questions and
read-only standards checks do not need a handoff update or a checkpoint commit.
