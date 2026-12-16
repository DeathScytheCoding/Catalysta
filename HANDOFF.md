# Handoff — sprint/sprint-6
_Last updated: 2026-12-13T17:35:00-05:00 · Tool: claude-code · Session: default_

## Active Task
Implementing Sprint 6 of Catalysta (truncation, compaction, the EXP-1 Arm R pilot and arms A/B/D), authorized by the PO on 2026-12-12 (D-045, plan decisions D-046); tonight's re-pilot and A/B/D live check were started as the session's last action.

## Current State
**Done** (all squash-merged into `sprint/sprint-6`, one commit per task, nothing pushed; 30 commits ahead of `main`):
- S6-01 seed (K-024), estimator long runs (K-029), contract-test ports (K-026).
- S6-02 hidden suites/needles moved to `E:\Software Projects\Catalysta-exp1-hidden\` (own git repo; reference solutions kept there); W1 copies exclude path-bearing files; W1 pin `3a9f1c4` kept (reachable from `main`).
- S6-03 Arm R pilot (attempt 2, 10 runs, 5 h 57 min) — results in `plans/sprint-6.md` "Arm R pilot results". Led to D-048: t4 dropped; new W1 tasks t5-server-timings and t6-move-copy; ledgerly extended to 36 requirements (all validated against references).
- EXP-1 model switched to Qwen4 35B-A3B at reasoning `high` (D-047).
- Run budget: 10 h per night over several nights, 2 repeats, Arm R reused from the pilot, caps 40/75 min, whole blocks per night (D-049, approved).
- S6-04 operations `truncate`/`restore`/`compact`/`reduce`, `summary` items, stubs (`crates/catalysta-core/src/context/view.rs`), atomic `append_operations`/`append_compaction` (`context/store.rs`).
- S6-05 Tier-1 rules (b)(c)(d)(f)(g) + (h) (`context/truncation.rs`).
- S6-06 `context_release`/`context_recall`, hold + hysteresis, M8 counters (`agent/context_tools.rs`, `agent/mod.rs`).
- S6-07 pressure ladder (`context/pressure.rs`), S6-08 compaction with validation, fallback, rollback (`context/compaction.rs`, `compact_now` in `context/pipeline.rs`), S6-09 server-overflow retry via shared `relieve()` (`context/pipeline.rs`), K-020 resolved.
- S6-10 desktop chat runs `ContextPolicy::product()` (`context/policy.rs`, `apps/desktop/src-tauri/src/chat.rs`) with a "Context compacted" note (`apps/desktop/frontend/src/components/Chat.tsx`).
- S6-11 arms R/A/B/D as policies (`crates/catalysta-exp/src/plan.rs` `arm`), experiment-only sliding window, M5/M8 metrics, `--max-hours` night batching with resume (`crates/catalysta-exp/src/night.rs`, `main.rs`).
- S6-12 product-policy soak (`crates/catalysta-core/tests/context_soak.rs`): 0 overflows, 0 false truncation warnings; AC-CX-2 measured only (~9–11 compactions/100 turns). Fixed port exhaustion (K-034): provider reuses one streaming client (`provider/openai.rs` `streaming_client`), mock sends Content-Length.
- S6-16 (added by PO, PB-060, D-050): CX-9 pinned-head cap for large user messages (`view.rs` `USER_PIN_CAP_TOKENS`, `has_attachment`, `pinned_head`). K-033 partly resolved.
- Progress tooling: `catalysta-exp progress`, `experiments/exp-1/watch-progress.ps1`.

**In flight:**
- Nothing running. The night of 2026-12-12/13 was lost to a launcher hang (K-035, fixed in `d481a72`); its one finished run (t6-move-copy r0, passed) is kept in `Catalysta-pilot\out-2-attempt-1`. Tonight's runs still need starting: `powershell -NoProfile -ExecutionPolicy Bypass -File "E:\Software Projects\Catalysta\experiments\exp-1\run-tonight.ps1"` (re-pilot `pilot-2.json` from `bin`/`c5a889a` into `out-2`, then A/B/D smoke `smoke-abd.json` from `bin-smoke`/`e5b7c4a` into `out-smoke`; ~6.5 h + up to 2.25 h). Runner stderr goes to `pilot-2.log`/`smoke-abd.log`, stdout and exit codes to `*.out.log`.

**Tried and rejected:**
- Soak mocks on `--port 0` with piped stdout — failures were really port exhaustion (K-034); soak keeps free-port start-up plus a lock (`ONE_SOAK_AT_A_TIME`).
- Re-pinning W1 to a new commit — unnecessary, `3a9f1c4` is reachable from `main`.
- Freezing the subjects after pilot 1 — PO chose harder subjects instead (D-048).

## Next Steps
1. Check tonight's results: `& "E:\Software Projects\Catalysta-pilot\bin\catalysta-exp.exe" progress --out "E:\Software Projects\Catalysta-pilot\out-2"` (and `out-smoke` with `bin-smoke`); read `runs/*.json`, `metrics.csv`, and the two logs. Look for empty replies (`emptyReplies`), `runner.log` warnings, hidden-material flags.
2. Re-pilot filter: keep W1 tasks with ≥ 1 of 2 Arm R passes among t1, t2, t3 (from attempt 2) and t5, t6 (tonight); need ≥ 4 kept. Check t5/t6 ledger totals exceed 1.5 × W = 49,152 tokens and ledgerly's finished code + session ≥ 98,304. Record a results section in `plans/sprint-6.md` like "Arm R pilot results".
3. A/B/D smoke: confirm each arm ran at 32k without overflows, note compactions (A, B), sliding-window drops (D), recalls (B); record in `plans/sprint-6.md` S6-13 row; log defects in `docs/KNOWN_ISSUES.md`.
4. S6-14 freeze (needs PO review of results): write `experiments/exp-1/freeze.md` (kept tasks, plan with arms A/B/C/D, 2 repeats, caps 40/75 min, seeds, hashes of prompts/suites/needles in `Catalysta-exp1-hidden`) and a Decisions Log entry. The 85/70% sliding-window thresholds go into the freeze.
5. S6-15 docs: done 2026-12-13 (`eb45c7e`) except the S6-13/S6-14 results and the Sprint Review. K-031 and K-032 resolved (`8a1195b`, `ba4bf58`); K-025 now required in CI (`d745d46`), result pending the sprint PR's CI run. The PO's Tidewater frontend (S6-17, `929e5e8`) is in review.
6. Then the Sprint Review in `plans/sprint-6.md`; do not push or open a PR until the PO approves; do not start Sprint 7 without explicit PO authorization.

## Key Decisions
- **Decision:** Steps (one request/response, the ledger `run_id`), not user turns, are the unit for recency, staleness, holds, compaction tail · **Why:** a headless run is one user turn · **Alternative considered:** user turns (rules would never fire).
- **Decision:** Recall appends the original as a new tool result rather than un-truncating · **Why:** keeps the prompt prefix stable (CX-10) · **Alternative considered:** `restore` of the old item (shifts the prefix).
- **Decision:** Summary items are sent as user messages placed where the first replaced item was · **Why:** Qwen's chat template refuses a system message after the first · **Alternative considered:** system message.
- **Decision:** Compaction commits only if a trial view fits; otherwise nothing is written and the turn is refused · **Why:** CX-7/CX-11 rollback without partial state · **Alternative considered:** commit then roll back.
- **Decision:** Empty replies (no text, no tool calls) are dropped and re-asked up to 2 times; in-stream `{"error":...}` events are errors and retried before output · **Why:** pilot attempt 1 lost runs to empty replies (K-030) · **Alternative considered:** treating them as "done".
- **Decision:** Scored runs: 2 repeats, Arm R reused from the pilot, whole blocks per night (D-049) · **Why:** PO has ~10 h model time per night · **Alternative considered:** full 90-run design (40–50 h).

## Open Questions
- [ ] Should the spec bound total pinned user content (K-033 remainder)? CX-9 caps each message only; chats with many sub-2k pastes still end in refusals.
- [ ] PO manual check: a small-window profile in the desktop app should show "Context compacted" instead of a refusal (S6-10).
- [ ] Does tonight's re-pilot yield ≥ 4 W1 tasks passing the filter, and do t5/t6 and ledgerly meet the size bars? If not, the PO decides between more subjects and a Decisions Log relaxation.
- [ ] Sprint 7 (folding PB-021, scored runs PB-044) needs explicit PO authorization.

## Working Environment
- Branch: `sprint/sprint-6` · Base: `main` (sprint branch cut from `main` at `5ceaa6e`)
- Workflow (CLAUDE.md): each task on its own branch from `sprint/sprint-6`, `git merge --squash` with one commit `type(scope): title` + past-tense bullets + `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`, delete the task branch; never push before PO approval; LF line endings.
- Commands to run (msvc toolchain, Git Bash): `export PATH="/c/Users/popcheese/.rustup/toolchains/stable-x86_64-pc-windows-msvc/bin:$PATH"`, then `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo build --workspace`, `cargo test --workspace`; frontend in `apps/desktop/frontend`: `npm run typecheck`, `npm run lint`, `npm run format:check`, `npm run test`, `npm run build`.
- Experiment scripts must be started with `powershell -NoProfile -ExecutionPolicy Bypass -File <script>` (the machine refuses unsigned scripts).
- Avoid heavy builds/tests while experiment runs are going (timings, S6-Q11).
- Known broken / skipped: none failing; K-031 (`agent_loop::cancelling_mid_tool_stops_the_run`) failed once under load; K-025 symlink/8.3 confinement tests skip on this machine.
- Changed files (`git diff --stat HEAD`):
  ```
  (clean working tree; HANDOFF.md is untracked)
  ```

## Context for the next tool (3-5 sentences)
Catalysta is a Rust (Tauri) local AI coding editor whose differentiator is context management; Sprint 6 built Tier-1 truncation, release/recall, the pressure ladder, compaction with rollback, the server-overflow retry, the chat integration, and EXP-1 arms A/B/D, all through one pipeline in `crates/catalysta-core/src/context/pipeline.rs` configured by `ContextPolicy`. The plan of record is `plans/sprint-6.md` (task table S6-01…S6-16 with statuses), decisions are in `docs/DECISIONS.md` (D-045…D-050 this sprint), and known issues in `docs/KNOWN_ISSUES.md`. The EXP-1 experiment runner is `crates/catalysta-exp`; its subjects are in `experiments/exp-1/` with hidden suites outside the repo in `E:\Software Projects\Catalysta-exp1-hidden\`, and all live runs write to `E:\Software Projects\Catalysta-pilot\`. The PO (the user) was asleep when this was written; tonight's runs were the last action, so the next session should start by reading their results, then finish S6-13/S6-14/S6-15 and prepare the Sprint Review. Written by Claude Code; any tool may pick it up.
