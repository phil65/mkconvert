"""Parser using [markdown-it-py](https://github.com/executablebooks/markdown-it-py) (Python)."""

from typing import TYPE_CHECKING, Any, ClassVar

from mkconvert import events as ev
from mkconvert.parsers.base import LineOffsets, MarkdownParser


if TYPE_CHECKING:
    from collections.abc import Callable, Iterator, Sequence

    from markdown_it import MarkdownIt
    from markdown_it.tree import SyntaxTreeNode

    from mkconvert._core import OnUnsupported
    from mkconvert.parsers.base import MarkdownOptions


class MarkdownItPyParser(MarkdownParser):
    """markdown-it-py + mdit-py-plugins: pure Python, CommonMark compliant, pluggable.

    Supports every common option. Further syntax (MkDocs-style `!!!` admonitions, MyST
    directives, attributes, ...) comes from mdit-py-plugins via `plugins`.
    """

    name = "markdown-it-py"
    requires = ("markdown_it", "mdit_py_plugins")
    extra = "markdown-it-py"
    supports_iter: ClassVar[bool] = True
    supports_spans: ClassVar[bool] = True
    supported_options: ClassVar[frozenset[str]] = frozenset({
        "tables",
        "strikethrough",
        "autolinks",
        "task_lists",
        "footnotes",
        "heading_ids",
        "alerts",
        "math",
        "definition_lists",
        "hard_breaks",
        "smart_punctuation",
        "raw_html",
        "superscript",
        "subscript",
        "front_matter",
    })

    def __init__(
        self,
        options: MarkdownOptions | None = None,
        *,
        on_unsupported: OnUnsupported = "warn",
        plugins: Sequence[Callable[..., None] | tuple[Callable[..., None], dict[str, Any]]] = (),
        xhtml: bool = True,
        heading_levels: tuple[int, int] = (1, 6),
    ) -> None:
        """Create a markdown-it-py parser.

        Args:
            options: Common options.
            on_unsupported: See `Backend`.
            plugins: Further plugins, each a plugin function or a `(function, kwargs)`
                pair, e.g. `[mdit_py_plugins.admon.admon_plugin]`.
            xhtml: Self-closing tags with a trailing slash (`<br />`).
            heading_levels: Lowest and highest heading level that get ids
                (with `heading_ids`).
        """
        super().__init__(options, on_unsupported=on_unsupported)
        from markdown_it import MarkdownIt

        o = self.options
        md = MarkdownIt(
            "commonmark",
            {
                "html": o.raw_html,
                "xhtmlOut": xhtml,
                "breaks": o.hard_breaks,
                "typographer": o.smart_punctuation,
                "tasklists": o.task_lists,
                "alerts": o.alerts,
            },
        )
        if not o.raw_html:
            md.disable(["html_block", "html_inline"])
        if o.tables:
            md.enable("table")
        if o.strikethrough:
            md.enable("strikethrough")
        if o.smart_punctuation:
            md.enable(["replacements", "smartquotes"])
        if o.autolinks:
            from mdit_py_plugins.gfm_autolink import gfm_autolink_plugin

            md.use(gfm_autolink_plugin)
        if o.footnotes:
            from mdit_py_plugins.footnote import footnote_plugin

            md.use(footnote_plugin, inline=False)
        if o.heading_ids:
            from mdit_py_plugins.anchors import anchors_plugin

            md.use(anchors_plugin, min_level=heading_levels[0], max_level=heading_levels[1])
        if o.math:
            from mdit_py_plugins.dollarmath import dollarmath_plugin

            md.use(dollarmath_plugin)
        if o.definition_lists:
            from mdit_py_plugins.deflist import deflist_plugin

            md.use(deflist_plugin)
        if o.superscript:
            from mdit_py_plugins.superscript import superscript_plugin

            md.use(superscript_plugin)
        if o.subscript:
            from mdit_py_plugins.subscript import sub_plugin

            md.use(sub_plugin)
        for plugin in plugins:
            func, kwargs = plugin if isinstance(plugin, tuple) else (plugin, {})
            md.use(func, **kwargs)
        self._md: MarkdownIt = md

    def _render(self, text: str) -> str:
        return self._md.render(text)

    def _iter_events(self, text: str) -> Iterator[ev.Event]:
        for event, _ in self._walk_document(text, None):
            yield event

    def _iter_events_with_spans(self, text: str) -> Iterator[tuple[ev.Event, ev.Span | None]]:
        return self._walk_document(text, LineOffsets(text))

    def _walk_document(
        self, text: str, offsets: LineOffsets | None
    ) -> Iterator[tuple[ev.Event, ev.Span | None]]:
        from markdown_it.tree import SyntaxTreeNode

        root = SyntaxTreeNode(self._md.parse(text))
        for child in root.children:
            yield from _walk(child, offsets)


