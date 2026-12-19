# Catalysta: Manager, Worker Orchestration & Context Management Architecture

**Document Type:** Technical Architecture & Feature Planning Reference  
**Project:** Catalysta  
**Status:** Proposed Architecture. **Rescoped 2026-12-09: the orchestration layer is deferred (post-MVP); the context-management parts are retained for the MVP.** See the rescope notice below.  
**Purpose:** Define the intended architecture and behavioral requirements for long-running agent orchestration, isolated subagent execution, intelligent context management, task scheduling, and persistent project continuity.

---

> ## Rescope notice (2026-12-09)
>
> The Product Owner rescoped the MVP (see [`docs/MASTER-SPEC.md`](../docs/MASTER-SPEC.md) v3.0, section 7.1 and section 8, and `docs/DECISIONS.md` D-019). **This document no longer defines MVP scope.** The specification does. This plan is kept in full as the reference design for (a) the context-management parts that remain in the MVP and (b) the orchestration layer that is deferred. Nothing has been deleted; deferred sections are tagged in their headings.
>
> Legend: **[MVP]** retained, possibly reduced; **[PARTIAL]** some subsections retained; **[DEFERRED]** post-MVP, not binding on current work.
>
> | Section | Disposition |
> |---|---|
> | 1 Overview, 2 Core Architecture | **[PARTIAL]** The Context Manager and a reduced Memory Manager (project memory, spec section 4.6) are MVP. Manager Mode, Task Manager, Worker Runtime, Scheduler, Review System, and Approval System are deferred |
> | 3 Manager Mode, 4 Workers and Subagents, 5 Task Management | **[DEFERRED]** Task/plan data the user wants kept is covered in the MVP by project memory `backlog_item` and `plan` entries. 4.5 (worker context management) maps to single-agent compaction |
> | 6 Branches | **[PARTIAL]** Branch identification and lifecycle (6.1, 6.2) and structured summaries are MVP. Subtask submission (6.3) and Manager review (6.4) are deferred: MVP folding is validated mechanically (spec `CX-4c`) |
> | 7 Scheduling, 8 Concurrency | **[DEFERRED]** The MVP is sequential, single-request (spec `PR-9`) |
> | 9 Context Management | **[MVP]** Folding and compaction are MVP. Task rollover (9.4 C) and context epochs (9.7) are deferred. The illustrative thresholds in 9.6 are superseded by spec `CX-6` (50/70/85%) |
> | 10 Persistent Memory | **[MVP, reduced]** Becomes project memory: provenance, decisions, and failed approaches are kept. Consolidation (10.4), semantic retrieval, and hierarchical memory are deferred |
> | 11 Transactional Folding | **[MVP]** Minus the Manager review step |
> | 12 Completion and Approval, 13 Event-Driven Manager | **[DEFERRED]** The persisted event log stays |
> | 14 Context Inspector | **[PARTIAL]** A basic inspector is MVP (spec `CX-12`); the full interactive version is deferred |
> | 15 Data Models | **[PARTIAL]** 15.5 `ContextAction` is retained for `NoAction`, `FoldBranches`, `Compact`; 15.1 to 15.4 and the completion/approval actions are deferred |
> | 16 Reliability | Items 1, 2, 3, and 8 apply to the MVP; the rest apply only to deferred components |
> | 18 Implementation, 19 Scenarios, 20 Principles | See the MVP notes added at the end of each section |
>
> Reinstating any deferred part requires a Decisions Log entry and a specification update.

## 1. Overview

Catalysta is intended to enable relatively small language models to work effectively on large codebases and complex projects over extended periods.

Its primary objective is not execution speed. Instead, Catalysta prioritizes:

- Long-running autonomous work.
- Reliable context management.
- Intelligent information retrieval.
- Persistent project knowledge.
- Isolated and recoverable agent execution.
- Dependency-aware task scheduling.
- Autonomous subtask management.
- Human-controlled task completion and rollover.

The architecture must avoid relying on a single language model context window to contain an entire conversation, project, or task.

Instead, Catalysta should maintain persistent project state independently of individual model sessions. Models should receive dynamically assembled contexts containing only the information relevant to their current responsibilities.

The central architectural principle is:

**The Manager owns project continuity and orchestration. Workers own isolated execution. The system owns persistent state and context lifecycle. The user retains authority over overall task completion.**

This document defines the intended behavior and responsibilities of these components. It is a planning reference, not a mandate to implement every feature simultaneously. Implementation should be broken into appropriately scoped milestones and sprints.

## 2. Core Architecture

Catalysta should be organized around several cooperating subsystems.

| Component | Responsibility |
|---|---|
| Manager Mode | Central orchestration, task lifecycle, delegation, and coordination |
| Context Manager | Context assembly, compaction, folding, retrieval, and context epochs |
| Memory Manager | Persistent knowledge, summaries, decisions, and provenance |
| Task Manager | Tasks, todos, subtasks, dependencies, and acceptance criteria |
| Worker Runtime | Isolated subagent execution and recovery |
| Scheduler | Execution queues, concurrency, and resource constraints |
| Review System | Subtask validation and overall task completion assessment |
| Approval System | Explicit user approval and task rollover |

These should be logically distinct responsibilities, even if early implementations combine some of them into fewer modules.

The architecture should favor clear interfaces and independently testable components over premature distribution into numerous services or modules.

### 2.1 High-level execution model

```mermaid
flowchart TD
    U["User"] --> M["Manager Mode"]
    M --> T["Task Manager"]
    M --> S["Scheduler"]
    M --> C["Context Manager"]
    M --> MM["Memory Manager"]

    T --> S
    S --> W["Worker Runtime"]
    W --> R["Researcher / Architect / Coder / Reviewer"]

    R --> SUB["Subtask Submission"]
    SUB --> REV["Manager Review"]
    REV -->|Accepted| MM
    REV -->|Changes Required| S
    MM --> C
    C --> M

    M --> FINAL["Task Completion Assessment"]
    FINAL --> APPROVAL["User Approval"]
    APPROVAL -->|Changes Requested| T
    APPROVAL -->|Approved| ROLLOVER["Task Checkpoint and Rollover"]
    ROLLOVER --> M
```

