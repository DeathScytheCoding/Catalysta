# Review of the automatic prompts (2026-12-26)

Every text that Catalysta writes to the model, checked against its own run records and published research. No prompt was changed.
The plan that follows from it is [Sprint 11](../scrum/sprints/sprint-11.md).

**Evidence read:** the code at `78a5548`; the ledgers of the re-run's four smoke runs and four build-check runs (used-up EXP-1 subjects, builds from before B-027 and B-028):
55 compaction summaries and 11 committed fold summaries. Counts marked _pattern_ come from a word match and are approximate.

## Answer

The summary prompts need work. The formatting is fine, but the content goes wrong: the summarizer never sees what the user asked for.
The tool descriptions are mostly good. The app sends no system prompt at all, so the experiments test a prompt that the app does not have.

## Every automatic text

| Text | Where | Verdict |
| --- | --- | --- |
| System prompt of the experiments (360 tokens) | `experiments/exp-1-rerun/system.md` | Good size. Lacks early running, not repeating a failed check, and what happens to older context |
| System prompt of the app | none (`apps/desktop/src-tauri/src/chat.rs` adds none, and the chat offers no tools) | Missing |
| Nine mode prompts, not in use | `docs/system prompts/` | Too long for this model: Small Code has about 145 sentences, 1,833 tokens. They name tools that do not exist yet. Many of their ideas are worth keeping: see the [comparison with V3](../scrum/sprints/sprint-11.md#compared-with-the-v3-prompts) |
| Compaction prompt | `context/compaction.rs`, `SUMMARIZER_PROMPT` | **Change** (findings 1 to 5) |
| Fold prompt | `context/folding.rs`, `FOLD_PROMPT` | **Change** (findings 1, 4 and 5) |
| Retry after an invalid summary | `context/pipeline.rs` | Change: it gives a token count, which models cannot aim at |
| Heading of a summary | `compaction::render`, `folding::render` | **Change** (finding 6) |
| Fallback digest | `compaction::fallback` | Keep; it gets the new heading |
| Work in progress section | `compaction::work_in_progress` | Keep; it comes from the ledger, not from the model |
| Stubs for shortened items, cap notice | `context/view.rs`, `tools/cap.rs` | Keep: short, and they say what to do |
| `context_recall`, `context_release` | `agent/context_tools.rs` | Change one: it says what recall does, not when to use it. No run used either tool |
| Ten workspace tools | `tools/*.rs` | Keep: each states its purpose, limits and next step |
| Cut-off notice, tool errors | `agent/mod.rs`, `tools/` | Keep: each names the cause and the fix |
| Probe question | `catalysta-exp/src/probe.rs` | Keep: experiment only |

## What the records show

1. **The summarizer is not shown the user's request.** User messages are pinned, so they are not among the replaced items, and only those are sent. It has to guess the task.
   In t3-guard-breakdown, Arm A, 11 of 17 "Task:" lines describe only exploring or reviewing. One says "no edit target stated", another "task goal still unclear".
   The task was to add a breakdown to an error. In ledgerly, Arm A, one says "no explicit change requested yet". Those two runs are the ones that read in circles (K-056).
   The guess stands next to the real request and contradicts it. This is a likely cause of K-056, not a proven one.
2. **Nothing asks for the next step.** The prompt asks for decisions, open issues and facts. The next step is only implied by the last thought.
3. **Old entries are never retired.** Each compaction adds its entries to the earlier ones, and the summarizer does not see those. About 18% of the entries repeat an
   earlier one in the same summary (795 of 4,422, _pattern_), up to a third late in a run. "Not yet implemented" can stand beside the entry saying it was done.
   40 of 55 summaries sit at the size limit (above 3,200 tokens, 15% of the input budget).
4. **"Decisions" fills with reading plans** ("Read lines 1-399 next"): about 15% of all decisions (_pattern_). In t3-guard-breakdown, Arm A, they were all of the decisions in the first four summaries.
5. **The fold prompt hides rules that the check enforces.** A fold is refused when it leaves out a changed file or an unrecovered failure. The harness knows both from the
   ledger and does not tell the model.
6. **The heading does not say whose work it is.** "8 earlier items were compacted into this digest" does not tell the model that it did this itself.
   In EXP-1 it once took its own half-finished rewrite for someone else's broken code and deleted it (K-041).

After a compaction, 136 of the next 228 tool calls (three steps each) read a file that had been read before, in 40 of 55 cases. Some of that is needed to edit.

**Fixed since EXP-1:** the summarizer sees the end of the reasoning (K-048, compaction only; folds still do not), changed files are filled in from the ledger, the work in progress
section, target size, shorter folds (K-058), and recall of everything behind a summary (K-060). None of them touches findings 1 to 6.

## What the research says

| Finding | Source | Weight here |
| --- | --- | --- |
| Damage from compaction depends on the prompt. With one summarizer, 16 to 19 of 22 repairs survived, by prompt. The best was a first-person handoff that aims at continuing | [Compact-Bench](https://arxiv.org/abs/2610.31710) | Large hosted models; differences of 1 to 3 tasks are small |
| Keeping the user's messages word for word and stating what was removed cut confident errors from 22% to 15% against a model-written summary, on a local 27B Qwen | [Transparent Context Compaction](https://arxiv.org/abs/2610.20116) | High: local Qwen. Catalysta already pins user messages. The figures are from the first version; the revision could not be opened |
| Codex, OpenCode and Pi ask for progress, constraints and next steps | [comparison](https://gist.github.com/badlogic/cd2ef65b0697c4dbe2d13fbecb0a0a5f) | Practice, not proof |
| Small models did worst with the question before a long text only (18 to 25 points lost for two of three). Best: describe the task before it, ask after it | [NeurIPS 2026 poster](https://neurips.cc/virtual/2026/173799) | High: 3B to 4B models. Catalysta puts everything before and nothing after |
| Models hit a token count within 10 in under 16% of cases; counting sentences worked better | [length tracking](https://arxiv.org/abs/2601.01768) | High: Qwen3 4B and 8B. Supports "at most N entries" |
| Forcing a JSON schema made every reply valid but lowered correct answers from 20% to 11% | [Constraint Tax](https://arxiv.org/abs/2605.26128) | Models under 3B. Prompted JSON already works here (55 of 55 valid), so no schema |
| Following instructions falls as they pile up: the weakest of three models went from 85% at 5 to 26% at 16 | [Instruction Stacking](https://arxiv.org/abs/2608.02639) | Hosted models; the direction speaks against the 145-sentence prompt |
| Long instruction files did not change correctness | [288 runs](https://arxiv.org/abs/2607.27250) | Hosted models, 17 tasks |
| Start with a minimal prompt and add rules for failures you have seen | [Anthropic](https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents) | Vendor advice; matches the row above |
| Richer tool descriptions: 6 points more success, 67% more steps, worse in 17% of cases | [tool descriptions](https://arxiv.org/abs/2602.14878) | Speaks against rewriting good ones |
| Agents rarely searched their own record until one standing rule told them when; that added 5 to 47 points on details | [the record](https://arxiv.org/abs/2611.39334) | Hosted models. Supports a "when to use" line for recall |

I read these through a page summarizer, not in full. None tests this model at this compression with a 32k window, so the wording has to be tested here (B-029).

## Noticed, not part of this

- Catalysta sends no sampling settings, so the model server's defaults apply. The [model card](https://huggingface.co/Qwen/Qwen4-35B-A3B) recommends temperature 1.0, top_p 0.95 and top_k 20 with thinking on. Worth checking in PolyStrata before the freeze.
- Building the summary's facts from the ledger instead of the model (PB-074, PB-075) may gain more than any wording. It is a feature and stays with EXP-2.
