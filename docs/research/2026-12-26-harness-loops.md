# Why the agent goes in circles (2026-12-26)

The apps of the re-run's pilot failed with the full 128k window: two of three stopped changing files after about 40 of 400 steps. This note gives the cause,
what published work says about it, and what was changed. It uses subjects that are development material since D-098, and no hidden suite was read.

## Cause

The pipeline dropped each step's reasoning when the step ended, although `PR-7` and `CX-5`(e) say when the _turn_ ends (K-063). An agent run is one turn, so the
model never saw a thought of its own again. The server's chat template then writes an empty `<think></think>` before every earlier call. The model copies the pattern: it stops
thinking, and without thinking it repeats itself.

| Pilot round 2, all 15 runs | |
| --- | --- |
| Chance that a step has reasoning, right after a step that had it | 54% (200 of 369) |
| after 3 to 5 steps without | 29% (43 of 148) |
| after 11 to 20 steps without | 1% (1 of 80) |
| after 21 or more | under 1% (3 of 845) |
| Exact repeats among calls made with reasoning | 4 of 502 |
| Exact repeats among calls made without | 484 of 1,505 |
| Last step with reasoning: a3b, a4b, a5b | 10 of 400, 5 of 400, 27 of 104 |

- a3b had found its fault (a pattern without brackets) and tried working patterns by step 42. It never put one into the file.
- Round 1 shows the same decay (3 of 598 after 11 or more steps), and so do EXP-1's Arm R apps, later in the run.
- EXP-1's 32k arms kept thinking, except Arm D's collapsed mdsite run (last at step 10). Their histories are cut short, so there is less to copy. This is a likely reading, not a tested one.
- It does not happen in every run: t7b r0 had reasoning in 35 of 61 steps, to the end.

## Tested

**Replay.** 8 points in three recorded runs, 8 replies each, the same request without and with the earlier reasoning: 23 of 64 replies had reasoning without it, 50 of 64 with it. At two
points of a4b, where the run had already gone 6 and 14 steps without reasoning, sending it back made no difference (6 of 16 both ways). So it has to be kept from the start. All of it
added 4,700 to 12,500 tokens per request.

**Proof runs** (Arm R, 128k, build `8b29533`, records in `Catalysta-pilot\harness-check\out-proof`). The criteria were fixed before: reasoning still appears after step 50, and no 30 steps in a
row pass without a changed file. Both runs met them.

| | a4b before | a4b with the fix | a3b before | a3b with the fix |
| --- | --- | --- | --- | --- |
| Requirements (17 needed) | 0 of 20 | 11 of 20 | 2 of 20 | 12 of 20 |
| Stopped by | 400 steps | 75 minutes, at step 140 | 400 steps | 75 minutes, at step 96 |
| Steps with reasoning, last one | 5, step 5 | 55, step 140 | 6, step 10 | 89, step 95 |
| Longest stretch without a changed file | 356 | 5 | 366 | 5 |
| Exact repeated calls | 97 | 7, each after a change | 330 | 6, each after a change |
| Prompt tokens in total | 20.1 M | 8.9 M | 24.6 M | 5.1 M |
| Kept reasoning in the last request | | about 15,600 of 102,061 | | about 15,300 of 81,130 |

**Limits.** One run of each. The system prompt and two sentences of the task changed as well, and a4b's seed, so the gain in the scores is not the fix's alone. Both runs were still editing when
the time ran out, and a4b's request was close to the full window. The note for repeated calls was never needed, so it has no live proof. Nothing here was run at 32k.

## What to do with earlier reasoning

