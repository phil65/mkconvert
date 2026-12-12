"""`convert_many`: batch conversion, threaded where that pays off."""

from typing import TYPE_CHECKING

import pytest

from mkconvert import MarkdownOptions, _core
from mkconvert.converters import registry as converter_registry
from mkconvert.parsers import registry as parser_registry


if TYPE_CHECKING:
    from mkconvert import HtmlToMarkdownConverter, MarkdownParser


DOCS = [f"# Title {i}\n\n*em {i}* and [link](/x/{i})\n\n- item {i}\n" for i in range(24)]


@pytest.mark.parametrize("workers", [None, 1, 4])
def test_parser_convert_many(parser_cls: type[MarkdownParser], workers: int | None) -> None:
    md = parser_cls(MarkdownOptions(heading_ids="heading_ids" in parser_cls.supported_options))
    assert md.convert_many(DOCS, workers=workers) == [md.convert(doc) for doc in DOCS]


def test_converter_convert_many(converter_cls: type[HtmlToMarkdownConverter]) -> None:
    conv = converter_cls()
    html = [f"<h1>T{i}</h1><p><b>b{i}</b></p>" for i in range(16)]
    assert conv.convert_many(iter(html), workers=4) == [conv.convert(h) for h in html]


def test_empty_and_single(parser_cls: type[MarkdownParser]) -> None:
    md = parser_cls()
    assert md.convert_many([]) == []
    assert md.convert_many(["# x\n"], workers=8) == [md.convert("# x\n")]


def test_default_workers(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(_core, "is_free_threaded", lambda: False)
    cpus = 8
    monkeypatch.setattr(_core.os, "cpu_count", lambda: cpus)
    assert parser_registry.get("pyromark").default_workers() == cpus  # releases the GIL
    assert parser_registry.get("comrak").default_workers() == 1
    assert converter_registry.get("html-to-markdown").default_workers() == cpus
    monkeypatch.setattr(_core, "is_free_threaded", lambda: True)
    assert parser_registry.get("comrak").default_workers() == cpus
    assert parser_registry.get("python-markdown").default_workers() == 1  # holds a lock


def test_is_free_threaded() -> None:
    import sys

    assert _core.is_free_threaded() is not sys._is_gil_enabled()
