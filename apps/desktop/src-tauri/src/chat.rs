//! Chat command boundary.
//!
//! Thin Tauri adapter over [`catalysta_core::context::pipeline::run_turn`]. Per
//! `docs/SPEC.md` §3 (ARCH-1–5) it holds **no business logic**: the core
//! owns the conversation (the ledger), the request queue, the preflight guard,
//! and calibration. The frontend sends only the new message (`ARCH-2`).
//!
//! Events emitted during a turn, all tagged with the queue `entryId`:
//!
//! * [`CHAT_STARTED_NAME`]: the guard passed; carries the stored user item and
//!   the estimate against the input budget.
//! * [`CHAT_EVENT_NAME`]: a streamed `NormalizedResponse` snapshot (snake_case,
//!   K-013) with the turn's `entryId` added.
//! * [`CHAT_WARNING_NAME`]: missing usage, rejected `stream_options`, or
//!   suspected silent truncation (`PR-10`, `PR-11`).
//! * [`CHAT_COMPLETE_NAME`], [`CHAT_ERROR_NAME`], [`CHAT_CANCELLED_NAME`]: how the
//!   turn ended.

use catalysta_core::context::calibration::CalibrationStore;
use catalysta_core::context::pipeline::{self, ContextUsage, TurnDeps, TurnError, TurnEvent};
use catalysta_core::context::policy::ContextPolicy;
use catalysta_core::context::{new_id, Conversation, LedgerItem, LedgerStore, SqliteLedgerStore};
use catalysta_core::credentials::{self, KeyringCredentialStore, Secret};
use catalysta_core::event::Event;
use catalysta_core::prompts;
use catalysta_core::provider::openai::OpenAiCompatibleProvider;
use catalysta_core::request_queue::{Priority, RequestQueue};
use catalysta_core::settings::{ProviderProfile, SettingsService, SqliteSettingsStore};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

/// A streamed reply snapshot.
pub const CHAT_EVENT_NAME: &str = "chat-event";
/// The guard passed and the user message was recorded.
pub const CHAT_STARTED_NAME: &str = "chat-started";
/// A non-fatal warning about the endpoint.
pub const CHAT_WARNING_NAME: &str = "chat-warning";
/// The turn completed.
pub const CHAT_COMPLETE_NAME: &str = "chat-complete";
/// The turn failed (including a guard refusal).
pub const CHAT_ERROR_NAME: &str = "chat-error";
/// The view was compacted before a turn's request (`CX-7`): the chat shows a
/// marker. Payload: `{ entryId, replaced, fallback, summaryTokens }`.
pub const CHAT_COMPACTED_NAME: &str = "chat-compacted";
/// The turn was cancelled.
pub const CHAT_CANCELLED_NAME: &str = "chat-cancelled";
/// A provider profile changed outside the settings screen (for example, its
/// model was detected as able to think, D-036). Carries the updated profile.
pub const PROFILE_UPDATED_NAME: &str = "profile-updated";

fn emit(handle: &AppHandle, name: &str, payload: serde_json::Value) {
    if let Err(e) = handle.emit(name, payload) {
        tracing::error!("failed to emit {name}: {e}");
    }
}

/// Load a connectable profile and its key from the credential store.
///
/// Builds no provider: an [`OpenAiCompatibleProvider`] owns a Tokio runtime,
/// and dropping one on an async task panics, so providers are built and
/// dropped only on blocking threads ([`provider_for`]).
fn load_profile(
    app: &AppHandle,
    profile_id: &str,
) -> Result<(ProviderProfile, Option<Secret>), String> {
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    let profile = service
        .get_profile(profile_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("provider profile '{profile_id}' not found"))?;
    profile.validate_connectable()?;
    let store = app.state::<KeyringCredentialStore>();
    let key = credentials::resolve_key(&*store, &profile.credential_reference)
        .map_err(|e| e.to_string())?;
    Ok((profile, key))
}

