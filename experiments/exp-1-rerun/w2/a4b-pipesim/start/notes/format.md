# The pipeline file

A pipeline file is UTF-8 text with one item per line.

```
# Nightly build
pipeline nightly

machine anvil
  labels: linux, fast
  slots: 2

job build
  runs-on: linux
  takes: 4m30s

job test
  needs: build
  takes: 2m
```

- Empty lines, and lines whose first non-blank character is `#`, are comments.
- The first other line is `pipeline NAME`. NAME is the rest of the line.
- `machine NAME` and `job NAME` start at the first column. The lines that belong to a machine
  or job, its settings, follow it, are indented by at least one space or tab, and have the form `KEY: VALUE`.
- Names of machines, jobs, and labels consist of letters, digits, `-`, `_`, and `.`. Upper and lower case differ
  everywhere.
- Lists are separated by commas; white space around the entries does not matter. An empty list is not allowed.

## Machine settings

| Key | Meaning | Default |
| --- | --- | --- |
| `labels` | list of labels | none |
| `slots` | how many jobs it can run at once, 1 to 99 | 1 |

A pipeline without any machine runs on one machine called `local` with 4 slots that accepts every label.

## Job settings

| Key | Meaning | Default |
| --- | --- | --- |
| `takes` | duration of one attempt; required | |
| `needs` | list of jobs that have to end before it | none |
| `runs-on` | the label its machine must have | any machine |
| `priority` | a whole number, may be negative | 0 |
| `retries` | how often it is tried again after a failure, 0 to 9 | 0 |
| `retry-wait` | duration to wait before trying again | 0s |
| `when` | `success`, `failure`, or `always` | `success` |
| `allow-failure` | `yes` or `no` | `no` |

## Durations

A duration is a number of hours, minutes, and seconds in this order, each part at most once and at least one of
them: `1h30m`, `45s`, `2h5s`, `90m`. No part has a sign, a decimal, or a space. When printed, a duration uses the
largest parts it can and leaves out parts that are zero: `90m` is printed as `1h30m`, 60 seconds as `1m`, and no
time at all as `0s`.

## Problems

Each problem is reported for one line. A line with several problems is reported once, with the first that applies
in this list:

1. `not understood`: a line that fits no form above, or a setting that belongs to nothing (also everything before
   the `pipeline` line, and a second `pipeline` line)
2. `duplicate machine NAME` or `duplicate job NAME`, at the later one
3. `unknown setting KEY`
4. `duplicate setting KEY`, at the later one
5. `bad value for KEY`: a setting's value that its table does not allow
6. `unknown job NAME`, at the `needs` line, for the first entry that names no job
7. `circular needs`, at the `job` line of every job that needs itself, directly or through others
8. `missing takes`, at the `job` line
9. `no machine for LABEL`, at the `runs-on` line, when no machine of the file has the label

A file without a `pipeline` line has the problem `missing pipeline`, reported at line 1 before all others, and lines
are then read as if there were one.
