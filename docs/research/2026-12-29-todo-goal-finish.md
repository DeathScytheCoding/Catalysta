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
| Claude Code's tools take structured entries, and an app can draw the list from them. Its [documentation](https://code.claude.com/docs/en/agent-sdk/todo-tracking) does not say when the model is shown the list again. Since 2.1.268 its newer models no longer get the tools by default: they plan without a list | Claude Code | Structured JSON. Smaller models still gain from a list (first row) |
| Pushy wording ("when in doubt, use it") made a Qwen model argue with itself | [OpenCode issue](https://github.com/anomalyco/opencode/issues/48111), one report | A short description that says when not to use it |
| Rewriting a list all the time took about 30% of Manus's tokens | [Manus, part 2](https://www.philschmid.de/context-engineering-part-2) | At most 30 short entries, and no request to update at every step |
| Roo Code, and Zoo Code which continues it, keep the list on the task and add it as a table at the end of the newest message with every request. They can refuse to finish with open entries (off by default) | [their code](https://github.com/RooCodeInc/Roo-Code/blob/main/src/core/environment/getEnvironmentDetails.ts) | Shown with every request, as Roo Code does. Open entries refuse twice at most |

## What was built

- **`todo_write(todos)`.** The app saves the list in its database, apart from the conversation, so folding, compaction and the rest cannot touch it, and it outlasts a restart. Code puts the saved list, as JSON in the form
  the tool takes, at the end of every request and counts it before the guard decides. It joins the last message: a user message with every request would make some chat templates drop the agent's earlier reasoning (K-063). The same in every arm. _(First version, the same day: sent again only when missing. Changed after the user's review, D-110.)_
- **A list that lags behind.** The user knows this from Zoo Code and Claude Code: the agent does several entries, then ticks them off together. After five steps with changed files and no update, a line below the list asks for one, until it comes. An update can share a turn with other calls.
  The run report holds, for every update, the steps it took and the entries it completed at once, so the test runs show whether the list lags and whether the line helps (D-111).
- **`attempt_final(message)`.** It ends the run. Beside other calls nothing runs, because the model has not seen their results; only a last `todo_write` may go with it.
- **The goal.** Words, commands, or both. Only the user sets it. It stands in front of the request, in a message that is never compacted.
- **The order when the agent wants to finish,** by `attempt_final` or a plain reply: open todo entries (2 refusals at most), the goal's commands, then the separate check. An unmet goal sends the agent back at most 5 times, and only once more if it did nothing in between. The run then ends with the goal recorded as `unmet`. When a goal is met after a plain reply, the agent is asked for `attempt_final`, without a second check.
- **The separate check** sees the goal, the request, the documents they name, the changes, the commands run since the last change with their output, and its earlier findings. It has a system prompt of its own (`prompts/goal-review.md`). A finding counts only if it quotes the goal, the request or a document. After two unusable answers the goal is recorded as `unverified`.

**Left out:** `ask_user` (nobody answers in a headless run, and the app has no agent yet), a tool for the model to set goals, branches that the model declares (PB-073, waits for the gate), web search (its own idea).

## Where the list stands in the prompt

A server reuses the part of a prompt that is the same as last time, from the start up to the first change. So the place decides the cost:

- **Just below the system prompt:** each change of the list makes the server read the whole history again. At 50,000 tokens that is about 40 seconds on the user's PC (1,200 tokens a second, as measured there).
- **At the end (chosen):** only the end is read again.

A model like Qwen's cannot step back to any point, only to states that the server kept. The [source of llama.cpp's server](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/server-context.cpp) keeps one 516 tokens before the end of each prompt with its default batch size. A list below that size
costs about 500 tokens a step, under a second; a longer one can cost thousands. So completed entries are only counted once the list passes 400 tokens. Whether PolyStrata works like llama.cpp is not checked (K-070).

## Trying the check on recorded runs

`catalysta-exp goal-check --plan PLAN --cases FILE --out FILE [--tries 3] [--window 65536]` asks the check about finished runs. `FILE` is a list of `{"id", "ledger", "folder"}`; the goal is the plan's. It sees what the live check would see, runs no command, reads a copy of the ledger,
and refuses a folder with a hidden suite. Each answer is a line of JSON: the verdict, the findings, tokens and seconds.

**The rule, fixed before the first answer.** Eight app runs with known scores, three tries each; a case counts by most of its tries, and `unverified` counts as accepted, because the run would end. The check is unfit for the folding test if it

1. accepts two or more of the five runs with 12 to 14 of 20, or
2. refuses the run with 20 of 20, or
3. names a real miss in fewer than half of its refusals of those five runs.

The two runs with 19 of 20 are reported and decide nothing: one missed rule is hard to see by reading.

## What is not known

- **Nothing here has run on the real model.** The user's PC was not free. The tests use scripted replies.
- The check is made by the same 35B model. How often it misses a fault or reports a false one is the biggest open question. Recorded runs with known scores could answer it before a full run: check their final state and compare.
- One check costs a request of up to half the input budget plus its thinking, and the server then reads the agent's context anew.
- Files changed by a command, not by a file tool, are not shown to the check.
- The numbers above are from other models and tasks. I read the papers through a page summarizer, not in full.
