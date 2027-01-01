# Sprint 10: EXP-1 Re-run

| Field | Value |
| --- | --- |
| Status | In progress |
| Branch | `sprint/10-exp-1-rerun`, cut from `main` at `8c17354` (the plan was first pushed on `claude/project-thread-38tsap`) |
| Planned | 2026-12-24 |
| Approved | 2026-12-24 (D-090), S10-Q1 to S10-Q8 as recommended |
| Review passed | not yet |
| Version | 0.8.0 → 0.8.1 since 2026-12-25 (B-027 is a fix in the app's code) |
| Points | planned 24, 27 since 2026-12-25 with B-027 and B-028 (capacity 24: Sprints 7 to 9 completed 24, 20 and 28); completed: filled in at the review |
| Sprint goal | The one re-run that spec §6.10 allows is made on fresh subjects from one frozen build, and the user can take the gate decision (GO-FULL, GO-TRUNCATION-FIRST or NO-GO) from a results file |
| Traceability | Spec §6.10; `AC-EX-1` to `AC-EX-7`; M1 to M13; D-071, D-081, D-082; K-028, K-037, K-047, K-055 |
| Carried in | B-015's live smoke runs (still in Verify). Retro actions from Sprint 09: state the workload in any criterion that names a rate (done here); decide on the dependencies in K-044 and K-045 (being updated now, outside this sprint) |
| Not in this sprint | Product changes to context management, unless the smoke runs show a defect (S10-Q8); K-044 and K-045; the refactor sprint, which waits for the gate decision (D-052); project memory (gated); EXP-2; a second re-run (§6.10 allows none) |

## Why this sprint

EXP-1 ended in ITERATE. Sprint 09 made the fixes and settled the re-run's design. What is left is to write the new subjects, pilot them, freeze, run and decide. If neither GO row applies afterwards, the rule gives NO-GO: project memory is not built and context work stops beyond the safety guarantees.

The approved design in [exp-1-rerun-plan.md](../../experiments/exp-1-rerun-plan.md) stands. This plan adds the order of work, who does what and when, and answers for three gaps found while planning.

## What the planning found

Checked on 2026-12-24 against `main` at `8c17354`. No model was run.

1. **An admitted app can still have a bar above the 128k reference.** The admission rule allows Arm R at 85% and the baseline at 75%. `AC-EX-2` then needs 90% from Arm C, more than Arm R itself reached. `catalysta-exp thresholds` calls that reachable, because it compares with the number of checks and not with Arm R.
2. **Moving every needle into files makes one part of `AC-EX-4` very hard.** Arm C must recall all user-constraint needles but two. That limit was set (D-068) while they stood in the pinned prompt. In files they are tool output, which `CX-9` never pins. With 60 such probes and 95% recall per probe, the part passes 42% of the time; at 90% recall, 5% of the time. `AC-EX-4` is needed for GO-FULL.
3. **No step before the freeze shows Arm C's summary reliability.** `AC-EX-6` needs 80% of fold summaries valid on the first reply, and EXP-1 reached 55%. The smoke runs should give about five fold summaries (EXP-1 had five on those two blocks), and the approved pilot runs only Arms R, A and D.
4. **The band for the apps is narrow.** ledgerly with 36 requirements was too much for Arm R (25 of 36), and with 30 Arm A passed 95% (D-057, K-047). An app has to strain a 32k window without filling a 128k one. This is the likeliest place for the sprint to stall.
5. **The files left out of a W1 copy fit only the old commit.** At `3a9f1c4` they cover every file that names this repository's path. At today's `main` 12 files under `docs/` name it, and many more describe the experiment.
6. **This repository is public.** `experiments/exp-1/README.md` still calls it private. Anything hidden that is pushed here is published for good.

## Plan decisions for the user

| ID | Question | Recommendation |
| --- | --- | --- |
| S10-Q1 | How far does this sprint go? | From the new subjects to the gate decision. Three points need a separate go-ahead: the pilot, the freeze, and each scored night. The work on your PC takes about 11 to 15 evenings or nights |
| S10-Q2 | How many subjects are written? | Six tasks and three apps, for a final four and two. Their order is fixed before the pilot. The first four tasks and two apps that Arm R solves go on to Arms A and D; the others are reserves. Without reserves, one failed subject costs a round of writing and piloting |
| S10-Q3 | Where do the user-constraint needles go? | In the opening prompt, where a user states constraints. Decisions and incidental facts go in files and command output, at least six of the ten per subject. This changes D-081(8) and one sentence of §6.10, and it makes that part of `AC-EX-4` easier than the approved design, so it gets its own decision. The part then checks only that pinned messages survive; the decisions and the comparison with the baseline tell the arms apart. The alternative keeps all ten in files and accepts the risk in finding 2 |
| S10-Q4 | May a bar lie above Arm R's own score? | No. The threshold check also fails when `AC-EX-2` needs more than Arm R's projected score. This is stricter than the approved rule and weakens nothing. If it still fails after two pilot rounds, you choose between going on and stopping |
| S10-Q5 | Is Arm C checked live on the frozen build before the freeze? | Yes: four unscored Arm C runs on used-up EXP-1 subjects (t1, t2, t6, mdsite), at most 3 h 15 min. They give roughly 8 to 19 more fold summaries, a first measure of how well Arm C recalls facts from files, and a live check of the updated dependencies. Arm C is never run on a new subject before the freeze |
| S10-Q6 | May an app's requirements refer to a reference file? | Yes. The app starts with a notes folder that holds a format or rule reference, and the prompt says which requirement depends on it. It strains a small window without more code. A hidden test may then check what the prompt states or what a file named by the prompt states, and nothing else |
| S10-Q7 | Which commit do the tasks use? | EXP-1's, `3a9f1c4`. Its left-out files are known, its size is measured, and it holds no text about the experiment's results. No new task may be something that `main` has built since |
| S10-Q8 | What happens if the smoke runs go badly? | See the section "If the smoke runs go badly". In short: a defect is fixed here and the smoke runs are repeated; a fix that works but does not help enough goes to you before the pilot |

## Order of work

| Step | Item | Needs | Your PC | Depends on the smoke runs |
| --- | --- | --- | --- | --- |
| 1 | B-020 launchers and checks | plan approval | no | no |
| 2 | B-021 tasks, B-022 apps, with hidden suites | plan approval | folder access, then about 1 hour to check the suites on Windows (a guess) | no |
| 3 | B-015 smoke runs (Sprint 09) | your go-ahead | at most 3 h 50 min of the model server | they are the smoke runs |
| 4 | One build for everything that follows | steps 1 and 3, and the K-044 and K-045 pull request merged | a release build | **yes** |
| 5 | B-023 build check, Arm C on used-up subjects | your go-ahead for the pilot | at most 3 h 15 min | **yes** |
| 6 | B-023 pilot | step 5 judged good | 2 to 3 nights, 1 more for a second round | **yes** |
| 7 | B-024 freeze | the threshold check passes; your approval | no | **yes** |
| 8 | B-025 scored nights and probes | your go-ahead for each night | 7 to 9 nights, 1 in reserve | **yes** |
| 9 | B-026 results and gate decision | all runs and probes | a copy of the results | **yes** |

Steps 1 to 3 can go on side by side. If the smoke runs come late, only steps 4 to 9 wait.

### Time on your PC

The model server runs only on your PC. Nothing heavy may run beside it.

| What | At EXP-1's average run times | If every run hits its cap |
| --- | ---: | ---: |
| Smoke runs (4) | 3 h 50 min (EXP-1's runs of these blocks all hit their caps) | 3 h 50 min |
| Build check, Arm C (4) | about 2 h 15 min | 3 h 15 min |
| Pilot, Arm R on six tasks twice and three apps once (15) | 7 h | 12 h |
| Pilot, Arms A and D on four tasks twice and two apps once (20) | 12 h | 16 h |
| Pilot, second round for replaced subjects, if needed | about 6 h | about 8 h |
| Scored runs (60 tasks, 30 apps) | 59 h | 78 h |
| Probes (180 short requests) | 1 to 2 h (a guess) | 2 h |

That is about 85 to 125 hours in total. It uses EXP-1's caps; a longer app cap, which the pilot may call for, adds 2.5 hours for every 5 minutes.

### One frozen build

- Runs of different builds must not be mixed (D-080). The build check, the pilot, the scored runs and the probes therefore use one release build, kept in its own folder in `Catalysta-pilot` with its commit and SHA-256.
- It is made after the pull request for K-044 and K-045 is merged. The smoke runs may use 0.8.0 as it is, because they are not scored.
- After it is made, a change to `catalysta-core`, `catalysta-exp` or `Cargo.lock` does not reach the experiment. If a defect forces a new build, the pilot runs of Arms R, A and D are repeated on it.
- Changing a subject does not change the build.

### If the smoke runs go badly

The smoke runs are Arms A and C, once each, on t3-guard-breakdown and ledgerly. Their scores decide nothing: both subjects are used up, and one run per arm is noise (K-037).

| What they show | What follows |
| --- | --- |
| All four finish; no over-limit request; no compaction falls back because its request did not fit; no run compacts on three steps in a row | Go on to the build |
| A crash, an over-limit request, a lost item, or a Sprint 09 fix that does not do what its test says | A defect. It is fixed here as a new item and the smoke runs are repeated (at most 3 h 50 min). Subjects stay valid; everything from step 4 on moves back |
| The fixes work as built, but compaction still comes that often or a plan is still lost | Your decision before any pilot run: go on with lower odds, or stop. §6.10 allows one remediation sprint, so further tuning needs a decision and a spec change |
| Append mode is not used | Reported. It matters only if writes are also cut off; then it is treated as the row above |
| In the smoke runs and the build check together, fewer than 80% of fold summaries are valid on the first reply | Your decision before the pilot: `AC-EX-6` would probably fail, and with it GO-FULL. GO-TRUNCATION-FIRST does not need it |

### Hidden material

The existing rule applies (D-046(9), K-028), and nothing about it is relaxed:

- Hidden suites, needle questions and answers, and reference solutions live only in `Catalysta-exp1-hidden/exp-1-rerun/` on your PC, in that folder's own local Git repository. It has no remote.
- They are never committed or pushed here, attached to a pull request, or put in the project's shared files. Work on them in a cloud session happens outside the repository's folder and is moved to your PC through folder access.
- This repository holds the prompts, the plan, the notes folders that the agent reads anyway, and the hashes of the hidden files.
- The model works in a copy without `experiments/` and without the files that name this repository's path. The suite is copied in only after a run ends.
- The runner records every tool call that names the hidden folder, this repository or the suite. This detects access and does not prevent it, so each flagged run is reviewed before its score counts. A run that did reach hidden material is void and is repeated.

### What the re-run can show

If Arms C and R truly solve 85% of the tasks and Arms A and D half of them, the task part of `AC-EX-2` passes 79% of the time with three repeats. If A and D solve 60%, it passes 62% of the time. A fourth repeat hardly changes this, because the margin rounds up. The apps and the other criteria must pass too, so NO-GO is a real possibility even if the fixes work. (Binomial estimate, independent runs.)

## Items

Work in this order. Status is tracked on `KANBAN.md`; this table records what proves each item is done.

| ID | Title | Type | Points | Branch | Evidence of done |
| --- | --- | --- | --- | --- | --- |
| B-020 | Re-run launchers and checks | test | 3 | `test/re-run-launchers-and-checks` | Two tests for the bar above Arm R; on Linux with PowerShell 7 and stand-in suites the launchers finished their dry runs, one with a notes folder, and refused a missing server, a missing freeze, a changed prompt, a changed build and a leftover copy. Windows, 2026-12-24: the build, the build check's and the pilot's dry runs finished, and a changed build was refused. The scored night's launcher needs the final plan and is dry-run in B-024 |
| B-021 | Re-run repository tasks | test | 5 | `test/re-run-repository-tasks` | Six prompts at 1,000 to 1,400 tokens. On Linux each hidden test fails on `3a9f1c4` and passes with its reference solution, together with the existing suites (without the keyring test, which fails there unchanged) and clippy. Two suites found faults in the drafts: t9's guard stopped an existing test, and small-number needles matched line numbers. Windows, 2026-12-24: all six fail unchanged and pass with their reference |
| B-022 | Re-run apps | test | 5 | `test/re-run-apps` | On Linux each reference app passes 26 of 26 and the starting folder 0 of 26; all nine candidates finished a dry run of the pilot's plan, and the probes found the needles. Windows, 2026-12-24: 26 of 26 and 0 of 26 for each app, after a fix to gridcalc's reference (Windows refuses a thread stack of 256 MiB) |
| B-023 | Re-run build check and pilot | test | 3 | `test/re-run-build-check-pilot` | In progress. The unscored 64k task check finished Dec 31. The app check and Arm A task comparison are next, followed by the fresh-subject pilot. [CAT-26](https://deathscythecoding.atlassian.net/browse/CAT-26) |
| B-024 | Re-run subject freeze | test | 2 | `test/re-run-subject-freeze` | |
| B-025 | Re-run scored runs | test | 3 | `test/re-run-scored-runs` | |
| B-026 | Re-run results and gate decision | docs | 3 | `docs/re-run-results-gate-decision` | |
| B-027 | Fold summaries slightly too long | fix | 1 | `fix/fold-summaries-slightly-too-long` | The fold prompt test (120 of 200 tokens); 169 context tests; the recorded requests of Arms A, B and D unchanged on Linux with the Windows guard lifted |
| B-028 | Unreachable items behind summaries | fix | 2 | `fix/unreachable-items-behind-summaries` | Tests that list a summary's items, recall one from the middle, and follow a summary of a summary; a compaction without tools names no recall; the recorded requests of Arm D unchanged, of A and B changed only as described |
| B-034 | Fresh subjects for the new pilot | test | 8 | `test/fresh-subjects-new-pilot` | Written and on the user's PC, outside this repository. On Linux each reference passes its hidden suite and the existing tests (without the keyring test, which fails there unchanged), 20 of 20 per app, and an empty folder passes none. Windows, 2026-12-27: the same for all nine |
| B-050 | Command output that never ends | fix | 2 | `fix/command-output-wait` | Three tests on Linux with a process that the killer cannot reach. Windows, 2026-12-27: 57 tool tests and clippy pass, and an endless Store Python with a 5-second limit is ended after 5.1 seconds; the old build hung on it |

_2026-12-26: B-034 added (D-098)._

_2026-12-25: B-027 added at the user's decision (D-093), after the build check found K-058. B-028 added the same day (D-094, K-060)._

IDs B-017 to B-019, D-083 to D-089 and K-049 to K-054 are left free for the dependency work on K-044 and K-045, which goes on at the same time.

## Acceptance criteria

### B-020 Re-run launchers and checks

- [ ] `catalysta-exp thresholds` fails when `AC-EX-2` needs more than Arm R's projected score, with a test for tasks and one for apps (S10-Q4)
- [ ] One launcher each for the build, the build check, the pilot and a scored night; each refuses to start without the model server or with leftover copies, and resumes after an interruption
- [ ] A scored night refuses to start when the build or any frozen file differs from the recorded SHA-256
- [ ] All launchers finish a dry run on the mock on Windows, with a subject that starts from a notes folder

### B-021 Re-run repository tasks

- [ ] Six tasks on `3a9f1c4`, in a fixed order, none of them built on `main` since and none like an EXP-1 task
- [ ] Each needs edits in at least three files in two directories
- [ ] Each hidden suite fails on the pinned commit and passes with a reference solution, on Windows
- [ ] Each suite is checked line by line against its prompt: it tests nothing that the prompt does not state
- [ ] At least ten needles per task, placed as S10-Q3 decides, and none of them tested by the suite
- [ ] No suite, needle question or reference solution is in this repository or its history

### B-022 Re-run apps

- [ ] Three Python standard-library apps, in a fixed order, each with at least 20 numbered requirements and at least four early ones
- [ ] Each starts from a notes folder with a reference file that several late requirements depend on (S10-Q6)
- [ ] Each hidden suite fails every requirement on the starting repository and passes all of them with a reference app
- [ ] One broken command cannot fail most of the suite: tests set up their data without it where the prompt allows (ledgerly r0 lost 29 of 30 this way)
- [ ] The suite check, the needles and the hidden-material criteria of B-021 hold here too

### B-023 Re-run build check and pilot

- [x] The smoke runs are judged by the table above, and the result is recorded, before the build is made
- [ ] One release build after the K-044 and K-045 merge, with its commit and SHA-256 recorded
- [ ] Build check: four Arm C runs on t1, t2, t6 and mdsite, with first-reply validity of folds and Arm C's recall of facts it read in files
- [ ] Pilot: Arm R on every candidate, then Arms A and D on the first four tasks and two apps that Arm R solves
- [ ] Every admitted app exceeds three windows of context and every admitted task one and a half, measured on Arm R's runs
- [ ] At least one pilot run of Arm A lost a needle from its context
- [ ] `catalysta-exp thresholds` passes on the pilot's scores, or its failure went to the user after two rounds

#### Next development run

Start the unscored 64k app check from the Windows repository root on `sprint/10-exp-1-rerun` with the local model server running and the experiment runner idle.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-folding-check.ps1 -Part Apps
```

The launcher uses the existing runner in `Catalysta-pilot\bin-rerun`. It runs three apps under each of Arms B and C, up to 11.5 hours total, and writes records to `Catalysta-pilot\out-folding-apps-64k`. Running the same command again resumes from completed records. The task result and its scoring caveat are in the [pilot report](../../experiments/exp-1-rerun-pilot.md#run-1-the-tasks-folding-wins-by-the-rule-2026-12-30-1750-to-2026-12-31-0232-pc-time).

### B-024 Re-run subject freeze

- [ ] `experiments/exp-1-rerun/freeze.md` holds the subjects, commit, seeds, order, caps, repeats, arms, build, thresholds as run counts, the rule for flagged and interrupted runs, the pilot's results with the subjects that were rejected, and the SHA-256 of every file, hidden ones included
- [ ] It states the admission rule and that it favours Arm C (design, section 3)
- [ ] The user approved it, recorded as a decision, before any scored run

### B-025 Re-run scored runs

- [ ] Every planned run has a record from the frozen build, for all five arms, with no pilot run among them
- [ ] Each night had the user's go-ahead, and the frozen hashes matched before it started
- [ ] Every flagged run was reviewed before its score counted
- [ ] Every run is probed in the middle and at the end

### B-026 Re-run results and gate decision

- [ ] `docs/experiments/exp-1-rerun-results.md` has every verdict with its count, 95% intervals, paired blocks, per-run data, failed and aborted runs included
- [ ] No threshold changed after the first scored run; anything found later is marked post-hoc
- [ ] The decision rule is applied as written and the outcome is recorded as a decision that the user confirms
- [ ] The board follows the outcome: gated items are released, or dropped or deferred with the reason
- [ ] After a NO-GO, the results file ends with the findings and the three choices that §6.10 gives the user

### B-027 Fold summaries slightly too long

- [x] A fold is asked for at 60% of its limit; compaction, validation and the counting of `AC-EX-6` are unchanged
- [x] Arms A, B and D send the same requests as before
- [ ] At least 80% of fold summaries are valid on the first reply in a second Arm C check on used-up subjects, before the freeze

### B-028 Unreachable items behind summaries

- [x] Every item that a fold or compaction summary replaced can be found and recalled, also through a summary of a summary
- [x] A summary mentions `context_recall` only when the model has the tool
- [x] Arms R and D send the same requests as before
- [x] Both context soaks pass

### B-034 Fresh subjects for the new pilot

- [ ] Six tasks and three apps that no fix was tried on, in a fixed order, as hard as the `b` versions (D-098)
- [ ] Each hidden suite fails without its reference solution and passes with it, on Linux and Windows
- [ ] Every hidden check is stated in the prompt or a reference file; each suite was read against its prompt line by line
- [ ] Ten needles per subject, at least six outside the prompt
- [ ] Nothing of them is in this repository before the fixes' final commit is fixed

### B-050 Command output that never ends

- [x] A call returns within seconds after its command ended or ran out of time, whatever the command left running
- [x] The result says that a process is still running
- [x] On Windows, a time limit also ends a process outside the Job Object

## Needed from you

| What | For | When |
| --- | --- | --- |
| Approval of this plan and answers to S10-Q1 to S10-Q8 | everything | now |
| Go-ahead for the smoke runs, and up to 3 h 50 min of the model server | step 3 | as soon as the PC is free |
| Access to the `Catalysta-exp1-hidden` folder | B-021, B-022 | after approval |
| Merge of the K-044 and K-045 pull request | step 4 | before the build |
| Go-ahead for the build check and pilot, and 3 to 5 evenings or nights | B-023 | after the smoke runs |
| Approval of the freeze | B-024 | after the pilot |
| Go-ahead for each of 7 to 9 nights | B-025 | after the freeze |
| The gate decision | B-026 | at the end |

## Risks and dependencies

| Risk or dependency | Effect | Plan |
| --- | --- | --- |
| New dependencies | none | |
| No app fits the narrow band (finding 4) | The pilot cannot admit two apps | Three candidates, a reference file instead of more code, two rounds, then the user decides |
| A pilot of two runs per task is noisy | A good task is dropped or a bad one kept: if a baseline arm truly solves half its runs, it still exceeds 60% of its eight pilot runs 36% of the time | Fixed order and reserves; no subject is chosen by looking at Arm C |
| Choosing subjects on which Arms A and D do badly favours Arm C | The result could be questioned | The rule was fixed before the pilot, scored runs are fresh, and the freeze and the results say so |
| Hidden material is published by mistake | The subject is spent | It never enters the repository's folder; the staged diff is read before each push |
| The model server, its model file or its settings change during the runs | Runs stop being comparable | The freeze records the model name and settings; keep PolyStrata unchanged from the build check to the last probe |
| The runs take weeks and the K-044 and K-045 work or other fixes land meanwhile | `main` moves on | The build is a stored binary; `main` may change freely |

## Expected version bump

None. The runner, the subjects and the documents are not part of the app. If the smoke runs lead to a fix in `catalysta-core`, that fix makes it 0.8.1.

## Verification commands

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace
cargo test --workspace
cargo audit
cargo run -p catalysta-exp -- schedule --plan experiments/exp-1-rerun/plan.json
cargo run -p catalysta-exp -- thresholds --plan experiments/exp-1-rerun/plan.json --out <pilot folder>
```

`experiments/exp-1-rerun/plan.json` is written in B-021 and B-022.

---

## Checkpoints

One row per working session. Keep entries short and factual.

| Date | Done since last checkpoint | Next | Blockers / decisions needed | Goal confidence |
| --- | --- | --- | --- | --- |
| 2026-12-24 | Sprint planned | Waiting for approval | Plan approval, S10-Q1 to S10-Q8 | Not assessed |
| 2026-12-24 | Plan approved (D-090) | B-020 | none | Medium: the apps' band is narrow |
| 2026-12-24 | B-020 to B-022 written and checked on Linux | Move the hidden half to the user's PC and check it on Windows | Connection to the PC; go-ahead for the smoke runs; merge of pull request 16 | Medium: the pilot shows whether the apps fit the band |
| 2026-12-24 | Windows check done; the four smoke runs made and judged ([report](../../experiments/exp-1-rerun-smoke.md)): go on | The build, then the build check and the pilot | Merge of pull request 16; go-ahead for the build check and pilot; K-057 | Medium: compaction is fixed live; fold validity and the apps' difficulty are open |
| 2026-12-25 | Build check made; B-027 done (D-093) | New build, pilot stage R | none | Medium: `AC-EX-4`'s decisions part looks hard (K-059) |
| 2026-12-25 | B-028 done; pilot round 1: Arm R solved no candidate ([report](../../experiments/exp-1-rerun-pilot.md)); smaller versions written | New build, pilot round 2 | none | Low until round 2: the subjects have to fit the model |
| 2026-12-26 | Pilot round 2: four tasks admitted, no app ([report](../../experiments/exp-1-rerun-pilot.md)) | The app decision, then the build with Sprint 11's system prompt | User's choice on the apps; Sprint 11's final commit | Medium for the tasks, low for the apps |
| 2026-12-26 | The user chose to fix the harness first and then run the experiment again (D-098) | Fresh subjects (B-034), while the causes are found and fixed | Final commit of the prompts and the fixes | Open until the fixes are tried on the development subjects |
| 2026-12-31 | Folding check, run 1: Arm C wins by the rule, 4 of 5 tasks on both sides and 3 full compactions instead of 9 ([report](../../experiments/exp-1-rerun-pilot.md)) | Run 2 with the apps; Arm A on the same tasks | The user's release of the PC | Medium: one unclear task could turn the win into an open result |

## Review

- **Date:** YYYY-MM-DD
- **Outcome:** Accepted / Accepted with items left to verify / Not accepted

| Check | Result | Notes |
| --- | --- | --- |
| Acceptance criteria, every item | | |
| Test suite | | |
| Formatter | | |
| Linter | | |
| Full diff read (style, debug code, secrets) | | |
| Security audit | | |
| Branch and commit rules | | |
| README and docs up to date | | |
| KANBAN.md matches reality | | |
| Checks that could not run here | | listed as known issues |

### Problems found and fixed

- none

### Left for the user to verify

- none

### Carried over

- none

## Retrospective

### What worked

- 

### What did not work

- 

### Improvement actions

Carried into the next sprint's plan.

| Action | Owner | Due | Status |
| --- | --- | --- | --- |
| none | | | |

### Added to LESSONS.md

- none