The Manager is the central coordinator, but it should not personally perform every operation. Deterministic operations should be handled by system components, while language models should be used for reasoning-intensive operations.

---

## 3. Manager Mode [DEFERRED]

### 3.1 Purpose

Manager Mode is the persistent logical orchestrator of Catalysta.

It is responsible for maintaining continuity across the user's conversation, project, and successive tasks.

Manager Mode should be the default mode when the application starts and whenever no worker is actively executing a delegated subtask.

The Manager should not be treated as a conventional coding agent. It coordinates execution rather than directly performing implementation work.

### 3.2 Responsibilities

The Manager must:

1. Interpret the user's objective.
2. Establish and maintain the current user-defined task.
3. Identify requirements and acceptance criteria.
4. Create and maintain subtasks.
5. Determine dependencies and execution order.
6. Decide which subtasks can safely run in parallel.
7. Delegate work to appropriate worker profiles.
8. Provide workers with scoped execution contexts.
9. Monitor worker progress and execution events.
10. Review submitted subtasks.
11. Request corrections or additional work when necessary.
12. Coordinate branch folding and persistent memory updates.
13. Maintain project-wide context through retrieval and summaries.
14. Assess overall task completion.
15. Present completion proposals to the user.
16. Enforce explicit user approval before task rollover.

### 3.3 Manager persistence

The Manager should be a persistent logical entity, not necessarily a continuously running LLM conversation.

Its state must be reconstructable from durable application data.

This distinction is important because a long-running Manager context can eventually become inefficient or exhaust its context window.

The Manager should be able to reconstruct its working context from:

- Current conversation state.
- Current task and task revision.
- Todo and dependency state.
- Active and completed branch summaries.
- Project knowledge.
- Relevant task checkpoints.
- Architectural decisions.
- User instructions and amendments.
- Pending reviews and approvals.
- Current context epoch.

The Manager should not need to retain every historical message in its active context.

### 3.4 Manager permissions

The Manager should have permission to:

- Read conversation history.
- Read project files and repository information.
- Inspect diffs and execution results.
- Create and update todos.
- Create and manage branches.
- Delegate work.
- Review worker submissions.
- Generate summaries.
- Update validated project knowledge.
- Trigger context operations.
- Prepare task completion proposals.

The Manager should not independently:

- Modify project source code.
- Stage or commit changes.
- Approve task completion on behalf of the user.
- Bypass user approval requirements.
- Silently discard unresolved requirements.

The Manager may recommend implementation changes but should delegate actual code modifications to workers.

---

## 4. Worker Runtime and Isolated Subagents [DEFERRED]

### 4.1 Core principle

Every delegated subtask should execute in an isolated worker context.

Workers should not inherit the Manager's entire conversation history or working context.

Instead, the Manager constructs a scoped execution package containing the information required for that particular assignment.

This allows a relatively small model to work on a large project without needing to understand the entire project at once.

### 4.2 Worker execution package

Each worker should receive a structured execution package containing, where applicable:

- Worker and subtask identifiers.
- Parent task identifier.
- Subtask objective.
- Subtask description.
- Relevant user requirements.
- Relevant acceptance criteria.
- Project architecture information.
- Relevant project knowledge.
- Relevant files and source references.
- Findings from prerequisite subtasks.
- Relevant architectural decisions.
- Known constraints.
- Dependencies.
- Available tools and permissions.
- Reporting requirements.

The execution package should be generated dynamically.

The Manager should retrieve relevant information rather than blindly copying every available summary into the worker's context.

### 4.3 Worker profiles

Workers should be configurable execution profiles rather than completely separate application sessions.

Suggested profiles:

| Profile | Primary responsibility |
|---|---|
| Architect | Architecture, technical planning, design decisions |
| Researcher | Repository investigation, documentation, technical research |
| Coder | Implementation, refactoring, and debugging |
| Reviewer | Independent code review, testing, and verification |

The Manager should remain responsible for coordinating these profiles.

Profiles should be defined by configuration, including:

- System instructions.
- Tool permissions.
- Context assembly rules.
- Model selection.
- Temperature or other model parameters.
- Output requirements.
- Execution constraints.

Different profiles may use the same model or different models.

Catalysta should not assume that every user has access to multiple models or concurrent model execution.

### 4.4 Worker isolation

A worker should maintain its own:

- Active context.
- Execution history.
- Working summary.
- Tool activity.
- Findings.
- Checkpoints.
- Subtask progress.
- Unresolved questions.

Worker context should remain isolated from unrelated workers unless information is explicitly shared through the orchestration system.

A worker should not automatically receive another worker's full transcript.

The Manager should share validated findings, artifacts, and relevant source references instead.

### 4.5 Worker context management

Workers require context management, but their responsibilities are narrower than the Manager's.

A worker's context management exists to preserve continuity within its assigned subtask.

It should support:

- Context usage monitoring.
- Context threshold evaluation.
- Safe compaction.
- Relevant information retrieval.
- Working summaries.
- Checkpoint creation.
- Context reconstruction.
- Recovery after interruption.

Workers must not independently manage project-wide memory, task rollover, or the overall task lifecycle.

A worker should be able to continue executing its assignment after its context has been rebuilt.

### 4.6 Worker replacement and recovery

Workers should be replaceable.

A subtask should not depend on one particular model session remaining alive indefinitely.

If a worker:

- Exhausts its context.
- Encounters a model failure.
- Is interrupted.
- Becomes unresponsive.
- Needs a different model.
- Cannot complete the assignment.

