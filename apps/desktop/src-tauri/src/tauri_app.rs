//! Tauri adapter — the thin translation layer between the frontend and the core.
//!
//! Per `docs/MASTER-SPEC.md` §3 (ARCH-1–5), this module contains **no business
//! logic**. It:
//!
//! * initializes logging once at startup,
//! * maps Tauri command arguments into [`Command`] types from `catalysta-core`,
//! * calls into the core to append a [`Event`] to the persisted event log,
//! * forwards the emitted event back to the frontend via `app.emit()`,
//! * exposes the persisted settings and provider profiles through the Tauri
//!   command boundary.
//!
//! All state and logic live in `catalysta-core`; the adapter only converts
//! argument shapes and forwards events.

use anyhow::Result;
use std::path::PathBuf;
use tauri::{generate_handler, AppHandle, Emitter, Manager, Wry};

use catalysta_core::command::Command;
use catalysta_core::context::SqliteLedgerStore;
use catalysta_core::credentials::{self, KeyringCredentialStore};
use catalysta_core::event::Event;
use catalysta_core::persistence::EventStore;
use catalysta_core::persistence_sqlite::SqliteEventStore;
use catalysta_core::request_queue::RequestQueue;
use catalysta_core::settings::{
    AppSettings, ProviderProfile, SettingsService, SqliteSettingsStore,
};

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
/// The [`SqliteEventStore`] and [`SettingsService`] are stored as app state so
/// the command handlers can reach them via [`AppHandle::state`].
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

            // The settings store shares the same database file. Both the event
            // store (migrations) and the settings store (idempotent schema) run
            // against the same SQLite file without conflicting.
            let settings_store =
                SqliteSettingsStore::open(&db_path).expect("failed to open the settings store");
            let settings = SettingsService::new(settings_store);

            // Keys live in the OS credential store (DA-5). Move any plain-text
            // key a pre-Sprint 4 profile still holds into it.
            let credential_store = KeyringCredentialStore;
            match settings.list_profiles() {
                Ok(profiles) => {
                    for mut profile in profiles {
                        match credentials::secure_profile(&credential_store, &mut profile) {
                            Ok(true) => {
                                if let Err(e) = settings.save_profile(&profile) {
                                    tracing::error!("failed to save secured profile: {e}");
                                }
                            }
                            Ok(false) => {}
                            Err(e) => tracing::error!("failed to secure a profile key: {e}"),
                        }
                    }
                }
                Err(e) => tracing::error!("failed to list profiles: {e}"),
            }
            app.manage(credential_store);
            app.manage(settings);

            // The context ledger (PB-011) shares the database. On first run after
            // Sprint 4, Sprint 3's chat events are imported into one conversation.
            let ledger =
                SqliteLedgerStore::open(&db_path).expect("failed to open the context ledger");
            match app.state::<SqliteEventStore>().read_all() {
                Ok(events) => match ledger.import_legacy_events(&events) {
                    Ok(Some(conversation)) => {
                        tracing::info!("imported earlier chat into {}", conversation.id)
                    }
                    Ok(None) => {}
                    Err(e) => tracing::error!("failed to import earlier chat: {e}"),
                },
                Err(e) => tracing::error!("failed to read events for import: {e}"),
            }
            app.manage(ledger);
            // The serialized request pipeline (ARCH-7). One queue instance is
            // shared by every chat command so requests run one at a time.
            app.manage(RequestQueue::new(1024));
            Ok(())
        })
        .invoke_handler(generate_handler![
            record,
            settings_get_app,
            settings_save_app,
            profiles_list,
            profiles_get,
            profiles_save,
            profiles_delete,
            profiles_set_key,
            profiles_has_key,
            profiles_warnings,
            crate::chat::chat_send,
            crate::chat::chat_cancel,
            crate::chat::chat_resume,
            crate::chat::conversations_list,
            crate::chat::conversation_create,
            crate::chat::context_usage,
        ])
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

    // Do not log the note text: it may contain secrets. Log metadata (event id) only.
    let event = Event::new("record", serde_json::json!({ "text": text }));
    let persisted = store.append(&event).map_err(|e| e.to_string())?;
    tracing::info!("appended event id={}", persisted.id);

    // Emit the event back to the frontend.
    app.emit(DEMO_EVENT_NAME, &persisted)
        .map_err(|e| e.to_string())?;

    Ok(persisted.id)
}

