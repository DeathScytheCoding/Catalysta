//! Catalysta core — a UI-agnostic application layer.
//!
//! The core owns state and business logic. It knows nothing about Tauri, the
//! webview, or the React frontend. Everything the frontend can observe is
//! exposed through the command/event contract defined in this crate:
//!
//! * [`command`] — serializable types the frontend can invoke through the
//!   Tauri adapter.
//! * [`event`] — the sequence-numbered, append-only event envelope.
//! * [`event_log`] — assigns sequence numbers and delegates to a pluggable
//!   [`persistence::EventStore`].
//! * [`persistence`] — the storage seam; [`persistence::EventStore`] keeps
//!   storage details out of the core.
//! * [`logging`] — structured logging with secret-redaction conventions.
//!
//! The architecture is specified in [`docs/SPEC.md`](../../docs/SPEC.md)
//! (§3, ARCH-1–5). Keep business logic here; the Tauri adapter only translates.

pub mod agent;
pub mod command;
pub mod context;
pub mod conversation;
pub mod credentials;
pub mod event;
pub mod event_log;
pub mod logging;
pub mod persistence;
pub mod persistence_sqlite;
pub mod prompts;
pub mod provider;
pub mod request_queue;
pub mod settings;
pub mod streaming;
pub mod tools;
pub mod workspace;

pub use command::Command;
pub use conversation::{Message, NormalizedResponse};
pub use event::Event;
pub use event_log::EventLog;
pub use persistence::EventStore;
pub use provider::{Provider, ProviderFromProfile};
pub use settings::{AppSettings, ProviderProfile, SettingsService, SettingsStore};

// Re-export the migration types so adapters/tests can apply the schema.
pub use rusqlite_migration::{Migrations, M};
