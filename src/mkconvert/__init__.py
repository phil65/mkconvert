"""mkconvert: one API over many Markdown parsers, plus HTML -> Markdown conversion."""

from importlib.metadata import version

__version__ = version("mkconvert")
__title__ = "mkconvert"

__author__ = "Philipp Temminghoff"
__author_email__ = "philipptemminghoff@googlemail.com"
__copyright__ = "Copyright (c) 2024 Philipp Temminghoff"
__license__ = "MIT"
__url__ = "https://github.com/phil65/mkconvert"

from mkconvert._core import (
    MissingDependencyError,
    OnUnsupported,
    UnsupportedOptionError,
    UnsupportedOptionWarning,
)
from mkconvert.parsers import (
    CmarkgfmParser,
    ComrakParser,
    Markdown2Parser,
    MarkdownItPyParser,
    MarkdownItPyrsParser,
    MarkdownOptions,
    MarkdownParser,
    MarkoParser,
    MistuneParser,
    MordantParser,
    PyromarkParser,
    PythonMarkdownParser,
)
from mkconvert.converters import (
    HtmdConverter,
    HtmlToMarkdownConverter,
    HtmlToMarkdownOptions,
    HtmlToMarkdownRsConverter,
    MarkdownifyConverter,
)
from mkconvert import events
from mkconvert.api import (
    get_converter,
    get_converter_class,
    get_parser,
    get_parser_class,
    iter_events,
    iter_events_with_spans,
    list_converters,
    list_parsers,
    register_converter,
    register_parser,
    to_html,
    to_markdown,
)
from mkconvert.events import Event, Tag
from mkconvert.utils import extract_title, sanitize, split_front_matter

__all__ = [
    "CmarkgfmParser",
    "ComrakParser",
    "Event",
    "HtmdConverter",
    "HtmlToMarkdownConverter",
    "HtmlToMarkdownOptions",
    "HtmlToMarkdownRsConverter",
    "Markdown2Parser",
    "MarkdownItPyParser",
    "MarkdownItPyrsParser",
    "MarkdownOptions",
    "MarkdownParser",
    "MarkdownifyConverter",
    "MarkoParser",
    "MissingDependencyError",
    "MistuneParser",
    "MordantParser",
    "OnUnsupported",
    "PyromarkParser",
    "PythonMarkdownParser",
    "Tag",
    "UnsupportedOptionError",
    "UnsupportedOptionWarning",
    "__version__",
    "events",
    "extract_title",
    "get_converter",
    "get_converter_class",
    "get_parser",
    "get_parser_class",
    "iter_events",
    "iter_events_with_spans",
    "list_converters",
    "list_parsers",
    "register_converter",
    "register_parser",
    "sanitize",
    "split_front_matter",
    "to_html",
    "to_markdown",
]