// --- Settings / provider-profile command boundary -------------------------
//
// These handlers translate frontend IPC calls into typed [`SettingsService`]
// operations. The core owns all logic; the adapter only converts argument and
// return shapes. Profile commands are grouped under a `settings:` namespace so
// the frontend command names stay discoverable and namespaced.

/// Load the persisted application settings.
#[tauri::command]
async fn settings_get_app(app: AppHandle) -> Result<AppSettings, String> {
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    service.load_settings().map_err(|e| e.to_string())
}

/// Persist the application settings.
#[tauri::command]
async fn settings_save_app(app: AppHandle, settings: AppSettings) -> Result<(), String> {
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    service.save_settings(&settings).map_err(|e| e.to_string())
}

/// List all persisted provider profiles.
#[tauri::command]
async fn profiles_list(app: AppHandle) -> Result<Vec<ProviderProfile>, String> {
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    service.list_profiles().map_err(|e| e.to_string())
}

/// Load a single provider profile by id.
#[tauri::command]
async fn profiles_get(app: AppHandle, id: String) -> Result<Option<ProviderProfile>, String> {
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    service.get_profile(&id).map_err(|e| e.to_string())
}

/// Insert or update a provider profile by id.
#[tauri::command]
async fn profiles_save(app: AppHandle, mut profile: ProviderProfile) -> Result<(), String> {
    // A plain key sent as the reference is moved into the credential store.
    let store = app.state::<KeyringCredentialStore>();
    credentials::secure_profile(&*store, &mut profile).map_err(|e| e.to_string())?;
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    service.save_profile(&profile).map_err(|e| e.to_string())
}

/// Store (or, with an empty key, remove) a profile's API key in the OS
/// credential store. The key is never returned to the frontend.
#[tauri::command]
async fn profiles_set_key(app: AppHandle, id: String, api_key: String) -> Result<(), String> {
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    let mut profile = service
        .get_profile(&id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("provider profile '{id}' not found"))?;
    let store = app.state::<KeyringCredentialStore>();
    credentials::set_profile_key(&*store, &mut profile, api_key.trim())
        .map_err(|e| e.to_string())?;
    service.save_profile(&profile).map_err(|e| e.to_string())
}

/// Whether a profile has a stored API key.
#[tauri::command]
async fn profiles_has_key(app: AppHandle, id: String) -> Result<bool, String> {
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    let Some(profile) = service.get_profile(&id).map_err(|e| e.to_string())? else {
        return Ok(false);
    };
    let store = app.state::<KeyringCredentialStore>();
    credentials::resolve_key(&*store, &profile.credential_reference)
        .map(|key| key.is_some())
        .map_err(|e| e.to_string())
}

/// Budget warnings for a profile (window size, fixed overhead, `CX-8`), or the
/// reason no budget can be computed.
#[tauri::command]
async fn profiles_warnings(profile: ProviderProfile) -> Result<Vec<String>, String> {
    use catalysta_core::context::{budget, estimate, pipeline};
    Ok(match pipeline::profile_budget(&profile) {
        Ok(b) => budget::profile_warnings(&b, estimate::REQUEST_OVERHEAD),
        Err(e) => vec![e.to_string()],
    })
}

/// Delete a provider profile by id.
#[tauri::command]
async fn profiles_delete(app: AppHandle, id: String) -> Result<(), String> {
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    service.delete_profile(&id).map_err(|e| e.to_string())?;
    let store = app.state::<KeyringCredentialStore>();
    use catalysta_core::credentials::CredentialStore;
    store
        .delete(&credentials::reference_for_profile(&id))
        .map_err(|e| e.to_string())
}
