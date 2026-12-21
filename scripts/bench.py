"""Speed of mkconvert's engines, with pure Python parsers as references.

Run from `crates/mkconvert-py`, built in release mode:

    uv sync --group bench --reinstall-package mkconvert
    uv run --no-sync python ../../scripts/bench.py DIRECTORY [HTML_DIRECTORY]

Reads all `*.md` files below the first directory and all `*.html` files below the second.
"""

import argparse
from pathlib import Path
from time import perf_counter
from typing import TYPE_CHECKING

import mkconvert
from markdown import Markdown
from markdown_it import MarkdownIt
from mkconvert import MarkdownOptions

if TYPE_CHECKING:
    from collections.abc import Callable


def read(directory: Path, pattern: str) -> list[str]:
    """The texts of all matching files that are UTF-8."""
    texts = []
    for path in sorted(directory.rglob(pattern)):
        try:
            texts.append(path.read_text(encoding="utf-8"))
        except (UnicodeDecodeError, OSError) as e:
            print(f"skipped {path}: {e}")
    return texts


def measure(name: str, texts: list[str], work: Callable[[list[str]], object], runs: int) -> None:
    """Print the best of some runs over all texts."""
    size = sum(len(text.encode()) for text in texts) / 1e6
    best = float("inf")
    for _ in range(runs):
        start = perf_counter()
        work(texts)
        best = min(best, perf_counter() - start)
    print(f"{name:34} {best * 1e3:9.1f} ms {size / best:8.1f} MB/s")


def main() -> None:
    """Measure Markdown -> HTML, events and HTML -> Markdown."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("markdown", type=Path)
    parser.add_argument("html", type=Path, nargs="?")
    args = parser.parse_args()

    texts = read(args.markdown, "*.md")
    options = MarkdownOptions.gfm()
    print(f"{len(texts)} Markdown files, {sum(map(len, texts)) / 1e6:.1f} M characters")

    def each(convert: Callable[[str], object]) -> Callable[[list[str]], object]:
        return lambda texts: [convert(text) for text in texts]

    for name in mkconvert.MarkdownEngine.__args__:

        def html(text: str, name: mkconvert.MarkdownEngine = name) -> str:
            return mkconvert.to_html(text, options=options, parser=name, on_unsupported="ignore")

        def events(text: str, name: mkconvert.MarkdownEngine = name) -> object:
            return mkconvert.iter_events(
                text, options=options, parser=name, on_unsupported="ignore"
            )

        def many(texts: list[str], name: mkconvert.MarkdownEngine = name) -> object:
            return mkconvert.render_many(
                texts, options=options, parser=name, on_unsupported="ignore"
            )

        measure(f"{name}: to_html", texts, each(html), 5)
        measure(f"{name}: render_many", texts, many, 5)
        measure(f"{name}: iter_events", texts, each(events), 3)
    reference = MarkdownIt("commonmark").enable(["table", "strikethrough"])
    measure("markdown-it-py", texts, each(reference.render), 1)
    python_markdown = Markdown(extensions=["tables", "fenced_code"])
    measure("Python-Markdown", texts, each(lambda t: python_markdown.reset().convert(t)), 1)

    if args.html:
        pages = read(args.html, "*.html")
        print(f"{len(pages)} HTML files")
        for name in mkconvert.HtmlEngine.__args__:

            def markdown(text: str, name: mkconvert.HtmlEngine = name) -> str:
                return mkconvert.to_markdown(text, converter=name)

            measure(f"{name}: to_markdown", pages, each(markdown), 5)


if __name__ == "__main__":
    main()
