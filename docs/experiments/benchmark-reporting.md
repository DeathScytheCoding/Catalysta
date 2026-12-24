# Core benchmark suite and release reporting

**Status:** D-070, approved 2026-12-18. Planning only; no new sprint authorized or benchmark run. This policy does not change EXP-1, D-061, or any acceptance threshold. No additional release gate.

## Suite

| Suite | Work item | Start condition |
|---|---|---|
| [Compact-Bench](https://github.com/cai-jianfeng/compact-bench) | PB-076, EXP-2 | EXP-1 complete and context research authorized |
| [CompAct-Bench](https://compaction-eval.github.io/CompAct-Bench/) | PB-083, EXP-2 | After the Compact-Bench pilot; verify public runnable subset |
| [BFCL](https://gorilla.cs.berkeley.edu/leaderboard) | PB-084, EXP-4/5 | After EXP-1 and tool-recovery implementation; verify selected function-call and multi-turn tracks |
| [LongMemEval-V2](https://github.com/xiaowu0162/LongMemEval-V2/) | PB-085 | After EXP-1 GO and project memory is implemented |

Start each with a small, fixed pilot subset and sequential runs on the local endpoint. Pin upstream code/data, review licenses and upstream notices, check runnable workloads, preserve isolated oracles, and record any unavailable cases. Do not imply upstream leaderboard comparability for an adapted subset/protocol. Keep safety, permissions, guards and approvals invariant across variants. Compare the same model/backend/settings on matched tasks with optional enhancement disabled vs enabled, not the unsafe removal of critical protections. Use a separate official upstream baseline if supported. No score is inferred from research-paper claims.

- **BFCL:** Evaluate call/schema correctness, multi-turn completion, bounded recovery, errors and unauthorized invocations; combine with Catalysta fault-injection fixtures. Record scores by track and whether native/prompt tool calling was used.
- **LongMemEval-V2:** Compare memory-enabled and memory-disabled conditions on identical session histories and test items, with typed lexical memory, source provenance, knowledge updates, abstention and cross-session reuse. No semantic/vector requirement for MVP. Track cost and correctness; preserve separation of scoring material from agent access.

## Release-linked report format (PB-086)

Create a versioned Markdown report for each release with available benchmark evidence, e.g. `docs/benchmarks/vX.Y.Z.md`, with links to immutable test configuration and raw artifacts (redact secrets/private data). Record:

- Release tag and tested commit, harness and upstream tool/data revisions, benchmark track/subset, eligibility and score denominators, date, environment and oracle.
- Model ID/version/quantization, serving backend, hardware, context window and token/reasoning budgets, settings, prompts, tool schemas, seeds, repetitions and sample counts.
- Baseline and enhanced result, metric direction/units, absolute delta (percentage points for percentages where applicable) and uncertainty when available; include failures/aborts, retention and safety outcomes, resource cost and limitations. Compare only equivalent conditions and identify any change in protocol. A new protocol becomes a separately labeled series.
- Distinguish native Catalysta vs unmodified upstream vs Catalysta-adapted evaluations, experimental vs shipped feature, and pilot vs scored/confirmed results. Do not present a pilot or unreleased development run as a released benchmark result. Never delete a failed run or substitute an unrelated baseline.
- Review by PO before publication; no positive claims unsupported by score evidence. Avoid exposing private repositories, hidden oracles or secrets.

## README: living best released results

The root `README.md` is the current public summary, not the historical log. When a release yields a better verified, comparable result for an existing series (benchmark/version, track/subset, metric, same model/backend/quantization, comparable settings and budget/protocol), refresh that row to the new best score and link the new tagged report. Add newly evaluated series as separate rows instead of replacing unlike results. For each row show benchmark/metric, released model/configuration, matched baseline, best Catalysta score, delta, release tag and report link; include denominators when needed.

If a new release is worse, preserve the labeled previous best and disclose the latest release result/regression and link in the summary rather than implying the best score is current. If data is missing or the methodology changes, label the result as untested/noncomparable and link the historical series; do not fabricate a delta. Correct invalidated results transparently with a correction note, even if the correction lowers a published best. No blanket claim that all models improve.

## Release notes: historical progression

Each release's notes should contain a Benchmark Results section once scored results exist; record the results available for that specific release, comparing with the immediately prior comparable released result as well as a matched baseline where appropriate. Include improved, unchanged and regressed results, new suites/changed protocols, skipped/unrun tests and material limitations; link the detailed versioned evidence report. If not rerun, state that rather than copying old numbers as fresh results. Retain earlier release notes and benchmark reports as historical snapshots (append labeled corrections with provenance if needed; never silently overwrite). This is the history of improvement across releases, not a rolling best-only leaderboard.

For pre-benchmark releases, use “No new verified benchmark results” if relevant instead of publishing fictional numbers. Publishing results is a reporting responsibility, not a new pass/fail release gate.

## Review checklist

- [ ] Report corresponds to actual released source/tag, pinned dataset and reproducible run artifacts.
- [ ] Compared conditions, sample counts, failures, metric direction and delta are explicit.
- [ ] README updated for improved/new verified released results; older best version remains labeled if latest regresses.
- [ ] Release notes capture the release's results and any regressions, missing data or protocol changes.
- [ ] Previous release history retained, links verified, secrets and hidden test material not exposed.
- [ ] EXP-1 and its frozen protocol untouched.
