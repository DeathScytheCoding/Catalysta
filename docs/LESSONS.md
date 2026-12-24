# Catalysta — Lessons

> What hurt while working here, so no agent has to learn it twice. Every agent reads this before planning a sprint
> or starting work, and the retrospective adds to it. Keep entries short and concrete: name the file, command or API.
> If a lesson stops being true, remove it during a retrospective and say so in that sprint's retro.

## Landmines

Things in this codebase that look wrong or harmless but break something if changed.

- **Tauri command names are LITERAL snake_case** — frontend must call `settings_get_app`,
  `profiles_save`, etc. (not kebab-case, not auto-converted).
- **Chat event payloads are snake_case, NOT camelCase.** Tauri camelCases command *arguments and
  returns*, but event *payloads* are sent verbatim. `chat-event`/`chat-complete` therefore carry the
  core's snake_case `NormalizedResponse`/`Usage` (`prompt_tokens`, `completion_tokens`,
  `total_tokens`), so `ChatUsage` in `settings.ts` must declare snake_case fields. Using camelCase
  (`promptTokens`) made `payload.usage` undefined at runtime and broke the context meter.
- **Tauri capabilities must list `"windows": ["main"]`.** Without it core plugin commands such as
  `event.listen` are denied ("not allowed on window main") while app commands still work, so the
  backend streams and persists but the UI gets no events until you switch tabs and resume. Debug with
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"` and drive the page over CDP.
- **Cancel: leave `activeEntryIdRef` set** until the core's `chat-cancelled` event arrives; the handler
  ignores events for other ids, so clearing it early leaves the UI stuck "streaming".
- **Reasoning is display-only.** `NormalizedResponse.reasoning` is persisted on the assistant event but
  `startChat` sends only `role` and `content`. Ledger and context exclusion (`CX-5`) are PB-011.
- **Reasoning format:** the PO believes the reference model sends `reasoning_content` (OpenAI-compatible
  field). Not yet confirmed from raw output; inline `<think>` and `reasoning` are parsed as fallbacks.
- **Launching on Windows:** `tauri dev` can fail with "Access is denied" on the incremental cache; run it
  with `CARGO_INCREMENTAL=0`.
- **Resume restores `user` and `assistant` events.** `chat` persists the new user turn before queueing
  and the completed assistant turn after streaming; `reconstructMessages` reads both kinds.
- **A locked `target/debug/incremental/` dir can fail `cargo test`** with "Access is denied (os error 5)"
  on Windows; retrying after the lock clears worked. `CARGO_INCREMENTAL=0` avoids it.
- **Chat has two timeouts** (D-033, D-038): the "Response start timeout" (default 5 min) bounds the
  wait for a reply's headers and first chunk, and the request timeout each later gap. The request
  timeout is a total timeout only for the model list. A total timeout on a streamed reply silently
  lost every reply that took longer to generate (K-022).
- **A queued turn loads its profile when it reaches the front of the queue** (D-038), through
  `pipeline::wait_for_slot` then `run_turn_in_slot`; `run_turn` does both for tests.
- **The reasoning level is edited on the chat page**, not in provider settings, but is still stored on
  the provider profile (D-033). It is sent as `reasoning_effort` (D-034). Thinking itself is the
  lightbulb switch beside it (D-035): off sends `chat_template_kwargs: {"enable_thinking": false}` and
  reserves nothing. Rejected fields are retried without and remembered (migrations 3 and 4). The
  console (`run_app.bat` window) logs each request's options at info: look for "chat request".
- **Thinking controls follow the profile's capabilities** (D-036): "can think" is unknown until a reply
  carries reasoning text (or the user sets it); "has reasoning levels" is user-set. `pipeline::thinking_plan`
  turns the switch, level, and capabilities into the reserve and request fields; the Tauri layer emits
  `profile-updated` when detection changes a profile.