The Manager should be able to reconstruct the execution package and spawn a replacement worker.

The replacement worker should receive:

1. The original subtask objective.
2. Current subtask status.
3. Validated progress.
4. Relevant findings.
5. Previous execution checkpoints.
6. Outstanding requirements.
7. Relevant source references.

It should not need the original worker's entire conversation.

Worker identity and execution identity should be distinguishable. A subtask may have multiple execution attempts while retaining the same logical subtask identifier.

---

## 5. Task Management and Subtask Lifecycle [DEFERRED]

### 5.1 User-defined tasks

The user's prompt establishes the task.

Catalysta should not autonomously invent unrelated tasks or redefine the user's objective.

For example:

> Make a login page. Investigate the current repository, plan the page, implement it, and give me a summary for review.

The task is:

**Make a login page.**

Investigation, planning, implementation, and review are subtasks or stages of that task.

The Manager may create additional supporting subtasks, such as testing or accessibility verification, when necessary.

However, it must preserve the user's original objective and explicitly stated sequence or requirements.

### 5.2 Task versus subtask

A task represents the overall objective established by the user.

A subtask represents a unit of work required to accomplish that objective.

The Manager may autonomously create, split, reorder, or update supporting subtasks where appropriate, subject to the user's instructions.

The Manager must not silently turn one user-defined task into multiple unrelated tasks.

### 5.3 Todo structure

Todos should be first-class structured application data.

A todo should support:

- Unique identifier.
- Parent identifier.
- Title.
- Description.
- Status.
- Priority.
- Dependencies.
- Acceptance criteria.
- Creation timestamp.
- Completion timestamp.
- Associated task.
- Associated branch or execution reference.

Suggested Rust representation:

```rust
pub struct TodoItem {
    pub id: TodoId,
    pub parent_id: Option<TodoId>,
    pub task_id: TaskId,
    pub title: String,
    pub description: Option<String>,
    pub status: TodoStatus,
    pub priority: Priority,
    pub dependencies: Vec<TodoId>,
    pub acceptance_criteria: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}
```

Suggested statuses:

```rust
pub enum TodoStatus {
    Pending,
    InProgress,
    Blocked,
    Completed,
    Cancelled,
}
```

The definitive completion of a subtask should be controlled by Manager review, not simply by a worker changing its todo status.

### 5.4 Native task tools

Catalysta should provide structured native tools for task management.

Possible operations:

- `todo_create`
- `todo_add`
- `todo_update`
- `todo_get`
- `todo_complete`

These may be implemented as individual tools or as operations within a consolidated task-management tool.

The final tool interface should favor clear validation and predictable behavior.

### 5.5 User amendments

During an active task, new user messages should normally be interpreted as amendments or refinements to that task.

They should not silently create new tasks.

The Manager should preserve the original task prompt and record subsequent instructions as amendments.

If the user introduces an unrelated objective while another task is active, the Manager should clarify whether the user intends to:

- Amend the current task.
- Pause the current task and begin another.
- Explicitly abandon the current task.

The system must not silently close or discard an active task.

---

## 6. Branches and Subtask Execution Boundaries [PARTIAL]

Branches represent logical segments of agent activity.

They are related to subtasks but are not identical.

One subtask may involve several branches, and a branch may contribute to multiple subtasks.

Examples include:

- Repository investigation.
- Architectural exploration.
- Implementation.
- Debugging.
- Alternative approaches.
- Technical research.
- Verification.

### 6.1 Branch identification

Catalysta should use a hybrid branch identification approach.

Workers may explicitly declare execution boundaries through tools such as:

- `start_subtask`
- `submit_subtask`

The Manager may also infer branch boundaries from observable activity.

Potential signals include:

- Changes in the active objective.
- Changes in todo state.
- Tool activity concentrated on different subsystems.
- New technical hypotheses.
- Different groups of modified files.
- Explicit completion statements.
- Changes in the active execution package.

Branch identification should not depend exclusively on LLM inference or explicit worker declarations.

### 6.2 Branch lifecycle

Suggested lifecycle:

```text
Created
  |
  v
Active
  |
  v
Pending Review
  |
  +----> Rejected / More Work Required
  |                 |
  |                 v
  |              Active
  |
  v
Reviewed and Accepted
  |
  v
Folded
```

Branches may also be abandoned when an approach is no longer useful.

Suggested statuses:

- Active
- PendingReview
- Completed
- Abandoned
- Folded

### 6.3 Subtask submission [DEFERRED]

Workers should use `submit_subtask` when they believe their assignment is complete.

This action submits work for review. It does not independently mark the subtask as completed or fold its context.

A submission should include:

- Objective.
- Work performed.
- Accomplishments.
- Files created or modified.
- Findings.
- Verification performed.
- Test results.
- Known issues.
- Unresolved work.
- Relevant source references.

The Manager reviews the submission and determines whether it is acceptable.

If rejected, the Manager should provide outstanding requirements and either return the assignment to the current worker or spawn another worker.

### 6.4 Review and folding [PARTIAL: MVP folding is validated mechanically, not Manager-reviewed]

When a subtask is accepted:

1. Manager reviews the source activity and associated artifacts.
2. Manager validates the submitted findings.
3. Manager generates a structured summary.
4. Summary is validated and persisted.
5. Original source records remain recoverable.
6. The branch is marked as folded.
7. Its original records may be excluded from active context assembly.

Folding should be autonomous and should not require user approval.

The original conversation and execution records must remain immutable and recoverable.

---

## 7. Dependency-Aware Scheduling [DEFERRED]

### 7.1 Manager responsibility

The Manager should determine which subtasks depend on others and which can safely execute independently.

It should produce a dependency graph rather than relying exclusively on a flat todo list.

