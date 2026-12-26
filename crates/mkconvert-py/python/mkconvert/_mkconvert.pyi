# The Rust half; use the functions of `mkconvert` instead.

from typing import Literal, overload

from mkconvert._options import (
    HtmlEngine,
    HtmlToMarkdownOptions,
    ListMarker,
    MarkdownEngine,
    MarkdownOptions,
)
from mkconvert.events import Event, Span

type _Heading = tuple[int, str, str | None]
type _Document = tuple[str, str | None, list[_Heading]]

__version__: str

def choose_parser(
    options: MarkdownOptions, parser: MarkdownEngine | None
) -> tuple[MarkdownEngine, list[str]]: ...
def choose_converter(
    options: HtmlToMarkdownOptions, converter: HtmlEngine | None
) -> tuple[HtmlEngine, list[str]]: ...
def to_html(text: str, parser: MarkdownEngine, options: MarkdownOptions) -> str: ...
def render(text: str, parser: MarkdownEngine, options: MarkdownOptions) -> _Document: ...
def render_many(
    texts: list[str], parser: MarkdownEngine, options: MarkdownOptions
) -> list[_Document]: ...
@overload
def parse_events(
    text: str, parser: MarkdownEngine, options: MarkdownOptions, spans: Literal[False]
) -> list[Event]: ...
@overload
def parse_events(
    text: str, parser: MarkdownEngine, options: MarkdownOptions, spans: Literal[True]
) -> list[tuple[Event, Span]]: ...
def to_markdown(html: str, converter: HtmlEngine, options: HtmlToMarkdownOptions) -> str: ...
def to_markdown_many(
    htmls: list[str], converter: HtmlEngine, options: HtmlToMarkdownOptions
) -> list[str]: ...
def format_markdown(
    text: str, options: MarkdownOptions, wrap: int | None, list_marker: ListMarker
) -> str: ...
def sanitize(
    html: str,
    preset: Literal["default", "markdown"],
    extra_tags: list[str],
    extra_attributes: dict[str, list[str]],
    id_prefix: str,
) -> str: ...
def extract_headings(html: str) -> list[_Heading]: ...
def extract_title(html: str) -> str | None: ...
def split_front_matter(text: str) -> tuple[str | None, str]: ...
def github_slug(text: str) -> str: ...
def cli_main(argv: list[str]) -> int: ...
