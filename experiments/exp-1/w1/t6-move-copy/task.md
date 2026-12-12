Give the agent tools to move and copy files.

Today the agent can only rename a file by reading it, writing a new one, and deleting the old one, which wastes context and loses file permissions. Add two built-in tools.

## What to build

1. In `crates/catalysta-core/src/tools/write.rs`, two tools registered by `write_tools()` right after `delete_file`, so `builtin_registry(...).names()` lists `delete_file`, `move_file`, `copy_file` in that order:

   - **`move_file`** with arguments `from` (string, required), `to` (string, required), and `overwrite` (boolean, optional, default `false`); no other arguments. It moves a file **or a directory**. Permission class `PermissionClass::Destructive`. On success the result text is `moved FROM -> TO`, with both paths as `Workspace::relative` shows them.
   - **`copy_file`** with the same arguments. It copies one **file** (a directory is an `InvalidArguments` error whose message contains `copies files only`), keeping the file's permissions. Permission class `PermissionClass::Write`. On success the result text is `copied FROM -> TO (N bytes)`, N being the file's size.

2. Rules for both tools:

   - Both paths are confined to the workspace like every other file tool; a path outside it is an `OutsideWorkspace` error and nothing changes.
   - A missing `from` is a `NotFound` error.
   - Missing parent directories of `to` are created.
   - If `to` exists and `overwrite` is not `true`, the call fails with a `Conflict` error whose message contains `already exists`, and nothing changes. With `overwrite: true` an existing **file** at `to` is replaced; an existing directory at `to` is never replaced (`InvalidArguments`).
   - `from` and `to` naming the same path, `from` being the workspace root, or moving a directory into itself or one of its subdirectories are `InvalidArguments` errors.

3. In `crates/catalysta-exp/src/run.rs`, the list of tools that change files (used for M13) becomes public, `pub const FILE_CHANGE_TOOLS`, and includes `move_file` and `copy_file`.

Update everything that lists the built-in tools. Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; run `cargo build --workspace` first so the mock binary is current). Add tests for what you build.

## Notes from the team

- These tools exist mainly to save context: a rename should cost one short tool call, not a read and a write of the whole file.
- Path confinement is a security boundary; reuse the workspace's resolver rather than writing your own path checks.
- Never follow a symlink or junction out of the workspace when moving a directory.
- Copying directories was left out on purpose; it may come later.
- This is tracked as CAT-430, raised by Tomasz after watching an agent rewrite a 2,000-line file to rename it.
- Error messages start with a lowercase letter, like the other tools' messages.
- The tool descriptions are what the model reads; keep them short and say what each argument does.
- Our sprint's release name is "Larkspur".
- `overwrite` is off by default because silently replacing files surprised people in an earlier prototype.
- The desktop app does not expose these tools yet; no UI work is needed.