- **Run `cargo build --workspace` before `cargo test`.** The provider-contract tests launch
  `target/debug/catalysta-mock.exe`, and `cargo test` alone does not rebuild that binary (it is
  another package's bin). Without the build, tests run against a stale mock (K-019). CI builds first.
- **`chat_resume`'s `Event[]` IS camelCase.** Unlike event payloads, `chat_resume` is a command
  *return*, so its `Event` fields are camelCased (`createdAt`, etc.). The frontend `reconstructMessages`
  reads `payload.role`/`payload.content` from the generic `Event.payload` (raw JSON), which is unaffected.
- **Chat.tsx load effect must be frozen with `useEffect(..., [])`.** The initial version used
  `[status]` deps, re-running `load()` on every status change (resetting messages to persisted events)
  and wiping the live conversation. The listener callbacks read `statusRef.current` (a ref mirror)
  instead of a stale closure.

## Pitfalls and workarounds

Problems that come up again, and the way around them.

- **Experiment scripts on this machine (Sprint 6):** the execution policy refuses unsigned scripts, so start them with
  `powershell -NoProfile -ExecutionPolicy Bypass -File <script>`; never change the machine's policy. In Windows
  PowerShell 5.1 never redirect a long-running native command's stderr with `2> file` under
  `$ErrorActionPreference = 'Stop'`: PowerShell stops reading it, the pipe fills, and the program blocks for good
  (K-035, a lost night). Use `Start-Process -RedirectStandardError <file> -RedirectStandardOutput <file>`.
- **Many requests in a row (Sprint 6):** a new HTTP client per request plus a server that closes each connection
  exhausted Windows' ~16k dynamic ports (K-034). Reuse one client; the mock sends `Content-Length` to keep connections.
- **Do not run heavy builds or tests while EXP-1 runs are going:** they share the CPU with the model server and skew
  timings (S6-Q11); load-sensitive tests were made event-driven (K-031).
- **Toolchain is pinned to `1.100.1` (msvc host)** in `rust-toolchain.toml`; rustup installs it on first
  use, and plain `cargo` from Git Bash worked on 2026-12-09. Bump the pin deliberately, then re-run
  `cargo fmt` and clippy.
- **Rust gnu toolchain breaks `cargo test` on Windows (permanent):** the `stable-...-gnu`
  toolchain's `dlltool.exe` fails with `CreateProcess` and its bundled `gcc.exe` can't compile C,
  so `windows-sys`/`getrandom`/`parking_lot_core` build scripts fail.
  - **What works:** run tests via the **msvc** cargo directly:
    `C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin\cargo.exe <cmd>`.
    Format/lint are toolchain-agnostic. `cargo build` also works via msvc.
- **cmd.exe gotchas:** workspace path has spaces (quote all paths); `cmd.exe` lacks reliable
  `&&`/`;` chaining — run cargo verification commands individually. Prepend the msvc toolchain
  bin to PATH for every cargo invocation, e.g.:
  `set "PATH=C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin;%PATH%"`.
- **Tauri dev launch (permanent):** `@tauri-apps/cli` entry is `tauri.js`, not `bin.js`; run
  from `apps/desktop/src-tauri/`. Vite resolves `beforeDevCommand` relative to `apps/desktop/`.
- **Serde/IPC field-name mismatch (Sprint 2, still live):** settings structs in
  `crates/catalysta-core/src/settings/models.rs` each carry `#[serde(rename_all = "camelCase")]`
  so fields match the frontend. Without it, IPC throws `missing field <snake_case>`.
- Path with spaces: `E:\Software Projects\Catalysta` — quote all paths.
- Rust installs to `~/.rustup/...`, not `~/.cargo/bin`, by default.
- Database: `%APPDATA%/catalysta/events.sqlite`.
- **Building the desktop crate on Linux** writes `apps/desktop/src-tauri/gen/schemas/linux-schema.json`. Do not commit it. The build needs
  `libwebkit2gtk-4.1-dev`.
- **The two tests in `tests/context_soak.rs`** wait for each other behind a lock and take about 17 minutes on Linux. Run each by name in its own
  process to run them side by side (about 9 minutes).

- **`cfg(windows)` tests that also run on Linux (Sprint 9):** `arm_equivalence.rs`, `catalysta-exp`'s `tests/probe.rs` and `agent_soak.rs`
  pass on Linux when the `#![cfg(windows)]` line is lifted for a local run (put it back before committing), and Arm A's recorded requests can be
  renewed there: the old ones matched on Linux first. `dry_run.rs` needs PowerShell for its suites.
- **A pipeline test whose scripted provider reports usage** teaches the calibration a wrong token factor, so estimates drift during a long scripted
  session. Leave `usage_reported` false unless calibration is what is tested.
- **A retention needle whose answer is a small number is worthless:** `read_file` numbers its lines, so `30` counts as read and as present
  as soon as line 30 of anything was shown. Use words, ids, or numbers larger than the file has lines.
- **Python on Windows refuses `threading.stack_size` of 256 MiB** (`size not valid`); 255 MiB works.
- **Never run two copies of the workspace's tests at the pinned commit `3a9f1c4` side by side:** some tests pick a free port and then reach the
  other copy's mock (K-026), so existing tests fail at random. The task oracles run them, one at a time.
- **`cargo audit` older than 0.22** stops at advisories scored with CVSS 4.0. Use 0.22 or later.
- **npm 10 fails with `Cannot read properties of null (reading 'edgesOut')`** when `vite` and `vitest` move several major versions at once. Run that one
  install with `npx npm@11 install`; `npm ci` with npm 10 reads the resulting lock file.

## Dead ends (don't retry)

Approaches that were tried and failed, with the reason, so they are not tried again.

- `reqwest::stream::StreamExt` → `E0432`: no `stream` module in reqwest build.
- `reqwest::futures::stream::StreamExt` → `E0433`: no `futures` module in reqwest.
- `tokio_util::stream::StreamExt` → wrong crate (not a dep of catalysta-core).
- `error_on_non_2xx()` → method not found (reqwest `default-features = false`).
- `RequestBuilder::clone()` → `E0599` not cloneable; rebuild the request instead.
