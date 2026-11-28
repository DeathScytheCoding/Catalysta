Catalysta

<p align="center">
  <strong>Smaller models. Bigger projects. Smarter context.</strong>
  <br />
  An open-source AI coding environment built around proactive context management, persistent project knowledge, and remote agent supervision.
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

⸻

Overview

Catalysta is an open-source AI coding environment designed to make smaller language models effective at working with large and complex codebases.

Most coding agents rely heavily on their available context window. As projects grow, maintaining an understanding of the codebase becomes increasingly difficult. Important information gets buried in conversation history, context windows fill up, and smaller models struggle to maintain project-wide awareness.

Catalysta takes a different approach.

Rather than relying on increasingly large context windows, Catalysta treats context as a resource that must be actively managed. Through proactive context folding, selective retrieval, and structured information management, the goal is to allow models to work on projects far larger than their immediate context window.

The longer-term vision extends beyond context management with a persistent project knowledgebase and a mobile interface for monitoring and interacting with agents remotely.

Catalysta isn’t designed to make AI coding faster. It’s designed to make smaller models capable of doing more with the resources they have.

Key Features

Intelligent Context Management

Treat context as a limited resource rather than an ever-growing conversation history.

* Proactive context management: Continuously manage the information available to the model before the context window becomes full.
* Context folding: Consolidate completed investigations and work into structured summaries.
* Selective truncation: Remove information that is no longer immediately relevant without permanently losing it.
* Context recovery: Preserve previously removed information so it can be retrieved when needed.
* Context inspection: Understand what information is currently being sent to the model and why.

Agent Orchestration

Coordinate multiple specialized agent conversations to handle complex development tasks.

* Dedicated orchestrator, planning, coding, and debugging workflows.
* Subagents with independent context windows.
* Task delegation and completion reporting.
* Automatic detection of stalled or unproductive agents.
* Escalation of unresolved problems back to the orchestrator.

Integrated Development Environment

A desktop development environment that combines traditional coding workflows with AI-assisted development.

* Code editor with live agent-edit visualization.
* Integrated terminal and file explorer.
* AI chat with tool-calling support.
* File search, diffs, and change management.
* Model and provider configuration.
* Configurable tool permissions and approval workflows.

Persistent Project Knowledgebase (Planned)

Give agents access to project knowledge beyond their active conversation history.

* Persistent architectural and technical documentation.
* Semantic search and information retrieval.
* Source code indexing and discovery.
* Historical conversation knowledge.
* Relevant context retrieval across development sessions.

Remote Mobile Supervision (Planned)

Take your coding sessions with you without moving the development environment off your computer.

* Monitor active conversations from a phone.
* Send messages and instructions to running agents.
* Approve or reject tool calls remotely.
* Follow agent activity and execution progress.
* Interact with multiple running sessions.

The intended approach is a mobile-friendly web interface that communicates with the desktop application over a local network.

⸻

Architecture

Catalysta uses a modular architecture designed to separate the application interface, agent orchestration, context management, and infrastructure.

The core is written in Rust and remains independent of the desktop UI. This allows the same application logic and event infrastructure to support additional interfaces in the future, including the planned mobile web interface.

Technology Stack

Component	Technology
Core language	Rust
Async runtime	Tokio
Desktop framework	Tauri 2
Frontend	React + TypeScript
Frontend tooling	Vite
Code editor	CodeMirror 6
Terminal	xterm.js + portable-pty
Database	SQLite (WAL)
HTTP client	reqwest
Token estimation	tiktoken-rs
Code indexing	tree-sitter
Testing	Cargo, proptest, Playwright

High-Level Architecture

flowchart TB
    UI["React + TypeScript Frontend"]
    subgraph APP["Tauri Desktop Application"]
        API["Command & Event Interface"]
        subgraph CORE["Rust Application Core"]
            ORCH["Agent Orchestration"]
            CTX["Context Manager"]
            PROVIDER["Model Providers"]
            TOOLS["Tool Execution"]
            PERM["Permissions & Approvals"]
            WORKSPACE["Workspace & File Services"]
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
    PROVIDER <--> MODEL