/// Load a profile and build its provider. Call only on a blocking thread (see
/// [`load_profile`]).
fn provider_for(
    app: &AppHandle,
    profile_id: &str,
) -> Result<(ProviderProfile, OpenAiCompatibleProvider), String> {
    let (profile, key) = load_profile(app, profile_id)?;
    let provider = OpenAiCompatibleProvider::with_api_key(profile.clone(), key);
    Ok((profile, provider))
}

/// Send `text` as the next user message of a conversation.
///
/// Returns the queue entry id at once; the turn runs in the background and
/// reports through the events listed in the module documentation.
#[tauri::command]
pub async fn chat_send(
    app: AppHandle,
    profile_id: String,
    conversation_id: String,
    text: String,
) -> Result<u64, String> {
    // Checked now so a broken profile fails at once; loaded again once the
    // turn reaches the front of the queue, so a queued turn uses the settings
    // current when it is sent. Only validated here: no provider is built on
    // this async task.
    load_profile(&app, &profile_id)?;
    let (entry_id, cancel) = {
        let queue = app.state::<RequestQueue>();
        let (entry, _depth) = queue
            .enqueue(Priority::Foreground, "chat")
            .map_err(|e| e.to_string())?;
        (entry.id, entry.cancel)
    };

    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let ledger = handle.state::<SqliteLedgerStore>();
        let queue = handle.state::<RequestQueue>();
        let loaded = pipeline::wait_for_slot(&queue, entry_id, &cancel).and_then(|slot| {
            provider_for(&handle, &profile_id)
                .map(|loaded| (slot, loaded))
                .map_err(TurnError::Profile)
        });
        let (slot, (profile, provider)) = match loaded {
            Ok(loaded) => loaded,
            Err(error) => {
                report_failure(&handle, entry_id, &error);
                return;
            }
        };
        let deps = TurnDeps {
            ledger: &*ledger,
            calibration: &*ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        };
        // The product policy (D-046(7)): truncation, the pressure ladder, and
        // compaction, so a full window compacts instead of refusing. The chat
        // offers no tools, so the context tools are not used here.
        let policy = ContextPolicy::product();
        let opened = prompts::open_conversation(
            &*ledger,
            &conversation_id,
            &new_id("run"),
            &prompts::system_prompt(None, Some(&prompts::today())),
        );
        if let Err(error) = opened {
            report_failure(&handle, entry_id, &TurnError::Storage(error.to_string()));
            return;
        }
        let result = pipeline::run_turn_in_slot_with(
            &deps,
            slot,
            &conversation_id,
            &text,
            policy.step_options(&[]),
            cancel,
            &mut |event| match event {
                TurnEvent::Started {
                    user_item,
                    estimate,
                    budget,
                } => emit(
                    &handle,
                    CHAT_STARTED_NAME,
                    json!({
                        "entryId": entry_id,
                        "item": user_item,
                        "estimate": estimate,
                        "inputBudget": budget.input_budget,
                    }),
                ),
                TurnEvent::Delta(response) => match serde_json::to_value(&response) {
                    Ok(mut payload) => {
                        payload["entryId"] = json!(entry_id);
                        emit(&handle, CHAT_EVENT_NAME, payload);
                    }
                    Err(e) => tracing::error!("failed to serialize {CHAT_EVENT_NAME}: {e}"),
                },
                // The chat page offers no tools, so no tool results are sent.
                TurnEvent::ToolResultsRecorded { .. } => {}
                // Truncation changes what is sent, not what the chat shows.
                TurnEvent::ContextOperations(_) => {}
                // The chat does not fold until the gate decision (D-064(6)).
                TurnEvent::Folded { .. } => {}
                TurnEvent::Compacted { report, .. } => emit(
                    &handle,
                    CHAT_COMPACTED_NAME,
                    json!({
                        "entryId": entry_id,
                        "replaced": report.replaced,
                        "fallback": report.fallback,
                        "summaryTokens": report.summary_tokens,
                    }),
                ),
                TurnEvent::Warning(warning) => emit(
                    &handle,
                    CHAT_WARNING_NAME,
                    json!({
                        "entryId": entry_id,
                        "warning": warning,
                        "message": warning.message(),
                    }),
                ),
            },
        );
        match result {
            Ok(outcome) => {
                emit(
                    &handle,
                    CHAT_COMPLETE_NAME,
                    json!({
                        "entryId": entry_id,
                        "usage": outcome.response.usage,
                        "context": outcome.usage,
                        "items": outcome.items,
                    }),
                );
                tracing::info!("chat completed for entry {entry_id}");
                // A reply with reasoning text shows the model can think (D-036).
                if !outcome.response.reasoning.is_empty() {
                    let service = handle.state::<SettingsService<SqliteSettingsStore>>();
                    match service.record_reasoning_seen(&profile.id, Event::now_ms()) {
                        Ok(Some(updated)) => {
                            if let Err(e) = handle.emit(PROFILE_UPDATED_NAME, &updated) {
                                tracing::error!("failed to emit {PROFILE_UPDATED_NAME}: {e}");
                            }
                        }
                        Ok(None) => {}
                        Err(e) => tracing::error!("failed to record thinking capability: {e}"),
                    }
                }
            }
            Err(error) => report_failure(&handle, entry_id, &error),
        }
    });

    Ok(entry_id)
}

