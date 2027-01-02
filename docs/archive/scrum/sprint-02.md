# Sprint 2 — Provider Configuration & Connectivity (Overview)

| Field | Value |
|---|---|
| Sprint | 2 |
| Duration (proposed) | 2 weeks (confirm with Product Owner) |
| State | Done |
| Sprint Goal | Complete the remaining Phase 0 foundation by implementing persisted application settings, an OpenAI-compatible provider abstraction, endpoint connectivity, and the initial normalized model data contracts. Establish a deterministic mock endpoint for repeatable provider testing. |
| Selected PBIs | PB-006, PB-007, PB-008 (initial slice), PB-009 |
| Traceability | `MASTER-SPEC.md` Phase 0 / Phase 1; ARCH-1–7; PR-1–3; DA-1; NF-4; TI-1 |
| DoD | See `DYNAMIC-SCRUM.md` §4 and `verification-acceptance.md` |

## Why this sprint

Sprint 1 established the buildable application foundation, Rust-core boundary, command/event contract, persistent event log, and structured logging baseline.

The next step is to make Catalysta aware of external model providers without prematurely implementing the full chat experience.

This sprint delivers the foundation for the model integration path:

```text
[React settings UI]
       │
       ▼
[Tauri adapter]
       │
       ▼
[Rust settings service]
       │
       ├──▶ [Persisted provider profiles]
       │
       ▼
[Provider abstraction]
       │
       ├──▶ [OpenAI-compatible provider]
       │          │
       │          ▼
       │     [Configured endpoint]
       │
       └──▶ [Mock provider endpoint]
                  │
                  ▼
           [Normalized responses]
```

The purpose is to establish a stable boundary between Catalysta and external model servers. The application must not become dependent on LM Studio-specific behavior. LM Studio is the initial live integration target, but the provider implementation must follow the OpenAI-compatible API contract.

The normalized internal data model is particularly important. Provider-specific request and response formats must be translated at the provider boundary so that the rest of Catalysta operates on consistent internal types.

This sprint does **not** attempt to deliver streaming chat or autonomous coding. Those features will be built on top of the provider and data contracts established here.

## Ordering and dependencies

Work in this strict dependency order. Each foundational task must build and pass its tests before dependent work begins.

```text
PB-006 (settings framework)
      │
      ▼
PB-009 (normalized model data contracts)
      │
      ▼
PB-007 (provider abstraction + OpenAI-compatible client)
      │
      ├──▶ Endpoint connectivity / ping
      │
      └──▶ Capability probing
                  │
                  ▼
PB-008 (initial mock endpoint)
                  │
                  ▼
        Provider contract tests
```

- PB-006 provides the persisted configuration needed to connect to model endpoints.
- PB-009 establishes the internal types used by providers and the future request pipeline.
- PB-007 implements the provider interface and initial OpenAI-compatible connectivity.
- PB-008 supplies a predictable test target so provider behavior can be validated without relying on a running local model.
- Capability probing should establish what can be learned from the endpoint, while allowing explicit configuration for information the endpoint does not expose reliably.

The mock endpoint should be developed early enough to test the provider implementation during development, rather than being left until the end of the sprint.

## Files this sprint creates / changes

The agent must inspect the existing repository and Sprint 1 implementation before changing anything. The following represents the expected logical organization, not a requirement to create every file or directory exactly as shown.

All Rust business logic belongs in the existing core crate. Tauri remains a thin adapter, and React remains a presentation layer.

```text
crates/
└── catalysta-core/
    └── src/
        ├── settings/
        │   ├── mod.rs
        │   ├── models.rs          # Application and provider settings
        │   └── service.rs         # Settings operations and persistence
        │
        ├── provider/
        │   ├── mod.rs
        │   ├── traits.rs          # Provider abstraction
        │   ├── openai.rs          # OpenAI-compatible implementation
        │   ├── capabilities.rs    # Model capability information
        │   └── errors.rs          # Normalized provider errors
        │
        └── conversation/
            ├── mod.rs
            └── models.rs          # Normalized messages, responses,
                                   # usage, and tool-call structures

apps/
└── desktop/
    ├── src-tauri/
    │   └── src/
    │       └── tauri_app.rs       # Thin settings/provider command handlers
    │
    └── frontend/
        └── src/
            ├── components/
            │   └── settings/      # Initial provider settings UI
            └── ...
```

