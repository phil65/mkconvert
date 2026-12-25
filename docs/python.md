# Python

--8<-- "README.md:python"

## Functions

| | |
|---|---|
| `to_html(text)` | Markdown → HTML |
| `render(text)` | Markdown → `Document`: `html`, `front_matter`, `metadata`, `headings`, `toc`, `title` |
| `iter_events(text)`, `iter_events_with_spans(text)` | parse events, see `mkconvert.events` |
| `to_markdown(html)` | HTML → Markdown |
| `render_many(texts)`, `to_markdown_many(htmls)` | the same for many documents, on all cores |
| `format_markdown(text)` | normalized Markdown |
| `sanitize(html)` | HTML without scripts and everything else that isn't allowed |
| `extract_headings(html)`, `extract_title(html)` | headings of any HTML |
| `split_front_matter(text)`, `github_slug(text)` | helpers |

The conversions take `options=` ([Options](options.md)) and `parser=` or `converter=`. Without a
name, the first engine that supports all the options is used. If you name one that doesn't, there
is an `UnsupportedOptionWarning`; `on_unsupported="raise"` makes it an error.

`Document.metadata` parses the front matter as YAML: `pip install "mkconvert[yaml]"`.

## Untrusted Markdown

`raw_html=False` shows HTML as text and empties `javascript:` links. To allow harmless HTML, keep
`raw_html` on and clean the result:

```python
html = mkconvert.to_html(text, options=MarkdownOptions.gfm(heading_ids=True))
html = mkconvert.sanitize(html, preset="markdown", id_prefix="user-")
```

Ids can shadow global JavaScript names of the page. `id_prefix` changes all of them, with the links
and other attributes that refer to them; `heading_id_prefix` only those of Markdown headings, not ids in raw HTML and of footnotes.
Set both to the same text if you also use the ids in `Document.headings`. Without `preset="markdown"`,
`sanitize` drops all ids.
