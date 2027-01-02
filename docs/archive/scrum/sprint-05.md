# Sprint 5 — Tool Loop and EXP-1 Harness (Plan)

| Field | Value |
|---|---|
| Branch | `sprint/sprint-5` |
| Sprint | 5 |
| State | **Implemented 2026-12-11 on `sprint/sprint-5`; all tasks done.** The branch is pushed through `b2ec22f` (PR 6, including the Codex review fixes); the Sprint 5 review fixes are pushed through `bff262a`; later fixes are local and wait for the PO's review. The PO authorized Sprint 5 and approved S5-Q1–Q10 as recommended (D-041). Each feature or fix is built on its own branch and squash-merged into `sprint/sprint-5`; nothing is pushed until the PO approves |
| Sprint Goal | A headless agent can work on a repository through confined, capped, cancellable tools in a loop that runs every model request through the Sprint 4 pipeline (ledger, queue, preflight guard); an experiment runner can execute EXP-1 Arm R end to end against the mock; and the EXP-1 subjects are authored, so the Arm R pilot (PB-054) can start on the model server at the beginning of Sprint 6 |
| Selected PBIs | PB-015 (tool registry, built-in tools, confinement, caps, 13), PB-024 (headless tool loop with autonomy limits, 8), PB-043 (EXP-1 headless harness, 8), PB-055 (EXP-1 subjects, 5): **34 points**, against observed velocity of 29 (S2), 34 (S3), and 29 planned for S4 (plus about a sprint's worth of PO-requested additions, D-031–D-040) |
| Traceability | `MASTER-SPEC.md` TL-1, TL-2, TL-4, TL-5, TL-6, CX-5(a), CX-5b, PI-6, PM-7, ARCH-3, ARCH-7, GIT-5, GIT-6, TI-1, TI-10, §6.10 (EXP-1 W1/W2, Arm R, metrics M1–M13); D-022, D-026, D-027 |
| Not in this sprint | The policy engine, approvals, protected-path prompts, and permission modes (PB-016, S8); tool calls in the chat UI (PB-053, S8); truncation rules `CX-5` (b)–(g) and `context_release` (PB-020, S6); compaction and the pressure ladder (PB-022, S6); folding and `context_*` branch tools (PB-021, S7); memory tools (PB-045, S8); `outline_file` (SHOULD); `ask_user` (see S5-Q2); ConPTY terminal (PB-018, S9); Arms A, B, C, D (added to the harness as their features land) |

## Why this sprint

EXP-1 is the gate for project memory and decides how folding ships (D-022, D-026). Model time, not development time, is its critical path (D-025): about 90 long runs on one local server. Arm R needs only a tool loop and a harness, so building both now lets the Arm R pilot (PB-054) filter W1 tasks, check W2 app sizes, and measure cost per run on the model server **while** truncation, compaction, and folding are built in Sprints 6–7. Folding's segmentation heuristics also observe tool activity, so the tool loop must exist first (§5.2b).

Sprint 4 made the pipeline the only chat path. This sprint adds a second caller of that pipeline, the agent loop, without adding a second request path.

```text
[catalysta-exp runner]  (experiment-only; never linked into the app)
   │  fresh disposable working copy, arm config, run caps (PM-7)
   ▼
[core agent::run_loop] ── each step ──▶ context::pipeline::run_turn (queue → guard → provider → ledger)
   │                                              │
   │                              assistant item + tool_call items
   ▼                                              │
[tool registry] ◀─────────────────────────────────┘
   │  validate args (JSON schema) → confine paths (PI-6) → execute with timeout/cancel (TL-5)
   ▼
 structured result {ok, content, error_kind, truncated, handle} → ingestion cap (CX-5a) → blob store
   │
   ▼
 tool_result item appended to the ledger → next step, until: no tool calls (done) | cap reached | guard refusal | cancel
```

## Proposed design (for PO review)

**Tool interface (`TL-1`, `TL-6`).** A `Tool` trait in a new core module `tools/`: `name`, `description`, `parameters` (JSON schema), `permission_class` (`read`, `write`, `destructive`, `execute`, plus `context`/`memory` reserved), and `execute(args, &ToolContext) -> ToolResult { ok, content, error_kind, truncated, handle }`. A `ToolRegistry` holds tools by name and produces the OpenAI `tools` array for a request; external tools (MCP, post-MVP) register through the same trait, so the loop never changes.

**Built-in tools this sprint (`TL-2`).** `read_file` (line range, default cap of 400 lines), `list_dir` (gitignore-aware), `find_files` (glob), `search_text` (regex with context lines, capped matches), `edit_file` (exact search-and-replace, fails unless the search text matches exactly once; version check by content hash), `write_file`, `delete_file`, `run_command` (see S5-Q4), and read-only `git_status` and `git_diff` (system `git` CLI, D-027; no mutating Git tools, `GIT-5`).

**Path confinement (`PI-6`, moved into PB-015 by D-026).** Every path argument is resolved against the workspace root, canonicalized (symlinks, junctions, `..`, UNC, `\\?\` prefixes, 8.3 short names, case), and rejected with `error_kind = "outside_workspace"` if it escapes the root. New files are checked by canonicalizing their nearest existing parent. Protected-path *approval* stays in PB-016; until then the loop is headless and only runs inside disposable copies (S5-Q3).

**Ingestion caps and handles (`TL-4`, `CX-5`(a), `CX-5b`).** Results are capped at `min(8k tokens, 10% of InputBudget)` with head + tail and an elision marker in the `CX-5b` stub format; the full output goes to a content-addressed blob store and the result carries its handle. The spec makes these caps shared tool behavior in every EXP-1 arm (§6.10 Arms), so they land with the tools rather than with PB-020 (S5-Q6).

**Execution lifecycle (`TL-5`, `ARCH-3`).** Each call is recorded as `pending → running → completed | failed | interrupted` in a `tool_executions` table, and the transitions are emitted as events. Every tool takes a cancellation token and a timeout; a cancelled run marks its in-flight call `interrupted`.

**Agent loop (PB-024, `PM-7`).** `agent::run_loop(run_config)` in the core repeats: call `run_turn` with the registry's tool schemas; append the assistant item and `tool_call` items (the ledger kinds exist since Sprint 4); execute calls in order; append `tool_result` items; continue. It stops when the model replies with no tool calls (`completed`), a limit is reached (`limit_reached`: max turns, max total tokens, wall-clock), the guard refuses (`budget_refused`; expected only rarely in Arm R), the provider fails after retries (`failed`), or it is cancelled. Reaching a limit ends the run with a recorded reason rather than stopping silently (`PM-7`). Malformed tool calls (bad JSON, unknown tool, schema mismatch) return an error result to the model and are counted (M9).

**Working-context view.** `tool_call` and `tool_result` items enter the view as `live`; they are serialized as OpenAI `assistant.tool_calls` and `role: "tool"` messages. The estimator counts them, so the guard covers them like any other item.

**Harness (PB-043, `TI-10`).** A new workspace crate `crates/catalysta-exp` with a `catalysta-exp` binary (S5-Q8). It: (1) creates a fresh disposable working copy per run (W1: `git worktree`/archive of the pinned commit; W2: empty repository) under a temp root, excluding the hidden suites; (2) builds an arm configuration (this sprint: Arm R, 128k, ledger + guard + caps); (3) runs `run_loop` with the experiment-only auto-approve policy, which exists only in this crate; (4) runs the hidden acceptance suite on the final copy; (5) writes a per-run JSON record and an aggregate CSV of the metrics computable now (M1, M2, M3, M4, M9, M10, M11, M12, M13; M5–M8 report "n/a" until compaction, folding, and recall exist); (6) supports `--dry-run` against the mock with a scripted tool-calling transcript. Paired blocks, seeds, and randomized interleaved order are part of the run plan format from the start.

**Mock (`TI-1`).** The mock gains a scripted tool-calling mode (`--script <file>`): a deterministic sequence of replies with tool calls keyed by turn, so the loop and the harness are tested end to end without a model.

**Subjects (PB-055).** Measure Catalysta's repository with the app's estimator against the W1 rule (≥ 3× W = 96k tokens at W = 32k); if it qualifies, write ≥ 4 W1 candidate tasks (≥ 3 files across ≥ 2 directories, deterministic oracle, > 1.5× W of context needed), with a recorded contamination check. Write ≥ 2 W2 app prompts with ≥ 20 numbered requirements each, some stated only in the opening prompt (retention needles), plus hidden acceptance suites, and ≥ 10 planted needles per workload. Everything is stored under `experiments/exp-1/` and excluded from working copies (S5-Q9). The subjects are **frozen by the pilot (PB-054)**, not here.

## Decisions (approved by the PO 2026-12-11, D-041)

| ID | Question | Recommendation |
|---|---|---|
| S5-Q1 | PB-015 is a 13-point epic; the refinement rule (§5.2) says split 13-point items before pulling them in | Split into **PB-015** (registry, lifecycle, read tools, Git read tools, path confinement, caps and blob store; 8) and **PB-057** (write tools `edit_file`/`write_file`/`delete_file` and `run_command`; 5). Same 13 points and sprint; the split makes a partial delivery inspectable |
| S5-Q2 | Which tools are in the EXP-1 tool set? | The `TL-2` file, search, edit, run, and Git read tools above. Not `ask_user` (there is no user in a headless run; every arm gets the same tool set, so leaving it out is fair), not `outline_file` (SHOULD; tree-sitter is a sizeable dependency). `context_release` joins with PB-020 in arms B and C only, as the spec's arm table already says |
| S5-Q3 | Safety until PB-016 (S8): who may run write, delete, and command tools? | The loop stays **headless**: no Tauri command exposes it and the chat page does not offer tools. Auto-approve exists only in `catalysta-exp`, which refuses to run outside a disposable working copy it created under its temp root. Path confinement applies in every case |
| S5-Q4 | How does `run_command` execute? `TL-2` says PTY; ConPTY is PB-018 (S9) | Plain child process with piped stdout/stderr, a timeout, cancellation, and the whole process tree killed through a Windows Job Object; working directory pinned to the workspace root. Shell configurable, default `powershell -NoProfile -NonInteractive -Command`. Output goes through the ingestion cap. PTY moves to PB-018, where the terminal needs it |
| S5-Q5 | New dependencies | `ignore` (gitignore-aware walking and globbing, from ripgrep) for `list_dir`/`find_files`/`search_text`; `regex` (already in `Cargo.lock` transitively) as a direct dependency; Job Object calls through `windows-sys` (already transitive) with the needed features. Each is checked on the pinned toolchain (1.100.1) first; anything else comes back to the PO |
| S5-Q6 | Ingestion caps (`CX-5`(a)) are listed under PB-020 (S6) but the spec makes them shared tool behavior for every arm, including Arm R | Implement the cap and the blob store in PB-015 now. PB-020 keeps rules (b)–(g) and `context_release`; its 13-point estimate is revisited at Sprint 6 planning. No threshold changes |
| S5-Q7 | Blob store for full outputs | A `blobs` table (content hash → bytes) in the same SQLite database, added by migration 7 (the plan said 6, which Sprint 4 had already used), so blobs commit with the ledger item that references them. Harness runs use one database per run, kept with the run record |
| S5-Q8 | Where does the harness live? The spec says "headless runner in the core" | The loop (`agent::run_loop`) and tools live in the core; the experiment runner, auto-approve policy, working-copy management, scoring, and metrics export live in a new crate `catalysta-exp`, so experiment-only behavior can never ship in the app |
| S5-Q9 | Where are EXP-1 subjects stored, given W1 may be Catalysta's own repository? | `experiments/exp-1/` in this repository (task statements, W2 prompts, hidden suites, needles, freeze manifest). The runner builds working copies from the pinned commit **without** `experiments/`, so hidden suites are never visible to the agent. Whether `docs/` (which describes the experiment) is also excluded is recorded with the contamination check |
| S5-Q10 | Default autonomy limits (`PM-7`) for runs | W1: 200 turns; W2: 400 turns (spec §6.10); wall-clock 4 h (W1) and 8 h (W2), and a total-token cap of 20M per run, all configurable per run plan. The pilot replaces the time and token caps with measured values (a Decisions Log entry if they bind) |

## Sprint Backlog

Work in this order; each task builds and passes its tests before the next starts.

| ID | Task | PBI | Evidence of done | Status |
|---|---|---|---|---|
| S5-00 | Sprint 4 carry-over checks: launch the desktop app against a real Sprint 3 database (import untested outside temp DBs) and run a live-server check of usage reporting and the guard on Polystrata | PB-011, PB-012 | Results recorded in this plan; any defect logged in `KNOWN_ISSUES.md` | Done 2026-12-11: the PO reported the desktop app test looked great and all checks passed (real Sprint 3 database; Polystrata live) |
| S5-01 | Confirm `ignore`, `regex`, and the `windows-sys` Job Object features build on 1.100.1 (msvc and CI) | PB-015, PB-057 | Builds in CI; findings in `DECISIONS.md` | Done: `ignore` 0.4.35, `regex` 1.13.2, `windows-sys` 0.61 (Windows only) build on 1.100.1 msvc (`93b6e03`, `2f5b670`) |
| S5-02 | `Tool` trait, `ToolRegistry`, `ToolResult`, OpenAI `tools` schema generation, argument validation against the JSON schema | PB-015 | Unit tests: schema output, unknown tool, bad arguments → structured error | Done: `tools/mod.rs`, `tools/schema.rs` (`b2d14e9`); `builtin_registry` (`2f5b670`) |
| S5-03 | Path confinement: canonicalize and confine to the workspace root (symlinks, junctions, `..`, UNC, `\\?\`, 8.3 names, case, not-yet-existing files) | PB-015 | Unit tests per escape vector, including a junction and a symlink created in a temp dir (skipped with a reason where the OS forbids creating them) | Done: `workspace.rs` (`db0807b`). The junction test runs; the symlink and 8.3 tests skip here (no symlink privilege; 8.3 names disabled), K-025 |
| S5-04 | Blob store (migration 7), ingestion cap `min(8k, 10% of InputBudget)` with head + tail and the `CX-5b` stub | PB-015 | Tests: capped output is within the cap by the estimator, the handle returns the full bytes, the stub has kind, token count, handle | Done: blob store is **migration 7** (migration 6 was taken by Sprint 4's calibration fix); `tools/blob.rs`, `tools/cap.rs` (`9060e76`) |
| S5-05 | Execution lifecycle table and events; cancellation and timeouts for every tool | PB-015 | Tests: each state transition recorded; a cancelled call ends `interrupted`; a timeout ends `failed` with `error_kind = "timeout"` | Done: append-only `tool_executions` (migration 8) and `ToolExecutor` (`c665102`). Timeouts are cooperative inside tools except `run_command`, which kills its process tree |
| S5-06 | Read tools: `read_file`, `list_dir`, `find_files`, `search_text`; Git read tools `git_status`, `git_diff` | PB-015 | Tests against a fixture repository: line ranges and caps, gitignore respected, match caps, Git output capped (`GIT-6`) | Done: `tools/fs.rs`, `tools/git.rs`; git runs with `core.fsmonitor`, external diff, and textconv off so an untrusted repository cannot run code (`93b6e03`) |
| S5-07 | Write tools: `edit_file` (exactly-one-match, content-hash version check), `write_file`, `delete_file` | PB-057 | Tests: ambiguous or missing match fails without writing; stale version fails; writes outside the root rejected | Done: `tools/write.rs`; `read_file` reports the content version the writers check (`c787897`) |
| S5-08 | `run_command`: child process, timeout, cancel, Job Object tree kill, configurable shell, capped output with exit code | PB-057 | Tests: exit code and output captured; a sleeping grandchild is killed on timeout and on cancel; cwd is the root | Done: `tools/command.rs` with a Job Object; leftover processes are ended when the shell exits (`2f5b670`) |
| S5-09 | Ledger and view: `tool_call`/`tool_result` items serialized as `assistant.tool_calls` and `role: "tool"`; estimator covers them | PB-024 | Unit tests on request building; the guard refuses an over-budget view that is mostly tool output | Done: tool items live in the view, paired into OpenAI messages; `pipeline::run_step`; tool definitions counted by the guard (`6a7d779`) |
| S5-10 | Mock scripted tool-calling mode (`--script`) | PB-024, PB-043 | Mock unit tests; a contract test drives a two-step tool round trip | Done: `--script` (`f69773a`); `--port 0` reports the bound port (`28d34b3`) |
| S5-11 | `agent::run_loop` with `PM-7` limits, stop reasons, malformed-call handling, cancellation | PB-024 | Integration tests against the scripted mock: completes, each limit reached, guard refusal, malformed call recovered, cancel mid-tool | Done: `agent/mod.rs`, `tests/agent_loop.rs` (8 tests) (`2f33d87`) |
| S5-12 | `catalysta-exp` crate: run plan format (blocks, arms, seeds, randomized order), disposable working copies excluding `experiments/`, experiment-only auto-approve that refuses non-disposable roots | PB-043 | Tests: a copy never contains `experiments/`; auto-approve refuses a path outside its temp root | Done: `crates/catalysta-exp` (`3a9f1c4`). Copies are snapshots without history, made through a temporary index |
| S5-13 | Harness scoring and metrics: hidden-suite runner, per-run JSON, aggregate CSV, Wilson intervals; M1–M4, M9–M13 computed, the rest "n/a" | PB-043 | A mock dry run of a toy W1 task and a toy W2 prompt produces complete records end to end | Done: `score.rs`, `metrics.rs`, `tests/dry_run.rs` (`3a9f1c4`). The block seed is recorded but not yet sent to the server (K-024) |
| S5-14 | Measure Catalysta's repository against the W1 rule with the app's estimator; choose W1 candidates (≥ 4) and record the contamination check | PB-055 | `experiments/exp-1/w1/` task statements and oracles; measurement recorded | Done: 580,262 tokens = 17.7× W; 4 W1 tasks with oracles validated against reference solutions (`190b9b5`; `experiments/exp-1/w1/measurement.md`) |
| S5-15 | Write ≥ 2 W2 app prompts (≥ 20 numbered requirements, early-only requirements marked) with hidden acceptance suites and needles | PB-055 | `experiments/exp-1/w2/`; each suite runs against an empty repository and fails every requirement | Done: ledgerly and mdsite, 24 requirements each; suites fail 24/24 empty and pass 24/24 on reference apps (`190b9b5`) |
| S5-16 | Arm R smoke: one W1 candidate and one W2 prompt run once on the live server at 128k, if the PO's Polystrata profile is available | PB-043 | Run records stored; issues logged. Not a pilot result: PB-054 owns the pilot | Done 2026-12-11: see *Live Arm R smoke* below. Led to two fixes (`f067353`, `ef75a26`) |
| S5-17 | Docs: `PROJECT_CONTEXT.md`, `DECISIONS.md` (S5-Q1–Q10 and any new decisions), `KNOWN_ISSUES.md`, `DYNAMIC-SCRUM.md` statuses, this plan | All | Docs match the code | Done: this plan, `DECISIONS.md` D-041–D-043, `KNOWN_ISSUES.md` K-024–K-026, `DYNAMIC-SCRUM.md`, `PROJECT_CONTEXT.md` |

## Acceptance summary

Sprint 5 is successful when:

1. Tools implement one interface and register in one registry; the loop does not know tool specifics (`TL-1`, `TL-6`).
2. No tool can read or write outside the workspace root through any tested escape vector (`PI-6`).
3. Every tool result is capped at ingestion with a handle to the full output (`TL-4`, `CX-5`(a), `CX-5b`); every execution is recorded and cancellable with a timeout (`TL-5`).
4. Every model request the loop makes goes through `run_turn` (queue and preflight guard); 0 over-limit requests in the loop's integration tests (`ARCH-7`, `CX-8`).
5. The loop stops for a recorded reason, and reaching a `PM-7` limit is reported, not silent.
6. The harness runs an Arm R dry run of a W1 task and a W2 prompt end to end against the mock and writes complete metric records (`TI-10`); experiment auto-approve cannot run outside a disposable copy.
7. EXP-1 subjects exist: the W1 measurement, ≥ 4 W1 candidates, ≥ 2 W2 prompts with hidden suites, and needles, ready for the pilot to freeze.
8. `cargo fmt --check`, clippy with `-D warnings`, all Rust tests (after `cargo build --workspace`, K-019), and the frontend gates pass; Sprint 1–4 behavior is intact.

## Verification commands

```bat
cd "e:\Software Projects\Catalysta"
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build --workspace
cargo test --workspace
cd apps\desktop\frontend
npm run typecheck
npm run lint
npm run format:check
npm run test
npm run build
```

Use the msvc toolchain pinned in `rust-toolchain.toml`. If the incremental cache is locked ("Access is denied"), set `CARGO_INCREMENTAL=0`.

## Dependencies on the PO

- Authorization for Sprint 5 and answers to S5-Q1–Q10.
- A Polystrata profile at 128k for Arm R (S5-16 and the Sprint 6 pilot).
- Review of the W1 candidates and W2 prompts before the pilot freezes them.

## Risks

| ID | Risk | Mitigation |
|---|---|---|
| R-032 | `run_command` before the policy engine can damage the machine (a model runs a destructive command) | Headless only; auto-approve only in `catalysta-exp` inside a disposable copy it created; cwd pinned; process tree killed on timeout. Commands are not sandboxed from the OS, so runs use a non-admin account and the PO's machine state is not relied on |
| R-033 | Path canonicalization on Windows misses an escape vector (8.3 names, junctions, `\\?\`) | Per-vector tests; canonicalize the nearest existing parent for new files; fail closed on any resolution error |
| R-034 | Tiel Coder's tool-call output is malformed often enough to dominate runs | Malformed calls go back to the model as errors and are counted (M9); the S5-16 smoke shows the rate early, before the pilot |
| R-035 | Catalysta's repository does not meet the W1 rule (≥ 96k tokens) or has too few qualifying tasks | Measure first (S5-14); fall back to an open-licensed Rust or TypeScript repository with a Windows-runnable suite, recorded in the subject notes |
| R-036 | Hidden suites leak into the agent's view | Working copies built without `experiments/` (S5-12 test); suites copied in only after the run ends. Not enough on its own: `run_command` can read outside the copy, which names the source repository's path (K-028). Copies are now deleted on every exit path and tool calls that mention hidden material are flagged for review; isolating runs is decided before PB-054 |
| R-037 | 34 points is at the top of observed velocity, and Sprint 4 also absorbed many PO requests | Order puts the loop and Arm R dry run first; PB-055's W2 suites are the first thing to move to Sprint 6 if needed, since the pilot (S6) is what freezes them |

## Added during the sprint (2026-12-11)

| Change | Why | Decision |
|---|---|---|
| `read_file` reports a content version; `edit_file` and `write_file` accept it and refuse stale writes | S5-07's "content-hash version check" needed a way for the model to know the version | D-042 |
| `pipeline::run_step` with `StepInput::ToolResults`; tool results are recorded only after the guard passes, and continue the user's turn | One request path for chat and the loop (`ARCH-7`) | D-042 |
| Calls the provider could not parse, unknown tools, and schema failures go back to the model as errors and count as malformed (M9) | Keep the run going; measure the rate | D-042 |
| The mock binds `--port 0` and prints the bound port | Parallel tests raced for "free" ports and talked to each other's mocks | D-042 |
| Experiment runs use PowerShell with a process-scoped `-ExecutionPolicy Bypass`; the app's default shell is unchanged | `.ps1` suites (and agent-written scripts) failed under the machine's execution policy | D-043 |
| `run_command` reports the last native program's exit code under PowerShell; the EXP-1 system prompt names the shell | Found in the live smoke: wrong exit codes and bash idioms | K-027 |
| The plan's endpoint takes a `reasoning_level`; run profiles set thinking and reasoning levels explicitly (`eb78c4d`) | The PO's model has reasoning levels; detection would have left the first steps without `reasoning_effort` | D-043 |
| The harness records each block's seed but does not send it to the server | `ChatOptions` has no seed yet; sampling is otherwise identical across arms | D-043, K-024 |
| Fallback completion estimates count tool-call payloads (`7d04b3f`) | A tool-only reply with a whole file in `write_file` was recorded as 0 completion tokens when the server reported no usage | Codex review, PR 6 |
| `edit_file` and `write_file` keep a file's Unix permissions (`1ce5be1`) | The atomic replace dropped executable bits | Codex review, PR 6 |
| M2 counts server overflows from `ProviderError::ContextOverflow` (`5e7a7f0`) | Matching one message fragment missed other servers' wording | Codex review, PR 6 |
| The wall-clock limit also stops a model request in flight (`84408dd`) | The deadline was checked only between steps | Codex review, PR 6 |
| `run_command` kills the whole process group on Unix (`b2ec22f`) | Descendants holding the pipes kept a call blocked past its deadline | Codex review, PR 6 |
| Copies are deleted on every exit path; tool calls that mention hidden material are flagged (`6c103fb`) | `run_command` could reach the hidden suites through the source repository's path, or a failed run's copy | Sprint 5 review, K-028 |
| The ingestion cap searches only a window at each end and estimates the total of output over 1 MiB (`532403a`) | Capping an 8.7 MB output took 38 s in a debug build; the tokenizer's quadratic cost on long runs is K-029 | Sprint 5 review |
| Tool calls get a new id when the server sent none or reused one (`905b60f`) | Results are paired with calls by id; a server numbering from `call_0` in every reply could mispair them | Sprint 5 review |
| `delete_file` removes a symlink or junction itself, not its target (`4c01339`) | Resolving the whole path followed the link | Sprint 5 review |
| CI builds, lints, and tests the core, the runner, and the mock on Linux (`1e1478b`) | The Unix-only code (process groups, file permissions) had never run | Sprint 5 review |
| A tool stopped by the wall-clock limit always ends `interrupted` | The tool's own deadline raced the watchdog's cancel, so the same stop was sometimes counted as a failed call (M9) and the loop test was flaky | Sprint 5 review |

## Live Arm R smoke (S5-16, 2026-12-11)

One run each of `w2-a1-ledgerly` and `w1-t2-env-scrub` under Arm R on the PO's server (`tiel-coder-35b-a3b-ud-q3_k_xl` at `http://127.0.0.1:8080`, 131,072-token context, thinking on at the medium level), with smoke caps of 80 and 60 steps instead of the real 400 and 200. Not a pilot result; PB-054 owns the pilot.

| Run | Stop | Score | Steps | Wall clock | Total tokens | Peak utilization (p95) | Malformed calls | Notes |
|---|---|---|---:|---:|---:|---:|---:|---|
| W2 ledgerly | Step cap (80) | 1 of 24 | 80 | 22 min | 2.21 M | 40% | 0 | Cut off mid-refactor: `save_ledger` referenced an undefined variable, so even `init` crashed and 23 checks failed on that. M11 (first runnable output) at step 10 |
| W1 env-scrub | Step cap (60) | **Oracle passed** | 60 | 25 min | 2.39 M | 52% | 1 (1.5%) | The change was complete and verified; the agent was committing it when the cap hit |

Both runs: 0 server overflows, 0 silent-truncation warnings, 0 ledger integrity failures, reasoning on every step.

**What it showed:**

- **The harness works live end to end:** copies, auto-approve, the loop, thinking with `reasoning_effort`, hidden suites, and metrics.
- **Cost is far below the planning ceiling.** About 16.5 seconds and 28,000 tokens per step for W2, and 25 seconds and 40,000 tokens per step for W1 (which includes cargo builds), so a full 400-step W2 run would take roughly 1.8 hours and a 200-step W1 run about 1.4 hours, if the per-step figures hold as the context grows (spec ceiling: 3.6 h and 1.8 h at 32k). Arm R at 128k is the expensive arm, so the small-window arms should be cheaper. The pilot measures this properly.
- **A `run_command` bug (fixed, `f067353`).** Windows PowerShell 5.1 reports failure for a program that succeeded but wrote to stderr through `2>&1`. Cargo prints its progress to stderr, so passing builds and tests were reported to the agent as "exit code 1", and M9's failed-call rate (16% and 33% here) was inflated. PowerShell commands now exit with the last native program's exit code (K-027).
- **Shell friction (fixed in the prompt, `ef75a26`).** The agent's first commands used `&&` and `tail`, which Windows PowerShell 5.1 rejects. The shared system prompt now names the shell and its equivalents. It is the same in every arm, and the subjects are not frozen.
- **Step caps matter for W2.** At 80 steps the app was mid-build; whether 400 steps is enough is a pilot question.

## Sprint Review

**Review date:** TBD

**Outcome:** TBD
