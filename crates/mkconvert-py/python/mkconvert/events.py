"""Common event stream types for iterating over parsed Markdown documents."""

from dataclasses import dataclass
from typing import Literal

Alignment = Literal["left", "center", "right"] | None
"""Column / cell alignment in a GFM table."""


# --- Container tags (carried by Start / End events) ---


@dataclass(frozen=True, slots=True)
class Paragraph:
    """A paragraph block."""


@dataclass(frozen=True, slots=True)
class Heading:
    """A heading (`#` .. `######`)."""

    level: int
    id: str | None = None


@dataclass(frozen=True, slots=True)
class BlockQuote:
    """A block quote (`>`)."""


@dataclass(frozen=True, slots=True)
class Alert:
    """A GitHub alert block (`> [!NOTE]`, `> [!WARNING]`, ...)."""

    kind: str
    title: str | None = None
    """The title, if the document gives one (`> [!NOTE] Title`, comrak only)."""


@dataclass(frozen=True, slots=True)
class List:
    """An ordered or unordered list."""

    ordered: bool = False
    start: int = 1


@dataclass(frozen=True, slots=True)
class ListItem:
    """An item in a `List`."""


@dataclass(frozen=True, slots=True)
class Emphasis:
    """Emphasized inline span (`*text*`)."""


@dataclass(frozen=True, slots=True)
class Strong:
    """Strong inline span (`**text**`)."""


@dataclass(frozen=True, slots=True)
class Strikethrough:
    """Strikethrough inline span (`~~text~~`)."""


@dataclass(frozen=True, slots=True)
class Superscript:
    """Superscript inline span (`^text^`)."""


@dataclass(frozen=True, slots=True)
class Subscript:
    """Subscript inline span (`~text~`)."""


@dataclass(frozen=True, slots=True)
class Mark:
    """Highlighted inline span (`==text==`)."""


@dataclass(frozen=True, slots=True)
class Link:
    """A hyperlink (`[label](url "title")`)."""

    url: str
    title: str = ""


@dataclass(frozen=True, slots=True)
class Image:
    """An image (`![alt](url "title")`); child events hold the alt text."""

    url: str
    title: str = ""


@dataclass(frozen=True, slots=True)
class Table:
    """A GFM pipe table."""

    alignments: tuple[Alignment, ...] = ()


@dataclass(frozen=True, slots=True)
class TableHead:
    """The header section of a `Table`."""


@dataclass(frozen=True, slots=True)
class TableBody:
    """The body section of a `Table`."""


@dataclass(frozen=True, slots=True)
class TableRow:
    """A row in a `TableHead` or `TableBody`."""


@dataclass(frozen=True, slots=True)
class TableCell:
    """A cell in a `TableRow`."""

    header: bool = False
    align: Alignment = None


@dataclass(frozen=True, slots=True)
class FootnoteDefinition:
    """A footnote definition (`[^label]: ...`)."""

    label: str


@dataclass(frozen=True, slots=True)
class DefinitionList:
    """A definition list (`<dl>`)."""


@dataclass(frozen=True, slots=True)
class DefinitionTerm:
    """A term in a `DefinitionList` (`<dt>`)."""


@dataclass(frozen=True, slots=True)
class DefinitionDescription:
    """A description in a `DefinitionList` (`<dd>`)."""


type Tag = (
    Paragraph
    | Heading
    | BlockQuote
    | Alert
    | List
    | ListItem
    | Emphasis
    | Strong
    | Strikethrough
    | Superscript
    | Subscript
    | Mark
    | Link
    | Image
    | Table
    | TableHead
    | TableBody
    | TableRow
    | TableCell
    | FootnoteDefinition
    | DefinitionList
    | DefinitionTerm
    | DefinitionDescription
)
"""Container tag carried by `Start` and `End` events."""


# --- Events ---


@dataclass(frozen=True, slots=True)
class Start:
    """Marks the start of a container element."""

    tag: Tag


@dataclass(frozen=True, slots=True)
class End:
    """Marks the end of a container element (matches the corresponding `Start.tag`)."""

    tag: Tag


@dataclass(frozen=True, slots=True)
class Text:
    """Plain text content."""

    text: str


@dataclass(frozen=True, slots=True)
class Code:
    """An inline code span (`` `code` ``)."""

    text: str


@dataclass(frozen=True, slots=True)
class CodeBlock:
    """A fenced or indented code block."""

    code: str
    info: str = ""


@dataclass(frozen=True, slots=True)
class SoftBreak:
    """A soft line break (newline inside a paragraph)."""


@dataclass(frozen=True, slots=True)
class HardBreak:
    """A hard line break (`<br>`)."""


@dataclass(frozen=True, slots=True)
class ThematicBreak:
    """A horizontal rule (`---`)."""


@dataclass(frozen=True, slots=True)
class Html:
    """Raw HTML (block or inline)."""

    html: str
    block: bool = False


@dataclass(frozen=True, slots=True)
class TaskListMarker:
    """A GFM task-list checkbox (`- [x]` / `- [ ]`)."""

    checked: bool


@dataclass(frozen=True, slots=True)
class Math:
    """Inline (`$...$`) or display (`$$...$$`) math."""

    text: str
    display: bool = False


@dataclass(frozen=True, slots=True)
class FootnoteReference:
    """A footnote reference (`[^label]`)."""

    label: str


type Event = (
    Start
    | End
    | Text
    | Code
    | CodeBlock
    | SoftBreak
    | HardBreak
    | ThematicBreak
    | Html
    | TaskListMarker
    | Math
    | FootnoteReference
)
"""Any event yielded by `mkconvert.iter_events`."""


@dataclass(frozen=True, slots=True)
class Span:
    """Where an event comes from: character offsets into the source, `text[start:end]`.

    Yielded next to each event by `iter_events_with_spans`. Offsets refer to the text
    passed in, including a front matter block that was stripped before parsing.
    """

    start: int
    end: int

    def lines(self, text: str) -> tuple[int, int]:
        """First and last line (1-based) of the span in `text`, the source it came from."""
        first = text.count("\n", 0, self.start) + 1
        last = first + text.count("\n", self.start, max(self.start, self.end - 1))
        return first, last

    def shifted(self, offset: int) -> Span:
        """The same span `offset` characters further into the text."""
        return Span(self.start + offset, self.end + offset)


__all__ = [
    "Alert",
    "Alignment",
    "BlockQuote",
    "Code",
    "CodeBlock",
    "DefinitionDescription",
    "DefinitionList",
    "DefinitionTerm",
    "Emphasis",
    "End",
    "Event",
    "FootnoteDefinition",
    "FootnoteReference",
    "HardBreak",
    "Heading",
    "Html",
    "Image",
    "Link",
    "List",
    "ListItem",
    "Mark",
    "Math",
    "Paragraph",
    "SoftBreak",
    "Span",
    "Start",
    "Strikethrough",
    "Strong",
    "Subscript",
    "Superscript",
    "Table",
    "TableBody",
    "TableCell",
    "TableHead",
    "TableRow",
    "Tag",
    "TaskListMarker",
    "Text",
    "ThematicBreak",
]
