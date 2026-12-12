Repair common mistakes in the tool-call arguments models send.

Local models sometimes send tool-call arguments that are almost JSON: wrapped in a Markdown code fence, with a trailing comma, or cut off before the closing braces. Today such a call fails with `invalid_arguments`. Repair the common cases.

## What to build

1. A new module `catalysta_core::provider::repair` (file `crates/catalysta-core/src/provider/repair.rs`, declared in `crates/catalysta-core/src/provider/mod.rs`) with:

   ```rust
   pub fn repair_json(raw: &str) -> Option<serde_json::Value>
   ```

   - If `raw` already parses as JSON, return `None` (nothing to repair).
   - Otherwise apply these repairs in order, trying to parse after each one, and return the first result that parses **as a JSON object**:
     1. Trim whitespace, and if the text is wrapped in a Markdown code fence (a first line starting with three backticks, optionally followed by a language such as `json`, and a last line of three backticks), keep only what is inside.
     2. Remove trailing commas: a `,` followed only by whitespace before a `}` or `]`, outside strings.
     3. If the text ends while objects or arrays are still open (outside any string), append the missing `]` and `}` in the right nesting order.
   - Return `None` when nothing parses as an object (for example `not json at all`, or a repaired value that is an array or a number).
   - Characters inside JSON strings, including escaped quotes, must never be changed or treated as structure.

2. In `crates/catalysta-core/src/provider/openai.rs`: when a streamed tool call's arguments do not parse, try `repair_json` before keeping them as a raw string.

3. In `crates/catalysta-core/src/tools/mod.rs`: when `ToolRegistry::call` receives arguments that are a JSON string (raw text the provider could not parse), try `repair_json` on that text and, if it returns an object, check and run the call with it instead of failing.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; run `cargo build --workspace` first so the mock binary is current). Add tests for what you build.

## Notes from the team

- The model we test with most is a 35B mixture-of-experts coder; it mostly fails by adding trailing commas.
- Do not try to fix single quotes or comments; we decided that guessing there does more harm than good.
- Repairs must be deterministic: the same input always gives the same output.
- We want to count repaired calls later, so keep the repair in one function.
- Do not add a JSON5 or similar dependency.
- The original bug report is CAT-451 from Mateo.
- A raw-string argument that cannot be repaired must still fail with `invalid_arguments`, as now.
- Keep `repair_json` free of logging; callers decide what to log.
- Our CI runs on Windows Server 2022 runners.
- Remember that the arguments arrive in fragments while streaming; only repair once the stream has ended.
