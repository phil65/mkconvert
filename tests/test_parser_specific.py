"""Parser-specific options."""

from concurrent.futures import ThreadPoolExecutor
import contextlib

import pytest

from mkconvert import MarkdownOptions, get_parser, to_html


def _need(module: str) -> None:
    pytest.importorskip(module)


def test_comrak_specific() -> None:
    _need("comrak")
    html = to_html(
        "x^sup^ ~sub~ ||spoiler||", parser="comrak", superscript=True, subscript=True, spoiler=True
    )
    assert "<sup>sup</sup>" in html
    assert "<sub>sub</sub>" in html
    assert "spoiler" in html
    html = to_html(
        "# Title", parser="comrak", options=MarkdownOptions(heading_ids=True), header_id_prefix="h-"
    )
    assert 'id="h-title"' in html


def test_comrak_tagfilter() -> None:
    _need("comrak")
    assert "&lt;script" in to_html("<script>x</script>\n", parser="comrak", tagfilter=True)


def test_pyromark_heading_attributes() -> None:
    _need("pyromark")
    assert 'id="custom"' in to_html(
        "# Title {#custom}\n", parser="pyromark", heading_attributes=True
    )
    assert "{#custom}" in to_html("# Title {#custom}\n", parser="pyromark")


def test_markdown_it_pyrs_is_deprecated() -> None:
    from mkconvert import MarkdownItPyrsParser, MissingDependencyError

    # Not installable on Python >= 3.13: the warning comes before the dependency check.
    with (
        pytest.warns(DeprecationWarning, match=r"removed in mkconvert 3\.0.*markdown-it-py"),
        contextlib.suppress(MissingDependencyError),
    ):
        MarkdownItPyrsParser()


@pytest.mark.filterwarnings("ignore::DeprecationWarning")
def test_markdown_it_pyrs_xhtml() -> None:
    _need("markdown_it_pyrs")
    assert "<hr />" in to_html("---\n", parser="markdown-it-pyrs")
    assert "<hr>" in to_html("---\n", parser="markdown-it-pyrs", xhtml=False)


def test_markdown_it_py_specific() -> None:
    _need("mdit_py_plugins")
    from mdit_py_plugins.admon import admon_plugin

    html = to_html('!!! note "Title"\n    Body\n', parser="markdown-it-py", plugins=[admon_plugin])
    assert 'class="admonition note"' in html
    assert "<hr />" in to_html("---\n", parser="markdown-it-py")
    assert "<hr>" in to_html("---\n", parser="markdown-it-py", xhtml=False)
    options = MarkdownOptions(heading_ids=True)
    html = to_html("# A\n\n## B\n", parser="markdown-it-py", options=options, heading_levels=(2, 2))
    assert "<h1>A</h1>" in html
    assert 'id="b"' in html


def test_cmarkgfm_tagfilter() -> None:
    _need("cmarkgfm")
    assert "&lt;script" in to_html("<script>x</script>\n", parser="cmarkgfm", tagfilter=True)


def test_cmarkgfm_thread_safe_across_instances() -> None:
    _need("cmarkgfm")
    opts = MarkdownOptions.gfm(footnotes=True)
    docs = [
        f"# H{i}\n\nVisit https://x.org/{i} ~~old~~\n\n| a |\n|---|\n| {i} |\n" for i in range(16)
    ]
    expected = [get_parser("cmarkgfm", opts).convert(doc) for doc in docs]
    indices = [i % len(docs) for i in range(96)]
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = list(
            pool.map(lambda idx: get_parser("cmarkgfm", opts).convert(docs[idx]), indices)
        )
    assert results == [expected[idx] for idx in indices]


def test_marko_extensions() -> None:
    _need("marko")
    # pangu inserts spaces between CJK and latin characters
    html = to_html("中文English", parser="marko", extensions=["pangu"])
    assert "中文" in html
    assert html != to_html("中文English", parser="marko")


