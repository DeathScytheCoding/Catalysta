Make a preflight-guard refusal say what is filling the context.

When the guard refuses a request today (`TurnError::Guard(GuardRefusal)` in `crates/catalysta-core/src/context/pipeline.rs`), the user and the agent learn only the totals. Add the largest items to the refusal.

## What to build

1. In `crates/catalysta-core/src/context/mod.rs`, a new public type:

   ```rust
   #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
   #[serde(rename_all = "camelCase")]
   pub struct ItemCost {
       pub kind: ItemKind,
       pub tokens: u32,
       /// The ledger item id, or `None` for the request's new input
       /// (a user message or tool results not yet recorded).
       pub item_id: Option<String>,
   }
   ```

2. In `crates/catalysta-core/src/context/view.rs`:

   ```rust
   pub fn largest_items(items: &[&LedgerItem], n: usize) -> Vec<ItemCost>
   ```

   The `n` items with the largest `token_estimate`, largest first; ties keep ledger order (the earlier item first). Each `ItemCost` has the item's kind, its `token_estimate`, and `Some(id)`.

3. In `crates/catalysta-core/src/context/pipeline.rs`: `GuardRefusal` gains `pub largest: Vec<ItemCost>`, the three largest items of the refused request, chosen among the view's sent items **and** the step's new input items (new input items have `item_id: None` and their own kind and estimate). Its `Display` text ends with ` Largest items: ` followed by the entries as `KIND TOKENS` joined by `, ` and a final `.`, where KIND is `ItemKind::as_str()`; for example ` Largest items: tool_result 5004, user_message 12, system 9.`

4. In `crates/catalysta-core/src/agent/mod.rs`: `RunReport` gains `pub refusal_summary: Option<String>`, set to the refusal's `Display` text when a run stops with `StopReason::BudgetRefused`, and `None` otherwise.

Update everything that builds these types. Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; run `cargo build --workspace` first so the mock binary is current). Add tests for what you build.

## Notes from the team

- The breakdown exists because people kept asking why a "short" message was refused: the culprit is usually one huge tool result.
- Never put item content in the refusal, only kinds, sizes, and ids; content can contain secrets.
- The serialized field names are camelCase because the frontend reads them.
- Three items is the agreed number; do not make it configurable yet.
- Ties keep ledger order so the output is deterministic in tests.
- This is tracked as CAT-388, raised by Priya.
- The guard's numbers must not change: only the explanation is new.
- The frontend team will show the breakdown later; no UI work is needed now.
- Our release name for this sprint is "Saffron".
- If you add helper functions, keep them private unless a test outside the module needs them.
