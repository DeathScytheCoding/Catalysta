# Catalysta — Project Context

> Last updated: 2026-12-18 (Sprint 7 scored nights under way; research roadmap D-069 and benchmark suite D-070 merged from `main`; America/Indianapolis, UTC-5).
> Read this first. Captures what Catalysta is, where the spec lives, current phase,
> exact build/test commands, and what hurt while working here.

## What Catalysta Is

A **Windows-first, local-first AI coding environment**. Architecture separates a UI-agnostic
**Rust core** (owns all state/business logic) from a **pure view** (React frontend). Every model
request passes through a preflight guard (`context::pipeline::run_turn`, since Sprint 4).

**MVP scope (rescoped 2026-12-09, spec v3.0):** (1) chat with tool calling, built on the Sprint 3
streaming chat and request queue; (2) an integrated IDE surface on an *embedded* editor component
(CodeMirror 6 recommended, spike-gated; no editor from scratch), plus file explorer and terminal;
(3) Git tools (status, diff, stage/unstage, commit, branch; not a full client); (4) context folding
and intelligent truncation, the core differentiator, with the ledger, preflight guard, and recovery
design; (5) project memory, a structured agent-maintained store of typed entries (no embeddings).
**Deferred, not deleted:** multi-agent orchestration/subagents (incl. stalled-agent detection and
escalation), the full persistent knowledge base, mobile/remote supervision. **Planned v2:**
scrum-style Backlog/Sprint/Task views over project memory.

- **License:** GPL-3.0-or-later.
- **Authoritative spec:** [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md) (v3.0, 2026-12-09).
- **Subordinate:** [`docs/DYNAMIC-SCRUM.md`](docs/DYNAMIC-SCRUM.md), [`docs/DECISIONS.md`](docs/DECISIONS.md),
  [`docs/KNOWN_ISSUES.md`](docs/KNOWN_ISSUES.md).

## Research roadmap (approved 2026-12-18, D-069)

The [master spec §6.11](docs/MASTER-SPEC.md) and [research consolidation](docs/research/2026-12-18-consolidation.md) describe approved experiments, **not implemented features**. Sprint 7 (authorized 2026-12-16, D-063) is running EXP-1; the roadmap adds nothing to it. EXP-1's D-061 freeze, with the amendments recorded before the scored runs (D-065 to D-068, `experiments/exp-1/freeze.md` §11), remains authoritative and unchanged by this roadmap. Do not insert later compaction/recovery/workflow/profile behavior into any EXP-1 arm.

- Extend the Rust context pipeline with typed ledger-derived execution state, transparent extraction and hybrid summary candidates. Keep original ledger and provenance, budget guard and rollback; measure before choosing a default.
- Use existing tool registry/agent loop and completion protocol for opt-in safe error repair and evidence-based verification. Never change authorization or fabricate results.
- EXP-2 reuses the headless experiment infrastructure and adopts Compact-Bench as an external suite; see [protocol](docs/experiments/exp-2-plan.md). EXP-3–5 measure verification, recovery and model-profile pairing; run experiments separately after EXP-1 with approval.
- Bounded memory layers reuse existing schema if project memory is GO-authorized. Sequential isolated Manager/worker architecture (EXP-6), semantic retrieval and advanced consolidation remain post-MVP.

### Benchmark suite and reporting (D-070)

The PO approved CompAct-Bench, BFCL and LongMemEval-V2 in addition to Compact-Bench. PB-083–086 are unscheduled; CompAct-Bench follows the EXP-2 pilot, BFCL extends EXP-4/5, and LongMemEval-V2 follows EXP-1 GO and project memory. Do not alter the frozen EXP-1 or begin an implementation sprint on this authority. Maintain release-tagged benchmark reports and historical release-note deltas; refresh the README best-verified-release table when a comparable result improves, label regressions/noncomparability, and link evidence. See [reporting policy](docs/experiments/benchmark-reporting.md).

## Phase / Sprint

**Phase 0 = Foundation** (Sprint 1 + Sprint 2) is Done and committed.

**Phase 1 = streaming chat** (Sprint 3) is Done and merged to `main` (PR 4, 2026-12-10).

**Sprint 4 (Context core I: PB-011, PB-012, PB-042) is Done**: merged to `main` through PR 5 on 2026-12-11
after the review fixes (D-038 to D-040). Plan and review: [`plans/sprint-4.md`](plans/sprint-4.md).

**Sprint 5 (Tool loop and EXP-1 harness: PB-015, PB-057, PB-024, PB-043, PB-055) is Done**: merged to `main`
through PR 6 on 2026-12-11. Plan: [`plans/sprint-5.md`](plans/sprint-5.md).

