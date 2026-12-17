//! Tauri 2 entry point for the Catalysta desktop application.
//!
//! This binary is intentionally thin: it only constructs and launches the Tauri
//! app. All business logic lives in `catalysta-core`; the adapter here only
//! translates Tauri command arguments into core commands and forwards core
//! events back to the frontend. See `docs/MASTER-SPEC.md` §3 (ARCH-1–5).

mod chat;
mod links;
mod tauri_app;

fn main() {
    tauri_app::run();
}
