"""Parser using [markdown-it-pyrs](https://github.com/chrisjsewell/markdown-it-pyrs) (Rust)."""

from typing import TYPE_CHECKING, Any, ClassVar
import warnings

from mkconvert import events as ev
from mkconvert.parsers.base import MarkdownParser


if TYPE_CHECKING:
    from collections.abc import Iterator

    from markdown_it_pyrs.markdown_it_pyrs import _PLUGIN_NAME

    from mkconvert._core import OnUnsupported
    from mkconvert.parsers.base import MarkdownOptions


# The "commonmark" preset without "html_block" / "html_inline".
_COMMONMARK_RULES: list[_PLUGIN_NAME] = [
    "blockquote",
    "code",
    "fence",
    "heading",
    "hr",
    "lheading",
    "list",
    "paragraph",
    "reference",
    "autolink",
    "backticks",
    "emphasis",
    "entity",
    "escape",
    "image",
    "link",
    "newline",
]


DEPRECATION_MESSAGE = (
    "The 'markdown-it-pyrs' parser is deprecated and will be removed in mkconvert 3.0: "
    "markdown-it-pyrs is unmaintained upstream (last release 0.4.0, 2024) and has no wheels "
    "for Python >= 3.13 (it segfaults when built for 3.14+). Use 'comrak' or 'pyromark' for "
    "a fast Rust parser, or 'markdown-it-py' for markdown-it compatibility."
)


# Deprecated: remove in 3.0 (unmaintained upstream, no wheels for Python >= 3.13, see
# https://github.com/chrisjsewell/markdown-it-pyrs/issues/20).
class MarkdownItPyrsParser(MarkdownParser):
    """markdown-it-pyrs: Rust port of markdown-it. Deprecated, removed in mkconvert 3.0.

    Use `comrak` / `pyromark` (Rust) or `markdown-it-py` instead.
    Not supported: `alerts`, `math`, `hard_breaks`.
    """

    name = "markdown-it-pyrs"
    requires = ("markdown_it_pyrs",)
    extra = "markdown_it_pyrs"
    supports_iter: ClassVar[bool] = True
    supported_options: ClassVar[frozenset[str]] = frozenset({
        "tables",
        "strikethrough",
        "autolinks",
        "task_lists",
        "footnotes",
        "heading_ids",
        "definition_lists",
        "smart_punctuation",
        "raw_html",
        "front_matter",
    })

    def __init__(
        self,
        options: MarkdownOptions | None = None,
        *,
        on_unsupported: OnUnsupported = "warn",
        xhtml: bool = True,
        sourcepos: bool = False,
        plugins: list[_PLUGIN_NAME] | None = None,
    ) -> None:
        """Create a markdown-it-pyrs parser.

        Args:
            options: Common options.
            on_unsupported: See `Backend`.
            xhtml: Self-closing tags with a trailing slash (`<br />`).
            sourcepos: Add `data-sourcepos` attributes.
            plugins: Further plugins / rules to enable.
        """
        warnings.warn(DEPRECATION_MESSAGE, DeprecationWarning, stacklevel=2)
        super().__init__(options, on_unsupported=on_unsupported)
        from markdown_it_pyrs import MarkdownIt

        o = self.options
        rules = list(_COMMONMARK_RULES)
        if o.raw_html:
            rules += ["html_block", "html_inline"]
        selected: dict[_PLUGIN_NAME, bool] = {
            "table": o.tables,
            "strikethrough": o.strikethrough,
            "autolink_ext": o.autolinks,
            "tasklist": o.task_lists,
            "footnote": o.footnotes,
            "heading_anchors": o.heading_ids,
            "deflist": o.definition_lists,
            "smartquotes": o.smart_punctuation,
            "replacements": o.smart_punctuation,
            "sourcepos": sourcepos,
        }
        rules += [rule for rule, enabled in selected.items() if enabled]
        rules += plugins or []
        self._md = MarkdownIt("zero").enable_many(rules)
        self._xhtml = xhtml

    def _render(self, text: str) -> str:
        return self._md.render(text, xhtml=self._xhtml)

    def _iter_events(self, text: str) -> Iterator[ev.Event]:
        yield from _walk_node(self._md.tree(text))


