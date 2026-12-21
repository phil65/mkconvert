"""The examples of the CommonMark and GFM specs, and how much survives HTML -> Markdown."""

import json
from pathlib import Path

import mkconvert
import pytest
from html_compare import tokens
from mkconvert import MarkdownOptions

DATA = Path(__file__).parent / "data"
COMMONMARK = json.loads((DATA / "commonmark-0.31.2.json").read_text(encoding="utf-8"))
GFM = json.loads((DATA / "gfm-0.29.json").read_text(encoding="utf-8"))
PARSERS = ["comrak", "pulldown-cmark"]


@pytest.mark.parametrize("parser", PARSERS)
def test_commonmark(parser):
    options = MarkdownOptions(front_matter=False)  # examples 96 and 98 look like front matter
    failed = [
        example["example"]
        for example in COMMONMARK
        if tokens(mkconvert.to_html(example["markdown"], options=options, parser=parser))
        != tokens(example["html"])
    ]
    assert failed == []


@pytest.mark.parametrize("parser", PARSERS)
def test_gfm(parser):
    failed = {
        example["extension"]
        for example in GFM
        if tokens(
            mkconvert.to_html(
                example["markdown"],
                parser=parser,
                options=MarkdownOptions.gfm(),
                on_unsupported="ignore",
            )
        )
        != tokens(example["html"])
    }
    # pulldown-cmark has no autolinks and writes an empty `<tbody>` for tables without rows.
    assert failed == (set() if parser == "comrak" else {"autolink", "table"})


@pytest.mark.parametrize(("converter", "at_least"), [("mdream", 0.89), ("htmd", 0.92)])
def test_html_round_trip(converter, at_least):
    """HTML -> Markdown -> HTML gives the same HTML for most examples of the spec."""
    examples = [e["html"] for e in COMMONMARK if e["section"] not in {"HTML blocks", "Raw HTML"}]
    markdowns = mkconvert.to_markdown_many(examples, converter=converter)
    same = sum(
        tokens(mkconvert.to_html(markdown, options=MarkdownOptions.gfm())) == tokens(html)
        for html, markdown in zip(examples, markdowns, strict=True)
    )
    assert same / len(examples) >= at_least, f"{same} of {len(examples)}"
