//! Credential storage for provider API keys (`DA-5`, K-009).
//!
//! A [`crate::settings::ProviderProfile`] stores only an opaque
//! `credential_reference`. The key itself lives in a [`CredentialStore`]: the OS
//! credential store in the app ([`KeyringCredentialStore`], Windows Credential
//! Manager on Windows) and an in-memory store in tests
//! ([`MemoryCredentialStore`]).
//!
//! Keys travel inside [`Secret`], whose `Debug` and `Display` print a fixed
//! placeholder, so a key cannot reach a log, an error, or an event through
//! formatting. Keys are never returned to the frontend.

use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::Result;

/// The prefix of a credential reference that points into a [`CredentialStore`].
pub const KEYRING_REFERENCE_PREFIX: &str = "keyring:";

/// The service name keys are filed under in the OS credential store.
pub const KEYRING_SERVICE: &str = "catalysta";

/// A secret value (an API key). Formatting never reveals it.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// Wrap a secret value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The secret value. Call only where the value must be used (for example to
    /// build an `Authorization` header), never to log or display it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret([redacted])")
    }
}

impl std::fmt::Display for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[redacted]")
    }
}

/// The credential reference stored on a profile whose key is in the store.
pub fn reference_for_profile(profile_id: &str) -> String {
    format!("{KEYRING_REFERENCE_PREFIX}{profile_id}")
}

/// Whether a reference points into a [`CredentialStore`].
pub fn is_store_reference(reference: &str) -> bool {
    reference.starts_with(KEYRING_REFERENCE_PREFIX)
}

/// Where API keys are kept.
pub trait CredentialStore: Send + Sync {
    /// Store `secret` under `reference`, replacing any previous value.
    fn set(&self, reference: &str, secret: &Secret) -> Result<()>;
    /// The secret stored under `reference`, if any.
    fn get(&self, reference: &str) -> Result<Option<Secret>>;
    /// Remove the secret under `reference`. Removing a missing entry succeeds.
    fn delete(&self, reference: &str) -> Result<()>;
}

/// Resolve the API key for a profile's credential reference.
///
/// An empty reference means the endpoint needs no key. A reference that does
/// not point into the store is a legacy value from before the store existed;
/// [`migrate_legacy_reference`] moves those into the store at startup.
pub fn resolve_key(store: &dyn CredentialStore, reference: &str) -> Result<Option<Secret>> {
    if reference.is_empty() {
        return Ok(None);
    }
    if !is_store_reference(reference) {
        anyhow::bail!("the profile's credential has not been moved into the credential store");
    }
    store.get(reference)
}

/// Move a legacy plain-text credential into the store.
///
/// Before Sprint 4 a non-empty `credential_reference` was sent as the bearer
/// token itself. If `reference` is such a value, it is stored under
/// [`reference_for_profile`] and the new reference is returned so the caller can
/// save the profile. Returns `None` when there is nothing to migrate.
pub fn migrate_legacy_reference(
    store: &dyn CredentialStore,
    profile_id: &str,
    reference: &str,
) -> Result<Option<String>> {
    if reference.is_empty() || is_store_reference(reference) {
        return Ok(None);
    }
    let new_reference = reference_for_profile(profile_id);
    store.set(&new_reference, &Secret::new(reference))?;
    Ok(Some(new_reference))
}

/// Make sure a profile holds only a store reference, moving a legacy
/// plain-text value into the store. Returns whether the profile changed (and so
/// must be saved).
pub fn secure_profile(
    store: &dyn CredentialStore,
    profile: &mut crate::settings::ProviderProfile,
) -> Result<bool> {
    match migrate_legacy_reference(store, &profile.id, &profile.credential_reference)? {
        Some(reference) => {
            profile.credential_reference = reference;
            Ok(true)
        }
        None => Ok(false),
    }
}

/// Store `key` for a profile (or remove it when `key` is empty) and set the
/// profile's reference to match.
pub fn set_profile_key(
    store: &dyn CredentialStore,
    profile: &mut crate::settings::ProviderProfile,
    key: &str,
) -> Result<()> {
    let reference = reference_for_profile(&profile.id);
    if key.is_empty() {
        store.delete(&reference)?;
        profile.credential_reference = String::new();
    } else {
        store.set(&reference, &Secret::new(key))?;
        profile.credential_reference = reference;
    }
    Ok(())
}

/// The OS credential store, through the `keyring` crate.
#[derive(Debug, Default)]
pub struct KeyringCredentialStore;

impl KeyringCredentialStore {
    fn entry(reference: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(KEYRING_SERVICE, reference)
            .map_err(|e| anyhow::anyhow!("credential store unavailable: {e}"))
    }
}

impl CredentialStore for KeyringCredentialStore {
    fn set(&self, reference: &str, secret: &Secret) -> Result<()> {
        Self::entry(reference)?
            .set_password(secret.expose())
            .map_err(|e| anyhow::anyhow!("failed to store credential: {e}"))
    }

