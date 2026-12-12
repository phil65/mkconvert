"""Command line interface: `mkconvert html|markdown|format|events|compare|list`."""

import argparse
import difflib
import json
from pathlib import Path
import re
import sys
from typing import TYPE_CHECKING, Any
import warnings

from mkconvert import api
from mkconvert._core import MissingDependencyError, UnsupportedOptionError
from mkconvert.converters import HtmlToMarkdownOptions
from mkconvert.parsers.base import MarkdownOptions


if TYPE_CHECKING:
    from collections.abc import Sequence


_BOOL_OPTIONS = sorted(
    name for name, field in MarkdownOptions.model_fields.items() if field.annotation is bool
)


def _read(path: str) -> str:
    if path == "-":
        return sys.stdin.read()
    return Path(path).read_text(encoding="utf-8")


def _write(text: str, path: str | None) -> None:
    if path is None or path == "-":
        sys.stdout.write(text)
        if text and not text.endswith("\n"):
            sys.stdout.write("\n")
        return
    Path(path).write_text(text, encoding="utf-8")


def _split(values: Sequence[str] | None) -> list[str]:
    return [v.strip() for value in values or () for v in value.split(",") if v.strip()]


def _markdown_options(args: argparse.Namespace) -> MarkdownOptions:
    values: dict[str, Any] = {}
    if args.gfm:
        values.update(tables=True, strikethrough=True, autolinks=True, task_lists=True)
    for name in _split(args.enable):
        values[_option_name(name)] = True
    for name in _split(args.disable):
        values[_option_name(name)] = False
    if args.native_ids:
        values["slugify"] = None
    if args.heading_id_prefix:
        values["heading_id_prefix"] = args.heading_id_prefix
    return MarkdownOptions(**values)


def _option_name(name: str) -> str:
    key = name.replace("-", "_")
    if key not in _BOOL_OPTIONS:
        msg = f"unknown option {name!r}; choose from: {', '.join(_BOOL_OPTIONS)}"
        raise argparse.ArgumentTypeError(msg)
    return key


def _backend_options(values: Sequence[str] | None) -> dict[str, Any]:
    """`-X key=value` pairs; values are read as JSON if possible (`true`, `3`, `["a"]`)."""
    result: dict[str, Any] = {}
    for item in values or ():
        key, sep, raw = item.partition("=")
        if not sep:
            msg = f"expected KEY=VALUE, got {item!r}"
            raise argparse.ArgumentTypeError(msg)
        try:
            result[key.strip().replace("-", "_")] = json.loads(raw)
        except json.JSONDecodeError:
            result[key.strip().replace("-", "_")] = raw
    return result


def _cmd_html(args: argparse.Namespace) -> int:
    text = _read(args.file)
    kwargs = _backend_options(args.X)
    html = api.to_html(text, parser=args.parser, options=_markdown_options(args), **kwargs)
    if args.sanitize:
        from mkconvert.utils import sanitize

        html = sanitize(html, preset="markdown")
    _write(html, args.output)
    return 0


def _cmd_markdown(args: argparse.Namespace) -> int:
    options = HtmlToMarkdownOptions(
        heading_style=args.heading_style,
        skip_tags=tuple(_split(args.skip_tags)),
    )
    kwargs = _backend_options(args.X)
    md = api.to_markdown(_read(args.file), converter=args.converter, options=options, **kwargs)
    _write(md, args.output)
    return 0


def _cmd_format(args: argparse.Namespace) -> int:
    kwargs = _backend_options(args.X)
    if args.wrap is not None:
        kwargs["wrap"] = args.wrap
    fmt = api.get_formatter(args.formatter, _markdown_options(args), **kwargs)
    status = 0
    for path in args.files:
        text = _read(path)
        formatted = fmt.convert(text)
        if args.check:
            if formatted != text:
                print(f"would reformat {path}", file=sys.stderr)
                status = 1
        elif args.in_place and path != "-":
            if formatted != text:
                _write(formatted, path)
        else:
            _write(formatted, None)
    return status


