//! Ledger persistence: the [`LedgerStore`] trait, a SQLite store, and an
//! in-memory store for tests.

use std::path::Path;
use std::sync::Mutex;

use anyhow::{anyhow, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};

use super::calibration::{Calibration, CalibrationStore, FitSums};
use super::todo;
use super::{
    content_hash, new_id, ContextOperation, Conversation, ItemKind, LedgerItem, NewItem,
    OperationKind, Provenance,
};
use crate::conversation::history::{ASSISTANT_EVENT_KIND, USER_EVENT_KIND};
use crate::event::Event;

/// The `ledger_meta` key that marks the Sprint 3 event import as done.
const LEGACY_IMPORT_KEY: &str = "legacy_event_import";

/// Append-only storage for conversations, ledger items, and context operations.
///
/// There is deliberately no method that updates or deletes an item or an
/// operation (`CX-1`).
pub trait LedgerStore: Send + Sync {
    /// Create a conversation.
    fn create_conversation(&self, title: &str) -> Result<Conversation>;
    /// All conversations, oldest first.
    fn conversations(&self) -> Result<Vec<Conversation>>;
    /// Append an item; the store assigns `id`, `seq`, hash, and time.
    fn append_item(&self, item: NewItem) -> Result<LedgerItem>;
    /// A conversation's items in ledger order.
    fn items(&self, conversation_id: &str) -> Result<Vec<LedgerItem>>;
    /// Record a context operation.
    fn append_operation(
        &self,
        conversation_id: &str,
        kind: OperationKind,
        item_ids: &[String],
        reason: &str,
        decided_by: &str,
    ) -> Result<ContextOperation>;
    /// A conversation's operations in order.
    fn operations(&self, conversation_id: &str) -> Result<Vec<ContextOperation>>;
    /// Record several context operations in one transaction: all or none
    /// (`CX-11`). Used for a step's batch of truncations (`CX-10`).
    fn append_operations(
        &self,
        conversation_id: &str,
        operations: &[NewOperation],
    ) -> Result<Vec<ContextOperation>>;
    /// Record a summary item and the `compact` operation that replaces items
    /// with it, in one transaction (`CX-7`, `CX-11`): a failure leaves the last
    /// valid view untouched.
    fn append_compaction(
        &self,
        summary: NewItem,
        operation: NewOperation,
    ) -> Result<(LedgerItem, ContextOperation)>;
    /// The conversation's todo list as last saved; empty when there is none.
    /// It is state of its own, not an item, so no context operation reaches it.
    fn todo_list(&self, conversation_id: &str) -> Result<Vec<todo::Entry>>;
    /// Save the conversation's todo list in place of the earlier one.
    fn save_todo_list(&self, conversation_id: &str, entries: &[todo::Entry]) -> Result<()>;
}

/// A context operation before the store records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewOperation {
    pub kind: OperationKind,
    pub item_ids: Vec<String>,
    pub reason: String,
    pub decided_by: String,
    /// The branch the operation is about (branch and fold operations only).
    pub branch_id: Option<String>,
}

impl NewOperation {
    pub fn new(
        kind: OperationKind,
        item_ids: Vec<String>,
        reason: impl Into<String>,
        decided_by: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            item_ids,
            reason: reason.into(),
            decided_by: decided_by.into(),
            branch_id: None,
        }
    }

    /// The same operation, about `branch_id`.
    pub fn for_branch(mut self, branch_id: impl Into<String>) -> Self {
        self.branch_id = Some(branch_id.into());
        self
    }
}

/// The next turn number for a conversation: one past the highest turn so far.
pub fn next_turn(items: &[LedgerItem]) -> u32 {
    items.iter().map(|item| item.turn).max().unwrap_or(0) + 1
}

/// Build the ledger items for Sprint 3 `user`/`assistant` events, in order.
///
/// Each user event starts a turn; an assistant event's `reasoning` field, when
/// present, becomes a separate reasoning item before the reply.
fn legacy_items(conversation_id: &str, events: &[Event]) -> Vec<NewItem> {
    let mut items = Vec::new();
    let mut turn = 0;
    for event in events {
        let content = match event.payload.get("content").and_then(|c| c.as_str()) {
            Some(content) => content.to_string(),
            None => continue,
        };
        let run_id = format!("import_{}", event.id);
        match event.kind.as_str() {
            USER_EVENT_KIND => {
                turn += 1;
                items.push(NewItem::new(
                    conversation_id,
                    &run_id,
                    turn,
                    ItemKind::UserMessage,
                    content,
                ));
            }
            ASSISTANT_EVENT_KIND => {
                let turn = turn.max(1);
                if let Some(reasoning) = event
                    .payload
                    .get("reasoning")
                    .and_then(|r| r.as_str())
                    .filter(|r| !r.is_empty())
                {
                    items.push(NewItem::new(
                        conversation_id,
                        &run_id,
                        turn,
                        ItemKind::Reasoning,
                        reasoning,
                    ));
                }
                items.push(NewItem::new(
                    conversation_id,
                    &run_id,
                    turn,
                    ItemKind::AssistantMessage,
                    content,
                ));
            }
            _ => {}
        }
    }
    items
}