The architecture is designed around a few important boundaries:

* UI-independent core: Application logic does not depend on React or Tauri.
* Centralized context management: Every model request passes through the context-management pipeline.
* Provider abstraction: Model communication is separated from agent orchestration.
* Permission enforcement: Tool permissions are enforced by application code rather than relying on model instructions.
* Persistent event history: Application events and state are persisted to support recovery and future remote interfaces.

⸻

Design Philosophy

Principle	Description
Context over context windows	Better information management is more valuable than simply increasing context capacity.
Knowledge persists	Agents should build on previous work rather than continually rediscovering project information.
Hardware accessibility	Useful AI development shouldn’t require expensive GPUs or enormous models.
Model agnostic	Avoid unnecessary dependence on a specific model or provider.
User control	Users remain in control of permissions, tool execution, and important actions.
Modular architecture	Core functionality should remain independent of individual interfaces and infrastructure implementations.

Why smaller models?

Large models can be impressive, but they also come with significant hardware and resource requirements.

Smaller models are increasingly capable, especially when running locally, but their limited context windows and difficulty maintaining project-wide understanding can make complex software development challenging.

Catalysta aims to address this by changing how information is managed.

Instead of asking a model to understand an entire project simultaneously, Catalysta aims to give it the right information at the right time, preserve what it learns, and retrieve previous knowledge when necessary.

The ambition is to make project complexity less dependent on model size.

⸻

Roadmap

Catalysta is currently in early development. The following roadmap represents the broader development vision.

* [ ]	Phase 1 — Core Application
    * [ ]	Desktop application foundation
    * [ ]	Project and workspace management
    * [ ]	Code editor, file explorer, and terminal
    * [ ]	OpenAI-compatible model integration
    * [ ]	Agent tool-calling workflow
    * [ ]	Session persistence
* [ ]	Phase 2 — Context Management
    * [ ]	Context tracking and token accounting
    * [ ]	Context ledger and branch management
    * [ ]	Proactive context folding
    * [ ]	Selective truncation and recovery
    * [ ]	Last-resort conversation compaction
    * [ ]	Context inspection interface
* [ ]	Phase 3 — Agent Orchestration
    * [ ]	Orchestrator workflow
    * [ ]	Planning, coding, and debugging agents
    * [ ]	Subagent delegation
    * [ ]	Completion reporting and escalation
    * [ ]	Loop detection and recovery
* [ ]	Phase 4 — Application Refinement
    * [ ]	Settings and provider management
    * [ ]	Permission and approval workflows
    * [ ]	Workspace checkpoints and recovery
    * [ ]	Security and reliability testing
    * [ ]	Performance and usability improvements
* [ ]	Phase 5 — Persistent Knowledgebase
    * [ ]	Project knowledge storage
    * [ ]	Semantic search and retrieval
    * [ ]	Source code indexing
    * [ ]	Historical session knowledge extraction
    * [ ]	Knowledge-aware agent workflows
* [ ]	Phase 6 — Remote Mobile Supervision
    * [ ]	Desktop communication service
    * [ ]	Mobile-friendly web interface
    * [ ]	Real-time conversation monitoring
    * [ ]	Remote messaging and agent interaction
    * [ ]	Remote tool approvals
    * [ ]	Authentication and secure remote access

See SCRUM.md and the project documentation for detailed development tasks and sprint progress.

⸻

Getting Started

Catalysta is currently in early development and does not yet have a general-use release.

Installation instructions, build requirements, and usage documentation will be added as the application becomes functional.

Contributing

Catalysta is an open-source project. Contributions, suggestions, bug reports, and feedback are welcome as development progresses.

If you’re interested in local AI development, context engineering, agent orchestration, or making smaller models more useful for software development, contributions in these areas are particularly valuable.

License

Catalysta is licensed under the GNU General Public License v3.0.

See LICENSE for the full license text.

⸻

<p align="center">
  <strong>Catalysta</strong>
  <br />
  <em>Smaller models. Bigger projects. Smarter context.</em>
</p>