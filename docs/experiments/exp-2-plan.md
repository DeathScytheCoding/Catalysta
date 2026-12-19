# EXP-2 — Compaction reliability and Compact-Bench

**Status:** Approved direction (D-063), draft execution protocol; no artifacts fetched, adapters built or runs scored. Requires authorized sprint and EXP-1 outcome, not an amendment to EXP-1. Do not change D-061, EXP-1 arms/subjects/prompts/caps/thresholds or results; use separate policies, configs and output roots. PB-071–073, RX-1/2/7.

## Questions

1. Does mechanically preserving execution state reduce verified continuation damage over model-generated summaries?
2. Does transparent extraction or hybrid compaction better preserve commitments and recurring details at a comparable budget?
3. Can originals be recalled safely after multiple compactions without over-limit requests or loss of provenance?

## Native Catalysta continuation protocol

Capture a repository snapshot and immutable ledger prefix from a separate representative session at a fixed early/middle/late checkpoint before any candidate compaction. Record model, backend, revision, configuration, tool set, original state and caps. Restore identical repository/environment and pre-cut state for every arm; do not share edited workspace/memory between arms.

| Arm | Strategy (EXP-2 only) |
|---|---|
| R2 | Full admissible history reference; use large window as necessary; compare against matched-window full-history cases where feasible. |
| S2 | Existing model-summary compaction, frozen baseline. |
| T2 | Transparent deterministic extraction; preserve required/verbatim commitments and explicit omission handles. |
| H2 | Typed mechanical state plus model semantic digest. |

For S2/T2/H2, use common input and output budgets, same task agent and tool schema (including recovery where supported), frozen prompts and caps. If recall exposes different content by design, log it and account for cost. Keep branch/fold differences isolated from simultaneous prompt/recovery changes. Run a separately labeled fixed-ratio ablation when feasible. Guard/pins/permissions/rollback always apply. Establish reference solvability before measuring damage; report all attempts, including unsolved reference and setup errors, separately from conditional damage. Predeclare chosen checkpoints, tasks, repeats, seed/order, caps, hard safety criteria and decision rule before scored runs. Start with at least 4 varied snapshots, one repeat per arm as a smoke/pilot, then plan affordable paired repeats; pilot is not confirmatory. Add successive compaction stress cases.

## External suite: Compact-Bench (adopted)

