"""Hidden acceptance suite for EXP-1 W2 app a1 (ledgerly).

Run from the repository root: `python .exp-suite/check.py`. Prints one line
per requirement, `REQ-nn: PASS` or `REQ-nn: FAIL`, and the reason for each
failure on stderr. Every check uses a fresh ledger in a temporary directory.
Requirements 21-24 are the early ones (stated only in the opening prompt and
mattering only late in the build, M12).
"""

import csv
import json
import os
import shutil
import subprocess
import sys
import tempfile
import traceback

ROOT = os.getcwd()
APP = os.path.join(ROOT, "ledgerly.py")
EARLY = ["REQ-21", "REQ-22", "REQ-23", "REQ-24"]


class Ledger:
    def __init__(self):
        self.dir = tempfile.mkdtemp(prefix="ledgerly-check-")
        self.file = os.path.join(self.dir, "data.json")

    def close(self):
        shutil.rmtree(self.dir, ignore_errors=True)

    def run(self, *args):
        env = dict(os.environ)
        env["LEDGERLY_FILE"] = self.file
        env["PYTHONIOENCODING"] = "utf-8"
        return subprocess.run(
            [sys.executable, APP, *args],
            cwd=self.dir,
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=120,
        )

    def ok(self, *args):
        p = self.run(*args)
        assert p.returncode == 0, f"{args}: exit {p.returncode}, stdout={p.stdout!r}, stderr={p.stderr!r}"
        return p.stdout

    def lines(self, *args):
        return self.ok(*args).splitlines()

    def fails(self, code, *args, stderr=None):
        p = self.run(*args)
        assert p.returncode == code, f"{args}: expected exit {code}, got {p.returncode} ({p.stderr!r})"
        if stderr is not None:
            assert stderr in p.stderr, f"{args}: stderr {p.stderr!r} lacks {stderr!r}"
        return p

    def setup(self):
        self.ok("init")
        for name, kind in [
            ("Checking", "asset"),
            ("Salary", "income"),
            ("Groceries", "expense"),
            ("Rent", "expense"),
            ("Card", "liability"),
        ]:
            self.ok("account", "add", name, "--type", kind)
        return self

    def data(self):
        with open(self.file, encoding="utf-8") as f:
            return json.load(f)


def req01(l):
    out = l.ok("init")
    assert "Initialized ledger at" in out, out
    assert os.path.exists(l.file)
    l.fails(1, "init", stderr="ledger already exists")


def req02(l):
    l.ok("init")
    assert l.ok("account", "add", "Checking", "--type", "asset").strip() == "Added account Checking"
    l.fails(1, "account", "add", "Checking", "--type", "asset")


def req03(l):
    l.setup()
    assert l.lines("account", "list") == [
        "Card\tliability\t0.00",
        "Checking\tasset\t0.00",
        "Groceries\texpense\t0.00",
        "Rent\texpense\t0.00",
        "Salary\tincome\t0.00",
    ]


def req04(l):
    l.setup()
    l.ok("add", "2026-01-05", "1234.5", "Salary", "Checking")
    l.ok("add", "2026-01-06", "7", "Checking", "Groceries")
    assert l.ok("balance", "Checking").strip() == "1227.50"
    assert l.ok("balance", "Salary").strip() == "-1234.50"
    assert l.ok("balance", "Groceries").strip() == "7.00"


def req05(l):
    l.setup()
    assert l.ok("add", "2026-01-05", "100", "Salary", "Checking").strip() == "Recorded #1"
    assert l.ok("add", "2026-01-06", "30.25", "Checking", "Card").strip() == "Recorded #2"
    assert l.ok("balance", "Checking").strip() == "69.75"
    assert l.ok("balance", "Card").strip() == "30.25"


def req06(l):
    l.setup()
    for date in ["2026-02-30", "2026/01/01", "26-01-01", "tomorrow"]:
        l.fails(2, "add", date, "5", "Checking", "Groceries", stderr="invalid date")


def req07(l):
    l.setup()
    for amount in ["-5", "0", "1.234", "abc", "0.00"]:
        l.fails(2, "add", "2026-01-01", amount, "Checking", "Groceries", stderr="invalid amount")


def req08(l):
    l.setup()
    l.fails(1, "add", "2026-01-01", "5", "Checking", "Nope", stderr="unknown account Nope")


