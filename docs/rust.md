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
