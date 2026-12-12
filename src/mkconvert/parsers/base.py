"""Common options and base class for Markdown -> HTML parsers."""

from abc import abstractmethod
from bisect import bisect_left
import html
from itertools import accumulate
import re
from typing import TYPE_CHECKING, Any, ClassVar, Self

from mkconvert._core import Backend, Options
from mkconvert.document import Document
from mkconvert.events import Span
from mkconvert.slugs import Slugify, assign_event_ids, assign_heading_ids, github_slug
from mkconvert.utils import split_front_matter


if TYPE_CHECKING:
    from collections.abc import Iterator

    from mkconvert.events import Event


_ENTITY_RE = re.compile(r"&(?:#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[A-Za-z][A-Za-z0-9]{1,31});")


def decode_entities(text: str) -> str:
    """Decode the entity and numeric character references in `text` (`&amp;` -> `&`).

    Only complete references (with the `;`) count, as in CommonMark: `&copy` stays.
    For event texts of parsers whose tree keeps the source's references.
    """
    if "&" not in text:
        return text
    return _ENTITY_RE.sub(lambda m: html.unescape(m.group()), text)


class MarkdownOptions(Options):
    """Common Markdown -> HTML options, mapped onto every parser.

    The defaults are plain CommonMark (every extension off, raw HTML passed through),
    except that a leading front matter block is dropped.
    Check `MarkdownParser.supported_options` for what a parser can enable.
    """

    tables: bool = False
    """GFM pipe tables."""
    strikethrough: bool = False
    """`~~text~~` -> `<del>` (or `<s>`)."""
    autolinks: bool = False
    """Link bare URLs (`https://...`, `www.`) like GFM's autolink extension."""
    task_lists: bool = False
    """`- [x] item` -> list items with checkboxes."""
    footnotes: bool = False
    """`text[^1]` references and `[^1]: ...` definitions."""
    heading_ids: bool = False
    """Add slug `id` attributes to headings."""
    slugify: Slugify | None = github_slug
    """How heading ids are made from the heading text (with `heading_ids`).

    mkconvert sets the ids itself, unique with `-1`, `-2`, ... suffixes, in the HTML and in
    `iter_events`, so they are the same for every parser and every parser supports
    `heading_ids`. The default makes GitHub's anchors. `None` keeps the parser's own scheme,
    which differs between parsers (accents, punctuation, `-1` / `_1` for repeats) and which
    only some parsers have.
    """
    heading_id_prefix: str = ""
    """Put this in front of every heading id (with `heading_ids`), e.g. `"h-"`."""
    alerts: bool = False
    """GitHub alerts: `> [!NOTE]`, `> [!WARNING]`, ..."""
    math: bool = False
    """`$inline$` and `$$display$$` math, rendered as markup for MathJax / KaTeX."""
    definition_lists: bool = False
    """`Term` followed by `: definition` lines -> `<dl>`."""
    superscript: bool = False
    """`^text^` -> `<sup>`."""
    subscript: bool = False
    """`~text~` -> `<sub>` (with `strikethrough`, `~~text~~` stays `<del>`)."""
    mark: bool = False
    """`==text==` -> `<mark>`."""
    heading_attributes: bool = False
    """`# Heading {#id .class}`: explicit id and classes for a heading."""
    wikilinks: bool = False
    """`[[Page]]` -> a link to `Page` (the URL form depends on the parser)."""
    hard_breaks: bool = False
    """Render every newline inside a paragraph as `<br>`."""
    smart_punctuation: bool = False
    """Typographic quotes, dashes and ellipses."""
    raw_html: bool = True
    """Pass raw HTML through. `False` escapes or omits it (parser-dependent).

    This is not a sanitizer: use `mkconvert.sanitize` for untrusted input.
    """
    front_matter: bool = True
    """Drop a leading `---`-delimited front matter block instead of rendering it.

    On by default: almost every Markdown file with a leading `---` block means front
    matter, not a horizontal rule followed by a heading.
    """

    @classmethod
    def gfm(cls, **changes: Any) -> Self:
        """GitHub Flavored Markdown: tables, strikethrough, autolinks and task lists.

        Args:
            changes: Further options to set, e.g. `footnotes=True`.
        """
        values: dict[str, Any] = dict(
            tables=True, strikethrough=True, autolinks=True, task_lists=True
        )
        return cls(**(values | changes))