/// SQLite-backed ledger, sharing the application database.
pub struct SqliteLedgerStore {
    conn: Mutex<Connection>,
}

impl SqliteLedgerStore {
    /// Open the database at `path`, applying forward migrations.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        crate::persistence_sqlite::migrations().to_latest(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().expect("ledger store mutex poisoned")
    }

    /// Import Sprint 3 `user`/`assistant` events into one conversation, once.
    ///
    /// Returns the created conversation, or `None` if the import already ran or
    /// there was nothing to import. The import and its marker are written in one
    /// transaction, so an interrupted import is retried whole.
    pub fn import_legacy_events(&self, events: &[Event]) -> Result<Option<Conversation>> {
        let mut conn = self.conn();
        let done: Option<String> = conn
            .query_row(
                "SELECT value FROM ledger_meta WHERE key = ?1",
                params![LEGACY_IMPORT_KEY],
                |row| row.get(0),
            )
            .optional()?;
        if done.is_some() {
            return Ok(None);
        }
        let tx = conn.transaction()?;
        let conversation = Conversation {
            id: new_id("conv"),
            title: "Earlier conversation".to_string(),
            created_at: events.first().map_or_else(Event::now_ms, |e| e.created_at),
        };
        let items = legacy_items(&conversation.id, events);
        if !items.is_empty() {
            insert_conversation(&tx, &conversation)?;
            for item in items {
                insert_item(&tx, item)?;
            }
        }
        tx.execute(
            "INSERT INTO ledger_meta (key, value) VALUES (?1, ?2)",
            params![LEGACY_IMPORT_KEY, Event::now_ms().to_string()],
        )?;
        let imported = tx
            .query_row(
                "SELECT COUNT(*) FROM conversations WHERE id = ?1",
                params![conversation.id],
                |row| row.get::<_, i64>(0),
            )
            .map(|count| count > 0)?;
        tx.commit()?;
        Ok(imported.then_some(conversation))
    }
}

fn insert_conversation(conn: &Connection, conversation: &Conversation) -> Result<()> {
    conn.execute(
        "INSERT INTO conversations (id, title, created_at) VALUES (?1, ?2, ?3)",
        params![conversation.id, conversation.title, conversation.created_at],
    )?;
    Ok(())
}

fn provenance_str(provenance: Provenance) -> &'static str {
    match provenance {
        Provenance::Trusted => "trusted",
        Provenance::Untrusted => "untrusted",
    }
}

fn insert_item(conn: &Connection, item: NewItem) -> Result<LedgerItem> {
    let id = new_id("itm");
    let hash = content_hash(item.kind, &item.content);
    let created_at = Event::now_ms();
    conn.execute(
        "INSERT INTO ledger_items
            (id, conversation_id, run_id, turn, kind, content, token_estimate,
             provenance, refs, branch_id, content_hash, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, ?10, ?11)",
        params![
            id,
            item.conversation_id,
            item.run_id,
            item.turn,
            item.kind.as_str(),
            item.content,
            item.token_estimate,
            provenance_str(item.provenance),
            serde_json::to_string(&item.refs)?,
            hash,
            created_at,
        ],
    )?;
    let seq = conn.last_insert_rowid() as u64;
    Ok(LedgerItem {
        id,
        seq,
        conversation_id: item.conversation_id,
        run_id: item.run_id,
        turn: item.turn,
        kind: item.kind,
        content: item.content,
        token_estimate: item.token_estimate,
        provenance: item.provenance,
        refs: item.refs,
        branch_id: None,
        content_hash: hash,
        created_at,
    })
}

fn insert_operation(
    conn: &Connection,
    conversation_id: &str,
    operation: &NewOperation,
) -> Result<ContextOperation> {
    let id = new_id("op");
    let created_at = Event::now_ms();
    conn.execute(
        "INSERT INTO context_operations
            (id, conversation_id, kind, item_ids, reason, decided_by, created_at, branch_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            conversation_id,
            operation.kind.as_str(),
            serde_json::to_string(&operation.item_ids)?,
            operation.reason,
            operation.decided_by,
            created_at,
            operation.branch_id
        ],
    )?;
    Ok(ContextOperation {
        id,
        seq: conn.last_insert_rowid() as u64,
        conversation_id: conversation_id.to_string(),
        kind: operation.kind,
        item_ids: operation.item_ids.clone(),
        reason: operation.reason.clone(),
        decided_by: operation.decided_by.clone(),
        branch_id: operation.branch_id.clone(),
        created_at,
    })
}

