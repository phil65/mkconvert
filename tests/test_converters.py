"""HTML -> Markdown converters."""

from concurrent.futures import ThreadPoolExecutor
from typing import TYPE_CHECKING, Any

import pytest

from mkconvert import (
    HtmlToMarkdownOptions,
    UnsupportedOptionError,
    UnsupportedOptionWarning,
    to_markdown,
)


if TYPE_CHECKING:
    from collections.abc import Callable

    from mkconvert import HtmlToMarkdownConverter

# option -> (non-default value, HTML, check that holds only with the option)
CASES: dict[str, tuple[Any, str, Callable[[str], bool]]] = {
    "heading_style": ("setext", "<h1>Title</h1>", lambda md: "Title\n=" in md),
    "bullet_marker": ("*", "<ul><li>a</li></ul>", lambda md: md.lstrip().startswith("* a")),
    "emphasis_marker": ("_", "<p><em>e</em></p>", lambda md: "_e_" in md),
    "code_block_style": (
        "indented",
        "<pre><code>x = 1</code></pre>",
        lambda md: "    x = 1" in md and "```" not in md,
    ),
    "code_fence": ("~~~", "<pre><code>x = 1</code></pre>", lambda md: "~~~" in md),
    "line_break": ("backslash", "<p>a<br>b</p>", lambda md: "a\\\nb" in md),
    "link_style": (
        "reference",
        '<p><a href="https://x.org">l</a></p>',
        lambda md: "[l][1]" in md and "[1]: https://x.org" in md,
    ),
    "skip_tags": (
        ("aside",),
        "<p>keep</p><aside>drop</aside>",
        lambda md: "drop" not in md and "keep" in md,
    ),
}


def test_cases_cover_all_options() -> None:
    assert set(CASES) == set(HtmlToMarkdownOptions.model_fields)


def test_defaults(converter_cls: type[HtmlToMarkdownConverter]) -> None:
    html = "<h1>Title</h1><p>a <em>e</em> <strong>s</strong></p><ul><li>i</li></ul>"
    md = converter_cls().convert(html)
    assert "# Title" in md
    assert "*e*" in md
    assert "**s**" in md
    assert "- i" in md


def test_table(converter_cls: type[HtmlToMarkdownConverter]) -> None:
    html = "<table><tr><th>a</th><th>b</th></tr><tr><td>1</td><td>2</td></tr></table>"
    md = converter_cls().convert(html)
    assert "|" in md
    assert "1" in md


@pytest.mark.parametrize("option", CASES)
def test_common_option(converter_cls: type[HtmlToMarkdownConverter], option: str) -> None:
    value, source, check = CASES[option]
    options = HtmlToMarkdownOptions(**{option: value})
    if option not in converter_cls.supported_options:
        with pytest.raises(UnsupportedOptionError, match=option):
            converter_cls(options, on_unsupported="raise")
        with pytest.warns(UnsupportedOptionWarning, match=option):
            converter_cls(options)
        return
    converted = converter_cls(options, on_unsupported="raise").convert(source)
    baseline = converter_cls().convert(source)
    assert check(converted), converted
    assert not check(baseline), baseline


def test_htmd_specific() -> None:
    pytest.importorskip("htmd")
    assert "* * *" in to_markdown("<hr>", converter="htmd", hr_style="asterisks")


def test_html_to_markdown_specific() -> None:
    pytest.importorskip("html_to_markdown")
    name = "html-to-markdown"
    assert to_markdown("<p>a*b_c</p>", converter=name) == "a\\*b\\_c\n"
    assert to_markdown("<p>a*b</p>", converter=name, escape_asterisks=False) == "a*b\n"
    html = '<p>keep</p><div class="ad">drop</div><p><mark>m</mark> <a href="/x">l</a></p>'
    md = to_markdown(html, converter=name, exclude_selectors=[".ad"], base_url="https://e.org")
    assert "drop" not in md
    assert "==m==" in md
    assert "(https://e.org/x)" in md
    assert to_markdown("<p><b>x</b></p>", converter=name, output_format="plain") == "x\n"
    nested = "<ul><li>a<ul><li>b</li></ul></li></ul>"
    assert to_markdown(nested, converter=name) == "- a\n  - b\n"
    assert "  + b" in to_markdown(nested, converter=name, bullets="-+")


def test_markdownify_specific() -> None:
    pytest.importorskip("markdownify")
    md = to_markdown("<pre><code>x</code></pre>", converter="markdownify", code_language="py")
    assert "```py" in md
    md = to_markdown(
        "<ul><li>a<ul><li>b</li></ul></li></ul>", converter="markdownify", bullets="*+"
    )
    assert "* a" in md
    assert "+ b" in md


def test_markdownify_pre_images_and_parser_options() -> None:
    pytest.importorskip("markdownify")
    pre = "<pre>\n\nx\n\n</pre>"
    assert "```\nx\n```" in to_markdown(pre, converter="markdownify")
    assert "```\n\n\nx\n\n\n```" in to_markdown(pre, converter="markdownify", strip_pre=None)
    cell = '<table><tr><th>h</th></tr><tr><td><img src="a.png" alt="A"></td></tr></table>'
    assert "![A](a.png)" not in to_markdown(cell, converter="markdownify")
    kept = to_markdown(cell, converter="markdownify", keep_inline_images_in=["td"])
    assert "![A](a.png)" in kept
    md = to_markdown("<p>a</p>", converter="markdownify", bs4_options={"features": "html.parser"})
    assert md == "a"


def test_skip_tags_case_insensitive(converter_cls: type[HtmlToMarkdownConverter]) -> None:
    md = converter_cls(HtmlToMarkdownOptions(skip_tags=("ASIDE",))).convert(
        "<p>keep</p><aside>drop</aside>"
    )
    assert "keep" in md
    assert "drop" not in md


def test_converter_is_thread_safe(converter_cls: type[HtmlToMarkdownConverter]) -> None:
    conv = converter_cls(HtmlToMarkdownOptions(skip_tags=("aside",)))
    docs = [
        f"<h1>T{i}</h1><p><b>b{i}</b> <a href='/x/{i}'>l</a></p><aside>a</aside>"
        f"<ul><li>{i}</li></ul><pre><code>c{i}</code></pre>"
        for i in range(16)
    ]
    expected = [conv.convert(doc) for doc in docs]
    indices = [i % len(docs) for i in range(96)]
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = list(pool.map(lambda idx: conv.convert(docs[idx]), indices))
    assert results == [expected[idx] for idx in indices]
