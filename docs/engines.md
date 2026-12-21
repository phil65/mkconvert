# Engines

## Markdown → HTML

| | comrak | pulldown-cmark |
|---|---|---|
| Options | all | all but `autolinks`, `mark` and the `comrak` ones |
| CommonMark 0.31.2 examples | 652 of 652 | 652 of 652 |
| GFM extension examples | 21 of 21 | 9 of 21 (no bare URLs) |
| Speed | 45 MB/s | 70 MB/s |
| Speed, `render_many` on 16 threads | 155 MB/s | 165 MB/s |

Take **comrak** unless speed matters more than bare-URL links.

Speed is measured from Python on 988 Markdown files (5.8 MB) with GFM options, on an AMD Ryzen 7
PRO 7840U. On the same files markdown-it-py reaches 1.8 MB/s and Python-Markdown 1.1 MB/s. The
files are small (6 KB on average); large ones convert faster per byte.

## HTML → Markdown

| | mdream | htmd |
|---|---|---|
| Options | `skip_tags` | all but `bullet_marker="+"` |
| Round trip | 526 of 588 | 545 of 588 |
| Speed | 175 MB/s | 25 MB/s |

Round trip: how many of the CommonMark spec's HTML examples (without the raw HTML ones) are the same
after HTML → Markdown → HTML. mdream also keeps strikethrough and table alignment, which htmd drops.

Take **mdream**, or **htmd** if you need another output style, or HTML kept where Markdown has no
syntax for it (`HtmdOptions(translation_mode="faithful")`).

## Material for MkDocs and MyST

Neither parser knows the syntax of Material for MkDocs (`!!! note`, `=== "Tab"`) or MyST
directives. Use Python-Markdown with pymdown-extensions, or markdown-it-py with its MyST plugins.

## Measure yourself

`scripts/bench.py` in the repository measures all this on your own files.
