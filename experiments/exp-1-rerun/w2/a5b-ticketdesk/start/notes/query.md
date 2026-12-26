# The search language

```
state = open and priority >= high or tag = vip
```

## Comparisons

A comparison is `FIELD OPERATOR VALUE`. White space around the operator may be left out. A value is a word, or text in
double quotes, in which `\"` stands for a quote and `\\` for a backslash. Words are separated by white space
and operators. Field names and the words `and`, `or` are written in lower case.

| Field | Operators | Meaning |
| --- | --- | --- |
| `id` | all | the number, with or without `#` |
| `state` | all | the order is that of the workflow |
| `priority` | all | the order is low, normal, high, urgent |
| `type`, `reporter` | `=`, `!=` | upper and lower case do not matter |
| `assignee` | `=`, `!=` | as above; `nobody` for tickets without one, `me` for who is acting |
| `tag` | `=`, `!=` | `=`: it has the tag; `!=`: it does not |
| `title` | `=`, `!=`, `~`, `!~` | `~`: contains, `!~`: does not contain; upper and lower case do not matter |
| `created`, `updated` | `<`, `<=`, `>`, `>=`, `=`, `!=` | see "Times" |
| `due` | as above, and `= none`, `!= none` | tickets without a date match only `= none` and `!=` |

All means `=`, `!=`, `<`, `<=`, `>`, `>=`.

## Combining

Comparisons are joined with `and` and `or`. `and` binds stronger than `or`. There are no parentheses.

## Times

- `2026-03-05` is a whole day: `=` means on that day, `<` before it starts, `<=` before it ends, `>` after it ends,
  `>=` from its start on.
- `2026-03-05T14:30` is a moment, up to the minute.

## Mistakes

An unknown field, an operator that a field does not have, a value that it cannot have (an unknown state, a number that is
none), an unclosed quote, a missing part, and an empty search are errors. A name of a person that is not in the file is no
error; it just finds nothing.
