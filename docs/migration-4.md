# Coming from 3.x

mkconvert 4 is a Rust library. The engines are compiled in, so there are no extras to install
(except `yaml` for `Document.metadata`), and the pure Python parsers are gone.

| 3.x | 4 |
|---|---|
| `pip install "mkconvert[comrak]"` | `pip install mkconvert` |
| `ComrakParser(options).convert(text)` | `to_html(text, options=options)` |
| `get_parser("comrak", options).render(text)` | `render(text, options=options, parser="comrak")` |
| `parser="pyromark"` | `parser="pulldown-cmark"` |
| `to_html(text, spoiler=True)` | `to_html(text, options=MarkdownOptions(comrak=ComrakOptions(spoiler=True)))` |
| `to_markdown(html, hr_style="asterisks")` | `to_markdown(html, options=HtmlToMarkdownOptions(htmd=HtmdOptions(hr_style="asterisks")))` |
| `parser.convert_many(texts)` | `render_many(texts)` |
| `format_markdown(text, list_style="*")` | `format_markdown(text, list_marker="*")` |
| `sanitize(html, tags=..., attributes=...)` | `sanitize(html, extra_tags=..., extra_attributes=...)` |
| `options.model_copy(update={...})` | `dataclasses.replace(options, ...)` |

## Removed

- The parsers mistune, markdown-it-py, marko, markdown2, Python-Markdown, cmarkgfm and mordant,
  the converters html-to-markdown and markdownify, the formatter mdformat. Use the libraries
  directly.
- `register_parser`, `get_parser_class`, `list_parsers`, `is_available`, `MissingDependencyError`.
- `slugify`: heading ids are always GitHub's.
- `emphasis_marker`: neither converter supports it.
- comrak's `tagfilter` (removed in comrak itself; use `sanitize`), pyromark's `old_footnotes` and
  `highlight`.

## Different output

- An explicit id (`# Title {#own}`) is kept with `heading_ids`; 3.x replaced it with the slug.
- comrak's headings no longer contain an empty link to themselves.
- comrak supports `heading_attributes` and events with positions.
- pulldown-cmark supports `hard_breaks` and `raw_html=False`.
- Neighbouring `Text` events are joined.
- `to_markdown` ends with one line end.
- mdream is the default converter; it was htmd.
- Formatting writes display math on one line.
- Combining marks stay in heading ids (`हिन्दी`), as on GitHub.
