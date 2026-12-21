# mkconvert 4.0: Rust core

> **For agentic workers:** work task by task (`superpowers:executing-plans` or
> `superpowers:subagent-driven-development`), test first, one commit per task. Work in a detached
> worktree on a branch `rust-core`; `main` stays releasable as 3.x until Task 11.

**Goal:** mkconvert becomes a Rust library (crate, CLI, Python package) over actively maintained
Rust engines, called directly instead of through third-party Python bindings.

**Architecture:** a Cargo workspace like `phil65/jsonlscan`: a core crate with one option model and
one event model, engine modules behind it, and thin PyO3 / clap crates on top. All engines are
compiled in, so the machinery for optional backends (extras, availability checks, registries) goes.

**Tech stack:** Rust 2024 (MSRV 1.95), comrak 1.4, pulldown-cmark 0.13, mdream 2.3, htmd 0.8,
ammonia 4.2, PyO3 0.30 (abi3-py314 plus free-threaded wheels), maturin, clap 4.

Status (2026-12-21): tasks 1 to 11 are done on the branch `rust-core`; task 12 (mknodes, release) is open.
Where the result differs from the plan, the plan is corrected below.

## Why

- The Python bindings lag behind their crates: `comrak` 0.0.16 is built on comrak 0.54 (current:
  1.4.0), `htmd-py` 0.1.2 on htmd 0.5.4 (current: 0.8.1). `pyromark` is current.
- The pure-Python parsers have no user in our repos. The only dependent is mknodes, which uses
  `ComrakParser`; its Material and MyST rendering call Python-Markdown and markdown-it-py directly.
- Rust projects (docler-rs) can use the same options, events and converters.

## Engines

Measured 2026-12-21 through the crates (Linux x86_64, release build). Markdown: 988 files / 5.8 MB
from our repos, GFM options. "Spec": failures in the 652 CommonMark 0.31.2 examples and the 21
extension examples of the GFM spec. Commits: last 3 months.

| Markdown → HTML | Commits | Spec failures (CM / GFM) | MB/s | Decision |
|---|--:|---|--:|---|
| comrak 1.4.0 | 810 | 0 / 0 | 73 | **default**, most extensions, exact inline positions |
| pulldown-cmark 0.13.6 | 99 | 0 / 12 (mostly bare-URL autolinks, not supported) | 189 | **in**: fast |
| rushdown 0.20.0 | 46 | 0 / 0 | 50 (parser rebuilt per file) | later, if we want our own syntax extensions |
| ferromark 4.1.0 | 353 | 0 / 0 | 300 | wait: fork of ox-content, fourth major version in 10 months |
| ox-content 3.16.0 | 253 | 12 / 0 | 293 | wait |
| markdown-rs 1.0.0 | 0 | 0 / 1 | 6.5 | no: no commits since April 2025 |
| markdown-it 0.6.1 | 0 | not measured | | no: no commits since July 2024 |
| satteri | 69 | not measured | | no: pulldown-cmark fork, 148 dependencies, made for JS |

mordant is a fork of rushdown. ferromark and ox-content fail the whole document when it is nested
too deeply; all but comrak and pulldown-cmark turn an 18 KB table into 90 MB of HTML.

HTML → Markdown: six real web pages (2.5 MB) for speed. Round trip: the HTML of 593 cases (CommonMark
examples without the raw HTML sections, plus five GFM snippets) → Markdown → comrak → same HTML?
"Lenient" ignores whitespace and `<p>` in lists.

| HTML → Markdown | Commits | Round trip exact / lenient | MB/s | Decision |
|---|--:|---|--:|---|
| mdream 2.3.0 | 324 | 533 / 566 | 353 | **default**, streaming, no dependencies |
| htmd 0.8.1 | 107 | 547 / 560 | 66 | **in**: style options, `faithful` mode; needs a nesting limit |
| html-to-markdown-rs 4.1.0 | 749 | 515 / 523 (its defaults, without escaping) | 21 | no: 105 dependencies |
| fast_html2md 0.0.67 | 8 | 368 / 417 | 126 | no: breaks nested lists and tables |

Known gaps: htmd drops `<del>`, table alignment and task list checkboxes; mdream drops the checkboxes.

## Decisions

1. Same repository and PyPI name, version 4.0.0, no compatibility layer. The crate names `mkconvert`
   and `mkconvert-cli` are free on crates.io (checked 2026-12-21).