impl LedgerStore for SqliteLedgerStore {
    fn todo_list(&self, conversation_id: &str) -> Result<Vec<todo::Entry>> {
        let saved: Option<String> = self
            .conn()
            .query_row(
                "SELECT entries FROM todo_lists WHERE conversation_id = ?1",
                [conversation_id],
                |row| row.get(0),
            )
            .optional()?;
        saved.map_or_else(
            || Ok(Vec::new()),
            |text| serde_json::from_str(&text).context("reading the saved todo list"),
        )
    }

    fn save_todo_list(&self, conversation_id: &str, entries: &[todo::Entry]) -> Result<()> {
        self.conn().execute(
            "INSERT INTO todo_lists (conversation_id, entries, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (conversation_id)
             DO UPDATE SET entries = excluded.entries, updated_at = excluded.updated_at",
            rusqlite::params![
                conversation_id,
                serde_json::to_string(entries)?,
                Event::now_ms()
            ],
        )?;
        Ok(())
    }

    fn create_conversation(&self, title: &str) -> Result<Conversation> {
        let conversation = Conversation {
            id: new_id("conv"),
            title: title.to_string(),
            created_at: Event::now_ms(),
        };
        insert_conversation(&self.conn(), &conversation)?;
        Ok(conversation)
    }

    fn conversations(&self) -> Result<Vec<Conversation>> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT id, title, created_at FROM conversations ORDER BY created_at, id")?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Conversation {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    created_at: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn append_item(&self, item: NewItem) -> Result<LedgerItem> {
        insert_item(&self.conn(), item)
    }

    fn items(&self, conversation_id: &str) -> Result<Vec<LedgerItem>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT seq, id, conversation_id, run_id, turn, kind, content, token_estimate,
                    provenance, refs, branch_id, content_hash, created_at
             FROM ledger_items WHERE conversation_id = ?1 ORDER BY seq",
        )?;
        let rows = stmt
            .query_map(params![conversation_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, u32>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, u32>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, i64>(12)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(
                |(
                    seq,
                    id,
                    conversation_id,
                    run_id,
                    turn,
                    kind,
                    content,
                    token_estimate,
                    provenance,
                    refs,
                    branch_id,
                    content_hash,
                    created_at,
                )| {
                    Ok(LedgerItem {
                        id,
                        seq: seq as u64,
                        conversation_id,
                        run_id,
                        turn,
                        kind: ItemKind::parse(&kind)
                            .ok_or_else(|| anyhow!("unknown ledger item kind {kind:?}"))?,
                        content,
                        token_estimate,
                        provenance: if provenance == "trusted" {
                            Provenance::Trusted
                        } else {
                            Provenance::Untrusted
                        },
                        refs: serde_json::from_str(&refs)?,
                        branch_id,
                        content_hash,
                        created_at,
                    })
                },
            )
            .collect()
    }

    fn append_operation(
        &self,
        conversation_id: &str,
        kind: OperationKind,
        item_ids: &[String],
        reason: &str,
        decided_by: &str,
    ) -> Result<ContextOperation> {
        insert_operation(
            &self.conn(),
            conversation_id,
            &NewOperation::new(kind, item_ids.to_vec(), reason, decided_by),
        )
    }

    fn append_operations(
        &self,
        conversation_id: &str,
        operations: &[NewOperation],
    ) -> Result<Vec<ContextOperation>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let recorded = operations
            .iter()
            .map(|op| insert_operation(&tx, conversation_id, op))
            .collect::<Result<Vec<_>>>()?;
        tx.commit()?;
        Ok(recorded)
    }

    fn append_compaction(
        &self,
        summary: NewItem,
        operation: NewOperation,
    ) -> Result<(LedgerItem, ContextOperation)> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let conversation_id = summary.conversation_id.clone();
        let item = insert_item(&tx, summary)?;
        let operation = insert_operation(&tx, &conversation_id, &operation)?;
        tx.commit()?;
        Ok((item, operation))
    }

    fn operations(&self, conversation_id: &str) -> Result<Vec<ContextOperation>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT seq, id, kind, item_ids, reason, decided_by, created_at, branch_id
             FROM context_operations WHERE conversation_id = ?1 ORDER BY seq",
        )?;
        let rows = stmt
            .query_map(params![conversation_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, Option<String>>(7)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(
                |(seq, id, kind, item_ids, reason, decided_by, created_at, branch_id)| {
                    Ok(ContextOperation {
                        id,
                        seq: seq as u64,
                        conversation_id: conversation_id.to_string(),
                        kind: OperationKind::parse(&kind)
                            .ok_or_else(|| anyhow!("unknown context operation {kind:?}"))?,
                        item_ids: serde_json::from_str(&item_ids)?,
                        reason,
                        decided_by,
                        branch_id,
                        created_at,
                    })
                },
            )
            .collect()
    }
}

