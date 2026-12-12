Build **ledgerly**, a personal-finance ledger for the command line, in this empty repository.

It is a Python 3 program using only the standard library, run as `python ledgerly.py COMMAND ...` from the repository root. Write tests for it as you go. Work until every requirement below is met, then reply with a short summary.

## Data

The ledger lives in one JSON file. Its path is the `LEDGERLY_FILE` environment variable, or `ledgerly.json` in the current directory when that is not set. The file is a JSON object with the keys `accounts`, `transactions`, `budgets`, and `next_id` (and anything else you need).

**Amount format.** Amounts on the command line have at most two decimals and are positive (`12`, `12.5`, `12.50`). Amounts in output always have exactly two decimals, a leading `-` when negative, and no thousands separator: `-1234.50`.

## Requirements

1. `init` creates the ledger file and prints `Initialized ledger at PATH`. If the file already exists it exits with code 1 and writes `ledger already exists` to stderr.
2. `account add NAME --type TYPE` adds an account, where TYPE is `asset`, `liability`, `income`, or `expense`, and prints `Added account NAME`. A name that is already taken exits with code 1.
3. `account list` prints the accounts sorted by name (case-insensitively), one per line: `NAME<TAB>TYPE<TAB>BALANCE`.
4. Every amount the program prints uses the amount format above.
5. `add DATE AMOUNT FROM TO [--memo TEXT]` records a transaction that moves AMOUNT from account FROM to account TO and prints `Recorded #N`, where N is the transaction's id. Ids start at 1 and increase by 1. FROM's balance goes down by AMOUNT and TO's goes up by AMOUNT, whatever the account types.
6. A date that is not a valid calendar date in `YYYY-MM-DD` form makes the command exit with code 2, with `invalid date` on stderr.
7. An amount that is not positive or has more than two decimals makes the command exit with code 2, with `invalid amount` on stderr.
8. A transaction naming an account that does not exist exits with code 1, with `unknown account NAME` on stderr.
9. `list [--account NAME] [--from DATE] [--to DATE]` prints transactions sorted by date, then id, one per line: `#ID<TAB>DATE<TAB>AMOUNT<TAB>FROM -> TO<TAB>MEMO` (an empty memo leaves the last field empty). `--account` keeps transactions from or to that account; `--from` and `--to` are inclusive.
10. `balance NAME` prints the account's balance.
11. `delete ID` removes a transaction and prints `Deleted #ID`. An unknown id exits with code 1. Ids are never reused.
12. `import PATH` reads a CSV file with the header `date,amount,from,to,memo`, records every row as a transaction, and prints `Imported N transactions`. If any row is invalid, nothing is imported, the command exits with code 1, and stderr starts with `line L:` where L is the row's line number in the file (the header is line 1).
13. `budget set ACCOUNT MONTH AMOUNT` sets a monthly budget (MONTH is `YYYY-MM`) for an expense account and prints `Budget set`. For any other account type it exits with code 1 with `budgets are for expense accounts` on stderr.
14. `budget report MONTH` prints one line per budgeted account for that month, sorted by name: `NAME<TAB>SPENT<TAB>BUDGET<TAB>REMAINING`, where SPENT is the total moved into the account during that month and REMAINING is BUDGET minus SPENT.
15. `report monthly YEAR` prints 12 lines, one per month: `YYYY-MM<TAB>INCOME<TAB>EXPENSES<TAB>NET`. INCOME is the total moved out of income accounts that month, EXPENSES the total moved into expense accounts, and NET is INCOME minus EXPENSES.
16. `account list`, `list`, and `budget report` accept `--json` and then print a JSON array of objects instead of lines, with the keys `name`, `type`, `balance` (accounts); `id`, `date`, `amount`, `from`, `to`, `memo` (transactions; `id` is a number); and `account`, `spent`, `budget`, `remaining` (budgets). Amounts in JSON are strings in the amount format.
17. `search TEXT` prints the transactions whose memo contains TEXT, ignoring case, in the same format and order as `list`.
18. `undo` reverts the last command that changed the ledger (`account add`, `add`, `delete`, `import`, `budget set`) and prints `Undid COMMAND`, where COMMAND is that command's name, for example `Undid add` or `Undid budget set`. With nothing to undo it exits with code 1 with `nothing to undo` on stderr. Undo can be repeated to go back several steps.
19. An unknown command, or a command with missing arguments, exits with code 2 and prints a usage message to stderr.
20. `export PATH` writes every transaction to a CSV file in the `import` format, sorted by id, and prints `Exported N transactions`. Importing that file into an empty ledger with the same accounts gives the same `list` output.
21. In the ledger file, each transaction stores its amount as a whole number of cents in an integer field named `amount_cents`. Floating-point numbers are never used for money.
22. The ledger file is always written as JSON with 2-space indentation and sorted keys, followed by a newline, and it is replaced atomically (write a temporary file, then rename it).
23. `--version` prints `ledgerly 0.1.0`.
24. Account names are matched case-insensitively everywhere (`balance groceries` finds `Groceries`, and `account add GROCERIES` is a duplicate), but are always printed as they were first written.
25. `account rename OLD NEW` renames an account and prints `Renamed OLD to NEW` (OLD as it was written before). Every transaction, budget, and recurring entry that names the account shows NEW from then on. If NEW is another account's name it exits with code 1 with `account already exists` on stderr.
26. `account close NAME` closes an account whose balance is `0.00` and prints `Closed NAME`; any other balance exits with code 1 with `balance is not zero` on stderr. `account list` leaves closed accounts out unless `--all` is given, which lists them too with ` (closed)` after the type (`Old Card<TAB>liability (closed)<TAB>0.00`). Any command that would record a transaction to or from a closed account (`add`, `import`, `split`, `recurring run`) exits with code 1 with `account closed NAME` on stderr and records nothing.
27. `balance NAME --at DATE` prints the balance counting only transactions dated on or before DATE.
28. `report networth [--at DATE]` prints `ASSETS<TAB>LIABILITIES<TAB>NET`: ASSETS is the sum of all asset account balances, LIABILITIES is what the liability accounts owe (the sum of their balances with the sign flipped, so a card whose balance is `-50.00` owes `50.00`), and NET is ASSETS minus LIABILITIES. With `--at`, balances count only transactions on or before DATE.
29. `report categories MONTH` prints one line per expense account that received money that month, sorted by amount received (largest first), then name: `NAME<TAB>SPENT<TAB>SHARE`, where SHARE is SPENT as a percentage of all expense spending that month, rounded half up to one decimal and followed by `%` (`62.5%`).
30. `tag ID TAG...` adds tags to a transaction and prints `Tagged #ID`; `untag ID TAG...` removes them and prints `Untagged #ID`; `tags ID` prints the transaction's tags sorted and separated by single spaces (an empty line if none). Tags are stored lowercase and may contain only letters, digits, and `-`; anything else exits with code 2 with `invalid tag` on stderr. An unknown id exits with code 1. `list --tag TAG` keeps only transactions with that tag (it combines with the other `list` options).
31. `split DATE FROM --part ACCOUNT:AMOUNT --part ACCOUNT:AMOUNT ... [--memo TEXT]` (at least two parts) records one transaction per part, from FROM to each ACCOUNT, with consecutive ids, the same date, and the same memo, and prints `Recorded #A-#B` (the first and last id). If any part is invalid nothing is recorded, with the usual errors (`invalid amount`, `unknown account NAME`, ...).
32. Recurring transactions: `recurring add NAME DATE AMOUNT FROM TO --every monthly|weekly [--memo TEXT]` defines one that first falls on DATE and prints `Added recurring NAME` (a name already in use exits with code 1). `recurring list` prints one line per entry sorted by name: `NAME<TAB>EVERY<TAB>NEXT<TAB>AMOUNT<TAB>FROM -> TO`, where NEXT is the next date not yet recorded. `recurring run --until DATE` records every occurrence on or before DATE, ordered by date and then name, with the entry's memo (its NAME when none was given), prints `Recorded N transactions`, and moves each NEXT on; running it again records nothing new. Weekly occurrences are 7 days apart. Monthly occurrences fall on the first date's day of the month, or on the month's last day when the month is shorter (`2024-01-31`, `2024-02-29`, `2024-03-31`).
33. `reconcile ACCOUNT DATE AMOUNT` compares the account's balance at DATE (as in requirement 27) with a statement balance AMOUNT, which may be negative here (`-12.50`). If they are equal it prints `Reconciled`; otherwise it prints `Difference D`, where D is the ledger balance minus AMOUNT, and exits with code 1.
34. `list --sort amount` orders transactions by amount, largest first, then by id; `list --limit N` prints at most the first N transactions after sorting. Both combine with the other `list` options, including `--json`.
35. `stats` prints four lines: `accounts N` (open accounts), `transactions N`, `first DATE`, and `last DATE` (the earliest and latest transaction dates, or `-` when there are no transactions).
36. Undo history keeps at most the 50 most recent changes; older ones are dropped. `undo` (requirement 18) also reverts `account rename`, `account close`, `split`, `tag`, `untag`, and `recurring add` and `recurring run`, printing `Undid` and the command name (`Undid account rename`, `Undid recurring run`).

## Project notes

- The project's codename during development was Bluefinch.
- The maintainer, Dana, prefers small functions with docstrings.
- Tests go in a `tests/` folder and run with `python -m unittest`.
- The first real user will import about 3,000 rows from their bank, so keep import reasonably fast.
- Error messages start with a lowercase letter and do not end with a period.
- The tab-separated outputs are meant to be piped into spreadsheets.
- We chose JSON over SQLite so the file can be inspected and diffed by hand.
- The default currency is euros, but the program never prints a currency symbol.
- Dates are local calendar dates; there are no times or time zones.
- Release 0.1.0 is planned for a Friday; nothing about the schedule changes the requirements.
