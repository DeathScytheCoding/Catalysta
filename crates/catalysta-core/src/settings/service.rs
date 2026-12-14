//! Settings operations and persistence seam.
//!
//! The core depends only on the [`SettingsStore`] trait (this module), never on
//! a specific storage backend. [`SqliteSettingsStore`] is the concrete
//! implementation for the sprint. This mirrors the
//! [`persistence::EventStore`] / [`persistence_sqlite::SqliteEventStore`] split,
//! except the trait and its SQLite implementation live together here because the
//! settings feature is cohesive and small.
//!
//! [`SettingsService`] wraps a [`SettingsStore`] and exposes typed operations for
//! application settings and provider profiles, keeping the logic independent of
//! any backend so it can be unit-tested with an in-memory store.

use anyhow::{anyhow, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::Mutex;

use crate::settings::models::{AppSettings, CapabilityFlags, ProviderProfile};

use super::models;

/// The persistence seam for settings.
///
/// Implementations persist application settings and provider profiles. The core
/// depends only on this trait, so the settings logic in [`SettingsService`] is
/// storage-agnostic.
pub trait SettingsStore: Send + Sync {
    /// Load the application settings.
    ///
    /// Returns defaults when nothing has been persisted yet.
    fn load_app_settings(&self) -> Result<AppSettings>;

    /// Persist the application settings.
    fn save_app_settings(&self, settings: &AppSettings) -> Result<()>;

    /// List all provider profiles, ordered by insertion.
    fn list_provider_profiles(&self) -> Result<Vec<ProviderProfile>>;

    /// Load a single provider profile by id.
    fn get_provider_profile(&self, id: &str) -> Result<Option<ProviderProfile>>;

    /// Insert a new profile or update an existing one (upsert by id).
    fn upsert_provider_profile(&self, profile: &ProviderProfile) -> Result<()>;

    /// Delete a provider profile by id. Returns an error if no profile with that
    /// id exists.
    fn delete_provider_profile(&self, id: &str) -> Result<()>;
}

/// Typed settings operations over a [`SettingsStore`].
///
/// [`SettingsService`] is a thin, storage-agnostic wrapper. It keeps the logic
/// independent of SQLite so it can be unit-tested with an in-memory store, and
/// it exposes operations that the Tauri adapter can call directly.
pub struct SettingsService<S>
where
    S: SettingsStore,
{
    store: S,
}

impl<S> SettingsService<S>
where
    S: SettingsStore,
{
    /// Wrap a store.
    pub fn new(store: S) -> Self {
        Self { store }
    }

    /// Load the application settings.
    pub fn load_settings(&self) -> Result<AppSettings> {
        self.store.load_app_settings()
    }

    /// Persist the application settings.
    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        self.store.save_app_settings(settings)
    }

    /// List all provider profiles.
    pub fn list_profiles(&self) -> Result<Vec<ProviderProfile>> {
        self.store.list_provider_profiles()
    }

    /// Get a single provider profile by id.
    pub fn get_profile(&self, id: &str) -> Result<Option<ProviderProfile>> {
        self.store.get_provider_profile(id)
    }

    /// Insert or update a provider profile.
    ///
    /// The thinking capabilities (D-036) describe one model, so when the model
    /// id or base URL changes and the save leaves them as stored, they return
    /// to unknown and are detected again, as calibration is (PR 5 review). A
    /// save that sets them itself keeps what it sets.
    pub fn save_profile(&self, profile: &ProviderProfile) -> Result<()> {
        let mut profile = profile.clone();
        if let Some(stored) = self.store.get_provider_profile(&profile.id)? {
            let target = |p: &ProviderProfile| {
                (
                    p.base_url.trim().trim_end_matches('/').to_string(),
                    p.model.model_id.trim().to_string(),
                )
            };
            let thinking = |c: &CapabilityFlags| {
                (
                    c.can_think,
                    c.can_think_source.clone(),
                    c.can_think_detected_at,
                    c.has_reasoning_levels,
                )
            };
            if target(&stored) != target(&profile)
                && thinking(&stored.capabilities) == thinking(&profile.capabilities)
            {
                let defaults = CapabilityFlags::default();
                profile.capabilities.can_think = defaults.can_think;
                profile.capabilities.can_think_source = defaults.can_think_source;
                profile.capabilities.can_think_detected_at = defaults.can_think_detected_at;
                profile.capabilities.has_reasoning_levels = defaults.has_reasoning_levels;
            }
        }
        self.store.upsert_provider_profile(&profile)
    }

    /// Record that a reply from `id`'s model carried reasoning text (D-036).
    ///
    /// Reloads the stored profile, so a stale copy cannot overwrite other
    /// changes, and marks it as able to think if that was still unknown.
    /// Returns the updated profile when something changed.
    pub fn record_reasoning_seen(&self, id: &str, now_ms: i64) -> Result<Option<ProviderProfile>> {
        let Some(mut profile) = self.store.get_provider_profile(id)? else {
            return Ok(None);
        };
        if !profile.capabilities.observe_reasoning(now_ms) {
            return Ok(None);
        }
        self.store.upsert_provider_profile(&profile)?;
        Ok(Some(profile))
    }

    /// Delete a provider profile by id.
    ///
    /// If the deleted profile is currently selected, the selected id is cleared
    /// and persisted so settings do not retain a dangling reference.
    pub fn delete_profile(&self, id: &str) -> Result<()> {
        self.store.delete_provider_profile(id)?;

        let settings = self.store.load_app_settings()?;
        if settings.selected_provider_id == id {
            self.store.save_app_settings(&AppSettings {
                selected_provider_id: String::new(),
            })?;
        }

        Ok(())
    }
}