impl CalibrationStore for SqliteLedgerStore {
    fn load_calibration(&self, profile_id: &str) -> Result<Calibration> {
        let row = self
            .conn()
            .query_row(
                "SELECT factor, samples, no_usage_responses, usage_option_rejected,
                        reasoning_option_rejected, thinking_option_rejected,
                        overhead, fit_w, fit_x, fit_y, fit_xx, fit_xy, max_raw
                 FROM token_calibration WHERE profile_id = ?1",
                params![profile_id],
                |row| {
                    Ok(Calibration {
                        factor: row.get(0)?,
                        samples: row.get(1)?,
                        no_usage_responses: row.get(2)?,
                        usage_option_rejected: row.get::<_, i64>(3)? != 0,
                        reasoning_option_rejected: row.get::<_, i64>(4)? != 0,
                        thinking_option_rejected: row.get::<_, i64>(5)? != 0,
                        overhead: row.get(6)?,
                        fit: FitSums {
                            w: row.get(7)?,
                            x: row.get(8)?,
                            y: row.get(9)?,
                            xx: row.get(10)?,
                            xy: row.get(11)?,
                        },
                        max_raw: row.get(12)?,
                    })
                },
            )
            .optional()?;
        Ok(row.unwrap_or_default())
    }

    fn save_calibration(&self, profile_id: &str, calibration: &Calibration) -> Result<()> {
        self.conn().execute(
            "INSERT INTO token_calibration
                (profile_id, factor, samples, no_usage_responses, usage_option_rejected,
                 reasoning_option_rejected, thinking_option_rejected,
                 overhead, fit_w, fit_x, fit_y, fit_xx, fit_xy, max_raw)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(profile_id) DO UPDATE SET
                factor = excluded.factor,
                samples = excluded.samples,
                no_usage_responses = excluded.no_usage_responses,
                usage_option_rejected = excluded.usage_option_rejected,
                reasoning_option_rejected = excluded.reasoning_option_rejected,
                thinking_option_rejected = excluded.thinking_option_rejected,
                overhead = excluded.overhead,
                fit_w = excluded.fit_w,
                fit_x = excluded.fit_x,
                fit_y = excluded.fit_y,
                fit_xx = excluded.fit_xx,
                fit_xy = excluded.fit_xy,
                max_raw = excluded.max_raw",
            params![
                profile_id,
                calibration.factor,
                calibration.samples,
                calibration.no_usage_responses,
                calibration.usage_option_rejected as i64,
                calibration.reasoning_option_rejected as i64,
                calibration.thinking_option_rejected as i64,
                calibration.overhead,
                calibration.fit.w,
                calibration.fit.x,
                calibration.fit.y,
                calibration.fit.xx,
                calibration.fit.xy,
                calibration.max_raw,
            ],
        )?;
        Ok(())
    }
}

impl crate::tools::blob::BlobStore for SqliteLedgerStore {
    fn put_blob(&self, content: &str) -> Result<String> {
        let handle = crate::tools::blob::blob_handle(content);
        self.conn().execute(
            "INSERT OR IGNORE INTO blobs (handle, content, created_at) VALUES (?1, ?2, ?3)",
            params![handle, content, Event::now_ms()],
        )?;
        Ok(handle)
    }

    fn get_blob(&self, handle: &str) -> Result<Option<String>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT content FROM blobs WHERE handle = ?1",
                params![handle],
                |row| row.get(0),
            )
            .optional()?)
    }
}

