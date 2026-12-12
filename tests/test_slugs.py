"""Common heading id slugs (`MarkdownOptions.slugify`)."""

import re
from typing import TYPE_CHECKING
import warnings

import pytest

from mkconvert import MarkdownOptions, events as ev, github_slug
from mkconvert.slugs import assign_heading_ids, heading_text


if TYPE_CHECKING:
    from mkconvert import MarkdownParser


SOURCE = (
    "# Hello World!\n\n"
    "## Ünïcode Straße\n\n"
    "## Hello World!\n\n"
    "### a_b-c  d `code` [link](https://x.org)\n\n"
    "# 1. Intro\n\n"
    "# C++ & C#\n\n"
    "Setext *em*\n"
    "===========\n"
)
EXPECTED = [
    "hello-world",
    "ünïcode-straße",
    "hello-world-1",
    "a_b-c-d-code-link",
    "1-intro",
    "c--c",
    "setext-em",
]


@pytest.mark.parametrize(
    ("text", "slug"),
    [
        ("Hello World!", "hello-world"),
        ("Ünïcode Straße", "ünïcode-straße"),
        ("C++ & C#", "c--c"),
        ("a_b-c", "a_b-c"),
        ("  padded  ", "padded"),
        ("1. Intro", "1-intro"),
    ],
)
def test_github_slug(text: str, slug: str) -> None:
    assert github_slug(text) == slug


def _html_ids(html: str) -> list[str]:
    return re.findall(r'<h[1-6][^>]*\sid="([^"]*)"', html)


def test_same_ids_for_every_parser(parser_cls: type[MarkdownParser]) -> None:
    options = MarkdownOptions(heading_ids=True, slugify=github_slug)
    with warnings.catch_warnings():
        warnings.simplefilter("error")  # also parsers without native heading ids
        md = parser_cls(options, on_unsupported="raise")
    assert _html_ids(md.convert(SOURCE)) == EXPECTED


def test_event_ids_match_html(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter:
        pytest.skip()
    md = parser_cls(MarkdownOptions(heading_ids=True, slugify=github_slug))
    ids = [
        e.tag.id
        for e in md.iter_events(SOURCE)
        if isinstance(e, ev.Start) and isinstance(e.tag, ev.Heading)
    ]
    assert ids == EXPECTED


def test_span_event_ids(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_spans:
        pytest.skip()
    md = parser_cls(MarkdownOptions(heading_ids=True, slugify=github_slug))
    pairs = list(md.iter_events_with_spans(SOURCE))
    ids = [e.tag.id for e, _ in pairs if isinstance(e, ev.End) and isinstance(e.tag, ev.Heading)]
    assert ids == EXPECTED
    heading_spans = [
        span for e, span in pairs if isinstance(e, ev.Start) and isinstance(e.tag, ev.Heading)
    ]
    assert all(heading_spans)


def test_slugify_without_heading_ids_does_nothing(parser_cls: type[MarkdownParser]) -> None:
    html = parser_cls(MarkdownOptions(slugify=github_slug)).convert("# Hi\n")
    assert _html_ids(html) == [] or "heading_ids" in parser_cls.supported_options


def test_custom_slugify_and_footnotes(parser_cls: type[MarkdownParser]) -> None:
    footnotes = "footnotes" in parser_cls.supported_options
    options = MarkdownOptions(
        heading_ids=True, footnotes=footnotes, slugify=lambda t: "x-" + t.upper()
    )
    html = parser_cls(options).convert("# Note[^1]\n\n# Note\n\n[^1]: n\n")
    expected = ["x-NOTE", "x-NOTE-1"] if footnotes else ["x-NOTE[^1]", "x-NOTE"]
    assert _html_ids(html) == expected


def test_assign_heading_ids_rewrites_permalinks() -> None:
    html = '<h2 class="t" id="old">A <a href="#old" class="anchor"></a></h2><h3>B &amp; C</h3>'
    assert assign_heading_ids(html, github_slug) == (
        '<h2 class="t" id="a">A <a href="#a" class="anchor"></a></h2><h3 id="b--c">B &amp; C</h3>'
    )


def test_heading_text() -> None:
    inner = 'Hi <em>there</em><sup class="footnote-ref"><a href="#fn:1">[1]</a></sup> &amp; co'
    assert heading_text(inner) == "Hi there & co"