_ALIGNMENTS: dict[str, ev.Alignment] = {
    "text-align:left": "left",
    "text-align:center": "center",
    "text-align:right": "right",
}

_SIMPLE_TAGS: dict[str, ev.Tag] = {
    "blockquote": ev.BlockQuote(),
    "bullet_list": ev.List(ordered=False),
    "em": ev.Emphasis(),
    "strong": ev.Strong(),
    "s": ev.Strikethrough(),
    "sup": ev.Superscript(),
    "sub": ev.Subscript(),
    "thead": ev.TableHead(),
    "tbody": ev.TableBody(),
    "tr": ev.TableRow(),
    "dl": ev.DefinitionList(),
    "dt": ev.DefinitionTerm(),
    "dd": ev.DefinitionDescription(),
}

# Generated markup without a counterpart in the source (or the event model).
_SKIPPED = frozenset({"footnote_anchor", "alert_title", "front_matter"})


def _leaf_event(node: SyntaxTreeNode) -> ev.Event | None:  # noqa: PLR0911
    match node.type:
        case "text":
            return ev.Text(node.content) if node.content else None
        case "softbreak":
            return ev.SoftBreak()
        case "hardbreak":
            return ev.HardBreak()
        case "hr":
            return ev.ThematicBreak()
        case "code_inline":
            return ev.Code(node.content)
        case "fence":
            return ev.CodeBlock(code=node.content, info=node.info.strip())
        case "code_block":
            return ev.CodeBlock(code=node.content)
        case "html_block":
            return ev.Html(node.content, block=True)
        case "html_inline":
            return ev.Html(node.content, block=False)
        case "math_inline":
            return ev.Math(node.content, display=False)
        case "math_inline_double" | "math_block" | "math_block_label":
            return ev.Math(node.content, display=True)
        case "footnote_ref":
            return ev.FootnoteReference(label=str(node.meta.get("label", "")))
    return None


def _container_tag(node: SyntaxTreeNode) -> ev.Tag | None:  # noqa: PLR0911
    if tag := _SIMPLE_TAGS.get(node.type):
        return tag
    match node.type:
        case "paragraph":
            # Paragraphs in tight lists are hidden: no Paragraph events, as in pulldown-cmark.
            return None if node.hidden else ev.Paragraph()
        case "heading":
            heading_id = node.attrs.get("id")
            level = int(node.tag[1:])
            return ev.Heading(level=level, id=str(heading_id) if heading_id else None)
        case "ordered_list":
            return ev.List(ordered=True, start=int(node.attrs.get("start", 1)))
        case "list_item":
            return ev.ListItem()
        case "link":
            title = str(node.attrs.get("title", ""))
            return ev.Link(url=str(node.attrs.get("href", "")), title=title)
        case "image":
            title = str(node.attrs.get("title", ""))
            return ev.Image(url=str(node.attrs.get("src", "")), title=title)
        case "table":
            return ev.Table(alignments=_table_alignments(node))
        case "th" | "td":
            align = _ALIGNMENTS.get(str(node.attrs.get("style", "")))
            return ev.TableCell(header=node.type == "th", align=align)
        case "alert":
            return ev.Alert(kind=str(node.meta.get("kind", node.info)).lower())
        case "footnote":
            return ev.FootnoteDefinition(label=str(node.meta.get("label", "")))
    return None


def _table_alignments(table: SyntaxTreeNode) -> tuple[ev.Alignment, ...]:
    for section in table.children:
        for row in section.children:
            return tuple(_ALIGNMENTS.get(str(cell.attrs.get("style", ""))) for cell in row.children)
    return ()


def _walk(
    node: SyntaxTreeNode, offsets: LineOffsets | None
) -> Iterator[tuple[ev.Event, ev.Span | None]]:
    if node.type in _SKIPPED:
        return
    # Only block tokens have a line map; inline ones get no span.
    span = offsets.span(*node.map) if offsets and node.map and node.type != "inline" else None
    tag = _container_tag(node)
    if tag is None:
        if (leaf := _leaf_event(node)) is not None:
            yield leaf, span
            return
        # `inline`, hidden paragraphs and unknown (plugin) containers: just their content.
        for child in node.children:
            yield from _walk(child, offsets)
        return
    yield ev.Start(tag), span
    if node.type == "list_item" and "checked" in node.meta:
        yield ev.TaskListMarker(checked=bool(node.meta["checked"])), None
    for child in node.children:
        yield from _walk(child, offsets)
    yield ev.End(tag), span