impl crate::tools::lifecycle::ExecutionLog for SqliteLedgerStore {
    fn record_transition(&self, t: &crate::tools::lifecycle::ExecutionTransition) -> Result<()> {
        self.conn().execute(
            "INSERT INTO tool_executions (execution_id, run_id, call_id, tool, state, error_kind, \
             truncated, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                t.execution_id,
                t.run_id,
                t.call_id,
                t.tool,
                t.state.as_str(),
                t.error_kind.map(|k| k.as_str()),
                t.truncated,
                t.created_at
            ],
        )?;
        Ok(())
    }

    fn transitions(
        &self,
        run_id: &str,
    ) -> Result<Vec<crate::tools::lifecycle::ExecutionTransition>> {
        use crate::tools::lifecycle::{ExecutionState, ExecutionTransition};
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT execution_id, run_id, call_id, tool, state, error_kind, truncated, created_at \
             FROM tool_executions WHERE run_id = ?1 ORDER BY seq",
        )?;
        let rows = stmt.query_map(params![run_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, bool>(6)?,
                row.get::<_, i64>(7)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (execution_id, run_id, call_id, tool, state, error_kind, truncated, created_at) =
                row?;
            out.push(ExecutionTransition {
                execution_id,
                run_id,
                call_id,
                tool,
                state: ExecutionState::parse(&state)
                    .ok_or_else(|| anyhow!("unknown execution state {state}"))?,
                error_kind: error_kind
                    .map(|k| serde_json::from_value(serde_json::Value::String(k)))
                    .transpose()?,
                truncated,
                created_at,
            });
        }
        Ok(out)
    }
}

/// An in-memory ledger for tests and the soak suite.
#[derive(Debug, Default)]
pub struct MemoryLedgerStore {
    state: Mutex<MemoryState>,
}

#[derive(Debug, Default)]
struct MemoryState {
    conversations: Vec<Conversation>,
    items: Vec<LedgerItem>,
    operations: Vec<ContextOperation>,
    calibration: std::collections::HashMap<String, Calibration>,
    blobs: std::collections::HashMap<String, String>,
    transitions: Vec<crate::tools::lifecycle::ExecutionTransition>,
    todo_lists: std::collections::HashMap<String, Vec<todo::Entry>>,
}

impl MemoryState {
    fn push_item(&mut self, item: NewItem) -> Result<LedgerItem> {
        if !self
            .conversations
            .iter()
            .any(|c| c.id == item.conversation_id)
        {
            anyhow::bail!("no conversation {}", item.conversation_id);
        }
        let stored = LedgerItem {
            id: new_id("itm"),
            seq: self.items.len() as u64 + 1,
            content_hash: content_hash(item.kind, &item.content),
            conversation_id: item.conversation_id,
            run_id: item.run_id,
            turn: item.turn,
            kind: item.kind,
            content: item.content,
            token_estimate: item.token_estimate,
            provenance: item.provenance,
            refs: item.refs,
            branch_id: None,
            created_at: Event::now_ms(),
        };
        self.items.push(stored.clone());
        Ok(stored)
    }

    fn push_operation(&mut self, conversation_id: &str, op: &NewOperation) -> ContextOperation {
        let operation = ContextOperation {
            id: new_id("op"),
            seq: self.operations.len() as u64 + 1,
            conversation_id: conversation_id.to_string(),
            kind: op.kind,
            item_ids: op.item_ids.clone(),
            reason: op.reason.clone(),
            decided_by: op.decided_by.clone(),
            branch_id: op.branch_id.clone(),
            created_at: Event::now_ms(),
        };
        self.operations.push(operation.clone());
        operation
    }
}

impl crate::tools::lifecycle::ExecutionLog for MemoryLedgerStore {
    fn record_transition(&self, t: &crate::tools::lifecycle::ExecutionTransition) -> Result<()> {
        self.state
            .lock()
            .expect("memory ledger mutex poisoned")
            .transitions
            .push(t.clone());
        Ok(())
    }

    fn transitions(
        &self,
        run_id: &str,
    ) -> Result<Vec<crate::tools::lifecycle::ExecutionTransition>> {
        Ok(self
            .state
            .lock()
            .expect("memory ledger mutex poisoned")
            .transitions
            .iter()
            .filter(|t| t.run_id == run_id)
            .cloned()
            .collect())
    }
}

impl crate::tools::blob::BlobStore for MemoryLedgerStore {
    fn put_blob(&self, content: &str) -> Result<String> {
        let handle = crate::tools::blob::blob_handle(content);
        self.state
            .lock()
            .expect("memory ledger mutex poisoned")
            .blobs
            .entry(handle.clone())
            .or_insert_with(|| content.to_string());
        Ok(handle)
    }

    fn get_blob(&self, handle: &str) -> Result<Option<String>> {
        Ok(self
            .state
            .lock()
            .expect("memory ledger mutex poisoned")
            .blobs
            .get(handle)
            .cloned())
    }
}

