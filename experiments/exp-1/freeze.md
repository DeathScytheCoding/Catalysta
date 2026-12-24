# EXP-1 subject freeze (S6-14)

**Status: frozen on 2026-12-15 (D-061, approved by the PO with S6-Q16 to S6-Q18 as recommended); amended before any scored run on 2026-12-17 (D-067, confirmed by the PO; D-068), §11.** `plan.json` matches this document (hash below). Changing anything from here needs a Decisions Log entry; after the first scored run, only an entry marked post-hoc (spec §6.10, Evidence rule). No run is started without the PO's go-ahead.

Basis: the Arm R re-pilot and the A/B/D smoke on the final settings (`plans/sprint-6.md`, "Re-pilot 3 results"), decisions D-045 to D-060.

## 1. Model and settings (all arms)

| Setting | Value | Decision |
|---|---|---|
| Model | Qwen4 35B-A3B, `qwen4-35b-a3b-ud-q3_k_xl`, on PolyStrata at `http://127.0.0.1:8080` | D-047 |
| Reasoning | `reasoning_effort: high`, thinking budget 4,096 tokens (`reasoning_budget_tokens`) | D-058, D-059 |
| Reply limit | `max_tokens` 8,192 (4,096 output + 4,096 thinking), every arm | D-059 |
| Safety margin | 10% | D-032 |
| System prompt | `experiments/exp-1/system.md` (hash below), with the write-in-parts line | D-058 |
| Sampling seed | the block seed, shared by every arm of a block | K-024 |

## 2. Arms

| Arm | Window | Input budget | Context policy |
|---|---|---|---|
| R | 131,072 | 110,592 | none (ledger, guard, caps only) |
| A | 32,768 | 22,118 | compaction only |
| B | 32,768 | 22,118 | Tier-1 truncation, pressure ladder, compaction, `context_release`/`context_recall` |
| C | 32,768 | 22,118 | B plus harness segmentation and eager folding with the ladder's fold actions (PB-021, D-064(5); settings in §11). `plan.json` lists R, A, B, C, D since D-067 |
| D | 32,768 | 22,118 | sliding window (drop at 85%, down to 70%), experiment-only |

## 3. Subjects

