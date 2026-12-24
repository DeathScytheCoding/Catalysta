# The pipeline file

A pipeline file is UTF-8 text with one item per line.

```
# Nightly build
pipeline nightly

var target = release

machine anvil
  labels: linux, fast
  slots: 2

job build
  runs-on: linux
  takes: 4m30s
  variants: x86, arm

job test
  needs: build
  takes: 2m
```

- Empty lines, and lines whose first non-blank character is `#`, are comments.
- The first other line is `pipeline NAME`. NAME is the rest of the line.
- `var KEY = VALUE`, `machine NAME`, and `job NAME` start at the first column. The lines that belong to a machine
  or job, its settings, follow it, are indented by at least one space or tab, and have the form `KEY: VALUE`.
- Names of machines, jobs, labels, groups, and variants consist of letters, digits, `-`, `_`, and `.`. Variable
  keys consist of letters, digits, and `_`. Upper and lower case differ everywhere.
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
| `variants` | list of variants | none |
| `priority` | a whole number, may be negative | 0 |
| `retries` | how often it is tried again after a failure, 0 to 9 | 0 |
| `retry-wait` | duration to wait before trying again | 0s |
| `limit` | the longest time one attempt may take | none |
| `when` | `success`, `failure`, or `always` | `success` |
| `allow-failure` | `yes` or `no` | `no` |
| `group` | name of a group | none |

## Durations

A duration is a number of hours, minutes, and seconds in this order, each part at most once and at least one of
them: `1h30m`, `45s`, `2h5s`, `90m`. No part has a sign, a decimal, or a space. When printed, a duration uses the
largest parts it can and leaves out parts that are zero: `90m` is printed as `1h30m`, 60 seconds as `1m`, and no
time at all as `0s`.

## Variables

`${KEY}` in the value of a setting stands for the variable's value, and `$$` for a single `$`. Variables may be
defined anywhere in the file, also after their use. The value of a `var` line may use other variables; a variable
that uses itself, directly or through others, is a problem. If a key is defined twice, the later line counts.
Values are put in before lists are split, so a variable may hold several entries.

## Variants

A job with `variants: a, b` stands for the jobs `NAME[a]` and `NAME[b]`, in this order and in its place in the
file. In all settings of the job `${variant}` is the name of the variant; it wins over a variable of that name.

In `needs`, `NAME` means all variants of a job, and `NAME[a]` only one. A variant job that needs another variant job
through its plain name gets all of its variants, not only the one of the same name; `NAME[${variant}]` asks for that.

## Problems

Each problem is reported for one line. A line with several problems is reported once, with the first that applies
in this list:

1. `not understood`: a line that fits no form above, or a setting that belongs to nothing (also everything before
   the `pipeline` line, and a second `pipeline` line)
2. `duplicate machine NAME` or `duplicate job NAME`, at the later one
3. `unknown setting KEY`
4. `duplicate setting KEY`, at the later one
5. `unknown variable KEY`, also for a `$` that is followed by neither `$` nor `{KEY}` (then KEY is empty and the
   message is `unknown variable`)
6. `circular variable KEY`, at every `var` line in the circle
7. `bad value for KEY`: a setting's value that its table does not allow
8. `unknown job NAME`, at the `needs` line, for the first entry that names no job or variant
9. `circular needs`, at the `job` line of every job that needs itself, directly or through others
10. `missing takes`, at the `job` line
11. `no machine for LABEL`, at the `runs-on` line, when no machine of the file has the label

A file without a `pipeline` line has the problem `missing pipeline`, reported at line 1 before all others, and lines
are then read as if there were one. For jobs with variants, a line is reported once, for the first variant that has
the problem.

## Standard form

- `pipeline`, `var`, `machine`, and `job` lines have single spaces between their parts: `var KEY = VALUE`.
- Settings are indented by two spaces and written `KEY: VALUE`. They stand in the order of the tables above.
- Entries of lists are separated by `, `. Durations are written as they would be printed. Values that contain a `$`
  are kept as they are, apart from white space at their ends.
- One empty line stands before each `machine` and `job` line and before the first of several `var` lines in a row.
  There are no other empty lines, and none at the start or end of the file.
- Comment lines are kept, without white space at their ends. A comment directly above a `job`, `machine`, `var`, or
  `pipeline` line, or separated from it only by empty lines, belongs to that line: it starts at the first column and
  the empty line goes above it. A comment above a setting moves with that setting and is indented by two spaces. A
  comment after the last setting of a job or machine, if it is indented, stays at the end of that job or machine.
- `format` refuses a file that has a line which is `not understood`, an unknown or a duplicate setting, with exit
  code 1 and the message that `run` would give. Other problems do not matter to it.
