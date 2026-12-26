# Function reference

Function names are written without regard to case. Arguments are separated by commas. The wrong number of
arguments gives `#VALUE!`. Unless a function says otherwise, an argument that is an error gives that error (the
first one from the left), and a range where a single value is expected gives `#VALUE!`.

**Number arguments** follow the rules of arithmetic: empty is 0, `TRUE` is 1, text is `#VALUE!`.
**Text arguments** take any value as it would be printed.
**Truth arguments:** `FALSE`, 0, and empty are false; every other number and `TRUE` are true; text is `#VALUE!`.
**List arguments** may be single values or ranges, any number of them, at least one. In a **range**, empty cells,
text, and truth values are skipped. A **single** value follows the rules for number arguments. A reference to one
cell counts as a single value.

## Numbers

- `SUM(list...)`: the sum, 0 when everything was skipped.
- `AVERAGE(list...)`: the mean. With nothing to average, `#DIV/0!`.
- `MIN(list...)`, `MAX(list...)`: the smallest and largest value, 0 when everything was skipped.
- `COUNT(list...)`: how many numbers there are. Unlike the others, it ignores text, truth values, empty cells,
  and errors, in ranges and as single values.
- `ROUND(number, digits)`: rounded half away from zero. `ROUND(2.5, 0)` is 3, `ROUND(-1.005, 2)` is -1.01 (the decimal digits as written
  decide).

## Logic

- `IF(test, then, else)`: only the chosen branch is calculated, so an error or a circle in the other one does no
  harm. Without `else`, a false test gives `FALSE`.
- `AND(list...)`, `OR(list...)`: truth arguments. In a range, empty cells and text are skipped. **All** arguments
  are looked at, so an error anywhere is the result. With everything skipped, `#VALUE!`.
- `NOT(value)`.
- `IFERROR(value, other)`: `other` when `value` is an error, otherwise `value`. `#CYCLE!` is not caught.

## Text

- `LEN(text)`: the number of characters.
- `LEFT(text, count)`, `RIGHT(text, count)`: `count` may be left out and is then 1. More than there is gives the
  whole text. A negative count gives `#VALUE!`.
- `UPPER(text)`, `LOWER(text)`.
- `JOIN(separator, list...)`: all values as text with the separator between them. In ranges, empty cells are
  skipped, and nothing else is.
