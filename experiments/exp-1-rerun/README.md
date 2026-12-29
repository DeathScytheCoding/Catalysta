# EXP-1 re-run

Material for the one re-run that spec §6.10 allows after EXP-1's ITERATE outcome (D-071, D-081). Nothing here is frozen yet.
EXP-1's own frozen files stay in [`../exp-1/`](../exp-1/) and are not changed.

| File | What it is |
| --- | --- |
| `system.md` | The system prompt, the same for every arm. It differs from EXP-1's in one line, which names `write_file`'s append mode (K-042) |
| `exp-1-scores.json` | EXP-1's 60 scores, from the results file, as input for `catalysta-exp thresholds` |
| `smoke.json`, `run-smoke.ps1` | The four unscored smoke runs that check the Sprint 09 fixes live (B-015): Arms A and C on t3-guard-breakdown and ledgerly |
| `launcher.ps1` | Shared by the scripts below: checks the build's hashes, the model server and leftover copies, and resumes a folder |
| `build.ps1` | Makes the one build for everything after the smoke runs, into `Catalysta-pilot\bin-rerun` |
| `build-check.json`, `run-build-check.ps1` | Arm C once each on four used-up EXP-1 subjects, before the pilot |
| `run-pilot.ps1` | The pilot in two stages: Arm R on every candidate, then Arms A and D on those it solved |
| `run-scored-night.ps1` | One scored night. Refuses to start unless every file in `frozen.sha256`, written at the freeze, is unchanged |
| `pilot-r.json` | The pilot's first stage: Arm R twice on each of the six candidate tasks and once on each of the three candidate apps |
| `pilot-r2.json` | The second round: Arm R on smaller versions of all nine (names end in `b`), with 60 minutes per task |
| `harness-check/`, `run-harness-check.ps1` | The harness check: Arm R twice on the nine subjects of round 2, with the app's system prompt and the line on working alone in the task |
| `harness-check/folding-*.json`, `chain-*.md`, `run-folding-check.ps1` | The folding check at 64k: Arm C beside Arm B, first on five tasks in two long conversations, then on the three apps |
| `harness-check/low.json`, `run-low-effort.ps1` | The harness check's six app runs with low instead of high reasoning |
| `prompt-size/`, `run-prompt-size.ps1` | The prompt size test: three plans that differ only in the system prompt, and the app prompts with a line on working alone |
| `w1/`, `w2/` | The candidates' public half: prompts, mock scripts for dry runs, and the folder each app starts from |

## Candidates

Round 1 admitted none of these ([pilot report](../../docs/experiments/exp-1-rerun-pilot.md)). Round 2 uses smaller versions of the same nine, in the same order: `t7b` to
`t12b`, and `a3b` to `a5b` with 20 requirements each.

In the order fixed before the pilot (S10-Q2). The first four tasks and two apps that Arm R solves go on; the others are reserves.

| Order | Task | Change to Catalysta at `3a9f1c4` |
| --- | --- | --- |
| 1 | t7-fork | Copy a conversation's ledger up to a point into a new conversation, in both stores, with a command |
| 2 | t8-timeline | Per-tool time statistics from the execution records, in the run report, the metrics and a command |
| 3 | t9-repeat-guard | Notice an agent that repeats the same call, warn it, and stop the run |
| 4 | t10-outline | A tool that lists the definitions in Rust, Python and Markdown files |
| 5 | t11-mock-faults | Scripted failures in the mock endpoint, and a count of repeated requests |
| 6 | t12-ledger-search | A query language and a search over past conversations |

| Order | App | What it is | Requirements |
| --- | --- | --- | ---: |
| 1 | a3-gridcalc | A spreadsheet calculator with text files, 39 functions and row operations | 26 |
| 2 | a4-pipesim | A simulator for build pipelines: machines, retries, conditions, groups | 26 |
| 3 | a5-ticketdesk | A support ticket tracker: workflow, working hours, search language, undo | 26 |

The hidden half (suites, needles with their questions, reference solutions) is in `Catalysta-exp1-hidden/exp-1-rerun/`, never here.
Every hidden suite passes on its reference solution and fails without it, on Linux and on the user's Windows PC (2026-12-24).

**Contamination check (2026-12-24).** The subjects were written on this day, and nothing in `main` implements the tasks. This repository is public,
so the prompts can be read by anyone from now on, but the hidden half cannot, and the model that is tested is a fixed local file from before this date.

The design is in [`docs/experiments/exp-1-rerun-plan.md`](../../docs/experiments/exp-1-rerun-plan.md).

## Smoke runs

They need the user's go-ahead, the model server, and at most 3 hours 50 minutes. Check out the commit to test, then from the repository root:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-smoke.ps1 -Build
powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-smoke.ps1 -DryRun
powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-smoke.ps1
```

What to compare, from `metrics.csv` and `runner.log` in `Catalysta-pilot\out-rerun-smoke`:

| Measure | ledgerly r0 in EXP-1 (A, C) | t3 r0 in EXP-1 (A, C) | From |
| --- | --- | --- | --- |
| Compactions per 100 steps | 27.3, 21.5 | 21.1, 10.9 | `m5_compactions`, `m9_steps` |
| Compactions that used the fallback | not in the results file | not in the results file | `m5_fallbacks`; reasons in `runner.log` |
| Fold summaries valid on the first reply | 37 of 67 over all of Arm C | the same | `m6_first_pass_valid`, `m6_attempts`, `m6_trimmed` |
| Appends, writes cut off | not counted | not counted | `append_writes`, `cut_off_writes` |
| Over-limit requests | 0 | 0 | `m2_server_overflows` |

The runs were made on 2026-12-24: [results](../../docs/experiments/exp-1-rerun-smoke.md).

Four runs show whether the fixes work live. They cannot show how much they help: run-to-run noise is large (K-037).
