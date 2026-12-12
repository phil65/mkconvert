"""`Document`: rendered HTML together with front matter, title and table of contents."""

from dataclasses import dataclass
from functools import cached_property
import html as html_lib
import re
from typing import Any

from mkconvert._core import MissingDependencyError
from mkconvert.slugs import HEADING_RE, heading_text


@dataclass(frozen=True, slots=True)
class TocEntry:
    """A heading of a rendered document."""

    level: int
    """Heading level, 1 to 6."""
    text: str
    """Visible text (no markup, entities decoded, footnote references dropped)."""
    id: str | None = None
    """The heading's `id` attribute, if it has one (see `MarkdownOptions.heading_ids`)."""
    children: tuple[TocEntry, ...] = ()
    """Headings nested below this one (in `Document.toc`)."""


def extract_headings(html: str) -> list[TocEntry]:
    """All `<h1>` .. `<h6>` of `html` in document order, as a flat list."""
    entries = []
    for match in HEADING_RE.finditer(html):
        attrs = match.group(2) or ""
        heading_id = _id_attribute(attrs)
        entries.append(TocEntry(int(match.group(1)), heading_text(match.group(3)), heading_id))
    return entries


_ID_ATTR = re.compile(r"""\sid\s*=\s*(?:"([^"]*)"|'([^']*)')""", re.I)


def _id_attribute(attrs: str) -> str | None:
    if (m := _ID_ATTR.search(attrs)) is None:
        return None
    return html_lib.unescape(m.group(1) if m.group(1) is not None else m.group(2))


def _nest(entries: list[TocEntry]) -> tuple[TocEntry, ...]:
    """Nest each heading below the closest preceding heading of a lower level."""
    root: list[TocEntry] = []
    # open headings with the children collected so far; rebuilt with them when closed
    stack: list[tuple[TocEntry, list[TocEntry]]] = []

    def close(entry: TocEntry, children: list[TocEntry]) -> TocEntry:
        return TocEntry(entry.level, entry.text, entry.id, tuple(children))

    for entry in entries:
        while stack and stack[-1][0].level >= entry.level:
            done = close(*stack.pop())
            (stack[-1][1] if stack else root).append(done)
        stack.append((entry, []))
    while stack:
        done = close(*stack.pop())
        (stack[-1][1] if stack else root).append(done)
    return tuple(root)


@dataclass(frozen=True)
class Document:
    """The result of `mkconvert.render`: HTML plus what a page around it needs.

    `str(document)` is the HTML.
    """

    html: str
    """The rendered HTML."""
    front_matter: str | None = None
    """The raw (unparsed) front matter block, `None` if there is none or it was rendered
    (`MarkdownOptions(front_matter=False)`)."""

    def __str__(self) -> str:
        return self.html

    @cached_property
    def metadata(self) -> dict[str, Any]:
        """The front matter parsed as YAML (needs the `yaml` extra); `{}` without one.

        Raises:
            MissingDependencyError: There is front matter but PyYAML is not installed.
        """
        if not self.front_matter or not self.front_matter.strip():
            return {}
        try:
            import yaml
        except ImportError as e:
            msg = "Document.metadata needs 'pyyaml'. Install it with: pip install 'mkconvert[yaml]'"
            raise MissingDependencyError(msg) from e
        data = yaml.safe_load(self.front_matter)
        return data if isinstance(data, dict) else {}

    @cached_property
    def headings(self) -> list[TocEntry]:
        """All headings in document order (flat, without `children`)."""
        return extract_headings(self.html)

    @cached_property
    def toc(self) -> tuple[TocEntry, ...]:
        """The headings as a tree: each heading holds the lower-level ones after it."""
        return _nest(self.headings)

    @cached_property
    def title(self) -> str | None:
        """The text of the first `<h1>`, or `None`."""
        return next((h.text for h in self.headings if h.level == 1), None)
