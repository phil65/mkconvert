"""Small helpers around conversion: front matter, title extraction, sanitizing."""

from html.parser import HTMLParser
import re
from typing import TYPE_CHECKING, Any, Literal

from mkconvert._core import MissingDependencyError


if TYPE_CHECKING:
    from collections.abc import Mapping, Set as AbstractSet


_FRONT_MATTER = re.compile(
    r"\A\ufeff?---[ \t]*\r?\n(.*?\r?\n)??(?:---|\.\.\.)[ \t]*(?:\r?\n|\Z)", re.S
)


def split_front_matter(text: str) -> tuple[str | None, str]:
    """Split a leading `---`-delimited front matter block off `text`.

    The block may end with `---` or `...`. It is returned unparsed (usually YAML). A
    byte order mark before it is dropped with it.

    Returns:
        `(front_matter, body)`; `front_matter` is `None` if there is none.
    """
    if match := _FRONT_MATTER.match(text):
        return match.group(1) or "", text[match.end() :]
    return None, text


class _TitleParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.in_h1 = False
        self.parts: list[str] = []
        self.done = False

    def handle_starttag(self, tag: str, attrs: Any) -> None:
        if self.done:
            return
        if tag == "h1":
            self.in_h1 = True
        elif self.in_h1 and tag == "br":
            self.parts.append(" ")

    def handle_endtag(self, tag: str) -> None:
        if self.in_h1 and tag == "h1":
            self.in_h1 = False
            self.done = True

    def handle_data(self, data: str) -> None:
        if self.in_h1:
            self.parts.append(data)


def extract_title(html: str) -> str | None:
    """Return the text of the first `<h1>` in `html`, or `None` if there is none.

    Markup inside the heading (emphasis, permalink anchors) is dropped and entities
    are unescaped.
    """
    parser = _TitleParser()
    parser.feed(html)
    parser.close()
    if not parser.done and not parser.in_h1:
        return None
    return " ".join("".join(parser.parts).split())


MARKDOWN_TAGS = frozenset({"input", "section"})
"""Tags the `"markdown"` sanitize preset allows on top of nh3's defaults."""

MARKDOWN_ATTRIBUTES: dict[str, frozenset[str]] = {
    # heading / footnote ids, code languages, task list, alert and math classes
    "*": frozenset({"id", "class"}),
    "a": frozenset({"title", "aria-label", "data-footnote-ref", "data-footnote-backref"}),
    "img": frozenset({"title"}),
    "abbr": frozenset({"title"}),
    "pre": frozenset({"lang"}),  # GitHub-style `<pre lang="py">`
    "code": frozenset({"data-math-style"}),
    "span": frozenset({"data-math-style"}),
    "section": frozenset({"data-footnotes"}),
    "th": frozenset({"style"}),  # only `text-align` survives, see `filter_style_properties`
    "td": frozenset({"style"}),
    "input": frozenset({"checked"}),  # every `<input>` becomes a disabled checkbox
}
"""Attributes the `"markdown"` sanitize preset allows on top of nh3's defaults."""


def sanitize(
    html: str,
    *,
    preset: Literal["default", "markdown"] = "default",
    extra_attributes: Mapping[str, AbstractSet[str]] | None = None,
    **nh3_options: Any,
) -> str:
    """Sanitize HTML with [nh3](https://github.com/messense/nh3) (needs the `nh3` extra).

    The `"default"` preset uses nh3's safe defaults, which drop e.g. `id` and `class`
    attributes (heading ids, code block languages) and task list checkboxes.
    The `"markdown"` preset keeps what Markdown parsers produce: ids and classes, link and
    image titles, task list checkboxes (every `<input>` becomes a disabled checkbox), table cell
    alignment (`style` with only `text-align`), footnote sections and math markup.
    Scripts, event handlers and `javascript:` URLs are removed either way.

    Ids can shadow global JavaScript names (DOM clobbering); if that matters, prefix them
    (`MarkdownOptions.heading_id_prefix`).

    Args:
        html: HTML to clean.
        preset: `"default"` (nh3's defaults) or `"markdown"`.
        extra_attributes: Attributes to allow in addition to the allowed ones, per tag;
            the key `"*"` means all tags, e.g. `{"*": {"id", "class"}}`.
        nh3_options: Keyword arguments for `nh3.clean`, e.g. `tags`, `attributes`,
            `url_schemes`, `link_rel`. They override the preset.
    """
    try:
        import nh3
    except ImportError as e:
        msg = "sanitize() needs 'nh3'. Install it with: pip install 'mkconvert[nh3]'"
        raise MissingDependencyError(msg) from e

    if preset == "markdown":
        preset_options: dict[str, Any] = {
            "tags": set(nh3.ALLOWED_TAGS) | MARKDOWN_TAGS,
            "attributes": _merge_attributes(nh3.ALLOWED_ATTRIBUTES, MARKDOWN_ATTRIBUTES),
            # task list checkboxes; no other form fields
            "set_tag_attribute_values": {"input": {"type": "checkbox", "disabled": ""}},
            "filter_style_properties": {"text-align"},
        }
        nh3_options = preset_options | nh3_options
    if extra_attributes:
        base_attributes = nh3_options.get("attributes")
        if base_attributes is None:
            base_attributes = nh3.ALLOWED_ATTRIBUTES
        nh3_options["attributes"] = _merge_attributes(base_attributes, extra_attributes)
    return nh3.clean(html, **nh3_options)


def _merge_attributes(
    base: Mapping[str, AbstractSet[str]], extra: Mapping[str, AbstractSet[str]]
) -> dict[str, set[str]]:
    attributes = {tag: set(names) for tag, names in base.items()}
    for tag, names in extra.items():
        attributes[tag] = attributes.get(tag, set()) | set(names)
    return attributes
