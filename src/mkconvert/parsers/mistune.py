"""Parser using [mistune](https://github.com/lepture/mistune) (pure Python, fast)."""

import copy
import html
import re
from typing import TYPE_CHECKING, Any, ClassVar

from mkconvert import events as ev
from mkconvert.parsers.base import MarkdownParser, decode_entities


if TYPE_CHECKING:
    from collections.abc import Callable, Iterator, Sequence

    from mkconvert._core import OnUnsupported
    from mkconvert.parsers.base import MarkdownOptions


def _plain_text(tokens: list[dict[str, Any]]) -> str:
    """The visible text of inline tokens: no link targets, raw HTML, footnote labels."""
    parts: list[str] = []
    for tok in tokens:
        if isinstance(children := tok.get("children"), list):
            parts.append(_plain_text(children))
        elif tok["type"] in ("linebreak", "softbreak"):
            parts.append(" ")
        elif tok["type"] not in ("inline_html", "footnote_ref"):
            parts.append(str(tok.get("raw", "")))
    return "".join(parts)


def _slugify(md: Any, state: Any, token: dict[str, Any], index: int) -> str:
    # The heading's inline Markdown is parsed only while rendering: parse it here to slug
    # the visible text (`[Install](https://x.org)` -> "install"). A copy of the env keeps
    # inline side effects (footnote numbering) out of the real render.
    text = html.unescape(_plain_text(md.inline(token["text"], copy.deepcopy(state.env))))
    slug = re.sub(r"[^\w\- ]+", "", text).strip().lower()
    return re.sub(r"\s+", "-", slug) or f"heading-{index + 1}"


def _headings(tokens: list[dict[str, Any]]) -> Iterator[dict[str, Any]]:
    """All heading tokens in document order, also those nested in quotes and lists."""
    for tok in tokens:
        if tok["type"] == "heading":
            yield tok
        elif isinstance(children := tok.get("children"), list):
            yield from _headings(children)


def _add_heading_ids(md: Any, state: Any) -> None:
    """Before-render hook: slug ids for all headings (also nested), `-1`, `-2`, ... for repeats.

    Replaces `mistune.toc.add_toc_hook`, which does not deduplicate the ids of a custom
    `heading_id` function.
    """
    used: set[str] = set()
    for index, tok in enumerate(_headings(state.tokens)):
        slug = base = _slugify(md, state, tok, index)
        suffix = 0
        while slug in used:
            suffix += 1
            slug = f"{base}-{suffix}"
        used.add(slug)
        tok["attrs"]["id"] = slug


class MistuneParser(MarkdownParser):
    """Mistune: fast pure-Python parser (not fully CommonMark compliant).

    Not supported: `alerts`, `smart_punctuation`. `autolinks` links bare `https://`
    URLs only, not `www.` ones.
    """

    name = "mistune"
    requires = ("mistune",)
    extra = "mistune"
    supports_iter: ClassVar[bool] = True
    supported_options: ClassVar[frozenset[str]] = frozenset({
        "tables",
        "strikethrough",
        "autolinks",
        "task_lists",
        "footnotes",
        "heading_ids",
        "math",
        "definition_lists",
        "hard_breaks",
        "raw_html",
        "superscript",
        "subscript",
        "mark",
        "front_matter",
    })

    def __init__(
        self,
        options: MarkdownOptions | None = None,
        *,
        on_unsupported: OnUnsupported = "warn",
        plugins: Sequence[str | Callable[..., None]] = (),
    ) -> None:
        """Create a mistune parser.

        Args:
            options: Common options.
            on_unsupported: See `Backend`.
            plugins: Further mistune plugins: names (e.g. `"abbr"`, `"mark"`,
                `"superscript"`) or plugin objects (e.g. a `mistune.directives.FencedDirective`
                for MyST-style admonitions).
        """
        super().__init__(options, on_unsupported=on_unsupported)
        import mistune

        o = self.options
        selected = {
            "table": o.tables,
            "strikethrough": o.strikethrough,
            "url": o.autolinks,
            "task_lists": o.task_lists,
            "footnotes": o.footnotes,
            "math": o.math,
            "def_list": o.definition_lists,
            "superscript": o.superscript,
            "subscript": o.subscript,
            "mark": o.mark,
        }
        names: list[str | Callable[..., None]] = [n for n, enabled in selected.items() if enabled]
        names += [p for p in plugins if p not in names]
        self._plugin_names = names
        self._ast_md: Any = None
        self._md = mistune.create_markdown(
            escape=not o.raw_html,
            hard_wrap=o.hard_breaks,
            plugins=names,  # type: ignore[arg-type]
        )
        if o.heading_ids:
            self._md.before_render_hooks.append(_add_heading_ids)

    def _render(self, text: str) -> str:
        return str(self._md(text))

    def _iter_events(self, text: str) -> Iterator[ev.Event]:
        if self._ast_md is None:
            import mistune

            o = self.options
            self._ast_md = mistune.create_markdown(
                renderer=None,
                escape=not o.raw_html,
                hard_wrap=o.hard_breaks,
                plugins=self._plugin_names,  # type: ignore[arg-type]
            )
            if o.heading_ids:
                self._ast_md.before_render_hooks.append(_add_heading_ids)
        tokens = self._ast_md(text)
        if isinstance(tokens, list):
            for tok in tokens:
                yield from _walk_token(tok)


