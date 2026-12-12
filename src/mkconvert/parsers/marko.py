"""Parser using [Marko](https://github.com/frostming/marko) (pure Python, CommonMark)."""

import html
import re
import threading
from typing import TYPE_CHECKING, Any, ClassVar

from mkconvert import events as ev
from mkconvert.parsers.base import MarkdownParser, decode_entities


if TYPE_CHECKING:
    from collections.abc import Iterator, Sequence

    from marko.element import Element
    from marko.helpers import MarkoExtension

    from mkconvert._core import OnUnsupported
    from mkconvert.parsers.base import MarkdownOptions


class _EscapeHtmlMixin:
    def render_html_block(self, element: Any) -> str:
        return html.escape(element.body, quote=False)

    def render_inline_html(self, element: Any) -> str:
        return html.escape(element.children, quote=False)


def _slugify(text: str) -> str:
    # marko's `toc` fallback slug, on the unescaped text
    return re.sub(r"[^\w\- ]+", "", text).strip().lower().replace(" ", "-")


class _UniqueHeadingIdsMixin:
    """On top of marko's `toc` extension: own slugs, `-1`, `-2`, ... for repeated ones.

    marko slugs the heading's rendered HTML (`a &amp; b` -> "a-amp-b"), and with
    `python-slugify` merely installed it transliterates instead ("über" -> "uber"). The
    slug here comes from the visible text, the same with or without `python-slugify`.
    """

    headings: list[tuple[int, str, str]]

    def render_heading(self, element: Any) -> str:
        rendered: str = super().render_heading(element)  # ty: ignore[missing-attribute]
        level, marko_slug, text = self.headings[-1]
        slug = unique = _slugify(html.unescape(re.sub(r"<.+?>", "", text)))
        used = {s for _, s, _ in self.headings[:-1]}
        suffix = 0
        while unique in used:
            suffix += 1
            unique = f"{slug}-{suffix}"
        self.headings[-1] = (level, unique, text)
        return rendered.replace(f'id="{marko_slug}"', f'id="{unique}"', 1)


class _HardBreaksMixin:
    def render_line_break(self, element: Any) -> str:
        return "<br />\n"  # soft breaks too


class MarkoParser(MarkdownParser):
    """Marko: pure-Python CommonMark parser, extensible.

    Not supported: `math`, `definition_lists`, `smart_punctuation`.
    """

    name = "marko"
    requires = ("marko",)
    extra = "marko"
    serialized: ClassVar[bool] = True
    supports_iter: ClassVar[bool] = True
    supported_options: ClassVar[frozenset[str]] = frozenset({
        "tables",
        "strikethrough",
        "autolinks",
        "task_lists",
        "footnotes",
        "heading_ids",
        "alerts",
        "hard_breaks",
        "raw_html",
        "front_matter",
    })

    def __init__(
        self,
        options: MarkdownOptions | None = None,
        *,
        on_unsupported: OnUnsupported = "warn",
        extensions: Sequence[str | MarkoExtension] = (),
    ) -> None:
        """Create a Marko parser.

        Args:
            options: Common options.
            on_unsupported: See `Backend`.
            extensions: Further Marko extensions, e.g. `"codehilite"` or `"pangu"`.
        """
        super().__init__(options, on_unsupported=on_unsupported)
        import marko
        from marko.ext.gfm import elements as gfm, renderer as gfm_renderer
        from marko.helpers import MarkoExtension

        o = self.options
        selected = {
            (gfm.Table, gfm.TableRow, gfm.TableCell): o.tables,
            (gfm.Strikethrough,): o.strikethrough,
            (gfm.Url,): o.autolinks,
            (gfm.Paragraph,): o.task_lists,
            (gfm.Alert,): o.alerts,
        }
        elements: list[type[Element]] = [
            e for group, enabled in selected.items() if enabled for e in group
        ]
        exts: list[str | MarkoExtension] = []
        if elements:
            exts.append(
                MarkoExtension(elements=elements, renderer_mixins=[gfm_renderer.GFMRendererMixin])
            )
        if o.footnotes:
            exts.append("footnote")
        if o.heading_ids:
            exts.append("toc")
            exts.append(MarkoExtension(renderer_mixins=[_UniqueHeadingIdsMixin]))
        mixins: list[type] = [
            mixin
            for mixin, enabled in [
                (_EscapeHtmlMixin, not o.raw_html),
                (_HardBreaksMixin, o.hard_breaks),
            ]
            if enabled
        ]
        if mixins:
            exts.append(MarkoExtension(renderer_mixins=mixins))
        exts.extend(extensions)
        self._md = marko.Markdown(extensions=exts)
        self._lock = threading.Lock()

    def _render(self, text: str) -> str:
        with self._lock:
            return self._md.convert(text)

    def _iter_events(self, text: str) -> Iterator[ev.Event]:
        # Parsing uses the shared Markdown object (see `_render`); the parsed tree is
        # independent of it, so only the parse needs the lock.
        with self._lock:
            doc = self._md.parse(text)
            # marko computes heading slugs only while rendering (`toc` extension)
            ids = self._heading_ids(doc) if self.options.heading_ids else None
        events = _walk_element(doc, hard_breaks=self.options.hard_breaks)
        yield from events if ids is None else _with_heading_ids(events, ids)

    def _heading_ids(self, doc: Any) -> list[str]:
        """Ids of all headings in document order, exactly as the HTML output has them."""
        self._md.render(doc)
        return [slug for _level, slug, _text in self._md.renderer.headings]  # ty: ignore[missing-attribute]


