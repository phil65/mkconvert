"""The `mkconvert` command."""

import io
from typing import TYPE_CHECKING

import pytest

from mkconvert.cli import main


if TYPE_CHECKING:
    from pathlib import Path

DOC = "# Title\n\n| a |\n|---|\n| 1 |\n\n~~old~~\n"


@pytest.fixture
def md_file(tmp_path: Path) -> Path:
    path = tmp_path / "doc.md"
    path.write_text(DOC, encoding="utf-8")
    return path


def _run(capsys: pytest.CaptureFixture[str], *argv: str) -> tuple[int, str, str]:
    status = main(list(argv))
    out, err = capsys.readouterr()
    return status, out, err


def test_html(capsys: pytest.CaptureFixture[str], md_file: Path) -> None:
    pytest.importorskip("markdown_it")
    status, out, _ = _run(capsys, "html", str(md_file), "-p", "markdown-it-py", "--gfm")
    assert status == 0
    assert "<table>" in out
    assert "<s>old</s>" in out
    _, plain, _ = _run(capsys, "html", str(md_file), "-p", "markdown-it-py")
    assert "<table>" not in plain


def test_html_options_and_output(
    capsys: pytest.CaptureFixture[str], md_file: Path, tmp_path: Path
) -> None:
    pytest.importorskip("comrak")
    out_file = tmp_path / "out.html"
    argv = ["html", str(md_file), "-p", "comrak", "-e", "tables,heading-ids", "-o", str(out_file)]
    assert _run(capsys, *argv)[1] == ""
    html = out_file.read_text(encoding="utf-8")
    assert 'id="title"' in html
    assert "<table>" in html
    argv = ["html", str(md_file), "-p", "comrak", "-e", "heading_ids", "--heading-id-prefix", "h-"]
    assert 'id="h-title"' in _run(capsys, *argv)[1]
    _, out, _ = _run(capsys, "html", str(md_file), "-p", "comrak", "-X", "spoiler=true")
    assert "<h1>Title</h1>" in out


def test_html_stdin_and_heading_ids(
    capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    pytest.importorskip("markdown")
    monkeypatch.setattr("sys.stdin", io.StringIO("# C++ & C#\n\n# C++ & C#\n"))
    _, out, _ = _run(capsys, "html", "-p", "python-markdown", "-e", "heading_ids")
    assert 'id="c--c-1"' in out
    monkeypatch.setattr("sys.stdin", io.StringIO("# C++ & C#\n\n# C++ & C#\n"))
    _, out, _ = _run(capsys, "html", "-p", "python-markdown", "-e", "heading_ids", "--native-ids")
    assert 'id="c-c_1"' in out


def test_unsupported_option_warns(capsys: pytest.CaptureFixture[str], md_file: Path) -> None:
    pytest.importorskip("pyromark")
    status, _, err = _run(capsys, "html", str(md_file), "-p", "pyromark", "-e", "autolinks")
    assert status == 0
    assert (
        err
        == "mkconvert: warning: 'pyromark' does not support option(s): autolinks; ignoring them\n"
    )


def test_errors(capsys: pytest.CaptureFixture[str], md_file: Path) -> None:
    with pytest.raises(SystemExit) as exc:
        main(["html", str(md_file), "-e", "nope"])
    assert exc.value.code == 2  # noqa: PLR2004
    assert "unknown option 'nope'" in capsys.readouterr().err
    with pytest.raises(SystemExit):
        main(["html", str(md_file), "-p", "nope"])
    assert "Unknown Markdown parser 'nope'" in capsys.readouterr().err
    with pytest.raises(SystemExit):
        main(["html", "missing.md"])
    assert "missing.md" in capsys.readouterr().err


def test_markdown(capsys: pytest.CaptureFixture[str], tmp_path: Path) -> None:
    pytest.importorskip("markdownify")
    html = tmp_path / "doc.html"
    html.write_text("<h1>T</h1><aside>x</aside><p><b>b</b></p>", encoding="utf-8")
    argv = ["markdown", str(html), "-c", "markdownify", "--heading-style", "setext"]
    _, out, _ = _run(capsys, *argv, "--skip-tags", "aside")
    assert out == "T\n=\n\n**b**\n"


def test_format(capsys: pytest.CaptureFixture[str], md_file: Path) -> None:
    pytest.importorskip("comrak")
    status, _, err = _run(capsys, "format", "--check", "-f", "comrak", "--gfm", str(md_file))
    assert status == 1
    assert "would reformat" in err
    _, out, _ = _run(capsys, "format", "-f", "comrak", "--gfm", str(md_file))
    assert "| --- |" in out
    assert _run(capsys, "format", "-i", "-f", "comrak", "--gfm", str(md_file))[0] == 0
    assert md_file.read_text(encoding="utf-8") == out
    assert _run(capsys, "format", "--check", "-f", "comrak", "--gfm", str(md_file))[0] == 0


def test_events(capsys: pytest.CaptureFixture[str], md_file: Path) -> None:
    pytest.importorskip("pyromark")
    _, out, _ = _run(capsys, "events", str(md_file), "-p", "pyromark")
    assert out.splitlines()[0] == "Start(tag=Heading(level=1, id=None))"
    _, out, _ = _run(capsys, "events", str(md_file), "-p", "pyromark", "--spans")
    assert out.splitlines()[1].split() == ["2:7", "Text(text='Title')"]


def test_compare(capsys: pytest.CaptureFixture[str], md_file: Path) -> None:
    pytest.importorskip("comrak")
    pytest.importorskip("cmarkgfm")
    pytest.importorskip("markdown_it")
    status, out, _ = _run(capsys, "compare", str(md_file), "-p", "comrak,cmarkgfm")
    assert (status, out) == (0, "identical output: comrak, cmarkgfm\n")
    argv = ["compare", str(md_file), "-p", "comrak", "-p", "markdown-it-py", "-e", "strikethrough"]
    status, out, _ = _run(capsys, *argv)
    assert status == 1
    assert "-<del>old</del>" in out
    assert "+<s>old</s>" in out


def test_list(capsys: pytest.CaptureFixture[str]) -> None:
    _, out, _ = _run(capsys, "list", "-v")
    assert "Parsers (Markdown -> HTML)" in out
    assert "html-to-markdown" in out
    assert "options: " in out