def _norm_align(value: Any) -> ev.Alignment:
    if value in ("left", "center", "right"):
        return value
    return None


def _leaf_token(tok: dict[str, Any]) -> ev.Event | None:
    kind = tok.get("type", "")
    attrs = tok.get("attrs") or {}
    event: ev.Event | None = None
    if kind == "text":
        event = ev.Text(decode_entities(str(tok.get("raw", ""))))
    elif kind == "codespan":
        event = ev.Code(str(tok.get("raw", "")))
    elif kind == "block_code":
        event = ev.CodeBlock(code=str(tok.get("raw", "")), info=str(attrs.get("info", "")).strip())
    elif kind == "softbreak":
        event = ev.SoftBreak()
    elif kind == "linebreak":
        event = ev.HardBreak()
    elif kind == "thematic_break":
        event = ev.ThematicBreak()
    elif kind == "block_html":
        event = ev.Html(str(tok.get("raw", "")), block=True)
    elif kind == "inline_html":
        event = ev.Html(str(tok.get("raw", "")), block=False)
    elif kind == "inline_math":
        event = ev.Math(str(tok.get("raw", "")), display=False)
    elif kind == "block_math":
        event = ev.Math(str(tok.get("raw", "")), display=True)
    elif kind == "footnote_ref":
        event = ev.FootnoteReference(label=str(tok.get("raw", attrs.get("index", ""))))
    return event


def _walk_token(tok: dict[str, Any]) -> Iterator[ev.Event]:
    kind = tok.get("type", "")
    attrs = tok.get("attrs") or {}
    children: list[dict[str, Any]] = tok.get("children") or []

    if kind == "blank_line":
        return

    if (leaf := _leaf_token(tok)) is not None:
        yield leaf
        return

    if kind == "table_head":
        head = ev.TableHead()
        row = ev.TableRow()
        yield ev.Start(head)
        yield ev.Start(row)
        for child in children:
            yield from _walk_token(child)
        yield ev.End(row)
        yield ev.End(head)
        return

    tag: ev.Tag | None = None
    simple_tags: dict[str, ev.Tag] = {
        "paragraph": ev.Paragraph(),
        "block_quote": ev.BlockQuote(),
        "list_item": ev.ListItem(),
        "task_list_item": ev.ListItem(),
        "emphasis": ev.Emphasis(),
        "strong": ev.Strong(),
        "strikethrough": ev.Strikethrough(),
        "superscript": ev.Superscript(),
        "subscript": ev.Subscript(),
        "mark": ev.Mark(),
        "table_body": ev.TableBody(),
        "table_row": ev.TableRow(),
        "def_list": ev.DefinitionList(),
        "def_list_head": ev.DefinitionTerm(),
        "def_list_item": ev.DefinitionDescription(),
    }
    if kind in simple_tags:
        tag = simple_tags[kind]
    elif kind == "heading":
        raw_id = attrs.get("id")
        tag = ev.Heading(level=int(attrs["level"]), id=str(raw_id) if raw_id is not None else None)
    elif kind == "list":
        tag = ev.List(ordered=bool(attrs.get("ordered", False)), start=int(attrs.get("start", 1)))
    elif kind == "link":
        title = decode_entities(str(attrs.get("title") or ""))
        tag = ev.Link(url=str(attrs.get("url", "")), title=title)
    elif kind == "image":
        title = decode_entities(str(attrs.get("title") or ""))
        tag = ev.Image(url=str(attrs.get("url", "")), title=title)
    elif kind == "table":
        aligns: tuple[ev.Alignment, ...] = ()
        for child in children:
            if child.get("type") == "table_head":
                aligns = tuple(
                    _norm_align((c.get("attrs") or {}).get("align"))
                    for c in (child.get("children") or [])
                )
                break
        tag = ev.Table(alignments=aligns)
    elif kind == "table_cell":
        tag = ev.TableCell(
            header=bool(attrs.get("head", False)),
            align=_norm_align(attrs.get("align")),
        )
    elif kind == "footnote_item":
        tag = ev.FootnoteDefinition(label=str(attrs.get("key", attrs.get("index", ""))))

    if tag is not None:
        yield ev.Start(tag)
    if kind == "task_list_item":
        yield ev.TaskListMarker(bool(attrs.get("checked", False)))
    for child in children:
        yield from _walk_token(child)
    if tag is not None:
        yield ev.End(tag)