def _with_heading_ids(events: Iterator[ev.Event], ids: list[str]) -> Iterator[ev.Event]:
    """Put `ids` (in document order) on the `Heading` tags of `events`."""
    remaining = iter(ids)
    current: ev.Heading | None = None
    for event in events:
        if isinstance(event, ev.Start) and isinstance(event.tag, ev.Heading):
            current = ev.Heading(level=event.tag.level, id=next(remaining, None))
            yield ev.Start(current)
        elif isinstance(event, ev.End) and isinstance(event.tag, ev.Heading) and current:
            yield ev.End(current)
            current = None
        else:
            yield event


def _norm_align(value: Any) -> ev.Alignment:
    if value in ("left", "center", "right"):
        return value
    return None


def _leaf_element(el: Any, *, hard_breaks: bool) -> ev.Event | None:
    name = type(el).__name__
    children = getattr(el, "children", None)
    event: ev.Event | None = None
    if name == "RawText":  # keeps the source's entity references
        event = ev.Text(decode_entities(str(children or "")))
    elif name == "Literal":  # a backslash-escaped character
        event = ev.Text(str(children or ""))
    elif name == "CodeSpan":
        event = ev.Code(str(children or ""))
    elif name in ("FencedCode", "CodeBlock"):
        items = children if isinstance(children, list) else []
        code = "".join(str(getattr(c, "children", "")) for c in items)
        info = str(getattr(el, "lang", "") or "").strip()
        event = ev.CodeBlock(code=code, info=info)
    elif name == "LineBreak":
        event = (
            ev.SoftBreak() if (getattr(el, "soft", True) and not hard_breaks) else ev.HardBreak()
        )
    elif name == "ThematicBreak":
        event = ev.ThematicBreak()
    elif name == "HTMLBlock":
        event = ev.Html(str(getattr(el, "body", "")), block=True)
    elif name == "InlineHTML":
        event = ev.Html(str(children or ""), block=False)
    elif name == "FootnoteRef":
        event = ev.FootnoteReference(label=str(getattr(el, "label", "")))
    return event


def _walk_element(el: Any, *, hard_breaks: bool, tight: bool = False) -> Iterator[ev.Event]:
    """Walk marko's tree; `tight`: `el` is a list item (or its child) in a tight list."""
    name = type(el).__name__
    children = getattr(el, "children", None)

    if name == "BlankLine":
        return

    if (leaf := _leaf_element(el, hard_breaks=hard_breaks)) is not None:
        yield leaf
        return

    if name == "Table":
        rows = children if isinstance(children, list) else []
        head_rows = [
            r
            for r in rows
            if getattr(r, "children", None) and getattr(r.children[0], "header", False)
        ]
        body_rows = [r for r in rows if r not in head_rows]
        aligns: tuple[ev.Alignment, ...] = ()
        if rows and getattr(rows[0], "children", None):
            aligns = tuple(_norm_align(getattr(c, "align", None)) for c in rows[0].children)
        table_tag = ev.Table(alignments=aligns)
        yield ev.Start(table_tag)
        if head_rows:
            head = ev.TableHead()
            yield ev.Start(head)
            for row in head_rows:
                yield from _walk_element(row, hard_breaks=hard_breaks)
            yield ev.End(head)
        if body_rows:
            body = ev.TableBody()
            yield ev.Start(body)
            for row in body_rows:
                yield from _walk_element(row, hard_breaks=hard_breaks)
            yield ev.End(body)
        yield ev.End(table_tag)
        return

    tag: ev.Tag | None = None
    simple_tags: dict[str, ev.Tag] = {
        "Paragraph": ev.Paragraph(),
        "Quote": ev.BlockQuote(),
        "ListItem": ev.ListItem(),
        "Emphasis": ev.Emphasis(),
        "StrongEmphasis": ev.Strong(),
        "Strikethrough": ev.Strikethrough(),
        "TableRow": ev.TableRow(),
    }
    if name == "Paragraph" and tight:
        tag = None  # no Paragraph events in tight list items, as in pulldown-cmark
    elif name in simple_tags:
        tag = simple_tags[name]
    elif name in ("Heading", "SetextHeading"):
        tag = ev.Heading(level=int(getattr(el, "level", 1)))
    elif name == "Alert":
        tag = ev.Alert(kind=str(getattr(el, "alert_type", "")).lower())
    elif name == "List":
        tag = ev.List(
            ordered=bool(getattr(el, "ordered", False)),
            start=int(getattr(el, "start", 1)),
        )
    elif name in ("Link", "AutoLink", "Url"):
        tag = ev.Link(
            url=decode_entities(str(getattr(el, "dest", ""))),
            title=decode_entities(str(getattr(el, "title", "") or "")),
        )
    elif name == "Image":
        tag = ev.Image(
            url=decode_entities(str(getattr(el, "dest", ""))),
            title=decode_entities(str(getattr(el, "title", "") or "")),
        )
    elif name == "TableCell":
        tag = ev.TableCell(
            header=bool(getattr(el, "header", False)),
            align=_norm_align(getattr(el, "align", None)),
        )
    elif name == "FootnoteDef":
        tag = ev.FootnoteDefinition(label=str(getattr(el, "label", "")))

    if tag is not None:
        yield ev.Start(tag)
    child_events: Iterator[ev.Event] = (
        event
        for child in (children if isinstance(children, list) else ())
        for event in _walk_element(
            child,
            hard_breaks=hard_breaks,
            tight=bool(getattr(el, "tight", False))
            if name == "List"
            else tight and name == "ListItem",
        )
    )
    if name == "Paragraph" and (checked := getattr(el, "checked", None)) is not None:
        yield ev.TaskListMarker(bool(checked))
        # the text after the marker starts with the space that separates it
        first = next(child_events, None)
        if isinstance(first, ev.Text):
            first = ev.Text(first.text.lstrip()) if first.text.strip() else None
        if first is not None:
            yield first
    yield from child_events
    if tag is not None:
        yield ev.End(tag)
