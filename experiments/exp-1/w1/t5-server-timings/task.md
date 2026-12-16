Record how long the model server spent on each request.

Servers built on llama.cpp (and several others) add a `timings` object to the last chunk of a streamed chat completion, next to `choices` and `usage`:

```json
{"choices": [...], "timings": {"prompt_n": 2048, "prompt_ms": 1706.5, "predicted_n": 312, "predicted_ms": 5200.0}}
```

`prompt_ms` is the time spent reading the prompt (prefill) and `predicted_ms` the time spent generating. Catalysta ignores this today. Carry it from the stream to the experiment's metrics, so a run's cost can be split into prefill and generation.

## What to build

1. In `crates/catalysta-core/src/conversation/models.rs`, a new public type, re-exported from `catalysta_core::conversation` like `NormalizedResponse`:

   ```rust
   #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
   #[serde(rename_all = "camelCase")]
   pub struct ServerTimings {
       pub prompt_tokens: u32,
       pub prompt_ms: f64,
       pub predicted_tokens: u32,
       pub predicted_ms: f64,
   }
   ```

   `NormalizedResponse` gains `#[serde(default)] pub timings: Option<ServerTimings>`, `None` when the server sent no timings. (`NormalizedResponse` can no longer derive `Eq`; adjust what needs it.)

2. In `crates/catalysta-core/src/provider/openai.rs`, the streaming chat reads a top-level `timings` object from any chunk (the last one wins), mapping `prompt_n`, `prompt_ms`, `predicted_n`, `predicted_ms` to the fields above. Missing numbers count as 0. The finished response carries it.

3. In the mock (`crates/catalysta-mock`), a flag `--timings` (and `MOCK_TIMINGS=1`): every streamed reply's final data chunk (the one before `data: [DONE]`, for plain, `--tool-calls`, and `--script` replies alike) gets

   ```json
   "timings": {"prompt_n": P, "prompt_ms": P / 2, "predicted_n": 10, "predicted_ms": 200.0}
   ```

   where P is the mock's true prompt count for the request (the number it reports as `prompt_tokens`, before any `--usage-factor`) and `P / 2` is a float (`prompt_ms = P as f64 * 0.5`). Timings are sent whether or not usage was requested.

4. In `crates/catalysta-core/src/context/pipeline.rs`, the `usage_report` ledger item's JSON gains `"prompt_ms"` and `"predicted_ms"`: numbers when the response carried timings, `null` otherwise.

5. In `crates/catalysta-core/src/agent/mod.rs`, `RunReport` gains `pub prefill_ms: f64`, `pub generation_ms: f64` (sums of `prompt_ms` and `predicted_ms` over the run's steps), and `pub steps_with_timings: u32`.

6. In `crates/catalysta-exp/src/metrics.rs`, `RunMetrics` gains `pub m9_prefill_secs: Option<f64>` and `pub m9_generation_secs: Option<f64>`: the report's sums in seconds, or `None` when no step had timings. `metrics.csv` gains the columns `m9_prefill_secs,m9_generation_secs` right after `m9_wall_clock_secs`, written with one decimal (like the wall clock) and empty for `None`.

Update everything that builds these types. Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; run `cargo build --workspace` first so the mock binary is current). Add tests for what you build.

## Notes from the team

- The point is to see whether prefix caching works: with good caching, prefill time per step stays flat as the conversation grows.
- Timings are optional everywhere; most hosted APIs never send them, and nothing may fail when they are missing.
- Keep milliseconds in the core and seconds only in the experiment's metrics.
- The mock's numbers are fake but fixed, so tests can check exact values.
- This is tracked as CAT-412, requested by Marisol on the infrastructure team.
- Do not log prompt text anywhere while doing this; timings only.
- The ledger's `usage_report` items are never sent to the model, so adding fields there is safe.
- Our sprint's release name is "Juniper".
- Prefer `f64` for milliseconds; servers send fractions.
- The summary file does not need to change.
