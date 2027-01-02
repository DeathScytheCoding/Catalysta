# Delivery 14: Benchmark groundwork

The dated plan. [Jira](https://deathscythecoding.atlassian.net/jira/software/projects/CAT/boards/4) is authoritative for issues, status and priorities.

**Approved by the user on 2027-01-02, questions 1 to 3 as recommended. Not started: conditions 1 and 2 below do not hold yet.**

- Method: Scrum
- Jira sprint: 14, "Sprint 14: Benchmark groundwork" (sprint ID 7), not started
- Branch and base commit: `claude/project-thread-jexfzo` for this plan, from `main` at `fad4713`. The base for the code is question 1
- Approved scope: the user approved the [proposal](https://claude.ai/artifact/MpHxSZV8AFd1vwKbG1Qorj) "as recommended" on 2027-01-02. That covered the Jira changes and the writing of this plan. The plan itself was approved the same day. Both get their numbers in `docs/DECISIONS.md` on the code's branch when the sprint starts
- Goal: everything needed to compare the same model with and without single Catalysta features, and one BFCL baseline
- Planned points: 19. Capacity is 20, the average of Sprints 8, 9 and 12 (20, 28 and 12 points)
- Proposed version: no release

## When it can start

1. The folding test is over: run 2 and, if the user still wants it, the Arm A comparison.
2. Pull request 19 (planning in Jira) is merged.
3. The user has approved this plan (done, 2027-01-02).

## Items

In this order. Acceptance criteria are in Jira.

| Issue | Points | What it delivers |
| --- | ---: | --- |
| [CAT-73](https://deathscythecoding.atlassian.net/browse/CAT-73) Context and recovery profiles | 5 | Settings per arm in a file, and records that let a run be repeated |
| [CAT-168](https://deathscythecoding.atlassian.net/browse/CAT-168) Bridge for external benchmarks | 5 | The Python benchmarks reach the model through Catalysta's core |
| [CAT-51](https://deathscythecoding.atlassian.net/browse/CAT-51) Compact-Bench retention | 3 | The tracks that need no model, and sessions ready for our own strategies |
| [CAT-75](https://deathscythecoding.atlassian.net/browse/CAT-75) BFCL tool-calling suite | 5 | A fixed sample, and a baseline that decides whether tool-call repair is built |
| [CAT-169](https://deathscythecoding.atlassian.net/browse/CAT-169) Empty path in `list_dir` | 1 | A small fix, last, because it changes a tool |

**Not in this sprint**

- The report generator ([CAT-81](https://deathscythecoding.atlassian.net/browse/CAT-81), 3 points). The proposal had it in this stage, but it would take the sprint to 22 points, and there is no result to publish before the next stage. It comes first there.
- Execution state, hybrid compaction and evidence-gated completion. They wait for the EXP-1 gate.
- Any change to EXP-1's files, rules, arms or results, or to the re-run's protocol.
- Compact-Bench with the model. That belongs to CAT-50 and CAT-170.

## PC time

About 8 hours in all, an estimate: 4 hours of BFCL for each of two models. Each run needs the user's own word, and none runs while an EXP-1 run is going or planned for that night.

## New dependencies

- **Rust:** none. The bridge uses `tiny_http`, which the mock endpoint already uses.
- **Python, outside this repository:** `bfcl-eval==2025.12.17` and Compact-Bench at a pinned commit, each in its own environment. Neither becomes part of the app or its build.

## Risks

| Risk | Answer |
| --- | --- |
| The new code reaches an EXP-1 build | It stays on its own branch. Options are off by default, and the request-equality tests of Arms A, B and D must pass unchanged |
| Settings per arm change what an arm does | The arms from the file must give the same settings as today's fixed ones, for all five arms |
| The bridge changes a tool call in translation | Recorded replies are scored with and without it, and the scores must be equal |
| A conflict with work on `sprint/10-exp-1-rerun` | Question 1 |
| Benchmark data or code is harmful or wrongly licensed | Pinned versions, checksums and a license check before the first use |

## Plan decisions for the user

Approved as recommended on 2027-01-02.

| # | Question | Recommendation |
| --- | --- | --- |
| 1 | Which base does the code get? `main` lacks the runner changes of Sprints 10 and 11 | `sprint/10-exp-1-rerun`, as an exception to the rule that sprints start from `main`. It is merged into `main` after Sprint 10, and never back into Sprint 10 |
| 2 | Which smaller model is the second one for BFCL? | Qwen3.5-9B at about 4 bits, or a model of that size that is already on the PC |
| 3 | Move the report generator to the next stage? | Yes, for the reasons above |

## Verification

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo build --workspace`, then `cargo test --workspace`; the request-equality tests by name
- `cargo audit`, and `bash scripts/ci/check.sh docs`
- A dry run of both benchmarks against the mock endpoint, from start to end

## Checkpoints

| Date | Issue keys | Evidence / commit | Next action | Blocker or pending Jira operation |
| --- | --- | --- | --- | --- |
| 2027-01-02 | CAT-73, CAT-168, CAT-51, CAT-75, CAT-169 | This plan; the issues are in Jira sprint 7 with the status Sprint Planned | The user approves or changes the plan | Starting the Jira sprint, after approval and once the start conditions hold |
| 2027-01-02 | the same | The user approved the plan as recommended | Wait for the folding test and the merge of pull request 19 | Starting the Jira sprint, once both hold |

## Review

Not started.

## Retrospective / flow review

Not started.

## Merge and release evidence

None yet.
