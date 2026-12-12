"""Markdown -> Markdown formatters: normalize Markdown source.

Importing this package does not import any formatter library: each formatter imports its
library when instantiated.
"""

from abc import abstractmethod
from typing import TYPE_CHECKING, Any, ClassVar, Literal

from mkconvert._core import Backend, Registry
from mkconvert.parsers.base import MarkdownOptions
from mkconvert.utils import split_front_matter


if TYPE_CHECKING:
    from mkconvert._core import OnUnsupported, Options


RENDER_ONLY_OPTIONS = frozenset({
    "heading_ids",
    "slugify",
    "heading_id_prefix",
    "hard_breaks",
    "smart_punctuation",
    "raw_html",
})
"""Options that only change the HTML output: formatters ignore them."""


class MarkdownFormatter(Backend[MarkdownOptions]):
    """Base class for Markdown formatters.

    The common options say which syntax extensions to recognize, so that e.g. tables are
    kept as tables. Render-only options (`heading_ids`, `hard_breaks`, `smart_punctuation`,
    `raw_html`) are ignored. A leading front matter block is kept verbatim.
    """

    options_class: ClassVar[type[MarkdownOptions]] = MarkdownOptions

    @classmethod
    def unsupported(cls, options: Options) -> set[str]:
        """Names of the options in `options` this formatter cannot honour."""
        return super().unsupported(options) - RENDER_ONLY_OPTIONS

    def convert(self, text: str) -> str:
        """Format Markdown `text`."""
        if self.options.front_matter:
            front_matter, body = split_front_matter(text)
            if front_matter is not None:
                head = text[: len(text) - len(body)].rstrip()
                return f"{head}\n\n{self._format(body)}" if body.strip() else f"{head}\n"
        return self._format(text)

    @abstractmethod
    def _format(self, text: str) -> str:
        """Format Markdown (without front matter) with the wrapped library."""


class ComrakFormatter(MarkdownFormatter):
    """comrak: renders the parsed document back to normalized CommonMark (Rust, fast).

    Normalizes list markers (`-`), emphasis (`*`, `**`), code fences and table pipes.
    Separates a list from a directly following block with `<!-- end list -->`.
    """

    name = "comrak"
    requires = ("comrak",)
    extra = "comrak"
    supported_options: ClassVar[frozenset[str]] = frozenset({
        "tables",
        "strikethrough",
        "autolinks",
        "task_lists",
        "footnotes",
        "alerts",
        "math",
        "definition_lists",
        "superscript",
        "subscript",
        "mark",
        "wikilinks",
        "front_matter",
    })

    def __init__(
        self,
        options: MarkdownOptions | None = None,
        *,
        on_unsupported: OnUnsupported = "warn",
        wrap: int | None = None,
        list_style: Literal["-", "*", "+"] = "-",
    ) -> None:
        """Create a comrak formatter.

        Args:
            options: Common options (which syntax extensions to recognize).
            on_unsupported: See `Backend`.
            wrap: Wrap paragraphs at this width; `None` keeps the line breaks.
            list_style: Bullet list marker: `"-"`, `"*"` or `"+"`.
        """
        super().__init__(options, on_unsupported=on_unsupported)
        import comrak

        o = self.options
        ext = comrak.ExtensionOptions()
        ext.table = o.tables
        ext.strikethrough = o.strikethrough
        ext.autolink = o.autolinks
        ext.tasklist = o.task_lists
        ext.footnotes = o.footnotes
        ext.alerts = o.alerts
        ext.math_dollars = o.math
        ext.description_lists = o.definition_lists
        ext.superscript = o.superscript
        ext.subscript = o.subscript
        ext.highlight = o.mark
        ext.wikilinks_title_after_pipe = o.wikilinks
        render = comrak.RenderOptions()
        render.unsafe_ = True
        render.width = wrap or 0
        styles = {
            "-": comrak.ListStyle.Dash,
            "*": comrak.ListStyle.Star,
            "+": comrak.ListStyle.Plus,
        }
        render.list_style = styles[list_style]
        self._kwargs: dict[str, Any] = {"extension_options": ext, "render_options": render}

    def _format(self, text: str) -> str:
        import comrak

        return comrak.render_commonmark(text, **self._kwargs)


class MdformatFormatter(MarkdownFormatter):
    """mdformat: opinionated, CommonMark compliant formatter on markdown-it-py (Python).

    Syntax extensions come from mdformat plugins (`mdformat-gfm`, `mdformat-footnote`,
    `mdformat-deflist`, `mdformat-gfm-alerts`). Not supported: `math`.
    """

    name = "mdformat"
    requires = (
        "mdformat",
        "mdformat_gfm",
        "mdformat_footnote",
        "mdformat_deflist",
        "mdformat_gfm_alerts",
    )
    extra = "mdformat"
    supported_options: ClassVar[frozenset[str]] = frozenset({
        "tables",
        "strikethrough",
        "autolinks",
        "task_lists",
        "footnotes",
        "alerts",
        "definition_lists",
        "front_matter",
    })

    def __init__(
        self,
        options: MarkdownOptions | None = None,
        *,
        on_unsupported: OnUnsupported = "warn",
        wrap: int | None = None,
        number: bool = False,
        end_of_line: Literal["lf", "crlf", "keep"] = "lf",
        extensions: tuple[str, ...] = (),
    ) -> None:
        """Create an mdformat formatter.

        Args:
            options: Common options (which syntax extensions to recognize).
            on_unsupported: See `Backend`.
            wrap: Wrap paragraphs at this width; `None` keeps the line breaks.
            number: Number ordered lists consecutively (`1.`, `2.`, ...) instead of `1.`
                for every item.
            end_of_line: `"lf"`, `"crlf"` or `"keep"`.
            extensions: Further mdformat parser extensions (plugin names).
        """
        super().__init__(options, on_unsupported=on_unsupported)
        o = self.options
        selected = {
            "gfm": o.tables or o.strikethrough or o.autolinks or o.task_lists,
            "footnote": o.footnotes,
            "deflist": o.definition_lists,
            "gfm_alerts": o.alerts,
        }
        self._extensions = {name for name, enabled in selected.items() if enabled}
        self._extensions.update(extensions)
        self._options: dict[str, Any] = {
            "wrap": wrap if wrap is not None else "keep",
            "number": number,
            "end_of_line": end_of_line,
        }

    def _format(self, text: str) -> str:
        import mdformat

        return mdformat.text(text, options=self._options, extensions=self._extensions)


registry: Registry[MarkdownFormatter] = Registry("Markdown formatter")
"""Formatters by name. Order is the preference when no formatter is named."""

registry.register(ComrakFormatter)
registry.register(MdformatFormatter)

__all__ = [
    "RENDER_ONLY_OPTIONS",
    "ComrakFormatter",
    "MarkdownFormatter",
    "MdformatFormatter",
    "registry",
]
