# Catalysta

<p align="center">
  <strong>Smaller models. Bigger projects. Smarter context.</strong>
  <br />
  A local-first, Windows-first AI coding environment built around proactive context management, structured project memory, and a lightweight IDE with Git tools.
  <br /><br />
  <a href="https://www.gnu.org/licenses/gpl-3.0">
    <img src="https://img.shields.io/badge/License-GPLv3-blue.svg" alt="GPL-3.0 License" />
  </a>
  <img src="https://img.shields.io/badge/Language-Rust-orange?logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/Frontend-React-61DAFB?logo=react&logoColor=black" alt="React" />
  <img src="https://img.shields.io/badge/TypeScript-3178C6?logo=typescript&logoColor=white" alt="TypeScript" />
  <img src="https://img.shields.io/badge/Desktop-Tauri_2-FFC131?logo=tauri&logoColor=black" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/Database-SQLite-003B57?logo=sqlite&logoColor=white" alt="SQLite" />
  <br />
  <img src="https://img.shields.io/badge/Status-Early_Development-yellow" alt="Early Development" />
  <img src="https://img.shields.io/badge/Platform-Windows_First-lightgrey" alt="Windows First" />
  <img src="https://img.shields.io/badge/AI-Model_Agnostic-purple" alt="Model Agnostic" />
</p>

Catalysta is an open-source AI coding environment designed to make smaller language models effective at working with large and complex codebases.

Most coding agents rely heavily on their available context window. As projects grow, maintaining an understanding of the codebase becomes increasingly difficult. Important information gets buried in conversation history, context windows fill up, and smaller models struggle to maintain project-wide awareness.

Catalysta takes a different approach.

Rather than relying on increasingly large context windows, Catalysta treats context as a resource that must be actively managed. Through proactive context folding, selective truncation, and structured information management, the goal is to allow models to work on projects far larger than their immediate context window.

Catalysta is a desktop app made of five parts: a chat window with tool calling, an integrated IDE surface (an embedded editor component, file explorer, and terminal), Git tools, context folding and intelligent truncation, and a structured project memory. Larger ideas (a full knowledge base, multi-agent orchestration, and mobile supervision) are deferred, not dropped; see the roadmap.

Catalysta isn’t designed to make AI coding faster. It’s designed to make smaller models capable of doing more with the resources they have.

## Features

Status markers: **Implemented (early)** means the project documents record it as built; it is not a claim of release quality. **MVP** means planned for the first release, **v2** a planned later layer, and **Deferred** intentionally postponed and kept in the plans.

### Chat with tool calling

Talk to a local or remote model that can act on your project.

- Streaming chat with any OpenAI-compatible endpoint, with a serialized request queue, cancellation, and conversation resume: Implemented (early).
- Model and provider configuration, with API keys kept in the operating system's credential store: Implemented (early).
- Tool-calling loop for reading, searching, editing, and running commands: MVP. The loop is built and used by the project's experiments; it is not switched on in the app until permissions are.
- Configurable tool permissions and approval workflows: MVP.

### Intelligent context management (the core feature)

Treat context as a limited resource rather than an ever-growing conversation history. All of this is MVP.

- Proactive context management: continuously manage the information available to the model before the context window becomes full. Implemented (early).
- Context folding: consolidate completed investigations and work into structured summaries. Built, and switched off in the app until the validation experiment has been repeated.
- Selective truncation: remove information that is no longer immediately relevant without permanently losing it. Implemented (early).
- Context recovery: preserve previously removed information so it can be retrieved when needed. Implemented (early).
- Context inspection: a basic view of what is being sent to the model and why. Planned; the chat shows a context meter today.
- Early validation: an experiment compares outcomes with and without folding and truncation on a repository larger than the model's context window. Its result decides how much of the rest gets built. The first run is complete and calls for one round of fixes and a repeat ([results](docs/experiments/exp-1-results.md)).

### Integrated development environment (MVP)

A light IDE surface built on existing components. Catalysta does not build an editor from scratch.

- An embedded editor component (CodeMirror 6 is the current recommendation, pending a spike) for viewing, light editing, and diffs.
- File explorer, tabs, search, and an integrated terminal.
- A changed-files list with revert for agent edits.
- Usable with no model configured.

### Git tools (MVP)

- Status, diff, stage/unstage, commit, and branch.
- This is not a full Git client. Anything more is done in the terminal.

### Project memory (MVP)

A structured, agent-maintained store that persists what the project has concluded, outside the model's context.

- Typed entries: decisions, architecture notes, known issues, dead ends, backlog items, and plans.
- Revision history, links between entries, and provenance back to the work that produced them. You can read and edit everything.
- Structured and keyword lookup only. No semantic indexing or embeddings in the MVP.

### Scrum-style views (planned for v2)

- Backlog, Sprint, and Task tabs built as views over project memory, not as a separate system. The memory schema is designed now so this is possible later.

### Post-MVP / deferred

