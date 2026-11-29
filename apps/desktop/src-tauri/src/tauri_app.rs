//! Tauri adapter — the thin translation layer between the frontend and the core.
//!
//! Per `docs/MASTER-SPEC.md` §3 (ARCH-1–5), this module contains **no business
//! logic**. It:
//!
//! * initializes logging once at startup,
//! * maps Tauri command arguments into [`Command`] types from `catalysta-core`,
//! * calls into the core to append a [`Event`] to the persisted event log,
//! * forwards the emitted event back to the frontend via `app.emit()`.
//!
//! All state and logic live in `catalysta-core`; the adapter only converts
//! argument shapes and forwards events.

use anyhow::Result;
use std::path::PathBuf;
use tauri::{generate_handler, AppHandle, Emitter, Manager, Wry};

use catalysta_core::command::Command;
use catalysta_core::event::Event;
use catalysta_core::persistence::EventStore;
use catalysta_core::persistence_sqlite::SqliteEventStore;

/// The event name the adapter emits to the frontend.
pub const DEMO_EVENT_NAME: &str = "demo-event";

/// Location of the SQLite database file (OD-001).
///
/// For the sprint the database lives in the user data directory
/// (`%APPDATA%/catalysta` on Windows). Refine in a later phase.
fn database_path(app: &AppHandle<Wry>) -> PathBuf {
    let mut path = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."));
    path.push("events.sqlite");
    path
}

/// Build the app instance with the event log and command handlers.
///
/// The [`EventLog`] is stored as app state so the command handler can reach it
/// via [`AppHandle::state`].
pub fn run() {
    // Initialize logging once. Failures here are non-fatal; logging is best-effort.
    let _ = catalysta_core::logging::init("info");
    tracing::info!("catalysta desktop starting");

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let db_path = database_path(app.handle());
            tracing::info!("opening event store at {}", db_path.display());

            let store = SqliteEventStore::open(&db_path).expect("failed to open the event store");
            app.manage(store);
            Ok(())
        })
        .invoke_handler(generate_handler![record])
        .build(tauri::generate_context!())
        .expect("failed to build the Tauri app");

    app.run(|_app, _event| {});
}

/// Demonstrator command handler.
///
/// Converts Tauri command arguments into a [`Command`], appends the resulting
/// event to the persisted event log, and emits the event back to the frontend.
/// The core owns the logic; this handler only translates shapes.
#[tauri::command]
async fn record(app: AppHandle, text: String) -> Result<u64, String> {
    let store = app.state::<SqliteEventStore>();

    let command = Command::Record { text };
    let text = command
        .text()
        .ok_or_else(|| "record command has no text payload".to_string())?;

    tracing::info!("record command received: {text}");

    let event = Event::new("record", serde_json::json!({ "text": text }));
    let persisted = store.append(&event).map_err(|e| e.to_string())?;
    tracing::info!("appended event id={}", persisted.id);

    // Emit the event back to the frontend.
    app.emit(DEMO_EVENT_NAME, &persisted)
        .map_err(|e| e.to_string())?;

    Ok(persisted.id)
}
