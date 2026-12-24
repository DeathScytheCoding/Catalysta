# How a run unfolds

Time is counted in whole seconds from 0. At each moment, things happen in this order: attempts end; results are
settled and jobs that can no longer run are skipped; jobs start.

## Events

| Event | When | DETAIL |
| --- | --- | --- |
| `start` | an attempt starts | the machine; from the second attempt on, followed by ` (attempt N)` |
| `pass` | an attempt succeeds | |
| `fail` | an attempt fails | empty, or `limit` when it ran into its limit |
| `retry` | right after `fail`, when the job will be tried again | `at TIME`, the time from which it may start, as `HH:MM:SS` since the start |
| `skip` | a job will not run | the reason |

Without DETAIL the line ends after the third tab. Events of the same moment are printed in the order above ("end",
"skip", "start"). Ends are ordered by the job's place in the file, skips as well, and starts in the order in which
they are decided.

## Results

- A job has **passed** when an attempt succeeded, and **failed** when its last attempt failed.
- A failed job with `allow-failure: yes` counts for the jobs that need it as if it had passed. It still shows as
  failed.
- The run has **failed** when a job without `allow-failure` failed, otherwise it has passed. Skipped jobs do not
  matter for the result.
- The run is over when every job has passed, failed, or been skipped. Its duration is the time of the last event.
- After a failure, jobs that do not depend on the failed job go on as if nothing had happened.

## Conditions

A job is looked at when all its needs have ended or been skipped.

- `success`: it runs when every need passed (or failed with `allow-failure`). Otherwise it is skipped.
- `failure`: it runs when at least one job **that it depends on, directly or through others**, failed without
  `allow-failure`. Otherwise it is skipped. A `failure` job without needs is always skipped.
- `always`: it runs in any case.

A job that is skipped because of a need counts as *not passed* for the jobs that need it, so skips travel along the
`success` jobs. One exception: a skipped `failure` job counts as passed for the jobs that need it.

The reason of a skip is `needs NAME`, the first need in file order that did not pass, for a `success` job, and
`no failure` for a `failure` job. A job skipped at some moment can cause the next one to be skipped at the same
moment; these are printed in file order all the same.

## Machines

- A job without `runs-on` can run on every machine, one with `runs-on` on the machines with that label.
- It takes the first machine in file order that has a free slot.
- A slot is taken from the start of an attempt to its end. A job that waits for its next attempt holds no slot. A
  slot that becomes free can be used again at the same moment.

## Order

At each moment the jobs that could start are taken one after the other: first by `priority` (high to low), then by the
time since which they have been ready (earlier first), then by their place in the file. A job that finds no free slot
or whose group is busy is passed over, and the next one is tried. A job is ready from the moment all its needs have
ended or been skipped; a further attempt is ready from the time that its `retry` event named.

## Retries

After a failed attempt a job with retries left is tried again. The wait is `retry-wait` before the second attempt and
doubles with every further one: with `retry-wait: 10s` it is 10, 20, 40 seconds. A job that waits for its next attempt
has not ended.

## Limits

An attempt that would take longer than `limit` is stopped at the limit and has failed, whatever `--fail` says. An
attempt that takes exactly as long as the limit is not affected.

## Groups

Of the jobs with the same `group`, only one runs at a time. As with machines, the group is held from the start of an
attempt to its end, not while a job waits for its next attempt. The group is free again at the moment in which the
attempt ends.