For example, an authentication implementation might require:

1. Investigating the existing authentication architecture.
2. Designing the new authentication approach.
3. Implementing the required functionality.
4. Reviewing and testing the implementation.

Some research and planning activities may be performed independently, while implementation depends on the necessary design decisions.

### 7.2 Dependency graph

Dependencies should be represented explicitly.

The system should support:

- Prerequisite relationships.
- Multiple prerequisites.
- Independent subtasks.
- Blocking relationships.
- Dependency completion state.
- Dependency changes.
- Detection of circular dependencies.

The scheduler must not dispatch a dependent subtask until its required prerequisites have been satisfied.

The Manager should be able to revise the graph when new findings change the execution plan.

### 7.3 Parallel safety

Logical independence does not automatically imply safe parallel execution.

The Manager and scheduler should consider:

- Shared files.
- Conflicting modifications.
- Shared resources.
- Database or environment locks.
- Dependencies on unreviewed findings.
- Provider limitations.
- Model concurrency limitations.

Two workers modifying the same files may need sequential execution even when their objectives are conceptually independent.

Where appropriate, workers may operate on separate worktrees or other isolated workspaces. This should be a separate execution-isolation capability rather than an assumed requirement for all workers.

### 7.4 Scheduler responsibilities

The scheduler should:

1. Identify eligible subtasks.
2. Check prerequisite completion.
3. Check available execution capacity.
4. Check provider and model concurrency limits.
5. Check resource conflicts.
6. Dispatch eligible workers.
7. Queue work when capacity is unavailable.
8. Monitor execution state.
9. Handle cancellation and recovery.
10. Return results to the Manager.

The scheduler should be deterministic wherever possible.

The Manager decides what should be done. The scheduler determines when and where eligible work can execute.

---

## 8. Execution Concurrency Settings [DEFERRED]

Catalysta must support both sequential and parallel execution.

This is particularly important for local model users.

Many local models cannot handle multiple simultaneous requests effectively, especially when GPU memory and system resources are constrained.

### 8.1 User-facing execution policies

Suggested settings:

**Sequential**

- Maximum one active LLM execution.
- Independent subtasks are queued.
- Dependencies are still evaluated.
- Recommended default for local models.

**Parallel**

- Independent subtasks may execute simultaneously.
- Maximum concurrent workers is user-configurable.
- Dependency and resource constraints still apply.

**Automatic**

- Scheduler determines concurrency based on available execution capacity and provider capabilities.
- User-defined maximum concurrency remains an upper bound.
- Sequential execution is used when the available provider cannot safely support parallel requests.

### 8.2 Default configuration

Recommended initial defaults:

```toml
[execution]
mode = "sequential"
max_concurrent_workers = 1
```

The application should make it easy to switch to parallel or automatic execution.

### 8.3 Provider capability awareness

Catalysta should maintain execution capability information for configured providers and models.

Potential capability fields:

- Maximum concurrent requests.
- Queue support.
- Cancellation support.
- Model availability.
- Local or remote execution.
- Provider-specific rate limits.
- Resource requirements.

The scheduler must respect the most restrictive applicable limit.

For example, selecting a global concurrency limit of four must not cause four requests to be sent to a local model that only supports one active request.

### 8.4 Concurrency is not a dependency setting

Concurrency determines how much work may execute simultaneously.

Dependencies determine what work is eligible to execute.

These must remain separate concepts.

A sequential configuration must still allow the Manager to plan complex dependency graphs. It simply executes eligible work one at a time.

Parallel execution should be an optimization, not a prerequisite for correct operation.

---

## 9. Context Management Architecture [MVP]

### 9.1 Context versus conversation history

Catalysta must distinguish immutable conversation history from active model context.

Conversation history is the source of truth.

Active context is a dynamically assembled representation of the information currently needed by a model.

The system should not require all historical messages to remain in active context.

Context management must never equate removing information from active context with deleting that information from persistent storage.

### 9.2 Context layers

The system should maintain four conceptual layers.

**Layer 1: Immutable conversation and execution history**

Contains original user messages, worker messages, tool calls, tool results, and other observable activity.

**Layer 2: Context memory**

Contains summaries, findings, branch checkpoints, task checkpoints, decisions, and source references.

**Layer 3: Project and task state**

Contains project knowledge, active tasks, requirements, acceptance criteria, todos, dependencies, and unresolved issues.

**Layer 4: Active working context**

Contains the information assembled for a particular Manager or worker model invocation.

These layers should be independently managed.

### 9.3 Context assembly

The Context Manager should assemble context based on the requesting agent's role and current assignment.

For the Manager, retrieval should prioritize:

1. Current task and task revision.
2. Current task plan and dependencies.
3. Active branches and pending reviews.
4. Relevant project knowledge.
5. Relevant task checkpoints.
6. Relevant folded branch summaries.
7. Original records when additional detail is needed.

For workers, retrieval should prioritize:

1. Assigned subtask.
2. Relevant acceptance criteria.
3. Required prerequisites.
4. Relevant project knowledge.
5. Relevant files.
6. Relevant findings and decisions.
7. Previous worker checkpoints, if resuming.

The Context Manager should not load every available summary indiscriminately.

### 9.4 Three distinct context operations

Catalysta must distinguish three operations.

#### A. Branch folding

Used when a completed branch or subtask has been reviewed.

- Summarize completed work.
- Preserve important findings.
- Persist source references.
- Remove original records from active context.
- Retain originals for recovery.

Branch folding is autonomous and Manager-reviewed.

#### B. Compaction

Used when a model context is approaching its usable limit.

- Preserve active work.
- Compress safe historical material.
- Retain current requirements and decisions.
- Preserve unresolved issues.
- Allow the agent to continue the same assignment.

Compaction does not imply task completion or rollover.

#### C. Task rollover [DEFERRED]