2. **Removed:** the backends cmarkgfm, mistune, markdown-it-py, marko, markdown2, Python-Markdown,
   mordant, html-to-markdown, markdownify, mdformat; all extras but `yaml`; `register_*`,
   `get_*_class`, `is_available`, `MissingDependencyError`.
3. **Kept:** `to_html`, `render`, `iter_events`, `iter_events_with_spans`, `to_markdown`,
   `format_markdown`, `sanitize`, `extract_title`, `extract_headings`, `split_front_matter`,
   `github_slug`, `Document`, the `events` dataclasses (nice with `match`), `on_unsupported`.
4. Engine names: `"comrak"`, `"pulldown-cmark"` (was `pyromark`), `"mdream"`, `"htmd"`. Without a
   name, the first engine that supports every option that is set is used (comrak supports all).
5. Python options become frozen, keyword-only stdlib dataclasses, so the package has no runtime
   dependencies: pydantic and `schemez` go (owner, 2026-12-21). They must keep working as pydantic
   submodels (owner), see "Options as pydantic submodels".
6. `slugify` is gone: heading ids are always GitHub's. The engines' own ids added nothing but
   differences. `emphasis_marker` is gone, too: neither converter supports it.
7. Python and CLI first. Node bindings only when something needs them.

### Options as pydantic submodels

pydantic reads `__pydantic_config__` and `Annotated` metadata from stdlib dataclasses, so the options
need no pydantic import. Checked with pydantic 2.14.4 on Python 3.14 and 3.15: nested validation from
dicts and JSON, `extra="forbid"`, dumps, `exclude_defaults`, and a JSON schema with descriptions.

```python
@dataclass(frozen=True, kw_only=True, slots=True)
class MarkdownOptions:
    """Common Markdown -> HTML options."""

    __pydantic_config__: ClassVar[dict[str, Any]] = {
        "extra": "forbid",
        "use_attribute_docstrings": True,  # docstrings -> JSON schema descriptions
    }

    tables: bool = False
    """GFM pipe tables."""
```

- `model_copy(update=...)` becomes `dataclasses.replace`, `Options.model_validate` becomes
  `TypeAdapter(Options).validate_python`.
- Limits (`wrap >= 1`) are checked in `__post_init__`, which pydantic runs too. `Annotated` is for metadata
  that should also reach the JSON schema; `annotated_types.Ge(1)` would be a dependency.
- Not covered: a dataclass built directly doesn't check types, and pydantic accepts such an instance
  as it is. The Rust side has to raise `TypeError` for `MarkdownOptions(tables="yes")` when it reads it.

## Layout

```
Cargo.toml                       workspace, versions, release profile
crates/mkconvert/src/
  lib.rs                         public API, re-exports
  options.rs                     MarkdownOptions, HtmlToMarkdownOptions, engine enums, unsupported()
  error.rs                       Error (thiserror)
  front_matter.rs                split_front_matter
  slug.rs                        github_slug, SlugRegistry
  event.rs                       Event, Tag, Span, ByteOffsets
  document.rs                    Document, TocEntry
  parse/{mod,comrak,pulldown}.rs one module per engine: render + events
  html/{mod,mdream,htmd}.rs      HTML -> Markdown
  format.rs                      Markdown -> Markdown (comrak)
  sanitize.rs                    ammonia with the "markdown" preset
crates/mkconvert-cli/            lib (`main_from_args`) + bin `mkconvert`, as in docler-rs
crates/mkconvert-py/             PyO3, `python/mkconvert/`, `tests/` (the ported pytest suite)
```

Core interface (names are fixed here, so tasks can be built independently):

```rust
pub enum MarkdownEngine { Comrak, PulldownCmark }
pub enum HtmlEngine { Mdream, Htmd }

pub fn render(text: &str, engine: MarkdownEngine, options: &MarkdownOptions) -> Document;
pub fn events(text: &str, engine: MarkdownEngine, options: &MarkdownOptions) -> Vec<(Event, Span)>;
pub fn to_markdown(html: &str, engine: HtmlEngine, options: &HtmlToMarkdownOptions) -> Result<String>;
pub fn format_markdown(text: &str, options: &MarkdownOptions, format: FormatOptions) -> String;
pub fn sanitize(html: &str, options: &SanitizeOptions) -> String;

impl MarkdownEngine { pub fn unsupported(self, options: &MarkdownOptions) -> Vec<&'static str>; }
impl HtmlEngine { pub fn unsupported(self, options: &HtmlToMarkdownOptions) -> Vec<&'static str>; }

pub struct Document { pub html: String, pub front_matter: Option<String>, pub headings: Vec<Heading> }
```