def _cmd_events(args: argparse.Namespace) -> int:
    text = _read(args.file)
    options = _markdown_options(args)
    kwargs = _backend_options(args.X)
    if args.spans:
        for event, span in api.iter_events_with_spans(
            text, parser=args.parser, options=options, **kwargs
        ):
            where = f"{span.start}:{span.end}" if span else "-"
            print(f"{where:>11}  {event!r}")
    else:
        for event in api.iter_events(text, parser=args.parser, options=options, **kwargs):
            print(repr(event))
    return 0


def _cmd_compare(args: argparse.Namespace) -> int:
    text = _read(args.file)
    options = _markdown_options(args)
    names = _split(args.parsers) or api.list_parsers(available_only=True)
    outputs: dict[str, str] = {}
    for name in names:
        try:
            outputs[name] = api.to_html(text, parser=name, options=options, on_unsupported="raise")
        except UnsupportedOptionError as e:
            print(f"{name}: skipped ({e})", file=sys.stderr)
        except MissingDependencyError:
            print(f"{name}: skipped (not installed)", file=sys.stderr)
    groups: dict[str, list[str]] = {}
    for name, html in outputs.items():
        groups.setdefault(html if args.exact else _normalize_html(html), []).append(name)
    if len(groups) <= 1:
        print(f"identical output: {', '.join(outputs)}")
        return 0
    (reference_html, reference_names), *others = groups.items()
    print(f"{len(groups)} different outputs")
    print(f"== {', '.join(reference_names)}")
    for html, group in others:
        print(f"== {', '.join(group)}")
        diff = difflib.unified_diff(
            reference_html.splitlines(),
            html.splitlines(),
            fromfile=reference_names[0],
            tofile=group[0],
            lineterm="",
        )
        print("\n".join(list(diff)[2:] if args.brief else diff))
    return 1


def _normalize_html(html: str) -> str:
    """One tag per line, without the whitespace between tags (layout, not content)."""
    lines = re.sub(r">\s*<", ">\n<", html.strip()).splitlines()
    return "\n".join(line.strip() for line in lines)


def _cmd_list(args: argparse.Namespace) -> int:
    from mkconvert import converters, formatters, parsers

    sections = [
        ("Parsers (Markdown -> HTML)", parsers.registry),
        ("Converters (HTML -> Markdown)", converters.registry),
        ("Formatters (Markdown -> Markdown)", formatters.registry),
    ]
    for title, registry in sections:
        print(title)
        for cls in registry:
            mark = "+" if cls.is_available() else "-"
            features = []
            if getattr(cls, "supports_iter", False):
                features.append("events")
            if getattr(cls, "supports_spans", False):
                features.append("spans")
            extra = f" [{', '.join(features)}]" if features else ""
            print(f"  {mark} {cls.name:<18} extra: {cls.extra:<18}{extra}")
            if args.verbose:
                print(f"      options: {', '.join(sorted(cls.supported_options))}")
        print()
    print("+ installed, - not installed (pip install 'mkconvert[<extra>]')")
    return 0


def _add_markdown_option_args(parser: argparse.ArgumentParser) -> None:
    group = parser.add_argument_group("common options")
    group.add_argument("--gfm", action="store_true", help="tables, strikethrough, autolinks, tasks")
    group.add_argument(
        "-e",
        "--enable",
        action="append",
        metavar="OPTION",
        help=f"turn options on (repeat or comma-separate): {', '.join(_BOOL_OPTIONS)}",
    )
    group.add_argument(
        "-d",
        "--disable",
        action="append",
        metavar="OPTION",
        help="turn options off, e.g. raw_html, front_matter",
    )
    group.add_argument(
        "--native-ids", action="store_true", help="the parser's own heading ids, not GitHub's"
    )
    group.add_argument("--heading-id-prefix", metavar="PREFIX", help="prefix for heading ids")


