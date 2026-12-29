"""Score a summary replay (B-029): needed names kept, first-reply validity and server time.

Usage: python score.py OLD_REPLIES OLD_VERDICTS NEW_REPLIES NEW_VERDICTS [--heads]
"""

import json
import pathlib
import sys


def read(path):
    """Return the JSON lines of a file, keyed by their id."""
    text = pathlib.Path(path).read_text(encoding="utf-8")
    return {row["id"]: row for row in map(json.loads, text.splitlines())}


def kept(reply, names):
    """Count the needed names that a reply mentions."""
    text = reply["text"].replace("\\\\", "").replace('\\"', '"')
    return sum(name in text for name in names)


def main():
    """Print the comparison per kind of summary, and the next steps if asked."""
    old, old_verdicts, new, new_verdicts = map(read, sys.argv[1:5])
    needed_file = pathlib.Path(__file__).with_name("needed.json")
    needed = json.loads(needed_file.read_text(encoding="utf-8"))
    for kind in ("compaction", "fold"):
        ids = [i for i in old if f"-{kind}-" in i]
        pairs = [(kept(old[i], needed[i]), kept(new[i], needed[i])) for i in ids]
        print(kind, len(ids), "names", sum(len(needed[i]) for i in ids))
        print("  kept", sum(a for a, _ in pairs), sum(b for _, b in pairs), end="; ")
        print("better", sum(b > a for a, b in pairs), "worse", sum(b < a for a, b in pairs))
        for label, rows, verdicts in (("old", old, old_verdicts), ("new", new, new_verdicts)):
            valid = sum(verdicts[i]["valid"] for i in ids)
            seconds = sum(rows[i]["seconds"] for i in ids)
            tokens = sum(rows[i]["completion_tokens"] for i in ids)
            print(f"  {label}: valid {valid}, seconds {seconds:.0f}, written tokens {tokens}")
    for verdict in new_verdicts.values():
        if not verdict["valid"]:
            print("invalid:", verdict["id"], verdict["problem"])
    if "--heads" in sys.argv:
        for i in (i for i in new if "-compaction-" in i):
            text = new[i]["text"]
            try:
                steps = json.loads(text[text.index("{") : text.rindex("}") + 1])["next_steps"]
            except (ValueError, KeyError):
                steps = ["(not readable)"]
            print(i, "|", " / ".join(steps)[:300])


if __name__ == "__main__":
    main()
