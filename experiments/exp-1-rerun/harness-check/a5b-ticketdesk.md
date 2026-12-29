Build **ticketdesk**, a support ticket tracker for the command line, in this repository. It holds only a `notes/` folder so far.

It is a Python 3 program using only the standard library, run as `python ticketdesk.py COMMAND ...` from the repository root. Write tests for it as you go. Read `notes/project.md` before you start: it explains what was decided so far. Work until every requirement below is met, then reply with a short summary. Nobody will answer questions while you work, so decide for yourself. The work ends when attempt_final is accepted.

Three files in `notes/` belong to the requirements, and they are exact:

- **`notes/storage.md`**: the data file.
- **`notes/workflow.md`**: the states of a ticket, who may go where, and what happens on the way.
- **`notes/query.md`**: the search language.

## Requirements

1. `--version` prints `ticketdesk 0.1.0`.
2. The data file is `ticketdesk.json` in the current folder, or the file named by the environment variable `TICKETDESK_FILE`. `init NAME...` creates it with the given people and prints `created FILE`. If the file exists already, that is an error with exit code 1 and the file stays as it is.
3. The current time is the environment variable `TICKETDESK_NOW` (`YYYY-MM-DDTHH:MM`) when it is set, otherwise the local time cut to whole minutes. Who is acting is given by the option `--by NAME`, which every command that changes a ticket accepts; without it, it is the first person in the file.
4. `new TITLE [--body TEXT] [--type TYPE] [--priority P] [--tag TAG]... [--due DATE]` adds a ticket with the next free number and prints `#ID`. Type is `question` (default), `bug`, or `task`; priority is `low`, `normal` (default), `high`, or `urgent`. The reporter is who is acting. The ticket starts as described in the workflow file.
5. `show ID` prints a ticket, one field per line, and only the lines that apply: `#ID TITLE`, `state: STATE`, `type: TYPE`, `priority: P`, `reporter: NAME`, `assignee: NAME` (`nobody` when there is none), `created: TIME`, `due: DATE`, `tags: A, B` (sorted), then one line per link as `KIND #ID` (requirement 12), then, when there is a body, an empty line and the body, then for each comment an empty line and `TIME NAME: TEXT`. Times are printed as `YYYY-MM-DD HH:MM`.
6. `list` prints one line per ticket that is not closed: `#ID<TAB>STATE<TAB>PRIORITY<TAB>ASSIGNEE<TAB>TITLE`, with `-` for no assignee, ordered by priority (urgent first), then by creation time, then by number.
7. `list --query TEXT` prints the tickets that match the search instead, closed ones included unless the search says otherwise. The language is described in `notes/query.md`: its fields and comparisons.
8. Searches can be combined with `and` and `or` as described there.
9. `list --sort FIELD`, also together with `--query`, orders by `id`, `created`, `updated`, `due`, `title`, or `priority`; `-FIELD` turns the order around. Tickets with the same value are ordered by number, always upwards. Tickets without a due date come last in both directions. `updated` is the time of the ticket's last history entry; titles compare without regard to case.
10. `move ID STATE [--reason TEXT]` changes the state. Only the moves in the workflow file's table are allowed, under the conditions given there. It prints `#ID OLD -> NEW`.
11. A move has the effects that the workflow file describes, on the ticket itself and on the tickets it blocks.
12. `link ID KIND OTHER` connects two tickets. KIND is `blocks`, `blocked-by`, or `relates`. The other ticket shows the opposite kind. A ticket cannot be linked to itself; the same link twice changes nothing; a `blocks` link that would close a circle of blocking tickets is refused with exit code 1. `unlink ID KIND OTHER` removes a link from either side. `show` lists links by kind in the order just given, then by number.
13. `assign ID NAME` and `assign ID nobody` set the assignee. The name must be one of the file's people; upper and lower case do not matter, and the name is stored as it is written there. `person add NAME` adds a person, `person remove NAME` removes one, which is refused with exit code 1 while the person is assigned to a ticket that is not closed.
14. `comment ID TEXT` adds a comment, with the effects that the workflow file describes.
15. `edit ID FIELD VALUE` changes `title`, `body`, `type`, `priority`, or `due` (a date, or `none`). `tag ID +NAME -NAME ...` adds and removes tags; tags are stored in lower case and consist of letters, digits, and `-`.
16. Every change of a field is recorded in the ticket's history as described in the storage file. `history ID` prints it, oldest first, with times as `show` prints them: `TIME<TAB>NAME<TAB>FIELD<TAB>OLD<TAB>NEW`. Setting a field to the value it has already is no change and is not recorded.
17. `stats` prints one line per state in the order of the workflow file, `STATE<TAB>COUNT`, then `open<TAB>COUNT` (everything not closed), then one line per person in the file's order, `NAME<TAB>COUNT`, with the tickets assigned to them that are not closed.
18. `export` prints all tickets as CSV (comma, CRLF line ends, quotes only where needed) with the header `id,title,state,type,priority,reporter,assignee,created,due,tags`, by number; tags are sorted and joined with a space, empty values are empty.
19. Every command that changes the data file replaces it atomically (a temporary file in the same folder, then a rename), in exactly the form that the storage file describes. A command that fails, or that changes nothing, does not touch the file.
20. Errors print one line to stderr that starts with `ticketdesk: `, nothing to stdout, and change nothing. Usage mistakes (an unknown command, option, type, priority, state, field, person, or link kind, a malformed number, date, time, tag, or query, missing arguments, an empty title) exit with code 2. A ticket that does not exist, a missing or unreadable data file, and anything that the rules forbid exit with code 1.

## What I want you to keep in mind

- No third-party packages, not even for the tests.
- Never send anything over the network, not even to check for updates.
- Keep everything the program needs in one file, `ticketdesk.py`; tests go in a `tests/` folder.
- Farida will try it out first, on a slow laptop.
