"""Front matter, title extraction and sanitizing."""

import re
from typing import TYPE_CHECKING

import pytest

from mkconvert import MarkdownOptions, extract_title, github_slug, sanitize, split_front_matter


if TYPE_CHECKING:
    from mkconvert import MarkdownParser


@pytest.mark.parametrize(
    ("html", "title"),
    [
        ("<h1>Simple Title</h1><p>Some content</p>", "Simple Title"),
        ("<h2>Secondary</h2><p>Some content</p>", None),
        ("<h1>First</h1><p>Content</p><h1>Second</h1>", "First"),
        ("<h1>With <em>italic</em> and <strong>bold</strong></h1>", "With italic and bold"),
        ('<h1 id="t">Anchored<a href="#t" class="anchor"></a></h1>', "Anchored"),
        ("<h1></h1><p>Content</p>", ""),
        ("<h1>$pecial &amp; &lt;chars&gt;</h1>", "$pecial & <chars>"),
        ("<p>Intro<br></p><h1>Spans\n  lines</h1>", "Spans lines"),
    ],
)
def test_extract_title(html: str, title: str | None) -> None:
    assert extract_title(html) == title


@pytest.mark.parametrize(
    ("html", "title"),
    [
        ('<h1><img src="logo.png" alt="logo"> Title</h1><p>Body</p>', "Title"),
        ("<h1>Hello<br>World</h1><p>Body</p>", "Hello World"),
        ("<h1>Title<wbr>More</h1><p>Body</p>", "TitleMore"),
        ("<h1><span>Unclosed</h1><p>Body</p>", "Unclosed"),
    ],
)
def test_extract_title_void_and_unclosed_nested_tags(html: str, title: str) -> None:
    assert extract_title(html) == title


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("---\ntitle: x\n---\n# Hi\n", ("title: x\n", "# Hi\n")),
        ("---\ntitle: x\n...\nbody", ("title: x\n", "body")),
        ("---\n---\nbody", ("", "body")),
        ("# No front matter\n---\n", (None, "# No front matter\n---\n")),
        ("---\nunterminated\n", (None, "---\nunterminated\n")),
    ],
)
def test_split_front_matter(text: str, expected: tuple[str | None, str]) -> None:
    assert split_front_matter(text) == expected


def test_sanitize() -> None:
    pytest.importorskip("nh3")
    html = '<h1 id="t">T</h1><a href="javascript:x()">l</a><script>bad()</script>'
    clean = sanitize(html)
    assert "<script" not in clean
    assert "javascript" not in clean
    assert 'id="t"' not in clean
    assert 'id="t"' in sanitize(html, extra_attributes={"*": {"id"}})
    assert sanitize("<b>x</b><i>y</i>", tags={"b"}) == "<b>x</b>y"


def test_sanitize_extra_attributes_with_none_attributes() -> None:
    pytest.importorskip("nh3")
    html = '<h1 id="t">T</h1><a href="https://example.org">l</a>'
    clean = sanitize(html, attributes=None, extra_attributes={"*": {"id"}})
    assert 'id="t"' in clean
    assert 'href="https://example.org"' in clean
    strict = sanitize(html, attributes={}, extra_attributes={"*": {"id"}})
    assert 'id="t"' in strict
    assert "href=" not in strict


def test_split_front_matter_after_byte_order_mark() -> None:
    # A UTF-8 file read without "utf-8-sig" starts with U+FEFF
    assert split_front_matter("\ufeff---\ntitle: x\n---\n# Hi\n") == ("title: x\n", "# Hi\n")
    assert split_front_matter("\ufeff# Hi\n") == (None, "\ufeff# Hi\n")


MARKDOWN_FEATURES = """\
# Title

Text[^1] with [link](https://x.org "T") and ![img](a.png "I").

| a | b |
|:--|--:|
| 1 | 2 |

- [x] done
- [ ] todo

> [!NOTE]
> Careful

```py
x = 1
```

[^1]: Note.
"""


def test_sanitize_markdown_preset_keeps_markdown(parser_cls: type[MarkdownParser]) -> None:
    pytest.importorskip("nh3")
    features = ("tables", "task_lists", "footnotes", "alerts")
    supported = {name: name in parser_cls.supported_options for name in features}
    options = MarkdownOptions(heading_ids=True, slugify=github_slug, **supported)
    html = parser_cls(options).convert(MARKDOWN_FEATURES)
    clean = sanitize(html, preset="markdown")
    assert 'id="title"' in clean
    assert ("language-py" in clean) == ("language-py" in html)
    assert 'title="T"' in clean
    assert 'title="I"' in clean
    if options.task_lists:
        assert re.search(r'<input[^>]*type="checkbox"', clean)
        assert re.search(r"<input[^>]*checked", clean)
    if options.tables:
        assert re.search(r'align="right"|style="text-align: ?right', clean)
    if options.footnotes:
        assert re.search(r'<li[^>]*id="[^"]*1"', clean) or 'id="1"' in clean
    if options.alerts:
        assert re.search(r'class="[^"]*(alert|admonition)', clean)
    default = sanitize(html)
    assert 'id="title"' not in default


def test_sanitize_markdown_preset_removes_dangerous_html() -> None:
    pytest.importorskip("nh3")
    html = (
        '<script>alert(1)</script><img src="x" onerror="alert(1)">'
        '<a href="javascript:alert(1)" id="a">bad</a><input type="text" value="x">'
        '<td style="color: red; text-align: center; background: url(x)">c</td>'
    )
    clean = sanitize(f"<table><tr>{html}</tr></table>", preset="markdown")
    assert "script" not in clean
    assert "onerror" not in clean
    assert "javascript" not in clean
    (field,) = re.findall(r"<input[^>]*>", clean)
    assert sorted(field[len("<input ") : -1].split()) == ['disabled=""', 'type="checkbox"']
    assert 'style="text-align:center"' in clean.replace(": ", ":")
    assert "color" not in clean


def test_sanitize_preset_can_be_overridden() -> None:
    pytest.importorskip("nh3")
    clean = sanitize('<p id="x" class="c">t</p>', preset="markdown", attributes={"p": {"class"}})
    assert clean == '<p class="c">t</p>'
