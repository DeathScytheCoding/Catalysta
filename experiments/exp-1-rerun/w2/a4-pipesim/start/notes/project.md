# pipesim: notes so far

Read this first. It records what was settled before the first line of code.

## Background

The build team at the Gdynia site wants to try out changes to its pipelines without waiting an hour for each.
Their real server is a product called Marlin; pipesim copies its rules, not its file format.

## Decisions

- The file format is our own and not YAML, because two earlier tools were broken by YAML's `no` and `on`.
- The simulation jumps from event to event; a version that counted every second was too slow for week-long runs.
- Random failures were discussed and rejected: the same input always gives the same output.
- The machine called `local` got its 4 slots from the laptops of the team.

## Facts

- The largest pipeline of the team has 412 jobs.
- The first user will be Iwona from the release group.
- The team's test pipeline is called `cormorant`.
- The presentation is in week 23.

## Where things are

- `notes/format.md` and `notes/scheduling.md` are binding. If they and the requirements seem to differ, the
  requirements count.
