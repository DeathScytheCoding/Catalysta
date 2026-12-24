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

Four runs show whether the fixes work live. They cannot show how much they help: run-to-run noise is large (K-037).
