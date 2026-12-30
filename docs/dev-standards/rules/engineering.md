# Engineering and documentation

## Code style

### Braces

Every block uses braces, and every opening brace goes on its own line, lined up with the statement that starts the block.
`else`, `else if`, `catch` and `finally` start on a new line after the closing brace.

```
if (isReady)
{
    start();
}
else if (isWaiting)
{
    wait();
}
else
{
    stop();
}
```

- Always use braces, even for a one-line body.
- This applies to functions, classes, loops, `switch`, `try` and every other block.
- Exceptions are listed in the language section below, only where the language or its only formatter does not allow this style.

### Formatting

- 4 spaces per indent, never tabs (unless the language section says otherwise).
- Lines at most 120 characters.
- UTF-8, LF line endings, one newline at the end of every file, no trailing whitespace.
- One blank line between functions. No more than one blank line in a row.
- The formatter and linter configs in the repo are the final word. Run them; do not format by hand.

### Code

- Follow the naming conventions of the language (see the language section).
- Names say what something is or does. No single-letter names except loop counters and well-known math.
- Keep functions short and doing one thing. Prefer early returns over deep nesting.
- No magic numbers or strings: give them a named constant.
- Never swallow errors. Handle them, or pass them up with context.
- No commented-out code. No debug output left behind.
- `TODO` comments must name a backlog item: `TODO(B-012): handle expired tokens` in Markdown mode or `TODO(CAT-42): handle expired tokens` in Jira mode.
- Match the patterns already used in the project before adding a new one.

## Comments and documentation

- Every public function, method, class and module gets a doc comment in the language's normal format
  (docstrings, JSDoc, PHPDoc, XML doc comments, Doxygen, Go doc comments). Say what it does, its parameters,
  what it returns, and what errors it can raise.
- Every source file starts with a one-line comment saying what the file is for.
- Inline comments explain *why*, never *what*. If code needs a comment to explain what it does, rename or simplify it first.
- `README.md` follows the dev-standards README layout and is kept current at the end of every sprint.

### Project documents

| File | What it holds | Who updates it, and when |
| --- | --- | --- |
| `docs/SPEC.md` | What the project must do: requirements and acceptance criteria with IDs. Authoritative. | The agent, only with a decision, in the same change |
| `docs/DECISIONS.md` | Every decision and user approval, as `D-` entries | Whenever a decision is made |
| `docs/KNOWN_ISSUES.md` | Unresolved problems and environment limits (Markdown); local environment limitations and evidence references (Jira), as `K-` entries | As soon as a problem is found, and when it changes |
| `docs/LESSONS.md` | Landmines, pitfalls and dead ends | Every retrospective, and whenever something bites |
| `docs/HANDOFF.md` | Where the current work stands | End of every session on a sprint or delivery branch |
| `docs/scrum/` | Ideas, backlog, Kanban board, sprint plans (Markdown only) | See "Planning process" |
| `docs/jira/` | Mapping, workflow, dated evidence and migration audit (Jira only); no live board | See Jira workflow |
| `docs/docker/` | Registry-publishing profile and non-secret configuration (opt-in only) | See Docker workflow |
| `CHANGELOG.md` | What changed in each release, for users | Release prep |

Never delete history from these files. Mark things superseded, resolved or done, with a date.

## Testing

- Use the test framework listed under "Commands". Do not add a second one.
- Test behaviour, not implementation details.
- Name tests after the behaviour they check: `rejects empty password`, `test_rejects_empty_password`.
- Every bug fix comes with a test that fails without the fix.
- Never delete or weaken a failing test to make it pass. Fix the code, or ask the user.
- Tests must not need network access or real credentials.

## Security

Assume other people will download and run this project.

- Secrets live in environment variables or ignored local config files. `.gitignore` covers `.env` and similar files.
  Commit an `.env.example` with placeholder values instead.
- Validate all input from users, files and the network at the boundary. Reject what is not expected.
- Use parameterized queries. Never build SQL, shell commands or file paths by joining strings with user input.
- Escape output for where it goes (HTML, shell, SQL, URLs).
- Never use `eval` or its equivalents on outside input.
- Use well-known libraries for crypto, auth and password hashing. Never write your own.
- Add dependencies only when they save real work, from well-known sources, with versions pinned by a lock file.
- Run the security audit command in every sprint review and fix or report every finding.
- Give files, processes and tokens the least access they need.
