# The data file

One JSON object, written as UTF-8 with an indentation of 1 space, keys in the order given here, characters outside
ASCII as they are, and a line end after the last bracket.

```json
{
 "version": 1,
 "next": 3,
 "people": ["Farida", "Max"],
 "tickets": [],
 "undo": []
}
```

- `next` is the number that the next ticket gets, starting with 1.
- `people` are names as given, in the order in which they were added.
- `tickets` are ordered by number.
- `undo` belongs to the program; what it holds is up to you. A file without it is valid.

A ticket is an object with these keys, all of them always there:

| Key | Value |
| --- | --- |
| `id` | number |
| `title`, `body` | text; the body may be empty |
| `type`, `priority`, `state` | one of the known words |
| `reporter` | a name |
| `assignee` | a name or `null` |
| `created` | a time, `YYYY-MM-DDTHH:MM` |
| `due` | a date, `YYYY-MM-DD`, or `null` |
| `tags` | list of texts, sorted |
| `links` | list of `{"kind": KIND, "to": ID}`; both tickets of a link carry it, each with its own kind |
| `comments` | list of `{"at": TIME, "by": NAME, "text": TEXT}`, oldest first |
| `history` | list of `{"at": TIME, "by": NAME, "field": FIELD, "old": OLD, "new": NEW}`, oldest first |

## History

- A new ticket has one entry with the field `created`, `old` empty text, and `new` the title.
- `state`, `title`, `type`, `priority`, `assignee`, and `due` are recorded with their old and new values. Nobody and
  no date are recorded as `none`.
- A change of the body is recorded with empty texts for `old` and `new`.
- Tags are recorded as one entry with the field `tags`: all tags before and after, sorted and joined with a space.
- A link is recorded on both tickets with the field `link`, `old` empty, and `new` as `KIND #ID`; removing one swaps
  `old` and `new`.
- A comment is recorded with the field `comment`, `old` empty, and `new` the first 20 characters of its text.
- The reason of a move is recorded right after the move with the field `reason`, `old` empty, and `new` the text.
- When one command changes several fields, the entries stand in the order in which the changes happen. Changes that
  the workflow makes by itself are recorded under the name `workflow`.
