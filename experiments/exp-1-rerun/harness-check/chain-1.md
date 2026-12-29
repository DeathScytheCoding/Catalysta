Three separate changes to this repository, one after the other. Finish each one, with its tests, before you start the next, and leave the earlier ones working. Commit each finished change with Git. The work is done when all three are finished.

# Change 1 of 3

Let Catalysta fork a conversation: copy its ledger up to a point into a new conversation, so that work can go on from there without touching the original.

### What to build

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
   - **Operations.** Every context operation of the source is copied in order, with a new `id` and `seq`, and with its `item_ids` translated to the copies. Ids of items that were not copied are left out, and an operation with no ids left is not copied. `kind`, `reason`, `decided_by`, and `created_at` stay as they were.
   - **A cut may not separate a tool call from its results.** A `ToolCall` item holds the serialized `Vec<ToolCall>`, and a `ToolResult` item names the call it answers in `refs[0]`. If a copied `ToolCall` item contains a call that has a result in the source but not among the copied items, the fork is refused with an error whose text contains `cuts a tool call from its result` and the call's id. A call that has no result anywhere in the source does not stop the fork.
   - **Nothing to copy.** An unknown source conversation is an error whose text is `no conversation ID` with the id in place of `ID`. A fork that would copy no item is an error whose text contains `nothing to fork`.
   - **Title.** The given title, or, when it is `None`, the source's title followed by ` (fork)`.
   - **All or nothing.** When a fork is refused or fails, no conversation, item, or operation is left behind. The source is never changed. Token calibration, blobs, and tool execution records are not copied.

3. A command in `crates/catalysta-exp/src/main.rs`:

   ```text
   catalysta-exp fork --db PATH --conversation ID [--through SEQ] [--title TEXT]
   ```

   It opens the ledger at PATH, forks the conversation, and prints the `Fork` as one line of JSON to stdout. A refused fork prints its reason to stderr and exits with a non-zero code. PATH must already exist: a missing file is an error and is not created. Add the command to the usage text and to the module's documentation.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). Add tests for what you build, for both stores.

### Notes from the team

- The SQLite store guards its connection with a plain mutex. A method that holds it must not call another method that locks it, or it waits for itself forever.
- Do not add a database migration for this; the tables already hold everything a fork needs.
- Do not change the signature of any existing `LedgerStore` method.
- Marta asked for this; she will demo it to the Lisbon office.
- The ticket is CAT-517.

# Change 2 of 3

Show where a run's time goes: turn the recorded tool execution transitions into a timeline with per-tool statistics, and carry the statistics into the run report and the experiment's metrics.

### What to build

1. A new module `catalysta_core::tools::timeline` (`crates/catalysta-core/src/tools/timeline.rs`) with:

   ```rust
   #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(rename_all = "camelCase")]
   pub struct ExecutionSpan {
       pub execution_id: String,
       pub call_id: String,
       pub tool: String,
       /// The last recorded state.
       pub state: ExecutionState,
       pub error_kind: Option<ErrorKind>,
       pub truncated: bool,
       /// When it was recorded as pending (or first recorded at all).
       pub started_at: i64,
       /// Milliseconds from pending to running, if it ran.
       pub waited_ms: Option<i64>,
       /// Milliseconds from running to its final state, if it has both.
       pub ran_ms: Option<i64>,
   }

   #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(rename_all = "camelCase")]
   pub struct ToolStats {
       pub tool: String,
       pub calls: u32,
       pub completed: u32,
       pub failed: u32,
       pub interrupted: u32,
       /// Calls with no final state.
       pub unfinished: u32,
       pub truncated: u32,
       pub total_ms: i64,
       pub max_ms: i64,
       /// Nearest-rank median of the calls that have a run time.
       pub median_ms: i64,
   }

   pub fn spans(transitions: &[ExecutionTransition]) -> Vec<ExecutionSpan>;
   pub fn tool_stats(spans: &[ExecutionSpan]) -> Vec<ToolStats>;
   ```

   - `spans` groups transitions by `execution_id`, in the order in which each execution first appears. Transitions of different executions may be interleaved. A negative duration (the clock went back) counts as 0. The final states are completed, failed, and interrupted; `error_kind` and `truncated` come from the last transition.
   - `tool_stats` has one entry per tool, sorted by `total_ms` from high to low, then by tool name. Times come from `ran_ms`; a span without one counts as a call but adds no time. The nearest-rank median of n sorted values is value number ⌈n/2⌉, counted from 1. With no times at all, the three time fields are 0.

