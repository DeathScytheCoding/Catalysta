# Todo list, goal and finishing: how others build them (2026-12-29)

The user asked for a todo list, a `/goal` and `attempt_final`, built after research. Their assumption to check: a goal is verified when the agent calls `attempt_final`.

## Is a goal checked when the agent submits?

**Mostly yes.** The check belongs to the moment the agent wants to finish. Two things need adding: agents also stop without submitting, and the agent should not be the one who judges.

| Tool | When the goal is checked | Who checks |
| --- | --- | --- |
| [Claude Code `/goal`](https://code.claude.com/docs/en/goal) | Each time Claude finishes a turn. There is no submit tool | A separate small model, from the condition and the conversation. It runs nothing. Verdicts: not yet met (its reason guides the next turn), met, impossible |
| [Codex goals](https://github.com/openai/codex/blob/main/codex-rs/ext/goal/templates/goals/continuation.md) | When the model calls `update_goal`. If a turn ends without it, Codex starts another | The model itself, after a written audit: every requirement needs current evidence |
| [Mingbird](https://arxiv.org/pdf/2610.02001), for small local models | Before a finish is accepted | The harness: the task's own tests, open plan entries, the task text shown again |

Our own runs show why the submit tool alone is too narrow: the agent often stops with a plain reply while requirements are missing. So Catalysta checks both.

## What helps when finishing

| Finding | Source | Used as |
| --- | --- | --- |
| A separate critic that sees the task and the changes helped most: 5.9 to 9.5 points on Terminal-Bench, 3.9 to 6.6 on SWE-bench. Gates where the agent checks itself at the end gave 0.7 to 6.2, and those that refuse cost 1.5 to 1.8 times as much | [Rethinking Verification](https://arxiv.org/pdf/2610.34577), seven models | The goal is checked in a request of its own, with the changes and without the conversation |
| Models judge their own work too kindly when it stands in the same conversation; a fresh one avoids it | [Self-attribution bias](https://arxiv.org/html/2603.04582) | The same |
| A judge that only reads still accepted 44% of steps back; results from outside the model did better | [Agent loops](https://arxiv.org/abs/2607.25152) | A goal can hold commands. The harness runs them, and they come first |
| Refusing an unfinished end, with the next action, took a 2B model from 0.71 to 0.86; a reminder alone showed no clear effect | Mingbird, 18 tasks | Refusals name what is missing and what to do |
| Guidance in a user message is followed far more often than in a tool result | [the loops note](2026-12-26-harness-loops.md) | Why a finish is refused stands in a note, not in the tool's result |

## Todo lists

| Finding | Source | Used as |
| --- | --- | --- |
| Planning took a 30B model from 13.6% to 25.2% on SWE-bench. Larger models got cheaper, not better | [Harness Design](https://arxiv.org/pdf/2609.20804), four models | Worth having for our 35B model |
| One call replaces the whole list; three states; one entry in progress | [Codex](https://github.com/openai/codex/blob/main/codex-rs/core/src/tools/handlers/plan_spec.rs), [Roo Code](https://roocodeinc.github.io/Roo-Code/features/task-todo-list/) | The same |
| Pushy wording ("when in doubt, use it") made a Qwen model argue with itself | [OpenCode issue](https://github.com/anomalyco/opencode/issues/48111), one report | A short description that says when not to use it |
| Rewriting a list all the time took about 30% of Manus's tokens | [Manus, part 2](https://www.philschmid.de/context-engineering-part-2) | At most 30 short entries, and no request to update at every step |
| Roo Code shows the list with every request, and can refuse to finish with open entries (off by default) | Roo Code's documentation | Shown again only when it left the context or after 25 steps. Open entries refuse twice at most |

## What was built

- **`todo_write(todos)`.** The list is the last valid call in the ledger. When folding, compaction, truncation or the sliding window takes it out of sight, the pipeline sends it again with that very request, and counts it before the guard decides. The same in every arm.
- **`attempt_final(message)`.** It ends the run. Beside other calls nothing runs, because the model has not seen their results; only a last `todo_write` may go with it.
- **The goal.** Words, commands, or both. Only the user sets it. It stands in front of the request, in a message that is never compacted.
- **The order when the agent wants to finish,** by `attempt_final` or a plain reply: open todo entries (2 refusals at most), the goal's commands, then the separate check. An unmet goal sends the agent back at most 5 times, and only once more if it did nothing in between. The run then ends with the goal recorded as `unmet`.
- **The separate check** sees the goal, the request, the documents they name, the changes, the commands run since the last change with their output, and its earlier findings. A finding counts only if it quotes the goal, the request or a document. After two unusable answers the goal is recorded as `unverified`.

**Left out:** `ask_user` (nobody answers in a headless run, and the app has no agent yet), a tool for the model to set goals, branches that the model declares (PB-073, waits for the gate), web search (its own idea).

## What is not known

- **Nothing here has run on the real model.** The user's PC was not free. The tests use scripted replies.
- The check is made by the same 35B model. How often it misses a fault or reports a false one is the biggest open question. Recorded runs with known scores could answer it before a full run: check their final state and compare.
- One check costs a request of up to half the input budget plus its thinking, and the server then reads the agent's context anew.
- Files changed by a command, not by a file tool, are not shown to the check.
- The numbers above are from other models and tasks. I read the papers through a page summarizer, not in full.
