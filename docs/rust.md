# Rust

--8<-- "README.md:rust"

The full API reference is on [docs.rs/mkconvert](https://docs.rs/mkconvert).

An engine ignores options it doesn't support. Ask for them first, or let the options choose:

```rust
use mkconvert::{HtmlEngine, HtmlToMarkdownOptions, MarkdownEngine, MarkdownOptions};

let missing = MarkdownEngine::PulldownCmark.unsupported(&MarkdownOptions::gfm());
assert_eq!(missing, ["autolinks"]);
let engine = HtmlEngine::for_options(&HtmlToMarkdownOptions::default());
assert_eq!(engine, HtmlEngine::Mdream);
```

## A whole HTML page

`convert_page` also reads the title and the `<meta>` elements. With htmd it parses the page only once:

```rust
use mkconvert::{HtmlEngine, HtmlToMarkdownOptions, convert_page};

let html = "<title>Report</title><meta name=author content=Ada><h1>Hi</h1>";
let page = convert_page(html, HtmlEngine::Htmd, &HtmlToMarkdownOptions::default())?;
assert_eq!(page.markdown, "# Hi\n");
assert_eq!(page.title.as_deref(), Some("Report"));
assert_eq!(page.meta("author"), Some("Ada"));
```

## Fewer dependencies

Three features, all on by default, bring their engines:

| Feature | What | Engines |
|---|---|---|
| `markdown` | `render`, `events`, `format_markdown`, `github_slug` | comrak, pulldown-cmark |
| `html` | `to_markdown`, `convert_page`, `extract_headings`, `extract_title` | mdream, htmd |
| `sanitize` | `sanitize` | ammonia |

```bash
cargo add mkconvert --no-default-features --features html
```