Used when the overall user-defined task has been completed and explicitly approved.

- Generate a task checkpoint.
- Archive the completed task.
- Close the current context epoch.
- Rebuild a fresh Manager context.
- Return to Manager Mode awaiting the next task.

Task rollover always requires explicit user approval.

These operations must never be treated as interchangeable.

### 9.5 Context evaluation

Context evaluation should be event-driven and periodically checked, rather than requiring expensive LLM analysis after every message.

Potential events:

- Context usage threshold reached.
- Branch submitted.
- Subtask accepted.
- Task amendment received.
- Worker checkpoint created.
- New task completion proposal.
- Significant project knowledge update.

Deterministic checks should be performed first.

LLM calls should be reserved for operations requiring semantic interpretation, such as branch summarization or relevance evaluation.

### 9.6 Token budgets [MVP: thresholds superseded by spec CX-6]

Context management must account for:

- Model context capacity.
- System instructions.
- Tool definitions.
- Input context.
- Reserved output tokens.
- Provider-specific overhead.
- Safety margins.

Exact tokenization should be used when available.

When exact tokenization is unavailable, conservative estimates should be used.

Illustrative thresholds:

| Threshold | Suggested behavior |
|---|---|
| 65% | Evaluate context and identify safe folding opportunities |
| 80% | Begin proactive compaction |
| 92% | Critical context protection and preflight enforcement |

These are starting points, not fixed universal values.

Thresholds should be configurable and calculated against usable context capacity rather than raw model context size.

A preflight context guard must prevent an invocation from exceeding the usable input budget.

### 9.7 Context epochs [DEFERRED]

A context epoch represents a particular generation of assembled working context.

Context epochs can change multiple times during a task due to compaction, folding, or reconstruction.

A new context epoch does not imply a new task.

Task revisions and context epochs must remain separate:

- Task revision changes when the user materially changes requirements.
- Context epoch changes when working context is rebuilt.

A context refresh should not invalidate user approval unless the underlying task state or requirements have materially changed.

---

## 10. Persistent Memory and Knowledge Management [MVP, reduced to project memory]

### 10.1 Memory responsibilities

The Memory Manager maintains durable knowledge that should remain useful beyond an individual worker or task.

It should manage:

- Project architecture.
- Technical findings.
- Architectural decisions.
- Coding conventions.
- Important constraints.
- Subsystem knowledge.
- Task checkpoints.
- Failed approaches.
- Relevant documentation references.

Memory should be selectively updated rather than blindly accumulating every worker summary.

### 10.2 Provenance

Every meaningful stored finding should retain provenance.

Where practical, record:

- Original message identifiers.
- Tool execution identifiers.
- File paths and relevant ranges.
- Related branch identifiers.
- Task identifiers.
- Model or agent that generated the summary.
- Validation status.
- Timestamp.

This allows the Manager to retrieve original evidence when a summary is incomplete or questionable.

### 10.3 Summary quality

Summaries should preserve:

- Objective.
- Findings.
- Decisions.
- Relevant evidence.
- Files and affected components.
- Dependencies.
- Failed approaches.
- Unresolved questions.
- Outstanding work.
- Source references.

Failed approaches are valuable because they prevent the system from repeating unsuccessful investigations.

Avoid recursive lossy summarization.

Where practical, new summaries should be generated from original records or validated structured findings rather than relying exclusively on older summaries.

Conflicting findings must be retained and resolved rather than silently overwritten.

### 10.4 Project knowledge consolidation [DEFERRED]

Repeated findings should eventually be consolidated into subsystem-level knowledge.

For example, several authentication-related investigations might contribute to a persistent authentication architecture record.

The Memory Manager should:

- Detect duplicate findings.
- Preserve source provenance.
- Identify conflicting information.
- Update existing knowledge where appropriate.
- Avoid accumulating redundant documents.
- Retain the ability to retrieve original evidence.

User instructions, active requirements, and pinned decisions must not be silently removed through memory consolidation.

---

## 11. Branch Folding and Transactional Safety [MVP, minus Manager review]

Branch folding should be autonomous but must be safe and recoverable.

A folding operation should follow this sequence:

1. Identify eligible branch.
2. Verify branch status and review outcome.
3. Collect original source records.
4. Generate structured summary.
5. Validate summary completeness.
6. Verify required source references.
7. Persist summary.
8. Confirm persistence.
9. Mark branch folded.
10. Exclude folded source records from active context assembly.

If any step fails, the original records must remain available in active context or be recoverable without data loss.

Folding should be idempotent. Repeating an operation should not produce duplicate summaries or corrupt branch state.

The system should maintain an audit trail containing:

- Branch identifier.
- Folding initiator.
- Original source identifiers.
- Generated summary.
- Summary validation result.
- Model used.
- Manager review decision.
- Timestamp.
- Restoration history.

Users should be able to inspect why information was folded and restore original records when needed.

---

## 12. Task Completion and User Approval [DEFERRED]

### 12.1 User authority

Overall task completion is a user-controlled lifecycle boundary.

Catalysta must never automatically close or roll over a task simply because the Manager or a worker believes the work is complete.

Subtask completion and task completion are separate concepts.

Subtasks may be completed autonomously after Manager review.

The overall task requires explicit user approval.

### 12.2 Completion attempt

Workers may use a native tool such as:

`attempt_final`

This signals that the worker believes the overall task is ready for final review.

It does not complete the task.

The submission should contain:

- Task summary.
- Accomplishments.
- Files created and modified.
- Verification performed.
- Test results.
- Known issues.
- Unresolved work.
- Remaining requirements.
- Relevant source references.

The Manager may also independently detect a potential completion state.

### 12.3 Completion review

When a completion attempt is received, the Manager should:

