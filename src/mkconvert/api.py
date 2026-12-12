"""Top-level functions: convert, look up and register backends by name."""

from typing import TYPE_CHECKING, Any

from mkconvert import converters, formatters, parsers
from mkconvert._core import MissingDependencyError


if TYPE_CHECKING:
    from collections.abc import Iterator

    from mkconvert._core import OnUnsupported
    from mkconvert.converters import HtmlToMarkdownConverter, HtmlToMarkdownOptions
    from mkconvert.document import Document
    from mkconvert.events import Event, Span
    from mkconvert.formatters import MarkdownFormatter
    from mkconvert.parsers import MarkdownOptions, MarkdownParser


def to_html(
    text: str,
    *,
    parser: str | None = None,
    options: MarkdownOptions | None = None,
    on_unsupported: OnUnsupported = "warn",
    **parser_options: Any,
) -> str:
    """Convert Markdown to HTML.

    For many conversions with the same settings, create the parser once with
    `get_parser` and call its `convert` method.

    Args:
        text: Markdown source.
        parser: Parser name (see `list_parsers`); `None` uses the first installed one.
        options: Common options; `None` for plain CommonMark.
        on_unsupported: What to do with options the parser cannot honour:
            `"warn"`, `"raise"` or `"ignore"`.
        parser_options: Parser-specific options, see the parser class.
    """
    md = get_parser(parser, options, on_unsupported=on_unsupported, **parser_options)
    return md.convert(text)


def render(
    text: str,
    *,
    parser: str | None = None,
    options: MarkdownOptions | None = None,
    on_unsupported: OnUnsupported = "warn",
    **parser_options: Any,
) -> Document:
    """Convert Markdown to a `Document`: the HTML with front matter, title and headings.

    Args:
        text: Markdown source.
        parser: Parser name (see `list_parsers`); `None` uses the first installed one.
        options: Common options; `None` for plain CommonMark.
        on_unsupported: What to do with options the parser cannot honour:
            `"warn"`, `"raise"` or `"ignore"`.
        parser_options: Parser-specific options, see the parser class.
    """
    md = get_parser(parser, options, on_unsupported=on_unsupported, **parser_options)
    return md.render(text)


def iter_events(
    text: str,
    *,
    parser: str | None = None,
    options: MarkdownOptions | None = None,
    on_unsupported: OnUnsupported = "warn",
    **parser_options: Any,
) -> Iterator[Event]:
    """Iterate over parsed Markdown events.

    When `parser` is `None`, picks the first installed parser with
    `supports_iter = True`.

    Args:
        text: Markdown source.
        parser: Parser name (see `list_parsers(supports_iter=True)`).
        options: Common options; `None` for plain CommonMark.
        on_unsupported: What to do with options the parser cannot honour:
            `"warn"`, `"raise"` or `"ignore"`.
        parser_options: Parser-specific options, see the parser class.

    Raises:
        ValueError: Unknown parser name.
        MissingDependencyError: No suitable parser is installed.
        NotImplementedError: The named parser does not support `iter_events`.
    """
    if parser is None:
        cls = next(
            (c for c in parsers.registry if c.supports_iter and c.is_available()),
            None,
        )
        if cls is None:
            extras = ", ".join(sorted({c.extra for c in parsers.registry if c.supports_iter}))
            msg = (
                "No Markdown parser with iter_events support is installed. "
                f"Install one of the extras: {extras}"
            )
            raise MissingDependencyError(msg)
        md = cls(options, on_unsupported=on_unsupported, **parser_options)
    else:
        md = get_parser(parser, options, on_unsupported=on_unsupported, **parser_options)
    return md.iter_events(text)


def iter_events_with_spans(
    text: str,
    *,
    parser: str | None = None,
    options: MarkdownOptions | None = None,
    on_unsupported: OnUnsupported = "warn",
    **parser_options: Any,
) -> Iterator[tuple[Event, Span | None]]:
    """Iterate over parsed Markdown events, each with its position in `text`.

    When `parser` is `None`, picks the first installed parser with
    `supports_spans = True`. See `MarkdownParser.iter_events_with_spans`.

    Args:
        text: Markdown source.
        parser: Parser name (see `list_parsers(supports_spans=True)`).
        options: Common options; `None` for plain CommonMark.
        on_unsupported: What to do with options the parser cannot honour:
            `"warn"`, `"raise"` or `"ignore"`.
        parser_options: Parser-specific options, see the parser class.

    Raises:
        ValueError: Unknown parser name.
        MissingDependencyError: No suitable parser is installed.
        NotImplementedError: The named parser does not report source positions.
    """
    if parser is None:
        cls = next(
            (c for c in parsers.registry if c.supports_spans and c.is_available()),
            None,
        )
        if cls is None:
            extras = ", ".join(sorted({c.extra for c in parsers.registry if c.supports_spans}))
            msg = (
                "No Markdown parser with source positions is installed. "
                f"Install one of the extras: {extras}"
            )
            raise MissingDependencyError(msg)
        md = cls(options, on_unsupported=on_unsupported, **parser_options)
    else:
        md = get_parser(parser, options, on_unsupported=on_unsupported, **parser_options)
    return md.iter_events_with_spans(text)


