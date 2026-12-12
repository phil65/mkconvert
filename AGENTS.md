# AGENTS.md

## Overview

`mkconvert` is one API over many Markdown -> HTML parsers (Rust: comrak, pyromark, mordant,
markdown-it-pyrs (deprecated); C: cmarkgfm; Python: mistune, markdown-it-py, marko, markdown2,
Python-Markdown) and three HTML -> Markdown converters (htmd, html-to-markdown, markdownify).
A common, typed option model maps onto every backend; each backend adds its own keyword-only
options. Every backend is an optional extra.

## Architecture

- `src/mkconvert/__init__.py`: public API re-exports. Must stay importable with **no extras
  installed**: backends import their library inside `__init__`/`convert`.
- `src/mkconvert/_core.py`: `Options` (frozen pydantic base; `changed()` = non-default fields),
  `Backend[O]` ABC (`name`, `requires`, `extra`, `supported_options`, `is_available()`,
  `unsupported()`, option check with `on_unsupported` = warn/raise/ignore, `convert_many()`
  with `default_workers()` from `releases_gil` / `serialized` / `is_free_threaded()`), `Registry`, errors
  (`MissingDependencyError`, `UnsupportedOptionError`, `UnsupportedOptionWarning`).
- `src/mkconvert/parsers/base.py`: `MarkdownOptions` (defaults = plain CommonMark, raw HTML on)
  and `MarkdownParser` (`convert()` strips front matter generically, then calls `_render()`;
  `iter_events()` does the same for `_iter_events()` when `supports_iter = True`;
  `iter_events_with_spans()` for `_iter_events_with_spans()` when `supports_spans = True`,
  shifting the spans past the stripped front matter. `LineOffsets` / `ByteOffsets` turn line
  ranges / UTF-8 byte offsets into character `Span`s).
- `src/mkconvert/events.py`: frozen dataclass `Event` / `Tag` types (`Start`, `End`, `Text`,
  `Code`, `CodeBlock`, etc.) yielded by `iter_events()`, and `Span` (character offsets).
- `src/mkconvert/parsers/<backend>.py`: one `MarkdownParser` subclass per backend. It maps the
  common options onto the library once in `__init__`; `supported_options` lists the common
  options it can set to a non-default value. `parsers/__init__.py` holds the registry; its
  order is the preference when no parser is named.
- `src/mkconvert/converters/`: same pattern for HTML -> Markdown (`HtmlToMarkdownOptions`,
  `HtmlToMarkdownConverter`, `htmd.py`, `html_to_markdown.py`, `markdownify.py`).
- `src/mkconvert/formatters/__init__.py`: Markdown -> Markdown (`format_markdown`).
  `MarkdownFormatter` takes `MarkdownOptions` (which syntax to recognize; render-only options
  are dropped in `unsupported()`) and keeps front matter verbatim; `ComrakFormatter`
  (`render_commonmark`), `MdformatFormatter` (mdformat + plugins).
- `src/mkconvert/api.py`: `to_html`, `to_markdown`, `format_markdown`, `get_parser`,
  `get_converter`, `get_formatter`, `get_*_class`, `list_*`, `register_*`.
- `src/mkconvert/document.py`: `Document` (html, raw front matter, lazily: `metadata` via
  PyYAML, `headings`, nested `toc`, `title`), `TocEntry`, `extract_headings`.
  `MarkdownParser.render()` builds it; `convert()` is `render().html`.