1. Capture the current task revision.
2. Freeze a review snapshot.
3. Inspect todo and dependency state.
4. Verify acceptance criteria.
5. Review relevant source records.
6. Inspect available diffs and artifacts.
7. Review test and build evidence.
8. Identify missing verification.
9. Identify known issues and unresolved work.
10. Determine whether the task is ready for user review.

The Manager must not trust worker claims without examining available evidence.

If required work is incomplete, it should request additional work or report the task as blocked/incomplete.

### 12.4 Approval interface

The user should receive a completion proposal containing:

- Original task objective.
- Summary of accomplishments.
- Verification results.
- Known issues.
- Unresolved work.
- Manager's assessment.
- Proposed next action.

The interface should provide an explicit approval action.

Natural-language approval must also be supported, including statements such as:

- "Looks good."
- "Approve this."
- "Move on to the next task."
- "That's finished."

Approval must be bound to the exact task revision and review snapshot.

A worker or Manager must never impersonate user approval.

### 12.5 Changes requested

If the user requests changes:

1. Invalidate the pending approval proposal.
2. Update the task revision where requirements materially change.
3. Preserve the original task and amendment history.
4. Reopen relevant todos.
5. Create additional supporting subtasks if needed.
6. Resume Manager orchestration.

The existing task remains open.

### 12.6 Approved rollover

After explicit approval:

1. Finalize the task checkpoint.
2. Archive the completed task.
3. Record the approval event and approved revision.
4. Close the current task context epoch.
5. Preserve historical records.
6. Construct a fresh Manager context.
7. Return to Manager Mode awaiting the next user task.

If the user explicitly approves stopping despite outstanding work, the checkpoint must preserve that outstanding work and record that the task was closed with known incomplete items.

---

## 13. Event-Driven Manager Architecture [DEFERRED]

The Manager should be supported by an event-driven orchestration system.

It should not need to continuously inspect every operation through expensive LLM calls.

Potential events:

- MessageCreated
- UserTaskCreated
- UserTaskAmended
- TodoCreated
- TodoUpdated
- SubtaskStarted
- SubtaskSubmitted
- WorkerCheckpointCreated
- ToolExecuted
- BranchIdentified
- BranchFoldRequested
- BranchReviewCompleted
- ContextThresholdReached
- CompletionAttempted
- ApprovalRequested
- UserApprovalReceived
- WorkerFailed
- WorkerCancelled

### 13.1 Deterministic versus model-driven operations

The architecture should separate deterministic operations from reasoning-intensive operations.

**Prefer deterministic system logic for:**

- Recording events.
- Updating timestamps.
- Maintaining task identifiers.
- Checking dependency completion.
- Enforcing concurrency limits.
- Tracking context estimates.
- Enforcing permissions.
- Managing execution queues.
- Validating state transitions.
- Recording approval events.

**Use LLM reasoning for:**

- Interpreting user objectives.
- Planning subtasks.
- Evaluating semantic dependencies.
- Identifying inferred branch boundaries.
- Reviewing completed work.
- Summarizing findings.
- Assessing task completion.
- Determining relevant project knowledge.

This separation reduces unnecessary model calls and makes the system easier to test.

### 13.2 Background processing

Review and summarization jobs should be queueable.

The Manager should be able to continue working on independent subtasks while an unrelated branch is undergoing review.

However, dependent work must wait until required findings are available and validated.

The event system should prevent duplicate processing and maintain reliable state transitions.

---

## 14. Context Inspector [PARTIAL: basic inspector is MVP]

The Context Inspector should be a persistent user-facing interface for understanding and controlling Catalysta's context lifecycle.

It is an important product feature, not merely a debugging utility.

### 14.1 Main information

The Inspector should display:

- Active context tokens.
- Usable context capacity.
- Context utilization.
- Memory breakdown.
- Current task and revision.
- Active subtasks.
- Branch hierarchy.
- Folded branch count.
- Task checkpoint count.
- Pending reviews.
- Pending user approval.
- Recent context operations.
- Context warnings and failures.

### 14.2 Context activity

The user should be able to inspect:

- Which branches were folded.
- Why they were folded.
- What summaries were generated.
- How much context was saved.
- Which source records were retained.
- Whether original records can be restored.

### 14.3 User controls

Potential controls include:

- Pin important context.
- Restore original folded segments.
- Inspect branch summaries.
- Inspect task checkpoints.
- Review Manager decisions.
- Manually request compaction.
- Inspect active worker contexts.
- Inspect execution queues.
- Review pending approvals.

Manual context operations must respect the same safety rules as autonomous operations.

For example, manually initiating task completion review must not bypass explicit user approval.

### 14.4 Explainability

The Inspector should display decisions and evidence rather than private model reasoning.

It should explain:

- What action occurred.
- Why the action occurred.
- What information was affected.
- Which records were preserved.
- What the expected result was.

---

## 15. Proposed Data Models

The following structures are conceptual starting points. The implementation agent should refine them based on the existing architecture and persistence layer.

### 15.1 Manager state [DEFERRED]

```rust
pub struct ManagerState {
    pub conversation_id: ConversationId,
    pub current_task_id: Option<TaskId>,
    pub task_plan: Vec<TodoId>,
    pub active_subtasks: Vec<SubtaskId>,
    pub pending_reviews: Vec<ReviewId>,
    pub context_epoch_id: EpochId,
    pub current_phase: ManagerPhase,
    pub pending_user_approval: Option<ApprovalId>,
}
```

### 15.2 Subtask submission [DEFERRED]

```rust
pub struct SubtaskSubmission {
    pub subtask_id: SubtaskId,
    pub objective: String,
    pub accomplishments: Vec<String>,
    pub files_created: Vec<String>,
    pub files_modified: Vec<String>,
    pub findings: Vec<String>,
    pub verification: Vec<VerificationResult>,
    pub known_issues: Vec<String>,
    pub unresolved_work: Vec<String>,
    pub source_references: Vec<SourceReference>,
}
```

