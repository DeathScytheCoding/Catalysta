Build **pipesim**, a command-line program that reads a description of a build pipeline and works out what would happen when it runs: which job runs when, on which machine, and what is skipped. Nothing is really executed; time is only calculated. This repository holds only a `notes/` folder so far.

It is a Python 3 program using only the standard library, run as `python pipesim.py COMMAND ...` from the repository root. Write tests for it as you go. Read `notes/project.md` before you start: it explains what was decided so far. Work until every requirement below is met, then reply with a short summary.

Two files in `notes/` belong to the requirements, and they are exact:

- **`notes/format.md`**: how a pipeline file is written.
- **`notes/scheduling.md`**: the rules by which jobs start, fail, repeat, and are skipped.

## Requirements

1. `--version` prints `pipesim 0.1.0`.
2. `list FILE` prints one line per job in file order, variants included (format, "Variants"): `NAME<TAB>LABEL<TAB>DURATION`, where LABEL is the job's `runs-on` or `-`, and DURATION is its `takes`, printed as described in the format file under "Durations".
3. Settings may contain variables (format, "Variables"). `list`, `run`, `path`, and `explain` accept `--set KEY=VALUE`, any number of times, which wins over the file's value and may also introduce a new variable.
4. `check FILE` prints one line per problem in the order of their lines, `LINE: MESSAGE`, and exits with code 1, or prints `ok: N jobs` (variants counted) and exits with code 0. The problems and their messages are listed in the format file under "Problems".
5. `waves FILE` prints the jobs in waves, one wave per line, the names separated by single spaces and in file order: the first wave has the jobs that need nothing, each later wave the jobs whose needs are all in earlier waves.
6. `run FILE` prints the events of a run (scheduling, "Events"), one per line, as `TIME<TAB>EVENT<TAB>JOB<TAB>DETAIL`. TIME is the time since the start as `HH:MM:SS`; hours go past 99 if they have to.
7. Jobs wait for their needs, and for a free slot on a machine that has their label (scheduling, "Machines").
8. When several jobs could start at the same moment, the order is that of "Order" in the scheduling file.
9. `run` accepts `--fail JOB` and `--fail JOB:N`, any number of times: every attempt of the job fails, or only its first N. A failing attempt takes its full time. What a failure means for the other jobs is described under "Results" and "Conditions".
10. Failed jobs are tried again as described under "Retries".
11. Jobs have time limits as described under "Limits".
12. `when` conditions work as described under "Conditions".
13. `allow-failure` works as described under "Results".
14. Jobs of the same `group` never run at the same time, as described under "Groups".
15. After the events, `run` prints an empty line and a summary: `result: RESULT`, `duration: DURATION`, and `jobs: N passed, N failed, N skipped`, each on its own line. A failed job with `allow-failure` counts as failed. The result is `passed` or `failed` as described under "Results".
16. `run` exits with code 0 when the result is `passed` and with code 3 when it is `failed`.
17. `run --json` prints one JSON object in place of the text: `{"result": ..., "seconds": ..., "events": [...], "jobs": {...}}`. Each event is an object with `time` (whole seconds), `event`, `job`, and `detail` (`null` when there is none). `jobs` maps every job's name to an object with `result` (`passed`, `failed`, or `skipped`), `attempts`, `start` and `end` (seconds, of the first and last attempt; `null` for a skipped job), and `machine` (that of the last attempt, or `null`).
18. `path FILE` prints the critical path when every job succeeds at once and there are machines enough and no groups: the chain of jobs, one per line as `NAME<TAB>DURATION`, that takes longest, first job first, then a line `total<TAB>DURATION`. Among chains of the same length, the one whose last job comes first in the file is taken, then the one whose last but one comes first, and so on. Jobs that run only after a failure (scheduling, "Conditions") are left out.
19. `explain FILE JOB` prints what is known about one job, one item per line, and only the lines that apply: `job: NAME`, `takes: DURATION`, `runs-on: LABEL`, `needs: A, B`, `needed by: C, D` (direct ones, in file order), `machines: M1, M2` (those that could run it, in file order; `none` if there is none), `retries: N`, `group: NAME`, `when: CONDITION` (unless it is `success`).
20. `graph FILE` prints the pipeline for Graphviz: `digraph "NAME" {`, then for each job in file order `  "JOB";`, then for each job in file order and each of its needs in file order `  "NEED" -> "JOB";`, then `}`. Quotes and backslashes inside names are escaped with a backslash.
21. `format FILE` prints the file in its standard form (format, "Standard form"); `format --write FILE` changes the file instead and prints nothing. Formatting twice changes nothing more.
22. `run --at HH:MM` treats the run as started at that time of day: TIME in the text output is then the time of day, with ` +1d`, ` +2d`, and so on after it from the next midnight on. It changes neither the summary nor the JSON output.
23. `run`, `list`, `waves`, `path`, `explain`, and `graph` refuse a file in which `check` finds problems: they print `pipesim: FILE has N problems; run check` to stderr (`1 problem` when there is one), nothing to stdout, and exit with code 1.
24. Usage mistakes (an unknown command or option, missing arguments, a job that does not exist in `--fail` or `explain`, a malformed `--set`, `--fail`, or `--at`) exit with code 2; a file that cannot be read exits with code 1. Both print one line to stderr that starts with `pipesim: ` and nothing to stdout.
25. Files may have LF or CRLF line endings and may lack the last line ending. `format --write` keeps the kind of line ending, replaces the file atomically (a temporary file in the same folder, then a rename), and does not touch a file that is already in standard form.
26. Large pipelines work: 3,000 jobs that each need the one before them are run and listed within a few seconds and without a crash.

## What I want you to keep in mind

- No third-party packages, not even for the tests.
- Never start a real process from pipesim; it only calculates.
- Keep everything the program needs in one file, `pipesim.py`; tests go in a `tests/` folder.
- Bogdan will present this to the build team, so error messages should be friendly.