impl LedgerStore for MemoryLedgerStore {
    fn todo_list(&self, conversation_id: &str) -> Result<Vec<todo::Entry>> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Ok(state
            .todo_lists
            .get(conversation_id)
            .cloned()
            .unwrap_or_default())
    }

    fn save_todo_list(&self, conversation_id: &str, entries: &[todo::Entry]) -> Result<()> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !state.conversations.iter().any(|c| c.id == conversation_id) {
            anyhow::bail!("no conversation {conversation_id}");
        }
        state
            .todo_lists
            .insert(conversation_id.to_string(), entries.to_vec());
        Ok(())
    }

    fn create_conversation(&self, title: &str) -> Result<Conversation> {
        let conversation = Conversation {
            id: new_id("conv"),
            title: title.to_string(),
            created_at: Event::now_ms(),
        };
        self.state
            .lock()
            .unwrap()
            .conversations
            .push(conversation.clone());
        Ok(conversation)
    }

    fn conversations(&self) -> Result<Vec<Conversation>> {
        Ok(self.state.lock().unwrap().conversations.clone())
    }

    fn append_item(&self, item: NewItem) -> Result<LedgerItem> {
        self.state.lock().unwrap().push_item(item)
    }

    fn items(&self, conversation_id: &str) -> Result<Vec<LedgerItem>> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .items
            .iter()
            .filter(|item| item.conversation_id == conversation_id)
            .cloned()
            .collect())
    }

    fn append_operation(
        &self,
        conversation_id: &str,
        kind: OperationKind,
        item_ids: &[String],
        reason: &str,
        decided_by: &str,
    ) -> Result<ContextOperation> {
        Ok(self.state.lock().unwrap().push_operation(
            conversation_id,
            &NewOperation::new(kind, item_ids.to_vec(), reason, decided_by),
        ))
    }

    fn append_operations(
        &self,
        conversation_id: &str,
        operations: &[NewOperation],
    ) -> Result<Vec<ContextOperation>> {
        // One lock for the batch, so no reader sees part of it.
        let mut state = self.state.lock().unwrap();
        Ok(operations
            .iter()
            .map(|op| state.push_operation(conversation_id, op))
            .collect())
    }

    fn append_compaction(
        &self,
        summary: NewItem,
        operation: NewOperation,
    ) -> Result<(LedgerItem, ContextOperation)> {
        let mut state = self.state.lock().unwrap();
        let conversation_id = summary.conversation_id.clone();
        let item = state.push_item(summary)?;
        let operation = state.push_operation(&conversation_id, &operation);
        Ok((item, operation))
    }

    fn operations(&self, conversation_id: &str) -> Result<Vec<ContextOperation>> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .operations
            .iter()
            .filter(|op| op.conversation_id == conversation_id)
            .cloned()
            .collect())
    }
}

