//! Application and provider settings.
//!
//! This module owns the typed settings models, the settings persistence seam
//! ([`service::SettingsStore`]), and the storage-agnostic
//! [`service::SettingsService`] used by the Tauri adapter.
//!
//! Provider profiles store a credential *reference*, never the API key. See
//! `docs/MASTER-SPEC.md` §3.4 and `docs/DECISIONS.md` for the credential
//! handling decision.

pub mod models;
pub mod service;

pub use models::{
    ApiStyle, AppSettings, CapabilityFlags, CapabilitySource, ModelConfig, ProviderProfile,
};
pub use service::{SettingsService, SettingsStore, SqliteSettingsStore};
