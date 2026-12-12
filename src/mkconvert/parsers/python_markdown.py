"""Parser using [Python-Markdown](https://python-markdown.github.io/) (pure Python)."""

import html
import re
import threading
from typing import TYPE_CHECKING, Any, ClassVar, Literal

from mkconvert import events as ev
from mkconvert.parsers.base import MarkdownParser, decode_entities


if TYPE_CHECKING:
    from collections.abc import Iterator, Mapping, Sequence
    import xml.etree.ElementTree as ET

    from markdown import Extension

    from mkconvert._core import OnUnsupported
    from mkconvert.parsers.base import MarkdownOptions


_HEADING_RE = re.compile(r"^h([1-6])$")
_CODE_BLOCK_RE = re.compile(
    r'^<pre><code(?:\s+class="([^"]*)")?>(.*)</code></pre>\s*$',
    re.DOTALL,
)
_CHECKBOX_RE = re.compile(r'^<input\b[^>]*type=["\']checkbox["\'][^>]*>$', re.IGNORECASE)
_TEXT_ALIGN_RE = re.compile(r"text-align\s*:\s*(left|center|right)", re.IGNORECASE)
_ENTITY_RE = re.compile(r"&(?:#[0-9]+|#[xX][0-9a-fA-F]+|[A-Za-z][A-Za-z0-9]*);")
# Placeholders Python-Markdown's postprocessors replace in the serialized HTML, which the
# event walk never produces: `markdown.util.AMP_SUBSTITUTE` ("&" of the entities that
# obfuscate autolinked e-mail addresses) and `markdown.extensions.footnotes.NBSP_PLACEHOLDER`
# (the space before a footnote's back link, which is left out like the link).
_AMP_SUBSTITUTE = "\x02amp\x03"
_NBSP_PLACEHOLDER = "\x02qq3936677670287331zz\x03"


def _text(text: str) -> str:
    """Tree text / attribute value as plain text: placeholders resolved, entities decoded."""
    return decode_entities(text.replace(_AMP_SUBSTITUTE, "&").replace(_NBSP_PLACEHOLDER, ""))


class PythonMarkdownParser(MarkdownParser):
    """Python-Markdown with pymdown-extensions (not CommonMark compliant).

    Fenced code blocks are always on. Strikethrough, task lists, autolinks, alerts and
    math come from pymdown-extensions. Alerts use `pymdownx.quotes` callouts, which
    render as admonitions (`<div class="admonition note">`, as MkDocs themes style them)
    and also accept Obsidian-style titles and foldable (`[!NOTE]+` / `[!NOTE]-`) callouts.
    """

    name = "python-markdown"
    requires = ("markdown", "pymdownx")
    extra = "markdown"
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
        "math",
        "definition_lists",
        "hard_breaks",
        "smart_punctuation",
        "raw_html",
        "superscript",
        "subscript",
        "mark",
        "heading_attributes",
        "wikilinks",
        "front_matter",
    })

    def __init__(
        self,
        options: MarkdownOptions | None = None,
        *,
        on_unsupported: OnUnsupported = "warn",
        extensions: Sequence[str | Extension] = (),
        extension_configs: Mapping[str, Mapping[str, Any]] | None = None,
        output_format: Literal["html", "xhtml"] = "html",
    ) -> None:
        """Create a Python-Markdown parser.

        Args:
            options: Common options.
            on_unsupported: See `Backend`.
            extensions: Further extensions, e.g. `"admonition"` or `"pymdownx.superfences"`.
            extension_configs: Settings per extension name; merged over the ones mkconvert
                uses for the common options.
            output_format: `"html"` or `"xhtml"`.
        """
        super().__init__(options, on_unsupported=on_unsupported)
        import markdown

        o = self.options
        selected = {
            "tables": o.tables,
            "pymdownx.tilde": o.strikethrough or o.subscript,
            "pymdownx.caret": o.superscript,
            "pymdownx.mark": o.mark,
            "attr_list": o.heading_attributes,
            "wikilinks": o.wikilinks,
            "pymdownx.magiclink": o.autolinks,
            "pymdownx.tasklist": o.task_lists,
            "footnotes": o.footnotes,
            "toc": o.heading_ids,
            "pymdownx.quotes": o.alerts,
            "pymdownx.arithmatex": o.math,
            "def_list": o.definition_lists,
            "nl2br": o.hard_breaks,
            "smarty": o.smart_punctuation,
        }
        exts: list[str | Extension] = ["fenced_code"]
        exts += [name for name, enabled in selected.items() if enabled]
        exts += list(extensions)
        configs: dict[str, Any] = {
            "pymdownx.tilde": {"delete": o.strikethrough, "subscript": o.subscript},
            "pymdownx.caret": {"insert": False},
            "pymdownx.arithmatex": {"generic": True},
            "pymdownx.quotes": {"callouts": True},
        }
        for name, cfg in (extension_configs or {}).items():
            configs[name] = {**configs.get(name, {}), **cfg}
        self._md = markdown.Markdown(
            extensions=exts, extension_configs=configs, output_format=output_format
        )
        if not o.raw_html:
            self._md.preprocessors.deregister("html_block")
            self._md.inlinePatterns.deregister("html")
        self._lock = threading.Lock()

    def _render(self, text: str) -> str:
        with self._lock:
            return self._md.reset().convert(text)

    def _iter_events(self, text: str) -> Iterator[ev.Event]:
        # The Markdown object keeps per-document state (see `_render`), which the walk
        # reads (`htmlStash`): collect the events under the lock, then yield them, so a
        # consumer may call convert() while iterating without deadlocking.
        with self._lock:
            events = list(self._collect_events(text))
        yield from events

    def _collect_events(self, text: str) -> Iterator[ev.Event]:
        from markdown import util
        from markdown.treeprocessors import PrettifyTreeprocessor

        md = self._md.reset()
        lines = text.replace("\r\n", "\n").replace("\r", "\n").split("\n")
        for prep in md.preprocessors:
            lines = prep.run(lines)
        root = md.parser.parseDocument(lines).getroot()
        if root is None:
            return
        for tp in md.treeprocessors:
            # "prettify" only adds serializer newlines (between blocks, after `<br>`),
            # which would show up as text events
            if isinstance(tp, PrettifyTreeprocessor):
                continue
            new_root = tp.run(root)
            if new_root is not None:
                root = new_root
        placeholder_re = util.HTML_PLACEHOLDER_RE
        stash: list[Any] = md.htmlStash.rawHtmlBlocks
        alerts = self.options.alerts
        for child in root:
            yield from _walk_et(child, stash=stash, placeholder_re=placeholder_re, alerts=alerts)