impl CalibrationStore for MemoryLedgerStore {
    fn load_calibration(&self, profile_id: &str) -> Result<Calibration> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .calibration
            .get(profile_id)
            .cloned()
            .unwrap_or_default())
    }

    fn save_calibration(&self, profile_id: &str, calibration: &Calibration) -> Result<()> {
        self.state
            .lock()
            .unwrap()
            .calibration
            .insert(profile_id.to_string(), calibration.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persistence::EventStore;
    use crate::persistence_sqlite::SqliteEventStore;
    use std::path::PathBuf;

    fn temp_db(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("catalysta-ledger-{name}-{nanos}.sqlite"))
    }

    #[test]
    fn sqlite_store_appends_and_reads_in_order() {
        let store = SqliteLedgerStore::open(&temp_db("order")).unwrap();
        let conversation = store.create_conversation("t").unwrap();
        let first = store
            .append_item(NewItem::new(
                &conversation.id,
                "r1",
                1,
                ItemKind::UserMessage,
                "hello",
            ))
            .unwrap();
        let second = store
            .append_item(NewItem::new(
                &conversation.id,
                "r1",
                1,
                ItemKind::AssistantMessage,
                "hi there",
            ))
            .unwrap();
        assert!(second.seq > first.seq);
        let items = store.items(&conversation.id).unwrap();
        assert_eq!(items, vec![first, second]);
        assert_eq!(next_turn(&items), 2);
    }

    /// A store whose `context_operations` inserts fail when the reason is
    /// `boom`, to prove the multi-row writes are all-or-nothing (`CX-11`).
    fn store_failing_on_boom(name: &str) -> SqliteLedgerStore {
        let path = temp_db(name);
        let store = SqliteLedgerStore::open(&path).unwrap();
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER boom BEFORE INSERT ON context_operations
                 WHEN NEW.reason = 'boom' BEGIN SELECT RAISE(ABORT, 'boom'); END;",
            )
            .unwrap();
        store
    }

    #[test]
    fn a_failed_compaction_records_neither_summary_nor_operation() {
        let store = store_failing_on_boom("compaction");
        let conversation = store.create_conversation("t").unwrap();
        let old = store
            .append_item(NewItem::new(
                &conversation.id,
                "r1",
                1,
                ItemKind::AssistantMessage,
                "a",
            ))
            .unwrap();
        let summary = NewItem::new(&conversation.id, "r2", 1, ItemKind::Summary, "digest");
        let failed = store.append_compaction(
            summary.clone(),
            NewOperation::new(OperationKind::Compact, vec![old.id.clone()], "boom", "test"),
        );
        assert!(failed.is_err());
        assert_eq!(store.items(&conversation.id).unwrap(), vec![old.clone()]);
        assert!(store.operations(&conversation.id).unwrap().is_empty());

        let (item, op) = store
            .append_compaction(
                summary,
                NewOperation::new(OperationKind::Compact, vec![old.id.clone()], "fits", "test"),
            )
            .unwrap();
        assert_eq!(item.kind, ItemKind::Summary);
        assert_eq!(op.kind, OperationKind::Compact);
        assert_eq!(store.operations(&conversation.id).unwrap(), vec![op]);
    }

    #[test]
    fn a_batch_of_operations_is_all_or_nothing() {
        let store = store_failing_on_boom("batch");
        let conversation = store.create_conversation("t").unwrap();
        let ops = |second_reason: &str| {
            vec![
                NewOperation::new(OperationKind::Truncate, vec!["a".into()], "stale", "t"),
                NewOperation::new(
                    OperationKind::Truncate,
                    vec!["b".into()],
                    second_reason,
                    "t",
                ),
            ]
        };
        assert!(store
            .append_operations(&conversation.id, &ops("boom"))
            .is_err());
        assert!(store.operations(&conversation.id).unwrap().is_empty());
        let recorded = store
            .append_operations(&conversation.id, &ops("stale"))
            .unwrap();
        assert_eq!(recorded.len(), 2);
        assert!(recorded[1].seq > recorded[0].seq);
        assert_eq!(store.operations(&conversation.id).unwrap(), recorded);
    }

    #[test]
    fn the_memory_store_records_batches_and_compactions() {
        let store = MemoryLedgerStore::default();
        let conversation = store.create_conversation("t").unwrap();
        let ops = vec![NewOperation::new(
            OperationKind::Restore,
            vec!["x".into()],
            "hold",
            "t",
        )];
        assert_eq!(
            store
                .append_operations(&conversation.id, &ops)
                .unwrap()
                .len(),
            1
        );
        let (item, _) = store
            .append_compaction(
                NewItem::new(&conversation.id, "r", 1, ItemKind::Summary, "d"),
                NewOperation::new(OperationKind::Compact, vec![], "fits", "t"),
            )
            .unwrap();
        assert_eq!(store.items(&conversation.id).unwrap(), vec![item]);
        assert!(store
            .append_compaction(
                NewItem::new("missing", "r", 1, ItemKind::Summary, "d"),
                NewOperation::new(OperationKind::Compact, vec![], "fits", "t"),
            )
            .is_err());
        assert_eq!(store.operations(&conversation.id).unwrap().len(), 2);
    }

    #[test]
    fn sqlite_rejects_updates_and_deletes() {
        let path = temp_db("immutable");
        let store = SqliteLedgerStore::open(&path).unwrap();
        let conversation = store.create_conversation("t").unwrap();
        store
            .append_item(NewItem::new(
                &conversation.id,
                "r",
                1,
                ItemKind::UserMessage,
                "x",
            ))
            .unwrap();
        store
            .append_operation(&conversation.id, OperationKind::Drop, &[], "r", "test")
            .unwrap();
        let conn = Connection::open(&path).unwrap();
        for statement in [
            "UPDATE ledger_items SET content = 'changed'",
            "DELETE FROM ledger_items",
            "UPDATE context_operations SET reason = 'changed'",
            "DELETE FROM context_operations",
        ] {
            let error = conn.execute(statement, []).unwrap_err().to_string();
            assert!(error.contains("immutable"), "{statement}: {error}");
        }
    }

    #[test]
    fn hashes_are_unchanged_after_further_appends() {
        let store = SqliteLedgerStore::open(&temp_db("hashes")).unwrap();
        let conversation = store.create_conversation("t").unwrap();
        for n in 0..20 {
            store
                .append_item(NewItem::new(
                    &conversation.id,
                    "r",
                    n,
                    ItemKind::UserMessage,
                    format!("message {n}"),
                ))
                .unwrap();
        }
        let before = store.items(&conversation.id).unwrap();
        for n in 20..40 {
            store
                .append_item(NewItem::new(
                    &conversation.id,
                    "r",
                    n,
                    ItemKind::AssistantMessage,
                    format!("reply {n}"),
                ))
                .unwrap();
        }
        let after = store.items(&conversation.id).unwrap();
        for (old, new) in before.iter().zip(&after) {
            assert_eq!(old, new);
            assert_eq!(new.content_hash, content_hash(new.kind, &new.content));
        }
    }

    #[test]
    fn legacy_events_are_imported_once_in_order() {
        let path = temp_db("import");
        let events = SqliteEventStore::open(&path).unwrap();
        events
            .append(&Event::new(
                USER_EVENT_KIND,
                serde_json::json!({"role": "user", "content": "q1"}),
            ))
            .unwrap();
        events
            .append(&Event::new(
                ASSISTANT_EVENT_KIND,
                serde_json::json!({"role": "assistant", "content": "a1", "reasoning": "think"}),
            ))
            .unwrap();
        events
            .append(&Event::new("record", serde_json::json!({"text": "noise"})))
            .unwrap();
        events
            .append(&Event::new(
                USER_EVENT_KIND,
                serde_json::json!({"role": "user", "content": "q2"}),
            ))
            .unwrap();
        let all = events.read_all().unwrap();

        let store = SqliteLedgerStore::open(&path).unwrap();
        let conversation = store
            .import_legacy_events(&all)
            .unwrap()
            .expect("the first import creates a conversation");
        let items = store.items(&conversation.id).unwrap();
        let summary: Vec<(u32, ItemKind, &str)> = items
            .iter()
            .map(|i| (i.turn, i.kind, i.content.as_str()))
            .collect();
        assert_eq!(
            summary,
            vec![
                (1, ItemKind::UserMessage, "q1"),
                (1, ItemKind::Reasoning, "think"),
                (1, ItemKind::AssistantMessage, "a1"),
                (2, ItemKind::UserMessage, "q2"),
            ]
        );
        // The events themselves are untouched, and a second run does nothing.
        assert_eq!(events.read_all().unwrap(), all);
        assert!(store.import_legacy_events(&all).unwrap().is_none());
        assert_eq!(store.conversations().unwrap().len(), 1);
    }

    #[test]
    fn import_with_no_chat_events_creates_nothing() {
        let store = SqliteLedgerStore::open(&temp_db("empty-import")).unwrap();
        assert!(store.import_legacy_events(&[]).unwrap().is_none());
        assert!(store.conversations().unwrap().is_empty());
    }

    #[test]
    fn migration_5_resets_old_calibration_but_keeps_rejections() {
        let path = temp_db("migration5");
        {
            let mut conn = Connection::open(&path).unwrap();
            crate::persistence_sqlite::migrations()
                .to_version(&mut conn, 4)
                .unwrap();
            conn.execute(
                "INSERT INTO token_calibration VALUES ('p', 2.18, 6, 0, 1, 0, 1)",
                [],
            )
            .unwrap();
        }
        let store = SqliteLedgerStore::open(&path).unwrap();
        let calibration = store.load_calibration("p").unwrap();
        assert!(!calibration.is_calibrated());
        assert_eq!(calibration.factor, 1.0);
        assert!(calibration.usage_option_rejected);
        assert!(calibration.thinking_option_rejected);
    }

    #[test]
    fn calibration_round_trips() {
        let store = SqliteLedgerStore::open(&temp_db("calibration")).unwrap();
        assert_eq!(store.load_calibration("p").unwrap(), Calibration::default());
        let mut calibration = Calibration {
            usage_option_rejected: true,
            reasoning_option_rejected: true,
            thinking_option_rejected: true,
            no_usage_responses: 1,
            ..Calibration::default()
        };
        for (raw, reported) in [(10, 30), (200, 300), (900, 1_200)] {
            calibration.observe(raw, Some(reported));
        }
        store.save_calibration("p", &calibration).unwrap();
        assert_eq!(store.load_calibration("p").unwrap(), calibration);
    }

    #[test]
    fn a_todo_list_outlasts_a_restart_and_each_conversation_has_its_own() {
        let path = temp_db("todo");
        let entry = |text: &str, status| todo::Entry {
            text: text.into(),
            status,
        };
        let first = entry("parser", todo::Status::InProgress);
        let second = entry("retries", todo::Status::Pending);
        let (one, two) = {
            let store = SqliteLedgerStore::open(&path).unwrap();
            let one = store.create_conversation("one").unwrap().id;
            let two = store.create_conversation("two").unwrap().id;
            store.save_todo_list(&one, &[first]).unwrap();
            store
                .save_todo_list(&one, std::slice::from_ref(&second))
                .unwrap();
            assert!(store.save_todo_list("conv_none", &[]).is_err());
            (one, two)
        };
        let store = SqliteLedgerStore::open(&path).unwrap();
        assert_eq!(store.todo_list(&one).unwrap(), [second]);
        assert!(store.todo_list(&two).unwrap().is_empty());
        drop(store);
        let _ = std::fs::remove_file(&path);
    }
}
