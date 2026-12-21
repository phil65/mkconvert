# mkconvert

[![PyPI](https://img.shields.io/pypi/v/mkconvert.svg)](https://pypi.org/project/mkconvert/)
[![crates.io](https://img.shields.io/crates/v/mkconvert.svg)](https://crates.io/crates/mkconvert)
[![CI](https://github.com/phil65/mkconvert/actions/workflows/ci.yml/badge.svg)](https://github.com/phil65/mkconvert/actions/workflows/ci.yml)

<!-- --8<-- [start:intro] -->
Markdown → HTML and HTML → Markdown with fast Rust engines behind one set of options. For Python,
Rust and the command line.

- **Markdown → HTML** with [comrak](https://github.com/kivikakk/comrak) (default, every option) or
  [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark) (faster)
- **Parse events with source positions**, the same for both parsers
- **HTML → Markdown** with [mdream](https://github.com/harlan-zw/mdream) (default) or
  [htmd](https://github.com/letmutex/htmd) (configurable output style)
- **Documents**: front matter, headings, title, nested table of contents, GitHub's heading ids
- **Formatting** Markdown and **sanitizing** HTML ([ammonia](https://github.com/rust-ammonia/ammonia))

The Python package has no dependencies.
<!-- --8<-- [end:intro] -->

[Documentation](https://phil65.github.io/mkconvert/) ·
[Coming from 3.x](https://phil65.github.io/mkconvert/migration-4/)

## Python

<!-- --8<-- [start:python] -->
```bash
pip install mkconvert   # Python 3.14+
```

```python
import mkconvert
from mkconvert import MarkdownOptions

mkconvert.to_html("**bold**")  # plain CommonMark
mkconvert.to_html("~~old~~", options=MarkdownOptions.gfm())  # GitHub Flavored Markdown

options = MarkdownOptions.gfm(footnotes=True, alerts=True, heading_ids=True)
doc = mkconvert.render("---\ntags: [a]\n---\n# Title\n\n## Part", options=options)
doc.html  # '<h1 id="title">Title</h1>\n<h2 id="part">Part</h2>\n'
doc.title, doc.toc, doc.front_matter

mkconvert.to_markdown("<h1>Hi</h1><p><b>you</b></p>")  # '# Hi\n\n**you**\n'
mkconvert.format_markdown("* a\n* b", wrap=80)  # '- a\n- b\n'
mkconvert.sanitize("<b>x</b><script>y</script>", preset="markdown")  # '<b>x</b>'
```

Walk through a document, with the place of everything in the source:

```python
from mkconvert import events as ev

for event, span in mkconvert.iter_events_with_spans("# Hi\n\nSee [docs](https://x.org).\n"):
    match event:
        case ev.Start(ev.Link(url=url)):
            print(url, span)  # https://x.org Span(start=10, end=31)
```

`render_many` and `to_markdown_many` convert many documents on all cores. Every function releases
the GIL, and there are wheels for free-threaded Python.
<!-- --8<-- [end:python] -->

## Command line

<!-- --8<-- [start:cli] -->
The Python package has the `mkconvert` command, too; without Python, `cargo install mkconvert-cli`.

```bash
mkconvert html README.md --gfm -e footnotes,heading_ids -o readme.html
curl -s https://example.org | mkconvert markdown --skip-tags nav,footer
mkconvert format --gfm --check docs/*.md   # -i rewrites the files
mkconvert events --spans README.md
mkconvert compare README.md --gfm          # where do the parsers differ?
mkconvert list
```
<!-- --8<-- [end:cli] -->

## Rust

<!-- --8<-- [start:rust] -->
```bash
cargo add mkconvert
```

```rust
use mkconvert::{MarkdownEngine, MarkdownOptions, render};

let options = MarkdownOptions { heading_ids: true, ..MarkdownOptions::gfm() };
let document = render("# Hello\n\n~~old~~ new", MarkdownEngine::Comrak, &options);
assert_eq!(document.html, "<h1 id=\"hello\">Hello</h1>\n<p><del>old</del> new</p>\n");
```
<!-- --8<-- [end:rust] -->

## License

MIT