def test_mistune_plugins() -> None:
    _need("mistune")
    assert "<mark>hit</mark>" in to_html("==hit==", parser="mistune", plugins=["mark"])
    from mistune.directives import Admonition, FencedDirective

    directive = FencedDirective([Admonition()], markers="`:")
    html = to_html("```{note}\nBody\n```\n", parser="mistune", plugins=[directive])
    assert 'class="admonition note"' in html


def test_mistune_heading_ids_from_visible_text() -> None:
    _need("mistune")
    options = MarkdownOptions(heading_ids=True, footnotes=True)
    src = "# [Install](https://example.com/x) &amp; `go`\n"
    assert '<h1 id="install-go">' in to_html(src, parser="mistune", options=options)
    # slugging parses the heading's inline Markdown once more: footnote numbers stay
    src = "A[^b]\n\n# T[^a]\n\n[^a]: A\n[^b]: B\n"
    with_ids = to_html(src, parser="mistune", options=options)
    without = to_html(src, parser="mistune", options=MarkdownOptions(footnotes=True))
    assert with_ids == without.replace("<h1>", '<h1 id="t">')


def test_marko_heading_ids_from_visible_text(monkeypatch: pytest.MonkeyPatch) -> None:
    _need("marko")
    import marko.ext.toc

    # marko uses python-slugify when it is installed: the ids must not change with it
    monkeypatch.setattr(marko.ext.toc, "slugify", lambda s: "slugified")
    html = to_html(
        "# a & b\n\n# Über\n\n# Über\n",
        parser="marko",
        options=MarkdownOptions(heading_ids=True),
    )
    assert '<h1 id="a--b">' in html
    assert '<h1 id="über">' in html
    assert '<h1 id="über-1">' in html


def test_markdown2_extras() -> None:
    _need("markdown2")
    html = to_html("[[spoiler]]\n\n>! hidden\n", parser="markdown2", extras={"spoiler": None})
    assert "spoiler" in html


def test_python_markdown_extensions() -> None:
    _need("markdown")
    html = to_html(
        '!!! note "Heads up"\n    Text\n', parser="python-markdown", extensions=["admonition"]
    )
    assert 'class="admonition note"' in html


def test_python_markdown_extension_configs_merge() -> None:
    _need("markdown")
    _need("pymdownx")
    html = to_html(
        "~~del~~ ~sub~\n",
        parser="python-markdown",
        options=MarkdownOptions(strikethrough=True),
        extension_configs={"pymdownx.tilde": {"delete": True}},
    )
    assert "<del>del</del>" in html
    assert "<sub>" not in html
    override = to_html(
        "~~del~~ ~sub~\n",
        parser="python-markdown",
        options=MarkdownOptions(strikethrough=True),
        extension_configs={"pymdownx.tilde": {"subscript": True}},
    )
    assert "<sub>sub</sub>" in override
    math_html = to_html(
        "Inline $x^2$ math\n",
        parser="python-markdown",
        options=MarkdownOptions(math=True),
        extension_configs={"pymdownx.arithmatex": {"preview": False}},
    )
    assert r"\(x^2\)" in math_html
    assert "<script" not in math_html


def test_python_markdown_alerts() -> None:
    _need("markdown")
    _need("pymdownx")
    source = "> [!WARNING]\n> Careful\n\n> plain\n"
    html = to_html(source, parser="python-markdown", options=MarkdownOptions(alerts=True))
    assert '<div class="admonition warning">' in html
    assert '<p class="admonition-title">Warning</p>' in html
    assert "<blockquote>\n<p>plain</p>\n</blockquote>" in html
    assert "[!WARNING]" in to_html(source, parser="python-markdown")


def test_python_markdown_placeholders_match_upstream() -> None:
    _need("markdown")
    from markdown import util
    from markdown.extensions import footnotes

    from mkconvert.parsers import python_markdown

    assert python_markdown._AMP_SUBSTITUTE == util.AMP_SUBSTITUTE
    assert python_markdown._NBSP_PLACEHOLDER == footnotes.NBSP_PLACEHOLDER