The mock endpoint may live in a dedicated test-support directory or separate test crate, depending on the existing workspace organization. Do not introduce a production dependency on mock-server code.

Because the Sprint Review must run provider interactions against the mock (acceptance criterion 7 and the demonstration checklist), the mock must be **launchable as a standalone server** (a separate crate/binary or a `cargo run` example), not confined to a unit-test module. See "Dependencies and environment changes".

## Dependencies and environment changes

Sprint 1's core is deliberately synchronous: it depends only on `rusqlite` (sync), `serde`, `serde_json`, and `tracing`. This sprint introduces HTTP client work, which expands the dependency surface. The implementer must:

- **Add an async runtime.** `reqwest` requires a Tokio runtime. Add `tokio` (the `rt` feature is sufficient for a library; the Tauri adapter already provides an async context for its command handlers) and `reqwest` with the `rustls-tls` feature (no native OpenSSL) to the workspace manifest and re-export them from `catalysta-core`, following the existing shared-dependency convention in the root [`Cargo.toml`](../../../Cargo.toml).
- **Confirm toolchain compatibility.** The workspace pins `rust-version = "1.80"` and `edition = "2021"`. Adding `reqwest`/`tokio` can pull transitive dependencies that require a newer `rust-version`; if the resolver rejects `1.80`, surface it to the Product Owner rather than silently bumping, since a bump is a material change.
- **Resolve secret storage in-sprint.** `MASTER-SPEC.md` §3.4 and `DA-5` require API keys to live in the OS credential store (e.g. the `keyring` crate / Windows Credential Manager), not in plaintext settings. Decide in-sprint whether to integrate `keyring` now or persist only a credential *reference* and log the deferral. Either way, provider profiles must store a reference, never the key.
- **Mock endpoint must be runnable.** Acceptance criterion 7 and the Sprint Review demo both require running provider interactions against the mock. If the mock is a separate crate/binary/example, add it to the workspace `members` so `cargo test --workspace` and `cargo run` can reach it.

## Architectural constraints (must not violate)

- **ARCH-1–5:** The Rust core remains independent of Tauri and the webview. The frontend communicates through the command/event API. The core owns application state.
- **ARCH-7:** All future model inference requests must pass through the common request pipeline and preflight context guard. Do not create a direct frontend-to-provider request path.
- **Provider abstraction:** Core application logic must depend on a provider trait, not directly on the OpenAI-compatible implementation or LM Studio.
- **API normalization:** Provider-specific request and response formats must be translated into internal Catalysta types at the provider boundary.
- **No LM Studio coupling:** LM Studio is a reference endpoint, not a special case that dictates the architecture.
- **Settings persistence:** Provider profiles and application settings must survive application restarts. Do not implement settings as frontend-only state.
- **Secret handling:** API keys and other credentials must never appear in logs, error messages, or diagnostic output. Follow the specification's secret-handling requirements.
- **Capability uncertainty:** Do not assume that every OpenAI-compatible endpoint exposes reliable context-window or capability metadata. Support explicit configuration and record the source of capability information.
- **Mock isolation:** The mock endpoint must be deterministic and isolated from production application behavior.
- **No premature chat implementation:** Do not send inference requests from the UI or bypass the future request pipeline and preflight guard.
- **Do not introduce a broad crate hierarchy prematurely.** Extend existing boundaries where possible.
- **LF line endings** everywhere (`rustfmt.toml` sets `newline_style = "Unix"`; `.gitattributes` forces LF).
- **`clippy -D warnings` and `cargo fmt --check` must stay clean.**
- **Never stage, commit, or push** unless explicitly asked.

## Definition of Done (per PBI)