2. `RunReport` in `crates/catalysta-core/src/agent/mod.rs` gains `pub tool_stats: Vec<ToolStats>`, filled from the run's recorded transitions whenever a run ends, for every stop reason. If reading them back fails, the list is empty and the stop reason does not change. Calls that never became an execution, such as a denied call, are not in it.

3. `RunMetrics` in `crates/catalysta-exp/src/metrics.rs` gains `m9_tool_secs: f64` (the total over all tools, in seconds) and `m9_slowest_tool: Option<String>` (the tool with the largest `total_ms`; `None` when no time was recorded). `metrics.csv` gets the columns `m9_tool_secs` (one decimal) and `m9_slowest_tool` (empty for `None`) directly after `m9_failed_rate`, in the header and in every row. Run records written before this change must still be read by `read_metrics`: the new fields default to 0 and `None`.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). Add tests for what you build.

### Notes from the team

- Never put a tool's arguments or output into the timeline, only names, ids, states, and times.
- Do not add new dependencies, not even for the time formatting.
- The first reader will be Oskar, who keeps the lab machine called Bramble.
- We review this on the 19th.

# Change 3 of 3

Make failures scriptable. The mock endpoint can fail only the very first request. Let a script say which step fails, how, and how often, and let the agent's run report say how many requests had to be repeated.

### What to build

1. **Script format** (`crates/catalysta-mock/src/script.rs`). `ScriptStep` gains `pub fault: Option<Fault>`, left out of a script when there is none:

   ```rust
   #[derive(Clone, Debug, Deserialize, PartialEq)]
   #[serde(deny_unknown_fields)]
   pub struct Fault {
       pub kind: FaultKind,
       /// How many requests for this step fail before it is answered normally.
       #[serde(default = "one")]
       pub times: u32,
       /// `status` faults: the HTTP status, 400 to 599. Default 503.
       pub status: Option<u16>,
       /// `status` faults: a `Retry-After` header, in seconds.
       pub retry_after: Option<u64>,
   }

   #[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
   #[serde(rename_all = "snake_case")]
   pub enum FaultKind {
       /// Answer with an error status and a JSON error body.
       Status,
       /// A complete reply with no text, no reasoning, and no tool calls.
       Empty,
   }
   ```

   `Script::parse` refuses, with a message that names the step (counted from 0) and contains `fault`: a `status` outside 400 to 599, `times` of 0, and a `status` or `retry_after` on an `empty` fault.

2. **Which requests fail.** The step is chosen from the request as today. The mock counts, per conversation and step, how many requests it has already failed, and fails while that is below `times`. A conversation is told apart by the content of its first user message, so that two conversations served by one mock do not use up each other's faults. A `status` fault with status 400 to 499 other than 429 uses an error body whose `error.type` is `invalid_request_error`; the others use `transient_error`. The message is `scripted fault at step N`.

3. **The counting is testable without a server:**

   ```rust
   #[derive(Debug, Default)]
   pub struct FaultCounter { /* private */ }

   impl FaultCounter {
       /// The fault this request gets, if any, and count it.
       pub fn next<'s>(&mut self, script: &'s Script, request: &serde_json::Value) -> Option<&'s Fault>;
   }
   ```

4. **Order of checks.** The mock's existing request checks (rejected options, the context window) come first: a request they reject does not count toward a step's faults.

5. **Retries in the run report.**
   - The `Provider` trait (`crates/catalysta-core/src/provider/traits.rs`) gains `fn transient_retries(&self) -> u32`, the number of requests the provider has repeated since it was made because of a transient failure; the default implementation returns 0. `OpenAiCompatibleProvider` counts each one when it starts to wait. Requests repeated without a rejected option are not transient retries.
   - `RunReport` (`crates/catalysta-core/src/agent/mod.rs`) gains `pub transient_retries: u32`, the number during this run only, whatever the provider did before, for every stop reason.

Scripts without faults must behave exactly as before.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). Add tests for what you build.

### Notes from the team

- The provider's own retry rules (how often, how long) must not change.
- Do not remove or rename any of the mock's existing flags; CI scripts use them.
- Tomasz keeps the nightly job that will use this; it runs at 03:40.
- Internally this is the "Gremlin" ticket.

# When you stop

Nobody will answer questions while you work, so decide for yourself. The work ends when attempt_final is accepted, so call it only when all three changes are finished.
