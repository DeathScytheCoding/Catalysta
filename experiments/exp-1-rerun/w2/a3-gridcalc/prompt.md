Build **gridcalc**, a spreadsheet calculator for the command line, in this repository. It holds only a `notes/` folder so far.

It is a Python 3 program using only the standard library, run as `python gridcalc.py COMMAND ...` from the repository root. Write tests for it as you go. Read `notes/project.md` before you start: it explains what was decided so far. Work until every requirement below is met, then reply with a short summary.

## Grid files

A grid file is UTF-8 text. Blank lines and lines whose first character is `#` are comments. `[NAME]` starts a sheet; a file has at least one, and cells belong to the sheet above them. Sheet names are letters, digits, and `_`. Every other line is `CELL = CONTENT`, for example `B2 = 12.5`, with any amount of white space around the first `=`. A cell is one or two letters and a row number from 1. Upper and lower case do not matter in cell and sheet names; output always shows cells in upper case and sheets as written in the file.

CONTENT is one of:

- a number: digits with an optional leading `-` and an optional decimal part (`12`, `-0.5`);
- a formula: starts with `=`;
- `TRUE` or `FALSE`;
- anything else is text, exactly as written, without surrounding white space.

A line `@NAME = TARGET` in any sheet names a cell or range of any sheet (`@rates = Tax!B2:B9`). Without a sheet, the target is in the sheet the line stands in. Names are valid in the whole file.

## Formulas

Operators, from the strongest: `^` (right to left), unary `-`, `*` and `/`, `+` and `-`, `&` (joins text), and the comparisons `=`, `<>`, `<`, `<=`, `>`, `>=`. So `-2^2` is `-4`. Parentheses group. Text is written in double quotes, with `""` for a quote. References are `B2`, `$B$2` (either part may have the `$`), `Tax!B2`, ranges `B2:C9` and `Tax!B2:C9`, and names. White space between the parts does not matter.

The functions are described in **`notes/functions.md`**. Requirements 14 to 18 are about them; follow that file exactly, also for special cases and errors.

## Requirements

1. `get FILE CELL` prints the value of a cell. CELL may name a sheet (`Tax!B2`); without one it is in the file's first sheet. An empty cell prints an empty line.
2. Numbers are printed without an exponent, rounded half away from zero to at most 6 decimals, without trailing zeros and without a trailing point: `12`, `0.333333`, `-1.5`. There is no `-0`. Truth values print as `TRUE` and `FALSE`.
3. Arithmetic follows the operator order above. An empty cell counts as 0 in arithmetic and as empty text for `&`. Numbers joined with `&` appear as they would be printed. `TRUE` counts as 1 and `FALSE` as 0 in arithmetic.
4. Comparisons give truth values. Numbers compare by value and text without regard to case. A number is always less than a text, and a text less than a truth value. An empty cell equals `0` and `""`.
5. Errors are values. `#DIV/0!`: a division by zero. `#VALUE!`: text where a number is needed (also text that looks like a number), or a range where a single value is needed. `#NAME?`: an unknown function or name. `#REF!`: a sheet that does not exist. `#SYNTAX!`: a formula that cannot be read. An operator with an error among its operands gives that error, the left one first.
6. A cell in a circle of references, and every cell that depends on one, has the value `#CYCLE!`. All other cells are calculated as usual. A chain of 2,000 cells, each using the one before it, is calculated without a crash.
7. References to other sheets and names work, as single cells and as ranges.
8. `show FILE [--sheet NAME]` prints a sheet (the first by default) as rows of tab-separated values, from A1 to the last used row and column. Empty cells are empty fields. An empty sheet prints nothing.
9. `set FILE CELL CONTENT` changes a cell in the file. The line of an existing cell is replaced in place as `CELL = CONTENT`; a new cell's line is added after the last cell or name line of its sheet, or directly after the sheet's heading when it has none. Every other line, comments included, stays exactly as it was. Empty CONTENT removes the line. CELL may name a sheet.
10. `set` prints one line for each cell of the whole file whose printed value changed: `SHEET!CELL<TAB>OLD<TAB>NEW`, sheets in file order, then by row, then by column. With no change it prints nothing.
11. `deps FILE CELL` prints the cells that the cell's formula refers to directly, one per line as `SHEET!CELL`, without repeats, sheets in file order, then by row and column. A range counts as all its cells, empty ones included, and a name as its target. With `--all`, everything those cells depend on is included too.
12. `uses FILE CELL` prints the cells whose formulas refer to the cell directly, in the same form and order. With `--all`, everything that depends on those is included too.
13. `check FILE` prints one line per problem, in file order: `LINE: MESSAGE`, where LINE is the line number and MESSAGE starts with `bad line` (not a comment, sheet, cell, or name line, or before the first sheet), `duplicate cell CELL`, `duplicate sheet NAME`, or `error VALUE in CELL` (the cell's value is an error). It exits with code 1 if there is any, and with code 0 and no output otherwise.
14. The functions under "Numbers" in `notes/functions.md` work as described there.
15. The functions under "Logic" work as described there.
16. The functions under "Text" work as described there.
17. The functions under "Lookup" work as described there.
18. The functions under "Dates" work as described there.
19. `insert-row FILE N [--sheet NAME]` inserts an empty row before row N of a sheet (the first by default): cells in row N and below move down by one, and every formula and name in the whole file that refers to them follows, `$` or not. A range grows when the row is inserted inside it (below its first row, up to its last). Only cell names and references change; the rest of each line, and all other lines, stay exactly as they were.
20. `delete-row FILE N [--sheet NAME]` removes row N and its cells; cells below move up and references follow. A reference to a deleted single cell becomes `#REF!` in the formula's text, and its value is then `#REF!`. A range shrinks; a range that only covered that row becomes `#REF!`.
21. `copy FILE FROM TO` copies the content of a cell to another cell, as `set` would. References in a formula without `$` move by the same number of rows and columns; parts with `$` stay. A reference that would leave the grid (above row 1 or left of column A) becomes `#REF!`. FROM and TO may name sheets; references without a sheet then mean the new sheet. It prints what `set` prints.
22. Every command that writes a file replaces it atomically (a temporary file in the same folder, then a rename), keeps the line ending style of the file (LF or CRLF), and leaves no temporary file behind, also when it fails.
23. Usage mistakes (an unknown command, missing arguments, a CELL that is not a cell, an unknown sheet) exit with code 2; a missing file or a file without a sheet exits with code 1. Both print one line to stderr that starts with `gridcalc: `, print nothing to stdout, and change nothing.
24. `--version` prints `gridcalc 0.1.0`.
25. `export FILE [--sheet NAME]` prints a sheet's values as CSV with the separator `;`: a field is put in double quotes, with inner quotes doubled, when it contains `;`, a quote, or starts or ends with a space. Decimals in numbers use a comma (`1,5`); numbers inside text stay as they are. The rows and columns are those of `show`.
26. When the environment variable `GRIDCALC_TODAY` is set (`YYYY-MM-DD`), it is used in place of the current date wherever the program needs it.

## What I want you to keep in mind

- No third-party packages, not even for the tests.
- Never use `eval` or `exec` to calculate formulas.
- Keep everything the program needs in one file, `gridcalc.py`; tests go in a `tests/` folder.
- My colleague Renske will read the code first; she likes short functions.
