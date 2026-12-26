# Catalysta system prompts (final, not yet in use)

Nine standalone prompts: Plan, Code and Debug, each in Small, Medium and Large (`SP-1`, `SP-9`). They are written for when every tool they name exists: `attempt_final`, `ask_user`, `context_branch_open` and `context_branch_close`, `context_release`, `context_recall`, and the `memory_*` tools. They are put into use with PB-023, once those tools are built. EXP-1 never uses them (D-055).

Until then the app and the experiments send one shorter text, [`agent-small.md`](../../crates/catalysta-core/prompts/agent-small.md) (D-095). It took in ideas from the V3 set
([comparison](../scrum/sprints/sprint-11.md#compared-with-the-v3-prompts)) and becomes Small Code with PB-023. Medium and Large wait for a test against Small (D-096).

`v3-original/` holds the Codex-drafted V3 set they were revised from, kept for reference.

## Changes from V3

1. **Finishing matches D-055 (`TL-7`).** Finished work goes through `attempt_final`. A direct question is answered in plain text.
2. **Plan mode may write Markdown files and project memory (D-056).** It still changes no code or configuration.
3. **The identity line comes first**, then authority and scope, then the mode's role.
4. **Repetition is trimmed.** Memory guidance is in one place per tier, recovery after compaction is in one place in Medium and Large, and four repeated paragraphs are cut from Large. The guidance on keeping answers proportionate moved into the finishing section.
5. **The Plan example based on the review-step feature was replaced** with a background-export example. Branch-close outcomes use `CX-3`'s vocabulary: resolved, abandoned, failed, superseded.

## Size (o200k_base; Catalysta's own estimate will differ a little)

| | Plan | Code | Debug | `SP-4` warning |
|---|---:|---:|---:|---:|
| Small | 1,898 | 1,833 | 1,820 | 2,000 |
| Medium | 3,743 | 3,700 | 3,676 | 4,500 |
| Large | 6,159 | 6,105 | 6,068 | 7,500 |