def to_markdown(
    html: str,
    *,
    converter: str | None = None,
    options: HtmlToMarkdownOptions | None = None,
    on_unsupported: OnUnsupported = "warn",
    **converter_options: Any,
) -> str:
    """Convert HTML to Markdown.

    Args:
        html: HTML source.
        converter: Converter name (see `list_converters`); `None` uses the first
            installed one.
        options: Common options; `None` for the defaults.
        on_unsupported: What to do with options the converter cannot honour:
            `"warn"`, `"raise"` or `"ignore"`.
        converter_options: Converter-specific options, see the converter class.
    """
    conv = get_converter(converter, options, on_unsupported=on_unsupported, **converter_options)
    return conv.convert(html)


def format_markdown(
    text: str,
    *,
    formatter: str | None = None,
    options: MarkdownOptions | None = None,
    on_unsupported: OnUnsupported = "warn",
    **formatter_options: Any,
) -> str:
    """Normalize Markdown source (list markers, emphasis, fences, tables, ...).

    Args:
        text: Markdown source.
        formatter: Formatter name (see `list_formatters`); `None` uses the first
            installed one.
        options: Which syntax extensions to recognize, e.g. `MarkdownOptions.gfm()`
            to keep tables; `None` for plain CommonMark. Render-only options are ignored.
        on_unsupported: What to do with options the formatter cannot honour:
            `"warn"`, `"raise"` or `"ignore"`.
        formatter_options: Formatter-specific options, e.g. `wrap=80`.
    """
    fmt = get_formatter(formatter, options, on_unsupported=on_unsupported, **formatter_options)
    return fmt.convert(text)


def get_parser(
    name: str | None = None,
    options: MarkdownOptions | None = None,
    *,
    on_unsupported: OnUnsupported = "warn",
    **parser_options: Any,
) -> MarkdownParser:
    """Create the parser registered as `name` (`None`: the first installed one).

    Raises:
        ValueError: Unknown parser name.
        MissingDependencyError: The parser's package is not installed.
        UnsupportedOptionError: See `on_unsupported`.
    """
    cls = parsers.registry.get(name)
    return cls(options, on_unsupported=on_unsupported, **parser_options)


def get_converter(
    name: str | None = None,
    options: HtmlToMarkdownOptions | None = None,
    *,
    on_unsupported: OnUnsupported = "warn",
    **converter_options: Any,
) -> HtmlToMarkdownConverter:
    """Create the converter registered as `name` (`None`: the first installed one).

    Raises:
        ValueError: Unknown converter name.
        MissingDependencyError: The converter's package is not installed.
        UnsupportedOptionError: See `on_unsupported`.
    """
    cls = converters.registry.get(name)
    return cls(options, on_unsupported=on_unsupported, **converter_options)


def get_formatter(
    name: str | None = None,
    options: MarkdownOptions | None = None,
    *,
    on_unsupported: OnUnsupported = "warn",
    **formatter_options: Any,
) -> MarkdownFormatter:
    """Create the formatter registered as `name` (`None`: the first installed one).

    Raises:
        ValueError: Unknown formatter name.
        MissingDependencyError: The formatter's package is not installed.
        UnsupportedOptionError: See `on_unsupported`.
    """
    cls = formatters.registry.get(name)
    return cls(options, on_unsupported=on_unsupported, **formatter_options)


def get_parser_class(name: str) -> type[MarkdownParser]:
    """Return the parser class registered as `name`, e.g. to check `supported_options`."""
    return parsers.registry.get(name)


def get_converter_class(name: str) -> type[HtmlToMarkdownConverter]:
    """Return the converter class registered as `name`."""
    return converters.registry.get(name)


def list_parsers(
    *, available_only: bool = False, supports_iter: bool = False, supports_spans: bool = False
) -> list[str]:
    """Names of the registered parsers, in order of preference.

    Args:
        available_only: Only parsers whose package is installed.
        supports_iter: Only parsers that implement `iter_events`.
        supports_spans: Only parsers that implement `iter_events_with_spans`.
    """
    return [
        c.name
        for c in parsers.registry
        if (not available_only or c.is_available())
        and (not supports_iter or c.supports_iter)
        and (not supports_spans or c.supports_spans)
    ]


def list_converters(*, available_only: bool = False) -> list[str]:
    """Names of the registered HTML -> Markdown converters, in order of preference.

    Args:
        available_only: Only converters whose package is installed.
    """
    return converters.registry.names(available_only=available_only)


def list_formatters(*, available_only: bool = False) -> list[str]:
    """Names of the registered Markdown formatters, in order of preference.

    Args:
        available_only: Only formatters whose package is installed.
    """
    return formatters.registry.names(available_only=available_only)


def register_formatter[T: type[MarkdownFormatter]](cls: T) -> T:
    """Register a `MarkdownFormatter` subclass under its `name` (usable as decorator)."""
    formatters.registry.register(cls)
    return cls


def register_parser[T: type[MarkdownParser]](cls: T) -> T:
    """Register a `MarkdownParser` subclass under its `name` (usable as decorator)."""
    parsers.registry.register(cls)
    return cls


def register_converter[T: type[HtmlToMarkdownConverter]](cls: T) -> T:
    """Register an `HtmlToMarkdownConverter` subclass under its `name`."""
    converters.registry.register(cls)
    return cls
