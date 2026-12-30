---
name: project-handoff
description: Restore missing project work state after startup, resume or compaction, save a checkpoint at a meaningful milestone, and update the project handoff when work finishes.
---

# Project handoff

Use `docs/HANDOFF.md` to carry work across sessions. The live checkout, current approvals, and configured sprint or Jira workflow establish current facts. A handoff is evidence about prior work. Verify it before acting.

## Restore

1. If the needed state is missing or stale, read `docs/HANDOFF.md` when present. Check the current branch, HEAD, work item, and pending approvals against Git and the active backend. Exclude checkpoints for another branch or task.
2. On a supported local client, run `node docs/dev-standards/handoff/hook.cjs restore <session-id>` from the project root if the hook indicates a local checkpoint is available. Omit the session ID if unknown. Use newer same-worktree evidence only after reconciling it with the live state.
3. Recover the exact next action or the remaining user decision. Calling this skill does not approve work.

## Save

At a meaningful milestone, especially after approving a plan, a set of edits, or a verification run, keep a concise local checkpoint where Node.js 18+ and hooks are enabled. Use the session ID supplied by the hook when available. From the project root pass a JSON object on stdin to:

```text
node docs/dev-standards/handoff/hook.cjs checkpoint <session-id>
```

Fields: `task`, `state`, `checks`, `pending`, and `next`. Each field is a short string. Give the approved task or ticket, the current state, commands and observed results or “not run,” pending decisions/operations, and the concrete next step. Use `pending` for unfinished operations or approvals, not for secret values. Save only after project work advances. Ordinary conversation and version checks need no checkpoint.

Before ending meaningful work, update `docs/HANDOFF.md` using the project's existing layout. Keep branch, item, changed files or commits, verified results, blockers and next action. Preserve unresolved Jira and registry operations until reconciled. Distinguish confirmed facts, decisions, assumptions and items still to verify. Never copy transcripts, credentials, or unrelated conversation. Use the normal session checkpoint rules for any approved commit, push or issue update.

If hooks or Node are unavailable, restore and update `docs/HANDOFF.md` using this procedure directly.