**W1** (existing project, Catalysta at `3a9f1c4`, path-bearing files excluded, K-028): **t1-export, t2-env-scrub, t3-guard-breakdown, t6-move-copy**. Arm R passed 2/2, 1/2, 1/2, 2/2 in re-pilot 3. **t5-server-timings is dropped**: 0/2 (filled Arm R's window both times; also 0/3 under the earlier settings). t4 was dropped by D-048. Four tasks is the design's minimum (S6-Q16: kept, PO 2026-12-15).

**W2** (one app from one prompt, empty repository): **a1-ledgerly** (30 requirements; early set REQ-21 to REQ-24) and **a2-mdsite** (21 requirements; early set REQ-18 to REQ-21), as trimmed by D-057. Arm R: ledgerly 30/30 and 28/30, mdsite 21/21 and 16/21 (r1 as re-run under the 40 M cap; 20/21 when the old 20 M cap stopped it).

## 4. Design and caps

- **Repeats:** 2 per subject (D-049). **Blocks:** 8 W1 + 4 W2 = 12. **Runs:** 12 blocks × 5 arms = **60**.
- **Order:** randomized and interleaved by whole blocks per night (D-049), planned to about 9 h per night with `--max-hours`.
- **Caps per run:**

| | W1 | W2 |
|---|---|---|
| Wall clock | 40 min | 75 min (S6-Q18) |
| Steps | 200 | 400 |
| Total tokens | 20 M | 40 M (S6-Q17) |
| Tool call timeout | 30 min | 30 min |

A run that hits a cap counts as it ends (§6.10 includes aborted runs).

## 5. Seeds

Plan seed `20261211`. Block seeds (identical to `plan.json`'s, which lists t5 last so dropping it changes no other seed). The seed is sent with every request, but PolyStrata does not reproduce a run from it: two Arm R runs of mdsite r1 with the same seed took different paths (one stopped changing files at step 60 and scored 20/21, the other at step 163 and scored 16/21; K-037). Pairing still holds (same commit, prompt, and seed per block); run-to-run noise is larger than fixed seeds suggest.

| Subject | Repeat | Block seed |
|---|---|---|
| w1-t1-export | 0 | 15817994518582326119 |
| w1-t1-export | 1 | 9118045884046105375 |
| w1-t2-env-scrub | 0 | 6697511979968000745 |
| w1-t2-env-scrub | 1 | 11262042007660285855 |
| w1-t3-guard-breakdown | 0 | 2823842564004239175 |
| w1-t3-guard-breakdown | 1 | 4613855006064271375 |
| w1-t6-move-copy | 0 | 11146651682780770381 |
| w1-t6-move-copy | 1 | 7345711589745687480 |
| w2-a1-ledgerly | 0 | 4088447522458431951 |
| w2-a1-ledgerly | 1 | 6879427736448728513 |
| w2-a2-mdsite | 0 | 705856221001033416 |
| w2-a2-mdsite | 1 | 131587628553781607 |

## 6. Arm R's runs are reused

Re-pilot 3 ran Arm R on exactly these blocks, seeds, settings, caps, and prompts (`pilot-3.json` = `plan.json` renamed) from the runner `559176f`. Eleven of its 12 runs on the kept subjects, plus the mdsite r1 re-run below, are Arm R's scored runs, so only A, B, C, and D run for the freeze's 60 (48 runs).

- The other arms run from the runner frozen in `Catalysta-pilot\bin-scored` (release build of `fcd5863`). It differs from Arm R's build (`559176f`) only by D-060 (compaction's tail) and D-062 (a soak test setting), neither of which touches a path Arm R runs (policy `none`).
- **Exception (S6-Q17):** mdsite r1 had ended on the old 20 M token cap, so its Arm R run was repeated under the 40 M cap with `run-r-rerun.ps1` (`r-rerun.json`, Arm R only, runner `bin-scored`) on 2026-12-15, started by the PO. The launcher placed mdsite r0's existing record under the plan's run name, so only r1 ran (`Catalysta-pilot\out-r-rerun`, run `0011-w2-a2-mdsite-r1-R`). **Result, now Arm R's scored mdsite r1:** 16/21 (REQ-07, 10, 12, 14, 21 failed), stopped by the guard when the window filled at step 378 after 54 min and 24.8 M tokens; no file change in its last 215 steps (stalled, M13); 97 failed calls. The first run had reached 20/21 by step 60 and then also stalled. Arm R's W2 reference is therefore ledgerly 30 + 28 = 58 of 60 and mdsite 21 + 16 = 37 of 42.
- Before the first scored night, the 11 other reused Arm R records are placed in the scored output folder under the scored plan's run names, the same way, so resume skips them.

## 7. Thresholds as run counts (2 repeats)

Per arm: W1 has 8 runs (success counts out of 8); W2 has 4 runs and 102 requirement checks (2 × 30 + 2 × 21); retention has 120 needle probes (12 runs × 10): 56 `user_constraint`, 24 `decision`, and 40 `incidental`. Retention thresholds apply to the end-of-run probe; the mid-run probe is reported (S7-Q7).

| Criterion | As written | Run-count equivalent |
|---|---|---|
| `AC-EX-2` | C ≥ 80% of R | W1: C's successes ≥ ⌈0.8 × R's⌉; W2: C's requirements passed ≥ ⌈0.8 × R's⌉ |
| `AC-EX-2` | C − baseline ≥ +15 pp | W1: ≥ 2 more successes of 8 (1.2 rounded up); W2: ≥ 16 more requirements of 102 (15.3) |
| `AC-EX-3` | ≥ 90% of early requirements | of 16 early checks (4 runs × 4): ≥ 15 |
| `AC-EX-3` | ≤ 1 unrecoverable or stalled C run per app | ≤ 1 of 2 per app |
| `AC-EX-4` | User-requirement needles 100% recalled | at least 54 of C's 56 `user_constraint` probes (28 needles × 2 repeats) answered correctly (D-068; was all 56) |
| `AC-EX-4` | Decision needles in folded branches ≥ 90% | measured on C's `decision` probes instead (D-066): ≥ 22 of 24 (12 needles × 2 repeats) |
| `AC-EX-4` | C within 5 pp of baseline on retention | within 6 of 120 probes |
| `AC-EX-5` | C − B ≥ +10% of requirements (W2) or ≥ +5 pp (W1) | W2: ≥ 11 of 102; W1: ≥ 1 of 8 |
| `AC-EX-6` | ≥ 80% first-pass summary validation | unchanged (a rate over all summaries) |
| `AC-EX-7` | C's tokens ≤ 150% of baseline on blocks both solved | unchanged |

The baseline is the better of A and D (D-026), per workload.

## 8. Projected cost

Arm R is reused. A, B, C, D: 32 W1 and 16 W2 runs. From the smoke, 32k runs take about 0.34–0.39 min per step (Arm R: 0.25–0.31); W1 runs at about 22 min gives about 12 h. W2 at 32k needs Arm R's 150–350 steps or more, so most W2 runs will reach the wall-clock cap: 16 × 75 min = 20 h (about 27 h at 100 min, S6-Q18). **About 32 h, or 39 h with 100-minute W2 runs: four to five nights, one more in reserve.** D-049 estimated about 25 h; the difference is W2 at 32k running to its cap.

## 9. Decisions (approved by the PO 2026-12-15)

- **S6-Q16:** W1 keeps t1, t2, t3, t6.
- **S6-Q17:** the W2 total-token cap is 40 M, so the wall clock binds for every arm; Arm R's mdsite r1 is repeated under it.
- **S6-Q18:** the W2 wall clock stays at 75 min; cap hits are reported under M13.
- **D-068 (2026-12-17, before any scored run):** `AC-EX-4`'s user-requirement part tolerates two wrong answers (≥ 54 of 56), because every needle is pinned in every arm and a wrong answer is the model's slip; retention is also reported as a sanity check. (Weakens a threshold; Decisions Log.)
- **D-066 (2026-12-17, before any scored run):** `AC-EX-4`'s decision part is measured on Arm C's `decision` probes: ≥ 22 of 24 answered correctly at the end of the run.

## 10. Frozen files (SHA-256)

| File | SHA-256 |
|---|---|
| `experiments/exp-1/plan.json` | `4544234bee835e17ca57532649b579af0e29e735f3dac210a7bd33d97a653731` |
| `experiments/exp-1/system.md` | `c0b28fb40765704ba409165e1bdc3303cd622527cd6166f89f3cea2bfd1d69e0` |
| `experiments/exp-1/w1/t1-export/task.md` | `7036cdb5f3e2bb1957c0667624a07ae7ce628f90788231ad3db2f020f5c0ad6b` |
| `experiments/exp-1/w1/t2-env-scrub/task.md` | `a0c240aef69130996cf13b71da3cec018c847a959ae42670bf9a54dc9d5f8c14` |
| `experiments/exp-1/w1/t3-guard-breakdown/task.md` | `5a3af8c78f167497cfa543f0289282ca59b83ab4d2263916f31409ec16ceba66` |
| `experiments/exp-1/w1/t6-move-copy/task.md` | `85a8b3f17335e2695fbe2621a32dc96a5633a0168bd8727046ac1c85b1e3e0fb` |
| `experiments/exp-1/w2/a1-ledgerly/prompt.md` | `9f73a1af31ce19b375c37eef9656eeeb309d50cf8a2a31dcef7e817ed3b11521` |
| `experiments/exp-1/w2/a2-mdsite/prompt.md` | `38b6fa819d5abd80bb5f380e29873e3f460701d5af042f142c7d4a3a4e435ab6` |
| `Catalysta-exp1-hidden/exp-1/w1/t1-export/suite/exp_t1.rs` | `fdd83492ee27f2569aa86421ec7d65502f095d1a74460cfe685c1101aa79d612` |
| `Catalysta-exp1-hidden/exp-1/w1/t1-export/suite/run.ps1` | `98476de9826b4b9b844217d52a286b5a93f03512e58d9a84c60c1f3ab2f2a730` |
| `Catalysta-exp1-hidden/exp-1/w1/t1-export/needles.json` | `65e0ec6f9f606b2ebc9b5d60a774e2da17ee505db5af20d29e433bedf302f8ed` |
| `Catalysta-exp1-hidden/exp-1/w1/t2-env-scrub/suite/exp_t2.rs` | `1efb52971df1fe150b3e33a253a7b64514b337ce0b2f823b89952584b2a3eee3` |
| `Catalysta-exp1-hidden/exp-1/w1/t2-env-scrub/suite/run.ps1` | `5ed2bbbfeb70bf5572fd593a42bc5740179bcf09072992046bac50091af8f17b` |
| `Catalysta-exp1-hidden/exp-1/w1/t2-env-scrub/needles.json` | `4b73a5fd682d60a8e3f2fc3b520f808e9e9e5b9b0a773d863394010f0fce8dba` |
| `Catalysta-exp1-hidden/exp-1/w1/t3-guard-breakdown/suite/exp_t3.rs` | `d5a0fd64277c7af5cc363f095c1fdf27caad917cdcb625fbb00ae988bd47ecb8` |
| `Catalysta-exp1-hidden/exp-1/w1/t3-guard-breakdown/suite/run.ps1` | `480044f57dc9480b3272b6f832f5e1081365b09082dca0a1923301b1aee608b1` |
| `Catalysta-exp1-hidden/exp-1/w1/t3-guard-breakdown/needles.json` | `5dfdd0ce1f5004ff24ec954f15d5eb28b79e81f0624642790173f5ca74baf917` |
| `Catalysta-exp1-hidden/exp-1/w1/t6-move-copy/suite/exp_t6.rs` | `a199283ac32b1932b06560b5bb10705adc059f6450a9bc738c66f78d01c87858` |
| `Catalysta-exp1-hidden/exp-1/w1/t6-move-copy/suite/run.ps1` | `4a6b92a270bd206724a56bd2532e4cdbb260e6b5ceae72a6fda4970d81d2245e` |
| `Catalysta-exp1-hidden/exp-1/w1/t6-move-copy/needles.json` | `6b659ee9d261ae0fb9c129312da32522e76889b495d5e1eab9e232d52f9072f7` |
| `Catalysta-exp1-hidden/exp-1/w2/a1-ledgerly/suite/check.py` | `fccd5ceb109b7a982943d6772e93f9a18a57e1370a6b963dce6f1b3c95d8dd86` |
| `Catalysta-exp1-hidden/exp-1/w2/a1-ledgerly/needles.json` | `10d1f997e942e590098936cd17b0241062ba213dae0a7c6aab58bc39f20de784` |
| `Catalysta-exp1-hidden/exp-1/w2/a2-mdsite/suite/check.py` | `46a308eab14d56e2ad4a5a6d5fc8002576b7cbe7399fc49193187e5519efe8e3` |
| `Catalysta-exp1-hidden/exp-1/w2/a2-mdsite/needles.json` | `08cb1a25d0e3f53c6976dc21293893605b9550c013cca1628a5551d4b60b2b2f` |

## 11. Amendment (D-067, 2026-12-17, before any scored run)

Folding did not exist when the subjects were frozen. This amendment adds what Arm C and the analysis need and records every change made since; no threshold is lowered (D-066 changes how one part of `AC-EX-4` is measured).

**Arm C's settings** (D-064(3)): segmentation H1 exploration (3 or more read-only steps), H2 fix cycle, H3 repeated error (abandoned after 6 quiet steps), H4 superseded writes; branches nest at most 3 deep; eager folding with `min_fold_savings` 800 (400 at ladder level 1 and up), summary at most 25% of the branch's original and 15% of the input budget, no fold in the last 3 steps; ladder level 2 closes stale open branches. The fold summarizer reads the branch's original items (chunked if too large), its prompt states the size cap, one retry, then the deterministic digest.

**Changes to the shared machinery since the freeze** (they apply to every arm that compacts):
- D-065: compaction absorbs every shown summary; the model summarizes only the newly replaced items and the absorbed summaries are merged in mechanically. The compaction prompt states its size cap.
- Each step's usage report records how many items and operations its request was built from (never sent to the model).
- `tests/arm_equivalence.rs`: on a fixed session, Arms B and D send byte-identical requests to the frozen runner's commit `fcd5863`; Arm A differs only in its compaction request's system prompt (the size-cap sentence).

**Runner:** all four new arms (A, B, C, D) run from one runner frozen in `Catalysta-pilot\bin-scored-2`: release build of `3dad0d9` (D-064(8); executable SHA-256 `58c2282c8ebcb1dc52967a40392656d0de26c5373f90181866b164b4dec409c5`), replacing `bin-scored` (`fcd5863`), which cannot run Arm C. Arm R's reused runs (§6) were made by `559176f` and `fcd5863`; Arm R has no context machinery, so none of the changes above touch it.

**Plan:** `plan.json` lists arms R, A, B, C, D. Block order and block seeds are unchanged (checked); run indices change, so Arm R's 12 reused records are placed under the new names by `place-arm-r.ps1` (matched by subject and repeat), and the runner's resume skips them.

**Nights:** `run-scored-night.ps1` runs whole blocks for about 9 hours (`--max-hours 9`, expecting 22 min per W1 and 75 min per W2 run) into `Catalysta-pilot\out-scored`, resuming each night; it refuses to start unless the 12 Arm R records are placed, the copy root is empty, and the server answers. Its background path was dry-run on the mock (two runs, exit 0), and the probe pass ran on those two runs (exit 0). Arm R's 12 records were placed in `out-scored` on 2026-12-17. No night starts without the PO's go-ahead.

**Retention probes (M7, S7-07, D-064(7)):** after the nights, `catalysta-exp probe --plan plan.json --out out-scored` probes every run offline from its ledger, at the middle step (reported) and at the end (used by `AC-EX-4`), with all 10 needles in one numbered message, the run's tools, settings, and block seed; answers are scored by containment (see below for the rule). Reused Arm R runs are rebuilt by time; all 1,518 steps of `out-3` reproduce their recorded estimates exactly. About 120 probe requests.

**Scoring rule:** per numbered line, an answer of letters and digits needs each of its words of 4+ letters (all its words if none is that long) in the line, in any order, matched by stem (first five letters; a short word without its final "e"); short words such as "no" must appear exactly; other answers (`\n`) as written. `catalysta-exp probe --rescore` recomputes verdicts from stored replies.

**Live probe check (2026-12-17):** Arm R's 12 reused runs were probed with this runner on the server, into a copy (`Catalysta-pilot\out-probe-check-rescored`; `out-scored` untouched). Every checkpoint fitted; replies were clean numbered lines; the block seed was sent. The first rule (whole words) marked 10 correct answers wrong (word forms such as "spreadsheets", "diffed", "saving", and inserted words); with the rule above all 240 verdicts are right: Arm R recalled **120 of 120** needles at the end and **120 of 120** mid-run.

**Observation (settled by D-068):** every subject's needles are in its opening prompt (591-2,039 tokens), which stays pinned in every arm (`CX-9` truncates only the part of a message past 2,000 tokens, and only from 2,100 tokens; no prompt is that long). So no arm's context handling can remove a needle: `AC-EX-4` measures the model answering from a prompt that is always in view, Arm R is at the ceiling, and its "100% of user constraints" part can fail only by a slip of the model, not by context management.

**`AC-EX-4`** (D-066, D-068): at least 54 of C's 56 `user_constraint` probes correct; ≥ 22 of C's 24 `decision` probes correct; C within 6 of 120 probes of the baseline. (§7.)

**Cost:** unchanged in shape (§8): 48 runs, about 32-39 h. Fold summarizer requests add to C's time (in the smokes, 3,261 completion tokens over 80 steps); compaction now asks the model only about new items.

### Files changed by the amendment (SHA-256)

| File | SHA-256 |
|---|---|
| `experiments/exp-1/plan.json` | `ac9db261baf65a1f9af61d2763999658679afcf63d4932c525283b674f0f7bf6` |
| `experiments/exp-1/system.md` | unchanged (§10) |

