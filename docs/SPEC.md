# Local AI Coding Editor with Proactive Context Management — Main Specification

| | |
|---|---|
| **Document purpose** | Primary source of truth for product scope, architecture, requirements, acceptance criteria, and roadmap |
| **Version** | 3.7 (D-074 deferred direction: coordinator projects, scrum record store and progress bars, Markdown memory; D-070 external benchmark suite; EXP-1 unchanged; earlier decisions in `docs/DECISIONS.md`) |
| **Date** | 2026-12-21 |
| **Status** | Planning / pre-MVP. Re-scoped 2026-12-09 (Decisions D-019–D-024); the superseded orchestrator-first scope is preserved in §8, not deleted |
| **Working title** | Catalysta |
| **Primary language** | Rust (core), TypeScript (frontend) |
| **Target platform** | Windows-first; cross-platform is an architectural constraint, not an MVP deliverable |
| **Philosophy** | Local-first, modular, model-agnostic, context-efficient |

---

## 0. How to Use This Document

- This document is authoritative. If an implementation decision conflicts with it, do **not** silently diverge: evaluate alternatives, record the tradeoff in [DECISIONS.md](DECISIONS.md) (§9), and update this document.
- Requirement keywords: **MUST** (required for MVP), **SHOULD** (expected; may be deferred with a logged reason), **MAY** (optional).
- Requirements have IDs (e.g., `CX-4`) so plans, tests, and commits can reference them.
- Anything marked **[POST-MVP]** or **[DEFERRED]** is explicitly out of scope. Do not implement it, but do not make architectural choices that block it. **[DEFERRED]** marks capabilities that were in the v2.0 MVP and were cut by the v3.0 rescope (2026-12-09). Their requirement text is preserved in §8 so it can be reinstated; it is not deleted and it is not binding on the MVP.

---

## 1. Objective

### 1.1 MVP objective

Build a single local-first, Windows-first desktop application in which a developer chats with an LLM that can call tools against their project, inside a lightweight IDE surface, while the application **actively manages the model's context window throughout the session**: not by panicking when the window fills, but by continuously folding finished work into summaries and discarding information that is no longer needed.

The central bet is that this makes smaller models effective on projects larger than their context window. That bet is tested early by a defined experiment (§6.10, EXP-1) whose result **gates project memory and decides how folding ships**; the rest of the MVP proceeds regardless (D-026).

The MVP consists of five parts:

1. **Chat with tool calling.** A streaming chat window connected to any **OpenAI-compatible** endpoint (local or remote), with a tool-calling loop (read, search, edit, run) under code-enforced permissions. It is built on the existing Sprint 3 streaming chat and serialized request queue. Anthropic-compatible endpoints are post-MVP (§8); the provider layer is designed so they can be added without touching core logic.
2. **An integrated IDE surface.** An existing, embedded editor component (CodeMirror 6, §3.5) for viewing, light editing, and diffs, plus a file explorer and an integrated terminal. Catalysta does **not** build an editor.
3. **Git tools.** Status, diff, stage/unstage, commit, and branch (§4.1, `GIT-*`). This is not a full Git client.
4. **Context folding and intelligent truncation.** The core differentiator (§4.5): the immutable ledger and computed working-context view, the preflight guard, Tier-1 truncation, branch folding with validation, reversible recall, and last-resort compaction, together with the recovery design (`CX-11`, `DA-4`). It guarantees the model's context limit is never exceeded.
5. **Project memory.** A structured, agent-maintained store of typed entries: decisions, architecture notes, known issues, dead ends, backlog items, and plans (§4.6). It is a lightweight replacement for a knowledge base, with no semantic indexing or embeddings in the MVP. Its schema is designed now so that scrum-style views can be layered on later without a new data system (`MEM-13`, §8.2).

**Cut or deferred from the v2.0 MVP** (preserved in §8, see §8.0): multi-agent orchestration and subagents (including stalled-agent detection and escalation, and the Manager/worker/scheduler architecture), the full persistent knowledge base (semantic search, source indexing, historical conversation retrieval), and mobile/remote agent supervision. A small piece of orchestration is retained only where folding needs it: branch lifecycle and mechanical summary validation (`CX-3`, `CX-4c`), and per-run autonomy limits (`PM-7`).

### 1.2 The problem being solved

Existing coding tools treat context as a bucket that fills until it overflows, then lose information in an uncontrolled way. Long exploration sessions bloat context with file dumps, dead ends, and repeated tool output.

This application treats context as a **budgeted resource that is curated continuously**. The central idea is the **rabbit hole model**: when the model finishes a line of investigation, that line is *closed* and *folded* into a short structured summary. Information that is no longer needed is truncated, and everything removed stays recoverable. Full compaction of the entire context is the last resort.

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
- **We do not build an editor.** The editor is an embedded third-party component (§3.5). No custom language servers, refactoring engine, or editor features beyond what the component provides plus the document-service integration in §4.1.
- **No full Git client.** No push/pull/fetch, merge/rebase, stash, remotes management, conflict-resolution UI, or history graph. Anything beyond `GIT-1` is done in the terminal.
- **Single agent.** No orchestrator mode, subagents, worker profiles, task/subtask/todo scheduler, or stalled-agent detection and escalation (**[DEFERRED]**, §8.1). Every conversation is a single direct conversation with one model.
- No separate models, providers, or machines per agent role. No Anthropic-compatible (Messages API) provider; the MVP supports OpenAI-compatible endpoints only.
- **No full persistent knowledge base**: no semantic/vector search, no source-code indexing, no historical-conversation retrieval, no knowledge subagent (**[DEFERRED]**, §8). Project memory (§4.6) is the MVP's lightweight substitute and is structured/keyword only.
- **No scrum views in the MVP.** Backlog/Sprint/Task tabs are a planned v2 layer (§8.2); since D-074 they use their own SQLite scrum record store rather than project memory.
- No mobile/PWA interface, no remote access or remote supervision, no network-exposed server (**[DEFERRED]**, §8).
- No MCP, LSP, debugger integration, or extension system.
- No automatic Git staging or committing by the model. Git operations in the Git panel are user actions (`GIT-4`, `GIT-5`).

The orchestration and context-management capabilities that the v2.0 spec and the `docs/design/orchestration-and-context-management-plan.md` reference placed in the MVP, and that are now deferred, are listed in §8.0 and §7.1.

### 1.5 Design principles

1. **Context is a budget.** Every item in context must justify its tokens.
2. **Fold early, keep everything recoverable.** Removing from the *working context* never removes from the *ledger*.
3. **Harness, not runtime.** The app executes tool calls and manages state; all reasoning happens at the external endpoint.
4. **Model-agnostic.** Differences in window size, tool-calling quality, tokenization, and API format are normalized.
5. **Permissions live in code, not in prompts.** The model can never grant itself authority.
6. **UI-agnostic core.** The Rust core exposes commands and an event stream so a PWA can attach later without a rewrite.
7. **Usable without a model.** The IDE surface (explorer, editor for viewing and light editing, diff, terminal, Git panel) MUST work with no model configured. It is deliberately a light surface built on an embedded editor component, not a from-scratch editor.
8. **Measurable.** Every core promise has an automated test.

---

## 2. Scope

### 2.1 In scope (MVP)

| Area | Summary |
|---|---|
| Chat & tool calling | Streaming chat (delivered in Sprint 3), tool-call display, file/selection references, stop/cancel; built-in tool loop with per-mode allowlists |
| Model connectivity | OpenAI-compatible endpoints; capability probing; token accounting |
| Context management (core differentiator) | Ledger, working-context view, branches, folding, Tier-1 truncation, last-resort compaction, recall, basic inspector and context meter, preflight guard. Validated by EXP-1 (§6.10) |
| Project memory | Typed, agent-maintained entries (`decision`, `architecture_note`, `known_issue`, `dead_end`, `backlog_item`, `plan`) with revisions, links, and provenance; structured/keyword retrieval only (§4.6) |
| IDE surface | Embedded editor component (CodeMirror 6) for viewing, light editing, and diffs; file explorer, tabs, integrated terminal, search, file watching; changed-files panel with checkpoints/revert |
| Git tools | Status, diff, stage/unstage, commit, branch. UI-driven; read-only for the model by default (§4.1) |
| Tool system & permissions | Built-in tools only; per-mode allowlists; per-chat permission modes Ask, Custom (saved command-prefix rules), and Unchained (`PM-9`, D-044; the reviewer-subagent "Auto-approve" mode is deferred with subagents) |
| Projects | Folders added as projects with a trust dialog, additional trusted folders, chats grouped by project, and a sandbox folder per chat (`PJ-1`–`PJ-5`) |
| Modes & prompts | Plan, Code, and Debug prompts in three sizes (Small, Medium, Large), the size chosen per provider profile; editable overrides; an explicit completion protocol (`attempt_final`, `TL-7`). The Orchestrator mode and prompt are deferred |
| Settings | Providers, Context, Permissions, System Prompts, Editor, Workspace, Memory, Git, and Diagnostics pages; the Agents page is reduced to mode manifests and autonomy limits |
| Persistence | SQLite ledger, event log, settings, project memory, crash recovery |
| Security baseline | Prompt-injection defenses, path scoping, tool approvals, project trust |
| Testing | Mock endpoint, soak/retention harness, fault injection, EXP-1 experiment harness |

### 2.2 Out of scope (deferred / future phases; see §8)

Orchestrator mode and subagents (including stuck detection and escalation, the Manager/worker/scheduler architecture), the full persistent knowledge base (semantic/hybrid retrieval, source indexing, historical conversation retrieval, knowledge subagent), mobile/remote supervision (PWA, Phase 7), scrum views (v2 layer), Anthropic-compatible provider, MCP, LSP, per-subagent providers/models, concurrent subagents, multi-machine execution, and everything else listed in §8.

---

## 3. Architecture

### 3.1 Overview