def _add_backend_args(parser: argparse.ArgumentParser) -> None:
    parser.add_argument(
        "-X",
        action="append",
        metavar="KEY=VALUE",
        help="backend-specific option, value as JSON if possible (-X wrap=80)",
    )


def build_parser() -> argparse.ArgumentParser:
    """The argument parser of the `mkconvert` command."""
    root = argparse.ArgumentParser(
        prog="mkconvert",
        description="Convert Markdown <-> HTML with any installed backend.",
    )
    sub = root.add_subparsers(dest="command", required=True, metavar="COMMAND")

    p = sub.add_parser("html", help="Markdown -> HTML")
    p.add_argument("file", nargs="?", default="-", help="Markdown file (default: stdin)")
    p.add_argument("-p", "--parser", help="parser name (default: first installed)")
    p.add_argument("-o", "--output", help="output file (default: stdout)")
    p.add_argument("--sanitize", action="store_true", help="clean the HTML (nh3, markdown preset)")
    _add_markdown_option_args(p)
    _add_backend_args(p)
    p.set_defaults(func=_cmd_html)

    p = sub.add_parser("markdown", help="HTML -> Markdown")
    p.add_argument("file", nargs="?", default="-", help="HTML file (default: stdin)")
    p.add_argument("-c", "--converter", help="converter name (default: first installed)")
    p.add_argument("-o", "--output", help="output file (default: stdout)")
    p.add_argument("--heading-style", choices=["atx", "setext"], default="atx")
    p.add_argument("--skip-tags", action="append", metavar="TAG", help="drop these elements")
    _add_backend_args(p)
    p.set_defaults(func=_cmd_markdown)

    p = sub.add_parser("format", help="normalize Markdown files")
    p.add_argument("files", nargs="*", default=["-"], help="Markdown files (default: stdin)")
    p.add_argument("-f", "--formatter", help="formatter name (default: first installed)")
    p.add_argument("--wrap", type=int, help="wrap paragraphs at this width")
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("-i", "--in-place", action="store_true", help="rewrite the files")
    mode.add_argument("--check", action="store_true", help="exit 1 if a file would change")
    _add_markdown_option_args(p)
    _add_backend_args(p)
    p.set_defaults(func=_cmd_format)

    p = sub.add_parser("events", help="print the parsed event stream")
    p.add_argument("file", nargs="?", default="-", help="Markdown file (default: stdin)")
    p.add_argument("-p", "--parser", help="parser name (default: first that supports it)")
    p.add_argument("--spans", action="store_true", help="with source offsets")
    _add_markdown_option_args(p)
    _add_backend_args(p)
    p.set_defaults(func=_cmd_events)

    p = sub.add_parser("compare", help="diff the HTML of several parsers")
    p.add_argument("file", nargs="?", default="-", help="Markdown file (default: stdin)")
    p.add_argument(
        "-p", "--parsers", action="append", help="parsers to compare (default: all installed)"
    )
    p.add_argument("--brief", action="store_true", help="diff lines without file headers")
    p.add_argument("--exact", action="store_true", help="also compare whitespace between tags")
    _add_markdown_option_args(p)
    p.set_defaults(func=_cmd_compare)

    p = sub.add_parser("list", help="list backends and whether they are installed")
    p.add_argument("-v", "--verbose", action="store_true", help="with supported options")
    p.set_defaults(func=_cmd_list)
    return root


def main(argv: Sequence[str] | None = None) -> int:
    """Run the `mkconvert` command; returns the exit status."""
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("default")
            try:
                return args.func(args)
            finally:
                for warning in caught:
                    print(f"mkconvert: warning: {warning.message}", file=sys.stderr)
    except (argparse.ArgumentTypeError, ValueError, MissingDependencyError, OSError) as e:
        parser.exit(2, f"mkconvert: error: {e}\n")


if __name__ == "__main__":
    sys.exit(main())
