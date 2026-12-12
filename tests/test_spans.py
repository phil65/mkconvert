"""Tests for source positions (`iter_events_with_spans`)."""

from typing import TYPE_CHECKING

import pytest

from mkconvert import MarkdownOptions, events as ev, iter_events_with_spans, list_parsers
from mkconvert.events import Span


if TYPE_CHECKING:
    from mkconvert.parsers import MarkdownParser


SOURCE = (
    "---\ntitle: x\n---\n"
    "# Tité *em*\n\n"
    "Para with `code`.\n\n"
    "| a |\n|---|\n| 1 |\n\n"
    "```py\nx = 1\n```\n\n"
    "- [x] done\n"
)


def _spanned(parser_cls: type[MarkdownParser]) -> list[tuple[ev.Event, Span | None]]:
    if not parser_cls.supports_spans:
        pytest.skip(f"{parser_cls.name} does not support spans")
    options = MarkdownOptions(tables=True, task_lists=True)
    return list(parser_cls(options).iter_events_with_spans(SOURCE))


def test_list_parsers_supports_spans() -> None:
    assert list_parsers(supports_spans=True) == ["pyromark", "markdown-it-py"]


def test_events_match_iter_events(parser_cls: type[MarkdownParser]) -> None:
    pairs = _spanned(parser_cls)
    options = MarkdownOptions(tables=True, task_lists=True)
    assert [event for event, _ in pairs] == list(parser_cls(options).iter_events(SOURCE))


def test_block_spans_point_into_source(parser_cls: type[MarkdownParser]) -> None:
    pairs = _spanned(parser_cls)
    spans = {
        type(event.tag).__name__: span
        for event, span in pairs
        if isinstance(event, ev.Start) and span is not None
    }
    heading = spans["Heading"]
    # Offsets count the stripped front matter and characters (not UTF-8 bytes).
    assert SOURCE[heading.start : heading.end].rstrip() == "# Tité *em*"
    assert heading.lines(SOURCE) == (4, 4)
    table = spans["Table"]
    assert SOURCE[table.start : table.end].rstrip() == "| a |\n|---|\n| 1 |"
    (code_span,) = [span for event, span in pairs if isinstance(event, ev.CodeBlock)]
    assert code_span is not None
    assert SOURCE[code_span.start : code_span.end].rstrip() == "```py\nx = 1\n```"
    assert code_span.lines(SOURCE) == (12, 14)


def test_start_and_end_share_span(parser_cls: type[MarkdownParser]) -> None:
    stack: list[tuple[ev.Tag, Span | None]] = []
    for event, span in _spanned(parser_cls):
        if isinstance(event, ev.Start):
            stack.append((event.tag, span))
        elif isinstance(event, ev.End):
            assert stack.pop() == (event.tag, span)


def test_unsupported_parser_raises(parser_cls: type[MarkdownParser]) -> None:
    if parser_cls.supports_spans:
        return
    with pytest.raises(NotImplementedError, match="iter_events_with_spans"):
        parser_cls().iter_events_with_spans("# Hi\n")


def test_pyromark_inline_spans() -> None:
    pytest.importorskip("pyromark")
    pairs = list(iter_events_with_spans("é **b** `c`\n", parser="pyromark"))
    texts = {repr(event): span for event, span in pairs if isinstance(event, ev.Text | ev.Code)}
    assert texts["Text(text='b')"] == Span(4, 5)
    assert texts["Code(text='c')"] == Span(8, 11)


def test_top_level_auto_selects_parser() -> None:
    if not list_parsers(available_only=True, supports_spans=True):
        pytest.skip("no parser with spans installed")
    pairs = list(iter_events_with_spans("# Hi\n"))
    assert pairs[0][1] == Span(0, 5)


def test_span_lines() -> None:
    text = "a\nbc\nd"
    assert Span(0, 1).lines(text) == (1, 1)
    assert Span(2, 5).lines(text) == (2, 2)  # "bc\n": a trailing newline stays on line 2
    assert Span(2, 6).lines(text) == (2, 3)
    assert Span(2, 2).lines(text) == (2, 2)
