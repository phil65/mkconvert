"""Markdown -> HTML, documents and formatting."""

import dataclasses
import re
from html import unescape

import mkconvert
import pytest
from mkconvert import (
    ComrakOptions,
    Document,
    MarkdownOptions,
    TocEntry,
    UnsupportedOptionError,
    UnsupportedOptionWarning,
)

PARSERS = ["comrak", "pulldown-cmark"]
UNSUPPORTED = {"comrak": set(), "pulldown-cmark": {"autolinks", "mark", "comrak"}}

# option -> (value, Markdown, check that holds only with the option)
CASES = {
    "tables": (True, "| a | b |\n|---|---|\n| 1 | 2 |\n", lambda h: "<table" in h),
    "strikethrough": (True, "~~gone~~\n", lambda h: "<del>" in h),
    "autolinks": (True, "See https://e.org now.\n", lambda h: 'href="https://e.org"' in h),
    "task_lists": (True, "- [x] done\n- [ ] todo\n", lambda h: 'type="checkbox"' in h),
    "footnotes": (True, "Text[^1]\n\n[^1]: Note.\n", lambda h: 'href="#' in h),
    "heading_ids": (True, "# Hello World\n", lambda h: 'id="hello-world"' in h),
    "alerts": (True, "> [!NOTE]\n> Careful\n", lambda h: "[!NOTE]" not in h),
    "math": (True, "Inline $x^2$ math\n", lambda h: "$x^2$" not in h),
    "definition_lists": (True, "Term\n: Definition\n", lambda h: "<dl>" in h),
    "superscript": (True, "a ^sup^ b\n", lambda h: "<sup>sup</sup>" in h),
    "subscript": (True, "a ~sub~ b\n", lambda h: "<sub>sub</sub>" in h),
    "mark": (True, "a ==hi== b\n", lambda h: "<mark>hi</mark>" in h),
    "heading_attributes": (True, "# H {#own .c}\n", lambda h: '<h1 id="own" class="c">H<' in h),
    "wikilinks": (True, "See [[Page]].\n", lambda h: "<a " in h and "[[" not in h),
    "hard_breaks": (True, "a\nb\n", lambda h: "<br" in h),
    "smart_punctuation": (True, '"quoted"\n', lambda h: "“" in unescape(h)),
    "raw_html": (False, "<div>a</div>\n\nx <b>y</b>\n", lambda h: "<div>" not in h and "<b>" not in h),
    "front_matter": (False, "---\ntitle: x\n---\n\n# Hi\n", lambda h: "title" in h),
    "comrak": (ComrakOptions(spoiler=True), "||x||\n", lambda h: "spoiler" in h),
}  # fmt: skip


def test_cases_cover_all_options():
    assert set(CASES) == {f.name for f in dataclasses.fields(MarkdownOptions)} - {
        "heading_id_prefix"
    }


@pytest.mark.parametrize("parser", PARSERS)
@pytest.mark.parametrize("option", CASES)
def test_option(parser, option):
    value, source, check = CASES[option]
    options = MarkdownOptions(**{option: value})
    if option in UNSUPPORTED[parser]:
        with pytest.raises(UnsupportedOptionError, match=option):
            mkconvert.to_html(source, options=options, parser=parser, on_unsupported="raise")
        with pytest.warns(UnsupportedOptionWarning, match=option) as caught:
            mkconvert.to_html(source, options=options, parser=parser)
        assert caught[0].filename == __file__
        mkconvert.to_html(source, options=options, parser=parser, on_unsupported="ignore")
        return
    enabled = mkconvert.to_html(source, options=options, parser=parser, on_unsupported="raise")
    baseline = mkconvert.to_html(source, parser=parser)
    assert check(enabled), enabled
    assert not check(baseline), baseline


@pytest.mark.parametrize(
    ("option", "source", "expected"),
    [
        ("underline", "__u__", "<u>u</u>"),
        ("math_code", "$`x`$", "data-math-style"),
        ("sourcepos", "# a", 'data-sourcepos="1:1-1:3"'),
        ("github_pre_lang", "```py\nx\n```", '<pre lang="py">'),
        ("multiline_block_quotes", ">>>\na\n\nb\n>>>", "<blockquote>\n<p>a</p>\n<p>b</p>"),
    ],
)
def test_comrak_options(option, source, expected):
    options = MarkdownOptions(comrak=ComrakOptions(**{option: True}))
    assert expected in mkconvert.to_html(source, options=options)
    assert expected not in mkconvert.to_html(source)


def test_unknown_parser():
    with pytest.raises(ValueError, match=r'"nope" is not one of "comrak", "pulldown-cmark"'):
        mkconvert.to_html("x", parser="nope")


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