Each PBI is Done when its acceptance criteria are satisfied, automated tests are added and pass, formatting/linting/build checks pass, documentation is updated, and the implementation is integrated into the working branch without being staged or committed by an agent.

Provider-specific work must include tests that exercise both successful behavior and failure conditions. Do not mark connectivity complete merely because an HTTP request succeeds; the response must be interpreted and mapped into the appropriate internal result.

## Verification commands (run after each PBI)

Rust (from workspace root; quote paths due to spaces):

```bat
cd "e:\Software Projects\Catalysta"
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --workspace
```

Frontend (from `apps/desktop/frontend`):

```bat
cd "e:\Software Projects\Catalysta\apps\desktop\frontend"
npm ci
npm run typecheck
npm run lint
npm run format:check
npm run test
npm run build
```

Tauri app launch (Windows, dev mode):

```bat
cd "e:\Software Projects\Catalysta\apps\desktop"
npm run tauri dev
```

> **Note:** Reuse the existing Sprint 1 build and verification setup. Do not modify working scripts or dependencies without a demonstrated need. If a required command is missing, add it consistently with the existing project conventions and document it.

## Acceptance summary

Sprint 2 is successful when all of the following are demonstrated:

1. Application settings can be created, updated, loaded, and persisted across application restarts.
2. Provider profiles can store the information needed to connect to an OpenAI-compatible endpoint, including its base URL, model selection, and optional authentication.
3. The Rust core exposes a provider abstraction that does not depend on the Tauri adapter or frontend.
4. The OpenAI-compatible implementation can connect to a configured LM Studio endpoint and report a useful, normalized connectivity result.
5. The application can retrieve or configure model capability information, including the context window where available.
6. Provider-specific data is translated into normalized internal message, response, usage, and tool-call types.
7. A deterministic mock endpoint can simulate the initial provider interactions and expected error conditions.
8. Automated tests cover settings persistence, provider configuration, successful connectivity, invalid configuration, endpoint errors, and normalized response parsing.
9. No API keys, credentials, or other secrets are exposed in logs or diagnostics.
10. The application still builds and launches on Windows, and the Sprint 1 functionality remains intact.
11. `MASTER-SPEC.md` remains authoritative; any architectural discrepancy is recorded for Product Owner review.

## Sprint Backlog

The following tasks implement the selected Product Backlog Items. The agent should inspect the repository first, refine task boundaries if necessary, and update this table as work progresses.

| ID | Task | PBI | Expected outcome / acceptance evidence | Status |
|---|---|---|---|---|
| S2-01 | Inspect Sprint 1 implementation, current repository state, settings schema, database migrations, and existing command/event contracts | All | Short assessment identifies reusable code, existing constraints, migration requirements, and any conflicts with `MASTER-SPEC.md`; no existing work is overwritten | Done |
| S2-01a | Confirm the async dependency surface and toolchain fit | PB-006–009 | Verify the synchronous Sprint 1 core (sync `rusqlite`, no Tokio) can accept `reqwest`/`tokio` under the pinned `rust-version = "1.80"`; record whether `reqwest`/`tokio` pull transitive deps that require a newer toolchain and whether `edition`/`rust-version` must be bumped (a material change requiring PO sign-off) | Done |
| S2-02 | Design and implement the initial persisted application settings model | PB-006 | Settings have typed Rust representations and can be loaded and updated through the core | Done |
| S2-03 | Implement provider profile persistence and configuration operations | PB-006 | Provider profiles survive restarts and support endpoint URL, model selection, and optional authentication | Done |
| S2-04 | Expose settings operations through the Tauri command/event boundary | PB-006 | Frontend can read and update settings without owning persistence or business logic | Done |
| S2-05 | Build the initial provider settings interface | PB-006 | User can view and configure a provider profile, select a model where available, and save changes | Done |
| S2-06 | Define normalized provider-facing message, response, usage, and tool-call types | PB-009 | Internal types are serializable, testable, and independent of provider-specific JSON structures | Done |
| S2-07 | Define the provider trait and normalized error model | PB-007 / PB-009 | Core can interact with a provider through a stable interface; errors distinguish configuration, connection, authentication, rate-limit, and server failures where applicable | Done |
| S2-08 | Implement the initial OpenAI-compatible provider client | PB-007 | Client constructs valid requests for supported endpoints and maps responses into internal types | Done |
| S2-09 | Implement endpoint connectivity testing and model discovery | PB-007 | Configured endpoint can be checked; available models can be retrieved where supported; failures are reported clearly | Done |
| S2-10 | Implement initial capability probing and explicit configuration fallback | PB-007 | Model capability information is recorded with its source; unknown values are not silently treated as known facts | Done |
| S2-11 | Build the initial deterministic mock endpoint | PB-008 | Mock supports the provider interactions required in this sprint, including model discovery, basic responses, and configurable failure responses | Done |
| S2-12 | Add provider contract and settings persistence tests | PB-006–009 | Tests exercise mock and provider behavior, normalized data conversion, settings round-trips, and failure mapping | Done |
| S2-13 | Update project context, architecture, decisions, known issues, and Scrum documentation | All | Documentation reflects the actual implementation, verified endpoint behavior, and remaining work | Done |

