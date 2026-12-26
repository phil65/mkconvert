"""The functions of the package."""

# Imported at runtime, also those only used in annotations: `inspect.signature` evaluates these.
import warnings
from collections.abc import Iterable, Iterator, Mapping  # noqa: TC003
from typing import Literal

from mkconvert import _mkconvert
from mkconvert._document import Document, TocEntry
from mkconvert._options import (
    HtmlEngine,
    HtmlToMarkdownOptions,
    ListMarker,
    MarkdownEngine,
    MarkdownOptions,
)
from mkconvert.events import Event, Span  # noqa: TC001

OnUnsupported = Literal["warn", "raise", "ignore"]
"""What to do when options are set that the chosen engine doesn't support."""


class UnsupportedOptionError(ValueError):
    """Options were set that the chosen engine doesn't support."""


class UnsupportedOptionWarning(UserWarning):
    """Options were set that the chosen engine doesn't support; they are ignored."""


def _check(engine: str, unsupported: list[str], on_unsupported: OnUnsupported) -> None:
    if not unsupported or on_unsupported == "ignore":
        return
    msg = f"{engine!r} does not support option(s): {', '.join(unsupported)}"
    if on_unsupported == "raise":
        raise UnsupportedOptionError(msg)
    warnings.warn(f"{msg}; ignoring them", UnsupportedOptionWarning, stacklevel=4)


def _markdown(
    options: MarkdownOptions | None, parser: MarkdownEngine | None, on_unsupported: OnUnsupported
) -> tuple[MarkdownEngine, MarkdownOptions]:
    options = options or MarkdownOptions()
    engine, unsupported = _mkconvert.choose_parser(options, parser)
    _check(engine, unsupported, on_unsupported)
    return engine, options


def _html(
    options: HtmlToMarkdownOptions | None,
    converter: HtmlEngine | None,
    on_unsupported: OnUnsupported,
) -> tuple[HtmlEngine, HtmlToMarkdownOptions]:
    options = options or HtmlToMarkdownOptions()
    engine, unsupported = _mkconvert.choose_converter(options, converter)
    _check(engine, unsupported, on_unsupported)
    return engine, options


def _headings(headings: list[tuple[int, str, str | None]]) -> tuple[TocEntry, ...]:
    return tuple(TocEntry(*heading) for heading in headings)


def to_html(
    text: str,
    *,
    options: MarkdownOptions | None = None,
    parser: MarkdownEngine | None = None,
    on_unsupported: OnUnsupported = "warn",
) -> str:
    """Convert Markdown to HTML.

    Args:
        text: Markdown.
        options: Syntax extensions and output; `None` is plain CommonMark.
        parser: `None` takes the first one that supports the options: comrak.
        on_unsupported: What to do with options the parser doesn't support: `"warn"` and
            ignore them, `"raise"` an `UnsupportedOptionError`, or `"ignore"` them silently.
    """
    return _mkconvert.to_html(text, *_markdown(options, parser, on_unsupported))


def render(
    text: str,
    *,
    options: MarkdownOptions | None = None,
    parser: MarkdownEngine | None = None,
    on_unsupported: OnUnsupported = "warn",
) -> Document:
    """Convert Markdown to a `Document`: HTML, front matter, headings, table of contents.

    Takes the arguments of `to_html`.
    """
    engine, options = _markdown(options, parser, on_unsupported)
    html, front_matter, headings = _mkconvert.render(text, engine, options)
    return Document(html, front_matter, _headings(headings))


def render_many(
    texts: Iterable[str],
    *,
    options: MarkdownOptions | None = None,
    parser: MarkdownEngine | None = None,
    on_unsupported: OnUnsupported = "warn",
) -> list[Document]:
    """`render` for many texts at once, on all cores. The results are in the same order."""
    engine, options = _markdown(options, parser, on_unsupported)
    return [
        Document(html, front_matter, _headings(headings))
        for html, front_matter, headings in _mkconvert.render_many(list(texts), engine, options)
    ]


def iter_events(
    text: str,
    *,
    options: MarkdownOptions | None = None,
    parser: MarkdownEngine | None = None,
    on_unsupported: OnUnsupported = "warn",
) -> Iterator[Event]:
    """Yield the parse events of Markdown, see `mkconvert.events`.

    Takes the arguments of `to_html`.
    """
    engine, options = _markdown(options, parser, on_unsupported)
    return iter(_mkconvert.parse_events(text, engine, options, spans=False))


def iter_events_with_spans(
    text: str,
    *,
    options: MarkdownOptions | None = None,
    parser: MarkdownEngine | None = None,
    on_unsupported: OnUnsupported = "warn",
) -> Iterator[tuple[Event, Span]]:
    """Yield `(event, span)` pairs: each parse event with where it is in `text`.

    `Start` and `End` events of a container carry the span of the whole container.
    Takes the arguments of `to_html`.
    """
    engine, options = _markdown(options, parser, on_unsupported)
    return iter(_mkconvert.parse_events(text, engine, options, spans=True))


