# W1 size rule: Catalysta's repository

The W1 rule (spec §6.10): the repository's total size is at least 3× W by the app's token estimator. W is 32,768 tokens, so the bar is 98,304 tokens.

Measured on 2026-12-11 with `catalysta-exp measure` (the app's `cl100k_base` estimator, on the same snapshot a W1 run gets: the commit without `experiments/`) at commit `3a9f1c445171e0ca73948500491a35be732ae957` on `sprint/sprint-5`:

| Snapshot | Text files | Tokens | × W (32k) | Meets the rule |
|---|---:|---:|---:|---|
| Everything except `experiments/` | 127 | 580,262 | 17.7 | Yes |
| Also without `docs/`, `plans/`, `Projects/`, and root Markdown | 110 | 468,173 | 14.3 | Yes |

Tokens by top-level directory (full snapshot): `apps` 231,918 (the desktop app, including `package-lock.json`), `crates` 161,089, root files 78,505 (mostly `Cargo.lock`), `docs` 62,714, `plans` 37,378, `envcheck` 8,109, `.github` 549. Five binary files were skipped.

The source code alone (`crates/`) is 161k tokens, about 4.9× W, so the rule holds even with lock files and documentation left out. **Catalysta's repository qualifies and is the first W1 candidate** (spec: "Measure Catalysta's own repository first").

Reproduce:

```powershell
target\debug\catalysta-exp.exe measure --repo . --commit 3a9f1c445171e0ca73948500491a35be732ae957
```

The W1 tasks are pinned to this commit for now. The pilot (PB-054) re-pins them to the commit it freezes, which must be reachable from `main`.