/// SQLite-backed [`SettingsStore`].
///
/// The database shares the same file as the event store, but uses idempotent
/// `CREATE TABLE IF NOT EXISTS` statements that never touch `user_version`, so
/// the events migration's forward-migration tracking is preserved. See
/// `docs/DECISIONS.md` for the migration rationale.
pub struct SqliteSettingsStore {
    conn: Mutex<Connection>,
}

impl SqliteSettingsStore {
    /// Open (creating if needed) a SQLite database at `path` and ensure the
    /// settings schema exists.
    ///
    /// The database is opened in WAL mode, matching the event store.
    pub fn open(path: &std::path::Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;

        ensure_settings_schema(&mut conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
}

/// Idempotently create the settings tables without touching `user_version`.
fn ensure_settings_schema(conn: &mut Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS app_settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            selected_provider_id TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS provider_profiles (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL DEFAULT '',
            api_style TEXT NOT NULL DEFAULT 'open_ai_compatible',
            base_url TEXT NOT NULL DEFAULT '',
            credential_reference TEXT NOT NULL DEFAULT '',
            model TEXT NOT NULL,
            capabilities TEXT NOT NULL,
            "order" INTEGER NOT NULL
        );
        "#,
    )?;

    // Seed the single app_settings row if it does not exist yet.
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM app_settings", [], |row| row.get(0))?;
    if count == 0 {
        conn.execute(
            "INSERT INTO app_settings (id, selected_provider_id) VALUES (1, '')",
            [],
        )?;
    }

    Ok(())
}

impl SettingsStore for SqliteSettingsStore {
    fn load_app_settings(&self) -> Result<AppSettings> {
        let conn = self.conn.lock().expect("settings store mutex poisoned");
        let row = conn.query_row(
            "SELECT selected_provider_id FROM app_settings WHERE id = 1",
            [],
            |row| row.get::<_, String>(0),
        );
        match row {
            Ok(selected_provider_id) => Ok(AppSettings {
                selected_provider_id,
            }),
            // No row yet (defensive; open() seeds one).
            Err(e) => anyhow::bail!("failed to read app settings: {e}"),
        }
    }

    fn save_app_settings(&self, settings: &AppSettings) -> Result<()> {
        let conn = self.conn.lock().expect("settings store mutex poisoned");
        conn.execute(
            "INSERT INTO app_settings (id, selected_provider_id) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET selected_provider_id = excluded.selected_provider_id",
            params![settings.selected_provider_id],
        )?;
        Ok(())
    }

    fn list_provider_profiles(&self) -> Result<Vec<ProviderProfile>> {
        let conn = self.conn.lock().expect("settings store mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, name, api_style, base_url, credential_reference, model, capabilities, \"order\"
             FROM provider_profiles ORDER BY \"order\" ASC",
        )?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        rows.into_iter()
            .map(
                |(
                    id,
                    name,
                    api_style,
                    base_url,
                    credential_reference,
                    model,
                    capabilities,
                    _order,
                )| {
                    let api_style: models::ApiStyle =
                        serde_json::from_str(&api_style).map_err(|e| {
                            anyhow!("provider profile api_style is not valid JSON: {e}")
                        })?;
                    let model: models::ModelConfig = serde_json::from_str(&model)
                        .map_err(|e| anyhow!("provider profile model is not valid JSON: {e}"))?;
                    let capabilities: models::CapabilityFlags = serde_json::from_str(&capabilities)
                        .map_err(|e| {
                            anyhow!("provider profile capabilities is not valid JSON: {e}")
                        })?;
                    Ok(ProviderProfile {
                        id,
                        name,
                        api_style,
                        base_url,
                        credential_reference,
                        model,
                        capabilities,
                    })
                },
            )
            .collect::<Result<_>>()
    }

