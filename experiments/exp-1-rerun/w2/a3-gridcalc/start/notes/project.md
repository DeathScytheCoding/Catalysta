# gridcalc: notes so far

Read this first. It records what was settled before the first line of code.

## Background

The program replaces a set of macros that the planning office in Tromsø has used since 2011. Their files are
small, rarely more than 300 cells, but people edit them by hand, so comments and the order of lines matter.

## Decisions

- Grid files are plain text and not JSON, because the office keeps them in a wiki that shows differences line by line.
- The calculation is written as a recursive descent parser; a table-driven parser was tried in the "Osprey"
  prototype and dropped.
- Decimal arithmetic is used in place of binary floating point, with 28 digits.
- There will be no macros and no plug-ins in version 0.1.

## Facts

- The largest file so far is called `harbour.grid`.
- The first training session is planned in room 4.17.
- The old macros are kept on a server named Fennel.
- The contact at the office is Solveig Aune.

## Where things are

- `notes/functions.md` is the function reference. The office has signed it off, so it is not up for discussion.
