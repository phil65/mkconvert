# AGENTS.md (`mkconvert`)

## Overview

`mkconvert` converts Markdown → HTML and HTML → Markdown with Rust engines behind common options:
comrak and pulldown-cmark, mdream and htmd; plus parse events with source positions, formatting and
sanitizing. A Rust crate, a CLI and a Python package. 3.x was a pure Python wrapper around many
libraries; `PLAN.md` has the reasons and measurements behind 4.0.

The docs site (`docs/`, `zensical.toml`, published by `docs.yml` to <https://phil65.github.io/mkconvert/>)
includes sections of the README (`<!-- --8<-- [start:name] -->` markers): edit the text there.
Preview with `uvx zensical serve`.

## Layout

- `crates/mkconvert/`: the library.
  - `options`: `MarkdownOptions`, `HtmlToMarkdownOptions`, the engine enums, `unsupported()`.
  - `parse/{comrak,pulldown}`: per engine `render` (HTML + headings) and `events`.
  - `html/{mdream,htmd}`: HTML → Markdown; `html/raw`: text of a page is no HTML in the Markdown; `html/headings`: headings of any HTML; `html/page`:
    Markdown, title and `<meta>` of a page (Rust only, used by docler-rs); `html/handlers`: our own
    htmd handlers.
  - `nesting`: which HTML is too deeply nested to be read by an HTML5 parser.
  - Cargo features `markdown`, `html`, `sanitize` gate whole modules; `options` is always there.
  - `event` (event model, byte → character offsets), `slug` (GitHub ids), `format`, `sanitize`,
    `front_matter`.
  - Tests: `tests/golden.rs` (output of 3.x, with the intended differences), `tests/behavior.rs`
    (what mkconvert promises on top of the engines), `tests/properties.rs` (events of any input).
- `crates/mkconvert-cli/`: the `mkconvert` command, as a library (`main_from_args`) and a thin binary.
- `crates/mkconvert-py/`: PyO3 bindings, PyPI `mkconvert`. abi3 wheels for CPython >= 3.14 plus
  free-threaded ones. The options and events are Python dataclasses; Rust reads the options'
  attributes (`src/options.rs`) and builds the events (`src/events.rs`).
  `tests/test_spec.py` runs the CommonMark and GFM examples.
- `scripts/bench.py`: speed, with pure Python parsers as references.

## Commands

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy -p mkconvert --no-default-features --features html --all-targets -- -D warnings   # also: markdown, sanitize
cargo test -p mkconvert -p mkconvert-cli
PROPTEST_CASES=20000 cargo test --release -p mkconvert --test properties

cd crates/mkconvert-py && uv sync && uv run pytest -q
uv sync --reinstall-package mkconvert   # after Rust changes
UV_PROJECT_ENVIRONMENT=.venv-ft uv sync -p 3.14t && UV_PROJECT_ENVIRONMENT=.venv-ft uv run -p 3.14t pytest -q
uv sync --group bench && uvx ty check python ../../scripts --python .venv
uvx ruff format crates/mkconvert-py scripts && uvx ruff check crates/mkconvert-py scripts   # from the root

uvx --python 3.14 --from "zensical>=0.1.6,<0.2" zensical build --clean --strict
```

## Adding an option

`options.rs` (field, default, `unsupported()`), the mapping in each engine, `_options.py` (with a
docstring: it becomes the JSON schema description), `mkconvert-py/src/options.rs`, `docs/options.md`,
and a case in `tests/test_markdown.py::CASES` or `tests/test_html.py::CASES` (they check that no
option is missing).

## Invariants

- **Both parsers give the same heading ids and the same events** for the same document, apart from
  `docs/quirks.md`. Ids are set on the tree / event stream before rendering, never in the HTML.
- **Options an engine lacks are reported by `unsupported()`**, not silently dropped.
- **No recursion over documents**: use `traverse()` / `find()`. Untrusted input must not overflow the
  stack, which aborts the whole process. htmd recurses itself, hence the limit in `nesting`,
  which every HTML5 parser here needs, as its time grows with the square of the depth.
- **The Python package has no dependencies**, and its options stay usable as pydantic submodels
  through `__pydantic_config__` (`tests/test_options.py`).
- comrak only renders attributes from the tree if raw HTML is allowed: headings go through
  `HeadingFormatter`.

## Specs

| Spec | URL | Targets | Code | Update check |
|---|---|---|---|---|
| CommonMark | https://spec.commonmark.org/ | the version in the file name | `crates/mkconvert-py/tests/data/commonmark-0.31.2.json` | https://spec.commonmark.org/changelog.txt |
| GitHub Flavored Markdown | https://github.github.com/gfm/ | the version in the file name (extensions, no tag filter) | `crates/mkconvert-py/tests/data/gfm-0.29.json` | same URL |
