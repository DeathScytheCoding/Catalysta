# PB-001 — Establish workspace structure and a buildable Tauri + React/TS + Rust shell

- **Priority:** P0 (foundational / release-critical)
- **Estimate:** 5 points (provisional)
- **Status:** To Do
- **Traceability:** Phase 0; ARCH-1–5; PD-02
- **Depends on:** none (foundation)

## Objective

Scaffold `apps/desktop/src-tauri/` (Tauri 2 backend), wire it to the existing React frontend, and establish a clean boundary between the **Rust core library** (`crates/catalysta-core/`) and the **Tauri adapter** (`apps/desktop/src-tauri/`). Prove the app launches on Windows with the frontend and a runnable Rust binary.

## Definition of Done

- The desktop app builds and launches on Windows (`npm run tauri dev` or `cargo run` in `src-tauri`).
- The Rust core builds and unit-tests run **without** launching the UI.
- The frontend and Tauri adapter are separated from core business logic.
- CI still passes (Rust + frontend jobs).

## Inputs

- `Cargo.toml` (workspace root, member `crates/smoke`).
- `apps/desktop/frontend/` (existing React + TS + Vite app).
- `.gitignore` (already references `/src-tauri/gen/schemas/`).
- `docs/MASTER-SPEC.md` §3 (architecture), §3.6 (suggested crate layout).

## Step-by-step

### 1. Add the `catalysta-core` crate (UI-agnostic core boundary)

Create `crates/catalysta-core/`:

```
crates/catalysta-core/
├── Cargo.toml
└── src/
    ├── lib.rs
    └── demo.rs        # a trivial, deterministic function used only to exercise the pipeline
```

- `Cargo.toml`: `name = "catalysta-core"`, reuse `edition.workspace`, `rust-version.workspace`, `license.workspace`. Declare the core as a dependency of the Tauri crate. No Tauri dependency here.
- `lib.rs`: `pub mod demo;` and re-export the demo function.
- `demo.rs`: a pure function, e.g. `pub fn echo(input: &str) -> String { format!("catalysta-core: {input}") }`, with unit tests (like the smoke crate) proving the pipeline. This is a placeholder that PB-002/PB-003 will grow into real command/event logic.

Add to the workspace root `Cargo.toml` `members` array: `"crates/catalysta-core"`.

### 2. Remove or replace the `smoke` crate

The smoke crate exists only to verify the toolchain. At end of PB-001, either:
- delete `crates/smoke/` and remove it from `members`, or
- keep it only if it still provides value.

Prefer **deleting** it to avoid two near-empty crates. Record the decision in `docs/DECISIONS.md`. Update `Cargo.toml` members to:

```toml
members = [
    "crates/catalysta-core",
]
```

### 3. Scaffold `apps/desktop/src-tauri/`

Create the Tauri 2 backend following Tauri v2 conventions:

```
apps/desktop/src-tauri/
├── Cargo.toml
├── src/
│   ├── main.rs
│   └── tauri_app.rs
├── capabilities/
│   └── main-capability.json
└── tauri.conf.json
```

- `Cargo.toml`: package `name = "catalysta-desktop"`, depends on `tauri` (^2) with features `["shell"]` and `catalysta-core`. Configure `[build]` with `beforeDevCommand`/`beforeBuildCommand` pointing to the frontend (`npm run dev` / `npm run build`), and `target` for the platform. See Tauri v2 docs for exact shape.
- `src/main.rs`: thin entry point calling `catalysta_core::tauri_app::run()` (or the app builder).
- `src/tauri_app.rs`: the `tauri::Builder` setup. Register at least one demo command and one demo event. Keep all business logic in `catalysta-core`; the adapter only translates.
- `tauri.conf.json`: app name `catalysta`, window title, default size, and `security.capabilities` referencing `main-capability`. Configure the frontend URL (dev URL `http://localhost:5173` or the built dist).
- `capabilities/main-capability.json`: grant `core:default` and any permissions the demo needs.

### 4. Add Tauri frontend dependency and a minimal demo

- Add `@tauri-apps/api` as a dependency in `apps/desktop/frontend/package.json` (dev dependency). Confirm `npm ci` still works and the demo command is invocable.
- Extend the frontend `App.tsx` minimally so a user action in the webview can invoke a core command and render the returned event. **No business logic in the frontend** — it only sends a command and renders the payload. This satisfies the vertical demo flow (PB-003 task S1-08).

### 5. Verify

Run from the workspace root:

```bat
cd "e:\Software Projects\Catalysta"
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --workspace
```

From the frontend:

```bat
cd "e:\Software Projects\Catalysta\apps\desktop\frontend"
npm ci
npm run typecheck
npm run lint
npm run format:check
npm run test
```

Launch:

```bat
cd "e:\Software Projects\Catalysta\apps\desktop"
npm run tauri dev
```

Confirm the window opens and the demo command returns a value.

## Tests

- `catalysta-core` unit tests for the demo function (pipeline exercise).
- Frontend test asserting the demo renders (extend `App.test.tsx` if needed) — keep it trivial.

## Acceptance evidence

- App launches on Windows.
- Core unit tests pass without the UI.
- CI Rust + frontend jobs green.

## Notes / assumptions

- Uses the internal package name `catalysta` until branding is confirmed (R-005).
- If `npm run tauri dev` requires additional native build tools on Windows (Webview2 SDK), record it in `KNOWN_ISSUES.md` rather than blocking.
- Keep the Tauri config minimal; do not add plugins beyond what the demo needs.
