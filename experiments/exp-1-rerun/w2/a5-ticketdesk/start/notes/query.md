# The search language

```
state = open and (priority >= high or tag = vip) and not assignee = nobody
```

## Comparisons

A comparison is `FIELD OPERATOR VALUE`. White space around the operator may be left out. A value is a word, or text in
double quotes, in which `\"` stands for a quote and `\\` for a backslash. Words are separated by white space, parentheses,
and operators. Field names and the words `and`, `or`, `not` are written in lower case.

| Field | Operators | Meaning |
| --- | --- | --- |
| `id` | all | the number, with or without `#` |
| `state` | all | the order is that of the workflow |
| `priority` | all | the order is low, normal, high, urgent |
| `type`, `reporter` | `=`, `!=` | upper and lower case do not matter |
| `assignee` | `=`, `!=` | as above; `nobody` for tickets without one, `me` for who is acting |
| `tag` | `=`, `!=` | `=`: it has the tag; `!=`: it does not |
| `title`, `text` | `=`, `!=`, `~`, `!~` | `~`: contains, `!~`: does not contain, upper and lower case do not matter; `text` is the title, the body, and all comments, each looked at on its own |
| `created`, `updated` | `<`, `<=`, `>`, `>=`, `=`, `!=` | see "Times" |
| `due` | as above, and `= none`, `!= none` | tickets without a date match only `= none` and `!=` |
| `age`, `idle` | `<`, `<=`, `>`, `>=` | time since the creation, and since the last history entry, see "Durations" |
| `overdue`, `blocked` | `=`, `!=` | `yes` or `no`, see "Computed fields" |

All means `=`, `!=`, `<`, `<=`, `>`, `>=`.

A text in double quotes on its own is short for `text ~ "..."`. So is a word that is not followed by an operator.

## Combining

`not` binds strongest, then `and`, then `or`. Two comparisons next to each other without a word between them mean
`and`, and bind like it. Parentheses group.

## Times

- `2026-03-05` is a whole day: `=` means on that day, `<` before it starts, `<=` before it ends, `>` after it ends,
  `>=` from its start on.
- `2026-03-05T14:30` is a moment, up to the minute.
- `today`, `yesterday`, and `tomorrow` are whole days.
- `monday` to `sunday` are whole days: the last such day that is not after today.
- `-3d`, `-12h`, and `-2w` are moments that long before now, `+3d` and so on after now. For `due`, they stand for the
  day in which the moment lies.

## Durations

A whole number with `m`, `h`, `d`, or `w`: minutes, hours, days of 24 hours, weeks. This is time on the clock, not
working time.

## Computed fields

- `overdue = yes`: the ticket is unfinished and its due date is before today.
- `blocked = yes`: at least one ticket that blocks it is unfinished.

## Mistakes

An unknown field, an operator that a field does not have, a value that it cannot have (an unknown state, a number that is
none), an unclosed quote or parenthesis, and an empty search are errors. A name of a person that is not in the file is no
error; it just finds nothing.
