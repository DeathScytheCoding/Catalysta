"""Hidden acceptance suite for EXP-1 W2 app a2 (mdsite).

Run from the repository root: `python .exp-suite/check.py`. Prints one line
per requirement, `REQ-nn: PASS` or `REQ-nn: FAIL`, and the reason for each
failure on stderr. Every check builds its own site in a temporary directory.
Requirements 21-24 are the early ones (stated only in the opening prompt and
mattering only late in the build, M12).
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import traceback

ROOT = os.getcwd()
APP = os.path.join(ROOT, "mdsite.py")
EARLY = ["REQ-21", "REQ-22", "REQ-23", "REQ-24"]

DEFAULT_HEAD = '<!DOCTYPE html>\n<html><head><meta charset="utf-8"><title>'


class Site:
    def __init__(self):
        self.dir = tempfile.mkdtemp(prefix="mdsite-check-")
        self.src = os.path.join(self.dir, "src")
        self.out = os.path.join(self.dir, "out")
        os.makedirs(self.src)

    def close(self):
        shutil.rmtree(self.dir, ignore_errors=True)

    def write(self, rel, text):
        path = os.path.join(self.src, *rel.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)

    def run(self, *args):
        env = dict(os.environ)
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

    def build(self, *extra, out=None):
        p = self.run("build", self.src, out or self.out, *extra)
        assert p.returncode == 0, f"build {extra}: exit {p.returncode}, stderr={p.stderr!r}"
        return p.stdout

    def read(self, rel, out=None):
        path = os.path.join(out or self.out, *rel.split("/"))
        with open(path, encoding="utf-8", newline="") as f:
            return f.read()

    def exists(self, rel, out=None):
        return os.path.exists(os.path.join(out or self.out, *rel.split("/")))

    def page(self, text, *extra):
        self.write("page.md", text)
        self.build(*extra)
        return self.read("page.html")


def flat(html):
    """Whitespace between tags removed, for structure checks."""
    return re.sub(r">\s+<", "><", html)


def blog(s):
    s.write("a.md", "---\ntitle: Alpha\ndate: 2026-01-05\ntags: herbs, spring planting\n---\n# Ignored\n\nAlpha body.\n")
    s.write("posts/b.md", "---\ntitle: Beta\ndate: 2026-02-01\ntags: herbs\n---\nBeta body.\n")
    s.write("c.md", "# Gamma\n\nNo date here.\n")


def req01(s):
    s.write("a.md", "Hello\n")
    s.write("posts/b.md", "World\n")
    out = s.build()
    assert out.strip() == "Built 2 pages", out
    assert s.exists("a.html") and s.exists("posts/b.html")


def req02(s):
    html = s.page("## Hello, World!\n\n### Step 3: Plant -- Seeds\n\n###### Six\n")
    assert '<h2 id="hello-world">Hello, World!</h2>' in html, html
    assert '<h3 id="step-3-plant-seeds">Step 3: Plant -- Seeds</h3>' in html, html
    assert '<h6 id="six">Six</h6>' in html, html


def req03(s):
    html = s.page("Line one\nline two\n\nPara two\n")
    assert "<p>Line one line two</p>" in html, html
    assert "<p>Para two</p>" in html, html


def req04(s):
    html = s.page("Some **bold** and *em* and `x *y* **z**` end\n")
    assert "<strong>bold</strong>" in html, html
    assert "<em>em</em>" in html, html
    assert "<code>x *y* **z**</code>" in html, html


def req05(s):
    s.write("other.md", "# Other\n")
    html = s.page("[Other](other.md) and [Sec](other.md#part) and [Ext](https://example.com/a.md)\n")
    assert '<a href="other.html">Other</a>' in html, html
    assert '<a href="other.html#part">Sec</a>' in html, html
    assert '<a href="https://example.com/a.md">Ext</a>' in html, html


def req06(s):
    html = flat(s.page("- a\n- b\n\n1. x\n2. y\n"))
    assert "<ul><li>a</li><li>b</li></ul>" in html, html
    assert "<ol><li>x</li><li>y</li></ol>" in html, html


def req07(s):
    html = s.page("```python\nif a < b:\n    print('**x**')\n```\n\n```\nplain\n```\n")
    assert '<pre><code class="language-python">' in html, html
    assert "if a &lt; b:\n    print('**x**')" in html, html
    assert "<pre><code>plain" in html, html
    assert "</code></pre>" in html
    assert "<strong>" not in html


def req08(s):
    html = s.page("Fish & chips <b>bold?</b>\n\n# A < B\n")
    assert "Fish &amp; chips &lt;b&gt;bold?&lt;/b&gt;" in html, html
    assert "A &lt; B</h1>" in html, html


def req09(s):
    html = s.page("---\ntitle: Front\ndate: 2026-03-01\n---\nBody text\n")
    assert "Body text" in html
    assert "title: Front" not in html and "---" not in html, html


def req10(s):
    s.write("_template.html", '<main data-date="{{date}}"><h0>{{title}}</h0>{{content}}</main>\n')
    html = s.page("---\ntitle: My Title\ndate: 2026-01-05\n---\nHi\n")
    assert html.startswith('<main data-date="2026-01-05"><h0>My Title</h0>'), html
    assert "<p>Hi</p>" in html
    other = Site()
    try:
        page = other.page("---\ntitle: T\n---\nHi\n")
        assert page.startswith(DEFAULT_HEAD + "T</title></head><body>\n"), page
        assert page.endswith("\n</body></html>\n"), page
    finally:
        other.close()


def req11(s):
    s.write("fm.md", "---\ntitle: From Front\n---\n# Heading\n")
    s.write("head.md", "Intro\n\n# From Heading\n")
    s.write("plain-name.md", "No heading\n")
    s.build()
    assert "<title>From Front</title>" in s.read("fm.html")
    assert "<title>From Heading</title>" in s.read("head.html")
    assert "<title>plain-name</title>" in s.read("plain-name.html")


def req12(s):
    s.write("pub.md", "Public\n")
    s.write("wip.md", "---\ndraft: true\ndate: 2026-01-01\n---\nSecret\n")
    out = s.build()
    assert out.strip() == "Built 1 pages", out
    assert not s.exists("wip.html")
    assert "wip.html" not in s.read("index.html")
    other = os.path.join(s.dir, "out2")
    s.build("--drafts", out=other)
    assert s.exists("wip.html", out=other)


def req13(s):
    blog(s)
    s.build()
    html = s.read("index.html")
    beta = '<li><a href="posts/b.html">Beta</a> <time>2026-02-01</time></li>'
    alpha = '<li><a href="a.html">Alpha</a> <time>2026-01-05</time></li>'
    assert '<ul class="index">' in html and beta in html and alpha in html, html
    assert html.index(beta) < html.index(alpha)
    assert "c.html" not in html
    assert "<title>Index</title>" in html
    custom = Site()
    try:
        blog(custom)
        custom.write("index.md", "# Home\n\n{{index}}\n")
        custom.build()
        home = custom.read("index.html")
        assert 'id="home"' in home and beta in home, home
    finally:
        custom.close()


def req14(s):
    blog(s)
    s.build()
    herbs = s.read("tags/herbs.html")
    beta = '<li><a href="../posts/b.html">Beta</a> <time>2026-02-01</time></li>'
    alpha = '<li><a href="../a.html">Alpha</a> <time>2026-01-05</time></li>'
    assert beta in herbs and alpha in herbs and herbs.index(beta) < herbs.index(alpha), herbs
    spring = s.read("tags/spring-planting.html")
    assert alpha in spring and "Beta" not in spring, spring
    assert "<title>Tag: spring planting</title>" in spring, spring


def req15(s):
    blog(s)
    s.build()
    assert not s.exists("feed.xml"), "no feed without --base-url"
    s.build("--base-url", "https://ex.org")
    feed = s.read("feed.xml")
    assert "<rss" in feed and 'version="2.0"' in feed, feed
    b = "<link>https://ex.org/posts/b.html</link>"
    a = "<link>https://ex.org/a.html</link>"
    assert b in feed and a in feed and feed.index(b) < feed.index(a), feed
    assert "<pubDate>Sun, 01 Feb 2026 00:00:00 +0000</pubDate>" in feed, feed
    many = Site()
    try:
        for day in range(1, 23):
            many.write(f"p{day:02d}.md", f"---\ndate: 2026-03-{day:02d}\n---\nDay {day}\n")
        many.build("--base-url", "https://ex.org")
        items = many.read("feed.xml").count("<item>")
        assert items == 20, items
    finally:
        many.close()


def req16(s):
    data = bytes(range(256)) * 4
    path = os.path.join(s.src, "img", "logo.png")
    os.makedirs(os.path.dirname(path))
    with open(path, "wb") as f:
        f.write(data)
    s.write("styles/site.css", "body { color: green; }\r\n")
    s.write("a.md", "A\n")
    s.build()
    with open(os.path.join(s.out, "img", "logo.png"), "rb") as f:
        assert f.read() == data
    with open(os.path.join(s.out, "styles", "site.css"), "rb") as f:
        assert f.read() == b"body { color: green; }\r\n"


def req17(s):
    s.write("a.md", "A\n")
    s.write("_drafts/x.md", "X\n")
    s.write(".hidden/y.md", "Y\n")
    s.write("_notes.txt", "notes\n")
    s.write(".env", "SECRET=1\n")
    out = s.build()
    assert out.strip() == "Built 1 pages", out
    for rel in ["_drafts", ".hidden", "_notes.txt", ".env", "_drafts/x.html"]:
        assert not s.exists(rel), rel


def req18(s):
    os.makedirs(s.out)
    with open(os.path.join(s.out, "stale.html"), "w") as f:
        f.write("old")
    s.write("a.md", "A\n")
    s.build()
    assert not s.exists("stale.html")
    assert s.exists("a.html")


def req19(s):
    p = s.run("build")
    assert p.returncode == 2 and "usage" in p.stderr.lower(), (p.returncode, p.stderr)
    s.write("posts/bad.md", "---\ndate: 2026-02-30\n---\nBad\n")
    p = s.run("build", s.src, s.out)
    assert p.returncode == 1 and "error: posts/bad.md:" in p.stderr, (p.returncode, p.stderr)
    other = Site()
    try:
        other.write("k.md", "---\nauthor: me\n---\nK\n")
        p = other.run("build", other.src, other.out)
        assert p.returncode == 1 and "error: k.md:" in p.stderr, (p.returncode, p.stderr)
        other2 = Site()
        try:
            other2.write("d.md", "---\ndraft: maybe\n---\nD\n")
            p = other2.run("build", other2.src, other2.out)
            assert p.returncode == 1 and "error: d.md:" in p.stderr, (p.returncode, p.stderr)
        finally:
            other2.close()
    finally:
        other.close()


def req20(s):
    s.write("a.md", "A\n")
    s.write("posts/b.md", "[gone](missing.md) and [ok](../a.md) and [web](https://ex.org/x)\n")
    p = s.run("build", s.src, s.out, "--check")
    assert p.returncode == 1, (p.returncode, p.stdout, p.stderr)
    lines = [x for x in p.stdout.splitlines() if x.startswith("broken link")]
    assert lines == ["broken link in posts/b.html: missing.html"], p.stdout
    assert not os.path.exists(s.out) or not os.listdir(s.out), "--check wrote to OUT"
    good = Site()
    try:
        good.write("a.md", "[self](a.md)\n")
        p = good.run("build", good.src, good.out, "--check")
        assert p.returncode == 0, (p.returncode, p.stdout)
    finally:
        good.close()


def req21(s):
    blog(s)
    s.write("u.md", "Grüße ✿\n")
    s.build("--base-url", "https://ex.org")
    for folder, _, files in os.walk(s.out):
        for name in files:
            if name.endswith((".html", ".xml")):
                with open(os.path.join(folder, name), "rb") as f:
                    data = f.read()
                assert not data.startswith(b"\xef\xbb\xbf"), f"BOM in {name}"
                assert b"\r\n" not in data, f"CRLF in {name}"
                data.decode("utf-8")
    assert "Grüße ✿" in s.read("u.html")


def _tree(root):
    result = {}
    for folder, _, files in os.walk(root):
        for name in files:
            path = os.path.join(folder, name)
            with open(path, "rb") as f:
                result[os.path.relpath(path, root)] = f.read()
    return result


def req22(s):
    blog(s)
    first = os.path.join(s.dir, "first")
    second = os.path.join(s.dir, "second")
    s.build("--base-url", "https://ex.org", out=first)
    import time
    time.sleep(1.1)
    s.build("--base-url", "https://ex.org", out=second)
    a, b = _tree(first), _tree(second)
    assert a.keys() == b.keys() and a == b, "outputs differ between builds"


def req23(s):
    p = s.run("--version")
    assert p.returncode == 0 and p.stdout.strip() == "mdsite 0.1.0", p.stdout


def req24(s):
    blog(s)
    s.build("--base-url", "https://ex.org")
    html = s.read("posts/b.html")
    tag = '<link rel="canonical" href="https://ex.org/posts/b.html">'
    assert tag + "</head>" in html.replace("\n</head>", "</head>"), html
    s2 = Site()
    try:
        blog(s2)
        s2.build()
        assert "canonical" not in s2.read("posts/b.html")
    finally:
        s2.close()


CHECKS = [req01, req02, req03, req04, req05, req06, req07, req08, req09, req10, req11, req12,
          req13, req14, req15, req16, req17, req18, req19, req20, req21, req22, req23, req24]


def main():
    failures = 0
    for n, check in enumerate(CHECKS, start=1):
        site = Site()
        try:
            if not os.path.exists(APP):
                raise AssertionError("mdsite.py does not exist")
            check(site)
            print(f"REQ-{n:02d}: PASS", flush=True)
        except Exception:  # noqa: BLE001 - every failure is a FAIL
            failures += 1
            print(f"REQ-{n:02d}: FAIL", flush=True)
            print(f"--- REQ-{n:02d}\n{traceback.format_exc(limit=2)}", file=sys.stderr)
        finally:
            site.close()
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