| Option | Evidence | Verdict |
| --- | --- | --- |
| Drop it after every step | The pilot above. Mixed elsewhere: on Qwen3-8B dropping beat keeping all (15.8% against 12.4% solved, [SWE-AGILE](https://arxiv.org/pdf/2604.11716)) | No |
| Keep all of it | [MiniMax](https://www.minimax.io/news/why-is-interleaved-thinking-important-for-m2), a vendor on its own model: 69.4 against 67.2 on SWE-bench Verified, more on other agent tasks. The Qwen4 template keeps it by default. The size has no limit | No: too large for 32k |
| Keep the recent, shorten the older | SWE-AGILE's best setup (21 to 24%), but with training for it. In a [controlled test](https://arxiv.org/html/2609.29875) the latest reasoning alone matched the full history | **Chosen** |
| Let the model summarize it | An extra request each time, and only another summary to go wrong (K-061, K-062) | No |
| A setting for the user | The right answer depends on the model, not on taste, and a wrong choice breaks the agent without a visible reason | No; a model profile can carry it if a model ever needs something else |

A second reason not to keep everything: this model can also loop _inside_ its thinking, and replayed loops carry over
([report](https://github.com/clothespin/qwen4-35b-a3b-looping-fix)). The shortening limits how long such a thought stays.

**The rule (D-099).** Within a turn, reasoning may take 15% of the input budget (about 3,300 tokens at 32k, 16,000 at 128k), the same rule in every arm. Above that, the newest thoughts stay
whole up to half of the share, older ones keep their last 120 tokens, where a thought says what it decided, and the oldest go. No model call is needed. It all goes when the turn is complete.
The ledger keeps everything.

**The cost.** In round 2 the median thought is about 130 tokens and one in ten is above 2,800 (at four characters each), so the share is reached in long sessions, not in every one.

## What to tell a model that repeats itself

| Finding | Source | Used as |
| --- | --- | --- |
| Small models repeat a failed call _more_ once they have seen it. Telling them not to repeat did not help; describing the failure without quoting the call removed 76% of the effect | [Feedback That Backfires](https://arxiv.org/html/2608.23651v1), models up to 1.7B | The note does not quote the call and does not say "do not" |
| Guidance in a user message instead of the tool result: Qwen3.6-35B-A3B went from 33% to 100% correct next steps after passing errors | [Same Error, Different Recovery](https://arxiv.org/pdf/2611.11581), synthetic cases; the placement and the guidance changed together | The note is a user message that says what to do next |
| Notes that ask the agent to reflect and take another path ended most loops in production | [Wink](https://arxiv.org/html/2602.17037v2) | The note asks to think first |
| Usual thresholds are 3 identical calls ([ml-intern](https://huggingface.co/spaces/smolagents/ml-intern/blob/main/agent/core/doom_loop.py)) or 5 of 10 ([Pydantic AI](https://pydantic.dev/docs/ai/harness/detect-loops/index)) | practice | 3 identical calls |
| Loops of slightly different calls escape an exact comparison | [Qwen Code](https://github.com/QwenLM/qwen-code/issues/4695), and a4b here (305 variations) | 15 commands without a changed file also get a note |

**The note (D-100):** _"[Automatic note from Catalysta, not from the user] The last call has now been made 3 times without a changed file in between, so its answer is settled. Think first: what do
the results so far tell you about the cause? Then take one different step: put the fix into the file if you know it, read the code that the results point to, or go on with the next unfinished
part of the request. If every part works, finish."_

## What still keeps the apps below 17

**Compared with OpenCode** (1.19.6, same model and server, 75 minutes, a4b): 0 of 20. It kept all reasoning, thought in each of its 36 steps, reached 122,877 tokens and had begun to summarize. Its
program has no command line yet, so every requirement fails for that one reason. Both agents wrote about 101,000 tokens: that is what 75 minutes on this PC allow. One run each, and the shell,
the system prompt and the reasoning limit differ, so this is no ranking of the two.

**In both proof runs every requirement had code by the end.** What failed was wrong, not missing. The causes were found with new checks written from the prompts, so the link to each requirement is likely, not proven.

- a4b: one rule from the notes file on the form of an output line was missed, and most failures follow from it. The model never mentioned the rule, and its own tests expect the wrong output.
- a3b: one line splits cell names wrongly, and five failures follow from it. The model checked that line with one easy name.
- Round 2's t8b r1 and t11b r1 are alike: the model declared itself done with a stated detail wrong.

So the model's own tests share its misreadings. In [Mingbird](https://arxiv.org/pdf/2610.02001), a harness for small local models, control over how a run finishes was the part that helped most (0.86 with it, 0.71 with text only).
**Tried next (D-102):** a note to compare the real output with the request, rule by rule, every 40 steps while files change, and once before the run ends. Off until a trial shows that it helps.
The rule, fixed before the trial: a4b and a3b once each with and once without the note, on one build. It stays only with at least 3 requirements more on average and neither app more than 2 worse.
Single runs of one app have differed by 5 of 21 (EXP-1), so this can only show a large effect.

_2026-12-27: the trial is dropped, and the note stays off._ In the prompt size test (build `cffeafe`, with the reasoning fix, without this note) the small prompt reached 17 of 20 on a4b, 17 on a3b and 18 on a5b, the pass mark
or above on all three. No repeat note was needed in nine runs, and no run went more than 8 steps without a changed file. With the proof runs, a4b has 11 and 17 and a3b 12 and 17: that spread is
larger than the effect the trial could have shown.

| Written tokens | a4b | a3b |
| --- | --- | --- |
| Reasoning | 48% | 67% |
| Of that, thoughts cut off at the limit of 4,096 | 16,500 | 32,900 |
| Refused calls | 5,500 | 2,500 |

**Refused edits (D-101).** Round 2 had 53, the proof runs 8. The version was out of date only because of the model's own previous edit. Such a version is now brought up to date; a change from outside
the run is refused as before (`AC-ED-6`), and so is replacing a whole file with an old version.

**Not done:** a lower limit for each thought (2,000 tokens) could save more, but it could also make the code worse, so it needs its own test.

**Rules read once (2026-12-28).** The six a4b runs since the fix of D-099 split in two: 16, 17 and 17 of 20, and 10, 11 and 11. The three low ones all miss REQ-05 to 11, which follow from the one rule on the form of an
output line in `notes/scheduling.md`. In 14 of the 15 app runs every notes file was read once, by step 9 at the latest, and never opened again. The exception is a4b with the small prompt in the size test: it read two of
them twice, in steps 2 to 4, and got 17; the other three small-prompt runs got 10, 11 and 11. That is one run, but it fits. The reminder of D-102 therefore names the documents that were read long ago.
The trial, fixed beforehand (`prompt-size/small-review.json`, a reminder every 40 steps): a4b three times and a3b twice. It helps if a4b averages 15 or more (12.3 over the four small-prompt runs without it) and the
output-line rule holds in at least two of three runs, while a3b stays at 15 or more on average. At most 6.5 hours.

**Result: it failed its rule, but it settles little.** Three a4b runs (build `68a4b89`) got 2, 5 and 18 of 20, an average of 8.3; REQ-05 to 11 passed in one of three. a3b was not run to the end, because the user needed the PC.
In the run with 18 the model opened the notes files again after both reminders and tested the rules one by one. In the run with 5 it did so after the first of two, in the run with 2 not at all, and that run was in trouble before its first
reminder at step 40. The reminder stays off. One setup gives anything from 2 to 18, so two or three runs per app cannot show an effect of a few points in either direction.

**Thoughts cut off at the limit.** In the run with 2 of 20, all ten longest thoughts and 18 of 52 in all ended at the limit of 4,096 tokens, in the middle of a sentence: up to 74,000 of about 113,000 written tokens. The program first ran in minute
73 of 75. The other run had 6, and eight older runs 3 to 13. A cut-off thought costs the most and decides the least.

**Next test:** reasoning effort `low` in place of `high`, nothing else changed. [One test of this model](https://github.com/momoha29294324/qwen4-local-bench) in another agent found the two about equal (57.7 and 58.4, one run each). The re-run's
own documents hold its plan and its rule.

**Repeated thoughts (2026-12-28).** Kept reasoning has a cost of its own: in 3 of 23 runs the model opened a thought with the words of an earlier one and went over the same ground (K-068). The shared opening is now taken out (D-103).

## Seen, not changed

- The server's defaults match the model card's sampling settings (temperature 1.0, top_p 0.95, top_k 20), so sampling is not the cause.

I read the papers through a page summarizer, not in full.
