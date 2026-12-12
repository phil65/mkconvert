"""Heading id slugs that are the same for every parser (`MarkdownOptions.slugify`)."""

from collections.abc import Callable, Iterable, Iterator
import html as html_lib
import re

from mkconvert import events as ev


type Slugify = Callable[[str], str]
"""Turns the visible text of a heading into an id."""

_PUNCTUATION = re.compile(r"[^\w\- ]")


def github_slug(text: str) -> str:
    """GitHub's heading anchors: lowercase, punctuation dropped, each space becomes `-`.

    Letters and digits of every script are kept (`Ünïcode Straße` -> `ünïcode-straße`),
    as are `-` and `_`: `C++ & C#` -> `c--c`. comrak and markdown-it-py slug the same way.
    """
    return _PUNCTUATION.sub("", text.strip().lower()).replace(" ", "-")


class SlugRegistry:
    """Hands out unique slugs: repeats get `-1`, `-2`, ... (as on GitHub)."""

    def __init__(self, slugify: Slugify, prefix: str = "") -> None:
        self._slugify = slugify
        self._prefix = prefix
        self._used: set[str] = set()

    def slug(self, text: str) -> str:
        """A slug for `text` that was not handed out before."""
        base = self._prefix + (self._slugify(" ".join(text.split())) or "heading")
        slug, counter = base, 0
        while slug in self._used:
            counter += 1
            slug = f"{base}-{counter}"
        self._used.add(slug)
        return slug


HEADING_RE = re.compile(r"<h([1-6])(\s[^>]*)?>(.*?)</h\1\s*>", re.S | re.I)
_ID_ATTR = re.compile(r"""\sid\s*=\s*(?:"([^"]*)"|'([^']*)')""", re.I)
# Footnote references (`<sup><a href="#fn1">1</a></sup>` and the like) are not heading text.
_SUP = re.compile(r"<sup\b[^>]*>.*?</sup>", re.S | re.I)
_FOOTNOTE_MARK = re.compile(r"footnote|href=[\"']#fn", re.I)
_TAG = re.compile(r"<[^>]*>")
_HREF = re.compile(r'href="#([^"]*)"')


def heading_text(inner_html: str) -> str:
    """The visible text of a heading's inner HTML (no tags, footnote references)."""
    without_refs = _SUP.sub(
        lambda m: "" if _FOOTNOTE_MARK.search(m.group()) else m.group(), inner_html
    )
    text = _TAG.sub("", without_refs)
    return " ".join(html_lib.unescape(text).split())


def assign_heading_ids(html: str, slugify: Slugify, *, prefix: str = "") -> str:
    """Set the id of every `<h1>` .. `<h6>` in `html` to a unique slug of its text.

    Replaces an existing id or adds one. Links to a replaced id anywhere in the document
    (permalinks, a table of contents) are updated too.
    """
    registry = SlugRegistry(slugify, prefix)
    renamed: dict[str, str] = {}

    def replace(match: re.Match[str]) -> str:
        level, attrs, inner = match.group(1), match.group(2) or "", match.group(3)
        slug = registry.slug(heading_text(inner))
        if old := _ID_ATTR.search(attrs):
            old_id = old.group(1) if old.group(1) is not None else old.group(2)
            attrs = f'{attrs[: old.start()]} id="{slug}"{attrs[old.end() :]}'
            if old_id != slug:
                renamed[old_id] = slug
        else:
            attrs = f' id="{slug}"{attrs}'
        return f"<h{level}{attrs}>{inner}</h{level}>"

    html = HEADING_RE.sub(replace, html)
    if not renamed:
        return html
    return _HREF.sub(lambda m: f'href="#{renamed.get(m.group(1), m.group(1))}"', html)


def _event_text(event: ev.Event) -> str:
    if isinstance(event, ev.Text | ev.Code):
        return event.text
    return " " if isinstance(event, ev.SoftBreak | ev.HardBreak) else ""


def assign_event_ids[S](
    pairs: Iterable[tuple[ev.Event, S]], slugify: Slugify, *, prefix: str = ""
) -> Iterator[tuple[ev.Event, S]]:
    """Set the id of every `Heading` tag in an event stream to a unique slug of its text.

    Works on `(event, extra)` pairs so it serves `iter_events` and
    `iter_events_with_spans` alike.
    """
    registry = SlugRegistry(slugify, prefix)
    buffer: list[tuple[ev.Event, S]] = []
    for event, extra in pairs:
        if isinstance(event, ev.Start) and isinstance(event.tag, ev.Heading):
            buffer = [(event, extra)]
        elif buffer:
            buffer.append((event, extra))
            if isinstance(event, ev.End) and isinstance(event.tag, ev.Heading):
                text = "".join(_event_text(e) for e, _ in buffer)
                tag = ev.Heading(level=event.tag.level, id=registry.slug(text))
                (_, start_extra), *inner, _ = buffer
                yield ev.Start(tag), start_extra
                yield from inner
                yield ev.End(tag), extra
                buffer = []
        else:
            yield event, extra