/// Tell the frontend how a turn that did not complete ended.
fn report_failure(handle: &AppHandle, entry_id: u64, error: &TurnError) {
    if matches!(error, TurnError::Cancelled) {
        emit(handle, CHAT_CANCELLED_NAME, json!({ "entryId": entry_id }));
        tracing::info!("chat cancelled for entry {entry_id}");
        return;
    }
    let kind = match error {
        TurnError::Guard(_) => "guard",
        TurnError::Budget(_) => "budget",
        TurnError::Profile(_) => "profile",
        TurnError::Provider(catalysta_core::provider::errors::ProviderError::ContextOverflow(
            _,
        )) => "overflow",
        TurnError::Provider(_) => "provider",
        TurnError::Storage(_) => "storage",
        TurnError::Cancelled => "cancelled",
    };
    emit(
        handle,
        CHAT_ERROR_NAME,
        json!({
            "entryId": entry_id,
            "kind": kind,
            "error": error.to_string(),
        }),
    );
    tracing::warn!("chat failed for entry {entry_id}: {error}");
}

/// Cancel a queued or in-flight chat request by its queue entry id.
#[tauri::command]
pub async fn chat_cancel(app: AppHandle, entry_id: u64) -> Result<(), String> {
    let queue = app.state::<RequestQueue>();
    if !queue.cancel_entry(entry_id) {
        return Err(format!("no queued chat request with id {entry_id}"));
    }
    tracing::info!("cancelled chat request {entry_id}");
    Ok(())
}

/// A conversation's ledger items, for display and resume.
#[tauri::command]
pub async fn chat_resume(
    app: AppHandle,
    conversation_id: String,
) -> Result<Vec<LedgerItem>, String> {
    let ledger = app.state::<SqliteLedgerStore>();
    ledger.items(&conversation_id).map_err(|e| e.to_string())
}

/// All conversations, oldest first.
#[tauri::command]
pub async fn conversations_list(app: AppHandle) -> Result<Vec<Conversation>, String> {
    let ledger = app.state::<SqliteLedgerStore>();
    ledger.conversations().map_err(|e| e.to_string())
}

/// Start a new conversation.
#[tauri::command]
pub async fn conversation_create(app: AppHandle, title: String) -> Result<Conversation, String> {
    let ledger = app.state::<SqliteLedgerStore>();
    ledger
        .create_conversation(&title)
        .map_err(|e| e.to_string())
}

/// How full a conversation's context is under a profile, for the meter.
#[tauri::command]
pub async fn context_usage(
    app: AppHandle,
    profile_id: String,
    conversation_id: String,
) -> Result<ContextUsage, String> {
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    let profile = service
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("provider profile '{profile_id}' not found"))?;
    let ledger = app.state::<SqliteLedgerStore>();
    let calibration: &dyn CalibrationStore = &*ledger;
    pipeline::context_usage(&*ledger, calibration, &profile, &conversation_id)
        .map_err(|e| e.to_string())
}
