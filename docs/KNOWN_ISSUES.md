# Catalysta — Known Issues

> Environmental, technical, and process issues that are not yet resolved. This
> log is subordinate to [`MASTER-SPEC.md`](MASTER-SPEC.md). Record issues as
> they are discovered; keep entries concise and factual. Do not hide operational
> failures or claim a check passed without evidence.
>
> An agent must report environmental limitations separately (offline CI, missing
> toolchains, network restrictions) rather than hiding them.

## How to use this log

- One row per issue.
- Status values: `Open` (not resolved), `Mitigated` (workaround in place), `Resolved` (fixed, can be archived).
- Record the impact, the current workaround, and who owns follow-up.

## Issues

| ID | Date | Issue | Impact | Workaround / Follow-up | Status | Owner |
|---|------|-------|--------|------------------------|--------|-------|
| K-001 | 2026-11-28 | `apps/desktop/src-tauri/` backend does not exist yet. | Sprint 1 must scaffold the Tauri 2 shell from scratch. | Scaffolded in PB-001; workspace builds. Live launch (`npm run tauri dev`) not yet exercised in this environment. | Mitigated | Sprint 1 |
| K-002 | 2026-11-28 | App name/branding not confirmed. | Minor branding ambiguity only. | Use internal package name `catalysta`. | Mitigated | Product Owner |
| K-003 | 2026-11-28 | Windows native build tools for Tauri (Webview2 SDK) may be required. | `npm run tauri dev` may fail if the toolchain is missing. | Add in PB-001; if unavailable in this environment, rely on build/test commands and record the limitation. | Open | Sprint 1 |
| K-004 | 2026-11-28 | Workspace path contains spaces (`E:\Software Projects\Catalysta`). | Shell commands must quote paths; `cmd.exe` lacks `&&`/`;` chaining. | Quote paths; run verification commands individually. | Mitigated | All |
| K-005 | 2026-11-28 | Rust installs to `~/.rustup/...`, not `~/.cargo/bin`, by default. | Some tools may not be on `PATH`. | Locate under `~/.rustup/toolchains/...` or run `source ~/.cargo/env`. | Mitigated | All |
| K-006 | 2026-11-28 | Tauri adapter targets the Tauri 2.13 API, which changed several APIs since the scaffold was written (`path_resolver` removed, `generate_context!` needs `build.rs` + `OUT_DIR`, `app.run` needs a callback, deprecated `title`/`windowSettings` config removed). | Build was blocked until the adapter and `tauri.conf.json` were corrected. | Resolved during PB-001; see DECISIONS.md D-009–D-012. Monitor if Tauri is bumped. | Mitigated | Sprint 1 |
| K-007 | 2026-11-28 | Frontend tests run in jsdom, where the real Tauri IPC host (`@tauri-apps/api`) is unavailable; `listen`/`invoke` throw `transformCallback` errors. | Vitest reported an unhandled rejection from the component's effect. | Mock `@tauri-apps/api/core` and `@tauri-apps/api/event` in `src/setupTests.ts`; App tests verify the command→event flow with the mocks. | Mitigated | Sprint 1 |
| K-008 | 2026-11-29 | `App.test.tsx` asserted the demo rendered an empty `payload: {}`, but the demo's `onSubmit` (per the documented payload-sync fix) renders the full `{ "text": "hello" }`. | The stale assertion failed the frontend `test` gate after the settings UI was added. | Updated the assertion in `App.test.tsx` to expect `{"text":"hello"}` so the gate is green and matches the intended demo behavior. | Resolved | Sprint 2 |
| K-009 | 2026-11-29 | Provider profiles store a credential *reference*, not the API key; the OS credential store (`keyring`) is not yet integrated. | `DA-5` / `MASTER-SPEC.md` §3.4 require keys in the OS store. Until then, the reference is opaque and no key is persisted anywhere. | Credential reference is stored per D-015; `keyring` integration is a follow-up (see D-015, DYNAMIC-SCRUM §5.1 PB-006). | Open | Sprint 2 |
| K-010 | 2026-11-29 | The settings UI has no stylesheet yet; components render with class names but are unstyled. | Cosmetic only; no functional impact. Consistent with the existing Sprint 1 demo, which is also unstyled. | Add a stylesheet in a later polish task if desired. | Open | Sprint 2 |
| | K-011 | 2026-11-29 | `cargo` is not on `PATH` in a fresh `cmd.exe` shell. | Verification commands fail with "'cargo' is not recognized". | Prepend the rustup toolchain bin, e.g. `set "PATH=C:\Users\popcheese\.cargo\bin;C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin;%PATH%"` before running cargo commands. | Mitigated | All |
| | K-012 | 2026-11-30 | The `Provider` trait (`crates/catalysta-core/src/provider/traits.rs`) cannot surface `ProviderError` for non-2xx responses. `check_connectivity` returns `ProviderConnectivity` (never `ProviderError`), and there is no chat-completion entry point on the trait (`chat_url()` in openai.rs:99 is private `#[allow(dead_code)]`). reqwest is built with `default-features = false, features = ["rustls-tls", "json"]` (no `error_on_non_2xx`), so a non-2xx response is read as `Ok` and `check_connectivity` reports `Connected`. Consequence: the mock's `--fail-auth` (401 → `ProviderError::Authentication`) path is unreachable through the current provider, and the `--fail-models` (503 → `ProviderError::Server`) path surfaces as graceful empty-discovery rather than a `Server` error. | Not a Sprint 2 defect — this is intentional given the current trait shape and is a documented limitation. | Documented as an open follow-up for the next sprint (Phase 1). Resolved by adding a chat-completion entry point / error-surfacing method to the `Provider` trait and enabling `error_on_non_2xx` (or explicit status inspection) so non-2xx responses map to `ProviderError`. | Open | Sprint 3 / Phase 1 |
| | K-013 | 2026-12-01 | Chat event payloads are snake_case, not camelCase. Tauri camelCases command *arguments and returns*, but event *payloads* are sent verbatim. `chat-event` / `chat-complete` therefore carry the core's snake_case `NormalizedResponse`/`Usage` (`prompt_tokens`, `completion_tokens`, `total_tokens`), while `chat_resume`'s `Event[]` *return* is camelCased (`createdAt`, etc.). A `ChatUsage` interface using camelCase (`promptTokens`) made `payload.usage` undefined at runtime, breaking the context meter. | The context meter silently read `undefined` tokens. | `ChatUsage` in `settings.ts` declares snake_case fields; `Chat.tsx` reads `usage.total_tokens` etc. The `chat-event` listener is typed `listen<ChatEventPayload>` (verbatim NormalizedResponse), while `chat_resume` returns the camelCased `Event[]`. Frontend tests drive payloads with snake_case usage. | Mitigated | Sprint 3 |
| | K-014 | 2026-12-01 | Chat.tsx load effect used `useEffect(..., [status])` deps, re-running `load()` (which resets messages to persisted events) on every status change and wiping the live conversation mid-stream. | The conversation reset to persisted events whenever streaming status changed. | Effect deps frozen to `[]`; a `statusRef` mirror lets the frozen listener callbacks read live status without re-subscribing. | Resolved | Sprint 3 |

## To add

- When a new issue is discovered during Sprint 1 (or later), append a row here and reference it in the relevant PBI checkpoint note in `docs/DYNAMIC-SCRUM.md`.
