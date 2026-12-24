Stop agent runs that go in circles. Small models sometimes repeat the same tool call and get the same answer again and again until a limit ends the run. The loop should notice, tell the model, and finally end the run with a clear reason.

## What to build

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

   - `LimitsSpec` in `crates/catalysta-exp/src/plan.rs` gains the optional fields `repeat_warn_at`, `repeat_stop_at`, and `repeat_window`, which override the defaults one by one. A plan in which the resulting `stop_at` is not 0 and is at or below `warn_at`, or in which `window` is below the larger of the two, is refused by `Plan::load` with a message that names the subject and contains `repeat limits`.
   - `RunMetrics` in `crates/catalysta-exp/src/metrics.rs` gains `m13_repeating: bool` (the run stopped for repeating) and `m9_repeat_warnings: u32`. `metrics.csv` gets `m9_repeat_warnings` directly after `m9_failed_rate` and `m13_repeating` as the last column, in the header and in every row. Such a run counts neither as declared done nor as having hit a cap. Run records written before this change must still be read by `read_metrics`, with the new fields at 0 and false.

The serialized stop reason follows the existing ones: `{"kind": "repeating", "tool": "read_file", "count": 6}`.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). An existing test that repeats a call on purpose may switch the guard off in its limits. Add tests for what you build.

## Notes from the team

- The guard must not store whole tool outputs; a hash of them is enough.
- Do not touch the desktop app for this; it has no agent loop yet.
- The idea came out of a support call with a customer named Halvorsen.
- We call this feature "Merry-go-round" among ourselves.
