# Local AI Coding Editor with Proactive Context Management — Main Specification

| | |
|---|---|
| **Document purpose** | Primary source of truth for product scope, architecture, requirements, acceptance criteria, and roadmap |
| **Version** | 2.0 (MVP re-scope) |
| **Date** | 2026-11-28 |
| **Status** | Planning / pre-MVP |
| **Working title** | Catalysta |
| **Primary language** | Rust (core), TypeScript (frontend) |
| **Target platform** | Windows-first; cross-platform is an architectural constraint, not an MVP deliverable |
| **Philosophy** | Local-first, modular, model-agnostic, context-efficient |

---

## 0. How to Use This Document

- This document is authoritative. If an implementation decision conflicts with it, do **not** silently diverge: evaluate alternatives, record the tradeoff in the Decisions Log (§9), and update this document.
- Requirement keywords: **MUST** (required for MVP), **SHOULD** (expected; may be deferred with a logged reason), **MAY** (optional).
- Requirements have IDs (e.g., `CX-4`) so plans, tests, and commits can reference them.
- Anything marked **[POST-MVP]** is explicitly out of scope. Do not implement it, but do not make architectural choices that block it.

---

## 1. Objective

### 1.1 MVP objective

Build a single desktop application in which a developer can **write code by hand, with a local LLM, or both**, while the application **actively manages the model's context window throughout the session**: not by panicking when the window fills, but by continuously folding finished work into summaries and discarding information that is no longer needed.

The MVP consists of:

1. A real code editor, file explorer, and terminal.
2. A chat window connected to any **OpenAI-compatible** endpoint (local or remote). Anthropic-compatible endpoints are post-MVP (§8), but the provider layer is designed so they can be added without touching core logic.
3. A tool-calling loop so the model can read, search, edit, and run commands in the project.
4. A **proactive context management system** (folding, truncation, last-resort compaction) that guarantees the model's context limit is never exceeded.
5. An **orchestrator mode**: an orchestrator conversation delegates work to subagents (plan / code / debug) running on the same model with fresh contexts, and stuck subagents escalate back to the orchestrator instead of failing.
6. A side-by-side UI for orchestrator, subagent, and editor, with live visualization of agent edits.
7. Preliminary system prompts for orchestrator, plan, code, and debug modes.
8. An orchestration architecture (see §7.1): a persistent **Manager Mode** orchestrator whose state is reconstructable from durable data; **isolated worker subagents** that run scoped, same-model tasks; configurable **worker profiles** (Researcher, Architect, Coder, Reviewer); **persistent tasks, subtasks, and todos** with acceptance criteria and basic dependency-aware planning; **sequential execution** with a scheduler architecture built to support later parallelism; **worker-level context budgeting, compaction, and checkpointing**; a **Manager-level context assembly, compaction, and reconstruction** layer; **basic branch identification and structured summaries**; **persistent project knowledge** and **task checkpoints**; **Manager-reviewed subtask completion**; **explicit user approval before task completion and rollover**; **task revision tracking** and recovery after interruptions; and **basic visibility** into tasks, workers, execution queues, and context usage.

The orchestration architecture is decomposed in detail in the proposed architecture reference (§7.1). The MVP scope of that architecture is confirmed below; parallel/automatic execution, advanced scheduling, automatic worker replacement, autonomous branch folding, advanced semantic retrieval, hierarchical memory consolidation, knowledge graphs, and a full interactive Context Inspector are explicitly deferred to post-MVP (§1.4).

### 1.2 The problem being solved

Existing coding tools treat context as a bucket that fills until it overflows, then lose information in an uncontrolled way. Long exploration sessions bloat context with file dumps, dead ends, and repeated tool output.

This application treats context as a **budgeted resource that is curated continuously**. The central idea is the **rabbit hole model**: when the model (or a subagent) finishes a line of investigation, that line is *closed* and *folded* into a short structured summary. Information that is no longer needed is truncated, and everything removed stays recoverable. Full compaction of the entire context is the last resort.

### 1.3 Definition of context failure

> **If a request to a model would exceed, or does exceed, that model's context window, that is a defect.**

Specifically, each of the following is a failure:

- The application sends a request whose estimated input plus reserved output exceeds the model's window.
- The server returns a context-overflow error to any request.
- The server silently truncates or "context-shifts" the prompt without the application having planned for it.
- A pinned item (§4.5, `CX-9`) is dropped.
- Information is removed with no way to restore it.

### 1.4 Non-goals for the MVP

- The app does **not** host its own agent or model. It is a client/harness that connects to external endpoints.
- No separate models, providers, or machines for subagents. Subagents always use the same provider profile and model as their parent. The UI exposes only "Same as parent" for the subagent provider in the MVP; choosing a different provider per subagent is a post-MVP feature (§8), and the data model reserves a `provider_ref` field for it (`OR-1a`).
- No Anthropic-compatible (Messages API) provider. The MVP supports OpenAI-compatible endpoints only.
- No mobile/PWA interface, no remote access, no network-exposed server.
- No persistent project knowledge base, no semantic/vector retrieval, no knowledge subagent.
- No MCP, LSP, debugger integration, or extension system.
- No automatic Git staging or committing.

The following orchestration/context-management capabilities are explicitly **deferred to post-MVP** (see §7.1 for the full target architecture): parallel and automatic execution modes; configurable concurrent-worker limits; advanced resource-aware and conflict-aware scheduling; automatic worker replacement and sophisticated recovery; advanced branch inference and autonomous branch folding; advanced semantic retrieval and hierarchical memory consolidation; knowledge graphs and sophisticated contradiction detection; a full interactive Context Inspector (branch visualization, restoration controls, detailed analytics); worker-to-worker collaboration and shared knowledge spaces; distributed or cloud-based execution; advanced orchestration analytics and execution replay; and visual workflow editors / other nonessential interface complexity.

### 1.5 Design principles

1. **Context is a budget.** Every item in context must justify its tokens.
2. **Fold early, keep everything recoverable.** Removing from the *working context* never removes from the *ledger*.
3. **Harness, not runtime.** The app executes tool calls and manages state; all reasoning happens at the external endpoint.
4. **Model-agnostic.** Differences in window size, tool-calling quality, tokenization, and API format are normalized.
5. **Permissions live in code, not in prompts.** The model can never grant itself authority.
6. **UI-agnostic core.** The Rust core exposes commands and an event stream so a PWA can attach later without a rewrite.
7. **Hand-coding is first class.** The app MUST be fully usable as an editor with no model configured.
8. **Measurable.** Every core promise has an automated test.

---

## 2. Scope

### 2.1 In scope (MVP)

| Area | Summary |
|---|---|
| Editor & workspace | Code editor, file tree, tabs, terminal, search, diff view, file watching, checkpoints/revert |
| Chat | Streaming chat, tool-call display, file/selection references, stop/cancel |
| Model connectivity | OpenAI-compatible endpoints; capability probing; token accounting |
| Tool system | Built-in tools only; per-mode allowlists; permissions and approvals |
| Permission modes | DCG, Ask me, Auto-approve (reviewer subagent), Full-send |
| Settings | Settings framework with Providers, Agents, Context, Permissions, Editor, Workspace, and Diagnostics pages |
| Context management | Ledger, branches, folding, truncation, last-resort compaction, inspector UI, recall |
| Orchestrator mode | Delegation, subagent runs, completion tool, loop detection, escalation |
| Orchestration architecture | Persistent Manager Mode orchestrator; isolated worker subagents with fresh scoped contexts; worker profiles (Researcher, Architect, Coder, Reviewer); persistent tasks/subtasks/todos with acceptance criteria and basic dependency planning; sequential execution with a scheduler built for later parallelism; worker-level context budgeting/compaction/checkpointing; Manager-level context assembly/compaction/reconstruction; basic branch identification and structured summaries; persistent project knowledge and task checkpoints; Manager-reviewed subtask completion; explicit user approval before completion and rollover; task revisions and interruption recovery; basic task/worker/queue/context-usage visibility (see §7.1) |
| Prompts | Preliminary system prompts for orchestrator, plan, code, debug |
| Persistence | SQLite ledger, event log, settings, crash recovery |
| Security baseline | Prompt-injection defenses, path scoping, tool approvals, workspace trust |
| Testing | Mock endpoint, soak/retention harness, fault injection |

### 2.2 Out of scope (future phases; see §8)

