# Catalysta research consolidation — 2026-12-18

**Status:** Product Owner approved the roadmap and Compact-Bench adoption on 2026-12-18 (D-069). This is a planning document; no features implemented or experiments run by this change. Covers research scout reports #002 (Dec 11) and #003 (Dec 18), since the Dec 4 research commit authorization.

## Decision summary

Keep Catalysta context-first, local-first, model-agnostic and Windows-first. The model handles reasoning; Rust manages verifiable execution state, policy, context budget and evidence. Target the PO's i5-12600KF, RTX 4060 8 GB VRAM and 32 GB RAM. Use CPU/SQLite operations and the already-loaded model; no extra resident inference model required. EXP-1 (D-061) is frozen; all new strategies and testing are separate, after EXP-1. GO outcome and sprint authorization govern implementation. Do not predeclare gains or alter the gate.

## Evidence and disposition

| Finding | Evidence and limitations | Catalysta decision |
|---|---|---|
| [Compact-Bench](https://arxiv.org/abs/2610.31710), Oct 22 | 35 repair tasks, 146 sessions and 106 production chains; across 14 summarizers, damage to formerly successful repairs varied 5–64%; exact recurring-detail retention was up to 16% for summaries vs 79.1% for mechanical extraction. Recall alone is not proof of safe continuation; other harness/model combinations. | Adopt upstream as external EXP-2 suite; build mechanical execution digest + compare summary/transparent/hybrid. RX-1/2/7, PB-074–076. |
| [Transparent Context Compaction](https://arxiv.org/abs/2610.20116v2), revised Dec 16 | Four-model Pi evaluation including local Qwen4-35B-A3B; across three rounds, 94–100% planted-fact recall, confident errors 7–16 percentage points lower than alternatives. Prose preservation eventually needs budget constraints; probes do not establish full coding success. | Transparent and hybrid policies, explicit omissions and recall. No default claim before testing. |
| [Coding Agents (Don't) Adhere to Process Requirements](https://arxiv.org/abs/2612.12229), Dec 8 | Four models on 100 SWE-bench Pro tasks; 771 requirements extracted from 51 sources. 38.4–52.5% average adherence even when provided rules. Not all rules can be observed mechanically. | Optional evidence-based checks and completion state, EXP-3; no blanket mandatory workflow or permission bypass. Full workflows deferred. |
| [CodeDelegator](https://arxiv.org/abs/2601.14914), Jan 21 | Separation of planning/execution and ephemeral/persistent state; different code-as-action system, not proof of Catalysta gains. | Deferred fresh sequential workers, scoped packages and structured verified handoff; EXP-6. |
| [HiContext review discussion](https://acceptodds.com/papers/iclr2027-56052), updated Dec 12 | Three-level compaction approach under review; reported retrieval gains from stronger/trained compactor, limited prompt-matched coding controls and overhead uncertainty. | Keep simple bounded hierarchy; no extra compactor initially; advanced consolidation deferred. |
| [Pairing Matters](https://arxiv.org/abs/2610.32131), Oct 23 | 6 harnesses × 3 models × 100 SWE-bench Verified tasks, 1,800 runs; same-model task success differed up to 44 percentage points by harness. Does not determine the best Catalysta configuration. | Extend provider/model behavior profiles and paired validation (EXP-5). |
| [GodGPT2](https://github.com/sergioparadiso/GodGPT-2.0), [Dec 18 developer report](https://www.reddit.com/r/LLMDevs/comments/1ynqk5u/same_model_different_harness_gemma412b_went_from/) | Claimed 5/14 to 10/14 on own benchmark; unverified methodology/comparability. | Monitor; independently test safe malformed-call recovery, not their swarm architecture. EXP-4. |

## Experiment portfolio

| Experiment | Design | Measures and safety |
|---|---|---|
| EXP-2 (PB-074–076) | Paired same-state continuation under full history, existing model summary, transparent and hybrid; external Compact-Bench tracks. [Detailed plan](../experiments/exp-2-plan.md). | Correctness, damage, retention, confidence errors, recall, cost, no unauthorized/unrecoverable operations. |
| EXP-3 (PB-078/PB-070) | Same tasks/models with prompt-only vs user-authorized mechanical reproduction/verification/completion rules. | Process adherence, passing hidden tests, premature completion, verifier false positives/unknowns, additional tokens/turns; approval remains mandatory. |
| EXP-4 (PB-077) | Scripted malformed, truncated, missing, stale, unknown, repeated and denied tool calls via mock; live paired current vs enhanced recovery. | Valid recovery, actual task outcome, retries, side effects, zero unauthorized execution. Do not invent or change semantic args. |
| EXP-5 (PB-079–080/PB-032/PB-070) | Sequential reference model/profile matrix, matched tasks/settings; initially change one variable at a time. | Correctness, retention, failed call rate, early stops, total support+task tokens, peak RAM/VRAM, elapsed time. |
| EXP-6 (PB-082, deferred) | Single agent vs shared history vs isolated contexts vs isolated structured/verified handoffs; same local model sequentially. | Task pass, repeated mistakes, knowledge transfer, Manager context size, end-to-end tokens, handoff accuracy. |

For every experiment, pin harness commit, model/quantization/backend/version, window, prompt, tool schemas, sampling and caps; freeze subjects/seeds/order before scored runs, preserve failures/aborts, report paired discordances and uncertainty, track time and inference tokens including all helpers. Seed reproducibility is not assumed (K-037). Mock, pilot and oracle validation before any scored run. Keep test materials isolated from agents, not merely in a hidden directory. No result or product default chosen without evidence and PO review. New experiments do not change EXP-1.

## Additional external benchmarks — approved core suite and remaining recommendations (D-070)

| Candidate | Why and when | Limitations |
|---|---|---|
| **Approved (PB-083):** [CompAct-Bench](https://compaction-eval.github.io/CompAct-Bench/) | Separate 200-instance compaction benchmark, including 96 SWE-bench instances; evaluate at defined trajectory cut points and 10% retention. Strong next candidate for EXP-2 generalization. | Similar name but different benchmark. Confirm public runnable artifacts/licenses; some workspace tasks use internal CompanyBench. Matched context ratio and executor; adapted results separate. |
| **Approved (PB-084):** [Berkeley Function Calling Leaderboard V4](https://gorilla.cs.berkeley.edu/leaderboard) | Function-call and multi-turn tool-use subset for EXP-4 and model profiles; low-cost schema/call correctness regression. | Not an autonomous coding success measure; use synthetic fault injection in addition, not instead. |
| **Approved after GO (PB-085):** [LongMemEval-V2](https://github.com/xiaowu0162/LongMemEval-V2/) ([paper](https://arxiv.org/abs/2605.12493)) | Agent long-term experience and knowledge reuse, for project memory after GO. Start with small subset of generalizable cases. | Adapt to Catalysta's lexical typed memory, no embeddings required; check workload support and report adapted scores separately. |
| [SWE-bench Verified](https://www.swebench.com/SWE-bench/faq/) | Real repository fixes with tests; selected pre-registered pilot subset for overall coding reliability across profiles. | 500 tasks overall; Linux Docker, Python repo bias, contamination and significant inference cost. Use full-history solvability checks without screening away failures from reported official metrics. |
| [Terminal-Bench 2.0 / Harbor](https://github.com/harbor-framework/docs/blob/main/examples/terminal-bench.mdx) | End-to-end terminal/debugging/autonomy with reproducible task environments; small selected suite for later reliability work. | Linux containers, not a Windows-native product acceptance test. Pin version; sequential runs and separate local endpoint; do not run untrusted containers with host secrets. |
| AdhereBench ([paper](https://arxiv.org/abs/2612.12229)) | Process-conformance evaluation for EXP-3, distinct from pass/fail correctness. | Confirm public implementation, rule judge and license before adoption; subjective requirements may need human review. |

D-070 approves CompAct-Bench and BFCL after Compact-Bench, and LongMemEval-V2 after EXP-1 GO and project memory. SWE-bench Verified, Terminal-Bench and AdhereBench remain recommendations requiring approval. Defer expensive end-to-end suites until their target capability exists. Start with fixed small subsets and budgeted sequential runs; no leaderboard claims from selected subsets. Benchmark candidate recommendations should be recorded in future Research Scout reports when materially relevant.

Release benchmark reporting is approved as PB-086; see [policy](../experiments/benchmark-reporting.md). No benchmark results exist from these proposed integrations yet.