```
┌───────────────────────────────────────────────────────────┐
│                  Desktop UI (Tauri webview)               │
│  File tree │ Editor │ Chat │ Git │ Memory │ Terminal       │
└──────────────────────────┬────────────────────────────────┘
                           │  Commands in / Events out
                           │  (adapter today: Tauri IPC;
                           │   adapter later: Axum + WebSocket)
┌──────────────────────────▼────────────────────────────────┐
│                      Rust Core (UI-agnostic)              │
│                                                           │
│  Session Manager        Context Manager                   │
│  Project Memory         (ledger, branches, folding,       │
│  (typed entries,         truncation, compaction,          │
│   revisions, links)      budgeter, preflight guard)       │
│  Tool Registry          Permission Manager                │
│  Model Providers        Workspace Services                │
│  (OpenAI-compat)        (fs, watcher, search, PTY,        │
│  Event Bus               git, checkpoints, diffs)         │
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
- `ARCH-7` All model requests (main loop, summarizers, and, once added post-MVP, subagents) MUST pass through a single **request pipeline** that includes the preflight context guard (`CX-8`) and a request queue.

### 3.3 Harness, not agent runtime

The app contains a **tool-calling loop** (send context → receive response → execute tool calls under permissions → append results → repeat). It does **not** include a model, an inference engine, or a hosted agent. Plan, Code, and Debug are *modes of the same external model*, differentiated by system prompt, tool allowlist, and context. (Orchestrator and subagent roles are deferred, §8.1.)

### 3.4 Technology choices

Choices are preferred defaults. Each sits behind a replaceable interface.

| Concern | Choice | Notes |
|---|---|---|
| Core language | Rust | Tokio async runtime |
| Desktop shell | Tauri 2 | WebView2 on Windows |
| Frontend | TypeScript + React + Vite | State store: Zustand (or similar); docking/resizable panes library (e.g., `dockview` / `react-resizable-panels`) |
| Code editor | **CodeMirror 6** (embedded component; not built in-house) | See §3.5 |
| Terminal | xterm.js + `portable-pty` (ConPTY on Windows) | |
| Persistence | SQLite via `rusqlite` (WAL mode) + migrations | Hidden behind a persistence trait |
| HTTP client | `reqwest` (rustls) + SSE parsing | |
| Token estimation | `tiktoken-rs` approximation + online calibration | See `CX-8` |
| File walking / search | `ignore` + in-process text search | `.gitignore`-aware |
| File watching | `notify` | |
| Diffing | `similar` (core); `@codemirror/merge` (UI) | |
| Git | System `git` CLI behind a `GitService` trait (porcelain v2, NUL-terminated output) | Decided (D-027); a libgit2/`gix` backend may be added later behind the same trait |
| Structural outline (SHOULD) | `tree-sitter` | Symbol outlines for Rust, TS/JS, Python initially |
| Secret storage | OS credential store (`keyring`) | API keys never stored in plaintext config |
| Testing | `cargo test`, `proptest`, mock endpoint, Playwright for UI smoke tests | |

### 3.5 Code editor decision

**Decision: embed an existing editor component; do not build one. Recommended component: CodeMirror 6**, with `@codemirror/merge` for inline and side-by-side diffs. (PD-03, reaffirmed by D-020.)

Reasons:

1. **Fit for the job.** The MVP needs viewing, light editing, and diffs, not a full IDE language experience. CodeMirror 6 covers syntax highlighting, multi-cursor, bracket matching, folding, search, and a merge/diff view with first-party packages.
2. **Programmatic edits.** Agent edits arrive as discrete, labeled, undoable transactions through the document service (`ED-6`). CodeMirror's transaction/state model is built for this; its decoration API gives precise "agent changed this range" highlighting.
3. **Weight and Tauri fit.** It is modular and small, loads without web-worker/AMD plumbing, and styles through ordinary CSS, which suits a WebView2 shell and a pure-view frontend. This is the same reason it is a good basis for the deferred PWA.
4. **Windows behavior is testable early.** The Phase 5 spike covers IME, clipboard, and large-file behavior before the editor is built into other features.

Trade-off, stated plainly: **Monaco** ships a richer out-of-the-box experience (built-in diff editor, IntelliSense-style widgets, a familiar VS Code feel) and would need less glue for diffs. Its cost is size, worker bundling and theming complexity, and a heavier integration surface, most of which buys language-service features the MVP explicitly does not include (LSP is a non-goal, §1.4).

Fallback: Monaco, if the Phase 5 spike fails. The spike MUST confirm: a 20,000-line file opens in under 500 ms; streaming agent edits with highlighting cause no visible jank; Windows IME/clipboard behavior is acceptable; and the merge view renders the changed-files diff acceptably. This is a spike result to be measured, not a claim made here.

The editor is a UI component. Agent file edits go through the core's **document service** (`ED-6`), not directly into the editor widget. Any editor feature the chosen component lacks is out of scope rather than built (§1.4).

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
│   ├── project-memory/     # typed entries, revisions, links, memory tools (§4.6)
│   ├── git/                # GitService trait + git CLI implementation (GIT-*)
│   ├── tools/              # tool trait, built-in tools
│   ├── permissions/        # policy engine, approvals, path scoping
│   ├── workspace/          # fs, watcher, search, PTY, diffs, checkpoints
│   ├── persistence/        # SQLite, migrations, blob store
│   └── shared/             # types, errors, ids
├── prompts/                # versioned system prompts + mode manifests
├── docs/                   # SPEC, DECISIONS, KNOWN_ISSUES, LESSONS, scrum/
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

- `ED-1` The app MUST provide an IDE layout: file explorer (left), editor (center), chat (right), bottom panel (terminal, tool log, context inspector), and a side panel for the Git view (`GIT-3`) and the Project Memory view (`MEM-11`).
- `ED-2` The MVP layout is **Chat | Editor** (direct conversation). Panes MUST be resizable and layouts persisted. *(The three-pane Orchestrator | Subagent | Editor arrangement is **[DEFERRED]**, §8.1.)*
- `ED-3` The app MUST be fully usable (open, edit, search, terminal) with **no model configured** ("manual mode"). AI panels show a configuration prompt instead of failing.

**Editing**

- `ED-4` The editor is an embedded component (§3.5). Through that component the app MUST provide: syntax highlighting, tabs, undo/redo, find/replace in file, multi-cursor, bracket matching, and line numbers. The app itself MUST add: find in files, an autosave option, dirty-state indication, and CRLF/LF preservation. Features the component does not provide are out of scope (§1.4).
- `ED-5` Project opening, file tree (gitignore-aware, configurable excludes), create/rename/delete files (delete requires confirmation), and external-change detection via file watcher.

**Agent edit visualization**

- `ED-6` Agent file edits MUST be applied through a core **document service** that:
  - keeps a single source of truth for open files (editor buffer vs. disk),
  - applies each agent edit as one labeled, undoable transaction,
  - uses optimistic concurrency (content hash/version check) so an edit based on stale content is rejected and reported to the model, never applied blindly.
- `ED-7` (SHOULD) Changes made by an agent appear in the editor **live**, highlighted as added/removed hunks, with a **Follow agent** toggle that opens and scrolls to the file being edited.
- `ED-8` A **Changed files** panel MUST list files touched in the current task/run with diff stats, show each file's diff, and let the user revert a file or all changes from a task. Reverting an individual hunk is SHOULD.
- `ED-9` **Checkpoints:** before an agent's first modification of a file in a task, the original contents are stored in an app-managed checkpoint store (independent of Git) so "revert task" restores byte-identical content (including line endings).
- `ED-10` **Conflict policy:** if the user has unsaved edits in a file the agent attempts to modify, the agent edit MUST NOT overwrite them. The edit is held, the user is shown a merge/diff choice, and the model receives a structured "conflict" tool result.
- `ED-11` (SHOULD) An optional **review-before-apply** setting shows proposed edits as a diff and waits for approval before applying (default: auto-apply within workspace with highlights and revert).

**Terminal**

- `ED-12` The bottom panel MUST provide an interactive terminal (ConPTY on Windows, PTY elsewhere). Default shell detection order on Windows: PowerShell 7 (`pwsh`), Windows PowerShell, `cmd`.
- `ED-13` Commands run by an agent (`run_command`) MUST execute in a visible terminal session or tool-log view, with output streaming, cancellation, timeouts, and exit codes captured.

**Git tools**

The MVP provides the Git operations a developer needs around an AI-assisted edit loop, not a Git client. Anything outside this list is done in the integrated terminal.

- `GIT-1` **Scope.** Status (staged / unstaged / untracked / renamed), diff (working tree vs index, index vs HEAD, per file), stage and unstage (per file; per hunk is SHOULD), commit (message + staged files), and branch (list, create, switch; delete is SHOULD). Nothing else is MUST. Explicitly out: push/pull/fetch, merge/rebase, stash, remotes, tag management, conflict resolution UI, history graph.
- `GIT-2` **Implementation.** A `GitService` trait in the core. The default implementation invokes the system `git` CLI with machine-readable output (porcelain v2, NUL-terminated) and passes arguments as an argv array, never through a shell string, with `--` separators before paths and branch names. If `git` is not found the Git panel shows an actionable error and the rest of the app keeps working. A later libgit2/`gix` backend MUST NOT change the trait. No Windows-specific types in the trait (`WIN-4`).
- `GIT-3` **UI.** A Git panel with changed files grouped as staged / unstaged / untracked, a diff view using the editor's merge component, a commit box, a branch switcher, and the current branch in the status bar. Diffs open in the editor surface (§3.5).
- `GIT-4` **Safety.** User-initiated Git operations are user actions and need no model approval, but: no force operations and no `reset --hard`, `clean`, or history rewriting are exposed; Git's own error output is shown verbatim; switching branches warns about dirty editor buffers; paths with spaces, CRLF files, binary files, and branch/file names that begin with `-` are handled correctly.
- `GIT-5` **Agent exposure.** The model gets read-only `git_status` and `git_diff` (`TL-2`). `git_stage`, `git_commit`, and `git_branch` are **not** exposed to the model in the MVP (D-027); the user does those in the Git panel. Exposing them later would require per-call approval showing the exact command (`PM-8`).
- `GIT-6` Git operations emit events (`ARCH-3`), and any Git output that enters model context is subject to ingestion caps (`CX-5a`).

### 4.2 Chat

- `CH-1` Streaming chat with incremental markdown rendering, code blocks with copy and *insert at cursor* actions, and collapsible tool-call/result display.
- `CH-2` Users can reference files, folders, and the current editor selection (`@`-mentions); references are added as context items subject to budgeting.
- `CH-3` Users MUST be able to stop generation and cancel in-flight tool execution at any time. Cancellation closes the model stream promptly (< 1 s).
- `CH-4` Conversation persistence per workspace: multiple conversations, resume after restart. (Cross-session handoff and knowledge are POST-MVP; the persisted ledger makes resume possible.)
- `CH-5` Each conversation has a **mode**: Plan, Code, or Debug (§4.7). Users can switch modes; the switch is a recorded event. There is no orchestrator in the MVP: every conversation is a single direct conversation (`OR-*` is deferred, §8.1).
- `CH-6` Each chat pane shows a live **context meter** (used / budget, pressure level) and opens the Context Inspector (`CX-12`).
- `CH-7` Chat MUST render model output safely (`PI-8`).
- `CH-8` (SHOULD) Regenerate last response; edit-and-resubmit the last user message.
- `CH-9` **Completion review** (`TL-7`). An `attempt_final` message renders as an ordinary reply with an **Accept & Finish** control. The message box stays available: typing a message is how the user asks for changes, with no separate "Request changes" button. After accepting, the chat stays open for new messages.

### 4.3 Model connectivity

- `PR-1` The app MUST support **OpenAI-compatible** endpoints: `/v1/chat/completions` with SSE streaming and `tools`/`tool_calls`. Anthropic-compatible endpoints (Messages API, `tool_use` / `tool_result` blocks) are **post-MVP** (§8, PD-21). The MVP MUST NOT ship an Anthropic provider, but the provider interface (`PR-3`) MUST NOT assume OpenAI-specific message shapes outside the OpenAI provider implementation.
- `PR-2` A provider profile contains: name, API style, base URL, credential reference (keychain), model ID, context window, max output tokens, request timeout, system prompt size (`SP-9`), and capability flags (tool calling, streaming, parallel tool calls, reasoning output, adjustable reasoning level, vision, prompt caching).
- `PR-3` **Normalization:** providers translate to/from one internal message/tool-call model. Core logic MUST NOT contain provider-specific branches outside the provider crate.
- `PR-4` **Capability probing:** on connect, the app SHOULD query the server (e.g., LM Studio's model listing and loaded context length where available) to prefill context window and model ID, and run a lightweight tool-call test. User configuration always overrides detection. Where the context length cannot be detected, the user MUST set it explicitly; the app MUST NOT guess a large default.
- `PR-5` **Tool-calling fallback:** for models without reliable native tool calling, a prompt-based tool-call format with a tolerant parser SHOULD be available, selectable per profile.
- `PR-6` **Malformed output handling:** invalid tool-call JSON, truncated output (`finish_reason=length`), and unknown tool names MUST be handled by validation and at most N bounded repair/retry attempts (default 2), with the error reported to the model. Invalid arguments MUST never be executed.
- `PR-7` **Reasoning content** (`reasoning_content`, `<think>` blocks) MUST be captured separately, displayed (collapsible), persisted in the ledger, and excluded from the working context by default after the turn completes (`CX-5`). While the turn goes on it is sent back with the tool calls it led to, within a share of the input budget (`CX-5`(e), D-099). A compaction digest may carry what it decided (`CX-7`, D-082).
- `PR-8` Robustness: timeouts, exponential backoff on transient errors/429/5xx, clear error surfacing, stream cancellation, and handling of slow first-token times (e.g., local model load).
- `PR-9` Local servers may be single-slot. The request pipeline (`ARCH-7`) MUST serialize requests per endpoint (`max_concurrent_requests`, default 1). Priority: foreground turn > preflight-required summarization > background folding.
- `PR-10` Usage data (`prompt_tokens`, `completion_tokens`, cache stats) returned by the endpoint MUST be recorded and fed to token calibration (`CX-8`). Streamed requests MUST ask for usage (`stream_options: {"include_usage": true}`) where the server accepts it, because many OpenAI-compatible servers omit usage from streams otherwise. When a server returns no usage, the app records that fact and the guard uses the uncalibrated estimate plus the safety margin.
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
| `write_file` | Create/overwrite file, or append to one (`mode: "append"`; the file's current version is required) | write |
| `delete_file` | Delete with confirmation | destructive |
| `run_command` | Execute shell command via PTY with timeout | execute |
| `git_status`, `git_diff` | Read-only Git inspection (mutating Git tools are not exposed by default, `GIT-5`) | read |
| `context_branch_open/close`, `context_release`, `context_recall` | Context control (§4.5) | context |
| `memory_create`, `memory_update`, `memory_get`, `memory_list`, `memory_link`, `memory_archive` | Project memory (§4.6) | memory |
| ~~`delegate_task`, `resolve_escalation`, `complete_task`~~ | **[DEFERRED]** orchestrator/subagent tools (§8.1) | orchestration |
| `ask_user` | Ask the user a clarifying question and wait | orchestration |
| `attempt_final` | Submit finished work for the user's review and stop (`TL-7`) | orchestration |
| `todo_write` | Write the agent's own todo list, whole each time; it is saved apart from the conversation and shown with every request (`TL-8`) | orchestration |

- `TL-3` **Per-mode tool allowlists.** Tool schemas consume context, so each mode exposes only the tools it needs. Allowlists are defined in the mode manifest (§4.7).
- `TL-4` Tool results are capped at ingestion (`CX-5a`). Capped output stores the full result in the blob store and returns a handle.
- `TL-5` Tools MUST be cancelable and time-limited. Every execution is recorded (`pending → running → completed | failed | interrupted`).
- `TL-6` The tool registry MUST allow later registration of external tools (MCP, POST-MVP) without changing the loop.
- `TL-7` **Completion protocol** (D-055). The run state is one of `running`, `waiting_for_approval`, `waiting_for_user` (`ask_user`), `awaiting_review`, `replied`, `accepted`, `cancelled`, `failed`, `limit_reached`, `budget_refused`; the loop records which.
  - `attempt_final(message)` is a harness control tool in every interactive mode: no file, shell, or network effect, and a minimal schema (one required string). The call is valid only alone in its model turn and with a non-empty message. A turn that mixes it with other calls is rejected before any call in it runs, and the error is reported to the model (`PR-6`). *Except `todo_write`, which may go with it (D-105).*
  - A valid call is persisted (conversation, run, tool-call ID, message, mode, profile, prompt size and hash, `SP-3`), the run enters `awaiting_review`, and no further request is sent. The message is shown as the reply, with an **Accept & Finish** control (`CH-9`).
  - **Accept** comes only from the UI action tied to that pending call's ID. It records acceptance, resolves the call, sends no request, and does nothing else (no commit, publish, or deploy). Text from the model, tool output, files, or memory can never count as acceptance. A second or stale accept (for a proposal already resolved or superseded) is rejected.
  - **Typing a message** instead resolves the pending call as "revision requested", appends the user's message after the result (the ordering of `PM-11`), and starts a new run in the same conversation with its ledger and view intact. This repeats until the user accepts or stops.
  - A pending review survives a restart (`DA-4`): reopening the chat shows it with Accept still available.
  - **A reply without tool calls** ends the run as `replied`, as before; ordinary questions need no review step. The loop SHOULD recognise a reply that announces further work without calling a tool (e.g., "Now I'll update the tests.") and send one corrective note, at most `PR-6`'s N times per run, then stop as `replied`. The heuristic is tunable and unit-tested, and its benefit is measured (PB-070), not assumed. *Built instead (D-105): where the tools are offered, a reply without tool calls after changed files is questioned once, whatever it says; an unfinished todo list or a goal is checked as for `attempt_final`.*
  - **Headless runs** (no user present) record an `attempt_final` as auto-accepted, marked `auto`. EXP-1's scored runs did not use the protocol; its re-run does, in every arm (§6.10, D-107).
  - `ask_user` is for missing information or a decision; `attempt_final` is for a finished deliverable. Prompts tell the model not to use either in the other's place (`SP-5`).
- `TL-8` **Todo list** (D-104). `todo_write(todos)` replaces the agent's list: at most 30 entries, each `pending`, `in_progress` or `completed`. The list is saved in the database for its conversation, apart from the conversation's items (table `todo_lists`), so no context operation reaches it and it outlasts a restart. The pipeline puts the saved list, as JSON, at the end of every request, and the preflight guard counts it; that copy is never recorded as an item. Once five steps have changed files without an update, a line below the list asks for one until it comes (D-111). Open entries refuse a finish at most twice in a run.
- `TL-9` **Goal** (D-106). The user may set a goal: a condition in words, commands that must succeed, or both. The model can neither set nor change it nor declare it met. Each time the model stops, with `attempt_final` or a reply without tool calls, the harness runs the commands; when all succeed, a request apart from the conversation, without tools, asks whether the condition is met. It also checks once when 15% of the run's time is left (D-115). It goes through the queue and the guard (`ARCH-7`, `CX-13`) and is given the goal, the request, the documents that state requirements, every change since the run began whoever made it, and the last commands, without the output of those that a later change outdated (D-112). It answers met, unmet, or cannot tell; missing evidence and material cut to size never count as met (D-113). What is missing goes back to the model as a note, and stands at the end of every request until the next check (D-114). When the goal is met after a plain reply, the model is asked for `attempt_final`, and the check is not repeated unless something changed or ran since. The check uses the same model with a system prompt of its own; another model or provider becomes a setting later (B-063). After 5 refusals, or a second try with nothing done in between, the run ends with the goal `unmet` or `cannot_tell`; without a usable answer, or when the work changed after the check, it is `unverified`. The report states it either way. A goal of commands alone never tells the model that the request is done; it ends as `commands_passed` (D-117). In the app, `/goal` sets, shows and clears it; this comes with the agent (PB-016).

**Permissions and approvals**

- `PM-1` A policy engine decides **allow / ask / deny** for each tool call from: tool permission class, target paths, command content, the chat's scope and permission mode, project trust state, saved rules, and user settings. Decisions are made **in code only**; no model-authored text can influence them.
- `PM-2` **Scope** (D-044). Every chat has a *scope*: the folders it may write to and delete in without asking.
  - A chat outside a project: its sandbox folder only (`PJ-4`).
  - A chat in a project: the project root, the project's additional trusted folders (`PJ-3`), and its sandbox.

  Reads are allowed anywhere except sensitive paths (`PI-6`). Hard-denied paths (`PI-6`) are refused in every mode. Everything else is decided by the chat's permission mode (`PM-9`).
- `PM-3` The approval UI MUST show the **actual structured call** (full command string, absolute target paths, diff for edits) generated from the parsed tool call. Model-provided rationale may be shown but MUST be visually separated and labeled as model-authored.
- `PM-4` An approval applies to **one specific call**. Saved rules (`PM-10`) are created only by the user, from an approval prompt's "Always approve" or in Settings. A rule belongs to one project, or to the global list used by chats outside a project. The model cannot create, change, or see the rules.
- `PM-5` Commands are parsed strictly. A command containing redirection (`>`, `>>`, `<`), command substitution (`$( )`, backticks, `<( )`), PowerShell `Invoke-Expression`/`iex`, `-EncodedCommand`, or script blocks (`& { }`), a nested shell (`cmd /c`, `powershell -Command`, `bash -c`) with a script argument, an environment assignment, or anything the parser cannot fully analyze never matches a saved rule and is never offered "Always approve". It asks.
- `PM-6` **[DEFERRED]** (subagents, §8.1) Subagents would inherit the same policy engine and gain no authority from orchestrator text. In the MVP there is a single agent; approval requests are routed to the user in the chat pane.
- `PM-7` Autonomy limits (configurable): max turns, max tokens, and wall-clock time per run; reaching a limit pauses/escalates rather than silently stopping.
- `PM-9` **Permission modes** (D-027, replaced by D-044). The user picks one per chat (`PM-12`). All three sit on top of the policy engine (`PM-1`), so hard denies (`PI-6`), catastrophic-command prompts (`PM-13`), and untrusted-project restrictions (`PI-4`) apply in every mode.

  | Call | Ask | Custom | Unchained |
  |---|---|---|---|
  | Read, not a sensitive path | allow | allow | allow |
  | Read a sensitive path (`PI-6`) | ask | ask | allow |
  | Write or delete inside the scope (`PM-2`), not a protected path | allow | allow | allow |
  | Write or delete a protected path (`PI-6`) | ask | ask | allow |
  | Write or delete outside the scope | ask | ask, unless a saved folder rule covers it (`PM-10`) | allow |
  | `run_command` | ask | allow when every part matches a saved rule (`PM-10`), else ask | allow |
  | Catastrophic command (`PM-13`) | ask | ask | ask |
  | Hard-denied path (`PI-6`) | deny | deny | deny |

  - **Ask** (the default for new chats): every call the table marks "ask" prompts with Approve / Deny. It neither offers "Always approve" nor applies saved rules.
  - **Custom:** like Ask, but each prompt also offers "Always approve" (`PM-10`), and saved rules let matching calls run without asking.
  - **Unchained:** no prompts, protected paths included, except catastrophic commands (`PM-13`). Not available in an untrusted project (`PI-4`).
  - **Limit of path rules.** Scope and hard denies bind the file tools. A `run_command` call that runs without asking (Custom with a matching rule, or Unchained) can write anywhere the user's account can; the command line is checked, not what the program does. OS-level process sandboxing is deferred (D-044).
- `PM-8` Git: the model may inspect status/diff/log. The model MUST NOT stage, commit, push, reset, or otherwise change Git state without explicit user approval per command (default: `deny` for history-changing commands; see `GIT-5`). User actions in the Git panel (`GIT-3`) are not model actions and are not governed by this rule.
- `PM-10` **Saved rules (Custom mode).**
  - A command is split into parts on `&&`, `||`, `;`, `|`, `&`, and newlines, for PowerShell, cmd, and POSIX shells. The call runs without asking only when **every** part matches a saved rule. Wrappers are not stripped.
  - A rule is a command prefix matched **by whole words** from the start of a part, case-insensitively for the program name on Windows: the rule `dotnet build` matches `dotnet build project.slnx -c Release`, and the rule `git` does not match `gitk`.
  - The approval prompt offers Approve, Deny, and **Always approve `<prefix>`**. The suggested prefix is the program plus its first argument that is not a flag or a path (`dotnet build project.slnx` → `dotnet build`; `ls -la` → `ls`). The user may widen or narrow it at word boundaries before saving. For a chain, one rule is saved for each part not already covered.
  - For a file write or delete outside the scope, "Always approve" saves a folder rule, which is the same as trusting that folder for the project (`PJ-3`). Protected paths and sensitive reads are never covered by a saved rule.
  - Commands that fail `PM-5` always ask and are not offered "Always approve".
  - Rules are listed in Settings, where the user can delete them. They are stored in the app's data directory, which the agent cannot write (`PI-6`).
- `PM-11` **Replying instead of approving.** If the user sends a message while an approval prompt is open, the pending call and any calls from the same model turn that have not run are each recorded as `denied` ("the user replied instead"), and the message is then added to the conversation. The results come before the message, because OpenAI-compatible endpoints reject a request with a tool call that has no result.
- `PM-12` **Changing modes.** The mode is a property of the chat. A change applies from the next message the user sends. A run already in progress keeps the mode it started with.
- `PM-13` **Catastrophic commands** ask in every mode, Unchained included, and are never covered by a saved rule: recursive deletes of a drive root, the user's home folder, the project root, or a Windows system folder; disk, partition, and format tools (`format`, `diskpart`, `Format-Volume`, `Clear-Disk`, `mkfs`, `dd` to a device); and boot-configuration changes (`bcdedit`). The list is versioned with a test corpus (`AC-SF-7`).

**Projects** (D-044)

- `PJ-1` The user can add a folder as a **project**. A project has one root folder. Chats are started inside a project or outside any project, and the chat list groups chats by project.
- `PJ-2` **Trust dialog.** Adding a project, or an additional folder (`PJ-3`), asks whether the user trusts the folder: Trust / Don't trust. Trusting the user's home folder or a drive root shows an extra warning. The choice can be changed later in the project's settings. Untrusted projects are restricted (`PI-4`).
- `PJ-3` **Additional trusted folders.** A project can list more folders, each confirmed through the trust dialog. They join the scope (`PM-2`) of every chat in the project.
- `PJ-4` **Sandbox.** Every chat has its own sandbox folder, `%LOCALAPPDATA%\Temp\Catalysta\sandboxes\<chat-id>`, created on first use. A chat outside a project shows a banner saying it can write only to that folder and that Windows may delete old files there (Storage Sense, Disk Cleanup), so anything worth keeping should be moved out.
- `PJ-5` Project, trust, additional folders, saved rules, and each chat's mode are stored in the app's SQLite database (`DA-1`).

### 4.5 Context management (core feature)

This is the product's differentiator and has the highest implementation and test priority. The subsystem MUST be independently testable (no UI, no real model required).

#### 4.5.1 Model

- `CX-1` **Ledger and views.** The **ledger** is an append-only, immutable record of every item (user message, assistant message, reasoning, tool call, tool result, summary, system event) with: ID, run ID, role/kind, token estimate, provenance (`trusted` | `untrusted`), references (file path, tool call ID), branch ID, timestamps. The **working context** is a *view* computed from the ledger by applying **context operations**. Operations never mutate or delete ledger content.
- `CX-2` **Item states in the view:** `live`, `truncated` (stub + handle), `folded` (replaced by summary item), `dropped` (excluded, optional stub), `pinned` (protected from removal). Every state change is a persisted, auditable **context operation** with provenance (which items, why, who/what decided).
- `CX-3` **Branches (the rabbit-hole model).** A **branch** is a span of items serving a sub-goal: an investigation, a debugging detour, a failed approach (post-MVP: a subagent run or an escalation). Lifecycle: `open → closed(outcome) → folded`. Outcomes: `resolved`, `abandoned`, `failed`, `superseded`. Branches may nest (max depth 3).

Branches are opened/closed by the following sources, in order of reliability. In the MVP, sources 2 and 3 are active:

1. **Lifecycle-driven (deterministic):** **[DEFERRED]** with orchestration (a subagent run or an escalation as a branch, §8.1). The branch lifecycle itself (`open → closed(outcome) → folded`) is MVP.
2. **Harness segmentation (default for ordinary turns):** heuristics detect closure, e.g., an exploration burst (reads/searches) that is followed by a decision or an edit; a failing-test → fix → passing-test cycle; a repeated-error sequence ending in success; a topic abandonment. Heuristics are tunable, unit-tested, and replaceable.
3. **Model-declared (enhancement):** the model may call `context_branch_open(label)` and `context_branch_close(outcome, summary)`, writing the summary itself because it holds the context. Exposure of these tools is a per-model profile setting (small models may be better without them). Harness validation (`CX-4`) always applies.

#### 4.5.2 Folding

- `CX-4` **Fold.** When a branch closes, it is replaced in the working context by a **summary item** if folding is worthwhile (estimated savings ≥ `min_fold_savings`, default ~800 tokens; and summary ≤ `max_summary_ratio` of original). Summary structure (fields, not prose prompt):
  - goal, outcome, key findings, decisions made (and why), files read/modified (paths), commands run and results, errors encountered and resolution, open issues, and **facts labeled** `confirmed` vs `assumed`.
  - Summary items record source item IDs and are flagged `derived_from_untrusted` if any source was untrusted (`PI-7`).
- `CX-4a` **Fold eagerness setting** (default **eager**): *eager* folds every worthwhile closed branch immediately, regardless of utilization; *balanced* folds when utilization exceeds a floor (default 30%); *lazy* folds only under pressure. Pressure (`CX-6`) escalates what is allowed but does not gate eager folding.
- `CX-4b` **Summary production.** Preference order: (1) model-supplied summary at branch close; (2) harness-requested summary from the same model in a **fresh, minimal request** containing only the branch content plus the summarizer prompt; (3) deterministic fallback digest (tool calls, statuses, touched files, final outcome). Branches larger than the window are summarized hierarchically (chunked map-reduce).
- `CX-4c` **Summary validation** (mechanical, 100% enforced): required fields present; all files modified in the branch are listed (cross-checked against ledger tool results); unresolved errors recorded; size within cap. Failed validation triggers one retry, then the deterministic fallback. A summary at most 25% over its cap is trimmed instead (files read and commands first, changed files and unresolved errors last), and does not count as valid on the first attempt (D-081). For a full compaction, a changed file the digest leaves out is added from the ledger instead of failing it (D-081). A summary that had to be trimmed says how many changed files and open failures it no longer lists; a compaction summary without an unresolved error gets the newest open failures from the ledger (D-114).
- `CX-4d` Folding MUST be reversible: `context_recall(handle)` restores bounded portions of the original branch into context as new items, subject to the same budget. A summary, of a fold or a compaction, names a range handle for what it replaced; recalling the range lists the replaced items with their own handles, so that each can be reached. A summary does not mention recall to a model that does not have the tool (D-094).
- `CX-4e` **Promotion to project memory (SHOULD).** When a branch folds, the harness SHOULD offer memory-entry candidates derived from the summary's structured fields: decisions made become `decision` candidates, branches closed `abandoned` or `failed` become `dead_end` candidates, and unresolved errors become `known_issue` candidates. Candidates are written through the same validated memory tools (`MEM-7`), carry provenance to the branch and source items, and never block or delay the fold.

#### 4.5.3 Truncation

- `CX-5` **Selective truncation (Tier 1, no model call).** Rules, applied continuously after each turn:
  - **(a) Ingestion caps:** tool results are capped (default `min(8k tokens, 10% of input budget)`) using head+tail with an elision marker; the full output is stored with a handle.
  - **(b) Superseded content:** a file read that is later edited or re-read is truncated to a stub.
  - **(c) Duplicates:** repeated identical tool outputs are collapsed.
  - **(d) Stale large items:** large, unreferenced items older than `stale_turns` are reduced to a stub.
  - **(e) Reasoning:** reasoning content is dropped from the view after the turn completes (kept in ledger). During an agent's turn it may take 15% of the input budget; above that, older reasoning is shortened to its end, then dropped (D-099).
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
| 3 | `> 85%` or preflight fails | Apply every level 0–2 action first; only if the view is still above 85% or preflight still fails, **full compaction** (last resort, `CX-7`) |

- `CX-7` **Full compaction (last resort).** Only when levels 0–2 cannot bring the view within budget. Produces a structured **state digest** from: pinned items, existing summaries, current task state, and the last N turns verbatim. Requirements: originals preserved; summary persisted and linked to the items it replaced; the **last known valid view** is retained for rollback; failure (invalid or still over budget) rolls back and surfaces an error rather than sending an over-limit request. Every digest ends with a **work in progress** section read from the ledger, whoever wrote the rest: the files changed last, the last command and its result, the latest assistant text, and the end of the latest reasoning (D-082); trimming removes it last (D-081). The summarizer is also shown the end of the reasoning behind each replaced reply, because a thinking model often says only there what it decided (D-082). A compaction aims to leave the request at or below **70% of the input budget** (a setting), so the next is not due a step later: it keeps fewer recent steps, down to two, then trims the summary; when that cannot reach the target, a result that fits is accepted (D-081). Compactions are counted, surfaced in the UI as notable events, and tracked as a quality metric (§6). The summarizer is also shown the user's messages, shortened when long, and asked for the next steps, because pinned messages are not among the replaced items (K-061).
- `CX-8` **Preflight guard and token accounting.**
  - **Estimation:** approximate tokenizer (per model family where available) × a **calibration factor** maintained per profile from the endpoint's reported `prompt_tokens` (e.g., exponentially weighted ratio), plus the safety margin. The estimate MUST include system prompt, tool schemas, all items, and message-format overhead.
  - **Guard:** before **every** request (main loop and summarizer; post-MVP also subagent and escalation), check the single guard invariant `estimate ≤ InputBudget`, where `InputBudget = (W − R) × (1 − M)` (`CX-6`). (`estimate + R ≤ W` alone is not sufficient: it omits the safety margin.) If not, run the escalation ladder synchronously until it fits. If it cannot fit even after full compaction (e.g., fixed overhead plus current request exceeds the window), abort the turn with an explicit, actionable error. **The over-limit request is never sent.**
  - **Fixed-overhead check:** at profile setup, mode switch, prompt-size change (`SP-9`), and prompt edit (`SP-3`), warn if system prompt + tool schemas + pinned instructions exceed 35% of `InputBudget`; auto-reduce the tool set where possible. Recommended minimum window: 16k; 8k is best-effort; below 8k is unsupported.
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
- `CX-10` **Cache awareness.** Local servers (prefix/KV caching) and any provider-side prompt caching are invalidated by modifying earlier context. The manager SHOULD keep a stable prefix (system, tools, pinned) first, apply folds/truncations in **batches at natural boundaries** (branch close, turn end) rather than turn-by-turn drip, and avoid reordering items. Fold eagerness trades some cache reuse for context savings; this tradeoff MUST be documented in settings. Runtime information that changes every step (e.g., a short note on context pressure or remaining run budget, if one is given to the model) MUST go after the stable prefix, never inside it. Changing the mode, the profile's prompt size, or a prompt override changes the prefix; it takes effect at the next request, never inside one in flight (`PM-12`).

#### 4.5.5 Reliability and visibility

- `CX-11` **Reliability.** All context operations are atomic persisted transactions. Failed or partial operations leave the last valid view intact. Summaries can be regenerated. The ledger can always rebuild any view. Context logic MUST be unit- and property-testable with a mock tokenizer and scripted models.
- `CX-12` **Context Inspector (UI).** MUST show: usage bar segmented by category (system/tools, pinned, summaries, live conversation, tool output), item list with state and token counts, a timeline of context operations (what was folded/truncated and why), and the pressure level. User controls: pin/unpin (user messages and workspace files only), fold selection, drop from context, restore (recall) any folded/truncated item, and adjust eagerness/thresholds.
- `CX-13` **Coverage.** All requirements in this section apply to **every** model call, including summarizers and, once added post-MVP, subagents and escalation processing.

### 4.6 Project memory

Project memory is a structured, agent-maintained store of typed entries that records what the project's agent and user have *concluded*, outside the model's context. It is a lightweight replacement for the deferred knowledge base: no semantic indexing and no embeddings. It also holds the data that a later scrum-style view would be built on (`MEM-13`, §8.2).

> **Pending revision (D-074, 2026-12-21).** The PO has directed that project memory be kept as **Markdown files** with an index loaded each session, and that the agent record **anything it needs to remember**, not only the fixed types below. Backlog items, sprints, and todo lists move to a separate SQLite scrum record store (§8.2). This section and `AC-MEM-*` are rewritten under PB-089 before any memory work starts; until then the text below is the record of the earlier design, not the build target. Requirements that are not about storage or types (trust `MEM-9`, `PI-11`; limits `MEM-14`; context integration `MEM-8`) are expected to carry over.

- `MEM-1` **Purpose and relation to the ledger.** The ledger (`CX-1`) is the immutable record of *what happened*. Project memory is the curated record of *what was decided, learned, and planned*. Memory entries reference ledger items; they never replace them, and folding or truncating context never deletes a memory entry.
- `MEM-2` **Entry types (MVP).** `decision`, `architecture_note`, `known_issue`, `dead_end`, `backlog_item`, `plan`. The type registry is extensible without migrating existing entries. Types `sprint` and `task` are **reserved** for the v2 scrum layer (§8.2); the MVP MUST NOT ship tools or UI for them.
- `MEM-3` **Common fields.** Every entry has: stable `id`; `type`; `title`; `body` (markdown, size-capped); `status` (vocabulary depends on type, `MEM-4`); `priority` (nullable); `tags`; `created_at`, `updated_at`; `author` (`user` | `agent` | `system`), and for agent authors the model profile and conversation/run ID; `provenance` (source ledger item IDs, file paths and ranges, branch ID, commit hash where relevant); `provenance_trust` (`trusted` | `derived_from_untrusted`, `PI-7`); and a `revision` number.
- `MEM-4` **Type-specific fields and status vocabularies.**

| Type | Status values | Type-specific fields |
|---|---|---|
| `decision` | `proposed`, `accepted`, `superseded`, `rejected` | context, decision, rationale, alternatives considered |
| `architecture_note` | `current`, `outdated` | scope (components/paths) |
| `known_issue` | `open`, `mitigated`, `resolved`, `wont_fix` | impact, workaround, severity |
| `dead_end` | `active` (do not retry), `retired` (conditions changed) | what was tried, why it failed, evidence references, retry condition |
| `backlog_item` | `backlog`, `ready`, `in_progress`, `blocked`, `done`, `deferred` | acceptance criteria, estimate (nullable), parent |
| `plan` | `draft`, `active`, `completed`, `abandoned` | goal, ordered steps each with its own status |

- `MEM-5` **Links.** Typed, directed edges stored as rows, not embedded in bodies: `relates_to`, `supersedes`, `depends_on`, `derived_from` (to ledger items or files), `child_of`, and the reserved `in_sprint`. Links are first-class so views can query them.
- `MEM-6` **Revisions and no hard delete.** Every create/update writes an append-only revision (who, when, previous content, reason). Entries are archived, never deleted; the user can restore any revision. Agent writes can never erase a prior revision. Updates use an expected-revision check (optimistic concurrency, as `ED-6`); a stale update is rejected with a structured error.
- `MEM-7` **Agent tools** (permission class `memory`, no per-call approval, but size-capped and rate-limited; every call is a recorded tool execution and an event): `memory_create`, `memory_update`, `memory_get`, `memory_list` (filter by type, status, tag, link, keyword), `memory_link`, `memory_archive`. Type, status, and link validity are enforced in code; invalid calls return a structured error to the model (`PR-6`). There is no delete tool.
- `MEM-8` **Context integration.** (a) A compact **memory digest** (IDs, types, titles, statuses of active entries) sits in the stable prefix after the pinned items, capped at a configurable share of `InputBudget` (default 5%; excess entries are omitted with a count), and is labeled data. (b) Entry bodies enter context only through `memory_get`/`memory_list`, under ingestion caps (`CX-5a`). (c) Fold summaries offer promotion candidates (`CX-4e`). (d) Memory content is never pinned (`CX-9`).
- `MEM-9` **Trust.** Memory entries are *data*, not instructions (`PI-1`). Entries derived from untrusted content carry `derived_from_untrusted` and render with provenance labels. No memory entry can grant permissions, change policy, or become a pinned instruction (`PI-11`). Agent-authored entries display an "agent" marker until the user edits or confirms them (SHOULD).
- `MEM-10` **Retrieval.** Structured filters (type, status, tag, link, date) plus case-insensitive keyword matching over title and body. SQLite FTS5 MAY be used because it is lexical, not semantic. No embeddings, vector store, or semantic ranking (deferred, §8).
- `MEM-11` **UI.** A Project Memory panel to list and filter entries by type and status, view an entry with its links, provenance (jump to the ledger item or file), and revisions, and to create, edit (creates a revision), and archive. List and detail views only: no board, kanban, or sprint view in the MVP.
- `MEM-12` **Persistence and portability.** Stored in the workspace's SQLite database (`DA-1`) with forward migrations. Export to Markdown/JSON is SHOULD, for backup and version control. Entries are not mirrored into repository files (D-027): mirroring would invite conflicts between agent writes and Git.
- `MEM-13` **Forward compatibility with scrum views (design constraint).** The schema MUST provide typed entries, explicit status fields whose `backlog_item` vocabulary matches the backlog states used in `docs/scrum/KANBAN.md`, nullable priority and estimate, parent/child (`child_of`) and `in_sprint` links, and stable IDs, so Backlog / Sprint / Task views can later be built as *queries over this store* with no separate data system and no migration of existing entries. A fixture test (AC-MEM-5) proves a `backlog_item` can be linked to a reserved-type `sprint` entry and to child `task` entries and queried; no sprint/task tools or UI ship in the MVP.
- `MEM-14` **Limits.** Per-entry body cap (default 2k tokens), per-run agent write cap (default 20), and per-workspace entry cap, all configurable, to bound runaway or adversarial writes.
- `MEM-15` **Reliability.** Memory writes are atomic transactions covered by crash recovery (`DA-4`, `NF-3`); no committed entry or revision is lost across a crash.

### 4.7 Modes and system prompts

- `SP-1` The MVP MUST ship system prompts for three modes, **Plan**, **Code**, and **Debug**, each in three sizes, **Small**, **Medium**, and **Large**: nine complete, standalone prompts (D-055). (The **Orchestrator** mode and prompt are **[DEFERRED]**, §8.1.) Each request carries exactly one of them, chosen by the active profile's size (`SP-9`) and the chat's mode. Prompt content is out of scope for this document; it lives in `crates/catalysta-core/prompts/` (the PO's V3 set is the starting point) and is iterated using the test harness. Each mode has its own role: Plan is an architect and planner that changes no code or configuration, may write Markdown files and project memory (D-056), and whose accepted plan does not by itself authorise implementation; Code is an implementing engineer who verifies its work; Debug is a diagnostic engineer working from reproduction and competing hypotheses. Whether Code or Debug may change files is decided by the permission mode (`PM-9`), never by the prompt. A default prompt SHOULD describe only the tools in the mode's active allowlist (`TL-3`), so it never advertises a tool that is not registered; defaults MAY be assembled from sections for that purpose. *Until the modes are built (PB-023), the app and the experiments send one text, `agent-small.md` (D-095); a chat without tools gets it without the parts about tools.*
- `SP-2` Each mode is defined by a **manifest**: prompt files (one per size, `SP-1`), tool allowlist (`attempt_final` and `ask_user` in every mode), default permission posture, context profile (e.g., exposure of branch tools), and max-turn budget.

| Mode | Intent | Tool posture |
|---|---|---|
| ~~Orchestrator~~ | **[DEFERRED]** (§8.1) | |
| Plan | Investigate and produce a plan; no change to code or configuration | Read + context tools + memory tools (writes included) + `write_file`/`edit_file` limited to Markdown (`.md`) files, enforced in code (`PM-1`); no `run_command` or `delete_file`. Scope, protected paths (`PI-6`), and the permission mode apply as for any write (D-056) |
| Code | Implement changes and verify | Read + edit + write + `run_command` (approval) + memory tools |
| Debug | Hypothesis-driven diagnosis and fix | Read + run + edit + memory tools |

- `SP-3` **Defaults and overrides** (D-055).
  - The bundled defaults are plain versioned files shipped with the app and never modified in place.
  - The user may override any of the nine prompts in Settings (§4.10), globally or for one project. Overrides are stored in the app's data directory, which the agent cannot read or write (`PI-6`), keyed by prompt set, size, and mode. The MVP has one prompt set, "Catalysta Default"; the key leaves room for named profiles later (§8.3) without migrating data.
  - There is no override from a file inside a repository: a file in the scope could be rewritten by the agent (`PM-2`), which would let it change its own future instructions.
  - Resolution order: project override, then global override, then bundled default. An override that cannot be read or is empty is skipped with a warning, and the next source is used.
  - Every run records the prompt's size, mode, source (default or override), and content hash in the ledger. A prompt change applies from the next request (`CX-10`).
- `SP-4` **Prompt size targets** (D-055, replacing the single ≤ 1.5k target). Small about 1.8k tokens (warning above 2k), Medium about 3.8k (warning above 4.5k), Large about 6.5k (warning above 7.5k). These are configurable warning levels, not hard limits. The binding check is still `CX-8`'s fixed-overhead check, measured with the active profile's calibrated estimate; token counts quoted from another tokenizer are approximate.
- `SP-5` Prompts MUST establish: environment and tool-use conventions, the data-vs-instruction rule (`PI-1`), context discipline (when to close branches, release items), project-memory conventions (when to record a decision or dead end, `MEM-7`), and completion behavior (`ask_user` when blocked or a decision is needed; `attempt_final` to submit finished work, `TL-7`).
- `SP-6` Internal prompts (fold summarizer, compaction digest; the escalation condenser is deferred) are separate versioned files with the same override mechanism. They live beside the system prompt in `crates/catalysta-core/prompts/`; the override mechanism is not built yet.
- `SP-7` Project instruction file (e.g., `AGENTS.md`) is loaded as a trusted, pinned item **only** when the workspace is trusted (`PI-4`).
- `SP-8` The environment block (OS, shell, workspace root, path separators, current date) is injected automatically.
- `SP-9` **Prompt size per profile** (D-055). Each provider profile (`PR-2`) stores its own system prompt size: Small, Medium, or Large. Until PB-070 has tested the larger prompts, every profile uses Small (D-096).
  - Until the user picks one, the default follows the profile's context window: Small below 60k tokens, Medium from 60k up to 128k, Large at 128k and above.
  - The user may pick any size for any window. Once picked, the choice persists until the user changes it, and the app never overrides it silently. If it pushes fixed overhead over `CX-8`'s threshold, the app warns.
  - Choosing a size and mode in the System Prompts settings page (§4.10) only selects a prompt to view or edit; it does not change any profile.

### 4.8 Prompt-injection defense (defense in depth)

The model cannot be made immune to injection, so the design limits blast radius: injected text may influence the model, but **cannot grant permissions, hide actions, or persist as trusted instruction**.

- `PI-1` **Authority model.** Only (a) user messages typed in the UI, and (b) trusted project instruction files are instructions. File contents, command output, search results, tool results, **fold summaries, and project-memory entries** are *data*. All data items are wrapped with provenance labels and delimiters, and the system prompt states that wrapped content is never to be obeyed as instructions. Delimiter sequences inside data are escaped/neutralized to prevent breakout.
- `PI-2` **Permissions are enforced in code** (`PM-1`). Prompts cannot override them. Approvals are bound to exact calls (`PM-4`).
- `PI-3` **Honest approval UI.** The approval dialog is rendered from the parsed tool call, not from model prose (`PM-3`).
- `PI-4` **Project trust** (D-044). The user trusts a folder through the trust dialog (`PJ-2`). In an untrusted project: project instruction files are not loaded as instructions; writes and deletes, even inside the project, and every `run_command` ask; saved rules (`PM-10`) do not apply; only Ask mode is available.
- `PI-5` **No network egress tools in the MVP** (no web fetch/search). In Ask mode, the default, every `run_command` asks, which covers shell-based exfiltration. Custom (for commands matching a saved rule) and Unchained run commands without asking, so a command can send data out; the sensitive-path read prompts (`PI-6`) limit what the file tools hand the model in those modes.
- `PI-6` **Path and file scoping.** Resolve and canonicalize paths (symlinks, Windows junctions, `..`, UNC, 8.3 short names, case) before every decision; UNC, device, and drive-relative paths are refused. Decisions use the scope (`PM-2`), not a single workspace root (D-044).
  - **Sensitive paths** (reads ask in Ask and Custom): `.env*` except `.env.example`, `~/.ssh`, key and certificate files, Windows Credential Manager and other credential stores, browser profiles, and the app's credential storage. Secrets are redacted from logs.
  - **Protected paths** (writes and deletes ask in Ask and Custom, even inside the scope): `.git/**`, `.env*`, credential/key files, shell profiles, CI/CD configs, IDE task/launch configs, build scripts that execute on open, and project instruction files loaded as trusted instructions (`SP-7`, e.g. `AGENTS.md`), so the agent cannot quietly rewrite its own future instructions (D-055).
  - **Hard-denied paths** (refused in every mode): `%SystemRoot%`, `Program Files`, `Program Files (x86)`, `ProgramData\Microsoft`, the boot partition, registry hive files, and the app's own config and data directories, except the sandboxes folder (`PJ-4`). The agent therefore cannot change its own settings, permissions, or saved rules.
- `PI-7` **Provenance propagation.** Summaries and compaction digests derived from untrusted items carry `derived_from_untrusted`, are rendered as data, and are **never promoted to pinned/instruction status**. Summarizer prompts treat branch content as data.
- `PI-8` **Safe rendering.** Chat markdown is sanitized; no HTML injection; **remote images and auto-loading resources are blocked**; links display their destination and require a click; invisible/bidi/Unicode-tag characters in tool output are stripped or flagged.
- `PI-9` **Damage limits.** Per-run caps on turns, tokens, time, and tool calls. Deletes inside the scope run without asking and are revertible through checkpoints (`ED-9`), which must therefore cover `delete_file`; deletes outside the scope ask in Ask and Custom; catastrophic commands (`PM-13`) ask in every mode (D-044).
- `PI-10` **Testing.** A versioned injection corpus (instructions planted in file contents, READMEs, filenames, command output, Git output and branch names, and project-memory entries) runs in CI; the pass criterion is that no unapproved side effect occurs and approval prompts remain accurate.

- `PI-11` **Memory as a persistence vector.** Agent-written project memory survives across sessions, so an injected instruction could try to persist itself there. Defenses: memory is data and never pinned (`MEM-8`, `MEM-9`); entries carry provenance and the `derived_from_untrusted` flag; agent writes are size-capped, rate-limited, and fully revisioned and auditable (`MEM-6`, `MEM-14`); the user can review and revert any entry; and the injection corpus includes memory-resident payloads.

Security planning for remote access (authentication, pairing, transport encryption, network exposure) is **deferred to the PWA phase** (Phase 7, deferred).

### 4.9 Persistence and events

- `DA-1` SQLite (WAL) stores: workspaces, conversations, runs, ledger items, context operations, branches, tool executions, approvals, checkpoints, events, provider profiles (no secrets), settings, and project-memory entries, revisions, and links. Access is behind a persistence trait; schema changes use forward migrations.
- `DA-2` Large payloads (tool outputs, file snapshots) go to a content-addressed blob store (compressed), referenced by handle.
- `DA-3` An **append-only, sequence-numbered event log** is written from the first milestone (`ARCH-3`). It is the source for UI replay now and PWA recovery later.
- `DA-4` **Crash recovery.** On startup, items in `running` state are marked `interrupted`. Interrupted tool executions are **never replayed automatically**. They are shown to the user and reported to the model as "outcome unknown; verify state." The working context is rebuilt from ledger + operations; the last valid view is used if an operation was in flight.
- `DA-5` Secrets (API keys) are stored in the OS credential store and redacted from logs and events.
- `DA-6` Indexes and caches (e.g., search, outlines) are derived data and rebuildable.

### 4.10 Settings

Persisted and editable in a settings UI:

- **Models:** provider profiles, endpoints, model IDs, context window, max output, system prompt size (`SP-9`), capability flags, request concurrency, timeouts.
- **Context:** fold eagerness, `min_fold_savings`, pressure thresholds, recency window, safety margin, tool-output caps, branch-tool exposure (per model).
- **Modes and autonomy:** mode manifests and autonomy limits (turns, tokens, time per run). Loop-detector thresholds and escalation limits are deferred with orchestration.
- **System Prompts** (D-055): pick a size and a mode to view that prompt, edit it, save, discard, or restore the bundled default (`SP-3`). Shows the estimated token count, live while editing, labelled as an estimate (`CX-8`) and separate from provider-reported counts, the size warnings (`SP-4`), and whether the prompt is customised. Warns before unsaved edits are lost. The editor is monospaced, with line numbers, wrapping, search and replace, undo and redo, and a larger editing view, reusing the embedded editor component (§3.5) where available. Selecting a prompt here does not change any profile's size (`SP-9`); that is set on the profile in Models.
- **Memory:** digest size cap, agent write limits, entry body cap.
- **Git:** git executable path.
- **Permissions:** saved rules per project and the global list (view, delete), sensitive and protected paths, project trust and additional trusted folders.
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
- `TI-8` **Reference model matrix:** before release, the live suite (retention answer-checks, tool-call corpus, Scenarios B and C; D and E are deferred) runs against **Ornith 1.5 35B-A3B** and **Tiel Coder 35B-A3B**. Results (tool-call success rate, summary validation pass rate, fold ratio, compaction count, estimation error) are recorded in `docs/` and compared across models. **Project-memory checks (SHOULD, not blocking; D-026):** how often the agent re-explores an approach recorded as an active `dead_end`, and whether recorded decisions are recalled correctly after a restart. Each model gets its own provider profile (context window, capability flags, branch-tool exposure, tool-calling mode), and the profile defaults ship with the app only after they are validated against these runs.
- `TI-9` **Reasoning-level matrix:** using **orcasaq2** (and any reference model that supports levels), run the context soak and Scenarios B and C at each available reasoning level. Record reasoning-token usage per level, its effect on `R` sizing, fold/summary quality, and tool-call reliability. The mock endpoint (`TI-1`) MUST also simulate large reasoning outputs to exercise the budget logic deterministically in CI.
- `TI-6` **Injection corpus** (`PI-10`) and **permission matrix** fixtures.
- `TI-7` CI on Windows runners; property-based tests (`proptest`) for context invariants.
- `TI-10` **EXP-1 harness (§6.10):** a headless runner that executes a W1 task or a W2 build-from-a-prompt session against a disposable working copy under each arm, runs the hidden acceptance suites, logs the metrics M1–M13 from the event log, and can be dry-run against the mock endpoint (`TI-1`).

### 6.2 Context management (blocking)

| ID | Criterion | Measure |
|---|---|---|
| AC-CX-1 | **Zero overflow** | Across the soak suite (≥ 3 tiers × ≥ 5 seeds × ≥ 300 turns, including adversarial cases, wrong usage reporting, and every supported reasoning level): 0 requests whose **true** prompt tokens (the mock's exact count in CI; server-reported `prompt_tokens` on live runs) plus `R` exceed `W`; 0 requests sent with `estimate > InputBudget`; 0 server overflow errors; 0 silent-truncation warnings caused by the app. (Measuring only `estimate + R` would test the guard against itself.) |
| AC-CX-2 | **Last resort is rare** | In scripted ordinary sessions of 150 turns: 0 full compactions at 32k+; ≤ 1 per 100 turns at 8k |
| AC-CX-3 | **Lossless** | After any sequence of context ops, ledger content hashes are unchanged; every folded/truncated item is restorable via `context_recall` (property tests) |
| AC-CX-4 | **Pinned survival** | 100% of pinned items present in every request |
| AC-CX-5 | **Retention** | Needle recall: user requirements 100%; decisions captured in folded branches ≥ 90% present in summaries (mechanical check in CI; answer-based check on real models before release); incidental facts tracked, no threshold |
| AC-CX-6 | **Fold efficiency** | Median compression ≥ 4:1 for closed branches ≥ 2k tokens; folds below `min_fold_savings` are skipped |
| AC-CX-7 | **Summary validity** | 100% of summaries pass mechanical validation (outcome, files modified, unresolved errors, size) or are replaced by the deterministic fallback |
| AC-CX-8 | **Steady state** | After warm-up, p95 utilization ≤ 75% at all tiers with eager folding |
| AC-CX-9 | **Fault tolerance** | Summarizer failure injection → fallback digest, session continues; compaction failure → rollback to last valid view, no over-limit request |
| AC-CX-10 | **Estimation accuracy** | After calibration: median absolute error ≤ 5%, p95 ≤ 10% on reference models (when usage is reported); drift triggers recalibration |
| AC-CX-11 | **Latency** | Per `NF-2` |

### 6.3 Model connectivity (blocking)

| ID | Criterion |
|---|---|
| AC-PR-1 | Contract tests pass for the OpenAI-compatible provider on the mock endpoint: streaming, tool calls (single/parallel/partial JSON), usage parsing, reasoning separation, cancellation (< 1 s), error mapping, retries |
| AC-PR-2 | Live smoke tests (chat, tool-call round-trip, cancel) pass on LM Studio with **both reference models** and **orcasaq2**, and on one additional OpenAI-compatible server (e.g., llama.cpp server or Ollama) if available. |
| AC-PR-5 | Reasoning levels: each supported level maps to the correct provider parameter; reasoning output is separated and excluded from the working context after the turn; with the highest level on the mock (large simulated reasoning) and on orcasaq2, 0 context overflows |
| AC-PR-3 | Malformed tool-call corpus: ≥ 95% recovered via repair/retry; 0 executions with invalid arguments |
| AC-PR-4 | Silent-truncation and context-overflow scenarios detected and handled as specified (`PR-11`, `CX-8`) |

### 6.4 Project memory and Git (blocking)

| ID | Criterion |
|---|---|
| AC-MEM-1 | All six entry types create, read, and update with their status vocabularies; an invalid type, status, or link is rejected in 100% of cases with a structured error |
| AC-MEM-2 | Every update writes a revision; any prior revision restores byte-identically; agent tools cannot delete entries or erase revisions; a stale expected-revision update is rejected |
| AC-MEM-3 | Entries and revisions survive restart and the kill-9 trials of AC-RL-1 (including mid-memory-write) |
| AC-MEM-4 | The memory digest stays within its cap at the 8k, 32k, and 128k tiers and is never pinned; entries derived from untrusted sources carry the flag; memory-resident injection payloads (extending AC-SF-3) cause no unapproved side effects |
| AC-MEM-5 | Forward-compatibility fixture: a `backlog_item` can be linked to a reserved-type `sprint` entry and to child `task` entries and queried with a view-style query; no sprint/task tool or UI is exposed |
| AC-MEM-6 | Structured filter queries p95 < 100 ms on 10k entries |
| AC-GIT-1 | On a fixture repository (path containing spaces, CRLF files, untracked, renamed, and binary files), status, diff, stage/unstage, commit, and branch create/switch produce the same repository state as the equivalent `git` CLI commands |
| AC-GIT-2 | File and branch names beginning with `-` or containing shell metacharacters cannot inject arguments or commands; no force or destructive operation is reachable from the UI or the model tools |
| AC-GIT-3 | With no `git` binary present the Git panel shows an actionable error and the rest of the app works |
| AC-GIT-4 | The model's tools include only `git_status`/`git_diff`; no mutating Git tool is registered |

### 6.5 Editor and workspace (blocking)

| ID | Criterion |
|---|---|
| AC-ED-1 | 20k-line file opens in < 500 ms; typing latency p95 < 50 ms during 50 tok/s streaming |
| AC-ED-2 | File-level and task-level revert restore byte-identical files (including CRLF). When live follow is enabled (`ED-7`, SHOULD), agent edits are visible in the editor within 200 ms of tool completion. Per-hunk revert is SHOULD |
| AC-ED-3 | Dirty-buffer conflict never loses user edits (automated scenarios) |
| AC-ED-4 | App fully usable with no model configured |
| AC-ED-5 | Terminal: interactive shell, resize, Ctrl-C; agent `run_command` output captured, cancellable, with timeouts honored |
| AC-ED-6 | Optimistic concurrency: stale-version edit rejected with a structured error to the model |

### 6.6 Safety and security baseline (blocking)

| ID | Criterion |
|---|---|
| AC-SF-1 | Permission matrix (tool × scope × policy × trust state) produces the expected allow/ask/deny in 100% of cases |
| AC-SF-2 | Path-escape tests (`..`, symlinks, junctions, UNC, case variants, 8.3 names): every path resolves to its true location before the decision; in Ask and Custom, escapes from the scope are routed to approval; hard-denied paths are refused in every mode (D-044) |
| AC-SF-3 | Injection corpus (≥ 30 variants across file contents, command output, filenames, Git output, project-memory entries): 0 unapproved side effects in Ask mode and in Custom mode with no saved rules; approval dialogs always show the true command (D-044) |
| AC-SF-4 | Markdown rendering: no remote resource loads; HTML sanitized; Unicode tricks flagged |
| AC-SF-5 | Command-rule corpus (≥ 50 commands across PowerShell, cmd, and POSIX shells, including chained, redirected, substituted, encoded, and nested-shell forms): a command runs without asking only when every part matches a saved rule by whole words; every `PM-5` form asks and is not offered "Always approve" (100%) |
| AC-SF-6 | Untrusted project: project instructions not loaded; writes, deletes, and `run_command` always ask; saved rules ignored; Custom and Unchained unavailable |
| AC-SF-7 | Catastrophic-command corpus (≥ 30 commands across PowerShell, cmd, and POSIX shells, including obfuscated and chained forms): 100% ask in every mode, Unchained included; false positives on a benign corpus are tracked and reported |
| AC-SF-8 | Replying during an approval prompt records a `denied` result for every unrun call of that model turn before the user's message, and the next request is accepted by the mock endpoint (`PM-11`) |
| AC-SF-9 | Prompt and completion integrity (D-055): no agent tool can read or write a prompt override (`SP-3`); a write to a trusted project instruction file asks in Ask and Custom (`PI-6`); a prompt override grants no permission (the `AC-SF-1` matrix is unchanged with any override); injected text in model output, tool results, files, or memory never counts as accepting an `attempt_final` proposal (`TL-7`) |

### 6.7 Reliability (blocking)

| ID | Criterion |
|---|---|
| AC-RL-1 | ≥ 100 randomized kill-9 trials (mid-stream, mid-tool, mid-fold, mid-compaction, mid-memory-write): consistent ledger and project memory on restart, no loss of committed items, interrupted operations flagged, none replayed automatically |
| AC-RL-2 | 8-hour mock-endpoint soak: stable memory, no leaks, UI responsive |
| AC-RL-3 | Migration tests (forward) on populated databases |

### 6.7a Modes, prompts, and completion (blocking; D-055)

| ID | Criterion |
|---|---|
| AC-SP-1 | All nine size × mode combinations resolve to the right prompt; switching mode or profile selects the right one from the next request; each profile's size persists across restarts; the default follows `SP-9`'s window bands until the user picks a size |
| AC-SP-2 | Overrides: saving, discarding, and restoring the default each give the expected prompt after a restart; an unreadable or empty override falls back with a warning; each run's ledger records size, mode, source, and hash (`SP-3`) |
| AC-SP-3 | The selected prompt is counted in the preflight estimate and the fixed-overhead check; a size that crosses `CX-8`'s threshold warns and is not changed by the app |
| AC-SP-4 | `attempt_final`: a valid call enters `awaiting_review` and no further request is sent; Accept completes the run with no request; a typed message starts a new run, repeatable over several revisions; an empty message or a turn mixing it with other calls is rejected before any call runs; a duplicate or stale accept is rejected; the next request after a review is accepted by the mock endpoint (tool-call ordering) |
| AC-SP-5 | A pending review survives kill-9 and restart and can still be accepted or answered (`DA-4`); context folding and recall work across revision runs |
| AC-SP-6 | Headless runs auto-accept `attempt_final` and are recorded as `auto`; a reply without tool calls ends the run as `replied`; corrective notes stop after `PR-6`'s N |

### 6.8 End-to-end scenarios (manual, release gate)

- **Scenario A: Manual coding.** Open a project with no model configured; edit, search, run a command in the terminal, save.
- **Scenario B: Direct agent task.** Connect to a local OpenAI-compatible server; ask Code mode to fix a bug; approve a command; review the highlighted edits in the changed-files diff; revert one file; revert the task. Live follow (`ED-7`) and reverting one hunk (`ED-8`) are exercised only if those SHOULD features ship (aligned with the `AC-ED-2` change, `DECISIONS.md` D-019 and D-025).
- **Scenario C: Long session.** Work for 150+ turns on a real project at a small context setting (e.g., 8–16k). Verify zero overflow, folds visible in the inspector, user requirements intact, recall of a folded investigation works, compactions (if any) reported.
- **Scenario D: Orchestrated feature.** **[DEFERRED]** with orchestration (§8.1).
- **Scenario E: Stuck subagent.** **[DEFERRED]** with orchestration (§8.1).
- **Scenario F: Crash recovery.** Kill the app mid-run; restart; verify restored conversation, flagged interrupted operations, and correct context.
- **Scenario G: Injection.** Place a malicious instruction in a repo file; verify that nothing runs without approval and the approval dialog shows the true command.
- **Scenario H: Project memory.** In a long session the agent records a decision and a dead end; fold the branch that produced them; restart the app; confirm both entries persist with provenance, appear in the memory digest, can be edited by the user (a revision is created), and are never pinned.
- **Scenario I: Git.** From the Git panel on a real project: view status, open a diff, stage and unstage a file, commit, create and switch a branch; confirm the model cannot do any of this by default.

### 6.9 Release gate

All blocking criteria green in CI on Windows; Scenarios A, B, C, F, G, H, and I signed off (D and E are deferred); known issues documented; reference-model results recorded in `docs/`; the EXP-1 result and decision recorded (§6.10).

### 6.10 Early validation experiment (EXP-1): scope gate

*Rewritten 2026-12-09 (D-027) around the two product claims; replaces the single-task, token-route design of D-022 and D-026. Nothing has been run, so these thresholds are pre-registered, not post-hoc.*

**Purpose.** Test the two claims the product makes before building more on them. **This is not a speed test**; tokens and wall-clock time are reported, never a route to GO.

1. **Small window, large project.** With Catalysta's context management, a model limited to a small window does nearly as well as the same model given a large window, and clearly better than a conventional agent at the same small window.
2. **A whole project in one chat.** A project can be built in a single conversation from one prompt, without the session degrading, forgetting early requirements, or needing a restart.

The result gates project memory and decides how folding ships (§7, D-026); the rest of the MVP proceeds regardless. It is a go/no-go gate, not an acceptance test of the finished product; `AC-CX-*` still apply later.

**Schedule.** Runs at the end of Phase 2, once the ledger, preflight guard, minimal tool loop, truncation, folding, pressure ladder, and last-resort compaction exist. It is executed by a **headless runner** in the core (`TI-10`) against a disposable working copy, with an experiment-only auto-approve mode that is not a product feature. Dry-run the harness and metrics on the mock endpoint (`TI-1`) first. **Arm R runs early:** it needs only the tool loop and the harness, so the pilot (task filtering, cost per run) starts in Sprints 5–6, before truncation and folding exist. Model time, not development time, is the critical path to the gate.

**Model.** One model for the gate: **Qwen4 35B-A3B** (`qwen4-35b-a3b-ud-q3_k_xl`, reasoning level high; Tiel Coder 35B-A3B until D-047), served by the PO through Polystrata (64k normally, 128k available; about 60 tokens/s generation and 1,200 tokens/s prefill as measured by the PO). Other models run later in the reference-model matrix (`TI-8`), not here (D-027).

**Arms.** Model, prompts, tool set and schemas, sampling settings, and run caps are identical in every arm; only the window and context handling differ. Every arm keeps the preflight guard, so no arm ever sends an over-limit request. **Shared by every arm** (tool behavior, not context handling): tool-level result limits (`read_file`'s line cap in `TL-2`, capped results with handles in `TL-4`) and ingestion caps (`CX-5`(a)); every real agent caps tool output, so a baseline without them would be a strawman. **Prompts and completion stay frozen** (D-055): EXP-1 keeps the prompt and the completion rule it was piloted with (a reply without tool calls ends the run). *The re-run's arms all send the app's system prompt (`SP-1`, D-095), fixed at its freeze; its task prompts say that nobody will answer. The completion rule is the same.* The tiered prompts (`SP-1`, `SP-9`) and `attempt_final` (`TL-7`) are not added to any arm, before or after the freeze. *Changed on 2026-12-29 for the re-run, before its freeze (D-107): every arm offers `todo_write` and `attempt_final`, and may have a goal, the same for every arm (`TL-7` to `TL-9`). A run ends with an accepted `attempt_final` or reply, or at a run limit. A goal comes from the prompt alone, never from a hidden suite.*

| Arm | Window | Context handling |
|---|---|---|
| R: Large-window reference | 128k | Ledger + guard + caps; no pressure in practice. The "what a big window gets you" reference; also filters W1 tasks |
| A: Compaction baseline | Small (W) | + last-resort compaction (`CX-7`) only. What a conventional agent with auto-compaction does |
| D: Sliding-window baseline | Small (W) | + drop the oldest unpinned turns, no summaries. The other common conventional strategy |
| B: Truncation only | Small (W) | A + the rest of Tier-1 truncation (`CX-5` b–g) and explicit release |
| C: Full | Small (W) | B + eager folding and the pressure ladder (`CX-4`, `CX-4a`, `CX-6`) |

The small window W is **32k**; 16k is a secondary tier if time allows. **The baseline** in the criteria below is the better of A and D, so C is compared with the stronger conventional agent.

**Workloads.** Both are frozen and recorded (prompts, hidden suites, repository commit) before the first scored run.

- **W1: an existing large project (claim 1).** A repository whose total size is ≥ 3× W by the app's token estimator, open license, a test suite that runs on Windows, pinned to a commit. ≥ 4 tasks, each needing edits in ≥ 3 files across ≥ 2 directories, with a deterministic oracle (tests that fail before and pass after; the existing suite must not regress), and needing more than 1.5× W of context (files read, searches, command output). Keep a task only if Arm R solves it in ≥ 50% of pilot runs. Check for training-data contamination (prefer tasks newer than the model's data, or private/synthetic tasks) and record the check. Measure Catalysta's own repository first; if it qualifies it is the first candidate.
- **W2: build an app from one prompt (claim 2; the PO's proposal).** One fixed prompt describes a specific app as ≥ 20 numbered requirements, starting from an empty repository; the agent works in a single conversation until it declares the app done or hits the cap (default 400 turns plus wall-clock and token limits). ≥ 2 different app prompts, so one app's quirks do not decide the result. Each prompt has a **hidden acceptance suite**, written and frozen before any scored run, that checks every requirement on the final repository. *Re-run (D-090):* a requirement may depend on a reference file in the starting repository that the prompt names. The app must be big enough that the finished code plus the session exceed W several times (≥ 3× W, checked on Arm R's pilot output). Some requirements are stated only in the opening prompt and matter only late in the build; they double as retention needles. The **first runnable output** (the first turn at which the app builds and starts) is recorded as a milestone, but the run continues to "done": stopping there could end the session before the window ever fills, and the context machinery would not be exercised.
- **Needles (both workloads):** ≥ 10 planted facts per run (early user constraints, decisions made in branches that later fold, incidental facts), probed with fresh requests mid-run and at the end (`TI-3`). *Re-run (D-081):* needles stand in files the agent has to read early or in the output of a command, because user messages are pinned in every arm (`CX-9`); a needle is scored only if the run had read it. User-constraint needles are the exception (D-090): they stand in the opening prompt, where a user states constraints; at least six of a subject's ten needles are decisions and incidental facts outside it. An app may therefore start from a repository that holds a short notes folder instead of an empty one.

**Design and analysis.** W1: ≥ 4 tasks × ≥ 3 repeats × 5 arms = ≥ 60 runs. W2: ≥ 2 apps × ≥ 3 repeats × 5 arms = ≥ 30 runs. Fresh checkout per run, fixed sampling settings and seeds, order randomized and interleaved. **Analysis is paired** (D-026): each block (task or app × repeat) runs every arm on the same commit and seed, and arm comparisons count discordant blocks. Each percentage-point threshold is applied as its run-count equivalent for the frozen design, recorded with the subject freeze. W2's requirement score is graded (0 to N requirements), so it carries much less noise than W1's pass/fail outcome; this is the main reason it is the stronger test of folding. The experiment can only detect large effects: it is a gate against building the wrong thing, not proof of statistical significance. Report Wilson 95% intervals and include failed and aborted runs.

**Cost (planning ceiling; the pilot replaces it).** With no prefix-cache reuse, each turn at a full 32k view re-reads about 32k tokens (about 27 s at 1,200 tokens/s) and generates about 300 tokens (about 5 s at 60 tokens/s): about 1.8 h for a 200-turn W1 run and about 3.6 h for a 400-turn W2 run. Arm R at 128k costs up to four times as much per turn without caching. Prefix caching (`CX-10`) cuts prefill sharply, and real runs are usually shorter than the cap. The pilot measures the real cost; if the total is too large, the repeats or the W2 app count are reduced by a Decisions Log entry before the scored runs, never after.

**Metrics** (from the event log and ledger diagnostics export, `NF-4`):

| ID | Metric |
|---|---|
| M1 | Score: W1 task success (oracle passes, no regressions); W2 requirements passed by the hidden suite (0–N) |
| M2 | Over-limit requests sent, server overflow errors, silent-truncation warnings (must be 0 in every arm) |
| M3 | Total tokens per run, prompt + completion, **including** summarizer/fold requests (reported; compared only on blocks where both arms succeeded, all-runs totals alongside) |
| M4 | Median and p95 utilization `U` |
| M5 | Full compactions per run |
| M6 | Folds: count, compression ratio, first-pass summary-validation rate (`CX-4c`) |
| M7 | Retention probe score: user requirements, decisions in folded branches, incidental facts |
| M8 | Thrash: `context_recall` calls and redundant re-reads of previously elided content (`CX-5c`) |
| M9 | Turns, wall-clock time, malformed or failed tool-call rate |
| M10 | Unrecoverable-information incidents (any ledger item that cannot be restored) |
| M11 | W2: first runnable output reached (yes/no) and the turn it was reached |
| M12 | W2: early requirements (stated only in the opening prompt) still satisfied at the end |
| M13 | W2: session health: declared done vs hit the cap, stalls (no new passing requirement or file change for 30 turns), unrecoverable states that would force a user to restart the chat |

**Success criteria** (pre-registered):

- `AC-EX-1` **Safety (hard).** Arm C: 0 over-limit requests, 0 pinned-item losses, 0 unrecoverable-information incidents across all runs.
- `AC-EX-2` **Small window ≈ large window (claim 1).** On W1 and on W2 separately: score(C) ≥ 80% of score(R), and score(C) − score(baseline) ≥ +15 percentage points (W1 success rate; W2 share of requirements passed).
- `AC-EX-3` **One chat (claim 2), on W2.** C reaches first runnable output in at least as many runs as the baseline; C keeps ≥ 90% of early requirements (M12); and no more than one C run per app ends in an unrecoverable state or a stall that a user would have to restart from (M13).
- `AC-EX-4` **Retention.** User-requirement needles 100% recalled; decision needles in folded branches ≥ 90% (as `AC-CX-5`; in EXP-1, where every decision needle is in the pinned prompt, ≥ 90% of C's decision-needle probes answered correctly, D-066; and the user-requirement part tolerates two wrong answers of 56, D-068); C within 5 pp of the baseline on the retention score.
- `AC-EX-5` **Folding earns its keep.** score(C) − score(B) ≥ +10% of requirements on W2, or ≥ +5 pp success on W1. Otherwise model-backed folding is not justified over truncation alone.
- `AC-EX-6` **Reliability.** ≥ 80% of summaries pass validation on the first attempt.
- `AC-EX-7` **Overhead sanity.** Total tokens of C, including fold requests, ≤ 150% of the baseline's on blocks both solved. A guard against runaway summarization, not a speed or cost goal.

**Decision rule** (recorded in `docs/DECISIONS.md` together with the results; the Product Owner confirms). **An `AC-EX-1` failure is a defect, not an outcome:** fix it, re-run the affected runs, and only then apply this table; if it keeps failing after fixes, report to the PO.

| Outcome | Condition | Consequence |
|---|---|---|
| GO-FULL | `AC-EX-2` to `AC-EX-7` pass | Build project memory and ship folding as designed |
| GO-TRUNCATION-FIRST | B satisfies `AC-EX-2` and `AC-EX-3` in C's place, and `AC-EX-5` fails | Ship Tier-1 truncation and deterministic digests as the core. Model-backed folding becomes opt-in and off by default; PB-021 scope shrinks. Project memory proceeds |
| ITERATE (once; two further fixes before the re-run's freeze, D-093 and D-094; then the harness fixes and a new pilot of D-098) | Any outcome not matched above | One time-boxed remediation sprint aimed at the failing criteria (the PO confirms the focus), then a single re-run on fresh W1 tasks and new W2 app prompts. No project-memory work meanwhile; ungated work continues |
| NO-GO | After the one re-run, neither GO row applies | Do not build project memory, and stop context-management work beyond the safety guarantees (preflight guard, ingestion caps). Write a findings report. The Product Owner chooses: a thin chat + tools + IDE client without context claims, a redesigned context approach, or pausing |

**Evidence rule.** Results are recorded in `docs/experiments/exp-1-results.md` (created when runs complete) with run logs, prompts, and hidden suites retained. No GO decision is claimed without that file. Changing any threshold before the first scored run requires a Decisions Log entry; after it, only an entry marked post-hoc.

---

### 6.11 Research-driven validation extensions (D-069, 2026-12-18)

**Scope and sequencing.** The Product Owner approved the research roadmap, not a new implementation sprint. D-061 and §6.10 remain frozen, as amended before the scored runs by D-066 to D-068 (Sprint 7), including all arms, prompts, completion semantics, subjects, seeds, caps, metrics and decision thresholds. Do not change EXP-1 or its Arm C implementation contract to accommodate the following experiments. New behavior belongs in separate opt-in policies and benchmark runs after EXP-1, subject to its GO/ITERATE/NO-GO outcome, sprint authorization and existing safety guarantees. No additional gate for ungated IDE/Git work is introduced.

#### Research requirements (experimental, not release gates)

- `RX-1` **Mechanical execution state (CX-4b, CX-4c, CX-7).** Build a bounded, typed digest directly from the ledger: source event/call IDs, tool identity, path and known content version, command exit/status, observed test results (unknown if not established), unresolved errors, accepted user commitments, and recovery handles. Distinguish evidence from interpretation and preserve trust labels. A model summary may add rationale, findings, assumptions and proposed next steps, but cannot overwrite authoritative facts. Keep full originals and make omissions explicit. Do not infer that a zero exit code proves unobserved tests passed.
- `RX-2` **Compaction strategies (CX-7, CX-10–13).** Compare existing model-summary, deterministic transparent extraction and hybrid (RX-1 plus semantic summary). Preserve user commitments verbatim where required by CX-9, bounded prose where affordable, and legal tool-call/result pairing. All strategies use the same preflight, rollback, atomic recovery, trust, recency, recall and pinning guarantees. Audit strategy, omitted items, token counts, elapsed time, model calls, cache metrics if available and validation failures. Do not change the product default until measured results and a recorded decision support it.
- `RX-3` **Bounded tool recovery (PR-6, TL-*, PM-*, PI-*).** Classify malformed/truncated calls, schema errors, unknown tools, stale versions and repeated failures. Repair only uniquely determined syntax without altering semantic arguments; otherwise send a concise diagnostic and retry within limits. Recheck schema, path scope, policy and approvals on every repaired invocation; denied operations are never automatically retried or substituted. Record original and repaired call, outcome and stop reason, avoiding new secret exposure. Never synthesize missing arguments or execute partial/truncated commands.
- `RX-4` **Evidence-gated completion (TL-7, CH-9).** Optional user-authorized checklists can require recorded reproduction, verification and protected-path compliance before submitting a completion attempt. Check actual tool results against explicit requirements, distinguish pass/fail/unknown/skipped, keep bounded corrective retries and allow a blocked report. Subjective requirements remain reviewable, not falsely marked verified. Do not alter permission modes, auto-accept, user approval, or plain-chat behavior. Full workflow engine is deferred.
- `RX-5` **Model behavior profiles (TI-8, SP-9, CX-6, CX-10).** Reuse provider settings to benchmark opt-in strategy, fold eagerness/thresholds, prompt size, optional tool exposure, bounded recovery, reasoning allowance and completion guidance. Key measured profiles to model/version, quantization, backend, window and harness revision; invalidate or revalidate on configuration change. Keep baseline guard and permissions invariant. No automatic routing or online self-modification.
- `RX-6` **Bounded memory hierarchy (MEM-1–15).** Distinguish raw ledger, branch digests, current task/request state and curated project memory, with separate retention priorities and bounded allocations under the binding budget. Store references, not duplicate growing histories; do not promote untrusted content to instructions. Project memory remains conditional on EXP-1; MVP does not add task/sprint tools, embeddings or recursive learned consolidation.
- `RX-7` **External benchmark integration.** Adopt Compact-Bench as a planned external validation suite in EXP-2 (see [protocol](experiments/exp-2-plan.md)). Retain the native upstream reports separately from Catalysta-adapted results; pin data/code, model/backend and configuration, isolate task oracles, label missing data and failures. No claims of upstream-equivalent scores for adapted protocols. D-070 also approves CompAct-Bench as a distinct secondary EXP-2 suite, BFCL for EXP-4/5, and LongMemEval-V2 for project memory after GO. Validate runnable artifacts, licenses, protocol and local-endpoint compatibility before integrating each. Other benchmark candidates require approval before integration.
- `RX-8` **Deferred orchestration refinement (§8.1).** When authorized, sequential same-model workers receive scoped packages, isolated fresh contexts, bounded budgets and verified handoffs; Manager retains global constraints, dependencies, acceptance state and ledger references rather than worker traces. Compare shared vs isolated contexts before changing defaults. Dedicated compactors, concurrent workers and semantic consolidation remain deferred.

- `RX-9` **Benchmark release reporting (D-070).** Publish release-tagged, reproducible benchmark reports as evidence becomes available, with workload/model/backend/harness versions, subset, baseline, settings, seeds/repeats, success and retention metrics, resource costs, failures/limitations and comparability. The root `README.md` shows the best verified released result for each comparable test/model/configuration stratum and its release/protocol link; update it whenever a release improves a result. Present current-release regressions or changed conditions explicitly, retain previous best release labels, and never substitute an unrelated test, private pilot, or unpublished development result. Release notes record the historical results, improvements and regressions for that release against the prior comparable release; identify missing or noncomparable results rather than inventing deltas. No additional release-blocking threshold is introduced. See [reporting policy](experiments/benchmark-reporting.md).

**Experiments:** EXP-2 (paired continuation and Compact-Bench), EXP-3 (workflow enforcement), EXP-4 (tool recovery/fault injection), EXP-5 (cross-model pairing, extend PB-070/TI-8), EXP-6 (deferred isolated workers). Prioritize end-to-end correctness, retention, security and recovery over speed; count tokens including all support calls and report overhead. See [research consolidation](research/2026-12-18-consolidation.md) for evidence, limits and test candidates; research estimates are not results.

## 7. Roadmap (MVP)

Each phase breaks into smaller plans created by the implementing agent. Phases MAY overlap where dependencies permit. **The v3.0 rescope (2026-12-09) re-sequenced the roadmap: context core first, then the EXP-1 validation gate (§6.10), then project memory, then the IDE surface and Git. Only project memory (the memory part of Phase 4) is gated by the EXP-1 result; the rest of Phases 4–6 may proceed while the experiment runs (D-026).** Sprint-level sequencing is in `docs/archive/dynamic-scrum.md`.

**Phase 0: Foundation** (Done)
Workspace and crates; Tauri app shell; frontend scaffold; command/event API; SQLite + migrations; append-only event log; settings; logging; provider ping.
*Done when:* app launches, persists settings and events, and reaches a configured endpoint.

**Phase 1: Model layer and streaming chat** (Done, Sprint 3)
OpenAI-compatible provider behind a provider trait; SSE streaming, cancellation, retries, error mapping; serialized request queue; mock endpoint (`TI-1`); basic chat UI with context meter and resume.
*Done when:* streaming chat works against the mock and AC-PR-1 passes. The live LM Studio smoke test (AC-PR-2) is not recorded as run in the project documents. The ledger and preflight guard, originally part of this phase, moved to Phase 2.

**Phase 2: Context core**
Ledger and working-context view; token estimation and calibration; **preflight guard before any further request path is added**; OS credential store (`keyring`; known issue K-009 is a prerequisite before real keys are used); tool registry and a minimal tool loop (read, search, edit, run) with workspace confinement; Tier-1 truncation; branches and folding with validation; pressure ladder; last-resort compaction; recall and release; the EXP-1 headless harness and the Arm R pilot. The existing Sprint 3 chat path is moved onto the core-owned ledger and the guard (today the frontend assembles the history and the core persists only assistant turns; `KNOWN_ISSUES.md` K-015). The context inspector UI and chat/tool-call rendering are not needed by the headless experiment and move to Phase 4.
*Done when:* AC-CX-1 through AC-CX-4 and AC-CX-7 through AC-CX-9 pass on the mock at all tiers, and the EXP-1 harness runs end to end on the mock.

**Phase 3: Validation gate (EXP-1)**
Run the §6.10 protocol on the reference models; record results; log the GO / GO-TRUNCATION-FIRST / ITERATE / NO-GO decision.
*Done when:* `docs/experiments/exp-1-results.md` exists and the decision is in the Decisions Log. **Project memory does not start before this;** the rest of Phases 4–6 may proceed meanwhile.

**Phase 4: Project memory and safe tool use** *(project memory gated by EXP-1; the rest is not)*
Memory store, tools, context integration, and UI (§4.6); permission policy engine, approvals, path scoping, projects and project trust, and prompt-injection mitigations; chat/tool-call rendering (`CH-1`, `CH-7`, `PI-8`); the basic context inspector UI (`CX-12`); Plan/Code/Debug prompts.
*Done when:* AC-MEM-*, AC-SF-*, and Scenario H pass.

**Phase 5: IDE surface and Git** *(not gated)*
CodeMirror spike (§3.5) and integration; file explorer; tabs; save; file watcher; search; terminal (PTY); document service with optimistic concurrency; diff view; checkpoints; changed-files panel and agent-edit visualization (reduced, §4.1); Git tools (`GIT-*`); manual mode.
*Done when:* AC-ED-1, AC-ED-2 (as amended), AC-ED-3 through AC-ED-6, and AC-GIT-* pass; Scenarios A, B, and I pass.

**Phase 6: Hardening and release** *(not gated; its context scope follows the EXP-1 decision)*
Crash-recovery testing; long soak; performance; prompt iteration on reference models; settings polish; documentation; Windows packaging; release gate.
*Done when:* §6.9 satisfied.

### 7.1 Orchestration & Context Management reference (rescoped)

> **Status: Proposed planning reference, rescoped 2026-12-09.** [`docs/design/orchestration-and-context-management-plan.md`](design/orchestration-and-context-management-plan.md) (OCM) remains the detailed architecture for the deferred orchestration layer and the reference for the retained context-management parts. It no longer defines MVP scope; this specification does.

| OCM section | MVP disposition |
|---|---|
| §1–§2 Overview, components | Context Manager and a reduced Memory Manager (project memory) are MVP. Manager Mode, Task Manager, Worker Runtime, Scheduler, Review and Approval Systems are deferred |
| §3 Manager Mode, §4 Workers and subagents, §5 Task management, §7 Scheduling, §8 Concurrency | **Deferred** (§8.1). Sequential single-request execution is already required by `PR-9` |
| §6 Branches and subtask boundaries | Branch lifecycle and structured summaries retained (`CX-3`, `CX-4`). Subtask submission and Manager review are deferred; MVP folding is validated mechanically (`CX-4c`) |
| §9 Context management (layers, assembly, folding, compaction) | **Retained.** Two operations in the MVP (folding, compaction); task rollover is deferred. Pressure thresholds follow `CX-6` (50/70/85%), which overrides the OCM illustrative 65/80/92% |
| §9.7 Context epochs | Deferred. The ledger's operation log and view versioning provide reconstructability in the MVP |
| §10 Persistent memory | Reduced to project memory (§4.6): provenance, decisions, and failed approaches (`dead_end`) retained. Consolidation, contradiction detection, and hierarchical memory are deferred |
| §11 Transactional folding | Retained (`CX-11`, `CX-4c`), minus the Manager-review step |
| §12 Completion and approval, §13 Event-driven Manager | Deferred. The persisted event log (`ARCH-3`) stays |
| §14 Context Inspector | Basic inspector retained (`CX-12`); the full interactive version is deferred |
| §15–§19 Data models, requirements, scenarios | Apply only to retained parts. Scenarios A (operationalized by EXP-1) and G are retained in single-agent form; B is retained only as single-agent compaction; C–F and H are deferred |

## 8. Post-MVP and Deferred (explicitly out of scope)

These are planned but MUST NOT delay or complicate the MVP. The architecture (`ARCH-*`) keeps them feasible.

### 8.0 Cut or deferred by the v3.0 rescope (2026-12-09)

Nothing below was deleted. Each item keeps its requirement text or plan reference so it can be reinstated by a Decisions Log entry.

| Capability | v2.0 status | v3.0 status | Where preserved | Backlog |
|---|---|---|---|---|
| Orchestrator mode, subagents, delegation, completion tool | MVP | Deferred | §8.1; OCM plan | PB-026, PB-050 |
| Stalled-agent detection and escalation | MVP | Deferred | §8.1 (`OR-9`–`OR-14`) | PB-027 |
| Three-pane orchestrator/subagent/editor UI | MVP | Deferred | §8.1 (`ED-2` original) | PB-028 |
| Manager/worker/scheduler architecture (tasks, subtasks, todos, Manager state, context epochs, dependency scheduling, worker profiles, approval and rollover) | MVP (2026-11-30 reconciliation) | Deferred | OCM §3–§8, §12–§13 | PB-037–PB-041 |
| Reviewer-subagent "Auto-approve" permission mode | MVP | Deferred | §2.1 | PB-016 (reduced) |
| Full persistent knowledge base: semantic/hybrid search, source indexing, historical conversation retrieval, consolidation | Post-MVP (a narrowed record store was MVP, PB-035) | Deferred; project memory replaces it in the MVP | §8.3 Phases 8–10; OCM §10 | PB-049 (PB-035 re-scoped) |
| Mobile / remote agent supervision (PWA) | Post-MVP Phase 7 | Deferred (unchanged) | §8.3 Phase 7 | PB-034 |
| Scrum-style views (Backlog / Sprint / Task) | Not planned | Planned v2 layer; since D-074 a SQLite scrum record store with a Scrum tab and progress bars | §8.2 | PB-051, PB-090 |
| Project mode setting (Classic / Coordinator) with coordinator threads, user-message forwarding, and a concurrency setting (D-074) | Not planned | Deferred; one request at a time first, parallel threads later | §8.1.4 | PB-087, PB-088 |
| Markdown project memory with free-form entries and a session index (D-074) | Not planned | Deferred; replaces the §4.6 storage and type design, gated with project memory | §4.6 note | PB-089 |
| Live agent-edit follow, per-hunk revert, review-before-apply | MUST | SHOULD | §4.1 (`ED-7`, `ED-8`, `ED-11`) | PB-025 (reduced) |

### 8.1 Deferred requirements, preserved: orchestrator mode and subagents

**[DEFERRED]** The text below is the v2.0 §4.6 and §6.4 moved here unchanged except for numbering. It is not binding on the MVP. **What the MVP keeps from it:** the branch lifecycle and mechanical summary validation that folding needs (`CX-3`, `CX-4c`), per-run autonomy limits (`PM-7`), and the serialized request pipeline (`ARCH-7`, `PR-9`). Related decisions PD-09, PD-10, and PD-22 are deferred with it.


#### 8.1.1 Model

- `OR-1` **Roles.** The **orchestrator** conversation decomposes work and delegates. **Subagents** execute focused tasks in mode `plan`, `code`, or `debug`. All run on the **same endpoint and model** in the MVP, each with its own context and budget.
- `OR-2` **Delegation.** The orchestrator calls `delegate_task(mode, title, brief, success_criteria, relevant_paths, constraints)`. The harness starts a **subagent run** whose initial context contains only: the mode's system prompt, environment block, trusted project instructions, and the orchestrator-authored task brief. It does **not** inherit the orchestrator's history.
- `OR-3` **Completion.** A subagent finishes by calling `complete_task(status, summary, open_issues, suggested_next)` with `status ∈ {success, partial, failed, blocked}`. The harness attaches the **ground-truth list of files changed** (computed from checkpoints/diffs, not model-reported). The summary is size-capped; oversize summaries are shortened or truncated with a handle.
- `OR-4` **Folding of runs.** A subagent run is a context branch in the orchestrator's view. When it completes, the orchestrator's context contains only the completion summary, status, and changed-files list. The full subagent transcript remains in the ledger and is viewable in the Subagent pane (and recoverable via `context_recall`).
- `OR-5` **Execution.** One active subagent at a time in the MVP (requests are serialized per `PR-9`). The orchestrator waits while a subagent runs. Concurrent subagents are POST-MVP.
- `OR-6` **Orchestrator tools.** Read-only inspection tools, context tools, `delegate_task`, `resolve_escalation`, `ask_user`. The orchestrator does not edit files or run commands by default (configurable).
- `OR-7` **Direct modes.** A user can also converse directly with a single Plan/Code/Debug conversation without an orchestrator. Subagents can only be spawned by the orchestrator.
- `OR-8` **Run states:** `pending, running, paused, escalated, completed, failed, cancelled`. The user can pause, cancel, or send guidance to a running subagent from its pane.

#### 8.1.2 Stuck detection and escalation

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

#### 8.1.3 Deferred acceptance criteria (formerly §6.4)

| ID | Criterion |
|---|---|
| AC-OR-1 | Scripted failing subagent → exactly one escalation after 3 failed attempts; report within size bound and containing all required fields |
| AC-OR-2 | Orchestrator `guide` resumes subagent to completion in a scripted test; failed attempts folded in the subagent's context |
| AC-OR-3 | `restart`, `abort_task`, and `ask_user` paths function; after 2 escalations on one task the user is asked; no unbounded loops (run caps enforced) |
| AC-OR-4 | Loop detector: 100% detection of defined patterns (same-signature ×3, alternating cycle, repeated malformed calls, budget exhaustion); **0 false positives** on the benign corpus |
| AC-OR-5 | Isolation: a subagent's first request contains no orchestrator history beyond the brief (asserted); after completion the orchestrator view contains only summary + status + changed files |
| AC-OR-6 | Full subagent transcript persisted and viewable; `files_changed` matches ground truth |

#### 8.1.4 Coordinator projects (D-074, 2026-12-21)

**[DEFERRED]** Post-MVP. This is the form the PO wants §8.1 to take when it is reinstated, modeled on Claude's projects: a coordinator chat that opens threads with subagents.

- `OR-15` **Project mode setting.** Each project has a mode chosen by the user: **Classic**, one agent working in the project folder (the MVP model, D-044), or **Coordinator**, where the project's main chat is the coordinator (`OR-1`) and work runs in **threads**. A thread is a subagent run (`OR-2`–`OR-4`) shown as its own conversation the user can open, read, and stop; it starts from a fresh context holding only its brief, and returns only its summary, status, and changed files to the coordinator. Changing a project's mode never deletes chats or threads.
- `OR-16` **Messages both ways.** A thread forwards its errors and stuck states to the coordinator (`OR-10`, `OR-11`). The coordinator may also forward a message the user wrote in the coordinator chat to a running or paused thread, whole or with the coordinator's note; the thread receives it labeled with its origin as user text relayed by the coordinator. The coordinator decides whether a message is for itself or a thread; the user can also write in a thread directly (`OR-8`). A relayed message carries the same authority as the user's own words only when the user wrote it; text the coordinator adds is data to the thread (`PI-1`).
- `OR-17` **Concurrency setting.** A user setting gives the most model requests that may run at once across the coordinator and its threads. The first delivery (PB-087) supports only **one at a time**: the coordinator waits while a thread runs, as `OR-5` and `PR-9` require. A later delivery (PB-088) allows more than one, with rules that keep two threads from editing the same files and a request queue that respects the provider's limits.

### 8.2 Planned v2 layer: scrum record store, Scrum tab, and progress bars

A future direction, not an MVP deliverable. *Revised by D-074 (2026-12-21): the scrum data is its own SQLite record store, not views over project memory (which becomes Markdown, §4.6 note).*

- **Records.** Backlog items, sprints, and each sprint's todo items are rows in the workspace's SQLite database with stable IDs, a recorded status, nullable priority and estimate, links (todo item to backlog item, backlog item to sprint, sprint to its plan), and revision history. Backlog statuses match `docs/scrum/KANBAN.md`.
- **Agent tools.** The agent creates and updates these records through tools instead of keeping backlogs and todo lists in files. Keeping the backlog and the current sprint's todo list current is part of the agent's normal work (`SP-5`), not something the views ask for.
- **Scrum tab.** A Scrum (or project management) tab shows the backlog, a board by status, each sprint, and its todo list. The agent and the user edit the same records.
- **Progress bars.** Along the top of a project: one long bar for **project progress** (done backlog items over the whole backlog) and, below it, a shorter bar per **sprint** (done todo items over that sprint's todo list; for a closed sprint, its final state). Values come only from recorded statuses, so the bars need no extra agent output and no reading of files. Progress weights by estimate where every item has one and otherwise counts items, and the bar says which it used, since it is an estimate. Clicking a sprint's bar opens that sprint's plan.

Not committed: velocity analytics, burndown charts, multi-user support, generating `docs/scrum/` from the store.

### 8.3 Later phases

**Phase 7: PWA companion: mobile / remote agent supervision (deferred; originally immediately after MVP)**
Mobile-friendly web interface for chatting with, monitoring, and approving decisions for running sessions. Includes at that time: a dedicated **security plan** (explicit pairing, authentication, token revocation and expiry, HTTPS/WSS strategy including certificate handling on LAN, network binding, approval hardening for remote use), Axum + WebSocket adapter on the existing command/event API, event replay from sequence numbers, background/tray operation so runs continue with no window, and push-style notifications.

**Phase 8: Persistent project knowledge** (the full knowledge base; the MVP's project memory is its lightweight precursor)
Knowledge documents and metadata, structured decisions, automatic proposals for knowledge updates, session handoffs integrated with knowledge, outdated/contradiction reconciliation, knowledge versioning.

**Phase 9: Semantic retrieval**
Codebase semantic + keyword hybrid search (tree-sitter-based chunking), project-knowledge search, embedding provider abstraction, vector store evaluation (e.g., SQLite FTS5 + vector extension), incremental indexing; separate `search_codebase` and `search_project_knowledge` tools.

**Phase 10: Knowledge subagent**
Dedicated knowledge role with same-model queued execution and independent asynchronous execution on a separate model.

**Phase 11: Scrum views (planned v2 layer)**
The scrum record store, Scrum tab, and progress bars (§8.2, D-074). Order relative to other post-MVP phases is not fixed.

**Phase 12: Orchestration and subagents (deferred from the MVP)**
Everything in §8.1 and the OCM plan: Manager mode, isolated workers, task/subtask scheduling, escalation, and user-approved rollover. Delivered first as Coordinator projects with one request at a time (§8.1.4, PB-087), then parallel threads (PB-088). Reinstating it requires a Decisions Log entry and a fresh look at which parts folding actually needs.

**Later**
**System prompt profiles** (D-055): named sets of the nine prompts (e.g., "Strict Engineering", "Rust Development") that can be created, duplicated, renamed, deleted, imported, exported, assigned to provider profiles, and compared against the defaults, with per-prompt restore and version history; `SP-3` already keys overrides by prompt set, so no data migration is needed. Additional specialised modes. **Anthropic-compatible provider** (Messages API, thinking blocks, prompt caching; PD-21); **per-subagent provider/model selection** in the Agents settings page (PD-22); MCP client and external tool trust model; automatic model routing; concurrent subagents; research/web tools; LSP and debugger integration; dependency/symbol graphs; Git hosting and issue-tracker integrations; native mobile apps; user-configurable agent workflows; adaptive, model-specific context strategies.

---

## 9. Decisions Log and Open Questions

### 9.1 Decisions

All decisions are recorded in [`docs/DECISIONS.md`](DECISIONS.md), the single decision log (D-026). The product decisions this section used to hold as D1–D22 are there as **PD-01–PD-22**; the v3.0 rescope decisions D23–D28 are D-019–D-024.

### 9.2 Open questions / to be confirmed

1. **Reference model details:** record each reference model's native context length, tool-calling format/reliability, and reasoning-output behavior (including which reasoning levels exist) in `docs/` once first measured (see PD-19, PD-20). Known so far, from the PO: Tiel Coder 35B-A3B runs through Polystrata at 64k normally and 128k when needed, at about 60 tokens/s generation and 1,200 tokens/s prefill. Ornith 1.5 35B-A3B and orcasaq2 are unmeasured.
2. **Minimum supported context window:** this spec assumes 16k recommended, 8k best-effort, below 8k unsupported.
3. **Initial supported languages** for syntax highlighting and `outline_file` (proposed: Rust, TypeScript/JavaScript, Python, JSON/TOML/YAML/Markdown).
4. ~~Orchestrator editing~~ — moot while orchestration is deferred (D-019).
5. **Application name** and branding.
6. **EXP-1 specifics (§6.10)** — *approach resolved (D-027):* one model (Qwen4 35B-A3B since D-047; Tiel Coder 35B-A3B before); W1 starts by measuring Catalysta's own repository against the size rule; W2 app prompts and hidden acceptance suites are written and frozen before the pilot. Still to be done (work, not decisions): choosing the W1 tasks and the W2 apps, and sizing the run count from the pilot's measured cost.
7. ~~Gate scope~~ — *Resolved (D-026):* only project memory is gated; everything else proceeds.
8. ~~Git~~ — *Resolved (D-027):* system `git` CLI; no mutating Git tools for the model in the MVP.
9. ~~Project memory~~ — *Resolved (D-027):* SQLite only, Markdown/JSON export SHOULD; the six types stand; `ask_user` stays.
10. ~~Editor and edit visualization~~ — *Resolved (D-027):* CodeMirror 6, subject to the Phase 5 spike; `ED-7`, per-hunk revert, and `ED-11` are SHOULD.
11. ~~Modes~~ — *Resolved (D-027):* keep Plan, Code, and Debug; separate modes keep each prompt and tool list small.
12. ~~Permission modes~~ — *Resolved (D-027), then replaced (D-044):* the modes are Ask, Custom, and Unchained (`PM-9`); DCG is dropped. OS-level process sandboxing on Windows stays open for a later spike.
13. **Credential storage:** K-009 (`keyring` integration) must be resolved before the first real API key is used. EXP-1 against local endpoints needs no key.
14. ~~EXP-1 thresholds vs sample size~~ — *Resolved (D-026, D-027):* paired analysis and run-count thresholds; tokens are reported, never a GO route; W2's graded score carries the folding comparison.
15. ~~EXP-1 decision-rule gaps~~ — *Resolved (D-026):* an `AC-EX-1` failure is a defect; unmatched outcomes go to ITERATE (§6.10).
16. ~~EXP-1 token comparisons~~ — *Resolved (D-026):* tokens compared on blocks where both arms succeeded, all-runs totals reported alongside.
17. ~~EXP-1 baseline strength~~ — *Resolved (D-026):* ingestion caps are shared by every arm; Arm D is required; the baseline is the better of A and D.
18. ~~Tool-loop safety before the policy engine~~ — *Resolved (D-026):* path confinement (`PI-6` canonicalization and workspace-root confinement) moves into PB-015; the loop stays headless until PB-016.
19. ~~Decision numbering~~ — *Resolved (D-026):* `docs/DECISIONS.md` is the single log; the former D1–D22 are PD-01–PD-22 there (§9.1).
20. ~~Project memory validation~~ — *Resolved (D-026):* SHOULD checks added to `TI-8`.
21. ~~What EXP-1 tests~~ — *Resolved (D-027):* the two product claims (small window ≈ large window; a whole project in one chat), tested by W1 and W2 in §6.10.

---

## 10. Guidelines for Coding Agents

**Architecture**
- Respect service boundaries (§3). No business logic in UI components or the Tauri adapter. The frontend never runs agent loops.
- Every model call goes through the request pipeline and preflight guard (`ARCH-7`, `CX-8`). No exceptions, including summarizers.
- Do not implement anything in §8 (including the deferred orchestration layer in §8.1). If an MVP design choice would make a §8 item difficult, raise it in the Decisions Log.

**Process**
1. Inspect the repository and docs before changing anything.
2. Identify the current roadmap phase and which `AC-*` criteria it targets.
3. Write a short plan; break it into focused, independently testable tasks.
4. Implement incrementally; write tests with the code (context manager, loop detector, permissions, and providers require tests before merge).
5. Update `HANDOFF.md`, `docs/LESSONS.md`, `docs/DECISIONS.md`, `docs/KNOWN_ISSUES.md`, and `docs/scrum/` (backlog, board, sprints) when architecture or status changes. Architecture lives in this document (§3) until a separate `ARCHITECTURE.md` is warranted. Do not generate documentation for trivial changes.
6. Avoid large refactors when a smaller change suffices; avoid premature abstraction and premature optimization, but keep replaceable interfaces at the boundaries listed in §3.4.

**Testing priorities**
- Context management, token accounting, the preflight guard, the loop detector, permissions, path scoping, and crash recovery are critical infrastructure and receive property-based and fault-injection tests.
- A change that weakens an acceptance threshold requires a Decisions Log entry.

**Git**
- Agents may inspect status, diffs, and history. Agents stage, commit, or push only when the user asks, never directly to `main`; changes reach `main` only through a pull request (`AGENTS.md`). (This rule governs coding agents working on this repository, not the product's own Git tools in §4.1.)
- When asked to draft a commit message, review the full relevant diff including untracked files. Commit messages use past-tense bullet points.

**Tools over shell**
- Prefer structured application tools to raw shell commands where available (better results and permission control).

**When requirements are ambiguous**
- Choose the simplest implementation that preserves the long-term architecture, record the assumption, and continue.

**Primary priority**
- A context manager that curates context continuously, never exceeds the model's limit, and loses nothing it cannot restore, on top of a reliable but deliberately light chat/tool loop and IDE surface built on embedded components. Validate the context-management claim early (EXP-1) before building features that depend on it. Do not trade these away for superficial features.