PWA companion and remote access (Phase 7, immediately after MVP), Anthropic-compatible provider, persistent knowledge base, semantic/hybrid retrieval, knowledge subagent, MCP, LSP, per-subagent providers/models, concurrent subagents, multi-machine execution, and everything else listed in §8.

---

## 3. Architecture

### 3.1 Overview

```
┌───────────────────────────────────────────────────────────┐
│                  Desktop UI (Tauri webview)               │
│  File tree │ Editor │ Chat / Orchestrator │ Subagent │ Term│
└──────────────────────────┬────────────────────────────────┘
                           │  Commands in / Events out
                           │  (adapter today: Tauri IPC;
                           │   adapter later: Axum + WebSocket)
┌──────────────────────────▼────────────────────────────────┐
│                      Rust Core (UI-agnostic)              │
│                                                           │
│  Session Manager        Context Manager                   │
│  Orchestration (runs,   (ledger, branches, folding,       │
│   loop detector,         truncation, compaction,          │
│   escalation)            budgeter, preflight guard)       │
│  Tool Registry          Permission Manager                │
│  Model Providers        Workspace Services                │
│  (OpenAI-compat)        (fs, watcher, search, PTY,        │
│  Event Bus               checkpoints, diffs)              │
└───────────────┬────────────────────────────┬──────────────┘
                │                            │
┌───────────────▼───────────┐   ┌────────────▼─────────────┐
│  External model endpoints │   │  Local persistence        │
│  LM Studio, llama.cpp,    │   │  SQLite (ledger, events,  │
│  Ollama, cloud, etc.      │   │  settings), blob store    │
└───────────────────────────┘   └───────────────────────────┘
```

### 3.2 Architectural requirements

- `ARCH-1` The core MUST NOT depend on the webview. All UI interaction goes through a defined **command/event API**.
- `ARCH-2` The Rust core owns all state (sessions, runs, context, approvals). The frontend is a **view**; it renders events and sends commands.
- `ARCH-3` Every state change relevant to a UI is emitted as an **ordered, sequence-numbered, persisted event** so a future client can resume from a sequence number.
- `ARCH-4` Components communicate through defined interfaces (traits/crates), not shared mutable internals.
- `ARCH-5` Agent/tool loops MUST run in the Rust core, not in the frontend.
- `ARCH-6` Closing a webview window is not required to stop the core in the future; the MVP may stop runs when the app exits, but MUST persist their state as *interrupted*.
- `ARCH-7` All model requests (main loop, subagents, summarizers) MUST pass through a single **request pipeline** that includes the preflight context guard (`CX-8`) and a request queue.

### 3.3 Harness, not agent runtime

The app contains a **tool-calling loop** (send context → receive response → execute tool calls under permissions → append results → repeat). It does **not** include a model, an inference engine, or a hosted agent. Orchestrator and subagents are *roles played by the same external model*, differentiated by system prompt, tool allowlist, and context.

### 3.4 Technology choices

Choices are preferred defaults. Each sits behind a replaceable interface.

| Concern | Choice | Notes |
|---|---|---|
| Core language | Rust | Tokio async runtime |
| Desktop shell | Tauri 2 | WebView2 on Windows |
| Frontend | TypeScript + React + Vite | State store: Zustand (or similar); docking/resizable panes library (e.g., `dockview` / `react-resizable-panels`) |
| Code editor | **CodeMirror 6** | See §3.5 |
| Terminal | xterm.js + `portable-pty` (ConPTY on Windows) | |
| Persistence | SQLite via `rusqlite` (WAL mode) + migrations | Hidden behind a persistence trait |
| HTTP client | `reqwest` (rustls) + SSE parsing | |
| Token estimation | `tiktoken-rs` approximation + online calibration | See `CX-8` |
| File walking / search | `ignore` + in-process text search | `.gitignore`-aware |
| File watching | `notify` | |
| Diffing | `similar` | |
| Structural outline (SHOULD) | `tree-sitter` | Symbol outlines for Rust, TS/JS, Python initially |
| Secret storage | OS credential store (`keyring`) | API keys never stored in plaintext config |
| Testing | `cargo test`, `proptest`, mock endpoint, Playwright for UI smoke tests | |

### 3.5 Code editor decision

**Decision: CodeMirror 6**, with `@codemirror/merge` for inline diffs.

Rationale: lightweight and modular; programmatic transactions let agent edits be applied as discrete, undoable, decorated changes; precise decoration API suits live "agent is editing here" highlighting; good basis for reusing components in the later PWA.

Fallback: Monaco, if a Phase 2 spike fails. The spike MUST confirm: a 20,000-line file opens in under 500 ms; streaming agent edits with highlighting cause no visible jank; Windows IME/clipboard behavior is acceptable.

The editor is a UI component. Agent file edits go through the core's **document service** (`ED-6`), not directly into the editor widget.

### 3.6 Suggested workspace layout

Introduce crates only when they improve modularity or independent testing.

```
repo/
├── apps/desktop/
│   ├── src-tauri/          # Tauri adapter only; no business logic
│   └── frontend/
├── crates/
│   ├── core/               # command/event API, session manager, wiring
│   ├── context-manager/    # ledger, branches, folding, truncation, compaction, budgeter
│   ├── model-providers/    # provider trait, OpenAI-compat impl, capability probing
│   ├── orchestration/      # runs, subagents, loop detector, escalation
│   ├── tools/              # tool trait, built-in tools
│   ├── permissions/        # policy engine, approvals, path scoping
│   ├── workspace/          # fs, watcher, search, PTY, diffs, checkpoints
│   ├── persistence/        # SQLite, migrations, blob store
│   └── shared/             # types, errors, ids
├── prompts/                # versioned system prompts + mode manifests
├── docs/                   # PROJECT_CONTEXT, ARCHITECTURE, DECISIONS, KNOWN_ISSUES, ROADMAP
├── tests/
│   ├── integration/
│   ├── soak/               # synthetic long sessions, retention harness
│   └── fixtures/           # mock endpoint scripts, injection corpus
└── Cargo.toml
```

---

## 4. Functional Requirements

### 4.1 Workspace and editor

**Layout**

- `ED-1` The app MUST provide an IDE layout: file explorer (left), editor (center), chat (right), bottom panel (terminal, tool log, context inspector).
- `ED-2` In **orchestrator mode** the layout MUST offer a three-pane arrangement: **Orchestrator chat | Subagent chat | Editor**, with the editor following agent edits. In **direct mode** (single conversation) the layout is Chat | Editor. Panes MUST be resizable and layouts persisted.
- `ED-3` The app MUST be fully usable (open, edit, search, terminal) with **no model configured** ("manual mode"). AI panels show a configuration prompt instead of failing.

**Editing**

- `ED-4` Editor MUST support: syntax highlighting, tabs, undo/redo, find/replace in file, find in files, multi-cursor, bracket matching, line numbers, autosave option, dirty-state indication, and CRLF/LF preservation.
- `ED-5` Project opening, file tree (gitignore-aware, configurable excludes), create/rename/delete files (delete requires confirmation), and external-change detection via file watcher.

**Agent edit visualization**

- `ED-6` Agent file edits MUST be applied through a core **document service** that:
  - keeps a single source of truth for open files (editor buffer vs. disk),
  - applies each agent edit as one labeled, undoable transaction,
  - uses optimistic concurrency (content hash/version check) so an edit based on stale content is rejected and reported to the model, never applied blindly.
- `ED-7` Changes made by an agent MUST appear in the editor **live**, highlighted as added/removed hunks, with a **Follow agent** toggle that opens and scrolls to the file being edited.
- `ED-8` A **Changed files** panel MUST list files touched in the current task/run with diff stats. The user MUST be able to revert an individual hunk, a file, or all changes from a task.
- `ED-9` **Checkpoints:** before an agent's first modification of a file in a task, the original contents are stored in an app-managed checkpoint store (independent of Git) so "revert task" restores byte-identical content (including line endings).
- `ED-10` **Conflict policy:** if the user has unsaved edits in a file the agent attempts to modify, the agent edit MUST NOT overwrite them. The edit is held, the user is shown a merge/diff choice, and the model receives a structured "conflict" tool result.
- `ED-11` An optional **review-before-apply** setting MUST show proposed edits as a diff and wait for approval before applying (default: auto-apply within workspace with highlights and revert).

**Terminal**

