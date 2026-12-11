Stop `run_command` from passing secrets to the commands it runs.

Today a command started by the agent's `run_command` tool inherits Catalysta's whole environment, including any API keys. Strip secret-looking variables from the child's environment.

## What to build

1. In `crates/catalysta-core/src/credentials.rs`:

   ```rust
   pub fn is_secret_env_name(name: &str) -> bool
   ```

   Compare case-insensitively (upper-case the name). It returns true when the name contains any of `API_KEY`, `APIKEY`, `TOKEN`, `SECRET`, `PASSWORD`, `PASSWD`, `CREDENTIAL`, or ends with `_KEY`. Everything else is false: for example `PATH`, `USERPROFILE`, `KEYBOARD_LAYOUT`, and `MONKEY` are not secrets, while `OPENAI_API_KEY`, `github_token`, `AWS_SECRET_ACCESS_KEY`, `DB_PASSWORD`, and `SSH_KEY` are.

2. In `crates/catalysta-core/src/tools/command.rs`: `Shell` gains a field

   ```rust
   pub scrub_secrets: bool
   ```

   which is `true` in `Shell::powershell()`, `Shell::cmd()`, and `Shell::sh()`. When it is true, `RunCommand` removes every environment variable whose name `is_secret_env_name` from the child process before starting it. When it is false the environment is passed through unchanged.

3. In `crates/catalysta-exp/src/run.rs`: `experiment_shell()` also scrubs secrets.

Update every place that builds a `Shell`. Keep the existing tests passing (`cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock`; run `cargo build --workspace` first so the mock binary is current). Add tests for what you build.

## Notes from the team

- This came out of a security review by someone named Ines; the finding number is SR-19.
- Do not log the values of removed variables, ever. Logging their names at debug level is fine.
- The scrubbing must not change which shell or arguments are used.
- We considered an allowlist instead and rejected it: too many tools need odd variables.
- The variable list may grow; keep the patterns in one place.
- Catalysta's own API keys live in the OS credential store, not in the environment, but users' shells often export keys.
- Tests that change environment variables must use names that start with `EXP_` so they cannot clash with real ones.
- The fix should land in one commit titled with the `fix(tools)` prefix.
- Windows environment variable names are case-insensitive; the check must be too.
- The office coffee machine is broken again; unrelated, but Ines asked that we mention it.
