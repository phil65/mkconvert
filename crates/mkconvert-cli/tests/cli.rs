//! Runs the `mkconvert` binary.

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

const DOC: &str = "# Title\n\n| a |\n|---|\n| 1 |\n\n~~old~~\n";

/// `(exit code, stdout, stderr)`
fn run(args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mkconvert"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The command may exit without reading its input (usage errors).
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let output = child.wait_with_output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap().replace("\r\n", "\n");
    (
        output.status.code().unwrap(),
        text(output.stdout),
        text(output.stderr),
    )
}

#[test]
fn html() {
    let (code, out, _) = run(
        &[
            "html",
            "--gfm",
            "-e",
            "heading-ids",
            "-X",
            "heading_id_prefix=h-",
        ],
        DOC,
    );
    assert_eq!(code, 0);
    assert!(
        out.starts_with("<h1 id=\"h-title\">Title</h1>\n<table>"),
        "{out}"
    );
    let (_, out, _) = run(&["html", "-p", "pulldown-cmark"], DOC);
    assert!(!out.contains("<table>"));
    let (_, out, _) = run(&["html", "-X", "spoiler=true"], "||x||\n");
    assert!(out.contains("spoiler"), "{out}");
    let (_, out, _) = run(&["html", "--sanitize"], "<script>x</script>\n\nok\n");
    assert_eq!(out.trim(), "<p>ok</p>");
}

#[test]
fn unsupported_options_are_a_warning() {
    let (code, _, err) = run(&["html", "-p", "pulldown-cmark", "--gfm"], DOC);
    assert_eq!(code, 0);
    assert_eq!(
        err,
        "mkconvert: warning: pulldown-cmark does not support autolinks; ignored\n"
    );
}

#[test]
fn errors_exit_with_2() {
    for (args, message) in [
        (
            &["html", "-e", "nope"][..],
            "unknown option \"nope\"; choose from: tables,",
        ),
        (
            &["html", "-p", "nope"],
            "is not one of \"comrak\", \"pulldown-cmark\"",
        ),
        (&["html", "missing.md"], "missing.md"),
        (&["html", "-X", "x"], "expected KEY=VALUE"),
        (&["markdown", "-X", "heading_style=x"], "unknown variant"),
    ] {
        let (code, _, err) = run(args, "");
        assert_eq!(code, 2, "{args:?}");
        assert!(err.contains(message), "{args:?}: {err}");
    }
}

#[test]
fn markdown() {
    let html = "<h1>T</h1><aside>x</aside><p><b>b</b></p>";
    let (_, out, _) = run(&["markdown", "--skip-tags", "aside"], html);
    assert_eq!(out, "# T\n\n**b**\n");
    let (_, out, err) = run(
        &[
            "markdown",
            "--skip-tags",
            "aside",
            "-X",
            "heading_style=setext",
        ],
        html,
    );
    assert_eq!((out.as_str(), err.as_str()), ("T\n=\n\n**b**\n", ""));
}

#[test]
fn format() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.md");
    fs::write(&path, DOC).unwrap();
    let file = path.to_str().unwrap();
    let (code, _, err) = run(&["format", "--gfm", "--check", file], "");
    assert_eq!((code, err), (1, format!("would reformat {file}\n")));
    let (_, out, _) = run(&["format", "--gfm", file], "");
    assert!(out.contains("| --- |"), "{out}");
    assert_eq!(run(&["format", "--gfm", "-i", file], "").0, 0);
    assert_eq!(fs::read_to_string(&path).unwrap(), out);
    assert_eq!(run(&["format", "--gfm", "--check", file], "").0, 0);
    assert_eq!(run(&["format", "--list-marker", "*"], "- a\n").1, "* a\n");
}

#[test]
fn events() {
    let (_, out, _) = run(&["events", "--spans"], DOC);
    let line = out.lines().nth(1).unwrap();
    assert_eq!(line.trim(), "2:7  Text(\"Title\")");
}

#[test]
fn compare_and_list() {
    assert_eq!(
        run(&["compare"], "# A\n\n*b*\n"),
        (0, "identical output\n".into(), String::new())
    );
    let (code, out, _) = run(&["compare", "-e", "autolinks"], "www.x.org\n");
    assert_eq!(code, 1);
    assert!(out.starts_with("--- comrak\n+++ pulldown-cmark\n"), "{out}");
    let (_, out, _) = run(&["list"], "");
    assert!(out.contains("comrak          all options\n"), "{out}");
    assert!(
        out.contains("pulldown-cmark  all options but autolinks, mark, comrak\n"),
        "{out}"
    );
    assert!(
        out.contains("htmd            all options but bullet_marker\n"),
        "{out}"
    );
}