**Sprint 6 (Truncation, compaction, pilot: PB-020, PB-058, PB-022, PB-059, PB-060, PB-054, PB-061; 35 points) is
Done**: merged to `main` through PR 8 on 2026-12-16. Plan and Sprint Review: [`plans/sprint-6.md`](plans/sprint-6.md).

**Sprint 7 (Folding and the experiment: PB-021, PB-044) is authorized (2026-12-16, D-063)** on branch
`sprint/sprint-7`. Plan: [`plans/sprint-7.md`](plans/sprint-7.md). Plan decisions S7-Q1–Q10 approved as recommended
(D-064); no scored EXP-1 run without the PO's go-ahead. **Workflow:** each
feature or fix on its own branch, squash-merged into `sprint/sprint-7` (one commit per task); nothing is pushed until
the PO approves after review. Sprint 8 needs explicit authorization.

### Sprint 7 at a glance (where things live)

- `crates/catalysta-core/src/context/`: `branch.rs` (branches computed from `branch_open`/`branch_close`/`fold`
  operations; `ContextOperation.branch_id`, migration 9), `segmentation.rs` (harness heuristics H1 exploration, H2 fix
  cycle, H3 repeated error, H4 superseded writes, over a step's work: its assistant items plus its calls' results;
  `close_stale` for ladder level 2), `folding.rs` (candidates, the fold prompt with its cap, `CX-4c` validation,
  fallback, chunking and merge). The pipeline folds after the step-end batch (`fold_branches`) and in `relieve` at
  levels 1-2 before compaction. Compaction absorbs every shown summary and merges its fields in without the model
  (D-065, `compaction::parse`, `absorb`, `expand`). Each step's usage report records `sent_items` and
  `sent_operations`. `ContextPolicy.segmentation`/`folding` are off in `product()` until the gate (D-064(6)).
