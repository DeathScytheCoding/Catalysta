# Working time

## Hours

- Monday to Thursday from 08:30 to 17:00, Friday from 08:30 to 15:00. There is no lunch break.
- No work on Saturdays and Sundays, on January 1, May 1, December 24 to 26, and December 31.
- On the last working day before one of these six days, work ends at 13:00. The last working day is found by going
  back over weekends and other free days: for a free Monday it is the Friday before.

Working time between two moments is the sum of the minutes in which there is work. When the second moment is earlier
than the first, it is zero.

## Limits

| Priority | First answer | Solution |
| --- | --- | --- |
| `urgent` | 1 hour | 8 hours |
| `high` | 4 hours | 24 hours |
| `normal` | 8 hours | 60 hours |
| `low` | 24 hours | none |

All of them are working time. The priority that the ticket has now decides.

- The **first answer** is the first comment by somebody other than the reporter. It counts from the creation of the
  ticket.
- The **solution** is the move to `solved` or `closed` that finished the ticket, as long as it is in one of these states.
  Going on from `solved` to `closed` does not count again; after a reopening, the next such move counts. The time runs
  from the creation as well, but the time that the ticket spent in the state `waiting` is left out.

## Status

- `met after HhMMm`: it was reached in time; the working time it took.
- `missed by HhMMm`: more working time went by than allowed, whether it was reached afterwards or not. Reached: the
  time it took too long. Not reached: the time up to now.
- `HhMMm left`: not reached yet, and there is time left (or exactly none).
- `no limit`: for the solution of a `low` ticket.
- A ticket that is `solved` or `closed` without an answer has the status `not needed` for the first answer.
