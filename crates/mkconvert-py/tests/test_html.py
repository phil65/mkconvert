"""HTML -> Markdown."""

import dataclasses

import mkconvert
import pytest
from mkconvert import HtmdOptions, HtmlToMarkdownOptions, UnsupportedOptionWarning

CONVERTERS = ["mdream", "htmd"]

# option -> (value, HTML, check that holds only with the option)
CASES = {
    "heading_style": ("setext", "<h1>Title</h1>", lambda md: "Title\n=" in md),
    "bullet_marker": ("*", "<ul><li>a</li></ul>", lambda md: md.startswith("* a")),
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
    "skip_tags": (("ASIDE",), "<p>keep</p><aside>drop</aside>", lambda md: md == "keep\n"),
    "htmd": (HtmdOptions(hr_style="asterisks"), "<hr>", lambda md: md == "* * *\n"),
}


def test_cases_cover_all_options():
    assert set(CASES) == {f.name for f in dataclasses.fields(HtmlToMarkdownOptions)}


@pytest.mark.parametrize("option", CASES)
def test_option_picks_a_converter(option):
    value, html, check = CASES[option]
    options = HtmlToMarkdownOptions(**{option: value})
    converted = mkconvert.to_markdown(html, options=options, on_unsupported="raise")
    assert check(converted), converted
    for converter in CONVERTERS:
        assert not check(mkconvert.to_markdown(html, converter=converter))
    if option != "skip_tags":
        with pytest.warns(UnsupportedOptionWarning, match=option):
            mkconvert.to_markdown(html, options=options, converter="mdream")


@pytest.mark.parametrize("converter", CONVERTERS)
def test_defaults(converter):
    html = "<h1>Title</h1><p>a <em>e</em> <strong>s</strong> 2 * 3</p><ul><li>i</li></ul>"
    expected = "# Title\n\na *e* **s** 2 \\* 3\n\n- i\n"
    assert mkconvert.to_markdown(html, converter=converter) == expected
    many = mkconvert.to_markdown_many([html, "", "<p>x</p>"], converter=converter)
    assert many == [expected, "", "x\n"]


def test_too_deep_is_an_error():
    html = "<div>" * 5000 + "x"
    with pytest.raises(ValueError, match="nested more than 512 levels deep"):
        mkconvert.to_markdown(html, converter="htmd")


def test_faithful_keeps_html():
    options = HtmlToMarkdownOptions(htmd=HtmdOptions(translation_mode="faithful"))
    assert "<u>" in mkconvert.to_markdown("<p><u>x</u></p>", options=options)