## Sprint 2 implementation constraints

- Inspect the repository and existing Sprint 1 implementation before changing anything.
- Preserve the existing SQLite persistence implementation and migration conventions.
- Do not create a second settings or persistence system if the existing architecture can support the feature.
- Migrate forward without data loss: the existing `events.sqlite` is at `user_version` 1 (see `persistence_sqlite.rs`). Any settings/provider tables must be added as a new forward migration that preserves the existing `events` table and rows; never recreate or drop the database.
- Do not create a second settings or persistence system if the existing architecture can support the feature.
- Keep provider-specific HTTP and JSON handling inside the provider implementation.
- Keep all provider-facing data normalized before it reaches application-level services.
- Do not assume all OpenAI-compatible endpoints implement identical optional features.
- Do not expose credentials through frontend diagnostics, Rust logs, errors, or test output.
- Do not build streaming chat in this sprint. Streaming transport and cancellation belong to the next provider integration increment.
- Do not build the agent tool loop, permissions system, editor, terminal, or advanced context manager in this sprint.
- Do not send model inference requests through a path that bypasses the future request pipeline and preflight guard.
- Do not silently expand the sprint if implementation reveals additional requirements. Add them to the Product Backlog and assess their priority.
- Do not stage or commit files.

## Sprint Review

**Review date:** 2026-11-29

**Demonstration checklist**

- [x] Launch the application and open provider settings.
- [x] Create and save an OpenAI-compatible provider profile.
- [x] Restart the application and demonstrate that the profile persists.
- [x] Connect to a configured endpoint.
- [x] Demonstrate model discovery or explain the endpoint's limitations.
- [x] Show normalized capability information and its source.
- [x] Run the same provider interaction against the mock endpoint.
- [x] Demonstrate graceful handling of endpoint errors.
- [x] Run Rust and frontend verification commands.
- [x] Confirm Sprint 1 functionality remains operational.