Intentionally postponed. The designs are kept in the project documents and can be reinstated.

- Full persistent knowledge base: semantic search, source code indexing, and historical conversation retrieval.
- Multi-agent orchestration and subagents, including detection of stalled agents and escalation.
- Mobile / remote agent supervision: a mobile-friendly web interface for monitoring sessions, messaging agents, and approving tool calls over a local network.

## Requirements

- Windows 10 or 11 with WebView2 (Windows-first; other platforms are not supported yet)
- Rust `1.100.1` with the MSVC toolchain (pinned in `rust-toolchain.toml`) and the Visual Studio C++ build tools
- Node.js 20.19 or newer
- An OpenAI-compatible model endpoint, local or remote

## Installation

Catalysta is in early development and does not have a general-use release. To run it from source:

```
git clone https://github.com/DeathScytheCoding/Catalysta.git
cd Catalysta
rustup toolchain install 1.100.1-x86_64-pc-windows-msvc
```

## Usage

Run `run_app.bat` (double-click it, or start it from any folder). It installs the frontend's dependencies the first time and starts the app in development mode; the first build can take a few minutes. Then add a provider profile in the settings page and start a chat.

## Configuration

Provider profiles, model settings and context margins are set in the app's settings page. API keys go into the Windows Credential Manager, never into a file. There are no required environment variables.

## Architecture

Catalysta uses a modular architecture designed to separate the application interface, agent orchestration, context management, and infrastructure.

The core is written in Rust and remains independent of the desktop UI. This allows the same application logic and event infrastructure to support additional interfaces in the future, including a possible future mobile web interface (deferred).

### Technology stack

| Component | Technology |
| --- | --- |
| Core language | Rust |
| Async runtime | Tokio |
| Desktop framework | Tauri 2 |
| Frontend | React + TypeScript |
| Frontend tooling | Vite |
| Code editor | CodeMirror 6 (embedded; recommended, spike pending) |
| Terminal | xterm.js + portable-pty |
| Database | SQLite (WAL) |
| HTTP client | reqwest |
| Token estimation | tiktoken-rs |
| Code outlines (optional) | tree-sitter |
| Git | System git CLI |
| Testing | Cargo, proptest, Playwright |

### High-level architecture

```mermaid
flowchart TB
    UI["React + TypeScript Frontend"]
    subgraph APP["Tauri Desktop Application"]
        API["Command & Event Interface"]
        subgraph CORE["Rust Application Core"]
            ORCH["Agent Loop & Tool Calling"]
            CTX["Context Manager"]
            PROVIDER["Model Providers"]
            TOOLS["Tool Execution"]
            PERM["Permissions & Approvals"]
            WORKSPACE["Workspace & File Services"]
            MEMORY["Project Memory"]
            GITSVC["Git Service"]
            PERSIST["Persistence Layer"]
        end
    end
    MODEL["External LLM Endpoint"]
    DB[("SQLite Database")]
    FS["Project Filesystem"]
    UI <--> API
    API <--> CORE
    ORCH <--> CTX
    ORCH <--> PROVIDER
    ORCH <--> TOOLS
    TOOLS <--> PERM
    TOOLS <--> WORKSPACE
    CTX <--> PERSIST
    PERSIST <--> DB
    WORKSPACE <--> FS
    ORCH <--> MEMORY
    MEMORY <--> PERSIST
    TOOLS <--> GITSVC
    GITSVC <--> FS
    PROVIDER <--> MODEL
```

The architecture is designed around a few important boundaries:

- UI-independent core: application logic does not depend on React or Tauri.
- Centralized context management: every model request passes through the context-management pipeline.
- Provider abstraction: model communication is separated from agent orchestration.
- Permission enforcement: tool permissions are enforced by application code rather than relying on model instructions.
- Persistent event history: application events and state are persisted to support recovery and future remote interfaces.

### Design philosophy

| Principle | Description |
| --- | --- |
| Context over context windows | Better information management is more valuable than simply increasing context capacity. |
| Memory persists | Agents record decisions, dead ends, and plans in structured project memory instead of rediscovering them. |
| Hardware accessibility | Useful AI development shouldn’t require expensive GPUs or enormous models. |
| Model agnostic | Avoid unnecessary dependence on a specific model or provider. |
| User control | Users remain in control of permissions, tool execution, and important actions. |
| Modular architecture | Core functionality should remain independent of individual interfaces and infrastructure implementations. |

### Why smaller models?

Large models can be impressive, but they also come with significant hardware and resource requirements.

Smaller models are increasingly capable, especially when running locally, but their limited context windows and difficulty maintaining project-wide understanding can make complex software development challenging.

Catalysta aims to address this by changing how information is managed.

Instead of asking a model to understand an entire project simultaneously, Catalysta aims to give it the right information at the right time, preserve what it learns, and retrieve previous knowledge when necessary.

The ambition is to make project complexity less dependent on model size.

## Roadmap