`Heading { level, text, id }` comes from the tree, so the regexes over rendered HTML
(`slugs.assign_heading_ids`, `document.extract_headings` inside `render`) go. `extract_headings(html)`
stays as a function for foreign HTML.

## Tasks

### 1. Record what 3.x does

- [x] `scripts/record_golden.py`: for every case in `tests/test_parsers.py::CASES`,
      `test_events.py`, `test_spans.py`, `test_slugs.py` and `test_converters.py`, write input,
      options and output of comrak, pyromark and htmd to `tests/golden/*.json`.
- [x] Run it on 3.0.1 with `uv sync --all-extras`, commit script and files.

Later tasks compare with these files. Each difference is either fixed or listed, with its reason,
in `docs/migration-4.md` (comrak 0.54 → 1.4 will cause some).

### 2. Workspace, options, errors

- [x] Copy `Cargo.toml` (workspace, profiles, lints), `ci.yml` and `release_*.yml` from jsonlscan, without the Node parts.
- [x] Failing tests in `options.rs`: `gfm()` sets exactly tables, strikethrough, autolinks, task
      lists; `PulldownCmark.unsupported(&gfm())` is `["autolinks"]`; `Comrak.unsupported` is empty
      with every option set; `Htmd` rejects `emphasis_marker: Underscore`.
- [x] Port the option structs one to one from `parsers/base.py` and `converters/base.py`, with their docs.
- [x] mdream's supported set: check each of our eight options against `mdream::types` and write a
      test per supported one.
- [x] `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass; commit.

### 3. Front matter and slugs

- [x] Port `split_front_matter` and its tests.
- [x] Port `github_slug` / `SlugRegistry`, tests from `tests/test_slugs.py`. Use the character class
      `[^\p{L}\p{M}\p{N}\p{Pc}\- ]`: Python's `\w` drops combining marks. Test: `हिन्दी` keeps its vowel signs.

### 4. comrak: HTML

- [x] Failing tests from the golden files, plus: ids with `raw_html: false`; `# A {#own .x}`; repeats
      get `-1`; headings in quotes and footnotes; `heading_id_prefix`.
- [x] Set ids in the tree, then render with a custom formatter. Not with `render.attributes`: comrak
      ignores it unless raw HTML is allowed. Checked with comrak 1.4.0 (feature `attributes`):

```rust
create_formatter!(HeadingFormatter, {
    NodeValue::Heading(ref heading) => |context, node, entering| {
        if entering {
            context.cr()?;
            write!(context, "<h{}", heading.level)?;
            if let Some(attrs) = &node.data().attrs {
                if let Some(id) = &attrs.id {
                    context.write_str(" id=\"")?;
                    context.escape(id)?;
                    context.write_str("\"")?;
                }
                if !attrs.classes.is_empty() {
                    context.write_str(" class=\"")?;
                    context.escape(&attrs.classes.join(" "))?;
                    context.write_str("\"")?;
                }
            }
            context.write_str(">")?;
        } else {
            writeln!(context, "</h{}>", heading.level)?;
        }
        return Ok(ChildRendering::HTML);
    },
});

// before rendering, for each heading in root.descendants():
let mut data = node.data_mut();
let attrs = data.attrs.get_or_insert_with(|| Box::new(Attributes::default()));
attrs.id.get_or_insert(registry.slug(&text));
```

      (`Attributes` is `#[non_exhaustive]`: start from `default()`.)

### 5. comrak: events with spans (new, 3.x had none)

- [x] Walk the tree and emit `Start` / `End` / leaf events. Differences to our event model:
  - tight lists: no `Paragraph` events inside the items (as the other parsers do);
  - `TaskItem` → `ListItem` + `TaskListMarker`; `Table` → add `TableHead` / `TableBody`;
  - `Math` and `MathBlock` → `Math { display }`; text in `Escaped` nodes joins its neighbours;
  - cells comrak fills in for short rows have an empty source range.
