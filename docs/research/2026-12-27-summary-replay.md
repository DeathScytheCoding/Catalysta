# Replay of the new summary wording (B-029), 2026-12-27

46 recorded cases from used-up EXP-1 subjects, each sent once with the old and once with the new wording to the reference model. Cases, facts and rule were fixed before any reply existed
([Sprint 11](../scrum/sprints/sprint-11.md)). Old wording: build `fa5e7bf`; new: `0982f22`. Records: `Catalysta-pilot\prompt-replay` on the user's PC.

## Result: the new wording is better in content and fails the rule

| | Compaction (29), old | new | Folds (17), old | new |
| --- | ---: | ---: | ---: | ---: |
| Needed names kept | 94 of 238 | 117 of 238 | 35 of 124 | 51 of 124 |
| Cases better / worse / equal | | 13 / 5 / 11 | | 9 / 1 / 7 |
| Valid on the first reply | 28 | 29 | 17 | **15** |
| Server time, seconds | 2,293 | **4,319 (+88%)** | 1,045 | 1,091 (+4%) |
| Written tokens, thinking included | 47,873 | 107,164 | 20,100 | 24,723 |

- **The task:** every one of the 29 new compaction replies names next steps that serve the user's request. With the old wording 9 of 29 describe exploring or reviewing without naming the change that was asked for
  (one: "Exact target change inferred from reads: likely a new/adjusted delete tool"; the task was to add move and copy tools).
  This was read with the wording hidden, but the replies' form gives it away, so it was not truly blind. It is a judgment by reading.
- **Compaction fails on time:** 88% more, against 20% allowed.
- **Folds fail on validity:** two were too long, both with very small limits (180 and 360 tokens).
- **Outdated entries (B-032) fail their own criterion:** the model named 262 of 2,306 earlier entries, but repeats fell only from 422 to 340, by 19%. At least half was asked.

By the rule neither new wording stays as it is.

## What follows

1. **B-032 is taken out.** It missed its criterion. Reviewing about 80 earlier entries is also the likeliest reason for the longer thinking. That is not proven, because both changes were tested together.
2. **A leaner wording** keeps the user's request, the next steps and the instruction at the end. It asks for at most 25 entries instead of 40, and folds with small limits for fewer entries.
3. **It is tested once more** on the same 46 cases against the same old replies, with the same rule, about an hour of model time. If it fails, the old wording goes back in.

The same cases are used twice, so a pass is weaker evidence than the first time. The re-run's own subjects are still not touched.

## Second replay: the leaner wording (2026-12-29)

The same 46 cases with the wording of `052e15b`, 3:03 to 4:08 AM (PC time), against the same old replies. Scored with [`experiments/summary-replay/`](../../experiments/summary-replay/README.md).

| | Compaction (29), old | leaner | Folds (17), old | leaner |
| --- | ---: | ---: | ---: | ---: |
| Needed names kept | 94 of 238 | 125 of 238 | 35 of 124 | 41 of 124 |
| Cases better / worse / equal | | 12 / 3 / 14 | | 7 / 3 / 7 |
| Valid on the first reply | 28 | 29 | 17 | **15** |
| Server time, seconds | 2,293 | **3,003 (+31%)** | 1,045 | 944 (−10%) |
| Written tokens, thinking included | 47,873 | 74,302 | 20,100 | 20,867 |

All 29 compaction replies name next steps that serve the user's request, against 20 of 29 with the old wording (read as before, not truly blind).

**The rule is not met:**

- _Both wordings together, as the rule counts them:_ time is within the limit (+18%, 20% allowed), but 44 first replies were valid against 45 before.
- _Each prompt by itself:_ compaction passes everything but time (+31%). Folds pass everything but validity: one reply was invalid JSON and one slightly too long.

**What each choice means:**

| Choice | For | Against |
| --- | --- | --- |
| Leaner for compaction, old for folds | Keeps the gain where it is large and clear; folds stay as valid as they were | Time limit missed: about 24 seconds more per compaction, +21% over all 46 cases |
| Old for both | The rule as written | Summaries go on misstating the task in about 3 of 10 compactions (K-061) |
| Leaner for both | Fastest of the two new choices | Fold validity 15 of 17, which counts for `AC-EX-6`; the gain in folds is small |

The first is recommended. It relaxes a criterion, so the user decides. Its code is on the branch; its requests are the same, byte for byte, as those that were replayed.

**Decided on 2026-12-29 (D-104):** leaner for compaction, old for folds.