def _norm_align(el: ET.Element) -> ev.Alignment:
    align = el.get("align", "").lower()
    if align in ("left", "center", "right"):
        return align  # type: ignore[return-value]
    if m := _TEXT_ALIGN_RE.search(el.get("style", "")):
        val = m.group(1).lower()
        if val in ("left", "center", "right"):
            return val  # type: ignore[return-value]
    return None


def _emit_stash(raw: Any, *, block: bool) -> ev.Event:
    text = str(raw)
    if m := _CODE_BLOCK_RE.match(text.strip()):
        cls = m.group(1) or ""
        info = ""
        for part in cls.split():
            if part.startswith("language-"):
                info = part.removeprefix("language-")
                break
        return ev.CodeBlock(code=html.unescape(m.group(2)), info=info)
    if _CHECKBOX_RE.match(text.strip()):
        return ev.TaskListMarker(checked="checked" in text.lower())
    if not block and _ENTITY_RE.fullmatch(text):
        # entities in the text (and the smarty extension's quotes and dashes) are stashed
        return ev.Text(html.unescape(text))
    return ev.Html(text, block=block)


def _emit_text(
    text: str | None,
    *,
    stash: list[str],
    placeholder_re: re.Pattern[str],
    block: bool = False,
) -> Iterator[ev.Event]:
    if not text:
        return
    pos = 0
    for m in placeholder_re.finditer(text):
        if before := _text(text[pos : m.start()]):
            yield ev.Text(before)
        idx = int(m.group(1))
        if 0 <= idx < len(stash):
            yield _emit_stash(stash[idx], block=block)
        pos = m.end()
    if after := _text(text[pos:]):
        yield ev.Text(after)


def _leaf_et(
    el: ET.Element,
    *,
    stash: list[str],
    placeholder_re: re.Pattern[str],
) -> ev.Event | None:
    tag_name = el.tag
    cls = el.get("class", "")
    event: ev.Event | None = None
    if tag_name in ("span", "div") and "arithmatex" in cls.split():
        raw = "".join(el.itertext())
        display = tag_name == "div" or raw.startswith(r"\[")
        body = raw.strip()
        if (body.startswith(r"\(") and body.endswith(r"\)")) or (
            body.startswith(r"\[") and body.endswith(r"\]")
        ):
            body = body[2:-2]
        event = ev.Math(body, display=display)
    elif tag_name == "sup" and el.get("id", "").startswith("fnref:"):
        link = el.find("a")
        label = (link.text if link is not None and link.text else el.get("id", "")[6:]) or ""
        event = ev.FootnoteReference(label=label)
    elif tag_name == "br":
        event = ev.HardBreak()
    elif tag_name == "hr":
        event = ev.ThematicBreak()
    elif tag_name == "pre":
        code_el = el.find("code")
        if code_el is not None:
            info = ""
            for part in code_el.get("class", "").split():
                if part.startswith("language-"):
                    info = part.removeprefix("language-")
                    break
            # code text is kept HTML-escaped in the tree (`markdown.util.code_escape`)
            code = html.unescape("".join(code_el.itertext()))
            if len(code_el) == 0:
                # Drop the blank lines an indented block keeps (as "prettify" does)
                code = code.rstrip() + "\n"
            event = ev.CodeBlock(code=code, info=info)
        else:
            event = ev.CodeBlock(code="".join(el.itertext()))
    elif tag_name == "code":
        event = ev.Code(html.unescape("".join(el.itertext())))
    elif (
        tag_name == "p"
        and len(el) == 0
        and el.text
        and (m := placeholder_re.fullmatch(el.text.strip()))
    ):
        idx = int(m.group(1))
        if 0 <= idx < len(stash):
            event = _emit_stash(stash[idx], block=True)
    return event


