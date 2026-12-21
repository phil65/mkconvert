"""`Document`: rendered HTML together with front matter, title and table of contents."""

from dataclasses import dataclass
from functools import cached_property
from typing import Any


@dataclass(frozen=True, slots=True)
class TocEntry:
    """A heading of a document."""

    level: int
    """Heading level, 1 to 6."""
    text: str
    """Visible text (no markup, no footnote references)."""
    id: str | None = None
    """The heading's `id` attribute, if it has one (see `MarkdownOptions.heading_ids`)."""
    children: tuple[TocEntry, ...] = ()
    """Headings nested below this one (in `Document.toc`)."""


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
    headings: tuple[TocEntry, ...] = ()
    """All headings in document order (flat, without `children`)."""

    def __str__(self) -> str:
        return self.html

    @cached_property
    def metadata(self) -> dict[str, Any]:
        """The front matter parsed as YAML (needs the `yaml` extra); `{}` without one.

        Raises:
            ImportError: There is front matter but PyYAML is not installed.
        """
        if not self.front_matter or not self.front_matter.strip():
            return {}
        try:
            import yaml
        except ImportError as e:
            msg = "Document.metadata needs 'pyyaml'. Install it with: pip install 'mkconvert[yaml]'"
            raise ImportError(msg) from e
        data = yaml.safe_load(self.front_matter)
        return data if isinstance(data, dict) else {}

    @cached_property
    def toc(self) -> tuple[TocEntry, ...]:
        """The headings as a tree: each heading holds the lower-level ones after it."""
        return _nest(self.headings)

    @cached_property
    def title(self) -> str | None:
        """The text of the first level 1 heading, or `None`."""
        return next((h.text for h in self.headings if h.level == 1), None)


def _nest(entries: tuple[TocEntry, ...]) -> tuple[TocEntry, ...]:
    """Nest each heading below the closest preceding heading of a lower level."""
    root: list[TocEntry] = []
    # open headings with the children collected so far; rebuilt with them when closed
    stack: list[tuple[TocEntry, list[TocEntry]]] = []

    def close_last() -> None:
        entry, children = stack.pop()
        done = TocEntry(entry.level, entry.text, entry.id, tuple(children))
        (stack[-1][1] if stack else root).append(done)

    for entry in entries:
        while stack and stack[-1][0].level >= entry.level:
            close_last()
        stack.append((entry, []))
    while stack:
        close_last()
    return tuple(root)