Catalysta is currently in early development. The roadmap follows the rescoped MVP (specification v3.0, 2026-12-09). Boxes are checked only for work the project documents record as delivered.

- [x] Phase 0: Foundation
  - [x] Desktop application foundation, command/event interface, SQLite event log, settings, logging
  - [x] OpenAI-compatible provider connectivity
- [x] Phase 1: Streaming chat
  - [x] Streaming transport, cancellation, retries, and a serialized request queue
  - [x] Basic chat UI with context meter and conversation resume
  - [x] Live smoke test against a local model server
- [ ] Phase 2: Context core
  - [x] Context ledger and token accounting
  - [x] Preflight guard that never sends an over-limit request
  - [x] Secure credential storage
  - [x] Tool-calling loop (not yet available in the app)
  - [x] Selective truncation and recovery
  - [x] Branch management and proactive context folding (not yet switched on in the app)
  - [x] Last-resort conversation compaction
  - [ ] Basic context inspection
- [ ] Phase 3: Validation experiment (gate)
  - [x] Compare outcomes with and without folding and truncation on a repository larger than the context window
  - [x] Record the result: one round of fixes, then a repeat
  - [ ] Repeat the experiment and decide how much of the rest to build
- [ ] Phase 4: Project memory and safe tool use
  - [ ] Typed, revisioned project memory with agent tools and a viewer
  - [ ] Permission and approval workflows, workspace trust, path confinement
- [ ] Phase 5: IDE surface and Git
  - [ ] Embedded editor, file explorer, tabs, search, terminal
  - [ ] Diffs, checkpoints, and revert for agent edits
  - [ ] Git tools: status, diff, stage/unstage, commit, branch
- [ ] Phase 6: Hardening and release
  - [ ] Crash recovery, security and reliability testing, performance, packaging
- [ ] Planned v2: Scrum-style Backlog / Sprint / Task views over project memory
- [ ] Post-MVP / deferred
  - [ ] Persistent knowledge base (semantic search, indexing, historical retrieval)
  - [ ] Multi-agent orchestration and subagents
  - [ ] Remote mobile supervision

See [docs/SPEC.md](docs/SPEC.md) (authoritative) for the specification, [docs/DECISIONS.md](docs/DECISIONS.md) for the decisions and [docs/archive/scrum/](docs/archive/scrum/) for finished sprints. Planning is done in Jira.

## Benchmarks

Catalysta aims to demonstrate the effect of the harness on the same underlying model, not just compare different models. Our approved testing suite is planned; the external evaluations have not yet been run.

| Benchmark | Evaluation focus | Status |
|---|---|---|
| [Compact-Bench](https://github.com/cai-jianfeng/compact-bench) | Context compaction and continuation reliability | Planned (EXP-2) |
| [CompAct-Bench](https://compaction-eval.github.io/CompAct-Bench/) | Compaction generalization across task states | Planned (EXP-2 secondary suite) |
| [BFCL](https://gorilla.cs.berkeley.edu/leaderboard) | Function calling and tool-use reliability | Planned (EXP-4/5) |
| [LongMemEval-V2](https://github.com/xiaowu0162/LongMemEval-V2/) | Long-term agent memory and knowledge reuse | Planned after EXP-1 GO and project memory |

**Best verified released results:** Not yet available. Once measured, this section will show the best comparable result achieved in a released Catalysta version, alongside its baseline, test/model configuration, version and evidence link. New releases update these results when a comparable score improves; release notes retain the historical results and disclose regressions or changes to evaluation conditions.

See the [benchmark reporting policy](docs/experiments/benchmark-reporting.md) for the comparison rules. The existing early validation experiment (EXP-1) remains separate and unchanged.

## Development

This project follows [dev-standards](https://github.com/DeathScytheCoding/dev-standards).
See `AGENTS.md` for how work is planned, written and released here.

Run the `cargo` commands from the repository root and the `npm` commands from `apps/desktop/frontend` (after `npm install`).

| Task | Command |
| --- | --- |
| Run every check | `bash scripts/ci/check.sh` (Git Bash on Windows; see [docs/CI.md](docs/CI.md)) |
| Run tests | `cargo build --workspace`, `cargo test --workspace`; `npm test` |
| Format | `cargo fmt --all`; `npm run format` |
| Lint | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`; `npm run lint`, `npm run typecheck` |

### Contributing

Catalysta is an open-source project. Contributions, suggestions, bug reports, and feedback are welcome as development progresses.

If you’re interested in local AI development, context engineering, agent tooling, or making smaller models more useful for software development, contributions in these areas are particularly valuable.

## Changelog

See [CHANGELOG.md](CHANGELOG.md).

## License

Catalysta is licensed under the GNU General Public License v3.0 or later. See [LICENSE](LICENSE) for the full license text.

<p align="center">
  <strong>Catalysta</strong>
  <br />
  <em>Smaller models. Bigger projects. Smarter context.</em>
</p>
