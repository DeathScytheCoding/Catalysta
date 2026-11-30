# Verification & Acceptance — Sprint 1

This document lists the exact commands and evidence required to prove Sprint 1 is Done. An agent must **run each command and record the actual exit code**. Never claim a check passed without executing it.

## Environment notes

- Workspace path contains spaces: `E:\Software Projects\Catalysta`. **Quote paths** in shell commands.
- `cmd.exe` does not support `&&`/`;` chaining like bash. Run verification commands individually.
- Rust installs to `~/.rustup/...`, not `~/.cargo/bin`, by default. If a tool is not on `PATH`, locate it under `~/.rustup/toolchains/<channel>-x86_64-pc-windows-gnu/bin/` or run `source ~/.cargo/env` in a new shell.
- Line endings must remain **LF** (`.gitattributes` forces LF; `rustfmt.toml` sets `newline_style = "Unix"`). New files must be authored LF.

## Commands

### Rust (from workspace root)

```bat
cd "e:\Software Projects\Catalysta"
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --workspace
```

Expected: all three exit `0`.

### Frontend (from frontend dir)

```bat
cd "e:\Software Projects\Catalysta\apps\desktop\frontend"
npm ci
npm run typecheck
npm run lint
npm run format:check
npm run test
```

Expected: all exit `0`.

### Tauri app launch (Windows, dev mode)

The frontend `package.json` and the Tauri `src-tauri/` directory are **siblings** under `apps/desktop/`. The `beforeDevCommand`/`beforeBuildCommand` in `tauri.conf.json` are resolved relative to `apps/desktop/`, so they target `./frontend` (not `../frontend`):

```bat
cd "e:\Software Projects\Catalysta\apps\desktop\src-tauri"
node "..\..\frontend\node_modules\@tauri-apps\cli\tauri.js" dev
```

or from the workspace root with `cargo` on `PATH`:

```bat
set "PATH=C:\Users\popcheese\.cargo\bin;C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin;%PATH%"
node "e:\Software Projects\Catalysta\apps\desktop\frontend\node_modules\@tauri-apps\cli\tauri.js" dev
```

Expected: `npm --prefix ./frontend run dev` builds the Vite frontend, the Rust binary builds, the SQLite database migrates to version 1, and the app stays running in dev mode.

> Verified 2026-11-28: the CLI builds, `beforeDevCommand` runs the Vite dev server, and the binary logs `Database migrated to version 1` and stays up. Note: `cargo` must be on `PATH` (rustup toolchain bin) or the CLI exits with "program not found".

## Test coverage checklist

All of the following must have automated tests that pass:

- [ ] **Event sequence ordering** — appending events yields strictly increasing sequence numbers; `read_all` returns them in order.
- [ ] **Persistence round-trip** — append to SQLite, drop connection, reopen, assert all events present in order (durability).
- [ ] **Storage-agnostic core** — `EventLog` logic works with an in-memory store injected via the `EventStore` trait.
- [ ] **Migration applies cleanly** on a fresh database.
- [ ] **Command/event contract serialization** — command + event types serialize to the expected JSON shapes.
- [ ] **Logging redaction** — sensitive values are replaced with `[REDACTED]`; `init` is idempotent.
- [ ] **Frontend demo** — the app renders the demo and (where feasible) the invoke path is wired.

## Sprint 1 acceptance criteria (from `DYNAMIC-SCRUM.md` §6.3)

Verify each and record pass/fail:

1. [ ] The desktop application builds and launches on the intended Windows development environment.
2. [ ] The Rust core can be built and tested without depending on the webview.
3. [ ] The frontend communicates with the core through the Tauri adapter; the adapter contains no product business logic.
4. [ ] A minimal command causes a typed, sequence-numbered event to be created and persisted.
5. [ ] The event can be read after restarting the application, with ordering preserved.
6. [ ] Automated tests cover event sequence ordering, persistence round-trip, and core behavior independent of the UI.
7. [ ] Structured logs are available and the logging conventions do not expose secrets.
8. [ ] Build / test / format commands are documented and repeatable.
9. [ ] `MASTER-SPEC.md` remains authoritative; any discovered architecture discrepancy is recorded for Product Owner review.
10. [ ] The user can inspect a working increment during the Sprint Review.

## Documentation updates (must be complete before claiming Done)

- [ ] `DYNAMIC-SCRUM.md` — update Sprint Backlog task statuses (S1-01…S1-11) and Product Backlog PBI statuses; add dated checkpoint notes (§6.5).
- [ ] `PROJECT_CONTEXT.md` — reflect the new crate layout, the `apps/desktop/src-tauri/` backend, and any build/run changes.
- [ ] `docs/DECISIONS.md` (create if absent) — crate boundaries, serde naming convention, persistence library, logging backend, smoke-crate removal.
- [ ] `docs/KNOWN_ISSUES.md` (create if absent) — any unresolved environmental or technical issues.

## Exit conditions

Sprint 1 is **not** Done if:

- Any verification command exits nonzero.
- The persistence round-trip criterion (#5) is faked with an in-memory store only. If it cannot be completed, the criterion is explicitly reported as incomplete (see PB-003 honesty clause).
- Business logic exists in the frontend or the Tauri adapter.
- Documentation is not updated.
