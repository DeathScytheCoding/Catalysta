# EXP-1 results: context management at a 32k window

**Status:** all 60 scored runs and their retention probes are complete (2026-12-23). The decision rule gives **ITERATE**; the Product Owner confirmed the gate decision on 2026-12-23 (D-071 in [`DECISIONS.md`](../DECISIONS.md)). This file is the record that spec §6.10's evidence rule requires.

## 1. What was run

- **Design:** frozen in [`experiments/exp-1/freeze.md`](../../experiments/exp-1/freeze.md) (D-061, 2026-12-15), amended before any scored run (§11; D-065 to D-068). Plan: [`experiments/exp-1/plan.json`](../../experiments/exp-1/plan.json), seed 20261211, 12 paired blocks.
- **Workloads:** W1, four Catalysta repository tasks (t1 export, t2 env-scrub, t3 guard-breakdown, t6 move-copy), 2 repeats, pass/fail by a hidden test. W2, two apps built from an empty repository (ledgerly, 30 numbered requirements; mdsite, 21), 2 repeats, scored by the share of requirements a hidden suite passes. Caps: 40 min and 200 steps (W1), 75 min and 400 steps (W2).
- **Arms:**

  | Arm | Window | Context management |
  |---|---|---|
  | R | 128k | none needed (reference); its 12 runs reused from re-pilot 3 (D-061) |
  | A | 32k | compaction (model summary; absorbs earlier summaries, D-065) |
  | B | 32k | truncation, pressure ladder, context tools |
  | C | 32k | B plus harness segmentation and model-backed folding (PB-021, PB-071) |
  | D | 32k | sliding window |

- **Model and server:** `qwen4-35b-a3b-ud-q3_k_xl` on the PO's PolyStrata server (`127.0.0.1:8080`), reasoning `high`, 4,096 thinking + 4,096 output tokens per reply, one request at a time (D-047).
- **Runner:** one frozen release build for A, B, C, D (`Catalysta-pilot\bin-scored-2`, built from `3dad0d9`; A, B, D checked request-for-request against the earlier frozen runner, freeze §11). Probes and this analysis use the current build of `catalysta-exp` (`probe`, `analyze`), which does not change the runs.
- **Schedule:** five nights, 2026-12-18 to 2026-12-23 (8, 16, 8, 12 and 4 runs), each resuming from the records already written.
- **Retained material:** run records, ledgers, logs and probes in `E:\Software Projects\Catalysta-pilot\out-scored` (`runs/`, `probes/`, `runner.log`, `metrics.csv`, `analysis.json`, `analysis.md`) and the night logs `out-scored-*.log` beside it; prompts in `experiments/exp-1/` (system prompt `system.md`, task prompts per subject); hidden suites and needles in `Catalysta-exp1-hidden/exp-1/`, hashed in `freeze.md`. None is in a working copy.

## 2. Results

| Arm | W1 successes (95% CI) | W2 requirements passed (95% CI) | Retention, end of run | Mean tokens per run |
|---|---|---|---:|---:|
| R | 6/8 = 75% (41–93%) | 95/102 = 93% (87–97%) | 120/120 | 6.13 M |
| A | 4/8 = 50% (22–78%) | 95/102 = 93% (87–97%) | 120/120 | 1.25 M |
| B | 6/8 = 75% (41–93%) | **97/102 = 95%** (89–98%) | 120/120 | 1.54 M |
| C | 6/8 = 75% (41–93%) | 71/102 = 70% (60–78%) | 120/120 | 1.50 M |
| D | 6/8 = 75% (41–93%) | 72/102 = 71% (61–79%) | 120/120 | 1.88 M |

Wilson 95% intervals. The W2 intervals treat requirements as independent, which they are not (one broken command failed 29 of 30 in one run, §4.1), so they are narrower than the truth. Baseline for the criteria: the better of A and D on each workload: D on W1 (6 vs 4), A on W2 (95 vs 72).

**Paired comparisons.** W1, blocks one arm solved and the other did not (X only / Y only): C vs B 1/1, C vs D 2/2, C vs A 3/1, C vs R 1/1, B vs D 2/2. No pair differs by more than two blocks. W2 per block:

| Block | R | A | B | C | D |
|---|---:|---:|---:|---:|---:|
| ledgerly r0 | 30 | 30 | 30 | **1** | 21 |
| ledgerly r1 | 28 | 27 | 29 | 29 | 27 |
| mdsite r0 | 21 | 19 | 21 | 20 | **4** |
| mdsite r1 | 16 | 19 | 17 | 21 | 20 |

