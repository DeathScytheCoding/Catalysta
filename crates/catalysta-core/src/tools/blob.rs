//! Content-addressed storage for full tool outputs (`TL-4`, D-041).
//!
//! When the ingestion cap cuts a result, the full text is stored here and the
//! result carries the handle. Blobs live in the application database (migration
//! 7) next to the ledger. A blob is written before the ledger item that names
//! it, so a crash in between leaves at most an unreferenced blob, never a
//! dangling handle.

use anyhow::Result;

/// Storage for full tool outputs, keyed by a handle derived from the content.
pub trait BlobStore: Send + Sync {
    /// Store `content` and return its handle. Storing the same content twice
    /// returns the same handle and keeps one copy.
    fn put_blob(&self, content: &str) -> Result<String>;
    /// The content stored under `handle`, if any.
    fn get_blob(&self, handle: &str) -> Result<Option<String>>;
}

/// The handle for `content`: a 64-bit FNV-1a hash plus the byte length, which
/// makes accidental collisions between different outputs implausible.
pub fn blob_handle(content: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in content.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("blob_{hash:016x}_{}", content.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{MemoryLedgerStore, SqliteLedgerStore};

    fn round_trip(store: &dyn BlobStore) {
        let handle = store.put_blob("full output").unwrap();
        assert_eq!(handle, blob_handle("full output"));
        assert_eq!(store.put_blob("full output").unwrap(), handle);
        assert_eq!(
            store.get_blob(&handle).unwrap().as_deref(),
            Some("full output")
        );
        assert_eq!(store.get_blob("blob_missing").unwrap(), None);
        assert_ne!(store.put_blob("other").unwrap(), handle);
    }

    #[test]
    fn memory_store_round_trips() {
        round_trip(&MemoryLedgerStore::default());
    }

    #[test]
    fn sqlite_store_round_trips_and_blobs_are_immutable() {
        let dir = crate::workspace::test_support::TempDir::new("blobs");
        let path = dir.path().join("db.sqlite");
        let store = SqliteLedgerStore::open(&path).unwrap();
        round_trip(&store);
        drop(store);
        let conn = rusqlite::Connection::open(&path).unwrap();
        assert!(conn.execute("UPDATE blobs SET content = 'x'", []).is_err());
        assert!(conn.execute("DELETE FROM blobs", []).is_err());
    }
}
