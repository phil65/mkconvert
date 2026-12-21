"""Markdown to HTML and back, with fast Rust engines behind common options."""

from mkconvert import events
from mkconvert._api import (
    OnUnsupported,
    UnsupportedOptionError,
    UnsupportedOptionWarning,
    extract_headings,
    extract_title,
    format_markdown,
    github_slug,
    iter_events,
    iter_events_with_spans,
    render,
    render_many,
    sanitize,
    split_front_matter,
    to_html,
    to_markdown,
    to_markdown_many,
)
from mkconvert._document import Document, TocEntry
from mkconvert._mkconvert import __version__
from mkconvert._options import (
    ComrakOptions,
    HtmdOptions,
    HtmlEngine,
    HtmlToMarkdownOptions,
    ListMarker,
    MarkdownEngine,
    MarkdownOptions,
)
from mkconvert.events import Event, Span, Tag

__all__ = [
    "ComrakOptions",
    "Document",
    "Event",
    "HtmdOptions",
    "HtmlEngine",
    "HtmlToMarkdownOptions",
    "ListMarker",
    "MarkdownEngine",
    "MarkdownOptions",
    "OnUnsupported",
    "Span",
    "Tag",
    "TocEntry",
    "UnsupportedOptionError",
    "UnsupportedOptionWarning",
    "__version__",
    "events",
    "extract_headings",
    "extract_title",
    "format_markdown",
    "github_slug",
    "iter_events",
    "iter_events_with_spans",
    "render",
    "render_many",
    "sanitize",
    "split_front_matter",
    "to_html",
    "to_markdown",
    "to_markdown_many",
]