    fn get(&self, reference: &str) -> Result<Option<Secret>> {
        match Self::entry(reference)?.get_password() {
            Ok(value) => Ok(Some(Secret::new(value))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(anyhow::anyhow!("failed to read credential: {e}")),
        }
    }

    fn delete(&self, reference: &str) -> Result<()> {
        match Self::entry(reference)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(anyhow::anyhow!("failed to delete credential: {e}")),
        }
    }
}

/// An in-memory store for tests.
#[derive(Debug, Default)]
pub struct MemoryCredentialStore {
    entries: Mutex<HashMap<String, Secret>>,
}

impl CredentialStore for MemoryCredentialStore {
    fn set(&self, reference: &str, secret: &Secret) -> Result<()> {
        self.entries
            .lock()
            .expect("credential store lock poisoned")
            .insert(reference.to_string(), secret.clone());
        Ok(())
    }

    fn get(&self, reference: &str) -> Result<Option<Secret>> {
        Ok(self
            .entries
            .lock()
            .expect("credential store lock poisoned")
            .get(reference)
            .cloned())
    }

    fn delete(&self, reference: &str) -> Result<()> {
        self.entries
            .lock()
            .expect("credential store lock poisoned")
            .remove(reference);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "sk-test-0123456789abcdef";

    #[test]
    fn secret_formatting_never_reveals_the_value() {
        let secret = Secret::new(KEY);
        assert!(!format!("{secret:?}").contains(KEY));
        assert!(!format!("{secret}").contains(KEY));
        assert!(!format!("{:?}", Some(secret.clone())).contains(KEY));
        assert_eq!(secret.expose(), KEY);
    }

    #[test]
    fn memory_store_round_trips_and_deletes() {
        let store = MemoryCredentialStore::default();
        let reference = reference_for_profile("p1");
        store.set(&reference, &Secret::new(KEY)).unwrap();
        assert_eq!(
            resolve_key(&store, &reference).unwrap().unwrap().expose(),
            KEY
        );
        store.delete(&reference).unwrap();
        assert!(store.get(&reference).unwrap().is_none());
        store.delete(&reference).unwrap();
    }

    #[test]
    fn empty_reference_means_no_key() {
        let store = MemoryCredentialStore::default();
        assert!(resolve_key(&store, "").unwrap().is_none());
    }

    #[test]
    fn legacy_reference_is_refused_until_migrated() {
        let store = MemoryCredentialStore::default();
        let error = resolve_key(&store, KEY).unwrap_err().to_string();
        assert!(!error.contains(KEY), "the error must not echo the key");

        let migrated = migrate_legacy_reference(&store, "p1", KEY)
            .unwrap()
            .expect("a legacy value is migrated");
        assert_eq!(migrated, reference_for_profile("p1"));
        assert_eq!(
            resolve_key(&store, &migrated).unwrap().unwrap().expose(),
            KEY
        );
        assert!(migrate_legacy_reference(&store, "p1", &migrated)
            .unwrap()
            .is_none());
    }

    #[test]
    fn set_profile_key_sets_and_clears_the_reference() {
        let store = MemoryCredentialStore::default();
        let mut profile = crate::settings::ProviderProfile::with_id("p1");
        set_profile_key(&store, &mut profile, KEY).unwrap();
        assert_eq!(profile.credential_reference, reference_for_profile("p1"));
        assert!(!format!("{profile:?}").contains(KEY));
        set_profile_key(&store, &mut profile, "").unwrap();
        assert!(profile.credential_reference.is_empty());
        assert!(store.get(&reference_for_profile("p1")).unwrap().is_none());
    }

    #[test]
    fn secure_profile_moves_a_plain_key_out_of_the_profile() {
        let store = MemoryCredentialStore::default();
        let mut profile = crate::settings::ProviderProfile::with_id("p1");
        profile.credential_reference = KEY.to_string();
        assert!(secure_profile(&store, &mut profile).unwrap());
        assert!(!profile.credential_reference.contains(KEY));
        assert!(!secure_profile(&store, &mut profile).unwrap());
    }

    /// Exercises the real OS store. Skipped where no credential service is
    /// available (for example some CI runners), and on platforms other than
    /// Windows: `keyring` is built with only its `windows-native` backend, so
    /// elsewhere it falls back to an in-memory mock where a write succeeds but
    /// a new entry reads back empty.
    #[test]
    fn keyring_store_round_trips_when_available() {
        if !cfg!(windows) {
            eprintln!("skipping: keyring has no native backend on this platform");
            return;
        }
        let store = KeyringCredentialStore;
        let reference = format!(
            "{KEYRING_REFERENCE_PREFIX}catalysta-test-{}",
            std::process::id()
        );
        if store.set(&reference, &Secret::new(KEY)).is_err() {
            eprintln!("skipping: no OS credential store available");
            return;
        }
        let read = store.get(&reference).unwrap();
        store.delete(&reference).unwrap();
        assert_eq!(read.unwrap().expose(), KEY);
        assert!(store.get(&reference).unwrap().is_none());
    }
}
