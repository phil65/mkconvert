"""Record what mkconvert 3.x produces, as the reference for the Rust core (see PLAN.md).

Run with mkconvert 3.0.1 and all extras installed: `uv run python scripts/record_golden.py`.
"""

import dataclasses
import json
from pathlib import Path
import sys
from typing import Any


ROOT = Path(__file__).parent.parent
sys.path.insert(0, str(ROOT))

from mkconvert import (  # noqa: E402
    HtmdConverter,
    HtmlToMarkdownOptions,
    MarkdownOptions,
    __version__,
    events as ev,
    format_markdown,
    get_parser,
)
from tests import test_converters, test_parsers, test_slugs, test_spans  # noqa: E402


# Rust engine name -> parser name in 3.x
ENGINES = {"comrak": "comrak", "pulldown-cmark": "pyromark"}

COMMONMARK = """\
# Title

Paragraph with *em*, **strong**, `code`, [link](https://example.com "t"), ![alt](img.png "it").
Line 1\x20\x20
Line 2

> Quote

- a
- b
    - nested

---

3. one
4. two

```python
x = 1
```

<div>raw</div>

Inline <b>html</b> &amp; &copy; \\*escaped\\*.

    indented

<foo@bar.org> <https://x.org>
"""
RICH = """\
---
title: Tést
---
# Über *uns* {#own .cls}

Visit https://example.org now, ~~gone~~, ==hi==, a^2^, $x^2$ and [[Page]].

> [!WARNING]
> Careful[^n]

| a | b | c |
|:--|:-:|--:|
| 1 | *2* | `3` |

- [x] done
- [ ] todo

Term
: Definition

$$
y = 2
$$

## Same
## Same

[^n]: Note with **bold**.
"""


def markdown_cases() -> list[tuple[str, str, dict[str, Any]]]:
    """`(name, source, options)`; options a parser lacks are left out when recording."""
    cases = [(f"option-{n}", src, {n: v}) for n, (v, src, _) in test_parsers.CASES.items()]
    everything = {
        name: True
        for name in test_parsers.CASES
        if name not in {"hard_breaks", "smart_punctuation", "subscript"}
    }
    gfm = dict.fromkeys(("tables", "strikethrough", "autolinks", "task_lists"), True)
    cases += [
        ("commonmark", COMMONMARK, {}),
        ("commonmark-no-html", COMMONMARK, {"raw_html": False}),
        ("rich-gfm", RICH, gfm),
        ("rich-everything", RICH, everything),
        ("slugs", test_slugs.SOURCE, {"heading_ids": True}),
        ("slugs-prefix", test_slugs.SOURCE, {"heading_ids": True, "heading_id_prefix": "h-"}),
        ("spans", test_spans.SOURCE, {"tables": True, "task_lists": True}),
        ("loose-list", "- [x] done\n\n- todo\n", {"task_lists": True}),
        ("indented", "    x = 1\n\n\n\n    y\n\nafter\n", {}),
        ("entities", "&amp; &copy; &#35; &#x41; &bogus; &copy x `a<b &amp;`\n", {}),
    ]
    return cases


def event_to_json(event: Any) -> list[Any]:
    """`["Start", ["Heading", {...}]]` / `["Text", {...}]`."""
    if isinstance(event, ev.Start | ev.End):
        return [type(event).__name__, [type(event.tag).__name__, dataclasses.asdict(event.tag)]]
    return [type(event).__name__, dataclasses.asdict(event)]


def record_markdown() -> list[dict[str, Any]]:
    """HTML, headings and (for pyromark) events with spans of every case."""
    records = []
    for engine, name in ENGINES.items():
        for case, source, values in markdown_cases():
            cls = type(get_parser(name))
            dropped = cls.unsupported(MarkdownOptions(**values))
            options = {k: v for k, v in values.items() if k not in dropped}
            parser = get_parser(name, MarkdownOptions(**options), on_unsupported="raise")
            document = parser.render(source)
            record = {
                "engine": engine,
                "case": case,
                "source": source,
                "options": options,
                "dropped": sorted(dropped),
                "html": document.html,
                "front_matter": document.front_matter,
                "headings": [[h.level, h.text, h.id] for h in document.headings],
            }
            if parser.supports_spans:
                record["events"] = [
                    [*event_to_json(e), [s.start, s.end] if s else None]
                    for e, s in parser.iter_events_with_spans(source)
                ]
            records.append(record)
    return records


def record_html() -> list[dict[str, Any]]:
    """Htmd's Markdown for the converter cases."""
    cases = [("defaults", {}, src) for _, src, _ in test_converters.CASES.values()]
    cases += [
        (name, {name: value}, src)
        for name, (value, src, _) in test_converters.CASES.items()
        if name in HtmdConverter.supported_options
    ]
    return [
        {
            "engine": "htmd",
            "case": name,
            "source": src,
            "options": values,
            "markdown": HtmdConverter(HtmlToMarkdownOptions(**values)).convert(src),
        }
        for name, values, src in cases
    ]


def record_format() -> list[dict[str, Any]]:
    """Comrak's formatter output."""
    options = MarkdownOptions.gfm(footnotes=True, alerts=True, math=True)
    return [
        {"source": src, "markdown": format_markdown(src, formatter="comrak", options=options)}
        for src in (COMMONMARK, RICH)
    ]


def main() -> None:
    """Write the golden files."""
    out = ROOT / "crates" / "mkconvert" / "tests" / "golden"
    for name, records in {
        "markdown": record_markdown(),
        "html_to_markdown": record_html(),
        "format": record_format(),
    }.items():
        data = {"mkconvert": __version__, "records": records}
        text = json.dumps(data, indent=1, ensure_ascii=False)
        (out / f"{name}.json").write_text(text + "\n", encoding="utf-8")
        print(name, len(records))


if __name__ == "__main__":
    main()