- `ED-12` The bottom panel MUST provide an interactive terminal (ConPTY on Windows, PTY elsewhere). Default shell detection order on Windows: PowerShell 7 (`pwsh`), Windows PowerShell, `cmd`.
- `ED-13` Commands run by an agent (`run_command`) MUST execute in a visible terminal session or tool-log view, with output streaming, cancellation, timeouts, and exit codes captured.

### 4.2 Chat

- `CH-1` Streaming chat with incremental markdown rendering, code blocks with copy and *insert at cursor* actions, and collapsible tool-call/result display.
- `CH-2` Users can reference files, folders, and the current editor selection (`@`-mentions); references are added as context items subject to budgeting.
- `CH-3` Users MUST be able to stop generation and cancel in-flight tool execution at any time. Cancellation closes the model stream promptly (< 1 s).
- `CH-4` Conversation persistence per workspace: multiple conversations, resume after restart. (Cross-session handoff and knowledge are POST-MVP; the persisted ledger makes resume possible.)
- `CH-5` Each conversation has a **mode**: Orchestrator, Plan, Code, or Debug (§4.7). Users can switch modes; the switch is a recorded event.
- `CH-6` Each chat pane shows a live **context meter** (used / budget, pressure level) and opens the Context Inspector (`CX-12`).
- `CH-7` Chat MUST render model output safely (`PI-8`).
- `CH-8` (SHOULD) Regenerate last response; edit-and-resubmit the last user message.

### 4.3 Model connectivity

