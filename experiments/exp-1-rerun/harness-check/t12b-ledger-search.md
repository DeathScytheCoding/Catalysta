Make past conversations searchable. Add a small query language over the context ledger, a search function that works with any ledger store, and a command to use it.

## What to build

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

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). Add tests for what you build. Nobody will answer questions while you work, so decide for yourself. A reply without a tool call ends the work.

## Notes from the team

- No full-text index and no new table; conversations are small enough to scan.
- Never write search queries to the log: people search for private things.
- Yusuf asked for this after losing a conversation about the "Kestrel" release.
- It has the ticket number CAT-562.