- `src/mkconvert/slugs.py`: `github_slug`, and the passes behind `MarkdownOptions.slugify`:
  `assign_heading_ids` (rewrites `<hN>` ids in the HTML, plus `href="#old"` permalinks inside
  the heading) and `assign_event_ids` (buffers each heading's events). Applied in
  `MarkdownParser.convert` / `iter_events*`; `unsupported()` drops `slugify` and, with it,
  `heading_ids`, so every parser gets ids.
- `src/mkconvert/cli.py` (+ `__main__.py`): argparse CLI, entry point `mkconvert`
  (`[project.scripts]`): `html`, `markdown`, `format`, `events`, `compare`, `list`. Not
  imported by `mkconvert/__init__.py`.
- `src/mkconvert/utils.py`: `split_front_matter`, `extract_title` (stdlib `HTMLParser`),
  `sanitize` (nh3; `preset="markdown"` adds `MARKDOWN_TAGS` / `MARKDOWN_ATTRIBUTES`, forces
  every `<input>` to a disabled checkbox and filters `style` to `text-align`).
- `benchmark/bench.py` + `benchmark/cases/*.txt`: parser speed comparison (not shipped).
- `benchmark/bench_parsers.py`: speed + fidelity per Markdown dialect on a documentation
  corpus (mknodes manual per flavour) and synthetic stress docs; results in `docs/parsers.md`.

## Where to look

| Task | Location |
|------|----------|
| Add a Markdown backend | new `src/mkconvert/parsers/<name>.py`, register in `parsers/__init__.py`, export in `__init__.py`, add an extra in `pyproject.toml`, README table |
| Add a common option | field on `MarkdownOptions`, map it in every parser that can, add to their `supported_options`, add a case to `tests/test_parsers.py::CASES` |
| HTML -> Markdown | `src/mkconvert/converters/` |
| Markdown formatting | `src/mkconvert/formatters/__init__.py` |
| Tests | `tests/` (`conftest.py` parametrizes over all registered backends, skipping missing ones) |
| CI | `.github/workflows/build.yml`, `.github/workflows/documentation.yml` |

## Commands

```bash
uv sync --all-extras                 # setup
uv run pytest                        # tests
uv run ruff check . && uv run ruff format --check .
uv run ty check                      # type check (src only); warnings fail too
uv run deptry src                    # undeclared / unused dependencies
uv run mknodes build                 # docs (README is the index page)
uvx duty lint                        # ruff fix + format + ty (tasks in duties.py)
uv build
```

CI (`build.yml`): one `lint` job (ruff, ty) and a `test` job (`pytest -n auto`) on Python 3.14,
3.15 and 3.16 across Linux/macOS/Windows with `uv sync --all-extras --no-group docs`; 3.16 and the
free-threaded 3.14t job are `continue-on-error`. Branch pushes run a reduced matrix, tags / PRs /
the weekly run the full one. Pre-commit hooks run ruff/ty on commit and pytest on `pre-push`.

## Conventions

- No `from __future__ import annotations` (PEP 649; banned via ruff TID251); ruff line length 100, Google docstrings.
- Optional libraries are imported inside methods, never at module level of anything imported by
  `mkconvert/__init__.py`. Availability flags use `importlib.util.find_spec(...)`.
- Tests for optional backends must skip (fixtures in `conftest.py` or `pytest.importorskip`).
- Typing via ty; use targeted `# ty: ignore[rule]` only for stub-less compiled modules (htmd)
  or stubs that miss members (markdownify).

## Pitfalls

- Copier-managed project (`.copier-answers.yml`, template `copier-phil65`). Don't hand-edit
  template-owned files/sections; add dependencies below the `# Only add below (Copier)` markers.
  ruff/ty versions are pinned in the `lint` group by the template, don't bump them here.
- `markdown_it_pyrs` is deprecated (remove in 3.0): 0.4.0 is unmaintained, has wheels only up
  to cp312 and segfaults when built for 3.14+, so its extra is limited to
  `python_version < '3.14'` (ty is told via `[tool.ty.analysis] allowed-unresolved-imports`).
  The parser warns (`DeprecationWarning`) and comes last in the registry.
- comrak >= 0.0.16 and pyromark >= 0.10.6 have wheels for 3.14 and 3.15 (incl. free-threaded).
- markdown-it-py needs >= 4.1 (built-in task lists / alerts); autolinks, footnotes, heading
  ids, math and definition lists come from mdit-py-plugins (>= 0.6 for `gfm_autolink`).
- Python-Markdown `alerts` come from `pymdownx.quotes` callouts (pymdown-extensions >= 10.20),
  rendered as admonitions; the events walk maps `div.admonition` to `Alert` only then. The
  walk skips the `prettify` treeprocessor (it only adds layout newlines).
- mistune and marko heading ids are deduplicated by mkconvert (`_add_heading_ids` hook,
  `_UniqueHeadingIdsMixin`): upstream repeats the slug.
- `comrak>=0.0.15` is required: heading ids are set via `header_id_prefix` (string prefix).
- pyromark cannot escape raw HTML, autolink or add heading ids; markdown-it-pyrs has no
  `disable()`, so the parser starts from the `zero` preset and enables CommonMark rules.
- `mordant` (0.11.0): ships `cp311-abi3` wheels (works on 3.14+). Revisit when upgraded:
  - `supports_iter` is `False` because leaf `Node` objects (`Text`, `CodeSpan`, `HtmlBlock`,
    `RawHtml`, `Math`) return `""` for `.text` (only container nodes populate `.text`).
  - `smart_punctuation` is omitted because `ParseOptions(smart=True)` leaves `"quoted"` as
    `&quot;quoted&quot;` instead of curly quotes.
  - `mordant/__init__.pyi` omits `GfmFeature` enum members and `GfmOptions.none()`, so
    `parsers/mordant.py` uses targeted `# ty: ignore[missing-attribute]`.
- html-to-markdown (>= 4.0): the class is `HtmlToMarkdownRsConverter` (`HtmlToMarkdownConverter`
  is the base class). `convert()` returns a `ConversionResult`; `extract_metadata` is turned
  off since only `.content` is used. Its own defaults don't escape `*` / `_`; mkconvert turns
  both on (as markdownify does) so the output round-trips.
- mdformat: `mdformat-deflist` escapes a leading `~` (its definition marker), so `~~strike~~`
  at the start of a paragraph gets `\~~` when `definition_lists` is on. No dollar-math plugin
  works with mdformat 1.x, so `math` is unsupported. comrak's formatter puts
  `<!-- end list -->` between a list and a following block.
- `releases_gil` is measured, not documented upstream: pyromark, mordant and
  html-to-markdown run in parallel threads on a GIL build; comrak, cmarkgfm and htmd don't.
  `serialized` marks backends whose `convert` holds a lock (cmarkgfm, marko, markdown2,
  python-markdown): `convert_many` stays sequential for them.
- `schemez` is an intentionally kept (unused) dependency; deptry ignores it.
