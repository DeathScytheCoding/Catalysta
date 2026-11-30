# Catalysta — Sprint 1 Planning Documents

> These documents are authored in **Architect mode** and are meant to be consumed
> by a **Code-mode agent** that implements Sprint 1. They are detailed and
> self-contained: an agent should be able to start from `sprint-1.md` and work
> through the PBI plans without re-deriving the spec.

## Authority hierarchy

1. [`../docs/MASTER-SPEC.md`](../docs/MASTER-SPEC.md) (v2.0) — authoritative product scope, architecture, requirements, acceptance criteria.
2. [`../docs/DYNAMIC-SCRUM.md`](../docs/DYNAMIC-SCRUM.md) — Scrum backlog and Sprint 1 plan (subordinate to the spec).
3. `../PROJECT_CONTEXT.md` — repo layout, build/test commands, conventions, environment notes.
4. These documents — the actionable implementation breakdown for the current sprint.

If any conflict appears, follow the spec, record the discrepancy in the Decisions Log, and continue.

## What state the repo is in (verified 2026-11-28)

- Cargo workspace root: `Cargo.toml` with a single member, `crates/smoke` (a toolchain-verification crate with no product logic).
- Frontend scaffold exists at `apps/desktop/frontend/` (React 18 + TypeScript 5.7 + Vite 5). It builds, lints, typechecks, and tests pass.
- **No `apps/desktop/src-tauri/` backend exists yet.** The `.gitignore` already references `/src-tauri/gen/schemas/`, so the layout is anticipated but not built.
- CI (`.github/workflows/ci.yml`) runs Rust (build, fmt, clippy `-D warnings`, test) and frontend (typecheck, lint, format:check, test, build) on `windows-latest`.
- Toolchain pinned via `rust-toolchain.toml` (stable) and `rustfmt.toml` (LF, width 100).
- `rust-version` is `1.80` in the workspace manifest; CI uses `stable`.
- No SQLite, no event log, no persistence, no command/event contract, no provider, no chat, no editor yet.

## Sprint 1 scope (from `DYNAMIC-SCRUM.md` §6)

A deliberately small, testable slice of Phase 0. Selected PBIs:

| PBI | Title | Traceability |
|---|---|---|
| PB-001 | Establish workspace structure and a buildable Tauri + React/TS + Rust shell | Phase 0; ARCH-1–5; D2 |
| PB-002 | Define the UI-agnostic Rust core command/event contract and Tauri IPC boundary | ARCH-1–5 |
| PB-003 | Append-only, sequence-numbered, persisted event log from the first milestone | ARCH-3; DA-3 |
| PB-005 | Structured logging, diagnostics foundation, secret-redaction conventions | NF-4; DA-5 |

**Explicitly NOT in Sprint 1:** provider connectivity, SQLite-backed app settings, chat, editor, context management, tools, permissions, orchestration, and any post-MVP item (§8).

## Sprint Goal

Establish a buildable application foundation with a clean **Rust-core / Tauri-adapter / React-frontend** boundary, and prove that the core can **persist and replay a minimal ordered event stream**.

## These documents

| File | Purpose |
|---|---|
| [`sprint-1.md`](sprint-1.md) | Sprint overview, goal, constraints, ordering, dependencies, risks, acceptance summary. Read this first. |
| [`pb-001-workspace-shell.md`](pb-001-workspace-shell.md) | Scaffold `apps/desktop/src-tauri/` and a runnable Tauri shell; split Tauri from core. |
| [`pb-002-command-event-contract.md`](pb-002-command-event-contract.md) | Define shared, serializable command and event types; no business logic in the adapter. |
| [`pb-003-event-log-persistence.md`](pb-003-event-log-persistence.md) | Sequence-numbered event envelope, append-only persistence seam, round-trip across restart. |
| [`pb-005-logging.md`](pb-005-logging.md) | Structured logging baseline with secret-safe conventions. |
| [`verification-acceptance.md`](verification-acceptance.md) | Exact commands, test coverage checklist, and the 10 Sprint 1 acceptance criteria. |

## How an agent should use these documents

1. Read `sprint-1.md` for the overall shape and constraints.
2. Follow the PBI plans in dependency order (PB-001 → PB-002 → PB-003 → PB-005).
3. Each PBI plan lists: objective, inputs/outputs, file-by-file changes, tests, and a "Done" checklist.
4. Keep every change small and independently testable. Do not broaden scope.
5. Run the verification commands after each PBI; record actual exit codes (never claim a check passed without running it).
6. Update `../docs/DYNAMIC-SCRUM.md` (Sprint Backlog statuses), `../PROJECT_CONTEXT.md`, and `../docs/` (DECISIONS / KNOWN_ISSUES) as decisions are made.
7. Do **not** stage, commit, or push unless explicitly asked.

## Open questions for the Product Owner

These do **not** block Sprint 1 work. The plans choose the simplest compliant option and record the assumption.

1. **Sprint duration / start date** — default proposed is two weeks (see `DYNAMIC-SCRUM.md` §7, Q-001).
2. **Application name / branding** — use the internal package name `catalysta` until confirmed (see `DYNAMIC-SCRUM.md` §7, R-005).
3. Minimum supported context window and initial syntax-highlighting languages are Phase 1+ concerns and do not affect foundation work.
