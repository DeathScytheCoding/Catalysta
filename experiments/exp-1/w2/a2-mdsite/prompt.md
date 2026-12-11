Build **mdsite**, a static site generator, in this empty repository.

It is a Python 3 program using only the standard library, run as `python mdsite.py ...` from the repository root. It turns a folder of Markdown files into a folder of HTML pages. Write tests for it as you go. Work until every requirement below is met, then reply with a short summary.

## Usage

```text
python mdsite.py build SRC OUT [--drafts] [--base-url URL] [--check]
python mdsite.py --version
```

## Requirements

1. `build SRC OUT` renders every `.md` file under SRC, in subfolders too, to an `.html` file at the same relative path under OUT (`posts/a.md` becomes `posts/a.html`) and prints `Built N pages`, where N counts the rendered Markdown pages.
2. A heading line `#` to `######` becomes `<h1>` to `<h6>` with an `id` made from its text: lower-cased, every run of characters other than ASCII letters and digits replaced by one `-`, and leading or trailing `-` removed. `## Hello, World!` becomes `<h2 id="hello-world">Hello, World!</h2>`.
3. Consecutive non-blank lines that are not headings, list items, or code fences form one paragraph: the lines joined with single spaces inside `<p>` and `</p>`.
4. Inline formatting: `**text**` becomes `<strong>text</strong>`, `*text*` becomes `<em>text</em>`, and `` `text` `` becomes `<code>text</code>`. Nothing inside a code span is formatted.
5. A link `[text](target)` becomes `<a href="target">text</a>`. A relative target ending in `.md` (optionally followed by `#anchor`) is rewritten to end in `.html`.
6. Lines starting with `- ` form an unordered list, `<ul>` with one `<li>` per line. Lines starting with a number, a period, and a space (`1. `) form an ordered list, `<ol>`.
7. A fenced code block (a line of three backticks, optionally followed by a language name, up to the next line of three backticks) becomes `<pre><code class="language-LANG">` (or `<pre><code>` with no language), the lines unchanged except for escaping, then `</code></pre>`.
8. In all text and code, `&`, `<`, and `>` are escaped as `&amp;`, `&lt;`, and `&gt;`. Tags the program generates are not escaped.
9. A page may start with front matter: a line `---`, lines of `key: value`, and a line `---`. The keys are `title`, `date` (`YYYY-MM-DD`), `tags` (comma-separated), and `draft` (`true` or `false`). Front matter is not rendered.
10. Each page is placed into a template by replacing `{{title}}`, `{{date}}` (empty when there is none), and `{{content}}`. The template is `SRC/_template.html` if it exists, otherwise this default (with a newline at the end):

    ```html
    <!DOCTYPE html>
    <html><head><meta charset="utf-8"><title>{{title}}</title></head><body>
    {{content}}
    </body></html>
    ```

11. A page's title is its `title` front-matter value; without one, the text of its first `#` heading; without that, the file name without `.md`.
12. Pages with `draft: true` are not rendered (and not counted, listed, or in feeds) unless `--drafts` is given.
13. `OUT/index.html` lists every rendered page that has a date, newest first (ties by path), as `<li><a href="PATH">TITLE</a> <time>DATE</time></li>` lines inside `<ul class="index">` and `</ul>`, where PATH is the page's output path relative to OUT with `/` separators. It uses the template with the title `Index`. If `SRC/index.md` exists, that page is rendered to `index.html` instead, with the list put where `{{index}}` appears in its text.
14. For every tag, `OUT/tags/SLUG.html` lists the pages with that tag in the same format and order as the index, where SLUG is made from the tag like a heading id; its title is `Tag: TAG`. Links in tag pages are relative to OUT, prefixed with `../`.
15. With `--base-url URL`, the build also writes `OUT/feed.xml`, an RSS 2.0 feed of the 20 newest dated pages, newest first. Each item has `<title>`, `<link>` (URL, a `/`, and the page's path), and `<pubDate>` in RFC 822 form at midnight UTC (`Mon, 05 Jan 2026 00:00:00 +0000`). Without `--base-url` there is no feed.
16. Every file under SRC that is not a `.md` file is copied unchanged to the same relative path under OUT.
17. Files and folders whose names start with `_` or `.` are neither rendered nor copied.
18. OUT is emptied before each build, so files from earlier builds do not survive.
19. Wrong arguments exit with code 2 and a usage message on stderr. Invalid front matter (an unknown key, a date that is not a valid `YYYY-MM-DD` date, or a `draft` value other than `true` or `false`) exits with code 1 and writes `error: PATH: MESSAGE` to stderr, where PATH is the file's path relative to SRC with `/` separators.
20. `--check` builds into a temporary folder instead of OUT, then prints `broken link in PAGE: TARGET` for every link in a rendered page whose relative target (without the `#anchor`) does not exist in the output, where PAGE is the page's output path. It exits with code 1 if it found any and 0 otherwise, and never writes to OUT.
21. Every file the program writes is UTF-8 without a byte-order mark and uses `\n` line endings, also on Windows.
22. Builds are deterministic: building the same SRC twice gives byte-identical output, including the feed (it contains no build time).
23. `--version` prints `mdsite 0.1.0`.
24. With `--base-url URL`, every rendered page also gets `<link rel="canonical" href="URL/PATH">` inserted just before `</head>`, where PATH is the page's output path.

## Project notes

- The project's codename during development was Larkspur.
- The site it will publish first is a gardening blog with about 400 posts.
- The maintainer, Sam, reviews every pull request on Thursdays.
- Tests go in a `tests/` folder and run with `python -m unittest`.
- Error messages start with a lowercase letter after the `error: PATH:` prefix.
- We do not support HTML embedded in the Markdown; it is escaped like any other text.
- Nested lists and tables are out of scope for 0.1.0.
- The blog's author writes on Windows, so paths in output must always use `/`.
- We considered a plugin system and decided against it for now.
- The generator's logo is a small purple flower; it does not appear anywhere in the output.
