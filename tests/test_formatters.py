"""Markdown -> Markdown formatters."""

from typing import TYPE_CHECKING
import warnings

import pytest

from mkconvert import (
    MarkdownOptions,
    UnsupportedOptionError,
    format_markdown,
    list_formatters,
    to_html,
)


if TYPE_CHECKING:
    from mkconvert import MarkdownFormatter


GFM_DOC = """\
Title
=====

Some __strong__ and _em_ text,
~~gone~~.

* a
* b
    * nested

| a | b |
|-|:-:|
| 1 | 22 |

* [x] done
* [ ] todo

~~~py
x = 1
~~~
"""


def test_list_formatters() -> None:
    assert list_formatters() == ["comrak", "mdformat"]


def test_normalizes(formatter_cls: type[MarkdownFormatter]) -> None:
    md = formatter_cls(MarkdownOptions.gfm()).convert(GFM_DOC)
    assert md.startswith("# Title\n")
    assert "- a\n" in md
    assert "~~gone~~" in md
    assert "```py\nx = 1\n```" in md
    assert "| --- |" in md


def test_is_idempotent(formatter_cls: type[MarkdownFormatter]) -> None:
    fmt = formatter_cls(MarkdownOptions.gfm())
    once = fmt.convert(GFM_DOC)
    assert fmt.convert(once) == once


def test_keeps_meaning(formatter_cls: type[MarkdownFormatter]) -> None:
    pytest.importorskip("markdown_it")
    options = MarkdownOptions.gfm()
    md = formatter_cls(options).convert(GFM_DOC)
    before = to_html(GFM_DOC, parser="markdown-it-py", options=options)
    after = to_html(md, parser="markdown-it-py", options=options)
    # comrak separates a list from a following block with an HTML comment.
    assert after.replace("<!-- end list -->\n", "") == before


def test_keeps_front_matter_verbatim(formatter_cls: type[MarkdownFormatter]) -> None:
    text = "---\ntitle:   x\ntags: [a,b]\n---\n* item\n"
    md = formatter_cls().convert(text)
    assert md == "---\ntitle:   x\ntags: [a,b]\n---\n\n- item\n"
    assert formatter_cls().convert("---\na: 1\n---\n") == "---\na: 1\n---\n"


def test_wrap(formatter_cls: type[MarkdownFormatter]) -> None:
    text = "one two three four five six seven eight nine ten\n"
    width = 20
    md = formatter_cls(wrap=width).convert(text)
    assert all(len(line) <= width for line in md.splitlines())
    assert formatter_cls().convert(text) == text


def test_render_only_options_are_ignored(formatter_cls: type[MarkdownFormatter]) -> None:
    options = MarkdownOptions(
        heading_ids=True, hard_breaks=True, smart_punctuation=True, raw_html=False
    )
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        fmt = formatter_cls(options)
    # No typographic quotes, raw HTML kept: formatting does not change the content.
    assert fmt.convert('"quoted" <b>x</b>\n') == '"quoted" <b>x</b>\n'


def test_extension_syntax_only_when_enabled(formatter_cls: type[MarkdownFormatter]) -> None:
    table = "| a |\n|-|\n| 1 |\n"
    assert "| --- |" in formatter_cls(MarkdownOptions(tables=True)).convert(table)
    assert "| --- |" not in formatter_cls().convert(table)


def test_mdformat_has_no_math() -> None:
    pytest.importorskip("mdformat")
    with pytest.raises(UnsupportedOptionError, match="math"):
        format_markdown(
            "$x$", formatter="mdformat", options=MarkdownOptions(math=True), on_unsupported="raise"
        )


def test_mdformat_number() -> None:
    pytest.importorskip("mdformat")
    md = format_markdown("1. a\n1. b\n", formatter="mdformat", number=True)
    assert md == "1. a\n2. b\n"


def test_comrak_list_style() -> None:
    pytest.importorskip("comrak")
    assert format_markdown("- a\n", formatter="comrak", list_style="*") == "* a\n"
