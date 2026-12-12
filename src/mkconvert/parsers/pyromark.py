"""Parser using [pyromark](https://github.com/monosans/pyromark) (Rust, pulldown-cmark)."""

from typing import TYPE_CHECKING, Any, ClassVar

from mkconvert import events as ev
from mkconvert.parsers.base import ByteOffsets, MarkdownParser


if TYPE_CHECKING:
    from collections.abc import Iterator

    import pyromark

    from mkconvert._core import OnUnsupported
    from mkconvert.parsers.base import MarkdownOptions


_ALIGN_MAP: dict[str, ev.Alignment] = {
    "Left": "left",
    "Center": "center",
    "Right": "right",
    "None": None,
}


class PyromarkParser(MarkdownParser):
    """Pyromark: bindings to pulldown-cmark, very fast.

    Not supported: `autolinks`, `heading_ids` (only explicit `# Title {#id}` via
    `heading_attributes`), `hard_breaks` and `raw_html=False`.
    """

    name = "pyromark"
    requires = ("pyromark",)
    extra = "pyromark"
    releases_gil: ClassVar[bool] = True
    supports_iter: ClassVar[bool] = True
    supports_spans: ClassVar[bool] = True
    supported_options: ClassVar[frozenset[str]] = frozenset({
        "tables",
        "strikethrough",
        "task_lists",
        "footnotes",
        "alerts",
        "math",
        "definition_lists",
        "smart_punctuation",
        "superscript",
        "subscript",
        "heading_attributes",
        "wikilinks",
        "front_matter",
    })

    def __init__(
        self,
        options: MarkdownOptions | None = None,
        *,
        on_unsupported: OnUnsupported = "warn",
        heading_attributes: bool = False,
        superscript: bool = False,
        subscript: bool = False,
        wikilinks: bool = False,
        old_footnotes: bool = False,
        highlight: pyromark.Theme | None = None,
    ) -> None:
        """Create a pyromark parser.

        Args:
            options: Common options.
            on_unsupported: See `Backend`.
            heading_attributes: Same as the common `heading_attributes` option.
            superscript: Same as the common `superscript` option.
            subscript: Same as the common `subscript` option.
            wikilinks: Same as the common `wikilinks` option.
            old_footnotes: Footnotes with the older, looser pulldown-cmark syntax.
            highlight: Syntax-highlight code blocks with this theme.
        """
        super().__init__(options, on_unsupported=on_unsupported)
        import pyromark

        flags = pyromark.Options
        o = self.options
        selected = {
            flags.ENABLE_TABLES: o.tables,
            flags.ENABLE_STRIKETHROUGH: o.strikethrough,
            flags.ENABLE_TASKLISTS: o.task_lists,
            flags.ENABLE_FOOTNOTES: o.footnotes,
            flags.ENABLE_GFM: o.alerts,
            flags.ENABLE_MATH: o.math,
            flags.ENABLE_DEFINITION_LIST: o.definition_lists,
            flags.ENABLE_SMART_PUNCTUATION: o.smart_punctuation,
            flags.ENABLE_HEADING_ATTRIBUTES: o.heading_attributes or heading_attributes,
            flags.ENABLE_SUPERSCRIPT: o.superscript or superscript,
            flags.ENABLE_SUBSCRIPT: o.subscript or subscript,
            flags.ENABLE_WIKILINKS: o.wikilinks or wikilinks,
            flags.ENABLE_OLD_FOOTNOTES: old_footnotes,
        }
        value = flags(0)
        for flag, enabled in selected.items():
            if enabled:
                value |= flag
        self._md = pyromark.Markdown(options=value, highlight=highlight)

    def _render(self, text: str) -> str:
        return self._md.html(text)

    def _iter_events(self, text: str) -> Iterator[ev.Event]:
        raw_events: Iterator[Any] = self._md.events(text)
        for event, _ in _convert((raw, None) for raw in raw_events):
            yield event

    def _iter_events_with_spans(self, text: str) -> Iterator[tuple[ev.Event, ev.Span | None]]:
        offsets = ByteOffsets(text)
        raw_events: Iterator[tuple[Any, Any]] = self._md.events_with_range(text)
        yield from _convert((raw, offsets.span(r["start"], r["end"])) for raw, r in raw_events)


