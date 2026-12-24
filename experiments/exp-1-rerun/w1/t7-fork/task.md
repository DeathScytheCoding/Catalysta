Let Catalysta fork a conversation: copy its ledger up to a point into a new conversation, so that work can go on from there without touching the original.

## What to build

1. In `crates/catalysta-core/src/context/mod.rs`, a new public type:

   ```rust
   #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(rename_all = "camelCase")]
   pub struct Fork {
       /// The new conversation.
       pub conversation: Conversation,
       /// How many ledger items were copied.
       pub items: u32,
       /// How many context operations were copied.
       pub operations: u32,
   }
   ```

2. A new method on the `LedgerStore` trait, implemented by **both** stores in `crates/catalysta-core/src/context/store.rs`:

   ```rust
   fn fork_conversation(
       &self,
       source_id: &str,
       through_seq: Option<u64>,
       title: Option<&str>,
   ) -> Result<Fork>;
   ```

   - **Items.** Every item of the source conversation whose `seq` is at most `through_seq` is copied, in ledger order; `None` copies all. A copy gets a new `id` and a new `seq` and belongs to the new conversation. Everything else stays exactly as it was: `run_id`, `turn`, `kind`, `content`, `token_estimate`, `provenance`, `refs`, `branch_id`, `content_hash`, and `created_at`.
   - **References.** One exception to that: an entry of `refs` that is the id of a copied item becomes the id of its copy. Other entries, such as tool call ids, stay.
   - **Operations.** Every context operation of the source is copied in order, with a new `id` and `seq`, and with its `item_ids` translated to the copies. Ids of items that were not copied are left out, and an operation with no ids left is not copied. `kind`, `reason`, `decided_by`, and `created_at` stay as they were.
   - **A cut may not separate a tool call from its results.** A `ToolCall` item holds the serialized `Vec<ToolCall>`, and a `ToolResult` item names the call it answers in `refs[0]`. If a copied `ToolCall` item contains a call that has a result in the source but not among the copied items, the fork is refused with an error whose text contains `cuts a tool call from its result` and the call's id. A call that has no result anywhere in the source does not stop the fork.
   - **Nothing to copy.** An unknown source conversation is an error whose text is `no conversation ID` with the id in place of `ID`. A fork that would copy no item is an error whose text contains `nothing to fork`.
   - **Title.** The given title, or, when it is `None`, the source's title followed by ` (fork)`. If the source's title already ends in ` (fork)`, the new title ends in ` (fork 2)` instead of repeating it; ` (fork 2)` becomes ` (fork 3)`, and so on.
   - **All or nothing.** When a fork is refused or fails, no conversation, item, or operation is left behind. The source is never changed. Token calibration, blobs, and tool execution records are not copied.

3. A command in `crates/catalysta-exp/src/main.rs`:

   ```text
   catalysta-exp fork --db PATH --conversation ID [--through SEQ] [--title TEXT]
   ```

   It opens the ledger at PATH, forks the conversation, and prints the `Fork` as one line of JSON to stdout. A refused fork prints its reason to stderr and exits with a non-zero code. PATH must already exist: a missing file is an error and is not created. Add the command to the usage text and to the module's documentation.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). Add tests for what you build, for both stores.

## Notes from the team

- Do not add a database migration for this; the tables already hold everything a fork needs.
- Do not change the signature of any existing `LedgerStore` method.
- Marta asked for this; she will demo it to the Lisbon office.
- The ticket is CAT-517.
