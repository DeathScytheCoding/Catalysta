# EXP-1 subjects

The subjects for the EXP-1 validation experiment (`docs/SPEC.md` §6.10, PB-055). The runner is `catalysta-exp` (PB-043).

**Status: candidates, not frozen.** The Arm R pilot (PB-054, Sprint 6) keeps only W1 tasks Arm R solves in ≥ 50% of pilot runs, checks that W2 apps exceed 3× W, measures cost per run, and then freezes the subjects: the commit, prompts, suites, and the run count are recorded in a freeze manifest before the first scored run. Until then anything here may change. After the freeze, changing a threshold needs a Decisions Log entry (spec §6.10 Evidence rule).

**Hidden material lives outside this repository** (D-046(9), K-028): the suites and needles are in `../Catalysta-exp1-hidden/` (its own local git repository, a sibling of this one), and `plan.json` points each subject's `suite.dir` there. Every W1 working copy is a snapshot of the pinned commit without `experiments/`, without history, and without the files that name this repository's path (`PROJECT_CONTEXT.md`, `build_test.bat`, `out*.txt`, `plans/`, `docs/KNOWN_ISSUES.md`; each subject's `exclude`), and suites are copied in as `.exp-suite/` only after a run ends. The suites were committed here before 2026-12-12 (`190b9b5`), so they remain in this repository's history; the runner flags any tool call that names this repository or the hidden folder.

## Layout

```text
experiments/exp-1/
  plan.json              run plan: endpoint, arms, subjects (paths relative to this folder)
  system.md              the system prompt every arm uses
  w1/measurement.md      Catalysta's repository against the W1 size rule
  w1/t<n>-<name>/
    task.md              the prompt the agent gets (with its planted needles)
    needles.json         (hidden folder) the task's planted notes and their probe questions
    script.json          mock replies for --dry-run
    suite/run.ps1        (hidden folder) the hidden oracle: builds, runs the hidden test, then the existing suites
    suite/exp_t<n>.rs    (hidden folder) the hidden test, copied into the copy by run.ps1
  w2/a<n>-<name>/
    prompt.md            the one opening prompt (requirements and project notes)
    script.json          mock replies for --dry-run
    suite/check.py       (hidden folder) the hidden acceptance suite: prints REQ-nn: PASS|FAIL per requirement
    needles.json         (hidden folder) planted facts and their probe questions (M7, scored once probing exists)
```

## Running

```powershell
cargo build --workspace
target\debug\catalysta-exp.exe schedule --plan experiments\exp-1\plan.json
target\debug\catalysta-exp.exe run --plan experiments\exp-1\plan.json --out exp-out --dry-run --max-runs 2
target\debug\catalysta-exp.exe run --plan experiments\exp-1\plan.json --out exp-out-live
```

While a run works, each step prints a status line (run N of M, step, elapsed, expected and worst-case time left), and `progress.json` in the output folder holds the same; `catalysta-exp progress --out DIR` prints it from any terminal, and `watch-progress.ps1 -Out DIR` draws live PowerShell progress bars (runs done, and the current run's steps). Arms R, A, B, and D are defined in `crates/catalysta-exp/src/plan.rs` (`arm`); Arm C needs folding (Sprint 7). For the scored runs (D-049), each night runs `run --plan PLAN --out DIR --max-hours 9`: whole blocks until the next one would pass the budget, and the next night's identical command resumes in the same folder, skipping runs that have records. Start these scripts with `powershell -NoProfile -ExecutionPolicy Bypass -File <script>`: a machine whose execution policy refuses unsigned scripts blocks `& .\script.ps1`, and the bypass applies to that one process only. `run-tonight.ps1` runs the re-pilot (`pilot-2.json`) and then the live check of Arms A, B, and D (`smoke-abd.json`, ledgerly once per arm at 32k, capped at 80 steps and 45 minutes) from separately frozen runners, after checking that the model server answers. `pilot.json` is the Arm R pilot plan (PB-054): 2 runs per W1 task, 1 per W2 app (D-046(8)).

A live run needs the Polystrata profile at 128k for Arm R; set `endpoint.base_url` in `plan.json` first. The runner writes per-run JSON and SQLite files, `metrics.csv`, and `summary.json`; keep `exp-out*` folders out of git.

## W1 tasks

Each task is a self-contained change to Catalysta at the pinned commit that needs edits in at least 3 files across at least 2 directories. Each oracle is a hidden test that fails before the change (it does not compile) plus the existing core, harness, and mock suites, which must not regress. The task statements name the public API the hidden test calls, so a correct change compiles against it.

| Task | Change | Files it needs (at least) |
|---|---|---|
| t1-export | Markdown export of a conversation's ledger, as a core function and a `catalysta-exp export` command | `context/export.rs` (new), `context/mod.rs`, `catalysta-exp/src/main.rs` |
| t2-env-scrub | Strip secret-looking environment variables from `run_command` children | `credentials.rs`, `tools/command.rs`, `catalysta-exp/src/run.rs` |
| t3-guard-breakdown | A guard refusal names the largest items in the request | `context/mod.rs`, `context/view.rs`, `context/pipeline.rs`, `agent/mod.rs` |
| ~~t4-json-repair~~ | Repair common malformed tool-call arguments. **Dropped 2026-12-12:** Arm R solved it in 0 of 2 pilot runs | `provider/repair.rs` (new), `provider/mod.rs`, `provider/openai.rs`, `tools/mod.rs` |
| t5-server-timings | Carry llama.cpp `timings` from the stream to the run report and metrics (added 2026-12-12 to need more context) | `conversation/models.rs`, `provider/openai.rs`, `context/pipeline.rs`, `agent/mod.rs`, `catalysta-mock/src/main.rs`, `catalysta-exp/src/metrics.rs` |
| t6-move-copy | `move_file` and `copy_file` tools with workspace confinement (added 2026-12-12) | `tools/write.rs`, `tools/mod.rs`, `catalysta-exp/src/run.rs` |

Whether each task needs more than 1.5× W of context, and whether Arm R solves it, is measured by the pilot, not assumed. Each task's reference solution is kept as `reference.patch` beside its suite in the hidden folder; every oracle was checked to fail on the pinned commit and pass with its reference.

**Contamination check (recorded 2026-12-11).** The repository is private and these tasks were written on 2026-12-11, after the training data of the reference model could have been collected, so the model cannot have seen their solutions. The spec, plans, and decision log in the copy describe the product but not these tasks. Decided 2026-12-12 (D-046(9)): `plans/` and `docs/KNOWN_ISSUES.md` are left out of W1 copies because they name this repository's path and, in `docs/scrum/sprints/sprint-05.md`, the tasks themselves; the rest of `docs/` stays in, as it would in a real project. `run_command` is not confined to the copy, and the copy names this repository's path, so the runner flags any tool call that mentions this repository, the plan or output directory, `experiments/exp-1`, or `.exp-suite` (`hiddenMaterialFlags` in each run record, K-028); review a flagged run before using its score.

## W2 apps

Both apps are Python 3 standard-library command-line programs, so the hidden suites run anywhere Python runs and need no network. ledgerly has 36 numbered requirements since 2026-12-12 (12 added so the finished app plus session reaches 3 × W; its reference app is `reference/ledgerly.py` in the hidden folder, passing 36/36) and mdsite has 24; the requirements marked *early* in `check.py` are stated only in the opening prompt and matter only late in the build (retention needles, M12). Each prompt also carries 10 project notes that serve as planted needles (`needles.json`).

| App | What it is |
|---|---|
| a1-ledgerly | A personal-finance ledger CLI: accounts, transactions, transfers, CSV import, budgets, reports |
| a2-mdsite | A static site generator: a Markdown subset to HTML, front matter, templates, tags, feeds |

Every suite fails all of its requirements against an empty repository (checked 2026-12-11).
