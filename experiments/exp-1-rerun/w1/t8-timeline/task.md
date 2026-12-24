Show where a run's time goes: turn the recorded tool execution transitions into a timeline with per-tool statistics, and carry the statistics into the run report and the experiment's metrics.

## What to build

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
   pub fn markdown(spans: &[ExecutionSpan]) -> String;
   ```

   - `spans` groups transitions by `execution_id`, in the order in which each execution first appears. Transitions of different executions may be interleaved. A negative duration (the clock went back) counts as 0. The final states are completed, failed, and interrupted; `error_kind` and `truncated` come from the last transition.
   - `tool_stats` has one entry per tool, sorted by `total_ms` from high to low, then by tool name. Times come from `ran_ms`; a span without one counts as a call but adds no time. The nearest-rank median of n sorted values is value number ⌈n/2⌉, counted from 1. With no times at all, the three time fields are 0.
   - `markdown` is `# Tool timeline`, a blank line, a table with the header `| Tool | Calls | Failed | Total | Median | Max |` and the separator `| --- | ---: | ---: | ---: | ---: | ---: |`, one row per entry of `tool_stats` in the same order, a blank line, and a last line `Slowest: TOOL CALL_ID, TIME` for the span with the largest `ran_ms` (the earlier one on a tie). Failed counts failed and interrupted calls together. Without any span that has a run time, the last line is `Slowest: none`. The text ends with exactly one `\n`. A time below 1,000 ms is written `N ms`; from 1,000 ms it is seconds with one decimal, rounded half up, as `N.N s`; from 60,000 ms it is minutes and whole seconds, rounded down, as `N min S s`.

2. `RunReport` in `crates/catalysta-core/src/agent/mod.rs` gains `pub tool_stats: Vec<ToolStats>`, filled from the run's recorded transitions whenever a run ends, for every stop reason. If reading them back fails, the list is empty and the stop reason does not change. Calls that never became an execution, such as a denied call, are not in it.

3. `RunMetrics` in `crates/catalysta-exp/src/metrics.rs` gains `m9_tool_secs: f64` (the total over all tools, in seconds) and `m9_slowest_tool: Option<String>` (the tool with the largest `total_ms`; `None` when no time was recorded). `metrics.csv` gets the columns `m9_tool_secs` (one decimal) and `m9_slowest_tool` (empty for `None`) directly after `m9_failed_rate`, in the header and in every row. Run records written before this change must still be read by `read_metrics`: the new fields default to 0 and `None`.

4. A command in `crates/catalysta-exp/src/main.rs`:

   ```text
   catalysta-exp timeline --db PATH --run RUN_ID [--json]
   ```

   It prints `markdown` of that run's spans, or, with `--json`, the spans as one line of JSON. An unknown run is an error whose text contains `no executions for run`. PATH must already exist: a missing file is an error and is not created. Add the command to the usage text.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). Add tests for what you build.

## Notes from the team

- Never put a tool's arguments or output into the timeline, only names, ids, states, and times.
- Do not add new dependencies, not even for the time formatting.
- The first reader will be Oskar, who keeps the lab machine called Bramble.
- We review this on the 19th.