### 15.3 Task checkpoint [DEFERRED]

```rust
pub struct TaskCheckpoint {
    pub task_id: TaskId,
    pub task_revision: u64,
    pub objective: String,
    pub status: TaskStatus,
    pub summary: String,
    pub accomplishments: Vec<String>,
    pub files_created: Vec<String>,
    pub files_modified: Vec<String>,
    pub architectural_decisions: Vec<String>,
    pub technical_findings: Vec<String>,
    pub failed_approaches: Vec<String>,
    pub tests: Vec<VerificationResult>,
    pub known_issues: Vec<String>,
    pub unresolved_work: Vec<String>,
    pub dependencies: Vec<TodoId>,
    pub next_steps: Vec<String>,
    pub source_references: Vec<SourceReference>,
}
```

### 15.4 Execution configuration [DEFERRED]

```rust
pub enum ExecutionMode {
    Sequential,
    Parallel,
    Automatic,
}

pub struct ExecutionConfig {
    pub mode: ExecutionMode,
    pub max_concurrent_workers: usize,
}
```

The final design should account for provider-specific limits and available execution capacity.

### 15.5 Context action [PARTIAL]

The Context Manager should evaluate conditions and produce an explicit action rather than directly performing arbitrary lifecycle changes.

Possible conceptual actions:

```rust
pub enum ContextAction {
    NoAction,
    FoldBranches(Vec<BranchId>),
    Compact,
    PrepareCompletionReview(TaskId),
    AwaitUserApproval(TaskId),
}
```

Task rollover should not be represented as an automatically executable context action. It must require a validated user approval event.

---

## 16. Reliability, Safety, and Recovery Requirements

The architecture must account for failures as normal operating conditions.

Important requirements:

1. Original conversation and execution records must remain recoverable.
2. Context folding must be transactional.
3. Context operations should be idempotent.
4. Worker execution must support checkpoints.
5. Worker sessions must be replaceable.
6. Manager state must be reconstructable.
7. Failed review operations must not mark work completed.
8. Failed persistence must not cause source records to be discarded.
9. Approval must be tied to an exact task revision.
10. Task rollover must require explicit user approval.
11. Worker permissions must be scoped.
12. Scheduler concurrency limits must be enforced independently of model output.
13. Dependency cycles must be detected.
14. Unresolved requirements must remain visible.
15. User amendments must invalidate stale completion proposals when material.
16. Failed or interrupted background jobs must be recoverable.

The system should favor recoverability and correctness over aggressive context reduction.

---

## 17. Architectural Boundaries

Several concepts must remain distinct throughout implementation.

| Concepts | Required distinction |
|---|---|
| Task vs. subtask | Overall user objective versus required unit of work |
| Subtask vs. branch | Work assignment versus logical execution segment |
| Conversation vs. context | Immutable history versus assembled model input |
| Task revision vs. context epoch | Requirement changes versus context reconstruction |
| Branch folding vs. compaction | Completed work archival in active context versus compression of ongoing work |
| Task completion vs. subtask completion | User-controlled lifecycle boundary versus Manager-reviewed work |
| Manager vs. Context Manager | LLM orchestration versus system-level context operations |
| Manager vs. Scheduler | Deciding what work is needed versus executing eligible work |
| Concurrency vs. dependency | Execution capacity versus prerequisite relationships |
| Worker identity vs. execution attempt | Logical assignment versus individual model session |

These boundaries are important to avoid tightly coupling the architecture to a single execution strategy or model provider.

---

## 18. Recommended Implementation Approach

This document defines the intended end state, not the order in which every feature must be implemented.

The implementation agent should inspect the existing repository, current architecture, Scrum backlog, and completed milestones before proposing changes.

Implementation should proceed incrementally.

Suggested feature groups:

### Foundation

- Structured task and subtask state.
- Persistent task identifiers and revisions.
- Native todo operations.
- Basic Manager orchestration.
- Worker execution abstraction.
- Scoped worker execution packages.

### Context infrastructure

- Context budget estimation.
- Context preflight guard.
- Context assembly.
- Worker-level compaction.
- Persistent source references.
- Context epoch tracking.

### Manager continuity

- Manager state reconstruction.
- Project knowledge retrieval.
- Task checkpoints.
- Structured worker submissions.
- Manager-reviewed subtask completion.

### Branch management

- Explicit worker branch signals.
- Inferred branch boundaries.
- Branch lifecycle.
- Summary generation.
- Transactional folding.
- Restoration of original records.

### Scheduling

- Dependency graph.
- Sequential execution.
- Execution queues.
- Parallel scheduling.
- Configurable concurrency.
- Provider capability awareness.
- Resource-conflict handling.

### Advanced orchestration

- Background review jobs.
- Worker recovery and replacement.
- Independent completion assessment.
- User approval workflow.
- Task rollover.
- Persistent Context Inspector.

These are architectural groupings, not mandatory release boundaries. The implementation agent should determine the actual milestones and sprint allocation based on the current project state.

### 18.1 MVP implementation approach (added 2026-12-09)

After the rescope, only part of the groupings above is in the MVP. Sequencing follows `docs/MASTER-SPEC.md` section 7 and `docs/DYNAMIC-SCRUM.md` section 5.3:

- **Retained, built first:** "Context infrastructure" (budget estimation, preflight guard, context assembly, persistent source references) and "Branch management" (branch lifecycle, summary generation, transactional folding, restoration of original records), applied to a single agent conversation. Worker-level compaction becomes single-agent last-resort compaction.
- **Validated before more is built:** the EXP-1 experiment (spec section 6.10) compares outcomes with and without folding and truncation and gates the rest.
- **Reduced:** "Manager continuity" becomes project memory (typed entries with provenance and revisions) plus ledger-based reconstruction; there is no Manager state, task checkpoint, or Manager-reviewed completion.
- **Deferred:** "Foundation" (structured task/subtask state, Manager orchestration, worker abstraction, scoped execution packages), "Scheduling" (all of it), and "Advanced orchestration" (background review jobs, worker replacement, independent completion assessment, user approval workflow, task rollover, full Context Inspector). The persistent Context Inspector is replaced by a basic inspector.

