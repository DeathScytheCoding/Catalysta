//! Chat streaming command boundary.
//!
//! Thin Tauri adapter for the streaming chat entry point. Per `docs/MASTER-SPEC.md`
//! §3 (ARCH-1–5), this module contains **no business logic**. It:
//!
//! * translates Tauri command arguments into [`catalysta_core`] calls,
//! * runs the streaming chat on the provider side and forwards each
//!   [`NormalizedResponse`](catalysta_core::conversation::NormalizedResponse) to
//!   the frontend via [`CHAT_EVENT_NAME`],
//! * routes every request through the single serialized [`RequestQueue`],
//! * exposes cancellation and conversation resume.
//!
//! The provider, request queue, cancellation, and persistence all live in
//! `catalysta-core`; the adapter only converts argument and event shapes.

use catalysta_core::conversation::history::{record_user_message, ASSISTANT_EVENT_KIND};
use catalysta_core::conversation::models::Role;
use catalysta_core::conversation::Message;
use catalysta_core::event::Event;
use catalysta_core::persistence_sqlite::SqliteEventStore;
use catalysta_core::provider::openai::OpenAiCompatibleProvider;
use catalysta_core::provider::traits::ProviderFromProfile;
use catalysta_core::request_queue::{Priority, RequestQueue};
use catalysta_core::settings::{SettingsService, SqliteSettingsStore};
use catalysta_core::EventStore;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

/// The event name the adapter emits streamed chat responses to the frontend.
pub const CHAT_EVENT_NAME: &str = "chat-event";

/// The terminal event name emitted once a streamed chat completes successfully.
pub const CHAT_COMPLETE_NAME: &str = "chat-complete";

/// The terminal event name emitted when a streamed chat fails.
pub const CHAT_ERROR_NAME: &str = "chat-error";

/// The terminal event name emitted when a streamed chat is cancelled.
///
/// Distinct from [`CHAT_ERROR_NAME`] so the frontend can show a neutral
/// "Cancelled." message instead of an error state.
pub const CHAT_CANCELLED_NAME: &str = "chat-cancelled";

