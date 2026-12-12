"""`render` and `Document`."""

from typing import TYPE_CHECKING

import pytest

from mkconvert import (
    Document,
    MarkdownOptions,
    MissingDependencyError,
    TocEntry,
    extract_headings,
    github_slug,
    render,
)


if TYPE_CHECKING:
    from mkconvert import MarkdownParser


SOURCE = """\
---
title: From front matter
tags: [a, b]
---
# Main *Title*

## Install

### From PyPI

## Usage &amp; more

# Appendix
"""


def test_render(parser_cls: type[MarkdownParser]) -> None:
    options = MarkdownOptions(heading_ids=True, slugify=github_slug)
    doc = parser_cls(options).render(SOURCE)
    assert isinstance(doc, Document)
    assert doc.html == parser_cls(options).convert(SOURCE)
    assert str(doc) == doc.html
    assert doc.front_matter == "title: From front matter\ntags: [a, b]\n"
    assert doc.title == "Main Title"
    assert [(h.level, h.text, h.id) for h in doc.headings] == [
        (1, "Main Title", "main-title"),
        (2, "Install", "install"),
        (3, "From PyPI", "from-pypi"),
        (2, "Usage & more", "usage--more"),
        (1, "Appendix", "appendix"),
    ]


def test_toc_tree() -> None:
    doc = Document("<h2>A</h2><h1>B</h1><h3>C</h3><h2>D</h2><h3>E</h3><h1>F</h1>")
    assert doc.toc == (
        TocEntry(2, "A"),
        TocEntry(
            1,
            "B",
            children=(
                TocEntry(3, "C"),
                TocEntry(2, "D", children=(TocEntry(3, "E"),)),
            ),
        ),
        TocEntry(1, "F"),
    )


def test_metadata() -> None:
    pytest.importorskip("yaml")
    doc = render(SOURCE)
    assert doc.metadata == {"title": "From front matter", "tags": ["a", "b"]}
    assert render("# No front matter\n").metadata == {}
    assert Document("", front_matter="- a list\n").metadata == {}


def test_metadata_needs_yaml(monkeypatch: pytest.MonkeyPatch) -> None:
    import sys

    monkeypatch.setitem(sys.modules, "yaml", None)
    with pytest.raises(MissingDependencyError, match="mkconvert\\[yaml\\]"):
        _ = Document("", front_matter="a: 1\n").metadata
    assert Document("").metadata == {}


def test_front_matter_rendered() -> None:
    doc = render(SOURCE, options=MarkdownOptions(front_matter=False))
    assert doc.front_matter is None
    assert "From front matter" in doc.html


def test_no_title() -> None:
    assert render("## Only h2\n").title is None


def test_extract_headings() -> None:
    html = "<h1 class='x' id='a&amp;b'>T <sup id='fnref:1'><a href='#fn:1'>1</a></sup></h1>"
    assert extract_headings(html) == [TocEntry(1, "T", "a&b")]