def _norm_align(value: Any) -> ev.Alignment:
    if value in ("left", "center", "right"):
        return value
    return None


def _leaf_event(node: Any) -> ev.Event | None:
    name = node.name
    meta = node.meta
    event: ev.Event | None = None
    if name == "text":
        event = ev.Text(str(meta.get("content", "")))
    elif name == "softbreak":
        event = ev.SoftBreak()
    elif name == "hardbreak":
        event = ev.HardBreak()
    elif name == "hr":
        event = ev.ThematicBreak()
    elif name == "code_inline":
        event = ev.Code("".join(str(c.meta.get("content", "")) for c in node.children))
    elif name in ("fence", "code_block"):
        event = ev.CodeBlock(
            code=str(meta.get("content", "")),
            info=str(meta.get("info", "")).strip(),
        )
    elif name == "html_block":
        event = ev.Html(str(meta.get("content", "")), block=True)
    elif name == "html_inline":
        event = ev.Html(str(meta.get("content", "")), block=False)
    elif name == "todo_checkbox":
        event = ev.TaskListMarker(bool(meta.get("checked", False)))
    elif name == "footnote_ref":
        event = ev.FootnoteReference(label=str(meta.get("label", "")))
    return event


def _walk_node(
    node: Any,
    *,
    table_aligns: tuple[ev.Alignment, ...] = (),
    in_head: bool = False,
) -> Iterator[ev.Event]:
    name = node.name
    meta = node.meta

    if name in ("heading_anchor", "footnote_ref_anchor"):
        return

    if (leaf := _leaf_event(node)) is not None:
        yield leaf
        return

    if name == "trow":
        row = ev.TableRow()
        yield ev.Start(row)
        for idx, child in enumerate(node.children):
            align = table_aligns[idx] if idx < len(table_aligns) else None
            cell_tag = ev.TableCell(header=in_head, align=align)
            yield ev.Start(cell_tag)
            for grandchild in child.children:
                yield from _walk_node(grandchild)
            yield ev.End(cell_tag)
        yield ev.End(row)
        return

    children = node.children
    next_aligns = table_aligns
    next_in_head = in_head
    tag: ev.Tag | None = None

    simple_tags: dict[str, ev.Tag] = {
        "paragraph": ev.Paragraph(),
        "blockquote": ev.BlockQuote(),
        "bullet_list": ev.List(ordered=False),
        "list_item": ev.ListItem(),
        "em": ev.Emphasis(),
        "strong": ev.Strong(),
        "strikethrough": ev.Strikethrough(),
        "definition_list": ev.DefinitionList(),
        "definition_term": ev.DefinitionTerm(),
        "definition_description": ev.DefinitionDescription(),
    }
    if name in simple_tags:
        tag = simple_tags[name]
    elif name == "heading":
        heading_id: str | None = None
        if children and children[0].name == "heading_anchor":
            raw_id = children[0].meta.get("id")
            heading_id = str(raw_id) if raw_id is not None else None
            children = children[1:]
        tag = ev.Heading(level=int(meta["level"]), id=heading_id)
    elif name == "table":
        next_aligns = tuple(_norm_align(a) for a in meta.get("alignments", ()))
        tag = ev.Table(alignments=next_aligns)
    elif name == "thead":
        tag = ev.TableHead()
        next_in_head = True
    elif name == "tbody":
        tag = ev.TableBody()
        next_in_head = False
    elif name == "ordered_list":
        tag = ev.List(ordered=True, start=int(meta.get("start", 1)))
    elif name == "link":
        tag = ev.Link(url=str(meta.get("url", "")), title=str(meta.get("title") or ""))
    elif name == "image":
        tag = ev.Image(url=str(meta.get("url", "")), title=str(meta.get("title") or ""))
    elif name == "footnote_def":
        tag = ev.FootnoteDefinition(label=str(meta.get("label", "")))

    if tag is not None:
        yield ev.Start(tag)
    for child in children:
        yield from _walk_node(child, table_aligns=next_aligns, in_head=next_in_head)
    if tag is not None:
        yield ev.End(tag)
