# PB-005 — Add structured logging, diagnostics foundation, and secret-redaction conventions

- **Priority:** P0
- **Estimate:** 3 points (provisional)
- **Status:** To Do
- **Traceability:** NF-4; DA-5
- **Depends on:** none (independent of PB-002/PB-003)

## Objective

Add a structured logging baseline to `catalysta-core` using `tracing`, wire it into the Tauri adapter, and establish secret-redaction conventions so credentials never reach logs. This satisfies NF-4 (structured logging, redacting secrets) and DA-5 (secrets redacted from logs and events).

## Definition of Done

- Core and adapter emit structured logs.
- No credentials or secret values are logged (API keys, tokens, passwords).
- Logging is initialized once and is safe to call multiple times.
- Logs are emitted from the demonstrator command/event flow.
- `cargo fmt --check` + `cargo clippy -D warnings` + `cargo test` pass.

## Inputs

- `crates/catalysta-core/` (PB-001).
- `docs/MASTER-SPEC.md` NF-4, DA-5.

## Step-by-step

### 1. Logging module (`crates/catalysta-core/src/logging.rs`)

- Depend on `tracing` and `tracing-subscriber`.
- Provide `pub fn init(level: &str)` (or a `tracing_subscriber::fmt` builder) that:
  - initializes a subscriber once (guard against double-init with an `Once`).
  - uses a `FmtSubscriber` with a JSON or text format.
  - includes a **redaction layer** that scrubs keys named `password`, `token`, `api_key`, `secret`, `authorization`, and any value flagged secret.
- Keep the module free of Tauri dependencies.

### 2. Redaction layer

- Implement a redactor (a `tracing-subscriber` field visitor or a simple wrapper) that rewrites values for the sensitive key set to `[REDACTED]`.
- For events, ensure the `Event.payload` from PB-003 does not contain secrets before logging (log the event with a sanitized view, or assert payload fields are non-secret). Record this convention in `docs/DECISIONS.md`.

### 3. Wire into the adapter (`apps/desktop/src-tauri/src/tauri_app.rs`)

- Call `catalysta_core::logging::init(...)` at app startup.
- Add `tracing::info!`/`debug!` calls around the demonstrator command and event flow.
- Ensure the binary has an entry point that initializes logging (in `main.rs` or the app builder).

### 4. Tests

- A unit test verifying the redactor replaces a sensitive value with `[REDACTED]`.
- A test verifying `init` is idempotent (safe to call twice).

## Acceptance evidence

- Run the app; confirm structured logs appear and no secrets are present.
- `cargo test --workspace` passes.

## Notes / assumptions

- Use `tracing` + `tracing-subscriber` (spec NF-4). Keep the subscriber format simple (text is fine for the sprint).
- Do not add file logging, sinks, or exporters unless needed for the demonstrator.
- Record the redaction key set in `docs/DECISIONS.md`.
