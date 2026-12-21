"""Compare HTML by its meaning: attribute order, entities and layout whitespace don't matter."""

import re
from html.parser import HTMLParser

_BLOCKS = {
    *(
        [
            "address",
            "blockquote",
            "dd",
            "div",
            "dl",
            "dt",
            "hr",
            "li",
            "ol",
            "p",
            "pre",
            "section",
            "table",
            "tbody",
            "td",
            "th",
            "thead",
            "tr",
            "ul",
        ]
    ),
    *(f"h{level}" for level in range(1, 7)),
}
_VOID = {"br", "hr", "img", "input"}


class _Reader(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.tokens: list[tuple[str, ...]] = []
        self.pre = 0

    def handle_starttag(self, tag, attrs):
        attributes = {name: value or "" for name, value in attrs}
        attributes.pop("id", None)
        if "text-align" in (style := attributes.pop("style", "")):
            attributes["align"] = style.split(":")[1].strip(" ;")
        self.tokens.append(("start", tag, repr(sorted(attributes.items()))))
        self.pre += tag == "pre"

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)

    def handle_endtag(self, tag):
        if tag not in _VOID:
            self.tokens.append(("end", tag))
        self.pre -= tag == "pre"

    def handle_data(self, data):
        text = data if self.pre else re.sub(r"\s+", " ", data)
        if self.tokens and self.tokens[-1][0] == "text":
            text = self.tokens.pop()[1] + text
        self.tokens.append(("text", text))

    def handle_comment(self, data):
        self.tokens.append(("comment", data))


def tokens(html: str) -> list[tuple[str, ...]]:
    """The tags and texts of `html` in a comparable form."""
    reader = _Reader()
    reader.feed(html)
    reader.close()
    result = []
    in_pre = 0
    for i, token in enumerate(reader.tokens):
        if token[0] == "text" and not in_pre:
            before = reader.tokens[i - 1] if i else ("start", "div")
            after = reader.tokens[i + 1] if i + 1 < len(reader.tokens) else ("end", "div")
            text = token[1]
            if before[0] == "comment" or before[1] in _BLOCKS | {"br"}:
                text = text.lstrip()
            if after[0] == "comment" or after[1] in _BLOCKS | {"br"}:
                text = text.rstrip()
            if not text:
                continue
            token = ("text", text)
        in_pre += token[:2] == ("start", "pre")
        in_pre -= token[:2] == ("end", "pre")
        result.append(token)
    return result
