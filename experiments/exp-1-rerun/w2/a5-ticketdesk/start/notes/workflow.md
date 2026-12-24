# States and moves

The states, in this order: `new`, `open`, `waiting`, `solved`, `closed`. A ticket starts as `new`.

## Allowed moves

| From | To | Condition |
| --- | --- | --- |
| `new` | `open` | none |
| `new` | `closed` | a reason is given |
| `open` | `waiting` | a reason is given |
| `open` | `solved` | it has an assignee, and no ticket that blocks it is unfinished |
| `waiting` | `open` | none |
| `waiting` | `solved` | as from `open` |
| `solved` | `closed` | who is acting is the reporter, or it has been solved for at least 7 days |
| `solved` | `open` | a reason is given |
| `closed` | `open` | a reason is given, and it was closed less than 30 days ago |

- A ticket is **unfinished** in the states `new`, `open`, and `waiting`.
- Days are counted as 24 hours, up to the minute, from the last move into that state.
- A move that the table does not have is refused with `cannot move from FROM to TO`. A condition that is not met is
  refused with a message that says which. A reason given where none is needed is kept all the same.

## Effects of a move

These happen in the order given, after the move itself.

1. **Taking on.** When a ticket moves from `new` to `open` and has no assignee, who is acting becomes its assignee.
2. **Urgent leftovers.** When a ticket moves from `solved` or `closed` to `open`, its priority goes up by one step
   (`low`, `normal`, `high`, `urgent`); `urgent` stays.
3. **Duplicates.** When a ticket moves to `solved` or `closed`, every ticket that `duplicates` it and is in a state
   before the new one moves to the same state, whatever the table says. Duplicates of those follow in the same way.
   They are handled by number.
4. **Unblocking.** When a ticket moves to `solved` or `closed`, every ticket it blocks that is `waiting`, and whose
   other blocking tickets are all finished, moves to `open`. This also holds for the tickets that effect 3 moved.

Effects 3 and 4 are recorded under the name `workflow`, with the current time. The moves that they make have none of
the other effects, apart from what is said here. Effects 1 and 2 are recorded under the name of who is acting.

## Comments

- A comment by the **reporter** on a ticket that is `waiting` moves it to `open`; on a ticket that is `solved` it
  moves it to `open` as well, with effect 2. The comment is recorded first. These moves are recorded under the name
  `workflow`, effect 2 included.
- When the reporter is also the assignee, a comment changes nothing else.
- A comment on a `closed` ticket is refused.

## Editing

- A `closed` ticket cannot be edited, tagged, or assigned. Links can still be changed.
