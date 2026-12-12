"""Common options, parametrized over every installed parser."""

from concurrent.futures import ThreadPoolExecutor
from html import unescape
import re
from typing import TYPE_CHECKING, Any

import pytest

from mkconvert import (
    MarkdownOptions,
    UnsupportedOptionError,
    UnsupportedOptionWarning,
    get_parser,
    github_slug,
)


if TYPE_CHECKING:
    from collections.abc import Callable

    from mkconvert import MarkdownParser

# option -> (non-default value, Markdown source, check that holds only with the option)
CASES: dict[str, tuple[Any, str, Callable[[str], bool]]] = {
    "tables": (True, "| a | b |\n|---|---|\n| 1 | 2 |\n", lambda h: "<table" in h),
    "strikethrough": (True, "~~gone~~\n", lambda h: "<del>" in h or "<s>" in h),
    "autolinks": (
        True,
        "Visit https://example.org now.\n",
        lambda h: 'href="https://example.org"' in h,
    ),
    "task_lists": (True, "- [x] done\n- [ ] todo\n", lambda h: 'type="checkbox"' in h),
    "footnotes": (True, "Text[^1]\n\n[^1]: Note.\n", lambda h: 'href="#' in h),
    "heading_ids": (True, "# Hello World\n", lambda h: 'id="hello-world"' in h),
    "alerts": (True, "> [!NOTE]\n> Careful\n", lambda h: "[!NOTE]" not in h),
    "math": (True, "Inline $x^2$ math\n", lambda h: "$x^2$" not in h),
    "definition_lists": (True, "Term\n: Definition\n", lambda h: "<dl>" in h),
    "superscript": (True, "a ^sup^ b\n", lambda h: "<sup>sup</sup>" in h),
    "subscript": (True, "a ~sub~ b\n", lambda h: "<sub>sub</sub>" in h),
    "mark": (True, "a ==hi== b\n", lambda h: "<mark>hi</mark>" in h),
    "heading_attributes": (
        True,
        "# Head {#custom .cls}\n",
        lambda h: 'id="custom"' in h and 'class="cls"' in h and "{" not in h,
    ),
    "wikilinks": (True, "See [[Page]].\n", lambda h: "<a " in h and "[[" not in h),
    "hard_breaks": (True, "a\nb\n", lambda h: "<br" in h),
    "smart_punctuation": (True, '"quoted"\n', lambda h: "“" in unescape(h)),
    "raw_html": (
        False,
        "<div>hi</div>\n\nx <b>y</b>\n",
        lambda h: "<div>" not in h and "<b>" not in h,
    ),
    # on by default: the non-default value renders the block
    "front_matter": (False, "---\ntitle: x\n---\n\n# Hi\n", lambda h: "title" in h),
}


def test_cases_cover_all_options() -> None:
    # `slugify` and `heading_id_prefix` only change how heading ids are made: test_slugs.py
    assert set(CASES) == set(MarkdownOptions.model_fields) - {"slugify", "heading_id_prefix"}


def test_supported_options_are_known(parser_cls: type[MarkdownParser]) -> None:
    assert parser_cls.supported_options <= set(MarkdownOptions.model_fields)
    assert "front_matter" in parser_cls.supported_options


def test_commonmark_baseline(parser_cls: type[MarkdownParser]) -> None:
    html = parser_cls().convert("# Title\n\n*em* `code`\n\n```py\nx = 1\n```\n")
    assert "<h1" in html
    assert "<em>em</em>" in html
    assert "<code>code</code>" in html
    assert 'class="language-py"' in html or 'class="py language-py"' in html


@pytest.mark.parametrize("option", CASES)
def test_common_option(parser_cls: type[MarkdownParser], option: str) -> None:
    value, source, check = CASES[option]
    options = MarkdownOptions(**{option: value})
    if parser_cls.unsupported(options):
        with pytest.raises(UnsupportedOptionError, match=option):
            parser_cls(options, on_unsupported="raise")
        with pytest.warns(UnsupportedOptionWarning, match=option):
            parser_cls(options)
        parser_cls(options, on_unsupported="ignore").convert(source)
        return
    enabled = parser_cls(options, on_unsupported="raise").convert(source)
    baseline = parser_cls().convert(source)
    assert check(enabled), enabled
    assert not check(baseline), baseline


def test_gfm_preset() -> None:
    opts = MarkdownOptions.gfm(footnotes=True)
    assert opts.changed() == {"tables", "strikethrough", "autolinks", "task_lists", "footnotes"}


def test_options_are_validated() -> None:
    with pytest.raises(ValueError, match="tabels"):
        MarkdownOptions(tabels=True)  # type: ignore[call-arg]


def test_parser_is_reusable(parser_cls: type[MarkdownParser]) -> None:
    md = get_parser(
        parser_cls.name, MarkdownOptions(footnotes="footnotes" in parser_cls.supported_options)
    )
    first = md.convert("# One\n")
    assert md.convert("# Two\n") != first
    assert md.convert("# One\n") == first


def test_parser_is_thread_safe(parser_cls: type[MarkdownParser]) -> None:
    opts = MarkdownOptions(**{
        name: name not in {"raw_html", "front_matter"}
        for name in parser_cls.supported_options
        if MarkdownOptions.model_fields[name].annotation is bool
    })
    md = parser_cls(opts, on_unsupported="raise")
    docs = [
        f"# H{i}\n\nVisit https://x.org/{i} ~~old~~\n\n"
        f"- [x] item {i}\n\nText[^{i}]\n\n[^{i}]: Note {i}\n\n"
        f"| a |\n|---|\n| {i} |\n"
        for i in range(16)
    ]
    expected = [md.convert(doc) for doc in docs]
    indices = [i % len(docs) for i in range(96)]
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = list(pool.map(lambda idx: md.convert(docs[idx]), indices))
    assert results == [expected[idx] for idx in indices]


@pytest.mark.parametrize("native", [False, True])
def test_heading_ids_are_unique(parser_cls: type[MarkdownParser], native: bool) -> None:
    options = MarkdownOptions(heading_ids=True, slugify=None if native else github_slug)
    if parser_cls.unsupported(options):
        pytest.skip()
    html = parser_cls(options).convert("# Same\n\n## Same\n\n# Same\n")
    ids = re.findall(r'<h\d id="([^"]+)"', html)
    assert ids[0] == "same", html
    assert sorted(set(ids)) == sorted(ids), html
