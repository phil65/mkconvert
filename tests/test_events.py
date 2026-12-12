"""Tests for the shared event iterator API (`iter_events`)."""

from concurrent.futures import ThreadPoolExecutor
from typing import TYPE_CHECKING

import pytest

from mkconvert import MarkdownOptions, events as ev, iter_events, list_parsers


if TYPE_CHECKING:
    from mkconvert import MarkdownParser


def _assert_balanced(stream: list[ev.Event]) -> None:
    stack: list[ev.Tag] = []
    for item in stream:
        if isinstance(item, ev.Start):
            stack.append(item.tag)
        elif isinstance(item, ev.End):
            assert stack, f"Unexpected End({item.tag!r}) with empty stack"
            opened = stack.pop()
            assert opened == item.tag, f"Mismatched Start({opened!r}) / End({item.tag!r})"
    assert not stack, f"Unclosed Start tags: {stack!r}"


def _collect_text(stream: list[ev.Event]) -> str:
    return "".join(item.text for item in stream if isinstance(item, ev.Text))


def test_list_parsers_supports_iter() -> None:
    names = list_parsers(supports_iter=True)
    assert names == [
        "pyromark",
        "mistune",
        "markdown-it-py",
        "marko",
        "python-markdown",
    ]


def test_top_level_iter_events_auto_selects_iterable_parser() -> None:
    if not list_parsers(available_only=True, supports_iter=True):
        pytest.skip("no iterable parser installed")
    result = list(iter_events("# Hello\n"))
    _assert_balanced(result)
    assert any(isinstance(e, ev.Start) and isinstance(e.tag, ev.Heading) for e in result)
    assert "Hello" in _collect_text(result)


def test_unsupported_parser_raises_not_implemented(parser_cls: type[MarkdownParser]) -> None:
    if parser_cls.supports_iter:
        return
    parser = parser_cls()
    with pytest.raises(NotImplementedError, match="iter_events"):
        parser.iter_events("# Hi\n")


