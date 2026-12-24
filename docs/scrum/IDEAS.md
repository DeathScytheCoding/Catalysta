# Ideas

Raw ideas, in any order and any wording. The agent turns them into backlog items and marks each one with the
backlog IDs it became. Processed ideas stay here as a record.

## New

- Run the experiment tests that need no Windows (`arm_equivalence.rs`, `probe.rs`, `agent_soak.rs`) on Linux too, by lifting their `cfg(windows)`

## Processed

<!-- Example: - Users should be able to sign in → B-001, B-002 -->

- Sprint 7 retro action: before freezing an experiment, check that every threshold is reachable and every probe can discriminate (for the EXP-1 re-run, D-071) → B-013, B-014
- Update the dependencies that `cargo audit` and `npm audit` flag, `serde_json` first (K-044, K-045) → done directly at the user's request, 2026-12-24 (D-083)