def _convert(
    raw_events: Iterator[tuple[Any, ev.Span | None]],
) -> Iterator[tuple[ev.Event, ev.Span | None]]:
    """Map pulldown-cmark events (with their spans, if known) onto the common events."""
    stack: list[tuple[ev.Tag | None, ev.Span | None]] = []
    code_buf: list[str] | None = None
    code_info = ""
    code_span: ev.Span | None = None
    table_aligns: tuple[ev.Alignment, ...] = ()
    table_span: ev.Span | None = None
    body_span: ev.Span | None = None
    in_table_head = False
    in_table_body = False
    cell_idx = 0

    for raw, span in raw_events:
        if isinstance(raw, str):
            if raw == "SoftBreak":
                yield ev.SoftBreak(), span
            elif raw == "HardBreak":
                yield ev.HardBreak(), span
            elif raw == "Rule":
                yield ev.ThematicBreak(), span
            continue

        if "Text" in raw:
            if code_buf is not None:
                code_buf.append(raw["Text"])
            else:
                yield ev.Text(raw["Text"]), span
        elif "Code" in raw:
            yield ev.Code(raw["Code"]), span
        elif "Html" in raw:
            yield ev.Html(raw["Html"], block=True), span
        elif "InlineHtml" in raw:
            yield ev.Html(raw["InlineHtml"], block=False), span
        elif "TaskListMarker" in raw:
            yield ev.TaskListMarker(bool(raw["TaskListMarker"])), span
        elif "FootnoteReference" in raw:
            yield ev.FootnoteReference(str(raw["FootnoteReference"])), span
        elif "InlineMath" in raw:
            yield ev.Math(raw["InlineMath"], display=False), span
        elif "DisplayMath" in raw:
            yield ev.Math(raw["DisplayMath"], display=True), span
        elif "Start" in raw:
            start = raw["Start"]
            if start == "HtmlBlock":
                continue
            if isinstance(start, dict) and "CodeBlock" in start:
                kind = start["CodeBlock"]
                code_info = (
                    kind["Fenced"].strip() if isinstance(kind, dict) and "Fenced" in kind else ""
                )
                code_buf = []
                code_span = span
                continue
            if start == "TableHead":
                in_table_head = True
                cell_idx = 0
                head = ev.TableHead()
                stack.append((head, span))
                yield ev.Start(head), span
                yield ev.Start(ev.TableRow()), span
                continue
            if start == "TableRow":
                if not in_table_body:
                    in_table_body = True
                    body_span = span and table_span and ev.Span(span.start, table_span.end)
                    yield ev.Start(ev.TableBody()), body_span
                cell_idx = 0
                row = ev.TableRow()
                stack.append((row, span))
                yield ev.Start(row), span
                continue
            if start == "TableCell":
                align = table_aligns[cell_idx] if cell_idx < len(table_aligns) else None
                cell_idx += 1
                cell = ev.TableCell(header=in_table_head, align=align)
                stack.append((cell, span))
                yield ev.Start(cell), span
                continue
            tag = _pyromark_start_tag(start)
            if isinstance(tag, ev.Table):
                table_aligns = tag.alignments
                table_span = span
                in_table_head = False
                in_table_body = False
            stack.append((tag, span))
            if tag is not None:
                yield ev.Start(tag), span
        elif "End" in raw:
            end = raw["End"]
            if end == "HtmlBlock":
                continue
            if end == "CodeBlock":
                yield ev.CodeBlock(code="".join(code_buf or ()), info=code_info), code_span
                code_buf = None
                code_info = ""
                code_span = None
                continue
            if end == "TableHead":
                in_table_head = False
                tag, start_span = stack.pop()
                yield ev.End(ev.TableRow()), start_span
                if tag is not None:
                    yield ev.End(tag), start_span
                continue
            if end == "Table":
                tag, start_span = stack.pop()
                if in_table_body:
                    in_table_body = False
                    yield ev.End(ev.TableBody()), body_span
                table_aligns = ()
                if tag is not None:
                    yield ev.End(tag), start_span
                continue
            if stack:
                tag, start_span = stack.pop()
                if tag is not None:
                    yield ev.End(tag), start_span


def _pyromark_start_tag(start: Any) -> ev.Tag | None:
    tag: ev.Tag | None = None
    if isinstance(start, str):
        mapping: dict[str, ev.Tag] = {
            "Paragraph": ev.Paragraph(),
            "Item": ev.ListItem(),
            "Emphasis": ev.Emphasis(),
            "Strong": ev.Strong(),
            "Strikethrough": ev.Strikethrough(),
            "Superscript": ev.Superscript(),
            "Subscript": ev.Subscript(),
            "DefinitionList": ev.DefinitionList(),
            "DefinitionListTitle": ev.DefinitionTerm(),
            "DefinitionListDefinition": ev.DefinitionDescription(),
        }
        tag = mapping.get(start)
    elif isinstance(start, dict):
        if "Heading" in start:
            info = start["Heading"]
            tag = ev.Heading(level=int(info["level"][1:]), id=info.get("id"))
        elif "BlockQuote" in start:
            kind = start["BlockQuote"]
            tag = ev.BlockQuote() if kind is None else ev.Alert(kind=str(kind).lower())
        elif "List" in start:
            num = start["List"]
            tag = ev.List(ordered=num is not None, start=num if num is not None else 1)
        elif "Link" in start:
            info = start["Link"]
            url = info["dest_url"]
            if info.get("link_type") == "Email":  # `<a@b.org>`, as in the HTML
                url = f"mailto:{url}"
            tag = ev.Link(url=url, title=info["title"])
        elif "Image" in start:
            info = start["Image"]
            tag = ev.Image(url=info["dest_url"], title=info["title"])
        elif "Table" in start:
            aligns = tuple(_ALIGN_MAP.get(a) for a in start["Table"])
            tag = ev.Table(alignments=aligns)
        elif "FootnoteDefinition" in start:
            tag = ev.FootnoteDefinition(label=str(start["FootnoteDefinition"]))
    return tag