- `crates/catalysta-exp/`: Arm C (`plan::arm("C")` = B + segmentation + folding), M6 and M7 in the metrics, `probe.rs`
  and `catalysta-exp probe` (offline retention probes from each run's ledger, `probes/NAME.json`), `analyze.rs` and
  `catalysta-exp analyze` (`AC-EX-1` to `AC-EX-7` as run counts and the decision rule; INCOMPLETE until every arm has
  every run).
  `tests/arm_equivalence.rs` holds request fingerprints of Arms A, B, D from `fcd5863` (A re-recorded for D-065).
- `crates/catalysta-mock/`: continues a script after folds (reads the step from its tool-call ids) and answers
  summarizer requests with a valid digest.
- `apps/desktop/`: tool calls shown in resumed chats (`chat/ToolCalls.tsx`), hidden Unicode flagged (`chat/unicode.ts`),
  links opened only after a confirm through `open_link` (`src-tauri/src/links.rs`).
- Tests: `tests/agent_soak.rs` (agent soak with folding; full matrix with `--ignored`), `tests/probe.rs`.
- `experiments/exp-1/`: `smoke-c.json`, `smoke-ac.json` and their launchers, `place-arm-r.ps1`, `run-scored-night.ps1`.

### Sprint 6 at a glance (where things live)

- `crates/catalysta-core/src/context/`: everything goes through one pipeline (`pipeline.rs`: `run_step`, shared
  `relieve()` for preflight and the server-overflow retry, `compact_now`), configured per conversation by
  `ContextPolicy` (`policy.rs`: `product()` for the app, `none()` for Arm R; the sliding window is experiment-only).
  `truncation.rs` holds the Tier-1 rules (b) superseded, (c) duplicate, (d) stale, (f) retry, (g) command reduce,
  (h) `CX-9` attachment; recency and staleness count **steps** (one request/response, the ledger `run_id`), not user
  turns. `pressure.rs` is the ladder (50/70/85%). `compaction.rs` selects, summarizes, validates the digest (one
  retry), falls back to a deterministic summary, and commits atomically or rolls back and refuses. `view.rs` renders
  truncated items as stubs with `ctx_` handles and pins the head of a user message over 2,000 tokens
  (`USER_PIN_CAP_TOKENS`). Summary items are sent as **user** messages at the first replaced item (Qwen's template
  refuses a later system message). `store.rs` appends operations atomically (`append_operations`, `append_compaction`).
- `crates/catalysta-core/src/agent/`: `RunConfig.policy`, `context_tools.rs` (`context_release`, `context_recall`;
  recall appends the original as a new tool result, keeping the prefix stable). Empty replies are dropped and asked
  again up to 2 times (K-030).
- `crates/catalysta-core/src/provider/openai.rs`: one cached streaming client (K-034, port exhaustion); the block
  seed is sent, with a fallback when a server rejects it; in-stream `{"error":…}` events are errors.
- `apps/desktop/src-tauri/src/chat.rs`: the chat runs `ContextPolicy::product()` and emits `chat-compacted`.
- Frontend (PB-061, Tidewater, D-053): tokens for light and dark in `src/styles/`, the shell with a navigation rail in
  `components/shell/`, Chat split into `components/chat/` (`MessageList`, `Composer`, `ContextTide` meter,
  `ChatControls`, `SafeMarkdown`, `Typewriter`, `CopyButton`), the event log in development builds only. Design
  concepts: `docs/design/pb-061/`.
- `crates/catalysta-exp/`: arms R, A, B, D as policies (`plan.rs` `arm`), night batching with `--max-hours` and
  resume (`night.rs`, `main.rs`), `progress` command and `progress.json`, M5/M8 metrics, `diffStat` against the
  copy's snapshot commit (K-032). Hidden suites, needles, and reference solutions live **outside** the repo in
  `E:\Software Projects\Catalysta-exp1-hidden\` (own git repo). Live runs write to `E:\Software Projects\Catalysta-pilot\`
  from frozen binaries (`bin` = `c5a889a` for the re-pilot, `bin-smoke` = `e5b7c4a` for the A/B/D smoke).
- `experiments/exp-1/`: `plan.json` (Qwen4 at reasoning `high`, subjects t1, t2, t3, t5, t6 and the W2 apps),
  `pilot-2.json`, `smoke-abd.json`, `run-tonight.ps1` (both night jobs, background), `watch-progress.ps1`.
- Tests: `tests/context_soak.rs` (two soaks, one at a time behind a lock), `tests/agent_loop.rs` (its helper takes an
  event watcher), `tests/dry_run.rs` (all four arms on the mock).

### Sprint 5 at a glance (where things live)

- `crates/catalysta-core/src/workspace.rs`: `Workspace::resolve` confines every tool path to the root (`PI-6`),
  canonicalizing each existing component; UNC, device, and drive-relative paths are refused up front.
- `crates/catalysta-core/src/tools/`: `mod.rs` (`Tool`, `ToolRegistry`, `ToolResult`, `builtin_registry`),
  `schema.rs` (argument checks), `cap.rs` + `blob.rs` (ingestion cap `min(8k, 10% of InputBudget)`, full output in
  the `blobs` table, migration 7), `lifecycle.rs` (`ToolExecutor`, append-only `tool_executions`, migration 8),
  `fs.rs` (read tools; `read_file` prints a content version), `write.rs`, `git.rs` (fsmonitor/ext-diff/textconv
  off), `command.rs` (`run_command`, `Shell`, Job Object tree kill), `process.rs`.
- `crates/catalysta-core/src/context/pipeline.rs`: `run_step(StepInput::User | ToolResults, tools)`; `run_turn` is
  the user-message case. Tool definitions count toward the guard. `view.rs` pairs tool calls and results.
- `crates/catalysta-core/src/agent/mod.rs`: `run_loop`, `RunLimits` (`PM-7`), `StopReason`, `ToolPolicy`
  (`ReadOnlyPolicy` only in the core), `RunReport`. Headless: nothing in the app calls it (D-041).
- `crates/catalysta-exp/`: the EXP-1 runner (`catalysta-exp schedule|run|summarize|measure`), disposable copies
  without history or `experiments/`, `AutoApprove` bound to one copy, hidden-suite scoring, metrics CSV and summary,
  `--dry-run` on the mock. Uses PowerShell with `-ExecutionPolicy Bypass` for runs (D-043).
- Mock: `--script FILE` (step n answers a request holding n assistant messages), `--port 0` prints the bound port.
- `experiments/exp-1/`: plan, system prompt, 4 W1 tasks (pinned to `3a9f1c4`), 2 W2 apps, needles; README there.
- Tests: `tests/agent_loop.rs` (core), `tests/dry_run.rs` (exp, Windows). Run `cargo build --workspace` first (K-019).

### Sprint 4 at a glance (where things live)

- `crates/catalysta-core/src/context/`: `store.rs` (append-only ledger in SQLite, migration 2, triggers
  reject UPDATE/DELETE, one-time Sprint 3 event import), `view.rs` (working context: user/system pinned,
  reasoning dropped after its turn by a recorded operation), `estimate.rs` (`cl100k_base` + 4/message +
  3/request), `budget.rs` (`InputBudget = (W − R) × (1 − M)`, `M` = the profile's "Context safety margin before
  compaction" slider, default 10%, D-032; reasoning allowances), `calibration.rs`
  (per-profile `factor × raw + overhead` fit, D-037; until the first usage report, estimates are raised by the profile's
  "Token estimate allowance before calibration" slider, default 25%, D-031), `pipeline.rs` (`run_turn`: queue → guard →
  provider → ledger; the only chat path).
- `crates/catalysta-core/src/credentials.rs`: `KeyringCredentialStore` (Windows Credential Manager),
  `Secret` (redacts itself), legacy plain-text references migrated at startup and on save.
- Tauri: `chat_send(profileId, conversationId, text)`, `chat_resume(conversationId)`,
  `conversations_list`, `conversation_create`, `context_usage`, `profiles_set_key`, `profiles_has_key`,
  `profiles_warnings`. The old `chat(messages)` command is gone.
- Mock: `--context-window`, `--token-skew`, `--code-skew`, `--prompt-overhead`, `--usage-factor`,
  `--no-usage`, `--start-delay-ms`, `--reject-stream-options`; usage is sent only when
  `stream_options.include_usage` is requested.
- Soak: `crates/catalysta-core/tests/context_soak.rs` (3 tiers × 9 endpoint behaviours × 300 turns,
  ~85 s in a debug build; scope in D-040). `SOAK_TURNS` and `SOAK_SEEDS` override the turn and seed
  counts.

## Rescope (2026-12-09): what changed in the docs

Docs only; **no code was changed**. Updated: `docs/MASTER-SPEC.md` (v3.0), `docs/DYNAMIC-SCRUM.md`,
`docs/DECISIONS.md` (D-019 to D-024), `docs/KNOWN_ISSUES.md` (rescope review; K-009 kept Open),
`readme.md`, and `plans/orchestration-and-context-management-plan.md` (deferred sections tagged).

- **New sequence (Sprint 4 onward):** ledger + preflight + keyring (S4) → tool loop + EXP-1 harness (S5) →
  truncation + compaction + Arm R pilot (S6) → folding + the experiment (S7) → **gate** → project memory + policy
  engine (S8) → IDE (S9–S10) + Git → agent edits/modes/recovery (S11) → verification (S12) → release (S13).
  Only project memory waits for the EXP-1 decision (D-026); Sprint 3 close-out comes before Sprint 4.
- **EXP-1 (spec §6.10):** a repo larger than the model window, a multi-file task, arms A (baseline +
  last-resort compaction), B (truncation only), C (full folding). Thresholds are pre-registered and
  need PO confirmation. Results go in `docs/experiments/exp-1-results.md` (does not exist yet). No GO
  is claimed without it.
- **Backlog:** PB-026–028 and PB-037–041 Deferred; PB-021/022/023/025/035 re-scoped; PB-042–PB-051 added.
  Remaining MVP work is about 254 provisional points after the plan review (251 after the rescope; 296 before); this is bookkeeping from the docs'
  own estimates, not new discovery.
- **K-009 (keyring) stays Open** and must be resolved (PB-042) before any real API key is used.
- **Open questions awaiting the PO:** see `docs/MASTER-SPEC.md` §9.2 items 6–20 and DYNAMIC-SCRUM Q-004–Q-015.

**Plan review (2026-12-09, same day, D-025, spec v3.1):** spec bugs fixed (`AC-CX-1` measured against
true tokens; one guard invariant; level-3 trigger; streamed usage; Scenario B aligned with `AC-ED-2`);
pre-gate work re-sequenced (harness S5, Arm R pilot PB-054 in S6, compaction S6, folding S7; PB-024 →
PB-053 and PB-022 → PB-052 split off after the gate; 254 points); new known issues K-015 (frontend owns
chat history; user messages not persisted), K-016 (no streamed usage), K-017 (mock SSE fidelity, AC-PR-2
unrecorded); K-011 corrected, K-012 resolved. **EXP-1 hardware (from the PO):** Tiel Coder 35B-A3B via
Polystrata, 64k normally, 128k available, about 60 tok/s generation and 1,200 tok/s prefill. The
research-scout branch (`docs/research-scout-001`) was deleted at the PO's request; this branch is the
only plan set.

## Sprint 3 Progress (2026-12-01 session; historical)

Plan: [`plans/sprint-3.md`](plans/sprint-3.md). All S3 tasks complete; full workspace green.

- [x] S3-02 Confirm reqwest `stream` works under pinned rust-version 1.80; decide async.
- [x] S3-03 SSE streaming parser + unit tests (`crates/catalysta-core/src/streaming/mod.rs`).
- [x] S3-04 Fix K-012: chat-completion entry point + error-surfacing on `Provider` trait;
       non-2xx errors surface (K-012 closed).
- [x] S3-05 OpenAI-compatible streaming chat client: error mapping, retries, cancellation,
       usage, reasoning separation (`crates/catalysta-core/src/provider/openai.rs`).
- [x] S3-06 Retry/cancellation tests; extend mock endpoint with SSE streaming.
- [x] S3-07 Provider streaming contract tests against mock (AC-PR-1).
- [x] S3-08 Serialized request queue (priority policy, serialization, cancellation handle).
- [x] S3-09 Tauri streaming/cancellation/resume command + event boundary
      (`apps/desktop/src-tauri/src/chat.rs`).
- [x] S3-10 Basic chat UI (streaming output, context meter, cancellation, resume)
      (`apps/desktop/frontend/src/components/Chat.tsx`).
- [x] S3-11 Docs update (`docs/DECISIONS.md`, `KNOWN_ISSUES.md`, `DYNAMIC-SCRUM.md`, this file).

**Verified (2026-12-01):** `cargo fmt --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
clean (pre-existing `tokio-util` unused-dependency warning only); `cargo test --workspace` = **82 tests pass**
(63 catalysta-core unit + 11 provider-contract integration + 8 catalysta-mock unit); frontend
`typecheck`/`lint`/`format:check`/`test`/`build` all green (12 frontend tests: 2 App + 4 Chat + 6 ProviderSettings).
Previously reported "70 tests"; the count grew as S3-06/07 added retry/cancellation and provider-contract tests.

**Left in a clean state (as of 2026-12-01):** no stubs, no skipped tests, no disabled features from that session. These results were recorded then and were **not re-run during the 2026-12-09 rescope**; the working tree now also holds uncommitted code changes (see Git Status) that they do not cover.

## Recent Decisions

- **Sprint 6 (D-045–D-054, 2026-12-12/13).** Sprint 6 authorized and its plan approved (D-045, D-046); EXP-1 runs
  on Qwen4 35B-A3B at reasoning `high` (D-047); subjects revised: t4 dropped, t5 and t6 added, ledgerly 36
  requirements (D-048); scored runs fit 10-hour nights: 2 repeats, Arm R reused from the pilot, whole blocks per
  night (D-049, weakens a threshold, logged); the `CX-9` cap added as PB-060 (D-050); the frontend design
  foundation added as PB-061 (D-051) with Tidewater chosen (D-053); a refactor sprint inserted after the EXP-1 gate
  as Sprint 8 (D-052); loading messages added as PB-066 (D-054).
- **System prompts and completion (D-055, 2026-12-14; docs only).** Nine prompts (Plan, Code, Debug in Small,
  Medium, Large), the size set per provider profile; `SP-4` becomes size targets with warnings; prompt overrides
  live only in the app's data directory; trusted instruction files are protected paths; `attempt_final` submits
  work for review (`TL-7`). EXP-1 keeps its frozen prompt and completion rule. PB-067–PB-070 added, unscheduled.
  Plan mode may also write Markdown files and project memory (D-056).

- **MVP rescoped to a context-first scope (D-019, 2026-12-09).** Orchestration/subagents, the full knowledge
  base, and mobile supervision deferred; project memory, an embedded editor, and Git tools added. Related:
  D-020 (embed CodeMirror 6, recommended), D-021 (project memory schema), D-022 (EXP-1 gate), D-023 (Git
  user-driven, read-only for the model), D-024 (scrum views over memory, v2). D-020–D-024 are `Proposed`.
  Acceptance change logged: `AC-ED-2` live visibility and per-hunk revert moved from blocking to SHOULD.

- **Non-2xx errors are surfaced, not swallowed (K-012).** `ProviderError` (Authentication/
  Server) now surfaces instead of being read as `Connected`. See `docs/DECISIONS.md`.
- **reqwest has `default-features = false`** (pinned). `error_on_non_2xx()` is unavailable;
  non-2xx is handled via an explicit `status.is_success()` check in `chat_stream()`.
- **`RequestBuilder` is not `Clone`** — a fresh request is built each retry attempt.
- **`futures_util::stream::StreamExt`** added as a direct dep (not `reqwest::futures`, which
  doesn't exist) to scope `.next()` on the `bytes_stream()`. Added to `crates/catalysta-core/Cargo.toml`.
- **`RequestQueue` is the single serialized chat pipeline (ARCH-7).** `chat.rs` `chat` reserves a
  slot in the queue, runs the streaming loop in a `spawn_blocking` task, and persists the completed
  assistant turn as an `Event` on success so `chat_resume` can reconstruct the conversation.
- **Chat UI load effect must be frozen (`useEffect(..., [])`).** The initial Chat.tsx had
  `useEffect(..., [status])`, which re-ran `load()` (resetting messages to persisted events) on every
  status change and wiped the live conversation mid-stream. Added a `statusRef` mirror so the frozen
  listener callbacks read the live status; the effect deps are now `[]`.

## Dead Ends (don't retry)

- `reqwest::stream::StreamExt` → `E0432`: no `stream` module in reqwest build.
- `reqwest::futures::stream::StreamExt` → `E0433`: no `futures` module in reqwest.
- `tokio_util::stream::StreamExt` → wrong crate (not a dep of catalysta-core).
- `error_on_non_2xx()` → method not found (reqwest `default-features = false`).
- `RequestBuilder::clone()` → `E0599` not cloneable; rebuild the request instead.

## Pitfalls & Workarounds

**Experiment scripts on this machine (Sprint 6):** the execution policy refuses unsigned scripts, so start them with
`powershell -NoProfile -ExecutionPolicy Bypass -File <script>`; never change the machine's policy. In Windows
PowerShell 5.1 never redirect a long-running native command's stderr with `2> file` under
`$ErrorActionPreference = 'Stop'`: PowerShell stops reading it, the pipe fills, and the program blocks for good
(K-035, a lost night). Use `Start-Process -RedirectStandardError <file> -RedirectStandardOutput <file>`.

**Many requests in a row (Sprint 6):** a new HTTP client per request plus a server that closes each connection
exhausted Windows' ~16k dynamic ports (K-034). Reuse one client; the mock sends `Content-Length` to keep connections.

**Do not run heavy builds or tests while EXP-1 runs are going:** they share the CPU with the model server and skew
timings (S6-Q11); load-sensitive tests were made event-driven (K-031).

**Toolchain is pinned to `1.100.1` (msvc host)** in `rust-toolchain.toml`; rustup installs it on first
use, and plain `cargo` from Git Bash worked on 2026-12-09. Bump the pin deliberately, then re-run
`cargo fmt` and clippy.

**Rust gnu toolchain breaks `cargo test` on Windows (permanent):** the `stable-...-gnu`
toolchain's `dlltool.exe` fails with `CreateProcess` and its bundled `gcc.exe` can't compile C,
so `windows-sys`/`getrandom`/`parking_lot_core` build scripts fail.
- **What works:** run tests via the **msvc** cargo directly:
  `C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin\cargo.exe <cmd>`.
  Format/lint are toolchain-agnostic. `cargo build` also works via msvc.

**cmd.exe gotchas:** workspace path has spaces (quote all paths); `cmd.exe` lacks reliable
`&&`/`;` chaining — run cargo verification commands individually. Prepend the msvc toolchain
bin to PATH for every cargo invocation, e.g.:
`set "PATH=C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin;%PATH%"`.

**Tauri dev launch (permanent):** `@tauri-apps/cli` entry is `tauri.js`, not `bin.js`; run
from `apps/desktop/src-tauri/`. Vite resolves `beforeDevCommand` relative to `apps/desktop/`.

**Serde/IPC field-name mismatch (Sprint 2, still live):** settings structs in
`crates/catalysta-core/src/settings/models.rs` each carry `#[serde(rename_all = "camelCase")]`
so fields match the frontend. Without it, IPC throws `missing field <snake_case>`.

## Landmines

- **Tauri command names are LITERAL snake_case** — frontend must call `settings_get_app`,
  `profiles_save`, etc. (not kebab-case, not auto-converted).
- **The frontend has NO default stylesheet** — `ProviderSettings.css` is the only one.
- **`tokio-util` unused-dependency warning** — pre-existing, unrelated to Sprint 3. Leave it
  unless a later task makes it relevant (don't remove just to get a clean build).
- **Chat event payloads are snake_case, NOT camelCase.** Tauri camelCases command *arguments and
  returns*, but event *payloads* are sent verbatim. `chat-event`/`chat-complete` therefore carry the
  core's snake_case `NormalizedResponse`/`Usage` (`prompt_tokens`, `completion_tokens`,
  `total_tokens`), so `ChatUsage` in `settings.ts` must declare snake_case fields. Using camelCase
  (`promptTokens`) made `payload.usage` undefined at runtime and broke the context meter.
- **Tauri capabilities must list `"windows": ["main"]`.** Without it core plugin commands such as
  `event.listen` are denied ("not allowed on window main") while app commands still work, so the
  backend streams and persists but the UI gets no events until you switch tabs and resume. Debug with
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"` and drive the page over CDP.
- **Cancel: leave `activeEntryIdRef` set** until the core's `chat-cancelled` event arrives; the handler
  ignores events for other ids, so clearing it early leaves the UI stuck "streaming".
- **Reasoning is display-only.** `NormalizedResponse.reasoning` is persisted on the assistant event but
  `startChat` sends only `role` and `content`. Ledger and context exclusion (`CX-5`) are PB-011.
- **Reasoning format:** the PO believes the reference model sends `reasoning_content` (OpenAI-compatible
  field). Not yet confirmed from raw output; inline `<think>` and `reasoning` are parsed as fallbacks.
- **Launching on Windows:** `tauri dev` can fail with "Access is denied" on the incremental cache; run it
  with `CARGO_INCREMENTAL=0`.
- **Resume restores `user` and `assistant` events.** `chat` persists the new user turn before queueing
  and the completed assistant turn after streaming; `reconstructMessages` reads both kinds.
- **A locked `target/debug/incremental/` dir can fail `cargo test`** with "Access is denied (os error 5)"
  on Windows; retrying after the lock clears worked. `CARGO_INCREMENTAL=0` avoids it.
- **Chat has two timeouts** (D-033, D-038): the "Response start timeout" (default 5 min) bounds the
  wait for a reply's headers and first chunk, and the request timeout each later gap. The request
  timeout is a total timeout only for the model list. A total timeout on a streamed reply silently
  lost every reply that took longer to generate (K-022).
- **A queued turn loads its profile when it reaches the front of the queue** (D-038), through
  `pipeline::wait_for_slot` then `run_turn_in_slot`; `run_turn` does both for tests.
- **The reasoning level is edited on the chat page**, not in provider settings, but is still stored on
  the provider profile (D-033). It is sent as `reasoning_effort` (D-034). Thinking itself is the
  lightbulb switch beside it (D-035): off sends `chat_template_kwargs: {"enable_thinking": false}` and
  reserves nothing. Rejected fields are retried without and remembered (migrations 3 and 4). The
  console (`run_app.bat` window) logs each request's options at info: look for "chat request".
- **Thinking controls follow the profile's capabilities** (D-036): "can think" is unknown until a reply
  carries reasoning text (or the user sets it); "has reasoning levels" is user-set. `pipeline::thinking_plan`
  turns the switch, level, and capabilities into the reserve and request fields; the Tauri layer emits
  `profile-updated` when detection changes a profile.
- **Run `cargo build --workspace` before `cargo test`.** The provider-contract tests launch
  `target/debug/catalysta-mock.exe`, and `cargo test` alone does not rebuild that binary (it is
  another package's bin). Without the build, tests run against a stale mock (K-019). CI builds first.
- **`chat_resume`'s `Event[]` IS camelCase.** Unlike event payloads, `chat_resume` is a command
  *return*, so its `Event` fields are camelCased (`createdAt`, etc.). The frontend `reconstructMessages`
  reads `payload.role`/`payload.content` from the generic `Event.payload` (raw JSON), which is unaffected.
- **Chat.tsx load effect must be frozen with `useEffect(..., [])`.** The initial version used
  `[status]` deps, re-running `load()` on every status change (resetting messages to persisted events)
  and wiping the live conversation. The listener callbacks read `statusRef.current` (a ref mirror)
  instead of a stale closure.

## Environment & Setup Notes

- Path with spaces: `E:\Software Projects\Catalysta` — quote all paths.
- Rust installs to `~/.rustup/...`, not `~/.cargo/bin`, by default.
- DB at `%APPDATA%/catalysta/events.sqlite`, migrated to version 1.

## Resume Here

**Sprint 7 is built up to the scored runs** (S7-01 to S7-09, S7-12 done; task statuses in
[`plans/sprint-7.md`](plans/sprint-7.md)). Nothing is pushed. The freeze is amended for Arm C (D-067, confirmed; D-068 relaxes `AC-EX-4`'s user-requirement part to 54 of 56);
the scored runner is frozen in `Catalysta-pilot\bin-scored-2` (`3dad0d9`) and Arm R's 12 reused records are placed
in `Catalysta-pilot\out-scored`. Next: the PO starts one scored night per evening with
`experiments/exp-1/run-scored-night.ps1` (resumes each night, about 4-5 nights). After the last night:
`catalysta-exp probe --plan experiments/exp-1/plan.json --out <out-scored>`, then `catalysta-exp analyze --out
<out-scored>`, then `docs/experiments/exp-1-results.md` from `analysis.md`, the gate decision for the PO to confirm,
and the Sprint Review.

**Open for the PO:** running the scored nights (keep the machine idle while they run); whether the spec should bound total pinned user
content (K-033); K-039 (AC-CX-2 and AC-CX-8 at 8k) after the gate.

**EXP-1 endpoint (from the PO):** `http://127.0.0.1:8080` (PolyStrata), model `qwen4-35b-a3b-ud-q3_k_xl` at reasoning
`high` (D-047; was Tiel Coder), 131,072-token context, one slot, no API key (set in `experiments/exp-1/plan.json`).

*Sprint 4 (merged 2026-12-11, PR 5):* gates on
that date: fmt and clippy clean; 127 core unit + 21 provider-contract + 1 soak + 12 mock Rust tests;
frontend typecheck/lint/format/build green with 23 tests. After the review fixes (2026-12-11): 150 core
unit + 29 provider-contract + 1 soak + 13 mock Rust tests and 41 frontend tests, all green. Not yet done: launching the desktop app
against a real Sprint 3 database (the import is tested on temporary databases only) and a live-server
check of usage reporting and the guard.

*Historical (Sprint 3 close-out, done):* S3-16 reported done by the PO 2026-12-10; PR 4 merged.

Done 2026-12-09: SSE parser fix committed (comments and `event:`/`id:`/`retry:` ignored, stream
diagnostics at `debug!`); `cargo fmt` applied and `rust-toolchain.toml` pinned to `1.100.1` (K-018);
mock now emits comment/field lines and a contract test streams them (K-017); user messages persisted
as `user` events and resume restores both roles in order via `conversation::history` (K-015 minimal
fix). **Also 2026-12-10 (user-testing fixes, all in PR 4):** app shell layout (composer pinned, only the
message list scrolls); typed-out replies; `main-capability` scoped to the `main` window, which fixed
streamed events never reaching the UI; streaming no longer blocks 200 ms per chunk; chat bubbles with
plain assistant replies; safe markdown (minimal PB-053); a collapsed grey "Thought" block fed by
`reasoning_content`/`reasoning`/`<think>`; a "User cancelled." note. Gates now: fmt and clippy clean,
80 core + 13 contract + 9 mock Rust tests, frontend 18 tests, typecheck/lint/format/build green.
**Sprint 4 comes after the close-out** and still needs explicit authorization.

**PO decisions recorded 2026-12-09 (D-026):** only project memory waits for EXP-1; EXP-1 analysis is
paired, Arm D is required, the baseline is the better of A and D, and the decision-rule gaps are closed;
path confinement moves into PB-015; `docs/DECISIONS.md` is the single log (spec D1–D22 → PD-01–PD-22).
**Then (D-027):** EXP-1 rewritten around the two product claims, small window ≈ large window on an
existing large project (W1) and a whole app built in one chat from one prompt (W2, the PO's idea), on one
model (Tiel Coder 35B-A3B) with Arm R at 128k as the reference; DCG = destructive command guard (`PM-9`);
Git CLI with no mutating model tools; memory in SQLite only; three modes; D-020–D-024 accepted. **No PO
decisions are open.** Backlog total 259 points (PB-055 added).

**Do NOT:** start Sprint 8 work without authorization, or start a scored EXP-1 run without the PO's go-ahead; push before the PO approves; expose the agent loop or auto-approve in the app; expose the tool
loop through Tauri or the chat page before PB-016; let experiment auto-approve exist outside `catalysta-exp`; implement orchestration, subagents, the knowledge
base, or scrum views (all deferred); build a chat path that bypasses `context::pipeline::run_turn` (the
queue and the preflight guard); store an API key anywhere but the credential store; commit to `main`.

**Re-launch the app to inspect:** from `apps/desktop/src-tauri/`, run
`node ..\..\frontend\node_modules\@tauri-apps\cli\tauri.js dev` (cargo on PATH); open the chat UI.

## Git Status

Branch `sprint/sprint-6` (from `main` at `5ceaa6e`) holds all Sprint 6 work, local only, one squash commit per task;
task branches are deleted after merging. `HANDOFF.md` and `.claude/` are untracked.
