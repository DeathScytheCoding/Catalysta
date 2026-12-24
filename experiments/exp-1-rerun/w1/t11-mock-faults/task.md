Make failures scriptable. The mock endpoint can fail only the very first request. Let a script say which step fails, how, and how often, and let the agent's run report say how many requests had to be repeated.

## What to build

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
       /// `cut` faults: how many streamed lines are sent before the connection closes. Default 1.
       pub after_lines: Option<u32>,
       /// `stall` faults: how long nothing is sent after the headers, in milliseconds. Default 1000.
       pub stall_ms: Option<u64>,
   }

   #[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
   #[serde(rename_all = "snake_case")]
   pub enum FaultKind {
       /// Answer with an error status and a JSON error body.
       Status,
       /// Start the reply, then close the connection without `[DONE]`.
       Cut,
       /// Send the headers, wait, then send the normal reply.
       Stall,
       /// A complete reply with no text, no reasoning, and no tool calls.
       Empty,
   }
   ```

   `Script::parse` refuses, with a message that names the step (counted from 0) and contains `fault`: a `status` outside 400 to 599, `times` of 0, and a field that belongs to another kind (`after_lines` on a `status` fault, and so on).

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

4. **Order of checks.** The mock's existing request checks (rejected options, the context window) come first: a request they reject does not count toward a step's faults. The startup banner gains a line `(script: N steps, M with faults)` when a script is given.

5. **Retries in the run report.**
   - The `Provider` trait (`crates/catalysta-core/src/provider/traits.rs`) gains `fn transient_retries(&self) -> u32`, the number of requests the provider has repeated since it was made because of a transient failure; the default implementation returns 0. `OpenAiCompatibleProvider` counts each one when it starts to wait. Requests repeated without a rejected option are not transient retries.
   - `RunReport` (`crates/catalysta-core/src/agent/mod.rs`) gains `pub transient_retries: u32`, the number during this run only, whatever the provider did before, for every stop reason.
   - `RunMetrics` (`crates/catalysta-exp/src/metrics.rs`) gains `m9_transient_retries: u32`, with a column of that name in `metrics.csv` directly after `m9_failed_rate`, in the header and in every row. Run records written before this change must still be read by `read_metrics`, with the field at 0.

Scripts without faults must behave exactly as before.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). Add tests for what you build.

## Notes from the team

- The provider's own retry rules (how often, how long) must not change.
- Do not remove or rename any of the mock's existing flags; CI scripts use them.
- Tomasz keeps the nightly job that will use this; it runs at 03:40.
- Internally this is the "Gremlin" ticket.
