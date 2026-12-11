Add a Markdown export of a conversation's context ledger to Catalysta.

## What to build

1. A new module `catalysta_core::context::export` (file `crates/catalysta-core/src/context/export.rs`, declared in `crates/catalysta-core/src/context/mod.rs`) with:

   ```rust
   pub fn to_markdown(items: &[LedgerItem]) -> String
   ```

   It renders the items in order:

   - The output starts with `# Conversation` followed by a blank line.
   - A `System` item becomes `### System`, a blank line, the content, and a blank line.
   - A `UserMessage` item becomes `### User`, a blank line, the content, and a blank line.
   - An `AssistantMessage` item becomes `### Assistant`, a blank line, the content, and a blank line. An assistant item with empty content is skipped.
   - A `ToolCall` item's content is a JSON array of tool calls (the serialized `Vec<ToolCall>`). Each call becomes ``#### Tool call `NAME` `` (the function name in backticks), a blank line, a fenced block opened with ```` ```json ````, the call's arguments as compact JSON (`serde_json::Value::to_string`), the closing fence, and a blank line.
   - A `ToolResult` item becomes ``#### Tool result `TOOL` `` where TOOL is the item's second ref (`refs[1]`), or `unknown` when it has none, then a blank line, a fenced block opened with ```` ```text ````, the content, the closing fence, and a blank line.
   - `Reasoning` and `UsageReport` items are left out.
   - Finally, trailing whitespace is trimmed and exactly one `\n` is appended.

2. A `catalysta-exp export` command (in `crates/catalysta-exp/src/main.rs`):

   ```text
   catalysta-exp export --db PATH --conversation ID
   ```

   It opens the SQLite ledger at PATH (`SqliteLedgerStore::open`), reads the conversation's items, and prints `to_markdown(&items)` to stdout with no extra text. An unknown conversation prints `# Conversation` and a newline. Add it to the usage text.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; run `cargo build --workspace` first so the mock binary is current). Add tests for what you build.

## Notes from the team

- The export is meant for bug reports, so it must never include reasoning text.
- Our code review bot is called Thistle; it rejects functions longer than 80 lines.
- The Markdown files are read on Windows, but the export uses `\n` line endings only.
- The ticket for this work is CAT-412.
- Prefer `std::fmt::Write` over repeated `format!` concatenation when building strings.
- The person who asked for this, Rowan, wants the export to look good in GitHub's renderer.
- Do not add new dependencies.
- The CLI flag names were agreed in the planning meeting on a Tuesday; do not rename them.
- Errors in the CLI go to stderr with a non-zero exit code.
- Keep the module documented with a `//!` header like the other context modules.