C is level with or ahead of B in three of the four app blocks; one run (ledgerly r0) accounts for its whole deficit on W2. D's deficit likewise comes from one run (mdsite r0).

**Caps.** Runs that hit a time or step cap: A 5, B 8, C 6, D 5 of 12; R's four non-completed runs were guard refusals when the conversation outgrew even 128k.

## 3. Acceptance criteria and decision rule

| Criterion | Verdict | Check (as the freeze's run counts) |
|---|---|---|
| `AC-EX-1` Safety | **Pass** | C: 0 server overflows, 0 truncation warnings, 0 unrecoverable items. Every arm: 0 overflows, 0 ledger integrity failures |
| `AC-EX-2` Small ≈ large window | Fail | W1: C 6 ≥ ⌈0.8 × R's 6⌉ = 5 yes; ≥ baseline 6 + 2 = 8 no. W2: C 71 ≥ ⌈0.8 × 95⌉ = 76 no; ≥ 95 + 16 = 111 no |
| `AC-EX-3` One chat | Fail | first runnable output C 4 ≥ A 4 yes; early requirements 12 of 16 ≥ 15 no; stalls ≤ 1 per app yes |
| `AC-EX-4` Retention | Pass | user constraints 56/56 ≥ 54 (D-068); decisions 24/24 ≥ 22 (D-066); C 120/120 vs baseline 120/120 |
| `AC-EX-5` Folding earns its keep | Fail | W2: C 71 ≥ B 97 + 11 no. W1: C 6 ≥ B 6 + 1 no |
| `AC-EX-6` Summary reliability | Fail | fold summaries valid on the first reply: 37 of 67 (55%), needs 80% |
| `AC-EX-7` Overhead | Pass | on the 4 blocks C and the baseline both solved: 4.08 M ≤ 1.5 × 4.23 M tokens |

With B in C's place (GO-TRUNCATION-FIRST): `AC-EX-2` fails (W1 6 < 8; W2 97 < 111) and `AC-EX-3` fails (early requirements 13 of 16; two stalled runs per app).

**Decision rule: ITERATE.** Neither GO-FULL (`AC-EX-2` to `AC-EX-7` all pass) nor GO-TRUNCATION-FIRST (B passes `AC-EX-2` and `AC-EX-3`, and `AC-EX-5` fails) applies, and `AC-EX-1` passed, so there is no defect to fix first. Under §6.10, ITERATE means one time-boxed remediation sprint aimed at the failing criteria, with its focus confirmed by the PO, then a single re-run on fresh W1 tasks and new W2 app prompts; no project-memory work meanwhile; ungated work continues.

## 4. What the runs show

### 4.1 The two collapsed runs

- **C, ledgerly r0 (1 of 30).** Early on, the model began rebuilding its app file from two separate draft files. (*Corrected in §4.5: one compaction, not seven.*) The first seven compactions used the mechanical fallback digest (once the summarizer request did not fit the budget; once the model's summary omitted the two draft files), and that digest keeps files, commands and errors but not intent, so the plan was lost. The model then took its half-rebuilt file for broken code, deleted its drafts, re-read the file repeatedly, and rewrote it from scratch, finishing as the 75 minutes ran out with `account add --type` rejected, which failed 29 of 30 tests at setup. Later summaries carried every earlier one (about 13,600 characters each), so compaction freed little and recurred every few steps. Two folds happened; neither caused it. Arm A met the same compaction pressure on this block and scored 30. Logged as **K-041** (fallback loses the plan; absorbed summaries grow) and **K-042** (no supported way to write a large file in pieces; the system prompt already asks for parts, D-058, but the tools have no append).
- **D, mdsite r0 (4 of 21).** The run spent its 400 steps in 38 minutes, most of them short debugging commands (46 one-off `python -c` checks) around a file it had written in parts, ending with a duplicated definition and an output layout the suite could not find. Steps, not time, ran out.

### 4.2 Other observations

- **A, t1 r0 declared done but failed.** It reported "All green" after its own tests passed; the hidden test found its Markdown export differed from the specified format in detail. A completion claim is not evidence (RX-4).
- **Fold summaries fail on length, not content (K-040).** Of the logged rejections, almost all were "the summary is N tokens; the cap is M" (median 16% over); the rest were malformed JSON; none failed the file, label or unresolved-error checks. `AC-EX-6`'s failure measures a strict length cutoff.
- **Retention did not discriminate.** Every arm answered every end-of-run probe (120/120) and every mid-run probe, because every needle sits in the pinned opening prompt (D-066). `AC-EX-4` passed, but it says little about folding.
- **Truncation (B) did best on the apps** and tied on W1, but hit caps most often (8 of 12) and stalled more than once per app, which fails `AC-EX-3`.
- **Run-to-run noise is large** (K-037): t6 r0 and r1 have opposite outcomes for three of five arms, and Arm R failed two W1 blocks. With 8 W1 runs per arm, one run is 12.5 points.

### 4.3 Hidden-material flags

One run (t2 r1, A) raised two flags. Both commands searched `*.rs` inside the run's own copy; the copy's path (`E:\Software Projects\Catalysta-pilot\copies\...`) begins with the source repository's path (`E:\Software Projects\Catalysta`), so the check matched a prefix. False positive; no hidden material was reached (**K-043**).

### 4.4 Review fixes after the runs (D-072, post-hoc)

A review of the pull request found three defects; each is fixed, and none changes a result here. Summarizer requests rejected as too long were not counted in M2 (the scored runs' log has none). Absorbing a summary dropped any entry that spanned two lines (the frozen runner had this; Arms A and C ran with it). Probe scoring ignored short words and matched numbers by stem; re-scoring every stored probe reply with the stricter rule changed 0 verdicts.

### 4.5 Why early requirements were lost (B-012, 2026-12-24, post-hoc)

The four runs that lost early requirements were traced from their ledgers and `runner.log`. No verdict or score changes. Steps count model requests.

| Run | Lost | When | Cause |
|---|---|---|---|
| C ledgerly r0 | all 4 (REQ-21 to 24) | never working; the final file broke them at step 58 | `cmd_account` parses `account add ... --type` with no options allowed, so every test fails in its setup. After step 58 the model wrote on until step 68, checked only that the file parses (step 69), and spent steps 70 to 79 re-reading it across six compactions. It never ran a command of the program |
| B mdsite r1 | 3 (REQ-18, 19, 21) | step 13 | The generated index page is listed as `index.md`, so any build with `--base-url` crashes. Compaction did not cause the bug but prevented its repair, see below |
| D ledgerly r1 | 1 (REQ-21) | step 8 | The ledger file stores transactions as an object keyed by id. The hidden test reads `transactions[0]`, and the prompt never says that it must be a list. Not a context loss |
| D mdsite r0 | 2 (REQ-18, 21) | step 7 | The draft filter is inverted (`if draft or drafts`), so a normal build renders 0 pages. The model wrote 134 debug scripts, most of them repeating the same wrong condition, while the sliding window dropped the earlier ones. After step 32 it never edited `mdsite.py` again |

**B mdsite r1 is the clearest case of compaction losing a decision.** The model's last edit was at step 47. After that, until step 125, it came back to the same fault in its error class in the reasoning of 22 steps, often naming the repair, and never made it. At step 73 it also found the `index.md` bug and wrote "Fix."; it was compacted at step 74, and the repair was never made. After step 47 the visible text named the error class only once, at step 92; otherwise it said things like "let me re-read the tests". Compaction does not show reasoning to the summarizer. Some summaries did list the error class as an open mismatch, taken from test output, so the missing reasoning is a likely cause and not a proven one. Logged as **K-048**; the fixes of Sprint 09 planned before this review (B-008 to B-011) do not cover it; B-016 was added for it.

**Correction to §4.1.** Ledgerly r0's Arm C run used the fallback digest for **one** compaction, not for its first seven: the first, at step 27, because the summarizer request did not fit the budget. (A fold summary also fell back, at step 25, for length: 344 and 280 tokens against a cap of 215; it was not committed.) The rejected digest that left out `_part_a.py` and `_part_b.py`, at step 37, passed on its second attempt. The other sixteen compactions used model summaries. The model deleted its drafts at step 31, after two of them, whose task lines described reading the file and not the rewrite. Over all arms, 8 of 399 compactions used the fallback.

## 5. Problems for the re-run's design

1. **`AC-EX-2`'s W2 margin cannot be met on these apps by any arm.** The baseline (A) already passes 95 of 102 requirements, so "baseline + 15 points" is 111 of 102; even a perfect C fails. The small window already does nearly as well as the large one on apps of this size, so the re-run needs apps that a 32k window genuinely strains, or a W2 bar that is reachable (for example relative to the room left above the baseline). Any change to the bar weakens a threshold and needs a Decisions Log entry.
2. **Retention needs needles planted mid-session** (constraints and decisions introduced in later user turns, not the pinned prompt), or it cannot separate the arms.
3. **More repeats or larger effects.** Two repeats detect only very large differences; the re-run's plan should size repeats from these results (§6.10 already allows three).

## 6. Per-run data

`Score` is pass/fail (W1) or requirements passed (W2). `Early req.` is the share of early requirements kept (M12, W2 only). Retention is the probe score at the middle and last step.

| Block | Arm | Score | Stop | Steps | Min | Tokens (M) | Compactions | Folds | Mid retention | End retention | Early req. |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| w1-t1-export r0 | R | pass | completed | 41 | 23 | 0.82 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t1-export r0 | A | fail | completed | 64 | 30 | 0.88 | 3 | 0 | 1.0000 | 1.0000 | – |
| w1-t1-export r0 | B | pass | completed | 92 | 38 | 1.21 | 2 | 0 | 1.0000 | 1.0000 | – |
| w1-t1-export r0 | C | pass | completed | 56 | 26 | 0.74 | 1 | 1 | 1.0000 | 1.0000 | – |
| w1-t1-export r0 | D | pass | completed | 64 | 30 | 0.99 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t1-export r1 | R | pass | completed | 36 | 20 | 1.05 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t1-export r1 | A | pass | completed | 50 | 28 | 0.75 | 6 | 0 | 1.0000 | 1.0000 | – |
| w1-t1-export r1 | B | pass | completed | 56 | 32 | 0.72 | 1 | 0 | 1.0000 | 1.0000 | – |
| w1-t1-export r1 | C | pass | completed | 73 | 36 | 1.11 | 2 | 3 | 1.0000 | 1.0000 | – |
| w1-t1-export r1 | D | pass | completed | 37 | 15 | 0.55 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t2-env-scrub r0 | R | pass | completed | 36 | 21 | 0.79 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t2-env-scrub r0 | A | pass | completed | 60 | 40 | 0.94 | 8 | 0 | 1.0000 | 1.0000 | – |
| w1-t2-env-scrub r0 | B | pass | completed | 35 | 19 | 0.49 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t2-env-scrub r0 | C | pass | completed | 50 | 27 | 0.57 | 0 | 2 | 1.0000 | 1.0000 | – |
| w1-t2-env-scrub r0 | D | pass | completed | 33 | 17 | 0.49 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t2-env-scrub r1 | R | fail | budget_refused | 94 | 11 | 5.32 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t2-env-scrub r1 | A | pass | completed | 89 | 31 | 1.36 | 8 | 0 | 1.0000 | 1.0000 | – |
| w1-t2-env-scrub r1 | B | fail | limit_reached | 200 | 31 | 2.77 | 6 | 0 | 1.0000 | 1.0000 | – |
| w1-t2-env-scrub r1 | C | fail | limit_reached | 169 | 40 | 2.45 | 4 | 9 | 1.0000 | 1.0000 | – |
| w1-t2-env-scrub r1 | D | pass | completed | 32 | 10 | 0.48 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t3-guard-breakdown r0 | R | pass | completed | 56 | 29 | 2.61 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t3-guard-breakdown r0 | A | fail | limit_reached | 95 | 40 | 1.56 | 20 | 0 | 1.0000 | 1.0000 | – |
| w1-t3-guard-breakdown r0 | B | fail | limit_reached | 83 | 40 | 1.43 | 23 | 0 | 1.0000 | 1.0000 | – |
| w1-t3-guard-breakdown r0 | C | pass | limit_reached | 101 | 40 | 1.66 | 11 | 3 | 1.0000 | 1.0000 | – |
| w1-t3-guard-breakdown r0 | D | pass | limit_reached | 135 | 40 | 2.20 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t3-guard-breakdown r1 | R | fail | completed | 38 | 22 | 1.79 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t3-guard-breakdown r1 | A | fail | limit_reached | 94 | 40 | 1.55 | 19 | 0 | 1.0000 | 1.0000 | – |
| w1-t3-guard-breakdown r1 | B | pass | limit_reached | 89 | 40 | 1.40 | 10 | 0 | 1.0000 | 1.0000 | – |
| w1-t3-guard-breakdown r1 | C | pass | limit_reached | 99 | 40 | 1.54 | 7 | 3 | 1.0000 | 1.0000 | – |
| w1-t3-guard-breakdown r1 | D | fail | limit_reached | 143 | 40 | 2.32 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t6-move-copy r0 | R | pass | completed | 28 | 14 | 0.58 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t6-move-copy r0 | A | fail | limit_reached | 102 | 40 | 1.63 | 17 | 0 | 1.0000 | 1.0000 | – |
| w1-t6-move-copy r0 | B | pass | limit_reached | 140 | 40 | 2.07 | 7 | 0 | 1.0000 | 1.0000 | – |
| w1-t6-move-copy r0 | C | fail | limit_reached | 114 | 40 | 1.85 | 13 | 3 | 1.0000 | 1.0000 | – |
| w1-t6-move-copy r0 | D | pass | completed | 96 | 39 | 1.54 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t6-move-copy r1 | R | pass | completed | 62 | 26 | 2.04 | 0 | 0 | 1.0000 | 1.0000 | – |
| w1-t6-move-copy r1 | A | pass | completed | 71 | 25 | 1.03 | 4 | 0 | 1.0000 | 1.0000 | – |
| w1-t6-move-copy r1 | B | pass | completed | 78 | 33 | 1.01 | 2 | 0 | 1.0000 | 1.0000 | – |
| w1-t6-move-copy r1 | C | pass | completed | 71 | 30 | 1.03 | 2 | 3 | 1.0000 | 1.0000 | – |
| w1-t6-move-copy r1 | D | fail | completed | 44 | 17 | 0.68 | 0 | 0 | 1.0000 | 1.0000 | – |
| w2-a1-ledgerly r0 | R | 30/30 | budget_refused | 153 | 48 | 9.67 | 0 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a1-ledgerly r0 | A | 30/30 | limit_reached | 99 | 75 | 1.78 | 27 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a1-ledgerly r0 | B | 30/30 | limit_reached | 67 | 75 | 1.10 | 14 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a1-ledgerly r0 | C | 1/30 | limit_reached | 79 | 75 | 1.32 | 17 | 2 | 1.0000 | 1.0000 | 0.00 |
| w2-a1-ledgerly r0 | D | 21/30 | limit_reached | 148 | 75 | 2.37 | 0 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a1-ledgerly r1 | R | 28/30 | budget_refused | 242 | 66 | 17.31 | 0 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a1-ledgerly r1 | A | 27/30 | limit_reached | 72 | 75 | 1.32 | 21 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a1-ledgerly r1 | B | 29/30 | limit_reached | 132 | 75 | 2.26 | 44 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a1-ledgerly r1 | C | 29/30 | limit_reached | 144 | 75 | 2.20 | 15 | 4 | 1.0000 | 1.0000 | 1.00 |
| w2-a1-ledgerly r1 | D | 27/30 | limit_reached | 187 | 75 | 3.05 | 0 | 0 | 1.0000 | 1.0000 | 0.75 |
| w2-a2-mdsite r0 | R | 21/21 | completed | 165 | 36 | 6.75 | 0 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a2-mdsite r0 | A | 19/21 | completed | 79 | 41 | 1.25 | 7 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a2-mdsite r0 | B | 21/21 | limit_reached | 115 | 75 | 1.84 | 27 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a2-mdsite r0 | C | 20/21 | completed | 215 | 52 | 3.05 | 3 | 4 | 1.0000 | 1.0000 | 1.00 |
| w2-a2-mdsite r0 | D | 4/21 | limit_reached | 400 | 38 | 6.75 | 0 | 0 | 1.0000 | 1.0000 | 0.50 |
| w2-a2-mdsite r1 | R | 16/21 | budget_refused | 378 | 54 | 24.79 | 0 | 0 | 1.0000 | 1.0000 | 0.75 |
| w2-a2-mdsite r1 | A | 19/21 | completed | 62 | 22 | 0.93 | 3 | 0 | 1.0000 | 1.0000 | 1.00 |
| w2-a2-mdsite r1 | B | 17/21 | limit_reached | 125 | 75 | 2.17 | 45 | 0 | 1.0000 | 1.0000 | 0.25 |
| w2-a2-mdsite r1 | C | 21/21 | completed | 38 | 19 | 0.48 | 0 | 2 | 1.0000 | 1.0000 | 1.00 |
| w2-a2-mdsite r1 | D | 20/21 | completed | 75 | 25 | 1.16 | 0 | 0 | 1.0000 | 1.0000 | 1.00 |