class MarkdownParser(Backend[MarkdownOptions]):
    """Base class for Markdown -> HTML parsers.

    Subclasses take `MarkdownOptions` plus their own keyword-only options, map them onto
    the wrapped library once in `__init__` and implement `_render`.
    """

    options_class: ClassVar[type[MarkdownOptions]] = MarkdownOptions
    supports_iter: ClassVar[bool] = False
    """Whether this parser implements `iter_events`."""
    supports_spans: ClassVar[bool] = False
    """Whether this parser implements `iter_events_with_spans`."""

    @classmethod
    def unsupported(cls, options: Options) -> set[str]:
        """Names of the options in `options` this parser cannot honour.

        With a `slugify` function mkconvert makes the heading ids, so every parser supports
        `heading_ids` and `heading_id_prefix`.
        """
        unsupported = super().unsupported(options) - {"slugify"}
        if isinstance(options, MarkdownOptions) and options.slugify is not None:
            unsupported -= {"heading_ids", "heading_id_prefix"}
        return unsupported

    def convert(self, text: str) -> str:
        """Convert Markdown `text` to HTML."""
        return self.render(text).html

    def render(self, text: str) -> Document:
        """Convert Markdown `text` to a `Document`: HTML, front matter, title, headings."""
        front_matter = None
        if self.options.front_matter:
            front_matter, text = split_front_matter(text)
        html = self._render(text)
        if self.options.heading_ids and (slugify := self.options.slugify) is not None:
            html = assign_heading_ids(html, slugify, prefix=self.options.heading_id_prefix)
        return Document(html=html, front_matter=front_matter)

    def iter_events(self, text: str) -> Iterator[Event]:
        """Yield parsed Markdown events for `text`.

        Only supported by parsers with `supports_iter = True` (`pyromark`, `mistune`,
        `markdown-it-py`, `marko`, `python-markdown`).

        Raises:
            NotImplementedError: This parser does not expose an event/AST API.
        """
        if not self.supports_iter:
            msg = f"{self.name!r} does not support iter_events()"
            raise NotImplementedError(msg)
        if self.options.front_matter:
            _, text = split_front_matter(text)
        events = self._iter_events(text)
        if self.options.heading_ids and (slugify := self.options.slugify) is not None:
            prefix = self.options.heading_id_prefix
            pairs = assign_event_ids(((e, None) for e in events), slugify, prefix=prefix)
            return (event for event, _ in pairs)
        return events

    def iter_events_with_spans(self, text: str) -> Iterator[tuple[Event, Span | None]]:
        """Yield `(event, span)` pairs: each event with where it is in `text`.

        `Start` and `End` events of a container carry the container's span. A span is
        `None` where the parser has no position: markdown-it-py only knows the lines of
        block elements, not of inline ones.
        Only supported by parsers with `supports_spans = True` (`pyromark`,
        `markdown-it-py`).

        Raises:
            NotImplementedError: This parser does not report source positions.
        """
        if not self.supports_spans:
            msg = f"{self.name!r} does not support iter_events_with_spans()"
            raise NotImplementedError(msg)
        offset = 0
        if self.options.front_matter:
            _, body = split_front_matter(text)
            offset = len(text) - len(body)
            text = body
        pairs = self._iter_events_with_spans(text)
        if self.options.heading_ids and (slugify := self.options.slugify) is not None:
            pairs = assign_event_ids(pairs, slugify, prefix=self.options.heading_id_prefix)
        if not offset:
            return pairs
        return ((event, span and span.shifted(offset)) for event, span in pairs)

    @abstractmethod
    def _render(self, text: str) -> str:
        """Render Markdown to HTML with the wrapped library."""

    def _iter_events(self, text: str) -> Iterator[Event]:
        """Yield normalized `Event` items from the wrapped library."""
        msg = f"{self.name!r} does not support iter_events()"
        raise NotImplementedError(msg)

    def _iter_events_with_spans(self, text: str) -> Iterator[tuple[Event, Span | None]]:
        """Yield `(event, span)` pairs from the wrapped library."""
        msg = f"{self.name!r} does not support iter_events_with_spans()"
        raise NotImplementedError(msg)


class LineOffsets:
    """Character offsets of line starts, to turn 0-based line ranges into `Span`s."""

    def __init__(self, text: str) -> None:
        self._starts = [0]
        self._starts.extend(m.end() for m in re.finditer("\n", text))
        if self._starts[-1] != len(text):
            self._starts.append(len(text))

    def span(self, first: int, end: int) -> Span:
        """Span of the lines `first` (inclusive) to `end` (exclusive)."""
        last = len(self._starts) - 1
        return Span(self._starts[min(first, last)], self._starts[min(end, last)])


class ByteOffsets:
    """Turns UTF-8 byte offsets (as reported by Rust parsers) into character offsets."""

    def __init__(self, text: str) -> None:
        self._starts: list[int] | None = None
        if not text.isascii():
            self._starts = list(accumulate((len(c.encode()) for c in text), initial=0))

    def span(self, start: int, end: int) -> Span:
        """Span for the byte range `start` to `end`."""
        if self._starts is None:
            return Span(start, end)
        return Span(bisect_left(self._starts, start), bisect_left(self._starts, end))