/// Send a chat completion through the serialized request pipeline and stream the
/// result back to the frontend.
///
/// Builds the provider from the selected profile, reserves a slot in the
/// [`RequestQueue`] (ARCH-7), runs streaming chat on the provider side inside a
/// blocking task, and emits each [`NormalizedResponse`] as a [`CHAT_EVENT_NAME`]
/// event. Returns the assigned queue entry id so the frontend can cancel it.
///
/// The pipeline is strictly serialized (ARCH-7): only one chat runs at a time.
/// When a chat is enqueued while another is in flight, this task waits until the
/// current turn ends and then runs the queued chat at the next boundary. Because
/// the streaming loop treats cancellation as a stop signal, enqueuing a chat
/// after steering the in-flight one causes the queued chat to run immediately at
/// the next boundary — steering by default.
#[tauri::command]
pub async fn chat(
    app: AppHandle,
    profile_id: String,
    messages: Vec<Message>,
) -> Result<u64, String> {
    // Build the provider from the selected persisted profile (core owns this).
    let service = app.state::<SettingsService<SqliteSettingsStore>>();
    let profile = service
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("provider profile '{profile_id}' not found"))?;
    let provider = OpenAiCompatibleProvider::from_profile(&profile).map_err(|e| e.to_string())?;

    // Persist the new user turn (the last message the frontend sent) so resume
    // restores the whole conversation, not only assistant turns (K-015).
    if let Some(user_message) = messages.last().filter(|m| m.role == Role::User) {
        let store = app.state::<SqliteEventStore>();
        if let Err(e) = record_user_message(&*store, user_message) {
            tracing::error!("failed to persist user turn: {e}");
        }
    }

    // Reserve a slot in the serialized request pipeline (ARCH-7). Scope the guard
    // in a block so the borrow ends before the blocking task starts.
    let (entry_id, cancel) = {
        let queue = app.state::<RequestQueue>();
        let label = messages
            .last()
            .map(|m| m.content.clone())
            .unwrap_or_else(|| "chat".to_string());
        let (entry, _depth) = queue
            .enqueue(Priority::Foreground, label)
            .map_err(|e| e.to_string())?;
        (entry.id, entry.cancel)
    };

    // Run the blocking streaming loop off the async runtime so it never blocks
    // the UI thread. The streaming loop itself stays on the provider side inside
    // `tokio::Runtime::block_on`, keeping the trait object-safe.
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Take the in-flight slot so requests run one at a time in priority order.
        //
        // When another chat is already in flight this waits until that turn ends
        // and then promotes this waiting entry into the slot. Because the running
        // turn stops as soon as it is cancelled, a chat enqueued after steering
        // the in-flight turn runs at the next boundary — steering by default.
        //
        // `wait_for_turn` promotes this chat's own entry, so the in-flight entry
        // is always the one running here and `chat_cancel` with this id stops it.
        if let Err(e) = app.state::<RequestQueue>().wait_for_turn(entry_id) {
            // The entry left the queue without running: it was cancelled while
            // waiting. This task never held the slot, so it must not release it.
            tracing::info!("chat entry {entry_id} did not run: {e}");
            let payload = json!({ "entryId": entry_id });
            if let Err(err) = handle.emit(CHAT_CANCELLED_NAME, &payload) {
                tracing::error!("failed to emit {CHAT_CANCELLED_NAME}: {err}");
            }
            return;
        }

        let result = provider.chat(messages, Some(cancel), &mut |response| {
            // Forward each streamed response to the frontend. Emit failures are
            // non-fatal to the stream; log and continue.
            if let Err(e) = handle.emit(CHAT_EVENT_NAME, &response) {
                tracing::error!("failed to emit {CHAT_EVENT_NAME}: {e}");
            }
            Ok(())
        });

        // Release the in-flight slot so the next queued request can run.
        {
            let queue = app.state::<RequestQueue>();
            queue.end_in_flight();
        }

        // Persist the completed assistant turn so the conversation can be resumed.
        if let Ok(response) = &result {
            let payload = json!({
                "role": response.message.role,
                "content": response.message.content,
                "reasoning": response.reasoning,
                "tool_calls": response.tool_calls,
                "usage": response.usage,
            });
            let chat_event = Event::new(ASSISTANT_EVENT_KIND, payload);
            let store = app.state::<SqliteEventStore>();
            if let Err(e) = store.append(&chat_event) {
                tracing::error!("failed to persist assistant turn: {e}");
            }
        }

        // Emit a terminal event so the frontend can finalize the streaming UI.
        // The streamed `chat-event` payloads never tell the frontend when the
        // stream ends, so completion and failure each get their own event.
        match &result {
            Ok(response) => {
                let payload = json!({ "entryId": entry_id, "usage": response.usage });
                if let Err(e) = handle.emit(CHAT_COMPLETE_NAME, &payload) {
                    tracing::error!("failed to emit {CHAT_COMPLETE_NAME}: {e}");
                }
                tracing::info!("chat completed for entry {entry_id}");
            }
            Err(e) => {
                // A cancelled turn is not a failure; surface it distinctly so the
                // frontend can show a neutral message instead of an error.
                let cancelled = matches!(
                    e,
                    catalysta_core::provider::errors::ProviderError::Connection(ref msg)
                        if msg.contains("cancelled")
                );
                if cancelled {
                    let payload = json!({ "entryId": entry_id });
                    if let Err(err) = handle.emit(CHAT_CANCELLED_NAME, &payload) {
                        tracing::error!("failed to emit {CHAT_CANCELLED_NAME}: {err}");
                    }
                    tracing::info!("chat cancelled for entry {entry_id}");
                } else {
                    let payload = json!({ "entryId": entry_id, "error": e.to_string() });
                    if let Err(err) = handle.emit(CHAT_ERROR_NAME, &payload) {
                        tracing::error!("failed to emit {CHAT_ERROR_NAME}: {err}");
                    }
                    tracing::warn!("chat failed for entry {entry_id}: {e}");
                }
            }
        }
    });

    Ok(entry_id)
}

/// Cancel a queued or in-flight chat request by its queue entry id.
///
/// Cancelling an in-flight entry only flags its handle so the streaming loop
/// stops; cancelling a waiting entry removes it. Either way the queue stays
/// intact.
#[tauri::command]
pub async fn chat_cancel(app: AppHandle, entry_id: u64) -> Result<(), String> {
    let queue = app.state::<RequestQueue>();
    if !queue.cancel_entry(entry_id) {
        return Err(format!("no queued chat request with id {entry_id}"));
    }
    tracing::info!("cancelled chat request {entry_id}");
    Ok(())
}

/// Resume a conversation by returning all persisted events.
///
/// The frontend reconstructs the conversation history from these events without
/// owning persistence logic.
#[tauri::command]
pub async fn chat_resume(app: AppHandle) -> Result<Vec<Event>, String> {
    let store = app.state::<SqliteEventStore>();
    let events = store.read_all().map_err(|e| e.to_string())?;
    Ok(events)
}
