# mkconvert

[![PyPI License](https://img.shields.io/pypi/l/mkconvert.svg)](https://pypi.org/project/mkconvert/)
[![Package status](https://img.shields.io/pypi/status/mkconvert.svg)](https://pypi.org/project/mkconvert/)
[![Monthly downloads](https://img.shields.io/pypi/dm/mkconvert.svg)](https://pypi.org/project/mkconvert/)
[![Distribution format](https://img.shields.io/pypi/format/mkconvert.svg)](https://pypi.org/project/mkconvert/)
[![Wheel availability](https://img.shields.io/pypi/wheel/mkconvert.svg)](https://pypi.org/project/mkconvert/)
[![Python version](https://img.shields.io/pypi/pyversions/mkconvert.svg)](https://pypi.org/project/mkconvert/)
[![Implementation](https://img.shields.io/pypi/implementation/mkconvert.svg)](https://pypi.org/project/mkconvert/)
[![Releases](https://img.shields.io/github/downloads/phil65/mkconvert/total.svg)](https://github.com/phil65/mkconvert/releases)
[![Github Contributors](https://img.shields.io/github/contributors/phil65/mkconvert)](https://github.com/phil65/mkconvert/graphs/contributors)
[![Github Forks](https://img.shields.io/github/forks/phil65/mkconvert)](https://github.com/phil65/mkconvert/forks)
[![Github Issues](https://img.shields.io/github/issues/phil65/mkconvert)](https://github.com/phil65/mkconvert/issues)
[![Github Issues](https://img.shields.io/github/issues-pr/phil65/mkconvert)](https://github.com/phil65/mkconvert/pulls)
[![Github Watchers](https://img.shields.io/github/watchers/phil65/mkconvert)](https://github.com/phil65/mkconvert/watchers)
[![Github Stars](https://img.shields.io/github/stars/phil65/mkconvert)](https://github.com/phil65/mkconvert/stars)
[![Github Repository size](https://img.shields.io/github/repo-size/phil65/mkconvert)](https://github.com/phil65/mkconvert)
[![Github last commit](https://img.shields.io/github/last-commit/phil65/mkconvert)](https://github.com/phil65/mkconvert/commits)
[![Github release date](https://img.shields.io/github/release-date/phil65/mkconvert)](https://github.com/phil65/mkconvert/releases)
[![Github language count](https://img.shields.io/github/languages/count/phil65/mkconvert)](https://github.com/phil65/mkconvert)
[![Github commits this month](https://img.shields.io/github/commit-activity/m/phil65/mkconvert)](https://github.com/phil65/mkconvert)
[![Package status](https://codecov.io/gh/phil65/mkconvert/branch/main/graph/badge.svg)](https://codecov.io/gh/phil65/mkconvert/)
[![PyUp](https://pyup.io/repos/github/phil65/mkconvert/shield.svg)](https://pyup.io/repos/github/phil65/mkconvert/)

[Read the documentation!](https://phil65.github.io/mkconvert/)

One API for many Markdown → HTML parsers (Rust and Python), with a common set of options
that maps onto every parser, parser-specific options on top, and the same pattern for
HTML → Markdown. Every backend is an optional extra: install only what you use.

## Installation

```bash
pip install "mkconvert[comrak]"            # Rust-based comrak (recommended)
pip install "mkconvert[pyromark,htmd-py]"  # pulldown-cmark parser + Rust HTML -> Markdown
```

Parser extras: `comrak`, `pyromark`, `mordant`, `cmarkgfm`, `mistune`, `markdown-it-py`
(markdown-it-py + mdit-py-plugins), `marko`, `markdown2`, `markdown` (Python-Markdown +
pymdown-extensions), and the deprecated `markdown_it_pyrs`.
HTML → Markdown: `htmd-py`, `html-to-markdown`, `markdownify`. Front matter as YAML: `yaml`. Markdown formatting: `comrak`,
`mdformat` (mdformat + GFM, footnote, deflist and alert plugins). Sanitizing: `nh3`.

| Parser | Python 3.14 | Python 3.15 | Notes |
|---|:-:|:-:|---|
| comrak (≥ 0.0.16) | ✓ wheels | ✓ abi3 wheels | also free-threaded (3.14t / 3.15t) |
| pyromark (≥ 0.10.9) | ✓ wheels | ✓ wheels | also free-threaded |
| cmarkgfm | ✓ wheels | sdist (needs a C compiler) | |
| mistune, markdown-it-py, marko, markdown2, Python-Markdown | ✓ | ✓ | pure Python |
| markdown-it-pyrs | ✗ | ✗ | **Deprecated**, removed in 3.0: unmaintained, wheels only up to 3.12, segfaults when built for 3.14+; the extra installs nothing there |

Which parser fits which Markdown dialect, and how fast they are on real documentation:
see [Parsers by dialect](https://phil65.github.io/mkconvert/parsers/).

## Quickstart

```python
import mkconvert
from mkconvert import MarkdownOptions

html = mkconvert.to_html("# Hello\n\n~~old~~ **new**", options=MarkdownOptions.gfm())

# Pick a parser, add common options and parser-specific ones:
html = mkconvert.to_html(
    "# Title\n\nx ^2^ ||secret||",
    parser="comrak",
    options=MarkdownOptions(heading_ids=True, footnotes=True, superscript=True),
    spoiler=True,  # comrak-specific
)

# Reuse a configured parser for many documents:
parser = mkconvert.get_parser("comrak", MarkdownOptions.gfm(math=True))
pages = [parser.convert(text) for text in ["# A", "# B"]]

# Or use the classes directly (typed, documented parameters):
from mkconvert import ComrakParser

html = ComrakParser(MarkdownOptions(tables=True), header_id_prefix="h-").convert("| a |\n|---|")
```

### Many documents

`convert_many` (on every parser, converter and formatter) converts a batch, in threads where
they actually run at the same time: on a free-threaded Python (3.14t), or with backends that
release the GIL (pyromark, mordant, html-to-markdown). Elsewhere it converts one after the
other. Results keep the input order; `workers=` overrides the thread count.

```python
parser = mkconvert.get_parser("pyromark", MarkdownOptions.gfm())
pages = parser.convert_many(texts)  # threads: pyromark releases the GIL
pages = parser.convert_many(texts, workers=1)  # sequential
```

Without `parser=`, the first installed parser is used, in this order: comrak, pyromark,
mordant, cmarkgfm, mistune, markdown-it-py, marko, markdown2, python-markdown, markdown-it-pyrs.
`mkconvert.list_parsers(available_only=True)` lists the installed ones. A missing package
raises `MissingDependencyError` naming the extra to install.

## Common options

`MarkdownOptions()` is plain CommonMark (all extensions off, raw HTML passed through),
except that a leading `---` front matter block is dropped (`front_matter=False` renders it).
`MarkdownOptions.gfm(**changes)` turns on tables, strikethrough, autolinks and task lists.

| Option | comrak | pyromark | markdown-it-pyrs | mordant | cmarkgfm | mistune | markdown-it-py | marko | markdown2 | python-markdown |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `tables` | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `strikethrough` | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `autolinks` | ✓ | – | ✓ | ✓ | ✓ | ✓¹ | ✓ | ✓ | – | ✓ |
| `task_lists` | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `footnotes` | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `heading_ids` | ✓ | – | ✓ | ✓ | – | ✓ | ✓ | ✓ | ✓ | ✓ |
| `alerts` | ✓ | ✓ | – | – | – | – | ✓ | ✓ | ✓ | ✓³ |
| `math` | ✓ | ✓ | – | ✓ | – | ✓ | ✓ | – | – | ✓ |
| `definition_lists` | ✓ | ✓ | ✓ | ✓ | – | ✓ | ✓ | – | – | ✓ |
| `superscript` | ✓ | ✓ | – | – | – | ✓ | ✓ | – | – | ✓ |
| `subscript` | ✓ | ✓ | – | – | – | ✓ | ✓ | – | – | ✓ |
| `mark` | ✓ | – | – | – | – | ✓ | – | – | – | ✓ |
| `heading_attributes` | – | ✓ | – | ✓ | – | – | – | – | – | ✓ |
| `wikilinks` | ✓⁴ | ✓⁴ | – | – | – | – | – | – | ✓ | ✓ |
| `hard_breaks` | ✓ | – | – | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `smart_punctuation` | ✓ | ✓ | ✓ | – | ✓ | – | ✓ | – | ✓ | ✓ |
| `raw_html=False` | ✓ | – | ✓ | ✓² | ✓² | ✓ | ✓ | ✓ | ✓ | ✓ |
| `front_matter` | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |

¹ bare `https://` URLs only, not `www.` ² raw HTML is omitted instead of escaped.
³ as admonitions (`pymdownx.quotes` callouts: `<div class="admonition note">`).
⁴ also `[[Page|Title]]`; python-markdown and markdown2 link `[[Some Page]]` to `/Some_Page/`,
comrak and pyromark to `Some%20Page`.

Each option is documented on `MarkdownOptions`. A parser's `supported_options` tells what it
can do (`mkconvert.get_parser_class("pyromark").supported_options`). Setting an option the
parser can't honour warns (`UnsupportedOptionWarning`) and is ignored;
`on_unsupported="raise"` raises `UnsupportedOptionError` instead, `"ignore"` stays quiet.

Each parser makes heading ids its own way (accents, punctuation, `-1` or `_1` for repeats). For
anchors that don't depend on the parser, pass a slug function: mkconvert then sets the ids
itself (in the HTML and in `iter_events`), unique with `-1`, `-2`, ..., and every parser
supports `heading_ids`. `github_slug` makes GitHub's anchors:

```python
from mkconvert import MarkdownOptions, github_slug, to_html

options = MarkdownOptions(heading_ids=True, slugify=github_slug)
to_html("# Ünïcode & Co\n\n# Ünïcode & Co", parser="pyromark", options=options)
# '<h1 id="ünïcode--co">Ünïcode &amp; Co</h1>\n<h1 id="ünïcode--co-1">...'
```

`raw_html=False` keeps raw HTML out of the output, but it is no sanitizer. For untrusted input
run the result through `mkconvert.sanitize(html, preset="markdown")` (nh3).

## Parser-specific options

Passed as keyword arguments to `to_html` / `get_parser` or the parser class:

| Parser | Options |
|---|---|
| `comrak` | `header_id_prefix`, `tagfilter`, `underline`, `spoiler`, `greentext`, `multiline_block_quotes`, `math_code`, `relaxed_autolinks`, `relaxed_tasklist_matching`, `default_info_string`, `github_pre_lang`, `full_info_string`, `sourcepos` |
| `pyromark` | `old_footnotes`, `highlight` |
| `markdown-it-pyrs` | `xhtml`, `sourcepos`, `plugins` (deprecated parser) |
| `markdown-it-py` | `plugins` (mdit-py-plugins, e.g. `admon_plugin`), `xhtml`, `heading_levels` |
| `mordant` | `xhtml`, `attributes`, `escaped_space`, `emoji`, `diagram`, `fenced_div`, `link_attributes`, `highlight`, `highlighting_theme`, `highlighting_mode` |
| `cmarkgfm` | `tagfilter`, `github_pre_lang`, `sourcepos` |
| `mistune` | `plugins` (names like `["abbr", "mark"]` or plugin objects such as directives) |
| `marko` | `extensions` (e.g. `["codehilite", "pangu"]`) |
| `markdown2` | `extras`, `highlight`, `html4tags` |
| `python-markdown` | `extensions`, `extension_configs`, `output_format` |

## HTML → Markdown

```python
from mkconvert import HtmlToMarkdownOptions, to_markdown

md = to_markdown("<h1>Title</h1><p><b>bold</b></p>")
md = to_markdown(
    html,
    converter="markdownify",
    options=HtmlToMarkdownOptions(heading_style="setext", skip_tags=("script", "style")),
    code_language="python",  # markdownify-specific
)
```

| Option | htmd | html-to-markdown | markdownify |
|---|:-:|:-:|:-:|
| `heading_style` (`"atx"`, `"setext"`) | ✓ | ✓ | ✓ |
| `bullet_marker` (`"-"`, `"*"`) | ✓ | ✓ | ✓ |
| `emphasis_marker` (`"*"`, `"_"`) | – | ✓ | ✓ |
| `code_block_style` (`"fenced"`, `"indented"`) | ✓ | ✓ | – |
| `code_fence` (`` "```" ``, `"~~~"`) | ✓ | ✓ | – |
| `line_break` (`"spaces"`, `"backslash"`) | ✓ | ✓ | ✓ |
| `link_style` (`"inline"`, `"reference"`) | ✓ | ✓ | – |
| `skip_tags` | ✓ | ✓ | ✓ |

Converter-specific options: htmd: `hr_style`, `link_reference_style`, `preformatted_code`,
`ul_bullet_spacing`, `ol_number_spacing`, `translation_mode`; html-to-markdown: `bullets`,
`autolinks`, `code_language`, `escape_asterisks`, `escape_underscores`, `escape_misc`,
`sub_symbol`, `sup_symbol`, `highlight_style`, `wrap`, `wrap_width`, `list_indent_width`,
`compact_tables`, `br_in_tables`, `keep_inline_images_in`, `strip_tags`, `preserve_tags`,
`exclude_selectors` (CSS), `base_url`, `hidden_content`, `output_format` (`"markdown"`,
`"djot"`, `"plain"`); markdownify: `bullets`,
`strip`, `convert`, `autolinks`, `default_title`, `code_language`, `code_language_callback`,
`escape_asterisks`, `escape_underscores`, `escape_misc`, `sub_symbol`, `sup_symbol`,
`table_infer_header`, `wrap`, `wrap_width`, `strip_document`, `strip_pre`,
`keep_inline_images_in`, `bs4_options`.

## Formatting Markdown

`format_markdown` normalizes Markdown source: list markers, emphasis and strong markers,
headings, code fences, table pipes. The common options say which syntax extensions to
recognize (so `MarkdownOptions.gfm()` keeps tables, task lists and strikethrough);
render-only options (`heading_ids`, `hard_breaks`, `smart_punctuation`, `raw_html`) are
ignored, and a front matter block is kept verbatim.

```python
from mkconvert import MarkdownOptions, format_markdown

md = format_markdown("Title\n=====\n\n* a\n* b\n", options=MarkdownOptions.gfm())
# "# Title\n\n- a\n- b\n"
md = format_markdown(text, formatter="mdformat", wrap=80, number=True)
```

| Formatter | Extra | Options | Notes |
|---|---|---|---|
| `comrak` | `comrak` | `wrap`, `list_style` | Rust, fast; all extension options |
| `mdformat` | `mdformat` | `wrap`, `number`, `end_of_line`, `extensions` | no `math`; aligns table columns |

A nice pair with HTML → Markdown: `format_markdown(to_markdown(html))` gives the same
Markdown style whatever converter produced it.

## Event stream

`iter_events` walks the parsed document as a flat stream of typed events (`Start` / `End`
around container tags such as `Heading` or `Link`, plus leaves like `Text`, `Code`,
`CodeBlock`, `Math`), the same for every parser that supports it: pyromark, mistune,
markdown-it-py, marko, python-markdown (and the deprecated markdown-it-pyrs).

```python
from mkconvert import events as ev, iter_events

for event in iter_events("# Title\n\nSee [docs](https://example.com).", parser="markdown-it-py"):
    if isinstance(event, ev.Start) and isinstance(event.tag, ev.Link):
        print(event.tag.url)
```

Texts are plain (entities decoded, no escapes); paragraphs in tight lists yield no
`Paragraph` events. `list_parsers(supports_iter=True)` lists the parsers.

`iter_events_with_spans` yields `(event, span)` pairs with the source position of each
event (pyromark: every event; markdown-it-py: block elements, `None` for inline ones). A
`Span` holds character offsets into the text you passed in (front matter included), and
`span.lines(text)` gives the 1-based line range:

```python
from mkconvert import iter_events_with_spans

for event, span in iter_events_with_spans(text, parser="pyromark"):
    if span and isinstance(event, ev.CodeBlock):
        print(span.lines(text), event.info)
```

## Documents

`render` returns a `Document`: the HTML plus what a page around it needs.

```python
from mkconvert import MarkdownOptions, github_slug, render

doc = render(text, options=MarkdownOptions(heading_ids=True, slugify=github_slug))
doc.html  # same as to_html(...); str(doc) too
doc.front_matter  # raw front matter block, or None
doc.metadata  # front matter parsed as YAML (`mkconvert[yaml]`), {} without one
doc.title  # text of the first <h1>
doc.headings  # [TocEntry(level=1, text="Intro", id="intro"), ...]
doc.toc  # the same headings nested: each holds the lower-level ones as children
```

`MarkdownParser.render` does the same for a configured parser.

## Helpers

- `sanitize(html, preset="default", extra_attributes=None, **nh3_options)`: clean HTML with
  nh3. nh3's defaults drop ids, classes, link titles and task list checkboxes;
  `preset="markdown"` keeps what Markdown parsers produce (heading and footnote ids, code
  language and alert classes, titles, checkboxes as disabled `<input type="checkbox">`,
  table alignment with only `text-align` styles) and still removes scripts, event handlers
  and `javascript:` URLs. `extra_attributes={"span": {"lang"}}` and nh3 options adjust either.
- `extract_title(html)`: text of the first `<h1>`, or `None`.
- `extract_headings(html)`: all headings as `TocEntry(level, text, id)`.
- `split_front_matter(text)`: `(front_matter, body)` for a leading `---` block.

## Command line

The `mkconvert` command (also `python -m mkconvert`) reads a file or stdin:

```bash
mkconvert html README.md --gfm -e footnotes,heading_ids -p comrak -o README.html
mkconvert html notes.md -p comrak -X spoiler=true    # parser-specific option (JSON value)
mkconvert markdown page.html -c html-to-markdown --skip-tags nav,footer
mkconvert format --check docs/*.md --gfm             # exit 1 if a file would change
mkconvert format -i docs/*.md --gfm --wrap 100       # rewrite in place
mkconvert events doc.md --spans                      # the event stream with offsets
mkconvert compare doc.md --gfm                       # diff the HTML of all installed parsers
mkconvert list -v                                    # backends, installed or not, and options
```

`-e` / `-d` turn common options on / off, `--slugify` gives GitHub-style heading ids, and
unsupported options are reported as warnings on stderr.

## Custom parsers

Subclass `MarkdownParser` (set `name`, `requires`, `extra`, `supported_options`, implement
`_render`) and register it with `mkconvert.register_parser`; likewise
`HtmlToMarkdownConverter` and `register_converter`.
