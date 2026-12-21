"""The parse events. What they contain is tested in Rust; here it's the Python objects."""

import dataclasses

import mkconvert
import pytest
from mkconvert import MarkdownOptions, Span
from mkconvert import events as ev

PARSERS = ["comrak", "pulldown-cmark"]


@pytest.mark.parametrize("parser", PARSERS)
def test_every_event(parser):
    source = (
        '# T {#i}\n\n*a* **b** ~~c~~ ^d^ `e` [f](u "t") ![g](v)\nh  \ni <b>\n\n> q\n\n'
        "> [!TIP]\n> x\n\n3. n\n\n- [x] t\n\n---\n\n```py x\nk\n```\n\n<div>\n\n| a |\n|:-:|\n| 1 |\n\n"
        "$m$ $$n$$ z[^1]\n\nTerm\n: Def\n\n[^1]: F\n"
    )
    options = MarkdownOptions.gfm(
        footnotes=True,
        heading_ids=True,
        heading_attributes=True,
        alerts=True,
        math=True,
        definition_lists=True,
        superscript=True,
        autolinks=False,
    )
    stream = list(mkconvert.iter_events(source, options=options, parser=parser))
    tags = [e.tag for e in stream if isinstance(e, ev.Start)]
    for tag in [
        ev.Paragraph(),
        ev.Heading(1, "i"),
        ev.BlockQuote(),
        ev.Alert("tip"),
        ev.List(ordered=True, start=3),
        ev.List(ordered=False, start=1),
        ev.ListItem(),
        ev.Emphasis(),
        ev.Strong(),
        ev.Strikethrough(),
        ev.Superscript(),
        ev.Link("u", "t"),
        ev.Image("v"),
        ev.Table(("center",)),
        ev.TableHead(),
        ev.TableBody(),
        ev.TableRow(),
        ev.TableCell(header=True, align="center"),
        ev.TableCell(header=False, align="center"),
        ev.FootnoteDefinition("1"),
        ev.DefinitionList(),
        ev.DefinitionTerm(),
        ev.DefinitionDescription(),
    ]:
        assert tag in tags, tag
        assert ev.End(tag) in stream
    for event in [
        ev.Text("T"),
        ev.Code("e"),
        ev.CodeBlock("k\n", "py x"),
        ev.SoftBreak(),
        ev.HardBreak(),
        ev.ThematicBreak(),
        ev.Html("<b>", block=False),
        ev.Html("<div>\n", block=True),
        ev.TaskListMarker(checked=True),
        ev.Math("m", display=False),
        ev.Math("n", display=True),
        ev.FootnoteReference("1"),
    ]:
        assert event in stream, event


def test_subscript_and_mark():
    options = MarkdownOptions(subscript=True, mark=True)
    stream = list(mkconvert.iter_events("~a~ ==b==\n", options=options))
    assert ev.Start(ev.Subscript()) in stream
    assert ev.Start(ev.Mark()) in stream


@pytest.mark.parametrize("parser", PARSERS)
def test_spans_count_characters(parser):
    text = "---\nt: x\n---\né **b** `c`\n"
    pairs = list(mkconvert.iter_events_with_spans(text, parser=parser))
    assert [e for e, _ in pairs] == list(mkconvert.iter_events(text, parser=parser))
    spans = {e: span for e, span in pairs if isinstance(e, ev.Text | ev.Code)}
    assert text[slice(*dataclasses.astuple(spans[ev.Text("b")]))] == "b"
    assert text[slice(*dataclasses.astuple(spans[ev.Code("c")]))] == "`c`"
    assert spans[ev.Code("c")].lines(text) == (4, 4)


def test_span_lines():
    text = "a\nbc\nd"
    assert Span(0, 1).lines(text) == (1, 1)
    assert Span(2, 5).lines(text) == (2, 2)  # "bc\n": a trailing newline stays on line 2
    assert Span(2, 6).lines(text) == (2, 3)