def to_markdown(
    html: str,
    *,
    options: HtmlToMarkdownOptions | None = None,
    converter: HtmlEngine | None = None,
    on_unsupported: OnUnsupported = "warn",
) -> str:
    """Convert HTML to Markdown.

    Args:
        html: HTML, a whole page or a part.
        options: Output style and what to leave out.
        converter: `None` takes the first one that supports the options: mdream, or htmd
            when an output style is set.
        on_unsupported: As for `to_html`.

    Raises:
        ValueError: htmd got elements nested more than 512 levels deep.
    """
    return _mkconvert.to_markdown(html, *_html(options, converter, on_unsupported))


def to_markdown_many(
    htmls: Iterable[str],
    *,
    options: HtmlToMarkdownOptions | None = None,
    converter: HtmlEngine | None = None,
    on_unsupported: OnUnsupported = "warn",
) -> list[str]:
    """`to_markdown` for many documents at once, on all cores, in the same order."""
    return _mkconvert.to_markdown_many(list(htmls), *_html(options, converter, on_unsupported))


def format_markdown(
    text: str,
    *,
    options: MarkdownOptions | None = None,
    wrap: int | None = None,
    list_marker: ListMarker = "-",
) -> str:
    """Normalize Markdown: list markers, emphasis, code fences, table pipes.

    A leading front matter block stays as it is. Reference links become inline links; the
    definitions no link refers to (also comments like `[//]: # (text)`) and unused footnotes are
    kept.

    Args:
        text: Markdown.
        options: Which syntax to recognize, so that e.g. tables stay tables. Options that only
            change the HTML (`heading_ids`, `hard_breaks`, `raw_html`, ...) are ignored.
        wrap: Wrap paragraphs at this width; `None` keeps the line breaks.
        list_marker: Marker of unordered list items.
    """
    return _mkconvert.format_markdown(text, options or MarkdownOptions(), wrap, list_marker)


def sanitize(
    html: str,
    *,
    preset: Literal["default", "markdown"] = "default",
    id_prefix: str = "",
    extra_tags: Iterable[str] = (),
    extra_attributes: Mapping[str, Iterable[str]] | None = None,
) -> str:
    """Remove everything from HTML that isn't allowed (with ammonia).

    Scripts, event handlers and `javascript:` URLs are removed always. Ids can shadow global
    JavaScript names (DOM clobbering). The `"default"` preset drops them; if you keep them, set
    `id_prefix`. `MarkdownOptions.heading_id_prefix` is not enough: it leaves out the ids in raw
    HTML and those of footnotes.

    HTML with elements nested more than 512 levels deep is escaped instead: its source is shown.
    So is HTML that would take very long for other reasons, e.g. a tag with thousands of attributes.

    Args:
        html: HTML to clean.
        preset: `"default"` drops ids, classes and checkboxes. `"markdown"` keeps what the
            parsers produce: ids, classes, titles, task list checkboxes (every `<input>`
            becomes a disabled checkbox), table alignment (`style` with only `text-align`),
            footnote sections and math markup.
        id_prefix: Put this in front of every id that doesn't start with it, and where attributes
            refer to ids (`#` links, `headers` of table cells, `for`, `aria-labelledby` etc.), e.g.
            `"user-"`.
        extra_tags: More tags to allow.
        extra_attributes: More attributes to allow, per tag; the key `"*"` means all tags. Links
            get `rel="noopener noreferrer"`, unless `rel` is allowed for `"a"` or `"*"`: then they
            keep their own.

    Raises:
        ValueError: `script` or `style` is to be allowed: they are always removed.
    """
    extra_tags = list(extra_tags)
    for tag in ("script", "style"):
        if tag in extra_tags or tag in (extra_attributes or {}):
            msg = f"<{tag}> is always removed and can't be allowed"
            raise ValueError(msg)
    attributes = {tag: list(names) for tag, names in (extra_attributes or {}).items()}
    return _mkconvert.sanitize(html, preset, list(extra_tags), attributes, id_prefix)


def extract_headings(html: str) -> list[TocEntry]:
    """All `<h1>` .. `<h6>` of any HTML in document order, as a flat list.

    The headings of rendered Markdown are in `Document.headings`. Those after elements nested more
    than 512 levels deep are left out.
    """
    return list(_headings(_mkconvert.extract_headings(html)))


def extract_title(html: str) -> str | None:
    """The text of the first `<h1>` of any HTML, or `None` if there is none."""
    return _mkconvert.extract_title(html)


def split_front_matter(text: str) -> tuple[str | None, str]:
    """Split a leading `---`-delimited front matter block off `text`.

    The block may end with `---` or `...`. It is returned unparsed (usually YAML). A byte
    order mark before it is dropped with it.

    Returns:
        `(front_matter, body)`; `front_matter` is `None` if there is none.
    """
    return _mkconvert.split_front_matter(text)


def github_slug(text: str) -> str:
    """GitHub's heading anchors: lowercase, punctuation dropped, each space becomes `-`."""
    return _mkconvert.github_slug(text)
