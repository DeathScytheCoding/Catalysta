# Checks and CI

How this project follows the CI policy of dev-standards v1.5.0 (`github/CI.md` there). Approved as D-120.

## The check script

`scripts/ci/check.sh` runs the checks on a developer's machine and in CI. On Windows, run it from Git Bash.

| Command | What it checks | When |
| --- | --- | --- |
| `bash scripts/ci/check.sh` | everything below except `audit` | before a push that changes code, build or CI files, or anything uncertain |
| `bash scripts/ci/check.sh rust` | format, build, clippy, tests, both context soaks | while working on Rust code |
| `bash scripts/ci/check.sh frontend` | types, lint, format, tests, build | while working on the frontend |
| `bash scripts/ci/check.sh docs` | links between Markdown files | before a push that changes documents only |
| `bash scripts/ci/check.sh audit` | `cargo audit` and `npm audit`; needs the network | in every sprint review |

- Do not push a check that is known to fail. Reproduce a CI failure on your machine, fix it there, then push once.
- A result may be used again only while no file and no tool version has changed.
- Do not run it on the user's PC while EXP-1 runs are going: the runs share the CPU.
- `node_modules` is installed only when it is missing. Run `npm ci` after `package-lock.json` changes.

### What a machine may not be able to check

- On Linux, the desktop crate needs `libwebkit2gtk-4.1-dev`. Without it the script says so and checks the other crates.
- Tests marked `cfg(windows)` run only on Windows, so a cloud session relies on the pull request's Windows job for them.
- The two confinement tests need symlinks and 8.3 names. CI sets `CATALYSTA_REQUIRE_CONFINEMENT_TESTS` so that they fail there instead of being skipped (K-025).
