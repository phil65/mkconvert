# Known quirks

mkconvert maps one set of options onto many libraries, but the libraries still differ.
This page lists the differences and upstream limitations that mkconvert does not (or cannot)
smooth over, per backend. Versions are the ones mkconvert 3.0 was tested with.

`mkconvert compare doc.md --gfm` shows the HTML differences between all installed parsers for
your own documents.

## Parsers (Markdown → HTML)

### comrak (0.0.16)

- Not supported: `heading_attributes`.
- `wikilinks`: `[[Some Page]]` links to `Some%20Page`; `[[target|title]]` works.
- Blocking: comrak holds the GIL while rendering, so `convert_many` only runs it in parallel
  on a free-threaded Python.

### pyromark (0.10.9, pulldown-cmark)

- Not supported: `autolinks`, `hard_breaks`, `raw_html=False`, `mark`. No native heading ids
  (mkconvert makes them; `slugify=None` is unsupported).
- `superscript` / `subscript` follow emphasis rules: `a ^b^` works, intraword `x^2^` or `H~2~O`
  stays literal (comrak, mistune, markdown-it-py and Python-Markdown render those).
- Alerts render as `<blockquote class="markdown-alert-note">` without a title paragraph.
- Footnote references link to `#1` instead of a `fn`-prefixed id.

### mordant (0.11.0)

- Not supported: `alerts`, `smart_punctuation` (see below), `superscript`, `subscript`,
  `mark`, `wikilinks`.
- No `iter_events`: leaf nodes of its tree report empty text.
- `smart_punctuation` is left out because `ParseOptions(smart=True)` leaves `"quoted"` as `&quot;quoted&quot;`.
- Its own heading ids (`slugify=None`) are off: `# 1. Intro` becomes `-intro`, link targets
  end up in the id (`[link](x)` → `linkx`). The default GitHub ids don't have this problem.
- Type stubs miss some members (mkconvert works around them).

### cmarkgfm (2025.10.22)

- Not supported: `alerts`, `math`, `definition_lists`, `superscript`, `subscript`, `mark`,
  `heading_attributes`, `wikilinks`, `heading_ids` with `slugify=None`.
- No wheels for Python 3.15 yet: it builds from the sdist (needs a C compiler).
- cmark-gfm keeps global state while rendering: mkconvert serializes calls with a lock, so
  threads never run it in parallel.

### mistune (3.4)

- Not fully CommonMark compliant.
- `autolinks` links bare `https://` URLs only, not `www.` ones.
- Not supported: `alerts`, `smart_punctuation`, `heading_attributes`, `wikilinks`.
- Math renders as `\(x\)` inside `<span class="math">` (for MathJax).

### markdown-it-py (4.3 + mdit-py-plugins 0.7)

- Strikethrough renders as `<s>`, not `<del>`.
- Footnote references show as `[1]`; footnote definitions come at the end of the document,
  also in `iter_events` (pyromark reports them where they are written).
- Not supported: `mark`, `heading_attributes`, `wikilinks`.
- `iter_events_with_spans`: only block elements have spans; inline events get `None`.
- `heading_levels` only applies to its own heading ids (`slugify=None`).

### marko (2.2.6)

- `iter_events` reports a `Paragraph` inside tight list items (other parsers don't), and the
  text after a task list marker keeps its leading space (`" done"`).
- Not supported: `math`, `definition_lists`, `smart_punctuation`, `superscript`,
  `subscript`, `mark`, `heading_attributes`, `wikilinks`.
- Its own heading ids slug the escaped HTML and change when `python-slugify` is installed;
  mkconvert's ids (the default) are not affected.

### markdown2 (2.5.6)

- Not CommonMark compliant, and by far the slowest parser (about 1000x slower than pyromark).
- `wikilinks`: `[[Some Page]]` links to `/Some_Page/`; `[[target|title]]` is not supported.
- Not supported: `autolinks`, `math`, `definition_lists`, `superscript`, `subscript`, `mark`,
  `heading_attributes`.

### Python-Markdown (3.11 + pymdown-extensions 13.1)

- Not CommonMark compliant: a raw HTML block such as `<details>` keeps the Markdown inside it
  unrendered.
- `alerts` render as admonitions (`<div class="admonition note">`, via `pymdownx.quotes`).
- `wikilinks`: `[[Some Page]]` links to `/Some_Page/`; `[[target|title]]` is not supported.
- Its `[TOC]` links follow mkconvert's heading ids (they are rewritten along with the ids).

## Heading ids

- By default (`slugify=github_slug`) every parser gets the same ids from the visible heading
  text; footnote references, link targets and markup are left out.
- `slugify=None` gives each parser's own scheme, which differs: Python-Markdown and markdown2
  transliterate accents, Python-Markdown appends `_1` and markdown2 `-2` for repeats, mistune
  and Python-Markdown drop runs of punctuation (`c-c` instead of `c--c`).

## Formatters (Markdown → Markdown)

### comrak

- Puts `<!-- end list -->` between a list and a block right after it.
- Writes footnote definitions as `[^1]:` with the text indented on the next line.
- Normalizes `__strong__` / `_em_` to `**strong**` / `*em*`.

### mdformat (1.0)

- `definition_lists` (mdformat-deflist) escapes a `~` at the start of a paragraph, its
  definition marker: `~~strike~~` becomes `\~~strike~~`.
- No `math`: no dollar-math plugin works with mdformat 1.x.
- No `superscript`, `subscript`, `mark`, `wikilinks`.
- Keeps `__strong__` as written; pads table columns to align them.

## Converters (HTML → Markdown)

- **htmd**: no `emphasis_marker="_"`; no wheels for Python 3.15 (builds with Rust); holds the
  GIL.
- **html-to-markdown**: its own defaults don't escape `*` and `_` in text; mkconvert turns
  escaping on (as markdownify does) so the Markdown converts back to the same HTML. Without
  `bullets=`, every list level uses `bullet_marker` (the library cycles `-*+` by default).
- **markdownify**: no `code_block_style="indented"`, `code_fence`, `link_style="reference"`.

## Sanitizing

- `sanitize(html, preset="markdown")` keeps `id` attributes. Ids can shadow global
  JavaScript names (DOM clobbering); for untrusted input set a `heading_id_prefix`.
- Every `<input>` becomes a disabled checkbox under the `"markdown"` preset, so other form
  fields in raw HTML are turned into checkboxes rather than removed.