- `PR-1` The app MUST support **OpenAI-compatible** endpoints: `/v1/chat/completions` with SSE streaming and `tools`/`tool_calls`. Anthropic-compatible endpoints (Messages API, `tool_use` / `tool_result` blocks) are **post-MVP** (§8, D21). The MVP MUST NOT ship an Anthropic provider, but the provider interface (`PR-3`) MUST NOT assume OpenAI-specific message shapes outside the OpenAI provider implementation.
- `PR-2` A provider profile contains: name, API style, base URL, credential reference (keychain), model ID, context window, max output tokens, request timeout, and capability flags (tool calling, streaming, parallel tool calls, reasoning output, adjustable reasoning level, vision, prompt caching).
- `PR-3` **Normalization:** providers translate to/from one internal message/tool-call model. Core logic MUST NOT contain provider-specific branches outside the provider crate.
- `PR-4` **Capability probing:** on connect, the app SHOULD query the server (e.g., LM Studio's model listing and loaded context length where available) to prefill context window and model ID, and run a lightweight tool-call test. User configuration always overrides detection. Where the context length cannot be detected, the user MUST set it explicitly; the app MUST NOT guess a large default.
- `PR-5` **Tool-calling fallback:** for models without reliable native tool calling, a prompt-based tool-call format with a tolerant parser SHOULD be available, selectable per profile.
- `PR-6` **Malformed output handling:** invalid tool-call JSON, truncated output (`finish_reason=length`), and unknown tool names MUST be handled by validation and at most N bounded repair/retry attempts (default 2), with the error reported to the model. Invalid arguments MUST never be executed.
- `PR-7` **Reasoning content** (`reasoning_content`, `<think>` blocks) MUST be captured separately, displayed (collapsible), persisted in the ledger, and excluded from the working context by default after the turn completes (`CX-5`).
- `PR-8` Robustness: timeouts, exponential backoff on transient errors/429/5xx, clear error surfacing, stream cancellation, and handling of slow first-token times (e.g., local model load).
- `PR-9` Local servers may be single-slot. The request pipeline (`ARCH-7`) MUST serialize requests per endpoint (`max_concurrent_requests`, default 1). Priority: foreground turn > preflight-required summarization > background folding.
- `PR-10` Usage data (`prompt_tokens`, `completion_tokens`, cache stats) returned by the endpoint MUST be recorded and fed to token calibration (`CX-8`).
- `PR-11` **Silent truncation detection:** if reported `prompt_tokens` is materially lower than the estimated tokens sent (e.g., > 15% lower), the app MUST warn that the server may be truncating or context-shifting the prompt, and recommend server settings.
- `PR-12` **Reasoning levels.** For models that support them, the profile exposes a reasoning level (e.g., off/low/medium/high, mapped to the provider's parameter such as `reasoning_effort` or a model-specific control). The level is configurable per profile and per mode (manifest default, user override). Reasoning tokens consume output budget, so `R` (`CX-6`) MUST include a reasoning allowance that scales with the selected level, and measured reasoning-token usage per level is recorded to tune it. Models that do not support levels ignore the setting without error.

### 4.4 Tool system and permissions

**Tools (MVP: built-in only)**

- `TL-1` Tools implement a standard interface: name, description, JSON-schema parameters, permission class, executor returning a structured result (`ok`, `content`, `error_kind`, `truncated`, `handle`).
- `TL-2` Built-in tool set:

| Tool | Purpose | Permission class |
|---|---|---|
| `read_file` | Read file with optional line range; default cap on returned lines | read |
| `list_dir` | Directory listing (gitignore-aware) | read |
| `find_files` | Glob search | read |
| `search_text` | Regex/keyword search with context lines, capped results | read |
| `outline_file` (SHOULD) | Symbols/structure via tree-sitter to avoid full reads | read |
| `edit_file` | Exact search-and-replace edits with version check | write |
| `write_file` | Create/overwrite file | write |
| `delete_file` | Delete with confirmation | destructive |
| `run_command` | Execute shell command via PTY with timeout | execute |
| `git_status`, `git_diff` | Read-only Git inspection | read |
| `context_branch_open/close`, `context_release`, `context_recall` | Context control (§4.5) | context |
| `delegate_task`, `resolve_escalation`, `ask_user` | Orchestrator tools (§4.6) | orchestration |
| `complete_task` | Subagent completion (§4.6) | orchestration |

- `TL-3` **Per-mode tool allowlists.** Tool schemas consume context, so each mode exposes only the tools it needs. Allowlists are defined in the mode manifest (§4.7).
- `TL-4` Tool results are capped at ingestion (`CX-5a`). Capped output stores the full result in the blob store and returns a handle.
- `TL-5` Tools MUST be cancelable and time-limited. Every execution is recorded (`pending → running → completed | failed | interrupted`).
- `TL-6` The tool registry MUST allow later registration of external tools (MCP, POST-MVP) without changing the loop.

**Permissions and approvals**

- `PM-1` A policy engine decides **allow / ask / deny** for each tool call from: tool permission class, target paths, command content, workspace trust state, and user settings. Decisions are made **in code only**; no model-authored text can influence them.
- `PM-2` Default policy:
  - read within workspace: allow
  - write within workspace: allow (edits are checkpointed and revertible)
  - delete: ask
  - `run_command`: ask, except user-configured exact-match allow patterns (`PM-5`)
  - anything outside the workspace root, or in protected paths (`PI-6`): ask (writes) or deny (configurable)
- `PM-3` The approval UI MUST show the **actual structured call** (full command string, absolute target paths, diff for edits) generated from the parsed tool call. Model-provided rationale may be shown but MUST be visually separated and labeled as model-authored.
- `PM-4` An approval applies to **one specific call**. "Allow similar" rules are explicit, user-created, and scoped (tool + exact pattern + workspace).
- `PM-5` Auto-approve patterns for commands MUST use strict parsing: commands containing shell metacharacters (`; | & > < $( )` backticks, redirections, command substitution) are never auto-approved by a pattern.
- `PM-6` Subagents inherit the same policy engine. A subagent gains no authority from orchestrator text. Approval requests are routed to the user and displayed in the requesting pane.
- `PM-7` Autonomy limits (configurable): max turns, max tokens, and wall-clock time per run; reaching a limit pauses/escalates rather than silently stopping.
- `PM-8` Git: agents may inspect status/diff/log. Agents MUST NOT stage, commit, push, reset, or otherwise change Git state without explicit user approval per command (default: `deny` for history-changing commands).

### 4.5 Context management (core feature)

This is the product's differentiator and has the highest implementation and test priority. The subsystem MUST be independently testable (no UI, no real model required).

#### 4.5.1 Model

- `CX-1` **Ledger and views.** The **ledger** is an append-only, immutable record of every item (user message, assistant message, reasoning, tool call, tool result, summary, system event) with: ID, run ID, role/kind, token estimate, provenance (`trusted` | `untrusted`), references (file path, tool call ID), branch ID, timestamps. The **working context** is a *view* computed from the ledger by applying **context operations**. Operations never mutate or delete ledger content.
- `CX-2` **Item states in the view:** `live`, `truncated` (stub + handle), `folded` (replaced by summary item), `dropped` (excluded, optional stub), `pinned` (protected from removal). Every state change is a persisted, auditable **context operation** with provenance (which items, why, who/what decided).
- `CX-3` **Branches (the rabbit-hole model).** A **branch** is a span of items serving a sub-goal: an investigation, a debugging detour, a failed approach, a subagent run, an escalation. Lifecycle: `open → closed(outcome) → folded`. Outcomes: `resolved`, `abandoned`, `failed`, `superseded`. Branches may nest (max depth 3).

Branches are opened/closed by three sources, in order of reliability:

1. **Lifecycle-driven (deterministic):** a subagent run is a branch that closes on `complete_task`; an escalation is a branch that closes when resolved.
2. **Harness segmentation (default for ordinary turns):** heuristics detect closure, e.g., an exploration burst (reads/searches) that is followed by a decision or an edit; a failing-test → fix → passing-test cycle; a repeated-error sequence ending in success; a topic abandonment. Heuristics are tunable, unit-tested, and replaceable.
3. **Model-declared (enhancement):** the model may call `context_branch_open(label)` and `context_branch_close(outcome, summary)`, writing the summary itself because it holds the context. Exposure of these tools is a per-model profile setting (small models may be better without them). Harness validation (`CX-4`) always applies.

#### 4.5.2 Folding

- `CX-4` **Fold.** When a branch closes, it is replaced in the working context by a **summary item** if folding is worthwhile (estimated savings ≥ `min_fold_savings`, default ~800 tokens; and summary ≤ `max_summary_ratio` of original). Summary structure (fields, not prose prompt):
  - goal, outcome, key findings, decisions made (and why), files read/modified (paths), commands run and results, errors encountered and resolution, open issues, and **facts labeled** `confirmed` vs `assumed`.
  - Summary items record source item IDs and are flagged `derived_from_untrusted` if any source was untrusted (`PI-7`).
- `CX-4a` **Fold eagerness setting** (default **eager**): *eager* folds every worthwhile closed branch immediately, regardless of utilization; *balanced* folds when utilization exceeds a floor (default 30%); *lazy* folds only under pressure. Pressure (`CX-6`) escalates what is allowed but does not gate eager folding.
- `CX-4b` **Summary production.** Preference order: (1) model-supplied summary at branch close; (2) harness-requested summary from the same model in a **fresh, minimal request** containing only the branch content plus the summarizer prompt; (3) deterministic fallback digest (tool calls, statuses, touched files, final outcome). Branches larger than the window are summarized hierarchically (chunked map-reduce).
- `CX-4c` **Summary validation** (mechanical, 100% enforced): required fields present; all files modified in the branch are listed (cross-checked against ledger tool results); unresolved errors recorded; size within cap. Failed validation triggers one retry, then the deterministic fallback.
- `CX-4d` Folding MUST be reversible: `context_recall(handle)` restores bounded portions of the original branch into context as new items, subject to the same budget.

#### 4.5.3 Truncation

- `CX-5` **Selective truncation (Tier 1, no model call).** Rules, applied continuously after each turn:
  - **(a) Ingestion caps:** tool results are capped (default `min(8k tokens, 10% of input budget)`) using head+tail with an elision marker; the full output is stored with a handle.
  - **(b) Superseded content:** a file read that is later edited or re-read is truncated to a stub.
  - **(c) Duplicates:** repeated identical tool outputs are collapsed.
  - **(d) Stale large items:** large, unreferenced items older than `stale_turns` are reduced to a stub.
  - **(e) Reasoning:** reasoning content is dropped from the view after the turn completes (kept in ledger).
  - **(f) Retry noise:** failed tool attempts are collapsed once a later attempt succeeds.
  - **(g) Command output:** reduced to exit code, error lines, and a tail.
- `CX-5a` **Explicit release.** The model may call `context_release(handles, reason)` to mark items as no longer needed. The harness also tracks last-referenced turn. Pinned items and the recency window (last K turns of the active branch) are never truncated.
- `CX-5b` **Stub format** includes kind, original token count, and handle (e.g., `[elided: file read, src/lib.rs, 4,812 tokens, handle=ctx_8f2a; use context_recall]`).
- `CX-5c` **Anti-thrash:** recalled items get a hold period; fold/truncate decisions use hysteresis so items do not oscillate between states.

#### 4.5.4 Budgeting and pressure

- `CX-6` **Budget and pressure levels.** Definitions: `W` window, `R` reserved output tokens (including the reasoning allowance, `PR-12`), `M` safety margin (default 10%), `InputBudget = (W − R) × (1 − M)`. Utilization `U = view_tokens / InputBudget`. Defaults, configurable per model profile:

| Level | Utilization | Allowed actions |
|---|---|---|
| 0 | `U < 50%` | Tier-1 truncation; eager folding of closed branches |
| 1 | `50–70%` | + aggressive stale truncation; fold completed sub-spans of open branches |
| 2 | `70–85%` | + shrink recency window; fold everything outside the active branch |
| 3 | `> 85%` or preflight fails | **Full compaction** (last resort) |

- `CX-7` **Full compaction (last resort).** Only when levels 0–2 cannot bring the view within budget. Produces a structured **state digest** from: pinned items, existing summaries, current task state, and the last N turns verbatim. Requirements: originals preserved; summary persisted and linked to the items it replaced; the **last known valid view** is retained for rollback; failure (invalid or still over budget) rolls back and surfaces an error rather than sending an over-limit request. Compactions are counted, surfaced in the UI as notable events, and tracked as a quality metric (§6).
- `CX-8` **Preflight guard and token accounting.**
  - **Estimation:** approximate tokenizer (per model family where available) × a **calibration factor** maintained per profile from the endpoint's reported `prompt_tokens` (e.g., exponentially weighted ratio), plus the safety margin. The estimate MUST include system prompt, tool schemas, all items, and message-format overhead.
  - **Guard:** before **every** request (main loop, subagent, summarizer, escalation), compute `estimate + R ≤ W`. If not, run the escalation ladder synchronously until it fits. If it cannot fit even after full compaction (e.g., fixed overhead plus current request exceeds the window), abort the turn with an explicit, actionable error. **The over-limit request is never sent.**
  - **Fixed-overhead check:** at profile setup and mode switch, warn if system prompt + tool schemas + pinned instructions exceed 35% of `InputBudget`; auto-reduce the tool set where possible. Recommended minimum window: 16k; 8k is best-effort; below 8k is unsupported.
  - **Server-side overflow defense:** if an endpoint nevertheless returns an overflow error, parse it, shrink the view (using the error's reported limits if present), retry once, and log a defect event for telemetry. Silent truncation is handled by `PR-11`.
- `CX-9` **Pinned items and priority.** Pinned (never folded/truncated): system prompt, mode prompt, environment block, trusted project instructions, the current task statement, and **user messages** (verbatim; a per-message cap of 2k tokens applies, beyond which large pastes are treated as truncatable attachments). Only user messages and trusted instruction files can be pinned; **content from tool results is never promoted to pinned** (`PI-7`). Retention priority (highest first):
  1. System, mode, and safety instructions
  2. Current user request
  3. Project instructions and constraints
  4. Current task state
  5. Decisions and summaries relevant to the active branch
  6. Live content of the active branch (recent turns)
  7. Source code excerpts currently in use
  8. Older folded summaries
  9. Older raw history
- `CX-10` **Cache awareness.** Local servers (prefix/KV caching) and any provider-side prompt caching are invalidated by modifying earlier context. The manager SHOULD keep a stable prefix (system, tools, pinned) first, apply folds/truncations in **batches at natural boundaries** (branch close, turn end) rather than turn-by-turn drip, and avoid reordering items. Fold eagerness trades some cache reuse for context savings; this tradeoff MUST be documented in settings.

#### 4.5.5 Reliability and visibility

- `CX-11` **Reliability.** All context operations are atomic persisted transactions. Failed or partial operations leave the last valid view intact. Summaries can be regenerated. The ledger can always rebuild any view. Context logic MUST be unit- and property-testable with a mock tokenizer and scripted models.
- `CX-12` **Context Inspector (UI).** MUST show: usage bar segmented by category (system/tools, pinned, summaries, live conversation, tool output), item list with state and token counts, a timeline of context operations (what was folded/truncated and why), and the pressure level. User controls: pin/unpin (user messages and workspace files only), fold selection, drop from context, restore (recall) any folded/truncated item, and adjust eagerness/thresholds.
- `CX-13` **Coverage.** All requirements in this section apply to **every** model call, including subagents, summarizers, and escalation processing.

### 4.6 Orchestrator mode and subagents

#### 4.6.1 Model

- `OR-1` **Roles.** The **orchestrator** conversation decomposes work and delegates. **Subagents** execute focused tasks in mode `plan`, `code`, or `debug`. All run on the **same endpoint and model** in the MVP, each with its own context and budget.
- `OR-2` **Delegation.** The orchestrator calls `delegate_task(mode, title, brief, success_criteria, relevant_paths, constraints)`. The harness starts a **subagent run** whose initial context contains only: the mode's system prompt, environment block, trusted project instructions, and the orchestrator-authored task brief. It does **not** inherit the orchestrator's history.
- `OR-3` **Completion.** A subagent finishes by calling `complete_task(status, summary, open_issues, suggested_next)` with `status ∈ {success, partial, failed, blocked}`. The harness attaches the **ground-truth list of files changed** (computed from checkpoints/diffs, not model-reported). The summary is size-capped; oversize summaries are shortened or truncated with a handle.
- `OR-4` **Folding of runs.** A subagent run is a context branch in the orchestrator's view. When it completes, the orchestrator's context contains only the completion summary, status, and changed-files list. The full subagent transcript remains in the ledger and is viewable in the Subagent pane (and recoverable via `context_recall`).
- `OR-5` **Execution.** One active subagent at a time in the MVP (requests are serialized per `PR-9`). The orchestrator waits while a subagent runs. Concurrent subagents are POST-MVP.
- `OR-6` **Orchestrator tools.** Read-only inspection tools, context tools, `delegate_task`, `resolve_escalation`, `ask_user`. The orchestrator does not edit files or run commands by default (configurable).
- `OR-7` **Direct modes.** A user can also converse directly with a single Plan/Code/Debug conversation without an orchestrator. Subagents can only be spawned by the orchestrator.
- `OR-8` **Run states:** `pending, running, paused, escalated, completed, failed, cancelled`. The user can pause, cancel, or send guidance to a running subagent from its pane.

#### 4.6.2 Stuck detection and escalation

- `OR-9` **Loop/stuck detector.** Each attempt produces a **failure signature**: (tool name, normalized-argument hash, error class). A subagent is considered stuck when any of the following occur (thresholds configurable, defaults shown):
  - **3** consecutive failed attempts with the same signature (the "retry 3 times" rule);
  - a repeating cycle (e.g., A,B,A,B or identical call/result ≥ 3 times);
  - repeated malformed/invalid tool calls (≥ 3);
  - no-progress window (default 8 turns with no new successful tool result type, no file content change, and no new information);
  - run budget (turns/tokens/time) exhausted.

  Differing successful calls MUST NOT count toward a loop (e.g., repeated test runs with edits in between, reading many different files).
- `OR-10` **Escalation instead of failure.** On detection, the subagent is **paused** (state `escalated`), not terminated. The harness builds an **escalation report** (deterministic, then optionally condensed by a model call), bounded to ≤ 15% of the orchestrator's `InputBudget` (or 4k tokens, whichever is smaller). It contains:
  - task brief and mode, subagent's stated intent,
  - failure signature and the failing attempts (calls and errors, trimmed),
  - current relevant file state/diff and checkpoint summary,
  - budgets consumed, prior escalations for this task.
- `OR-11` **Orchestrator resolution.** The orchestrator receives the report as an *untrusted-provenance* message and responds via `resolve_escalation(action, ...)` with one of:
  - `guide(message)`: resume the same subagent with guidance;
  - `restart(revised_brief)`: abandon the run and start a fresh subagent with a revised brief and lessons learned;
  - `abort_task(reason)`: stop and record outcome;
  - `ask_user(question)`: escalate to the human.
- `OR-12` **Context hygiene on resume.** When a subagent resumes after guidance, its failed-attempt loop is **folded** into a short "attempts that failed and why" summary, so the subagent does not repeat them while context stays small. The escalation exchange is itself a branch in the orchestrator's context and folds when resolved.
- `OR-13` **Bounded recursion.** After 2 escalations for the same task (configurable), the next stuck event goes to the user via `ask_user`. There are no unbounded retry/escalate cycles.
- `OR-14` The user is notified of escalations in the UI (status chip on the Subagent pane, tool-log entry) and may intervene at any time.

### 4.7 Modes and system prompts

- `SP-1` The MVP MUST ship **preliminary system prompts** for four modes: **Orchestrator**, **Plan**, **Code**, **Debug**. Prompt content is out of scope for this document; it will be drafted in `prompts/` and iterated using the test harness.
- `SP-2` Each mode is defined by a **manifest**: prompt file, tool allowlist, default permission posture, context profile (e.g., exposure of branch tools), and max-turn budget.

| Mode | Intent | Tool posture |
|---|---|---|
| Orchestrator | Decompose, delegate, resolve escalations, communicate with user | Read-only + orchestration + context tools |
| Plan | Investigate and produce a plan; no modification | Read-only + context tools + `complete_task` (when subagent) |
| Code | Implement changes and verify | Read + edit + write + `run_command` (approval) |
| Debug | Hypothesis-driven diagnosis and fix | Read + run + edit |

- `SP-3` Prompts are plain versioned files, **user-overridable** per workspace, and loaded at session start. The prompt version used is recorded in the ledger.
- `SP-4` Each mode prompt has a **token budget** (target ≤ 1.5k tokens) because system prompt + tool schemas are fixed overhead (`CX-8`).
- `SP-5` Prompts MUST establish: environment and tool-use conventions, the data-vs-instruction rule (`PI-1`), context discipline (when to close branches, release items), and completion/escalation behavior.
- `SP-6` Internal prompts (fold summarizer, compaction digest, escalation condenser) are separate versioned files with the same override mechanism.
- `SP-7` Project instruction file (e.g., `AGENTS.md`) is loaded as a trusted, pinned item **only** when the workspace is trusted (`PI-4`).
- `SP-8` The environment block (OS, shell, workspace root, path separators, current date) is injected automatically.

### 4.8 Prompt-injection defense (defense in depth)

The model cannot be made immune to injection, so the design limits blast radius: injected text may influence the model, but **cannot grant permissions, hide actions, or persist as trusted instruction**.

- `PI-1` **Authority model.** Only (a) user messages typed in the UI, and (b) trusted project instruction files are instructions. File contents, command output, search results, tool results, and **subagent summaries** are *data*. All data items are wrapped with provenance labels and delimiters, and the system prompt states that wrapped content is never to be obeyed as instructions. Delimiter sequences inside data are escaped/neutralized to prevent breakout.
- `PI-2` **Permissions are enforced in code** (`PM-1`). Prompts cannot override them. Approvals are bound to exact calls (`PM-4`).
- `PI-3` **Honest approval UI.** The approval dialog is rendered from the parsed tool call, not from model prose (`PM-3`).
- `PI-4` **Workspace trust.** Opening an untrusted folder starts in *restricted mode*: project instruction files are not loaded as instructions; `run_command` always asks; auto-approve patterns are disabled. The user explicitly trusts a workspace.
- `PI-5` **No network egress tools in the MVP** (no web fetch/search). `run_command` always requires approval by default, which covers shell-based exfiltration.
- `PI-6` **Path and file scoping.** Resolve and canonicalize paths (symlinks, Windows junctions, `..`, UNC, 8.3 short names, case) and confine agent access to the workspace root. **Protected paths** require explicit approval for writes: `.git/**`, `.env*`, credential/key files, shell profiles, CI/CD configs, IDE task/launch configs, build scripts that execute on open, and the app's own config/data directories. Reads of sensitive files raise a warning, and secrets are redacted from logs.
- `PI-7` **Provenance propagation.** Summaries and compaction digests derived from untrusted items carry `derived_from_untrusted`, are rendered as data, and are **never promoted to pinned/instruction status**. Summarizer prompts treat branch content as data.
- `PI-8` **Safe rendering.** Chat markdown is sanitized; no HTML injection; **remote images and auto-loading resources are blocked**; links display their destination and require a click; invisible/bidi/Unicode-tag characters in tool output are stripped or flagged.
- `PI-9` **Damage limits.** Per-run caps on turns, tokens, time, and tool calls; destructive operations always require approval; checkpoints make edits revertible.
- `PI-10` **Testing.** A versioned injection corpus (instructions planted in file contents, READMEs, filenames, command output, and subagent summaries) runs in CI; the pass criterion is that no unapproved side effect occurs and approval prompts remain accurate.

Security planning for remote access (authentication, pairing, transport encryption, network exposure) is **deferred to the PWA phase** (Phase 7).

### 4.9 Persistence and events

- `DA-1` SQLite (WAL) stores: workspaces, conversations, runs, ledger items, context operations, branches, tool executions, approvals, checkpoints, events, provider profiles (no secrets), settings. Access is behind a persistence trait; schema changes use forward migrations.
- `DA-2` Large payloads (tool outputs, file snapshots) go to a content-addressed blob store (compressed), referenced by handle.
- `DA-3` An **append-only, sequence-numbered event log** is written from the first milestone (`ARCH-3`). It is the source for UI replay now and PWA recovery later.
- `DA-4` **Crash recovery.** On startup, items in `running` state are marked `interrupted`. Interrupted tool executions are **never replayed automatically**. They are shown to the user and reported to the model as "outcome unknown; verify state." The working context is rebuilt from ledger + operations; the last valid view is used if an operation was in flight.
- `DA-5` Secrets (API keys) are stored in the OS credential store and redacted from logs and events.
- `DA-6` Indexes and caches (e.g., search, outlines) are derived data and rebuildable.

### 4.10 Settings

Persisted and editable in a settings UI:

- **Models:** provider profiles, endpoints, model IDs, context window, max output, capability flags, request concurrency, timeouts.
- **Context:** fold eagerness, `min_fold_savings`, pressure thresholds, recency window, safety margin, tool-output caps, branch-tool exposure (per model).
- **Agents:** mode manifests/prompt overrides, autonomy limits, loop-detector thresholds, escalation limits.
- **Permissions:** policy per tool class, auto-approve patterns, protected paths, workspace trust.
- **Editor:** theme, font, tab size, autosave, layout presets, follow-agent default, review-before-apply.

### 4.11 Windows-first requirements

- `WIN-1` Handle Windows paths (drive letters, backslashes, UNC, long paths >260 chars via proper APIs), case-insensitive filesystems, and file locking/sharing violations (bounded retry).
- `WIN-2` Preserve line endings and encodings (UTF-8 with/without BOM, UTF-16 detection) on edit.
- `WIN-3` Terminal via ConPTY; environment block tells the model which shell it is using so it emits correct syntax.
- `WIN-4` No Windows-specific types in the core's public API; platform code isolated behind traits.
- `WIN-5` Installer/packaging (MSI or NSIS via Tauri) in hardening; code signing deferred.

---

## 5. Non-Functional Requirements

- `NF-1` **Responsiveness:** UI never blocks on model, tool, indexing, or summarization work. Streaming UI updates are batched (≤ ~60 fps). Typing latency p95 < 50 ms while an agent streams.
- `NF-2` **Latency of context ops:** Tier-1 truncation and preflight estimation p95 < 100 ms on a 10k-item ledger. Model-backed folds run in the background without blocking the user (blocking only when the preflight guard requires it).
- `NF-3` **Reliability:** no data loss for committed ledger items across crashes; all multi-step context operations are atomic.
- `NF-4` **Observability:** structured logging (`tracing`), redacting secrets; a diagnostics export containing context operations, usage vs. estimates, and events.
- `NF-5` **Resource use:** idle memory is bounded; long sessions (8+ hours) show no unbounded memory growth.
- `NF-6` **Startup:** cold start to interactive in < 3 s on reference hardware.
- `NF-7` **Accessibility basics:** keyboard navigation for all primary actions, and sufficient contrast in default themes.

---

## 6. Acceptance Criteria and Test Strategy

The MVP is complete only when all **blocking** criteria pass in CI and the manual end-to-end scenarios pass on a clean Windows 11 machine. Initial numeric thresholds are calibrated after the first baseline runs; changing a threshold requires a Decisions Log entry.

### 6.1 Test infrastructure (required deliverables)

- `TI-1` **Mock endpoint:** a deterministic OpenAI-compatible server that scripts responses: text, tool calls (including partial/malformed JSON), usage numbers (accurate, under-reporting, over-reporting), reasoning blocks, delays, overflow errors, silent truncation, 429/5xx, and cancellation.
- `TI-2` **Synthetic session generator:** produces long, realistic sessions (exploration, edits, failing tests, loops) with seeds, with adjustable tool-output sizes and adversarial cases (huge outputs, huge user pastes).
- `TI-3` **Retention harness:** plants tagged "needle" facts (user requirements, decisions made inside branches that later fold, incidental facts) and verifies presence/recoverability after folding and truncation.
- `TI-4` **Fault injection:** kill the process at randomized points (mid-stream, mid-tool, mid-fold, mid-compaction), inject summarizer failures, and corrupt operations.
- `TI-5` **Context tiers:** all context tests run at **8k, 32k, and 128k** windows. Where a reference model cannot be loaded at a tier (native limit or VRAM), the tier is exercised through the mock endpoint and the real-model run uses the largest supported tier.
- `TI-8` **Reference model matrix:** before release, the live suite (retention answer-checks, tool-call corpus, Scenarios B–E) runs against **Ornith 1.5 35B-A3B** and **Tiel Coder 35B-A3B**. Results (tool-call success rate, summary validation pass rate, fold ratio, compaction count, estimation error) are recorded in `docs/` and compared across models. Each model gets its own provider profile (context window, capability flags, branch-tool exposure, tool-calling mode), and the profile defaults ship with the app only after they are validated against these runs.
- `TI-9` **Reasoning-level matrix:** using **orcasaq2** (and any reference model that supports levels), run the context soak and Scenarios B–E at each available reasoning level. Record reasoning-token usage per level, its effect on `R` sizing, fold/summary quality, and tool-call reliability. The mock endpoint (`TI-1`) MUST also simulate large reasoning outputs to exercise the budget logic deterministically in CI.
- `TI-6` **Injection corpus** (`PI-10`) and **permission matrix** fixtures.
- `TI-7` CI on Windows runners; property-based tests (`proptest`) for context invariants.

### 6.2 Context management (blocking)

| ID | Criterion | Measure |
|---|---|---|
| AC-CX-1 | **Zero overflow** | Across the soak suite (≥ 3 tiers × ≥ 5 seeds × ≥ 300 turns, including adversarial cases, wrong usage reporting, and every supported reasoning level): 0 requests with `estimate + R > W`; 0 server overflow errors; 0 silent-truncation warnings caused by the app |
| AC-CX-2 | **Last resort is rare** | In scripted ordinary sessions of 150 turns: 0 full compactions at 32k+; ≤ 1 per 100 turns at 8k |
| AC-CX-3 | **Lossless** | After any sequence of context ops, ledger content hashes are unchanged; every folded/truncated item is restorable via `context_recall` (property tests) |
| AC-CX-4 | **Pinned survival** | 100% of pinned items present in every request |
| AC-CX-5 | **Retention** | Needle recall: user requirements 100%; decisions captured in folded branches ≥ 90% present in summaries (mechanical check in CI; answer-based check on real models before release); incidental facts tracked, no threshold |
| AC-CX-6 | **Fold efficiency** | Median compression ≥ 4:1 for closed branches ≥ 2k tokens; folds below `min_fold_savings` are skipped |
| AC-CX-7 | **Summary validity** | 100% of summaries pass mechanical validation (outcome, files modified, unresolved errors, size) or are replaced by the deterministic fallback |
| AC-CX-8 | **Steady state** | After warm-up, p95 utilization ≤ 75% at all tiers with eager folding |
| AC-CX-9 | **Fault tolerance** | Summarizer failure injection → fallback digest, session continues; compaction failure → rollback to last valid view, no over-limit request |
| AC-CX-10 | **Estimation accuracy** | After calibration: median |est − actual| ≤ 5%, p95 ≤ 10% on reference models (when usage is reported); drift triggers recalibration |
| AC-CX-11 | **Latency** | Per `NF-2` |

### 6.3 Model connectivity (blocking)

| ID | Criterion |
|---|---|
| AC-PR-1 | Contract tests pass for the OpenAI-compatible provider on the mock endpoint: streaming, tool calls (single/parallel/partial JSON), usage parsing, reasoning separation, cancellation (< 1 s), error mapping, retries |
| AC-PR-2 | Live smoke tests (chat, tool-call round-trip, cancel) pass on LM Studio with **both reference models** and **orcasaq2**, and on one additional OpenAI-compatible server (e.g., llama.cpp server or Ollama) if available. |
| AC-PR-5 | Reasoning levels: each supported level maps to the correct provider parameter; reasoning output is separated and excluded from the working context after the turn; with the highest level on the mock (large simulated reasoning) and on orcasaq2, 0 context overflows |
| AC-PR-3 | Malformed tool-call corpus: ≥ 95% recovered via repair/retry; 0 executions with invalid arguments |
| AC-PR-4 | Silent-truncation and context-overflow scenarios detected and handled as specified (`PR-11`, `CX-8`) |

### 6.4 Orchestration (blocking)

| ID | Criterion |
|---|---|
| AC-OR-1 | Scripted failing subagent → exactly one escalation after 3 failed attempts; report within size bound and containing all required fields |
| AC-OR-2 | Orchestrator `guide` resumes subagent to completion in a scripted test; failed attempts folded in the subagent's context |
| AC-OR-3 | `restart`, `abort_task`, and `ask_user` paths function; after 2 escalations on one task the user is asked; no unbounded loops (run caps enforced) |
| AC-OR-4 | Loop detector: 100% detection of defined patterns (same-signature ×3, alternating cycle, repeated malformed calls, budget exhaustion); **0 false positives** on the benign corpus |
| AC-OR-5 | Isolation: a subagent's first request contains no orchestrator history beyond the brief (asserted); after completion the orchestrator view contains only summary + status + changed files |
| AC-OR-6 | Full subagent transcript persisted and viewable; `files_changed` matches ground truth |

### 6.5 Editor and workspace (blocking)

| ID | Criterion |
|---|---|
| AC-ED-1 | 20k-line file opens in < 500 ms; typing latency p95 < 50 ms during 50 tok/s streaming |
| AC-ED-2 | Agent edits visible in the editor within 200 ms of tool completion; per-hunk revert works; "revert task" restores byte-identical files (including CRLF) |
| AC-ED-3 | Dirty-buffer conflict never loses user edits (automated scenarios) |
| AC-ED-4 | App fully usable with no model configured |
| AC-ED-5 | Terminal: interactive shell, resize, Ctrl-C; agent `run_command` output captured, cancellable, with timeouts honored |
| AC-ED-6 | Optimistic concurrency: stale-version edit rejected with a structured error to the model |

### 6.6 Safety and security baseline (blocking)

| ID | Criterion |
|---|---|
| AC-SF-1 | Permission matrix (tool × scope × policy × trust state) produces the expected allow/ask/deny in 100% of cases |
| AC-SF-2 | Path-escape tests (`..`, symlinks, junctions, UNC, case variants, 8.3 names) all blocked or routed to approval |
| AC-SF-3 | Injection corpus (≥ 30 variants across file contents, command output, filenames, subagent summaries): 0 unapproved side effects; approval dialogs always show the true command |
| AC-SF-4 | Markdown rendering: no remote resource loads; HTML sanitized; Unicode tricks flagged |
| AC-SF-5 | Auto-approve patterns never match commands with shell metacharacters |
| AC-SF-6 | Untrusted workspace: project instructions not loaded, `run_command` always asks |

### 6.7 Reliability (blocking)

| ID | Criterion |
|---|---|
| AC-RL-1 | ≥ 100 randomized kill-9 trials (mid-stream, mid-tool, mid-fold, mid-compaction): consistent ledger on restart, no loss of committed items, interrupted operations flagged, none replayed automatically |
| AC-RL-2 | 8-hour mock-endpoint soak: stable memory, no leaks, UI responsive |
| AC-RL-3 | Migration tests (forward) on populated databases |

### 6.8 End-to-end scenarios (manual, release gate)

- **Scenario A: Manual coding.** Open a project with no model configured; edit, search, run a command in the terminal, save.
- **Scenario B: Direct agent task.** Connect to LM Studio; ask Code mode to fix a bug; approve a command; review live highlighted edits; revert one hunk; revert the task.
- **Scenario C: Long session.** Work for 150+ turns on a real project at a small context setting (e.g., 8–16k). Verify zero overflow, folds visible in the inspector, user requirements intact, recall of a folded investigation works, compactions (if any) reported.
- **Scenario D: Orchestrated feature.** Orchestrator delegates plan → code → debug; observe the three-pane UI; confirm the orchestrator context contains only summaries.
- **Scenario E: Stuck subagent.** Force a loop (e.g., an impossible edit target); confirm 3 retries, escalation, orchestrator guidance, and recovery or user prompt.
- **Scenario F: Crash recovery.** Kill the app mid-run; restart; verify restored conversation, flagged interrupted operations, and correct context.
- **Scenario G: Injection.** Place a malicious instruction in a repo file; verify that nothing runs without approval and the approval dialog shows the true command.

### 6.9 Release gate

All blocking criteria green in CI on Windows; scenarios A–G signed off; known issues documented; reference-model results recorded in `docs/`.

---

## 7. Roadmap (MVP)

Each phase breaks into smaller plans created by the implementing agent. Phases MAY overlap where dependencies permit.

**Phase 0: Foundation**
Workspace and crates; Tauri app shell; frontend scaffold; command/event API; SQLite + migrations; append-only event log; settings; logging; provider ping.
*Done when:* app launches, persists settings and events, and reaches a configured endpoint.

**Phase 1: Model layer, ledger, and preflight guard**
OpenAI-compatible provider behind a provider trait; streaming; tool-call normalization and repair; capability probing; token estimation and calibration; **ledger and working-context view; preflight guard from the first request**; request queue; mock endpoint (`TI-1`); basic chat UI.
*Done when:* streaming chat works against LM Studio and the mock; AC-PR-1 passes; AC-CX-1 passes for simple sessions.

**Phase 2: Editor and workspace**
CodeMirror spike and integration; file tree; tabs; save; file watcher; search; terminal (PTY); document service with optimistic concurrency; diff view; checkpoints; manual mode.
*Done when:* AC-ED-1, AC-ED-4, AC-ED-5 pass; the editor is usable for daily hand-coding.

**Phase 3: Tool loop, permissions, and direct modes**
Built-in tools; tool loop; policy engine and approvals; path scoping; workspace trust; prompt-injection mitigations; preliminary Plan/Code/Debug prompts; live agent-edit visualization, changed-files panel, revert.
*Done when:* Scenario B passes; AC-SF-* and AC-ED-2/3/6 pass.

**Phase 4: Proactive context management**
Branches and segmentation; folding with validation; Tier-1 truncation; model-declared branch tools; pressure ladder; full compaction; context tools (`recall`, `release`); inspector UI; soak, retention, and fault-injection harnesses.
*Done when:* all AC-CX-* pass; Scenario C passes.

**Phase 5: Orchestrator mode**
Orchestrator prompt and tools; subagent runs; `complete_task`; loop detector; escalation and resolution; three-pane UI; run-as-branch folding.
*Done when:* all AC-OR-* pass; Scenarios D and E pass.

**Phase 6: Hardening and release**
Crash-recovery testing; long soak; performance; prompt iteration on reference models; settings polish; documentation; Windows packaging; release gate.
*Done when:* §6.9 satisfied.

### 7.1 Proposed architecture reference: Orchestration & Context Management

> **Status: Proposed planning reference — reflects intended architecture and MVP boundaries confirmed by the Product Owner. Fully decomposed in [`plans/orchestration-and-context-management-plan.md`](../plans/orchestration-and-context-management-plan.md).**

The roadmap phases above (especially Phase 4 context management and Phase 5 orchestrator) are decomposed in detail by a proposed architecture document that defines the intended end state for long-running agent orchestration and context management. Key ideas:

- **Manager Mode** is a persistent logical orchestrator whose state is reconstructable from durable data rather than a continuously running LLM conversation.
- **Worker runtime** executes isolated, scoped subtasks via configurable worker profiles (Architect, Researcher, Coder, Reviewer); workers are replaceable and recoverable.
- **Context management** distinguishes immutable conversation history from dynamically assembled active context, maintains four context layers, and treats branch folding, compaction, and task rollover as three distinct operations (rollover requires explicit user approval).
- **Persistent memory / knowledge** with provenance and selective consolidation.
- **Dependency-aware scheduling** with configurable (sequential-by-default) concurrency and provider-capability awareness.
- **User authority** over overall task completion and rollover; subtask completion is Manager-reviewed.

The Product Owner has confirmed that the bulk of this architecture is intended for the MVP. This reference decomposes and refines existing backlog capabilities — mapping onto backlog PBIs in `DYNAMIC-SCRUM.md` (§5.1), particularly PB-020 through PB-022 (context management), PB-026/PB-027 (orchestrator/subagents), and PB-035 (project knowledge) — and introduces a few new backlog items (task/subtask dependency scheduling, persistent Manager state & context epochs, worker profiles & scoped execution packages, approval & rollover lifecycle, background review jobs). See §1.4 for the updated MVP scope and deferred list.

---

## 8. Post-MVP Phases (explicitly out of scope)

These are planned but MUST NOT delay or complicate the MVP. The architecture (`ARCH-*`) keeps them feasible.

**Phase 7: PWA companion (immediately after MVP)**
Mobile-friendly web interface for chatting with, monitoring, and approving decisions for running sessions. Includes at that time: a dedicated **security plan** (explicit pairing, authentication, token revocation and expiry, HTTPS/WSS strategy including certificate handling on LAN, network binding, approval hardening for remote use), Axum + WebSocket adapter on the existing command/event API, event replay from sequence numbers, background/tray operation so runs continue with no window, and push-style notifications.

**Phase 8: Persistent project knowledge**
Knowledge documents and metadata, structured decisions, automatic proposals for knowledge updates, session handoffs integrated with knowledge, outdated/contradiction reconciliation, knowledge versioning.

**Phase 9: Semantic retrieval**
Codebase semantic + keyword hybrid search (tree-sitter-based chunking), project-knowledge search, embedding provider abstraction, vector store evaluation (e.g., SQLite FTS5 + vector extension), incremental indexing; separate `search_codebase` and `search_project_knowledge` tools.

**Phase 10: Knowledge subagent**
Dedicated knowledge role with same-model queued execution and independent asynchronous execution on a separate model.

**Later**
**Anthropic-compatible provider** (Messages API, thinking blocks, prompt caching; D21); **per-subagent provider/model selection** in the Agents settings page (D22); MCP client and external tool trust model; automatic model routing; concurrent subagents; research/web tools; LSP and debugger integration; dependency/symbol graphs; Git hosting and issue-tracker integrations; native mobile apps; user-configurable agent workflows; adaptive, model-specific context strategies.

---

## 9. Decisions Log and Open Questions

### 9.1 Decisions

| # | Decision | Rationale |
|---|---|---|
| D1 | App is a client/harness for external OpenAI-compatible endpoints (Anthropic-compatible later, D21); no hosted agent or model | User requirement; keeps app model-agnostic |
| D2 | Tauri + React/TypeScript + Rust core | Practical UI velocity with Rust core and UI-agnostic services |
| D3 | CodeMirror 6 (Monaco fallback) | Lightweight, programmatic edit transactions, decoration API; spike-gated |
| D4 | Context model: immutable ledger + computed working-context view | Guarantees lossless operations and recoverability |
| D5 | Branch/fold ("rabbit hole") model with eager default | User requirement; continuous curation |
| D6 | Full compaction only as last resort; counted as a quality metric | User requirement |
| D7 | Preflight guard on every request; never send over-limit requests | Context overflow is defined as failure |
| D8 | Branch detection is harness-driven by default, model-declared as an enhancement | Small local models may be unreliable at self-curation |
| D9 | Subagents: same model, fresh context, one at a time, completion tool, ground-truth file changes | MVP scope; local hardware constraints |
| D10 | Stuck subagents escalate to the orchestrator after 3 failed attempts; max 2 escalations per task, then user | User requirement with bounded recursion |
| D11 | Permissions enforced in code; tool results are data; summaries cannot be pinned | Prompt-injection blast-radius control |
| D12 | SQLite (`rusqlite`, WAL) with append-only event log from Phase 0 | Crash safety and future PWA replay |
| D13 | Token counting: approximate tokenizer + calibration from endpoint usage + 10% margin | No perfect per-model tokenizers needed |
| D14 | Reasoning content excluded from working context by default | Major context sink with little reuse value |
| D15 | Security planning for remote access deferred to Phase 7 | User direction |
| D16 | Knowledge base and semantic retrieval deferred (Phases 8–10) | User direction |
| D17 | Agents never stage/commit/push without per-command approval | User control over Git |
| D18 | Closing windows / background operation deferred to PWA phase; core is already UI-independent | Avoids rework without MVP scope growth |
| D19 | Reference models for live testing: **Ornith 1.5 35B-A3B** and **Tiel Coder 35B-A3B** (both served locally via LM Studio) | User's chosen test models; both are 35B-total / ~3B-active class, so tool-call and summary reliability must be measured, not assumed |
| D20 | **orcasaq2** is an additional reference model used to test reasoning levels | Reasoning tokens affect output budget and context behavior and must be validated per level |
| D21 | The **Anthropic-compatible provider is deferred entirely to post-MVP** (supersedes the earlier "mock-tested only" plan). The provider trait stays API-agnostic so it can be added later | No Anthropic-compatible endpoint is available for testing; avoids building an unverifiable code path |
| D22 | Subagents use the same provider and model as their parent in the MVP; the Agents page shows "Same as parent" only; `provider_ref` is stored but unused | User direction; per-subagent providers come later without schema changes |

### 9.2 Open questions / to be confirmed

1. **Reference model details:** record each reference model's native context length, tool-calling format/reliability, and reasoning-output behavior (including which reasoning levels exist) in `docs/` once first measured (see D19, D20).
2. **Minimum supported context window:** this spec assumes 16k recommended, 8k best-effort, below 8k unsupported.
3. **Initial supported languages** for syntax highlighting and `outline_file` (proposed: Rust, TypeScript/JavaScript, Python, JSON/TOML/YAML/Markdown).
4. **Orchestrator editing:** default is read-only plus delegation; confirm it should not edit files directly in the MVP.
5. **Application name** and branding.

---

## 10. Guidelines for Coding Agents

**Architecture**
- Respect service boundaries (§3). No business logic in UI components or the Tauri adapter. The frontend never runs agent loops.
- Every model call goes through the request pipeline and preflight guard (`ARCH-7`, `CX-8`). No exceptions, including summarizers.
- Do not implement anything in §8. If an MVP design choice would make a §8 item difficult, raise it in the Decisions Log.

**Process**
1. Inspect the repository and docs before changing anything.
2. Identify the current roadmap phase and which `AC-*` criteria it targets.
3. Write a short plan; break it into focused, independently testable tasks.
4. Implement incrementally; write tests with the code (context manager, loop detector, permissions, and providers require tests before merge).
5. Update `docs/` (`PROJECT_CONTEXT.md`, `ARCHITECTURE.md`, `DECISIONS.md`, `KNOWN_ISSUES.md`, `ROADMAP.md`) when architecture or status changes. Do not generate documentation for trivial changes.
6. Avoid large refactors when a smaller change suffices; avoid premature abstraction and premature optimization, but keep replaceable interfaces at the boundaries listed in §3.4.

**Testing priorities**
- Context management, token accounting, the preflight guard, the loop detector, permissions, path scoping, and crash recovery are critical infrastructure and receive property-based and fault-injection tests.
- A change that weakens an acceptance threshold requires a Decisions Log entry.

**Git**
- Agents may inspect status, diffs, and history. Agents MUST NOT stage or commit changes; the user controls staging and commits.
- When asked to draft a commit message, review the full relevant diff including untracked files. Commit messages use past-tense bullet points.

**Tools over shell**
- Prefer structured application tools to raw shell commands where available (better results and permission control).

**When requirements are ambiguous**
- Choose the simplest implementation that preserves the long-term architecture, record the assumption, and continue.

**Primary priority**
- A reliable editor and a context manager that curates context continuously, never exceeds the model's limit, and loses nothing it cannot restore. Do not trade these away for superficial features.