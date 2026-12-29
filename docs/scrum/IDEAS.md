# Ideas

Raw ideas, in any order and any wording. The agent turns them into backlog items and marks each one with the
backlog IDs it became. Processed ideas stay here as a record.

## New

- Run the experiment tests that need no Windows (`arm_equivalence.rs`, `probe.rs`, `agent_soak.rs`) on Linux too, by lifting their `cfg(windows)`
- Add a web search feature (after the MVP, no date set) that prevents search smuggling, where the model guesses an answer and then searches for pages that agree; it should research the question and keep the answer open until there is enough information for a reasonable estimate. Start from [the research note](../research/2026-12-24-search-smuggling.md)
- Make CI use the Rust version pinned in `rust-toolchain.toml` (1.100.1); it installs the newest stable instead, so a Rust release can fail CI with new lints, as 1.101.0 did on 2026-12-24
- Let a completed todo entry close a part of the history for folding: it marks a finished piece of work better than the harness's guesses do. Only after the 64k folding test, because it would change one arm (from the todo list work, 2026-12-29)

## Processed

<!-- Example: - Users should be able to sign in → B-001, B-002 -->

- Sprint 7 retro action: before freezing an experiment, check that every threshold is reachable and every probe can discriminate (for the EXP-1 re-run, D-071) → B-013, B-014
- Update the dependencies that `cargo audit` and `npm audit` flag, `serde_json` first (K-044, K-045) → done directly at the user's request, 2026-12-24 (D-083)
