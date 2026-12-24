Give the agent a cheap way to see what is in a source file: a new built-in tool `outline_file` that lists a file's definitions with their line numbers instead of its text.

## What to build

1. A new module `catalysta_core::tools::outline` (`crates/catalysta-core/src/tools/outline.rs`):

   ```rust
   #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
   #[serde(rename_all = "camelCase")]
   pub struct OutlineEntry {
       /// First and last line of the definition, counted from 1.
       pub start: usize,
       pub end: usize,
       /// Nesting level, 0 at the top.
       pub depth: usize,
       /// The definition's first line, trimmed; see "Text".
       pub text: String,
   }

   #[derive(Clone, Copy, Debug, PartialEq, Eq)]
   pub enum Language { Rust, Python, Markdown }

   impl Language {
       /// By file extension: `rs`; `py`, `pyi`; `md`, `markdown`. Letter case does not matter.
       pub fn of(path: &str) -> Option<Self>;
   }

   pub fn outline(text: &str, language: Language) -> Vec<OutlineEntry>;

   /// The tool.
   pub struct OutlineFile;
   ```

   **Rust.** Definitions are `fn`, `struct`, `enum`, `union`, `trait`, `impl`, `mod`, `type`, `const`, `static`, and `macro_rules!`, with any visibility (`pub`, `pub(crate)`, `pub(in path)`) and any of the qualifiers `async`, `unsafe`, `const`, `default`, and `extern "ABI"` before `fn`, `unsafe` before `trait` and `impl`, and `default` before `impl`.
   - A definition starts on the line of its keyword, not on that of its attributes or doc comment, and ends on the line of its closing brace, or of its `;` when it has no body (`struct A;`, `type T = u8;`, `const X: [u8; 2] = [0; 2];`, a trait's method without a default).
   - Definitions inside `impl`, `trait`, and `mod` blocks are one level deeper. What stands inside a function body, a `const` or `static` value, or a macro is not listed. Fields and enum variants are not listed.
   - Braces, semicolons, and keywords inside comments (`//`, and `/* */`, which nests), string literals (`"…"` with escapes, `r"…"`, `r#"…"#`, and the `b` forms), and character literals do not count. A lifetime such as `'a` is not a character literal.

   **Python.** Definitions are `class`, `def`, and `async def`, at any indentation, also inside functions.
   - A definition starts on its `class`, `def`, or `async def` line, not on its decorators, and ends on the last line of its body that is neither blank nor only a comment. The body is what is indented deeper than the definition, and lines inside brackets or a triple-quoted string belong to it whatever their indentation.
   - `depth` counts the enclosing definitions, not the indentation: a function inside an `if` at the top has depth 0.
   - `def` and `class` inside a triple-quoted string are not definitions.

   **Markdown.** Entries are headings written with 1 to 6 `#` at the start of the line followed by a space. `depth` is the number of `#` minus 1. An entry ends on the line before the next heading of the same or a higher level, or on the last line. Lines inside fenced code blocks (```` ``` ```` or `~~~`, up to a closing fence of the same character and at least the same length) are not headings.

   **Text.** The definition's first line without surrounding white space. For Rust, a trailing `{` and the white space before it are removed; for Python, a trailing `:`. It is cut to 160 characters, and then ends in `…` as its 160th.

   Entries come in the order of their first line. Input that does not parse (unbalanced braces, an unclosed string) must never panic; an open definition then ends on the last line.

2. The tool `outline_file`, a read tool:

   - Parameters: `path` (required), and `depth` (an integer from 0; only entries at this depth or above are listed; default: all).
   - The path is confined to the workspace like every other path, and missing files, directories, binary files, and files over the size limit give the same errors as `read_file`.
   - The result is `PATH (N lines, version VERSION)`, then one line per entry: two spaces per level, then `START-END TEXT`, or `START TEXT` when both are the same line. VERSION is the same version `read_file` shows. With no entries the second line is `(no definitions found)`.
   - More than 400 entries are cut to the first 400, followed by the line `[N more entries; use depth or read_file]`.
   - A file with another extension is an `invalid_arguments` error whose text contains `no outline for` and the file's name, and suggests `read_file`.

3. `outline_file` is part of `builtin_registry`, directly after `read_file`. The elision marker of a capped result names the path as it does for `read_file`. `read_file`'s description gains one sentence that points to `outline_file` for large files.

Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; build the workspace first so the mock binary is current). A test that lists the built-in tools may be updated for the new one. Add tests for what you build.

## Notes from the team

- No parser crates: write the scanners by hand, and do not add dependencies.
- The tool must stay read-only; it never writes a cache next to the file.
- Ingrid from the plugin group will use the JSON form of the entries later.
- The working title was "Table of contents", ticket CAT-541.
