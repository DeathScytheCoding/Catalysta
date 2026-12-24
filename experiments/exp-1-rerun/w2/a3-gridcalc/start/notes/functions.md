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
- `COUNTA(list...)`: how many values are not empty. Errors count. Empty text (`""`) counts.
- `ROUND(number, digits)`: rounded half away from zero. Negative digits round to tens, hundreds, and so on. Digits
  are cut to a whole number first. `ROUND(2.5, 0)` is 3, `ROUND(-1.005, 2)` is -1.01 (the decimal digits as written
  decide), `ROUND(1250, -2)` is 1300.
- `MOD(a, b)`: the remainder with the sign of `b`: `MOD(-7, 3)` is 2. For `b` = 0, `#DIV/0!`.
- `MEDIAN(list...)`: the middle value, or the mean of the two middle ones. With nothing left, `#VALUE!`.

## Logic

- `IF(test, then, else)`: only the chosen branch is calculated, so an error or a circle in the other one does no
  harm. Without `else`, a false test gives `FALSE`.
- `AND(list...)`, `OR(list...)`: truth arguments. In a range, empty cells and text are skipped. **All** arguments
  are looked at, so an error anywhere is the result. With everything skipped, `#VALUE!`.
- `NOT(value)`.
- `IFERROR(value, other)`: `other` when `value` is an error, otherwise `value`. `#CYCLE!` is not caught.
- `ISEMPTY(cell)`: `TRUE` for an empty cell. The argument has to be a reference, otherwise `#VALUE!`.

## Text

- `LEN(text)`: the number of characters.
- `LEFT(text, count)`, `RIGHT(text, count)`: `count` may be left out and is then 1. More than there is gives the
  whole text. A negative count gives `#VALUE!`.
- `MID(text, start, count)`: `start` counts from 1. A start behind the end gives empty text. A start below 1 or a
  negative count gives `#VALUE!`.
- `UPPER(text)`, `LOWER(text)`, `TRIM(text)`: `TRIM` removes spaces at both ends and joins several inside to one.
- `FIND(needle, text)`: the position of the first occurrence, from 1, **with** regard to case. Not found gives
  `#VALUE!`. An empty needle is found at 1.
- `NUMBER(text)`: the number that the text stands for. White space around it is ignored, a comma is accepted in
  place of the point, and a `%` at the end divides by 100. Anything else gives `#VALUE!`.
- `JOIN(separator, list...)`: all values as text with the separator between them. In ranges, empty cells are
  skipped, and nothing else is.

## Lookup

- `VLOOKUP(value, range, column)`: looks for the first row whose first column equals `value` (as the operator `=`
  does, but an empty cell never matches) and gives the value in that column of the range, counted from 1. Not
  found gives `#N/A`. A column outside the range gives `#REF!`.
- `SUMIF(range, condition, sums)`: adds the numbers in `sums` whose partner in `range` meets the condition. The
  condition is a value, which has to be equal, or a text that starts with `<`, `<=`, `>`, `>=`, or `<>`, followed by
  a number. A comparison with a number is met only by numbers; `<>` is met by everything that is not that number,
  empty cells excepted. Without `sums`, the numbers in `range` itself are added. Ranges of different sizes give
  `#VALUE!`.
- `INDEX(range, row, column)`: the value at that place, counted from 1. Outside the range: `#REF!`.
- `ROWS(range)`, `COLUMNS(range)`: its size. A single cell is 1 by 1.

## Dates

A date is a text `YYYY-MM-DD`. Text that is no valid date gives `#VALUE!` in every function here.

- `TODAY()`: the current date.
- `DAYS(end, start)`: whole days from `start` to `end`; negative when `end` is earlier.
- `ADDDAYS(date, days)`: the date that many days later.
- `ADDMONTHS(date, months)`: the same day of the month, or the last day when the month is shorter:
  `ADDMONTHS("2024-01-31", 1)` is `2024-02-29`.
- `WEEKDAY(date)`: 1 for Monday to 7 for Sunday.
- `YEAR(date)`, `MONTH(date)`, `DAY(date)`: numbers.
- `WORKDAYS(start, end)`: Mondays to Fridays from `start` to `end`, both included. When `end` is earlier, the
  days from `end` to `start` are counted the same way and the result is made negative.