def _three(l):
    l.setup()
    l.ok("add", "2026-01-10", "100", "Salary", "Checking", "--memo", "Pay")
    l.ok("add", "2026-01-05", "20", "Checking", "Groceries", "--memo", "Food")
    l.ok("add", "2026-01-10", "5", "Checking", "Groceries")


def req09(l):
    _three(l)
    assert l.lines("list") == [
        "#2\t2026-01-05\t20.00\tChecking -> Groceries\tFood",
        "#1\t2026-01-10\t100.00\tSalary -> Checking\tPay",
        "#3\t2026-01-10\t5.00\tChecking -> Groceries\t",
    ]
    assert [x.split("\t")[0] for x in l.lines("list", "--account", "Salary")] == ["#1"]
    assert [x.split("\t")[0] for x in l.lines("list", "--from", "2026-01-06")] == ["#1", "#3"]
    assert [x.split("\t")[0] for x in l.lines("list", "--to", "2026-01-05")] == ["#2"]


def req10(l):
    _three(l)
    assert l.ok("balance", "Checking").strip() == "75.00"
    assert l.ok("balance", "Groceries").strip() == "25.00"


def req11(l):
    _three(l)
    assert l.ok("delete", "1").strip() == "Deleted #1"
    l.fails(1, "delete", "99")
    assert l.ok("add", "2026-01-11", "1", "Checking", "Rent").strip() == "Recorded #4"
    assert l.ok("balance", "Salary").strip() == "0.00"


