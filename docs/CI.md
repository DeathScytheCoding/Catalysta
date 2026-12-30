# Checks and CI

How this project follows the CI policy of dev-standards v1.5.0 (`github/CI.md` there). Approved as D-120.

## The check script

`scripts/ci/check.sh` runs the checks on a developer's machine and in CI. On Windows, run it from Git Bash.

| Command | What it checks | When |
| --- | --- | --- |
| `bash scripts/ci/check.sh` | everything below except `audit` | before a push that changes code, build or CI files, or anything uncertain |
| `bash scripts/ci/check.sh rust` | format, build, clippy, tests, the two context soaks included | while working on Rust code |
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

## CI

`.github/workflows/ci.yml` runs once for each revision of a pull request into `main`. A newer push cancels the older run. Nothing runs after a merge,
so update a branch from `main` before its merge when `main` has moved since its last run.

| Job | Runs | What it does |
| --- | --- | --- |
| Changes | always | decides between `docs` and `full`, tests that decision's script, checks the links |
| Rust (Windows) | on `full` | `check.sh rust` for the whole workspace |
| Rust core (Linux) | on `full` | `check.sh rust` without the desktop crate, for the Unix-only code |
| Frontend (Linux) | on `full` | `check.sh frontend` |
| CI result | always | fails unless every job that had to run passed. The one to make a required check |

- **Documents only** means that every changed file is a Markdown file among `docs/**`, `README.md`, `CHANGELOG.md` and `AGENTS.md`.
  `scripts/ci/classify-changes.py` decides it from the whole pull request, counts both sides of a rename, and says `full` whenever it is unsure.
  No code reads these files. If that changes, take the file off the list in the workflow.
- **Toolchain:** the version in `rust-toolchain.toml`, so a new Rust release cannot break a branch by itself.
- **Actions** are pinned to full commit SHAs, with the version in a comment.
- **Cache:** the Cargo registry and npm's download cache, keyed by the lock files. Compiler output is not cached.

## Measurements

| Date | Run | Rust on Windows | Rust on Linux | Frontend | Whole run |
| --- | --- | --- | --- | --- | --- |
| 2026-12-24 | 51681645498, before | 7 min 45 s | 16 min 42 s | 1 min 3 s | 16 min 55 s |
| 2026-12-26 | 51980131835, before, the repeat on `main` | 10 min 27 s | 16 min 7 s | 45 s | 16 min 15 s |
| 2026-12-30 | 52670336213, after (pull request 18) | 8 min 49 s | 10 min 4 s | 31 s | 10 min 43 s |

The whole run is counted from the start of its first job for the last row, and from its creation for the others.
