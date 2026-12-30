# Language rules

## Project exceptions

- The frontend keeps Prettier, so these replace the JavaScript and TypeScript rules below where they differ: braces on the same line,
  single quotes, 2-space indent, lines at most 100 characters. Prettier formats (`npm run format`); ESLint only lints. Do not remove either.
- Rust lines are at most 100 characters (`rustfmt.toml`).

## Rust

- **Exception to the brace rule:** Rust is formatted with the stable `rustfmt`, which cannot put braces on their own line.
  Opening braces stay on the same line, and `else` stays on the closing brace's line, exactly as `cargo fmt` writes them.
  Do not use nightly-only `rustfmt` options.
- Everything else in "Code style" ([engineering.md](engineering.md)) applies. Rust already requires braces on every block.
- Functions, variables, modules and files: `snake_case`. Types, traits and enum variants: `PascalCase`.
  Constants and statics: `SCREAMING_SNAKE_CASE`. Crate names in `Cargo.toml`: `kebab-case`.
- Every public item gets a `///` doc comment. Add `# Errors` when it returns `Result`, and `# Panics` when it can panic.
  Every module and crate root starts with a `//!` comment saying what it is for; that is its one-line file comment.
- Return `Result` and use `?`. Library code defines its own error types (for example with `thiserror`);
  binaries and app layers may use `anyhow` with `.context(...)` on every error that crosses a boundary.
- No `unwrap()` or `expect()` outside tests. Where a value truly cannot be missing, use `expect("why this cannot fail")`.
- No `unsafe` unless there is no safe way. Every `unsafe` block gets a `// SAFETY:` comment explaining why it is sound.
- Clippy runs with `-D warnings`. Fix warnings instead of silencing them; an `#[allow(...)]` needs a comment saying why.
- Shared dependencies and lints are declared once in the workspace `Cargo.toml` (`[workspace.dependencies]`, `[workspace.lints]`)
  and used by every member with `dep.workspace = true` and `[lints] workspace = true`. `Cargo.lock` is committed.
- The toolchain is pinned in `rust-toolchain.toml`.
- The version lives in `Cargo.toml`: `[workspace.package] version` with `version.workspace = true` in each member,
  or `[package] version` for a single crate.
- Unit tests go in a `#[cfg(test)] mod tests` at the bottom of the file they test; integration tests go in `tests/`.

## JavaScript and TypeScript

- Opening braces go on their own line for functions, classes, methods, control statements, `try`/`catch` and arrow function bodies.
  Object literals, arrays and imports are not blocks: their `{` stays on the same line.
- Never put the value of a `return` on the next line. `return` followed by a new line returns `undefined`.
  Write `return {` on one line for object literals.
- Prettier is not used, because it cannot place braces this way. ESLint formats the code with `--fix`.
- Double quotes, semicolons always, trailing commas in multi-line lists.
- `const` by default, `let` only when the value is reassigned, never `var`. Always `===` and `!==`.
- Variables and functions: `camelCase`. Classes, types, interfaces and components: `PascalCase`. Constants: `UPPER_SNAKE_CASE`.
  File names: `kebab-case.ts`, except files that export a UI component, which use the component's `PascalCase` name.
- TypeScript runs with `"strict": true`. Do not use `any`; use `unknown` and narrow it. If `any` is truly needed, add a comment saying why.
- Every exported function, class and type gets a `/** ... */` doc comment with a one-line summary, `@param` for each parameter,
  `@returns`, and `@throws` where it applies. In TypeScript, do not repeat types in the doc comment; in JavaScript, include them (`@param {string} name`).
- Never insert untrusted text with `innerHTML`, `eval`, `new Function` or `document.write`.
- The version lives in `package.json` (`"version": "X.Y.Z"`). Use `npm version <x.y.z> --no-git-tag-version` to change it.
- Tests use Vitest unless the framework ships its own runner, and live next to the code as `<name>.test.ts` or in `tests/`.
- Commit the lock file of the package manager the project uses, and use only that package manager.
