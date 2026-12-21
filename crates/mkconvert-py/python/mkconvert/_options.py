"""The options, as plain dataclasses that also work as pydantic submodels."""

from dataclasses import dataclass
from typing import Any, ClassVar, Literal, Self

MarkdownEngine = Literal["comrak", "pulldown-cmark"]
"""Parsers for Markdown."""
HtmlEngine = Literal["mdream", "htmd"]
"""Converters for HTML."""
ListMarker = Literal["-", "*", "+"]
"""Marker of unordered list items."""

# Read by pydantic when the options are used in its models (no import needed): unknown names are
# errors, and the docstrings below become descriptions in the JSON schema.
_PYDANTIC_CONFIG: dict[str, Any] = {"extra": "forbid", "use_attribute_docstrings": True}


@dataclass(frozen=True, kw_only=True, slots=True)
class ComrakOptions:
    """Markdown options only comrak has (`MarkdownOptions.comrak`)."""

    __pydantic_config__: ClassVar[dict[str, Any]] = _PYDANTIC_CONFIG

    underline: bool = False
    """`__underline__`."""
    spoiler: bool = False
    """`||spoiler||`."""
    greentext: bool = False
    """`>greentext` lines are no block quotes."""
    multiline_block_quotes: bool = False
    """`>>>` fenced block quotes."""
    math_code: bool = False
    """`` $`math`$ `` math syntax."""
    relaxed_autolinks: bool = False
    """Looser autolink detection (with `autolinks`)."""
    relaxed_task_lists: bool = False
    """Any character as task list check mark (with `task_lists`)."""
    default_info_string: str | None = None
    """Language of fenced code blocks without one."""
    github_pre_lang: bool = False
    """GitHub-style `<pre lang="...">` code blocks."""
    full_info_string: bool = False
    """Keep the rest of the info string as `data-meta`."""
    sourcepos: bool = False
    """Add `data-sourcepos` attributes."""


@dataclass(frozen=True, kw_only=True, slots=True)
class MarkdownOptions:
    """Options for Markdown -> HTML and events.

    The defaults are plain CommonMark: every extension off, raw HTML passed through. Only a
    leading front matter block is dropped. comrak supports every option, pulldown-cmark all but
    `autolinks`, `mark` and `comrak`.
    """

    __pydantic_config__: ClassVar[dict[str, Any]] = _PYDANTIC_CONFIG

    tables: bool = False
    """GFM pipe tables."""
    strikethrough: bool = False
    """`~~text~~` -> `<del>`."""
    autolinks: bool = False
    """Link bare URLs (`https://...`, `www.`) like GFM's autolink extension."""
    task_lists: bool = False
    """`- [x] item` -> list items with checkboxes."""
    footnotes: bool = False
    """`text[^1]` references and `[^1]: ...` definitions."""
    heading_ids: bool = False
    """Give headings GitHub's anchors as ids, unique with `-1`, `-2`, ... suffixes."""
    heading_id_prefix: str = ""
    """Put this in front of every heading id (with `heading_ids`), e.g. `"h-"`."""
    alerts: bool = False
    """GitHub alerts: `> [!NOTE]`, `> [!WARNING]`, ..."""
    math: bool = False
    """`$inline$` and `$$display$$` math, rendered as markup for MathJax / KaTeX."""
    definition_lists: bool = False
    """`Term` followed by `: definition` lines -> `<dl>`."""
    superscript: bool = False
    """`^text^` -> `<sup>`."""
    subscript: bool = False
    """`~text~` -> `<sub>` (with `strikethrough`, `~~text~~` stays `<del>`)."""
    mark: bool = False
    """`==text==` -> `<mark>`."""
    heading_attributes: bool = False
    """`# Heading {#id .class}`: explicit id and classes for a heading."""
    wikilinks: bool = False
    """`[[Page]]` -> a link to `Page`."""
    hard_breaks: bool = False
    """Render every newline inside a paragraph as `<br>`."""
    smart_punctuation: bool = False
    """Typographic quotes, dashes and ellipses."""
    raw_html: bool = True
    """Pass raw HTML through. `False` shows it as text and empties `javascript:` and similar links.

    For untrusted input use `mkconvert.sanitize` on the result, too.
    """
    front_matter: bool = True
    """Drop a leading `---`-delimited front matter block instead of rendering it."""
    comrak: ComrakOptions = ComrakOptions()
    """Options only comrak has."""

    @classmethod
    def gfm(cls, **changes: Any) -> Self:
        """GitHub Flavored Markdown: tables, strikethrough, autolinks and task lists.

        Args:
            changes: Further options to set, e.g. `footnotes=True`.
        """
        values: dict[str, Any] = dict.fromkeys(
            ("tables", "strikethrough", "autolinks", "task_lists"), True
        )
        return cls(**(values | changes))


@dataclass(frozen=True, kw_only=True, slots=True)
class HtmdOptions:
    """HTML -> Markdown options only htmd has (`HtmlToMarkdownOptions.htmd`)."""

    __pydantic_config__: ClassVar[dict[str, Any]] = _PYDANTIC_CONFIG

    hr_style: Literal["dashes", "asterisks", "underscores"] = "dashes"
    """`- - -`, `* * *` or `_ _ _` for `<hr>`."""
    link_reference_style: Literal["full", "collapsed", "shortcut"] = "full"
    """`[text][1]`, `[text][]` or `[text]` (with `link_style="reference"`)."""
    preformatted_code: bool = False
    """Keep the whitespace of inline `<code>` as is."""
    pad_table_cells: bool = True
    """Pad table cells to the width of their column."""
    ul_bullet_spacing: int = 1
    """Spaces after a bullet list marker."""
    ol_number_spacing: int = 1
    """Spaces after an ordered list number."""
    translation_mode: Literal["pure", "faithful"] = "pure"
    """`"faithful"` keeps HTML that Markdown has no syntax for."""


@dataclass(frozen=True, kw_only=True, slots=True)
class HtmlToMarkdownOptions:
    """Options for HTML -> Markdown.

    mdream only supports `skip_tags`, htmd supports all but `bullet_marker="+"`.
    """

    __pydantic_config__: ClassVar[dict[str, Any]] = _PYDANTIC_CONFIG

    heading_style: Literal["atx", "setext"] = "atx"
    """`# Heading` (atx) or underlined headings (setext, h1 / h2 only)."""
    bullet_marker: ListMarker = "-"
    """Marker of unordered list items."""
    code_block_style: Literal["fenced", "indented"] = "fenced"
    """Fenced or indented code blocks."""
    code_fence: Literal["```", "~~~"] = "```"
    """Fence of fenced code blocks."""
    line_break: Literal["spaces", "backslash"] = "spaces"
    """`<br>` as two trailing spaces or a trailing backslash."""
    link_style: Literal["inline", "reference"] = "inline"
    """`[text](url)` or `[text][1]` with the URLs collected at the end."""
    skip_tags: tuple[str, ...] = ()
    """Tags to drop together with their content, e.g. `("nav", "aside")`."""
    htmd: HtmdOptions = HtmdOptions()
    """Options only htmd has."""