@pytest.mark.parametrize("parser", PARSERS)
def test_render(parser):
    options = MarkdownOptions(heading_ids=True)
    doc = mkconvert.render(SOURCE, options=options, parser=parser)
    assert doc.html == str(doc) == mkconvert.to_html(SOURCE, options=options, parser=parser)
    assert doc.front_matter == "title: From front matter\ntags: [a, b]\n"
    assert doc.metadata == {"title": "From front matter", "tags": ["a", "b"]}
    assert doc.title == "Main Title"
    assert doc.headings == (
        TocEntry(1, "Main Title", "main-title"),
        TocEntry(2, "Install", "install"),
        TocEntry(3, "From PyPI", "from-pypi"),
        TocEntry(2, "Usage & more", "usage--more"),
        TocEntry(1, "Appendix", "appendix"),
    )
    assert [(e.text, [c.text for c in e.children]) for e in doc.toc] == [
        ("Main Title", ["Install", "Usage & more"]),
        ("Appendix", []),
    ]
    assert mkconvert.extract_headings(doc.html) == list(doc.headings)
    assert mkconvert.extract_title(doc.html) == doc.title


def test_metadata_without_mapping():
    assert Document("").metadata == {}
    assert Document("", front_matter="- a list\n").metadata == {}
    assert mkconvert.render("## Only h2\n").title is None


@pytest.mark.parametrize("parser", PARSERS)
def test_render_many_keeps_the_order(parser):
    texts = [f"# Title {i}\n\n*em {i}*\n" for i in range(200)]
    documents = mkconvert.render_many(iter(texts), parser=parser)
    assert documents == [mkconvert.render(text, parser=parser) for text in texts]
    assert mkconvert.render_many([]) == []


def test_heading_id_prefix_and_slug():
    options = MarkdownOptions(heading_ids=True, heading_id_prefix="h-")
    html = mkconvert.to_html("# C++ & C#\n\n# C++ & C#\n", options=options)
    assert re.findall(r'id="([^"]*)"', html) == ["h-c--c", "h-c--c-1"]
    assert mkconvert.github_slug("Ünïcode Straße") == "ünïcode-straße"


def test_format():
    source = "Title\n===\n\n* a __b__\n\n| a |\n|-|\n| 1 |\n"
    formatted = mkconvert.format_markdown(source, options=MarkdownOptions.gfm())
    assert formatted == "# Title\n\n- a **b**\n\n| a |\n| --- |\n| 1 |\n"
    assert mkconvert.format_markdown("- a\n", list_marker="*") == "* a\n"
    wrapped = mkconvert.format_markdown("one two three four five six\n", wrap=10)
    assert max(map(len, wrapped.splitlines())) <= 10
    with pytest.raises(ValueError, match="is not one of"):
        mkconvert.format_markdown("x", list_marker="x")


def test_sanitize_extras_that_ammonia_handles_itself():
    link = '<a href="https://e.org" rel="me">x</a>'
    for tag in ("a", "*"):
        assert 'rel="me"' in mkconvert.sanitize(link, extra_attributes={tag: ["rel"]})
    for tag in ("script", "style"):
        with pytest.raises(ValueError, match=f"<{tag}> is always removed"):
            mkconvert.sanitize("x", extra_tags=iter([tag]))
        with pytest.raises(ValueError, match=f"<{tag}> is always removed"):
            mkconvert.sanitize("x", extra_attributes={tag: ["src"]})


def test_sanitize():
    source = (
        "# T\n\n- [x] a <script>x</script>\n\n| a |\n|--:|\n| 1 |\n\n[l](https://e.org 'T') n[^1]\n\n"
        "[^1]: Note\n"
    )
    options = MarkdownOptions.gfm(heading_ids=True, footnotes=True)
    html = mkconvert.to_html(source, options=options)
    clean = mkconvert.sanitize(html, preset="markdown")
    for kept in ['id="t"', 'type="checkbox"', "checked", 'align="right"', 'title="T"', 'id="fn-1"']:
        assert kept in clean
    assert "<script" not in clean
    assert 'id="t"' not in mkconvert.sanitize(html)
    assert 'id="t"' in mkconvert.sanitize(html, extra_attributes={"*": {"id"}})
    assert mkconvert.sanitize("<x-a>b</x-a>", extra_tags={"x-a"}) == "<x-a>b</x-a>"


@pytest.mark.parametrize("parser", PARSERS)
@pytest.mark.parametrize("heading_id_prefix", ["", "user-"])
def test_sanitize_id_prefix(parser, heading_id_prefix):
    source = '# T\n\n[t](#t) <a id="raw">x</a> [r](#raw) n[^note]\n\n[^note]: Note\n'
    options = MarkdownOptions(heading_ids=True, heading_id_prefix=heading_id_prefix, footnotes=True)
    html = mkconvert.to_html(source, parser=parser, options=options)
    clean = mkconvert.sanitize(html, preset="markdown", id_prefix="user-")
    ids = re.findall(r'id="([^"]*)"', clean)
    links = re.findall(r'href="#([^"]*)"', clean)
    assert {"user-t", "user-raw"} < set(ids)
    assert all(id_.startswith("user-") for id_ in ids)
    assert set(links) <= set(ids)
    assert len(links) >= 3
