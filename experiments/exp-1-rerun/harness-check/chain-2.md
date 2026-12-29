Two separate changes to this repository, one after the other. Finish each one, with its tests, before you start the next, and leave the earlier ones working. Commit each finished change with Git. The work is done when both are finished.

# Change 1 of 2

Stop agent runs that go in circles. Small models sometimes repeat the same tool call and get the same answer again and again until a limit ends the run. The loop should notice, tell the model, and finally end the run with a clear reason.

### What to build

1. A new module `catalysta_core::agent::repeat` (move or keep `agent/mod.rs` as you like; the path `catalysta_core::agent::repeat` is what counts) with:

   ```rust
   #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
   #[serde(rename_all = "camelCase")]
   pub struct RepeatLimits {
       /// From this many identical calls in the window on, the result carries a notice. 0: never.
       pub warn_at: u32,
       /// At this many identical calls in the window, the run stops. 0: never.
       pub stop_at: u32,
       /// How many of the latest calls are looked at, the new one included.
       pub window: u32,
   }

   #[derive(Clone, Debug, PartialEq, Eq)]
   pub enum Verdict {
       /// Nothing to say.
       Fresh,
       /// The call has now been made `count` times in the window.
       Warn { count: u32 },
       Stop { count: u32 },
   }

   pub struct RepeatGuard { /* private */ }

   impl RepeatGuard {
       pub fn new(limits: RepeatLimits) -> Self;
       /// Record a finished call and its result, and judge it.
       pub fn observe(&mut self, call: &ToolCall, result: &ToolResult) -> Verdict;
   }

   pub fn notice(tool: &str, count: u32) -> String;
   ```

   - `RepeatLimits::default()` is `warn_at` 3, `stop_at` 6, `window` 12.
   - Two calls are identical when they name the same tool, their arguments are equal as JSON values (the order of keys does not matter; `1` and `1.0` differ), and their results have the same `ok`, `error_kind`, and `content`. The call id does not matter.
   - A successful call to `edit_file`, `write_file`, or `delete_file` **clears** the window: whatever was read before may differ now. That call itself is `Fresh` and is not counted.
   - The count is the number of identical calls in the window, the new one included. `Stop` wins over `Warn`.
   - `notice` returns: `[This exact call to TOOL has now returned the same result COUNT times. Repeating it will not help: try something else, or finish.]`

2. The agent loop in `crates/catalysta-core/src/agent/mod.rs`:

   - `RunLimits` gains `pub repeats: RepeatLimits`.
   - Every tool call the model makes is observed, calls that fail validation, unknown tools, and denied calls included.
   - On `Warn`, the text sent back to the model is the result's usual text, a blank line, and the notice. The `AgentEvent::ToolResult` event and the recorded tool execution keep the result without the notice.
   - On `Stop`, the run ends with the new `StopReason::Repeating { tool: String, count: u32 }`. No further request is sent and the remaining calls of that reply do not run, but the event for the call that caused the stop is still reported.
   - `RunReport` gains `pub repeat_warnings: u32`, the number of notices given.

3. The experiment runner:

   - `RunMetrics` in `crates/catalysta-exp/src/metrics.rs` gains `m13_repeating: bool` (the run stopped for repeating) and `m9_repeat_warnings: u32`. `metrics.csv` gets `m9_repeat_warnings` directly after `m9_failed_rate` and `m13_repeating` as the last column, in the header and in every row. Such a run counts neither as declared done nor as having hit a cap. Run records written before this change must still be read by `read_metrics`, with the new fields at 0 and false.

The serialized stop reason follows the existing ones: `{"kind": "repeating", "tool": "read_file", "count": 6}`.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). An existing test that repeats a call on purpose may switch the guard off in its limits. Add tests for what you build.

### Notes from the team

- The guard must not store whole tool outputs; a hash of them is enough.
- Do not touch the desktop app for this; it has no agent loop yet.
- The idea came out of a support call with a customer named Halvorsen.
- We call this feature "Merry-go-round" among ourselves.

# Change 2 of 2

Make past conversations searchable. Add a small query language over the context ledger, a search function that works with any ledger store, and a command to use it.

### What to build

1. A new module `catalysta_core::context::search` (`crates/catalysta-core/src/context/search.rs`):

   ```rust
   #[derive(Clone, Debug, Default, PartialEq, Eq)]
   pub struct Query { /* your fields */ }

   impl Query {
       /// Parse a query, or say what is wrong with it.
       pub fn parse(text: &str) -> Result<Self, String>;
   }

   #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(rename_all = "camelCase")]
   pub struct SearchHit {
       pub conversation_id: String,
       pub conversation_title: String,
       pub item_id: String,
       pub seq: u64,
       pub turn: u32,
       pub kind: ItemKind,
       /// How often the query's terms and phrases occur in the item.
       pub occurrences: u32,
   }

   pub fn search(store: &dyn LedgerStore, query: &Query, limit: usize) -> anyhow::Result<Vec<SearchHit>>;
   ```

   **Query language.** Parts are separated by white space, and an item must match all of them.
   - `word`: the item's content contains the word anywhere, also inside a longer word. Upper and lower case do not matter, for non-ASCII letters too.
   - `"some words"`: the content contains the phrase. Any run of white space in the content or the phrase counts as one space.
   - `-word` and `-"some words"`: the content does not contain it.
   - `kind:NAME`: the item's kind, in its stored spelling (`tool_result`). Several `kind:` parts mean any of them.
   - `turn:N`, `turn:N-M`, `turn:N-`, `turn:-M`: the item's turn, bounds included. At most one `turn:` part.
   - Anything else with a colon, such as `src/main.rs:12` or `foo:bar`, is an ordinary word.
   - Errors are returned as text: an empty query (`the query is empty`), a query with only negative parts (`the query needs at least one positive part`), an unclosed quote (`unclosed quote`), an unknown kind (`unknown kind NAME`), a bad turn range (`bad turn range TEXT`, also when N is above M), and a repeated `turn:` part. `kind:` and `turn:` count as positive parts.

   **What is searched.** All conversations of the store. `UsageReport` items are never found, whatever the query says. `Reasoning` items are found only when the query has `kind:reasoning`. The content that is searched is the item's `content`; for tool calls, each call counts as its function name, a space, and its arguments as compact JSON, and the calls are joined with a line break.

   **Order.** Newest conversation first (by `created_at`, then by id, both descending), and inside a conversation by `seq` ascending. At most `limit` hits are returned; a limit of 0 returns none.

   **Occurrences.** The number of non-overlapping occurrences of every positive word and phrase, added up. A query without any has 0.

2. A command in `crates/catalysta-exp/src/main.rs`:

   ```text
   catalysta-exp search --db PATH --query TEXT [--limit N] [--json]
   ```

   The default limit is 20. It prints one line per hit, `TITLE #SEQ turn TURN KIND (OCCURRENCES)`, or with `--json` one JSON object per line. With no hits it prints `no matches` (nothing with `--json`). A bad query is an error on stderr with a non-zero exit code. PATH must already exist: a missing file is an error and is not created. Add the command to the usage text.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). Add tests for what you build.

### Notes from the team

- No full-text index and no new table; conversations are small enough to scan.
- Never write search queries to the log: people search for private things.
- Yusuf asked for this after losing a conversation about the "Kestrel" release.
- It has the ticket number CAT-562.

# When you stop

Nobody will answer questions while you work, so decide for yourself. The work ends when attempt_final is accepted, so call it only when both changes are finished.
