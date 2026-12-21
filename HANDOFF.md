# Handoff — sprint/sprint-7
_Last updated: 2026-12-18T14:00:00-05:00 · Tool: claude-code · Session: default_

## Active Task
Sprint 7 of Catalysta (folding + EXP-1 scored runs): all code is built and verified; the PO is running the 48 scored EXP-1 runs over ~4 more nights, after which the probe pass, analysis, results file, gate decision, and Sprint Review remain.

## Current State
**Done:** (all on `sprint/sprint-7`, 30 squashed task commits since `main` `493ceea`, then a merge of `main` (PRs 9, 10) and one reconciliation commit `68368b4`; nothing pushed)
- Folding: `crates/catalysta-core/src/context/branch.rs`, `segmentation.rs` (H1–H4, `close_stale`), `folding.rs`; pipeline `fold_branches`/`fold_one` and ladder fold actions in `context/pipeline.rs`.
- Compaction absorbs earlier summaries, merged mechanically (D-065): `context/compaction.rs` `parse`, `absorb`, `expand`.
- Arm C, M6, M7: `crates/catalysta-exp/src/plan.rs` `arm("C")`, `metrics.rs`, `probe.rs` (`catalysta-exp probe`, `--rescore`), `analyze.rs` (`catalysta-exp analyze`, decision rule, `USER_CONSTRAINT_SLIPS`=2 per D-068).
- Equivalence test vs frozen `fcd5863`: `crates/catalysta-exp/tests/arm_equivalence.rs` + `tests/golden/`.
- Agent soak `crates/catalysta-core/tests/agent_soak.rs` (K-039: 8k targets unmet); safe chat rendering PB-053 (`apps/desktop/frontend/src/components/chat/ToolCalls.tsx`, `unicode.ts`, `SafeMarkdown.tsx`, `apps/desktop/src-tauri/src/links.rs`).
- Freeze amended and confirmed (D-067, `experiments/exp-1/freeze.md` §11); AC-EX-4 decision part via probes (D-066), user part ≥54/56 (D-068).
- Scored runner frozen in `E:\Software Projects\Catalysta-pilot\bin-scored-2` (build of `3dad0d9`); Arm R's 12 reused records placed in `Catalysta-pilot\out-scored` by `experiments/exp-1/place-arm-r.ps1`.
- Night 1 (2026-12-18 01:27, 7h48m): 8 runs, 2 blocks (ledgerly r1; t3 r0), 0 overflows/unrecoverable. 40 runs left (~33h).
- Sprint Review drafted at the end of `plans/sprint-7.md`.
- `main`'s research roadmap merged (2026-12-18): main's D-063/D-064 are now **D-069/D-070**, its PB-071–083 now **PB-074–086**; Sprint 7's branch-tools item PB-070 is now **PB-073** (collided with D-055's PB-070). No scope change; see `plans/sprint-7.md` "Research roadmap merged from `main`" and the renumbering note in `docs/DECISIONS.md`.

**In flight:**
- Scored nights 2–5, started by the PO with `experiments/exp-1/run-scored-night.ps1` (resumes; writes `out-scored-<stamp>.log`).

**Tried and rejected:**
- Model rewriting the carried compaction digest — ~4,400 tokens/compaction, half of Arm A's wall clock (re-smoke 1).
- Keeping summaries verbatim — compaction thrash (Arm C smoke S7-08).
- Whole-word probe scoring — marked 10 correct answers wrong; replaced by stem matching.

## Next Steps
1. Each morning, check night progress: last lines of `Catalysta-pilot/out-scored-*.log`, run records in `out-scored/runs/*.json`, and that `Catalysta-pilot/copies` is empty; report per-block scores to the PO.
2. After all 60 records exist: build current code (`cargo build --release -p catalysta-exp`) and run `target/release/catalysta-exp probe --plan experiments/exp-1/plan.json --out "E:/Software Projects/Catalysta-pilot/out-scored"` (~120 requests, server must be up), then `catalysta-exp analyze --out <same>` (uses D-068 threshold; frozen runner's analyze predates it).
3. Write `docs/experiments/exp-1-results.md` from `out-scored/analysis.md` (§6.10 evidence rule: runs, prompts, suites, thresholds, Wilson intervals, aborted runs; note retention is a sanity check per D-068), record the gate decision in `docs/DECISIONS.md` as proposed (next free ID is D-071; state the gate outcome separately from any desktop-chat default change, since §5.2d orders EXP-2 before default-strategy decisions), ask the PO to confirm.
4. Complete the Sprint Review in `plans/sprint-7.md`, update `docs/DYNAMIC-SCRUM.md`, `PROJECT_CONTEXT.md`; then the PO reviews and approves the push/PR.

## Key Decisions
- **Decision:** D-064 S7-Q1–Q10 as recommended (folding off in chat until gate; offline probes; one new runner) · **Why:** PO approval · **Alternative considered:** start A/B/D early — rejected, would split the build.
- **Decision:** D-065 compaction absorbs summaries, merged without model · **Why:** thrash and cost seen in smokes · **Alternative considered:** thrash guard / leave it.
- **Decision:** D-066/D-068 AC-EX-4 measured by probes, user part ≥54/56 · **Why:** all needles sit in the pinned prompt, so retention can't discriminate arms · **Alternative considered:** plant needles mid-run (reopens freeze).
- **Decision:** D-067 freeze amendment confirmed; PO starts nights himself/themselves · **Why:** PO choice.

## Open Questions
- [ ] Gate decision confirmation after analysis (PO).
- [ ] K-039 (AC-CX-2/AC-CX-8 at 8k) and K-033 — after the gate.
- [ ] Sprint 8 needs explicit authorization.

## Working Environment
- Branch: `sprint/sprint-7` · Base: `main`
- Commands to run: `cargo fmt --all -- --check`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo build --workspace`; `cargo test --workspace`; frontend in `apps/desktop/frontend`: `npm run typecheck && npm run lint && npm run format:check && npm run test && npm run build`. Agent soak matrix: `cargo test -p catalysta-core --test agent_soak -- --ignored --nocapture`.
- Known broken / skipped: none; avoid builds/tests while a scored night runs (slows runs). Workflow per `CLAUDE.md`: one task branch per change, squash-merge to `sprint/sprint-7`, no push before PO approves the Sprint Review.
- Changed files (`git diff --stat HEAD`):
  ```
  (clean)
  ```

## Context for the next tool (3-5 sentences)
Catalysta is a Rust/Tauri coding agent whose differentiator is context management; Sprint 7 added branch folding and is now running EXP-1, the pre-registered experiment (spec `docs/MASTER-SPEC.md` §6.10, frozen design `experiments/exp-1/freeze.md`) that gates later work. The scored runs execute on the PO's local model server (`http://127.0.0.1:8080`) from the frozen binary in `Catalysta-pilot\bin-scored-2`; do not change frozen files or start runs without the PO's go-ahead, and record any threshold change in `docs/DECISIONS.md` before scored runs. Everything left is post-processing of the runs (probe, analyze, results file, gate decision) and sprint wrap-up docs. Written by Claude Code; any tool may pick it up.
