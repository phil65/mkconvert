"""Parser using [mordant](https://github.com/opticsWolf/mordant) (Rust, CommonMark + GFM)."""

from typing import TYPE_CHECKING, ClassVar, Literal

from mkconvert.parsers.base import MarkdownParser


if TYPE_CHECKING:
    from mkconvert._core import OnUnsupported
    from mkconvert.parsers.base import MarkdownOptions


class MordantParser(MarkdownParser):
    """Mordant: Rust CommonMark + GFM parser with KaTeX math and syntax highlighting.

    Not supported: `alerts`, `smart_punctuation`, `iter_events` (leaf text is not
    currently exposed on `mordant.Node` in 0.11). `raw_html=False` omits raw HTML
    instead of escaping it.
    """

    name = "mordant"
    requires = ("mordant",)
    extra = "mordant"
    releases_gil: ClassVar[bool] = True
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
        "heading_attributes",
        "front_matter",
    })

    def __init__(
        self,
        options: MarkdownOptions | None = None,
        *,
        on_unsupported: OnUnsupported = "warn",
        xhtml: bool = False,
        attributes: bool = False,
        escaped_space: bool = False,
        emoji: bool = False,
        diagram: bool = False,
        fenced_div: bool = False,
        link_attributes: bool = False,
        highlight: bool = False,
        highlighting_theme: str | None = None,
        highlighting_mode: Literal["Attribute", "Class"] | None = None,
    ) -> None:
        """Create a mordant parser.

        Args:
            options: Common options.
            on_unsupported: See `Backend`.
            xhtml: Emit XHTML-style self-closing tags (`<br />`).
            attributes: Parse Pandoc-style heading/block attributes (`{#id .class}`); the
                common `heading_attributes` option turns this on.
            escaped_space: Support escaped spaces.
            emoji: Enable `:shortcode:` emoji replacement.
            diagram: Enable Mermaid diagram rendering.
            fenced_div: Enable `::: div` fenced divs.
            link_attributes: Enable `{attr=val}` link attributes.
            highlight: Syntax-highlight fenced code blocks.
            highlighting_theme: Syntect theme name when `highlight=True`.
            highlighting_mode: `"Attribute"` (inline styles) or `"Class"`.
        """
        super().__init__(options, on_unsupported=on_unsupported)
        import mordant

        o = self.options
        gfm_feature = mordant.GfmFeature
        features = [
            feature
            for feature, enabled in (
                (gfm_feature.Table, o.tables),  # ty: ignore[missing-attribute]
                (gfm_feature.Strikethrough, o.strikethrough),  # ty: ignore[missing-attribute]
                (gfm_feature.Linkify, o.autolinks),  # ty: ignore[missing-attribute]
                (gfm_feature.TaskList, o.task_lists),  # ty: ignore[missing-attribute]
            )
            if enabled
        ]
        if features:
            self._gfm = mordant.GfmOptions(features=features)
        else:
            self._gfm = mordant.GfmOptions.none()  # ty: ignore[missing-attribute]
        self._engines = mordant.Engines(
            meta=False,
            emoji=emoji,
            footnotes=o.footnotes,
            linter=False,
            diagram=diagram,
            chunker=False,
            math=o.math,
            highlighter=highlight,
            definition_list=o.definition_lists,
            fenced_div=fenced_div,
            link_attributes=link_attributes,
        )
        self._parse_opts = mordant.ParseOptions(
            attributes=o.heading_attributes or attributes,
            auto_heading_ids=o.heading_ids,
            escaped_space=escaped_space,
            engines=self._engines,
        )
        self._render_opts = mordant.RenderOptions(
            hard_wraps=o.hard_breaks,
            xhtml=xhtml,
            allows_unsafe=o.raw_html,
            escaped_space=escaped_space,
            engines=self._engines,
        )
        self._highlighting_theme = highlighting_theme
        self._highlighting_mode = highlighting_mode
        self._markdown_to_html = mordant.markdown_to_html

    def _render(self, text: str) -> str:
        return self._markdown_to_html(
            text,
            gfm_opts=self._gfm,
            parse_opts=self._parse_opts,
            render_opts=self._render_opts,
            highlighting_theme=self._highlighting_theme,
            highlighting_mode=self._highlighting_mode,
            engines=self._engines,
        )