def test_commonmark_events(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter:
        pytest.skip(f"{parser_cls.name} does not support iter_events")

    source = (
        "# Title\n\n"
        'Paragraph with *em*, **strong**, `code`, [link](https://example.com "t"), '
        '![alt](img.png "it").\n'
        "Line 1  \n"
        "Line 2\n\n"
        "> Quote\n\n"
        "- a\n- b\n\n"
        "---\n\n"
        "1. one\n2. two\n\n"
        "```python\nx = 1\n```\n\n"
        "<div>raw</div>\n\n"
        "Inline <b>html</b>.\n"
    )
    stream = list(parser_cls().iter_events(source))
    _assert_balanced(stream)

    starts = [e.tag for e in stream if isinstance(e, ev.Start)]
    assert any(isinstance(t, ev.Heading) and t.level == 1 for t in starts)
    assert ev.Paragraph() in starts
    assert ev.Emphasis() in starts
    assert ev.Strong() in starts
    assert ev.Link(url="https://example.com", title="t") in starts
    assert ev.Image(url="img.png", title="it") in starts
    assert ev.BlockQuote() in starts
    assert ev.List(ordered=False, start=1) in starts
    assert ev.List(ordered=True, start=1) in starts
    assert ev.ListItem() in starts

    assert ev.Code("code") in stream
    assert ev.HardBreak() in stream
    assert ev.ThematicBreak() in stream
    assert any(
        isinstance(e, ev.CodeBlock) and e.info == "python" and "x = 1" in e.code for e in stream
    )
    assert any(isinstance(e, ev.Html) and e.block and "<div>raw</div>" in e.html for e in stream)
    assert any(isinstance(e, ev.Html) and not e.block and "<b>" in e.html for e in stream)


def test_events_carry_plain_text(parser_cls: type[MarkdownParser]) -> None:
    """Texts, link targets and code are decoded: no entities, escapes or placeholders."""
    if not parser_cls.supports_iter:
        pytest.skip()

    source = (
        "&amp; &copy; &#35; &#x41; &bogus; &copy x\n\n"
        '[l](a&amp;b "t&amp;") ![a&amp;b](i.png "u&amp;")\n\n'
        "`a<b &amp;`\n\n"
        "    a < b && &amp;\n\n"
        "<foo@bar.org>\n"
    )
    stream = list(parser_cls().iter_events(source))
    _assert_balanced(stream)
    paragraphs = _split_paragraphs(stream)
    assert _collect_text(paragraphs[0]) == "& © # A &bogus; &copy x"
    starts = [e.tag for e in stream if isinstance(e, ev.Start)]
    assert ev.Link(url="a&b", title="t&") in starts
    assert ev.Image(url="i.png", title="u&") in starts
    assert "a&b" in _collect_text(paragraphs[1])
    assert ev.Code("a<b &amp;") in stream
    (block,) = [e for e in stream if isinstance(e, ev.CodeBlock)]
    assert block.code.removesuffix("\n") == "a < b && &amp;"
    assert ev.Link(url="mailto:foo@bar.org", title="") in starts
    assert _collect_text(paragraphs[-1]) == "foo@bar.org"


def test_footnote_events_have_no_placeholders(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter or "footnotes" not in parser_cls.supported_options:
        pytest.skip()

    options = MarkdownOptions(footnotes=True)
    stream = list(parser_cls(options).iter_events("Text[^1]\n\n[^1]: Note.\n"))
    assert _collect_text(stream) == "TextNote."


def _split_paragraphs(stream: list[ev.Event]) -> list[list[ev.Event]]:
    paragraphs: list[list[ev.Event]] = []
    for item in stream:
        if isinstance(item, ev.Start) and item.tag == ev.Paragraph():
            paragraphs.append([])
        elif paragraphs:
            paragraphs[-1].append(item)
    return paragraphs


def test_front_matter_events(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter:
        pytest.skip(f"{parser_cls.name} does not support iter_events")

    source = "---\ntitle: hidden\n---\n\n# Visible\n"
    stripped = list(parser_cls().iter_events(source))
    _assert_balanced(stripped)
    assert "hidden" not in _collect_text(stripped)
    assert "Visible" in _collect_text(stripped)

    kept = list(parser_cls(MarkdownOptions(front_matter=False)).iter_events(source))
    _assert_balanced(kept)
    assert "hidden" in _collect_text(kept)


def test_tables_events(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter or "tables" not in parser_cls.supported_options:
        pytest.skip()

    source = "| a | b |\n|:---|---:|\n| 1 | 2 |\n"
    stream = list(parser_cls(MarkdownOptions(tables=True)).iter_events(source))
    _assert_balanced(stream)
    starts = [e.tag for e in stream if isinstance(e, ev.Start)]
    assert ev.Table(alignments=("left", "right")) in starts
    assert ev.TableHead() in starts
    assert ev.TableBody() in starts
    assert ev.TableRow() in starts
    assert ev.TableCell(header=True, align="left") in starts
    assert ev.TableCell(header=True, align="right") in starts
    assert ev.TableCell(header=False, align="left") in starts
    assert ev.TableCell(header=False, align="right") in starts


def test_strikethrough_events(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter or "strikethrough" not in parser_cls.supported_options:
        pytest.skip()

    stream = list(parser_cls(MarkdownOptions(strikethrough=True)).iter_events("~~gone~~\n"))
    _assert_balanced(stream)
    assert any(isinstance(e, ev.Start) and e.tag == ev.Strikethrough() for e in stream)


def test_task_lists_events(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter or "task_lists" not in parser_cls.supported_options:
        pytest.skip()

    stream = list(
        parser_cls(MarkdownOptions(task_lists=True)).iter_events("- [x] done\n- [ ] todo\n")
    )
    _assert_balanced(stream)
    assert ev.TaskListMarker(checked=True) in stream
    assert ev.TaskListMarker(checked=False) in stream


def test_footnotes_events(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter or "footnotes" not in parser_cls.supported_options:
        pytest.skip()

    stream = list(
        parser_cls(MarkdownOptions(footnotes=True)).iter_events("Text[^1]\n\n[^1]: Note.\n")
    )
    _assert_balanced(stream)
    assert ev.FootnoteReference(label="1") in stream
    assert any(
        isinstance(e, ev.Start) and e.tag == ev.FootnoteDefinition(label="1") for e in stream
    )


def test_alerts_events(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter or "alerts" not in parser_cls.supported_options:
        pytest.skip()

    stream = list(parser_cls(MarkdownOptions(alerts=True)).iter_events("> [!NOTE]\n> Careful\n"))
    _assert_balanced(stream)
    assert any(isinstance(e, ev.Start) and e.tag == ev.Alert(kind="note") for e in stream)


def test_math_events(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter or "math" not in parser_cls.supported_options:
        pytest.skip()

    source = "Inline $x^2$ math\n\n$$\ny = 2\n$$\n"
    stream = list(parser_cls(MarkdownOptions(math=True)).iter_events(source))
    _assert_balanced(stream)
    assert any(isinstance(e, ev.Math) and not e.display and "x^2" in e.text for e in stream)
    assert any(isinstance(e, ev.Math) and e.display and "y = 2" in e.text for e in stream)


def test_definition_lists_events(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter or "definition_lists" not in parser_cls.supported_options:
        pytest.skip()

    stream = list(
        parser_cls(MarkdownOptions(definition_lists=True)).iter_events("Term\n: Definition\n")
    )
    _assert_balanced(stream)
    starts = [e.tag for e in stream if isinstance(e, ev.Start)]
    assert ev.DefinitionList() in starts
    assert ev.DefinitionTerm() in starts
    assert ev.DefinitionDescription() in starts


def test_iter_events_is_reusable(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter:
        pytest.skip()

    md = parser_cls()
    first = list(md.iter_events("# One\n"))
    second = list(md.iter_events("# Two\n"))
    assert first != second
    assert list(md.iter_events("# One\n")) == first


def test_no_layout_whitespace_events(parser_cls: type[MarkdownParser]) -> None:
    """Whitespace between block elements is layout, not document text."""
    if not parser_cls.supports_iter:
        pytest.skip()

    options = MarkdownOptions(tables="tables" in parser_cls.supported_options)
    source = "Line 1  \nLine 2\n\n- a\n- b\n\n> q\n\n| x |\n|---|\n| 1 |\n"
    stream = list(parser_cls(options).iter_events(source))
    _assert_balanced(stream)
    assert stream[stream.index(ev.HardBreak()) + 1] == ev.Text("Line 2")
    assert [e for e in stream if isinstance(e, ev.Text) and not e.text.strip()] == []


def test_indented_code_block_events(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter:
        pytest.skip()

    stream = list(parser_cls().iter_events("    x = 1\n\n\n\n    y\n\nafter\n"))
    (block,) = [e for e in stream if isinstance(e, ev.CodeBlock)]
    # mistune drops the final newline (as in its HTML); no parser keeps the blank lines
    assert block.code.removesuffix("\n") == "x = 1\n\n\n\ny"


def test_iter_events_is_thread_safe(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter:
        pytest.skip()

    md = parser_cls(MarkdownOptions(heading_ids="heading_ids" in parser_cls.supported_options))
    docs = [f"# H{i}\n\n*e{i}* [l](/x/{i})\n\n- {i}\n" for i in range(16)]
    expected = [list(md.iter_events(doc)) for doc in docs]
    indices = [i % len(docs) for i in range(96)]
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = list(pool.map(lambda idx: list(md.iter_events(docs[idx])), indices))
    assert results == [expected[idx] for idx in indices]


def test_heading_ids_match_html(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter or "heading_ids" not in parser_cls.supported_options:
        pytest.skip()

    md = parser_cls(MarkdownOptions(heading_ids=True))
    text = "# Same\n\n## Other Title\n\n# Same\n\n> # Quoted\n"
    ids = [
        e.tag.id
        for e in md.iter_events(text)
        if isinstance(e, ev.Start) and isinstance(e.tag, ev.Heading)
    ]
    assert len(ids) == text.count("# ")
    assert all(ids)
    html = md.convert(text)
    for heading_id in ids:
        assert f'id="{heading_id}"' in html


@pytest.mark.parametrize(
    ("option", "source", "tag"),
    [
        ("superscript", "a ^sup^ b\n", ev.Superscript()),
        ("subscript", "a ~sub~ b ~~del~~\n", ev.Subscript()),
        ("mark", "a ==hi== b\n", ev.Mark()),
    ],
)
def test_inline_extension_events(
    parser_cls: type[MarkdownParser], option: str, source: str, tag: ev.Tag
) -> None:
    if not parser_cls.supports_iter or option not in parser_cls.supported_options:
        pytest.skip()
    strike = "strikethrough" in parser_cls.supported_options
    options = MarkdownOptions(**{option: True, "strikethrough": strike})
    stream = list(parser_cls(options).iter_events(source))
    _assert_balanced(stream)
    start = stream.index(ev.Start(tag))
    assert stream[start + 1 : start + 3] == [ev.Text(source.split()[1].strip("^~=")), ev.End(tag)]
    if option == "subscript" and strike:
        assert ev.Start(ev.Strikethrough()) in stream


def test_heading_attribute_and_wikilink_events(parser_cls: type[MarkdownParser]) -> None:
    supported = parser_cls.supported_options
    if not parser_cls.supports_iter or not {"heading_attributes", "wikilinks"} & supported:
        pytest.skip()
    options = MarkdownOptions(
        heading_attributes="heading_attributes" in supported, wikilinks="wikilinks" in supported
    )
    stream = list(parser_cls(options).iter_events("# Head {#custom}\n\nSee [[Page]].\n"))
    _assert_balanced(stream)
    starts = [e.tag for e in stream if isinstance(e, ev.Start)]
    if options.heading_attributes:
        assert ev.Heading(level=1, id="custom") in starts
    if options.wikilinks:
        assert any(isinstance(t, ev.Link) and "Page" in t.url for t in starts)


def test_tight_list_items_have_no_paragraphs(parser_cls: type[MarkdownParser]) -> None:
    if not parser_cls.supports_iter or "task_lists" not in parser_cls.supported_options:
        pytest.skip()
    md = parser_cls(MarkdownOptions(task_lists=True))
    tight = list(md.iter_events("- [x] done\n- todo\n"))
    assert ev.Start(ev.Paragraph()) not in tight
    assert tight[2:4] == [ev.TaskListMarker(checked=True), ev.Text("done")]
    loose = list(md.iter_events("- [x] done\n\n- todo\n"))
    assert loose.count(ev.Start(ev.Paragraph())) == 2  # noqa: PLR2004
    assert ev.Text("done") in loose