    fn get_provider_profile(&self, id: &str) -> Result<Option<ProviderProfile>> {
        let conn = self.conn.lock().expect("settings store mutex poisoned");
        let row = conn.query_row(
            "SELECT id, name, api_style, base_url, credential_reference, model, capabilities, \"order\"
             FROM provider_profiles WHERE id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                ))
            },
        )
        .optional()?;
        match row {
            Some((
                id,
                name,
                api_style,
                base_url,
                credential_reference,
                model,
                capabilities,
                _order,
            )) => {
                let api_style: models::ApiStyle = serde_json::from_str(&api_style)
                    .map_err(|e| anyhow!("provider profile api_style is not valid JSON: {e}"))?;
                let model: models::ModelConfig = serde_json::from_str(&model)
                    .map_err(|e| anyhow!("provider profile model is not valid JSON: {e}"))?;
                let capabilities: models::CapabilityFlags = serde_json::from_str(&capabilities)
                    .map_err(|e| anyhow!("provider profile capabilities is not valid JSON: {e}"))?;
                Ok(Some(ProviderProfile {
                    id,
                    name,
                    api_style,
                    base_url,
                    credential_reference,
                    model,
                    capabilities,
                }))
            }
            None => Ok(None),
        }
    }

    fn upsert_provider_profile(&self, profile: &ProviderProfile) -> Result<()> {
        let conn = self.conn.lock().expect("settings store mutex poisoned");

        // Determine insertion order: one past the current maximum, or 0 if empty.
        let order: Option<i64> = conn
            .query_row("SELECT MAX(\"order\") FROM provider_profiles", [], |row| {
                row.get(0)
            })
            .optional()?
            .flatten();
        let next_order = order.map_or(0, |m| m + 1);

        let model = serde_json::to_string(&profile.model).expect("model serializes");
        let capabilities =
            serde_json::to_string(&profile.capabilities).expect("capabilities serialize");

        conn.execute(
            "INSERT INTO provider_profiles
                (id, name, api_style, base_url, credential_reference, model, capabilities, \"order\")
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                api_style = excluded.api_style,
                base_url = excluded.base_url,
                credential_reference = excluded.credential_reference,
                model = excluded.model,
                capabilities = excluded.capabilities",
            params![
                profile.id,
                profile.name,
                serde_json::to_string(&profile.api_style).expect("api_style serializes"),
                profile.base_url,
                profile.credential_reference,
                model,
                capabilities,
                next_order,
            ],
        )?;
        Ok(())
    }

    fn delete_provider_profile(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("settings store mutex poisoned");
        let changes = conn.execute("DELETE FROM provider_profiles WHERE id = ?1", params![id])?;
        if changes == 0 {
            anyhow::bail!("no provider profile with id '{id}'");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::models::{
        ApiStyle, CapabilityFlags, CapabilitySource, ModelConfig, ProviderProfile,
    };
    use std::path::PathBuf;

    fn temp_db(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        path.push(format!("catalysta-settings-store-{name}-{nanos}.sqlite"));
        path
    }

    fn profile(id: &str) -> ProviderProfile {
        ProviderProfile {
            id: id.to_string(),
            name: format!("profile {id}"),
            api_style: ApiStyle::OpenAiCompatible,
            base_url: "http://localhost:1234".to_string(),
            credential_reference: "ref".to_string(),
            model: ModelConfig {
                model_id: "gpt-4o".to_string(),
                context_window: Some(128_000),
                context_window_source: CapabilitySource::Discovered,
                max_output_tokens: Some(4096),
                request_timeout_ms: 30_000,
                response_start_timeout_ms: 300_000,
                thinking_enabled: true,
                reasoning_level: Default::default(),
                uncalibrated_margin_percent: 25,
                safety_margin_percent: 10,
                thinking_budget_tokens: None,
            },
            capabilities: CapabilityFlags {
                has_model_list: true,
                has_context_window: true,
                has_usage: true,
                has_tool_call: true,
                ..Default::default()
            },
        }
    }

    #[test]
    fn changing_the_model_resets_its_thinking_capabilities() {
        let path = temp_db("model-change");
        let service = SettingsService::new(SqliteSettingsStore::open(&path).unwrap());
        let mut p = profile("p1");
        p.capabilities.can_think = None;
        p.capabilities.has_reasoning_levels = true;
        service.save_profile(&p).unwrap();
        let learned = service.record_reasoning_seen("p1", 7).unwrap().unwrap();

        // Same model: what was learned is kept.
        let mut same = learned.clone();
        same.name = "renamed".into();
        service.save_profile(&same).unwrap();
        let stored = service.get_profile("p1").unwrap().unwrap();
        assert_eq!(stored.capabilities.can_think, Some(true));

        // Another model, capabilities untouched: back to unknown.
        let mut other = stored.clone();
        other.model.model_id = "another-model".into();
        service.save_profile(&other).unwrap();
        let stored = service.get_profile("p1").unwrap().unwrap();
        assert_eq!(stored.capabilities.can_think, None);
        assert_eq!(stored.capabilities.can_think_detected_at, None);
        assert!(!stored.capabilities.has_reasoning_levels);
        assert!(
            stored.capabilities.has_model_list,
            "other capabilities stay"
        );

        // Another model with capabilities set in the same save: kept.
        let mut set = stored.clone();
        set.model.model_id = "third-model".into();
        set.capabilities.can_think = Some(false);
        service.save_profile(&set).unwrap();
        let stored = service.get_profile("p1").unwrap().unwrap();
        assert_eq!(stored.capabilities.can_think, Some(false));
    }

    #[test]
    fn reasoning_seen_marks_an_unknown_profile_once() {
        let path = temp_db("reasoning-seen");
        let service = SettingsService::new(SqliteSettingsStore::open(&path).unwrap());
        let mut p = profile("p1");
        p.capabilities.can_think = None;
        service.save_profile(&p).unwrap();

        let updated = service.record_reasoning_seen("p1", 7).unwrap().unwrap();
        assert_eq!(updated.capabilities.can_think, Some(true));
        assert_eq!(updated.capabilities.can_think_detected_at, Some(7));
        assert_eq!(service.get_profile("p1").unwrap().unwrap(), updated);
        assert!(service.record_reasoning_seen("p1", 8).unwrap().is_none());
        assert!(service
            .record_reasoning_seen("missing", 9)
            .unwrap()
            .is_none());
    }

    #[test]
    fn schema_applies_cleanly_on_fresh_db() {
        let path = temp_db("fresh");
        let store = SqliteSettingsStore::open(&path).unwrap();
        // Defaults on a fresh store.
        let settings = store.load_app_settings().unwrap();
        assert_eq!(settings.selected_provider_id, "");
        assert!(store.list_provider_profiles().unwrap().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn settings_round_trip() {
        let path = temp_db("settings");
        let store = SqliteSettingsStore::open(&path).unwrap();
        store
            .save_app_settings(&AppSettings {
                selected_provider_id: "p1".to_string(),
            })
            .unwrap();
        let loaded = store.load_app_settings().unwrap();
        assert_eq!(loaded.selected_provider_id, "p1");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn profiles_upsert_list_get_delete() {
        let path = temp_db("profiles");
        let store = SqliteSettingsStore::open(&path).unwrap();

        store.upsert_provider_profile(&profile("p1")).unwrap();
        store.upsert_provider_profile(&profile("p2")).unwrap();

        let list = store.list_provider_profiles().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "p1");
        assert_eq!(list[1].id, "p2");

        let got = store.get_provider_profile("p1").unwrap().unwrap();
        assert_eq!(got.id, "p1");
        assert_eq!(got.model.model_id, "gpt-4o");
        assert!(got.capabilities.has_tool_call);

        // Upsert update in place (same id).
        let mut updated = profile("p1");
        updated.name = "renamed".to_string();
        store.upsert_provider_profile(&updated).unwrap();
        assert_eq!(
            store.get_provider_profile("p1").unwrap().unwrap().name,
            "renamed"
        );
        assert_eq!(store.list_provider_profiles().unwrap().len(), 2);

        // Delete.
        store.delete_provider_profile("p1").unwrap();
        assert!(store.get_provider_profile("p1").unwrap().is_none());
        assert_eq!(store.list_provider_profiles().unwrap().len(), 1);

        // Deleting a missing profile errors.
        assert!(store.delete_provider_profile("missing").is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn settings_survive_reopen() {
        let path = temp_db("reopen");

        {
            let store = SqliteSettingsStore::open(&path).unwrap();
            store
                .save_app_settings(&AppSettings {
                    selected_provider_id: "p9".to_string(),
                })
                .unwrap();
            store.upsert_provider_profile(&profile("p9")).unwrap();
        }

        let reopened = SqliteSettingsStore::open(&path).unwrap();
        assert_eq!(
            reopened.load_app_settings().unwrap().selected_provider_id,
            "p9"
        );
        assert!(reopened.get_provider_profile("p9").unwrap().is_some());
        let _ = std::fs::remove_file(&path);
    }
}
