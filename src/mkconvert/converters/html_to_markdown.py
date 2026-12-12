"""Converter using [html-to-markdown](https://github.com/kreuzberg-dev/html-to-markdown) (Rust)."""

from typing import TYPE_CHECKING, ClassVar, Literal

from mkconvert.converters.base import HtmlToMarkdownConverter


if TYPE_CHECKING:
    from collections.abc import Sequence

    from mkconvert._core import OnUnsupported
    from mkconvert.converters.base import HtmlToMarkdownOptions


class HtmlToMarkdownRsConverter(HtmlToMarkdownConverter):
    """html-to-markdown: fast Rust converter (html5ever), supports every common option.

    Also renders Djot or plain text (`output_format`) and drops elements by CSS selector
    (`exclude_selectors`).
    """

    name = "html-to-markdown"
    requires = ("html_to_markdown",)
    extra = "html-to-markdown"
    releases_gil: ClassVar[bool] = True
    supported_options: ClassVar[frozenset[str]] = frozenset({
        "heading_style",
        "bullet_marker",
        "emphasis_marker",
        "code_block_style",
        "code_fence",
        "line_break",
        "link_style",
        "skip_tags",
    })

    def __init__(
        self,
        options: HtmlToMarkdownOptions | None = None,
        *,
        on_unsupported: OnUnsupported = "warn",
        bullets: str | None = None,
        autolinks: bool = True,
        code_language: str = "",
        escape_asterisks: bool = True,
        escape_underscores: bool = True,
        escape_misc: bool = False,
        sub_symbol: str = "",
        sup_symbol: str = "",
        highlight_style: Literal["double_equal", "html", "bold", "none"] = "double_equal",
        wrap: bool = False,
        wrap_width: int = 80,
        list_indent_width: int = 2,
        compact_tables: bool = False,
        br_in_tables: bool = False,
        keep_inline_images_in: Sequence[str] = (),
        strip_tags: Sequence[str] = (),
        preserve_tags: Sequence[str] = (),
        exclude_selectors: Sequence[str] = (),
        base_url: str | None = None,
        hidden_content: Literal["drop", "reachable", "all"] = "drop",
        output_format: Literal["markdown", "djot", "plain"] = "markdown",
    ) -> None:
        """Create an html-to-markdown converter.

        Args:
            options: Common options.
            on_unsupported: See `Backend`.
            bullets: Bullet markers per nesting level, e.g. `"-*+"`; overrides
                `bullet_marker`.
            autolinks: `<https://...>` for links whose text is their URL.
            code_language: Language for fenced code blocks without a language class.
            escape_asterisks: Escape `*` in text.
            escape_underscores: Escape `_` in text.
            escape_misc: Escape other Markdown characters in text.
            sub_symbol: Wrap `<sub>` text in this symbol.
            sup_symbol: Wrap `<sup>` text in this symbol.
            highlight_style: `<mark>` as `==text==`, raw HTML, bold or plain text.
            wrap: Wrap paragraphs at `wrap_width`.
            wrap_width: Line width for `wrap`.
            list_indent_width: Spaces per nesting level of lists.
            compact_tables: Tables without column padding.
            br_in_tables: Keep `<br>` in table cells as line breaks.
            keep_inline_images_in: Parent tags (e.g. `["td"]`) in which images stay
                Markdown images.
            strip_tags: Tags to drop while keeping their text.
            preserve_tags: Tags to keep as raw HTML.
            exclude_selectors: CSS selectors of elements to drop with their content.
            base_url: Resolve relative link and image URLs against this URL.
            hidden_content: Text hidden in the browser to keep: none, the reachable
                (e.g. inactive tabs) or also `<template>` / `<noscript>` content.
            output_format: Markdown, [Djot](https://djot.net) or plain text.
        """
        super().__init__(options, on_unsupported=on_unsupported)
        from html_to_markdown import ConversionOptions

        o = self.options
        if o.code_block_style == "indented":
            code_block_style = "indented"
        else:
            code_block_style = "tildes" if o.code_fence == "~~~" else "backticks"
        self._opts = ConversionOptions(
            heading_style="underlined" if o.heading_style == "setext" else "atx",
            bullets=bullets or o.bullet_marker,
            strong_em_symbol=o.emphasis_marker,
            code_block_style=code_block_style,
            newline_style=o.line_break,
            link_style=o.link_style,
            exclude_selectors=[tag.lower() for tag in o.skip_tags] + list(exclude_selectors),
            autolinks=autolinks,
            code_language=code_language,
            escape_asterisks=escape_asterisks,
            escape_underscores=escape_underscores,
            escape_misc=escape_misc,
            sub_symbol=sub_symbol,
            sup_symbol=sup_symbol,
            highlight_style=highlight_style,
            wrap=wrap,
            wrap_width=wrap_width,
            list_indent_width=list_indent_width,
            compact_tables=compact_tables,
            br_in_tables=br_in_tables,
            keep_inline_images_in=list(keep_inline_images_in),
            strip_tags=list(strip_tags),
            preserve_tags=list(preserve_tags),
            base_url=base_url,
            hidden_content=hidden_content,
            output_format=output_format,
            extract_metadata=False,
        )

    def convert(self, text: str) -> str:
        """Convert HTML `text` to Markdown."""
        from html_to_markdown import convert

        return convert(text, self._opts).content or ""