- [x] Spans: set `parse.sourcepos_chars = true`; positions are 1-based lines and columns, the end is
      inclusive. Convert with a table of line starts. Property test: for ASCII and non-ASCII input,
      every span is inside the text, children lie inside their parent, and the source of a `Code`
      event contains its text.
- [x] The event tests of `test_events.py` pass for comrak and pulldown-cmark with the same expected events.

### 6. pulldown-cmark

- [x] HTML: map options to `Options::ENABLE_*`; set ids by buffering a heading's events and replacing
      `Tag::Heading { id, .. }`; escape raw HTML events when `raw_html` is off.
- [x] Events: port `parsers/pyromark.py`; `into_offset_iter()` gives byte ranges, `ByteOffsets` turns
      them into character offsets once per document.

### 7. HTML → Markdown

- [x] mdream: defaults without clean-up plugins (mkconvert converts, it doesn't extract articles).
- [x] htmd: always set `NestingDepthLimit::Error(512)` and turn the error into `Error::TooDeep`. htmd
      recurses, and without the limit a few thousand nested elements abort the process. Test 300
      levels (works) and 5000 (error) for `<div>`, `<ul><li>`, `<blockquote>`, `<table>`; model: docler-rs
      `html_nested_too_deeply_is_an_error_not_a_crash`. The same input must not crash mdream or lose its text.
- [x] htmd's parser is quadratic in the depth (100 KB of nested `<div>`: 0.9 s, 1 MB: 105 s). Write that
      into the docs next to "untrusted input".

### 8. Format and sanitize

- [x] `format_markdown` with comrak's `format_commonmark` (`wrap` = `render.width`), front matter
      kept as is. Property test: formatting twice changes nothing, and the HTML stays the same.
- [x] `sanitize` with ammonia; port the preset from `utils.py` (tags, attributes, every `<input>` a
      disabled checkbox, `style` only `text-align`) and its tests.

### 9. Python package

- [x] `crates/mkconvert-py` as in jsonlscan; all work in `py.detach`, `gil_used = false`.
- [x] Python side: option dataclasses, `Document` (lazy `metadata` through PyYAML), event
      dataclasses. Rust returns compact tuples, Python builds the events.
- [x] `tests/test_pydantic.py` (pydantic is a dev dependency): every option class as a field of a
      `BaseModel`: dict and JSON round trip, unknown and wrong values rejected, a description for
      every field in the schema. A second test imports mkconvert and checks that pydantic isn't loaded.
- [x] A wrong type in a directly built options object raises `TypeError` naming the option.
- [x] `render_many` / `to_markdown_many` run in Rust on rayon and replace `convert_many`.
- [x] Port the pytest suite. `tests/test_spec.py`: all 652 CommonMark examples pass on both parsers, all 21 GFM
      ones on comrak and 9 on pulldown-cmark; the round trip stays at or above mdream 533 and htmd
      547 exact. Compare through CommonMark's `normalize.py`.

### 10. CLI

- [x] `html`, `markdown`, `format`, `events`, `compare`, `list` with today's flags; `main_from_args` is
      shared with the Python console script. Port `tests/test_cli.py`.

### 11. Switch over

- [x] Delete `src/mkconvert`, the old `pyproject.toml`, the copier files and old workflows.
- [x] Docs as in jsonlscan (`zensical.toml`, `docs/`): new `parsers.md`, `quirks.md`, `migration-4.md`; AGENTS.md, README.
- [x] `benchmark/bench_parsers.py` compares the engines with Python-Markdown and markdown-it-py as references.
- [ ] Gemini review over the whole branch (parsers, public API).

### 12. mknodes, then release

mknodes has `mkconvert[comrak]>=2.2.0` without a cap, so a 4.0 release reaches it at once.

- [ ] mknodes branch, tested against the unreleased wheel: `rendering/html.py::comrak` calls
      `mkconvert.to_html(...)`, the availability check and its test go, the extra becomes `mkconvert>=4`.
- [ ] **Owner action:** add the release workflows as Trusted Publishers on PyPI (`mkconvert`) and crates.io.
- [ ] Manual wheel run on all platforms, release 4.0.0, merge mknodes, release mknodes.

### Later

- docler-rs: use the `mkconvert` crate for HTML → Markdown instead of its own htmd setup.
- rushdown as a third parser if we want Material syntax (tabs, `!!!` admonitions) without Python-Markdown.
- Streaming HTML → Markdown (mdream has it).
- Look at ferromark / ox-content again once their API is stable.
