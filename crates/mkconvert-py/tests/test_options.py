"""The option dataclasses: as pydantic submodels, and wrong values."""

import dataclasses
import inspect
import json
import subprocess
import sys
import typing

import mkconvert
import pytest
from mkconvert import ComrakOptions, HtmdOptions, HtmlToMarkdownOptions, MarkdownOptions
from pydantic import BaseModel, TypeAdapter, ValidationError


class Config(BaseModel):
    """A user's settings with our options in them."""

    markdown: MarkdownOptions = MarkdownOptions()
    html: HtmlToMarkdownOptions = HtmlToMarkdownOptions()


def test_pydantic_round_trip():
    data = {
        "markdown": {"tables": True, "comrak": {"spoiler": True}},
        "html": {"skip_tags": ["nav"], "htmd": {"hr_style": "asterisks"}},
    }
    config = Config.model_validate(data)
    assert config.markdown == MarkdownOptions(tables=True, comrak=ComrakOptions(spoiler=True))
    assert config.html.skip_tags == ("nav",)
    assert config.html.htmd == HtmdOptions(hr_style="asterisks")
    assert json.loads(config.model_dump_json(exclude_defaults=True)) == data
    assert Config.model_validate_json(config.model_dump_json()) == config
    assert mkconvert.to_html("||x||", options=config.markdown).count("spoiler") == 1


@pytest.mark.parametrize(
    "data",
    [
        {"markdown": {"tabels": True}},
        {"markdown": {"tables": "maybe"}},
        {"markdown": {"comrak": {"nope": 1}}},
        {"html": {"heading_style": "x"}},
        {"html": {"htmd": {"hr_style": "x"}}},
    ],
)
def test_pydantic_rejects(data):
    with pytest.raises(ValidationError):
        Config.model_validate(data)


@pytest.mark.parametrize(
    "cls", [MarkdownOptions, ComrakOptions, HtmlToMarkdownOptions, HtmdOptions]
)
def test_schema_describes_every_option(cls):
    properties = TypeAdapter(cls).json_schema()["properties"]
    assert set(properties) == {field.name for field in dataclasses.fields(cls)}
    assert [name for name, schema in properties.items() if not schema.get("description")] == []


def test_import_needs_no_other_package():
    code = "import sys, mkconvert; print([m for m in ('pydantic', 'yaml') if m in sys.modules])"
    result = subprocess.run(
        [sys.executable, "-c", code], capture_output=True, text=True, check=True
    )
    assert result.stdout.strip() == "[]"


@pytest.mark.parametrize(
    ("options", "error", "message"),
    [
        (MarkdownOptions(tables="yes"), TypeError, r"MarkdownOptions\.tables: .*bool"),
        (MarkdownOptions(heading_id_prefix=1), TypeError, r"MarkdownOptions\.heading_id_prefix"),
        (MarkdownOptions(comrak=ComrakOptions(spoiler=1)), TypeError, r"ComrakOptions\.spoiler"),
    ],
)
def test_wrong_types_are_errors_when_used(options, error, message):
    with pytest.raises(error, match=message):
        mkconvert.to_html("x", options=options)


def test_wrong_names_are_errors_when_used():
    options = HtmlToMarkdownOptions(heading_style="x")
    with pytest.raises(
        ValueError, match=r'HtmlToMarkdownOptions\.heading_style: "x" is not one of'
    ):
        mkconvert.to_markdown("x", options=options)


def test_gfm():
    options = MarkdownOptions.gfm(footnotes=True)
    on = {f.name for f in dataclasses.fields(options) if getattr(options, f.name) is True}
    assert on == {
        *("tables", "strikethrough", "autolinks", "task_lists", "footnotes"),
        *("raw_html", "front_matter"),
    }
    with pytest.raises(TypeError, match="tabels"):
        MarkdownOptions.gfm(tabels=True)


@pytest.mark.parametrize(
    "name", [name for name in mkconvert.__all__ if inspect.isfunction(getattr(mkconvert, name))]
)
def test_signatures_can_be_read(name):
    function = getattr(mkconvert, name)
    assert typing.get_type_hints(function).keys() == {
        *inspect.signature(function).parameters,
        "return",
    }
