"""Use from threads, and the installed command."""

import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

import mkconvert
from mkconvert import MarkdownOptions


def test_threads():
    options = MarkdownOptions.gfm(heading_ids=True, footnotes=True)
    docs = [f"# H{i}\n\n~~old~~ [l](/x/{i})[^1]\n\n- [x] {i}\n\n[^1]: n\n" for i in range(16)]

    def work(i):
        doc = docs[i % 16]
        html = mkconvert.to_html(doc, options=options)
        return html, list(mkconvert.iter_events(doc, options=options)), mkconvert.to_markdown(html)

    expected = [work(i) for i in range(16)]
    with ThreadPoolExecutor(8) as pool:
        results = list(pool.map(work, range(160)))
    assert results == expected * 10


def test_command():
    command = [sys.executable, "-m", "mkconvert", "html", "--gfm"]
    result = subprocess.run(command, input="~~x~~\n", capture_output=True, text=True, check=True)
    assert result.stdout == "<p><del>x</del></p>\n"
    failed = subprocess.run([*command, "missing.md"], capture_output=True, text=True, check=False)
    assert failed.returncode == 2
    assert "mkconvert: error: missing.md" in failed.stderr