---

### 18.2 Research refinements (2026-12-18, D-063)

This extends the design reference only; `MASTER-SPEC.md` §6.11 controls current MVP experiments, and §8.1 remains deferred. EXP-1 is not modified.

- Manager state contains authoritative requirements, dependencies, accepted decisions, task revisions, evidence links, unresolved issues and current approval status. Worker traces remain in an immutable, recallable ledger, not copied into Manager context by default.
- Spawn workers sequentially with a fresh scoped package: goal, approved relevant constraints, limited file/knowledge references, allowed tools, budgets, acceptance criteria and prior relevant verified findings. Use the same loaded model by default.
- A submission carries outcome, changed files and versions, commands/result status, actual verification evidence, open failures, confidence/assumptions and ledger IDs. Mechanical facts come from runtime records, not the worker's textual claim; unknown or unverifiable evidence stays explicit. Manager can request bounded recall or a follow-up worker.
- Rust owns allowed phase transitions, dependency readiness, retry/rollover limits and evidence-based completion checkpoints. The model proposes, reasons, implements and reviews; only the user or authorized policy can approve actions. Denied operations cannot be reinterpreted or bypassed.
- Keep bounded layers (ledger, branch fold, task state, project memory), no indefinitely expanding summary of every branch. Use transparent/hybrid compaction only if validated in EXP-2; advanced knowledge consolidation is a separate deferred experiment.
- EXP-6 compares single agent, broadly shared history, fresh isolated workers and scoped verified handoffs on paired tasks. Record success, process adherence, repeated mistakes, information transfer, total tokens and wall time. No concurrent inference or dedicated compactor is needed for the initial comparison.

## 19. Acceptance Criteria for the Overall Architecture

The architecture should eventually satisfy the following scenarios.

> **MVP note (2026-12-09):** Scenario A is operationalized for the MVP by the EXP-1 experiment (spec section 6.10) in single-agent form. Scenario G is retained. Scenario B is retained only as single-agent compaction. Scenarios C, D, E, F, and H depend on deferred components. The MVP acceptance criteria live in `docs/MASTER-SPEC.md` section 6.

### Scenario A: Large project, small model

A user assigns a complex task in a large repository.

Catalysta investigates the repository, retrieves only relevant project knowledge, creates scoped subtasks, and delegates execution without requiring a worker to load the entire project history.

### Scenario B: Worker context exhaustion

A worker approaches its context limit while implementing a feature.

Catalysta checkpoints its progress, compacts or reconstructs its context, and allows the worker to continue without losing important findings.

If necessary, a replacement worker can resume the subtask.

### Scenario C: Completed subtask

A worker submits a completed subtask.

The Manager reviews its findings and evidence, requests corrections if necessary, or accepts it and folds its context while preserving the original records.

### Scenario D: Multiple independent subtasks

The Manager identifies independent work and schedules it according to the user's concurrency settings.

Sequential mode executes one worker at a time. Parallel mode permits multiple eligible workers. Automatic mode respects available provider capacity.

### Scenario E: Long-running conversation

The user completes several tasks within the same conversation.

After each task is explicitly approved, Catalysta archives the task checkpoint, rebuilds Manager context, and awaits the next user-defined task without requiring a new conversation.

### Scenario F: User requests changes

The Manager presents a task completion proposal.

The user requests changes. Catalysta invalidates the proposal, reopens the necessary work, and continues the same task.

### Scenario G: Context recovery

The Manager or worker loses its active context.

Catalysta reconstructs the relevant working context from durable task state, validated summaries, project knowledge, and source records.

### Scenario H: No parallel model capacity

A user configures a local model that can only process one request at a time.

Catalysta queues eligible work, preserves dependency planning, and executes sequentially without attempting unsupported concurrent requests.

---

## 20. Final Architectural Principles

The following principles should guide all implementation decisions.

> **MVP note (2026-12-09):** Principles 3, 5, 8, 9, 10, and 12 apply to the MVP (principle 10 through project memory rather than a Manager). Principles 1, 2, 4, 6, 7, and 11 describe the deferred orchestration layer; sequential execution (7) is already the MVP behavior.

1. **Manager-first orchestration:** The Manager owns the overall task lifecycle and coordinates all workers.
2. **Isolated workers:** Every delegated subtask receives its own scoped execution context.
3. **Persistent state:** Application state must not depend on any individual LLM context window.
4. **Autonomous subtask management:** The Manager may create, review, complete, and fold subtasks without user approval.
5. **User-defined objectives:** The user's prompt remains the canonical definition of the task.
6. **Dependency awareness:** The Manager determines prerequisites and execution order.
7. **Configurable concurrency:** Sequential execution must be fully supported and should be the default.
8. **Recoverable execution:** Workers and Manager contexts must be reconstructable.
9. **Safe context management:** Folding and compaction must never destroy original source records.
10. **Project-wide continuity:** The Manager maintains project awareness through structured memory and retrieval.
11. **Explicit approval:** Overall task completion and rollover always require user approval.
12. **Separation of responsibilities:** Orchestration, scheduling, memory, context management, execution, and approval should remain distinct architectural concerns.

**The intended result is a system where the Manager can coordinate work indefinitely, workers can be created and replaced as needed, and context can be continuously reconstructed without losing project continuity.**

Catalysta should make the size of an individual model's context window a manageable execution constraint rather than a fundamental limitation on the size or duration of a project.