def _walk_et(
    el: ET.Element,
    *,
    stash: list[str],
    placeholder_re: re.Pattern[str],
    alerts: bool = False,
) -> Iterator[ev.Event]:
    tag_name = el.tag
    cls = el.get("class", "")

    if tag_name == "a" and "footnote-backref" in cls.split():
        return
    # pymdownx.quotes callout: the title is markup, not content (like the other parsers)
    if alerts and "admonition-title" in cls.split():
        return

    if tag_name == "div" and "footnote" in cls.split():
        for li in el.findall(".//ol/li"):
            fn_id = li.get("id", "")
            label = fn_id.removeprefix("fn:") if fn_id.startswith("fn:") else fn_id
            fn_tag = ev.FootnoteDefinition(label=label)
            yield ev.Start(fn_tag)
            yield from _emit_text(li.text, stash=stash, placeholder_re=placeholder_re)
            for child in li:
                yield from _walk_et(
                    child, stash=stash, placeholder_re=placeholder_re, alerts=alerts
                )
                yield from _emit_text(child.tail, stash=stash, placeholder_re=placeholder_re)
            yield ev.End(fn_tag)
        return

    if (leaf := _leaf_et(el, stash=stash, placeholder_re=placeholder_re)) is not None:
        yield leaf
        return

    if tag_name == "img":
        img = ev.Image(url=_text(el.get("src", "")), title=_text(el.get("title", "")))
        yield ev.Start(img)
        if alt := _text(el.get("alt", "")):
            yield ev.Text(alt)
        yield ev.End(img)
        return

    tag: ev.Tag | None = None
    if hm := _HEADING_RE.match(tag_name):
        tag = ev.Heading(level=int(hm.group(1)), id=el.get("id"))
    elif tag_name == "p":
        tag = ev.Paragraph()
    elif tag_name == "blockquote":
        tag = ev.BlockQuote()
    elif alerts and tag_name == "div" and "admonition" in (classes := cls.split()):
        kind = next((c for c in classes if c != "admonition"), "note")
        tag = ev.Alert(kind=kind)
    elif tag_name == "ul":
        tag = ev.List(ordered=False)
    elif tag_name == "ol":
        tag = ev.List(ordered=True, start=int(el.get("start", "1")))
    elif tag_name == "li":
        tag = ev.ListItem()
    elif tag_name == "em":
        tag = ev.Emphasis()
    elif tag_name == "strong":
        tag = ev.Strong()
    elif tag_name in ("del", "s"):
        tag = ev.Strikethrough()
    elif tag_name == "sup" and not el.get("id", "").startswith("fnref"):
        tag = ev.Superscript()
    elif tag_name == "sub":
        tag = ev.Subscript()
    elif tag_name == "mark":
        tag = ev.Mark()
    elif tag_name == "a":
        tag = ev.Link(url=_text(el.get("href", "")), title=_text(el.get("title", "")))
    elif tag_name == "table":
        first_row = el.find(".//tr")
        aligns = tuple(_norm_align(c) for c in first_row) if first_row is not None else ()
        tag = ev.Table(alignments=aligns)
    elif tag_name == "thead":
        tag = ev.TableHead()
    elif tag_name == "tbody":
        tag = ev.TableBody()
    elif tag_name == "tr":
        tag = ev.TableRow()
    elif tag_name in ("th", "td"):
        tag = ev.TableCell(header=tag_name == "th", align=_norm_align(el))
    elif tag_name == "dl":
        tag = ev.DefinitionList()
    elif tag_name == "dt":
        tag = ev.DefinitionTerm()
    elif tag_name == "dd":
        tag = ev.DefinitionDescription()

    if tag is not None:
        yield ev.Start(tag)
    yield from _emit_text(el.text, stash=stash, placeholder_re=placeholder_re)
    for child in el:
        yield from _walk_et(child, stash=stash, placeholder_re=placeholder_re, alerts=alerts)
        yield from _emit_text(child.tail, stash=stash, placeholder_re=placeholder_re)
    if tag is not None:
        yield ev.End(tag)