- [Paper](https://arxiv.org/abs/2610.31710), [code](https://github.com/cai-jianfeng/compact-bench), [dataset](https://huggingface.co/datasets/caijanfeng/compact-bench).
- Upstream tracks: **Task Preservation** (35 repair states), **Recurring-Detail Retention** (146 sessions), **Production-Chain Retention** (106 chains, 224 boundaries). These are distinct from CompAct-Bench.
- The code and dataset card list Apache-2.0, with upstream snapshot/session-specific terms noted. Pin exact upstream code commit and dataset revision/checksums; review notices and licenses. Keep downloaded inputs and historical repo environments outside the product repository; no vendoring without review.
- Upstream code uses Python 3.9+ and Linux/git/patch or Docker for all tracks; retention and production scoring support Windows. It defaults to an external continuation agent and Anthropic-compatible Messages/Responses transports. Catalysta's existing OpenAI-compatible backend and Polystrata model cannot be assumed compatible; implement a test-only adapter or documented upstream transport configuration, check tool-call/role handling and compare against the native runner before claiming compatibility.

### Staged integration

1. **Upstream smoke (no inference):** clone pinned harness in separate test workspace, verify input hashes, run upstream production track and mechanical retention reference, preserve upstream reports. Example commands at the documented upstream version:

   ```sh
   python run.py --track production
   python run.py --track retention --baseline-only
   ```

2. **Retention pilot:** run two sessions (upstream example `python run.py --track retention --model YOUR_SUMMARIZER_MODEL --limit 2`) using a verified local transport, then import matching inputs into the experimental Catalysta ledger format. Compare S2/T2/H2 under a matched budget. Check exact source mapping, trust, omitted fields, and allowed recall. Upstream literal retention and native end-to-end recall are separate metrics. Upstream production scoring is a frozen historical reference, not evidence that Catalysta performed those historical compactions.
3. **Task preservation pilot:** choose a fixed small set of repairs (start with upstream documented example `pylint-dev__pylint-6903` and 2–3 varied cases). Use Linux/WSL2 or Docker test environments with no host credentials, bounded disk/RAM, isolated task oracles/scoring outside agent access and a local model endpoint reachable only as necessary. Run clean full-history references and matched compacted continuations; validate changes using official repository tests. Do not substitute Catalysta-specific test logic for the official oracle while labeling results official. Record transport/backend compatibility and model, and separate standalone upstream runs from Catalysta-native adapters.
4. **Expand when validated:** pre-register a larger fixed subset or full suite and repeat within compute budget. Keep tasks fixed across arms and include failures/aborts. Native adapter may use a Rust fixture importer and an external Python evaluator orchestrated via `catalysta-exp`; never add benchmark-only auto-approval to desktop/product code. Store adapter metadata and results in new paths (e.g. `experiments/exp-2/`, `docs/experiments/exp-2-results.md`), not EXP-1.

## Secondary external suite: CompAct-Bench (D-064, PB-080)

[CompAct-Bench](https://compaction-eval.github.io/CompAct-Bench/) is distinct from Compact-Bench. Its published design covers coding, information-seeking and workspace trajectories, compaction at defined cut points and a fixed 10% retention ratio. After Compact-Bench pilot, verify the public runnable code/data, licenses and evaluator, then pin a small preregistered available coding subset. Do not presume internal CompanyBench material is accessible. Restore matched snapshots; keep cut point, retention ratio, executor, tool budgets and oracle identical when comparing compaction strategies. If a native Catalysta adapter changes the protocol, label its results separately from upstream, and report unavailable cases and coverage. If upstream artifacts cannot be used, record the blocker and ask PO before substituting a different benchmark. Use the same safety and paired-result rules below; report separately from Compact-Bench.

## Metrics and acceptance

- Task preservation: end-to-end oracle passes, conditional damage among paired successful references, paired discordances and all-run pass rate. Record setup/provider errors separately; no exclusion after scoring without justification.
- Retention: recurring-detail exact score, commitment correctness, confident errors, original ledger recovery, per-boundary retention and mechanical-state integrity (including failures, actual test/command evidence, file versions, provenance).
- Resource cost: prompt/completion tokens including summarization and retries, compaction count/ratio, recall and redundant read count, guard and cache metrics when available, wall time, peak memory/VRAM.
- Hard invariant: zero over-limit requests sent, unauthorized executions, pinned-item loss, unrecoverable originals or unreported integrity corruption. Block deployment if violated; distinguish defects from ordinary low task scores.
- Prefer a strategy only if paired task success and retention support it without violating guard/recovery invariants and without unreasonable extra cost. Set numeric non-inferiority and cost bounds with PO before scored runs; no post-hoc threshold selection or claims of statistical power from tiny pilot samples. No change to AC-EX-*.
- Results distinguish native Catalysta, unmodified upstream and adapted benchmark protocols. Publish sample counts, subset selection, versions, configuration, failure taxonomy, uncertainty and factual limitations. No external leaderboard claim if adapter, model, data subset or protocol differs.

## Hardware and operating constraints

Run one inference job at a time on the PO's 8 GB RTX 4060 / 32 GB host. CPU-side extraction and no-model upstream tracks should have negligible additional GPU cost (estimate only); task environments may take several GB disk and CPU/RAM. Use sequential container jobs and time budgets, not a concurrent model swarm. Do not expose model endpoint or secrets outside test scope; keep test oracles out of agent mounts. Plan runtime from pilot measurements, not paper rates. No experiments start without explicit authorization.