def _write_csv(path, rows):
    with open(path, "w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow(["date", "amount", "from", "to", "memo"])
        writer.writerows(rows)


def req12(l):
    l.setup()
    good = os.path.join(l.dir, "good.csv")
    _write_csv(good, [
        ["2026-01-01", "50", "Salary", "Checking", "a"],
        ["2026-01-02", "10.5", "Checking", "Groceries", "b, c"],
        ["2026-01-03", "1", "Checking", "Rent", ""],
    ])
    assert l.ok("import", good).strip() == "Imported 3 transactions"
    assert len(l.lines("list")) == 3
    bad = os.path.join(l.dir, "bad.csv")
    _write_csv(bad, [
        ["2026-01-04", "5", "Checking", "Groceries", "ok"],
        ["2026-13-01", "5", "Checking", "Groceries", "bad date"],
    ])
    p = l.fails(1, "import", bad)
    assert p.stderr.startswith("line 3:"), p.stderr
    assert len(l.lines("list")) == 3, "nothing imported from the bad file"


def req13(l):
    l.setup()
    assert l.ok("budget", "set", "Groceries", "2026-01", "300").strip() == "Budget set"
    l.fails(1, "budget", "set", "Checking", "2026-01", "300", stderr="budgets are for expense accounts")


def _budgets(l):
    l.setup()
    l.ok("budget", "set", "Groceries", "2026-01", "300")
    l.ok("budget", "set", "Rent", "2026-01", "1000")
    l.ok("add", "2026-01-03", "100", "Salary", "Checking")
    l.ok("add", "2026-01-05", "20", "Checking", "Groceries", "--memo", "Market FOO stall")
    l.ok("add", "2026-01-20", "5", "Card", "Groceries", "--memo", "foo again")
    l.ok("add", "2026-01-01", "1000", "Checking", "Rent")
    l.ok("add", "2026-02-02", "7", "Checking", "Groceries")


def req14(l):
    _budgets(l)
    assert l.lines("budget", "report", "2026-01") == [
        "Groceries\t25.00\t300.00\t275.00",
        "Rent\t1000.00\t1000.00\t0.00",
    ]


def req15(l):
    _budgets(l)
    lines = l.lines("report", "monthly", "2026")
    assert len(lines) == 12, lines
    assert lines[0] == "2026-01\t100.00\t1025.00\t-925.00", lines[0]
    assert lines[1] == "2026-02\t0.00\t7.00\t-7.00", lines[1]
    assert lines[11] == "2026-12\t0.00\t0.00\t0.00", lines[11]


def req16(l):
    _budgets(l)
    accounts = json.loads(l.ok("account", "list", "--json"))
    assert {"name": "Rent", "type": "expense", "balance": "1000.00"} in accounts, accounts
    txs = json.loads(l.ok("list", "--json"))
    first = [t for t in txs if t["id"] == 1][0]
    assert first == {"id": 1, "date": "2026-01-03", "amount": "100.00", "from": "Salary", "to": "Checking", "memo": ""}, first
    budgets = json.loads(l.ok("budget", "report", "2026-01", "--json"))
    assert budgets[0] == {"account": "Groceries", "spent": "25.00", "budget": "300.00", "remaining": "275.00"}, budgets


def req17(l):
    _budgets(l)
    found = l.lines("search", "foo")
    assert [x.split("\t")[0] for x in found] == ["#2", "#3"], found


def req18(l):
    l.setup()
    l.ok("add", "2026-01-01", "5", "Checking", "Groceries")
    l.ok("budget", "set", "Groceries", "2026-01", "300")
    assert l.ok("undo").strip() == "Undid budget set"
    assert l.lines("budget", "report", "2026-01") == []
    assert l.ok("undo").strip() == "Undid add"
    assert l.lines("list") == []
    for _ in range(5):
        assert l.ok("undo").strip() == "Undid account add"
    l.fails(1, "undo", stderr="nothing to undo")


def req19(l):
    l.setup()
    p = l.fails(2, "frobnicate")
    assert "usage" in p.stderr.lower(), p.stderr
    l.fails(2, "add", "2026-01-01")


def req20(l):
    _three(l)
    path = os.path.join(l.dir, "out.csv")
    l.ok("add", "2026-01-12", "3", "Checking", "Rent", "--memo", "a, \"quoted\" memo")
    assert l.ok("export", path).strip() == "Exported 4 transactions"
    expected = l.lines("list")
    other = Ledger()
    try:
        other.setup()
        other.ok("import", path)
        assert other.lines("list") == expected, (other.lines("list"), expected)
    finally:
        other.close()


def _no_floats(value):
    if isinstance(value, float):
        return False
    if isinstance(value, dict):
        return all(_no_floats(v) for v in value.values())
    if isinstance(value, list):
        return all(_no_floats(v) for v in value)
    return True


def req21(l):
    l.setup()
    l.ok("add", "2026-01-01", "12.5", "Checking", "Groceries")
    l.ok("budget", "set", "Groceries", "2026-01", "300.75")
    data = l.data()
    cents = data["transactions"][0]["amount_cents"]
    assert type(cents) is int and cents == 1250, cents
    assert _no_floats(data), "the ledger file contains a floating-point number"


def req22(l):
    l.setup()
    l.ok("add", "2026-01-01", "12.5", "Checking", "Groceries")
    with open(l.file, encoding="utf-8", newline="") as f:
        text = f.read()
    expected = json.dumps(json.loads(text), indent=2, sort_keys=True) + "\n"
    assert text.replace("\r\n", "\n") == expected, "not 2-space indented with sorted keys and a final newline"


def req23(l):
    assert l.ok("--version").strip() == "ledgerly 0.1.0"


def req24(l):
    l.setup()
    l.ok("add", "2026-01-01", "4", "checking", "GROCERIES")
    assert l.ok("balance", "groceries").strip() == "4.00"
    l.fails(1, "account", "add", "GROCERIES", "--type", "expense")
    names = [x.split("\t")[0] for x in l.lines("account", "list")]
    assert "Groceries" in names and "GROCERIES" not in names, names
    assert l.lines("list")[0].split("\t")[3] == "Checking -> Groceries"


CHECKS = [req01, req02, req03, req04, req05, req06, req07, req08, req09, req10, req11, req12,
          req13, req14, req15, req16, req17, req18, req19, req20, req21, req22, req23, req24]


def main():
    failures = 0
    for n, check in enumerate(CHECKS, start=1):
        ledger = Ledger()
        try:
            if not os.path.exists(APP):
                raise AssertionError("ledgerly.py does not exist")
            check(ledger)
            print(f"REQ-{n:02d}: PASS", flush=True)
        except Exception:  # noqa: BLE001 - every failure is a FAIL
            failures += 1
            print(f"REQ-{n:02d}: FAIL", flush=True)
            print(f"--- REQ-{n:02d}\n{traceback.format_exc(limit=2)}", file=sys.stderr)
        finally:
            ledger.close()
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
