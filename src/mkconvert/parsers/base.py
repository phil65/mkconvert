"""Common options and base class for Markdown -> HTML parsers."""

from abc import abstractmethod
import html
import re
from typing import TYPE_CHECKING, Any, ClassVar, Self

from mkconvert._core import Backend, Options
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
    alerts: bool = False
    """GitHub alerts: `> [!NOTE]`, `> [!WARNING]`, ..."""
    math: bool = False
    """`$inline$` and `$$display$$` math, rendered as markup for MathJax / KaTeX."""
    definition_lists: bool = False
    """`Term` followed by `: definition` lines -> `<dl>`."""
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

    def convert(self, text: str) -> str:
        """Convert Markdown `text` to HTML."""
        if self.options.front_matter:
            _, text = split_front_matter(text)
        return self._render(text)

    def iter_events(self, text: str) -> Iterator[Event]:
        """Yield parsed Markdown events for `text`.

        Only supported by parsers with `supports_iter = True` (`pyromark`, `mistune`,
        `markdown-it-py`, `marko`, `python-markdown`, `markdown-it-pyrs`).

        Raises:
            NotImplementedError: This parser does not expose an event/AST API.
        """
        if not self.supports_iter:
            msg = f"{self.name!r} does not support iter_events()"
            raise NotImplementedError(msg)
        if self.options.front_matter:
            _, text = split_front_matter(text)
        return self._iter_events(text)

    @abstractmethod
    def _render(self, text: str) -> str:
        """Render Markdown to HTML with the wrapped library."""

    def _iter_events(self, text: str) -> Iterator[Event]:
        """Yield normalized `Event` items from the wrapped library."""
        msg = f"{self.name!r} does not support iter_events()"
        raise NotImplementedError(msg)