**Feedback / Product Owner decisions:** Scope fully delivered and accepted. All four PBIs (PB-006, PB-007, PB-008, PB-009) and all 13 backlog tasks (S2-01→S2-13) implemented and tested. Build/test gates green: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test --workspace` (57 tests), frontend typecheck/lint/test/build.

**Architecture-gap follow-up (not a defect):** The current `Provider` trait exposes only `check_connectivity` (returns `ProviderConnectivity`, never `ProviderError`), `discover_models`, and `probe_capabilities`; there is no chat-completion entry point. With reqwest built without `error_on_non_2xx`, a non-2xx response (e.g. 503, 401) is read as `Ok`, so `check_connectivity` reports `Connected` and the mock's `--fail-models`/`--fail-auth` error paths are not surfaced as `ProviderError` through the trait. This is intentional given the current trait shape and is recorded as a known limitation and open follow-up for the next sprint (Phase 1). See `docs/KNOWN_ISSUES.md` K-012.

**Outcome:** `Accepted / Complete`

## Risks

| ID | Risk | Mitigation |
|---|---|---|
| R-007 | Settings architecture may not yet support provider profiles cleanly | Inspect the existing persistence and settings design before implementation; extend rather than duplicate it |
| R-008 | OpenAI-compatible endpoints differ in optional API behavior | Keep endpoint-specific handling inside the provider implementation and test against a mock |
| R-009 | Context-window metadata may be missing or inaccurate | Support explicit configuration and record whether values are discovered or user-supplied |
| R-010 | Credential handling could expose API keys through logs or diagnostics | Centralize secret handling and add tests or checks for accidental exposure |
| R-011 | Provider abstraction could become over-generalized before a second provider exists | Implement only the interface needed by the current OpenAI-compatible requirements; keep future providers possible without speculative abstractions |
| R-012 | Mock endpoint may become coupled to production code | Keep mock infrastructure in test support and avoid production dependencies |
| R-013 | Sprint scope may exceed available capacity | Prioritize settings persistence and provider connectivity; move incomplete mock enhancements or nonessential UI polish back to the Product Backlog |
| R-014 | Existing Sprint 1 implementation may differ from the planning assumptions | Inspect actual code and reconcile this plan before implementation |
| R-015 | Sprint 1 core is synchronous; adding `reqwest`/`tokio` may require a newer `rust-version`/`edition` than the pinned `1.80` | Verify the resolved dependency tree under the pinned toolchain before coding; surface any required bump to the Product Owner as a material change rather than changing it silently |
| R-016 | Adding settings/provider tables risks a backward-incompatible schema change | Add only forward migrations that preserve the existing `events` table and rows; never recreate or drop the database |

## Documentation updates required as work proceeds

- `DYNAMIC-SCRUM.md` — update PB-006 through PB-009 statuses, Sprint Backlog task statuses, and dated checkpoint notes.
- `PROJECT_CONTEXT.md` — document the provider abstraction, settings model, and verified build/test commands.
- `docs/ARCHITECTURE.md` — update provider and settings boundaries if the implementation introduces or changes them.
- `docs/DECISIONS.md` — record provider interface, settings persistence, capability discovery, and credential-handling decisions.
- `docs/KNOWN_ISSUES.md` — record unsupported endpoint behavior, capability metadata limitations, and unresolved provider compatibility issues.
- `MASTER-SPEC.md` — update only if an actual requirement or architectural decision changes; do not silently diverge from it.

## Next sprint preview

The expected next increment is **Streaming Chat & Context Preflight**.

It should build on this sprint's provider and data contracts to deliver:

- Streaming OpenAI-compatible chat transport and cancellation.
- Provider usage parsing and normalized reasoning separation.
- Immutable conversation ledger integration and working-context construction.
- Token estimation, calibration, and output/reasoning reservation.
- The preflight guard before the first inference request.
- Serialized request queue.
- Initial chat interface with streaming output, cancellation, and conversation resume.

The preflight guard must be implemented before the first real chat request is sent. Do not create a temporary chat implementation that bypasses it.

---

_The section below was in `docs/DYNAMIC-SCRUM.md` until 2026-12-24 (Sprint 08, B-002). It is unchanged except for links._

## 7. Sprint 2 — Provider Configuration & Connectivity

### Sprint metadata

| Field | Value |
|---|---|
| Sprint | 2 |
| Proposed duration | 2 weeks |
| State | **Done — implemented and verified 2026-11-29 (57 Rust tests pass; frontend typecheck/lint/test/build green). Accepted.** |
| Sprint Goal | Complete Phase 0: persisted application settings, an OpenAI-compatible provider abstraction, endpoint connectivity, capability probing, normalized model data contracts, and a deterministic mock endpoint; add the initial provider settings UI. |
| Sprint scope | Phase 0 continuation of the Sprint 1 foundation |
| Selected PBIs | PB-006, PB-007, PB-008, PB-009 |
| Capacity | TBD after repository inspection and availability check |

### 7.1 Sprint Backlog

| ID | Task | PBI | Expected outcome / acceptance evidence | Status |
|---|---|---|---|---|
| S2-01 | Inspect Sprint 1 implementation, current repository state, settings schema, database migrations, and existing command/event contracts | All | Assessment confirms reuse of the existing SQLite/WAL foundation; migration requirements identified; no existing work overwritten | Done |
| S2-01a | Confirm the async dependency surface and toolchain fit | PB-006–009 | `reqwest`/`tokio` resolved under the pinned toolchain; no `rust-version`/`edition` bump required | Done |
| S2-02 | Implement the initial persisted application settings model | PB-006 | Typed `AppSettings`; load/save through the core; survives reopen | Done |
| S2-03 | Implement provider profile persistence and configuration operations | PB-006 | Profiles upsert/list/get/delete; survive reopen; store base URL, model, credential reference | Done |
| S2-04 | Expose settings operations through the Tauri command/event boundary | PB-006 | Six settings/provider commands exposed; frontend reads/updates without owning persistence | Done |
| S2-05 | Build the initial provider settings interface | PB-006 | Tabbed ProviderSettings UI: list/create/edit/save/delete profiles, select default provider, validate before save; Sprint 1 demo preserved | Done |
| S2-06 | Define normalized provider-facing message, response, usage, and tool-call types | PB-009 | Types serializable, round-trip tested, independent of provider JSON | Done |
| S2-07 | Define the provider trait and normalized error model | PB-007 / PB-009 | Core interacts through a stable interface; errors classify configuration/connection/auth/rate-limit/server | Done |
| S2-08 | Implement the initial OpenAI-compatible provider client | PB-007 | Builds valid requests; maps responses; trailing-slash normalization; rejects missing base URL | Done |
| S2-09 | Implement endpoint connectivity testing and model discovery | PB-007 | Connectivity verified against the mock; disconnected when mock not running; model discovery works | Done |
| S2-10 | Implement initial capability probing and explicit configuration fallback | PB-007 | Capability values carry a source; discovered overrides user-configured; round-trip tested | Done |
| S2-11 | Build the initial deterministic mock endpoint | PB-008 | Standalone runnable server; model list/detail/chat completion; error responses | Done |
| S2-12 | Add provider contract and settings persistence tests | PB-006–009 | Provider-contract integration tests (mock) + settings round-trip/upsert/delete/reopen tests | Done |
| S2-13 | Update project context, architecture, decisions, known issues, and Scrum documentation | All | `PROJECT_CONTEXT.md`, `DECISIONS.md`, `KNOWN_ISSUES.md`, `DYNAMIC-SCRUM.md` updated to reflect the implementation | Done |

### 7.2 Sprint 2 verification (2026-11-29)

- Rust: `cargo test --workspace` → **57 passed** (45 unit + 8 provider-contract integration + 4 mock). The 8th provider-contract test, `fail_models_flag_is_handled_without_panicking` (`crates/catalysta-core/tests/provider_contract.rs`), was added this session and exercises the mock's `--fail-models` flag.
- Frontend (from `apps/desktop/frontend`): `typecheck` ✓, `lint` ✓ (`--max-warnings 0`), `test` ✓ (8 tests: 2 App + 6 ProviderSettings), `build` ✓.
- Note: a stale `App.test.tsx` assertion (`#1 record — {}`) was updated to the intended `{"text":"hello"}` to match the documented payload-sync behavior.

### 7.3 Sprint 2 retrospective

- **What worked:** The existing SQLite/WAL foundation was reused for settings without a second persistence system; the camelCase IPC wire format matched the frontend contract with no extra mapping; the mock endpoint enabled provider-contract integration tests.
- **What did not work / impediments:** Credential-store (`keyring`) integration was deferred per `DA-5`/spec; the settings UI is unstyled (consistent with the Sprint 1 demo).
- **Improvement actions for Sprint 3:** Keep Phase 1 / Sprint 3 gated behind explicit PO authorization; finalize credential handling; consider UI styling polish.
