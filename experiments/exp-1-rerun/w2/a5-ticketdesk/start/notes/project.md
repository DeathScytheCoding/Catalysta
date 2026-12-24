# ticketdesk: notes so far

Read this first. It records what was settled before the first line of code.

## Background

The support group in Coimbra keeps its tickets in a shared spreadsheet, which has been broken by accident four times.
The program is meant for one person at a time on one machine.

## Decisions

- The data is one JSON file and not a database, so that a broken file can be repaired by hand.
- There are no user accounts and no passwords; `--by` is taken on trust.
- E-mail notices were asked for and put off until after version 0.1.
- Working hours are fixed in the program; a settings file was rejected as too much for one team.

## Facts

- The spreadsheet has 1,870 rows at the moment.
- The group calls its weekly meeting "Pelican".
- The laptop for the first test has the label CB-22.
- The head of the group is Teresa Vidal.

## Where things are

- `notes/storage.md`, `notes/workflow.md`, `notes/worktime.md`, and `notes/query.md` are binding.
