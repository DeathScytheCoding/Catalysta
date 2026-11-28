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
| K-001 | 2026-11-28 | `apps/desktop/src-tauri/` backend does not exist yet. | Sprint 1 must scaffold the Tauri 2 shell from scratch. | Scaffold in PB-001; confirm `npm run tauri dev` runs. | Open | Sprint 1 |
| K-002 | 2026-11-28 | App name/branding not confirmed. | Minor branding ambiguity only. | Use internal package name `catalysta`. | Mitigated | Product Owner |
| K-003 | 2026-11-28 | Windows native build tools for Tauri (Webview2 SDK) may be required. | `npm run tauri dev` may fail if the toolchain is missing. | Add in PB-001; if unavailable in this environment, rely on build/test commands and record the limitation. | Open | Sprint 1 |
| K-004 | 2026-11-28 | Workspace path contains spaces (`E:\Software Projects\Catalysta`). | Shell commands must quote paths; `cmd.exe` lacks `&&`/`;` chaining. | Quote paths; run verification commands individually. | Mitigated | All |
| K-005 | 2026-11-28 | Rust installs to `~/.rustup/...`, not `~/.cargo/bin`, by default. | Some tools may not be on `PATH`. | Locate under `~/.rustup/toolchains/...` or run `source ~/.cargo/env`. | Mitigated | All |

## To add

- When a new issue is discovered during Sprint 1 (or later), append a row here and reference it in the relevant PBI checkpoint note in `docs/DYNAMIC-SCRUM.md`.
