//! Properties that hold for any Markdown.

use mkconvert::{
    Event, FormatOptions, HtmlEngine, HtmlToMarkdownOptions, MarkdownEngine, MarkdownOptions, Span,
    events, format_markdown, render, to_markdown,
};
use proptest::prelude::*;

fn everything() -> MarkdownOptions {
    MarkdownOptions {
        footnotes: true,
        heading_ids: true,
        heading_attributes: true,
        alerts: true,
        math: true,
        definition_lists: true,
        superscript: true,
        mark: true,
        wikilinks: true,
        ..MarkdownOptions::gfm()
    }
}

/// Text made of pieces that mean something in Markdown.
fn markdown() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "a",
        "é",
        "好",
        "𝄞",
        " ",
        "  ",
        "    ",
        "\t",
        "\n",
        "\n\n",
        "\r\n",
        "# ",
        "## ",
        "> ",
        "- ",
        "1. ",
        "- [x] ",
        "- [ ] ",
        "*",
        "**",
        "_",
        "~~",
        "==",
        "^",
        "`",
        "``",
        "```\n",
        "$",
        "$$",
        "[",
        "]",
        "(",
        ")",
        "](",
        "[^1]",
        "[^1]: ",
        "[a]",
        "[a]: ",
        "[[",
        "]]",
        "|",
        "|-|-|\n",
        "| a | b |\n",
        "<b>",
        "</b>",
        "<div>\n",
        "&amp;",
        "&copy;",
        "\\",
        "\\*",
        "---\n",
        "===\n",
        ": ",
        "{#x}",
        "> [!NOTE]\n",
        "www.x.org",
        "https://x.org",
        "<a@b.org>",
        "!",
        "\"",
    ]);
    prop::collection::vec(piece, 0..40).prop_map(|pieces| pieces.concat())
}

/// A list item, mostly a task, with a tag or comment over several lines.
fn item_with_html() -> impl Strategy<Value = String> {
    let start = prop::sample::select(vec![
        "- [ ] ",
        "1. [x] ",
        "- ",
        "- a\n  - [x] ",
        "> - [ ] ",
        "- [ ] a ",
    ]);
    let html = prop::sample::select(vec![
        ("<a title=\"", "\">b</a>"),
        ("<a title=\"", "\"\n>b</a>"),
        ("<!-- a", "-->"),
    ]);
    // They would start a block if they weren't indented.
    let line = prop::sample::select(vec![
        "a", "- b", "+ b", "* b", "1. b", "2) b", "# b", "> b", "===", "---", "***", "___", "```",
        "~~~", "| b |", "|-|", ": b", "[^1]: b", "[b]: c", "<div>", "<!-- b", "$$", "\\", "&amp;",
    ]);
    let lines = prop::collection::vec(line, 1..5);
    let end = prop::sample::select(vec!["", " a", "\n- a", "\n\na"]);
    (start, html, lines, end).prop_map(|(start, (open, close), lines, end)| {
        let quote = if start.starts_with('>') { "> " } else { "" };
        let break_line = format!("\n{quote}        ");
        let html = format!("{open}\n{}\n{close}", lines.join("\n"));
        format!("{start}{}{end}\n", html.replace('\n', &break_line))
    })
}

/// HTML with text that looks like the tag `<x9>` or a comment.
fn html() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "&lt;x9&gt;",
        "&lt;x9 a_b=1",
        "&lt;/x9&gt;",
        "&lt;!--x9",
        "<img src=u alt='&lt;x9&gt;'>",
        "<img src='&lt;x9&gt;' title='&lt;x9&gt;'>",
        "<a href='&lt;x9&gt;'>",
        "<a href=u>",
        "</a>",
        "<details>",
        "</details>",
        "<summary>",
        "<dl>",
        "<dt>",
        "<dd>",
        "</dd>",
        "</dl>",
        "<address>",
        "<sup>",
        "</sup>",
        "<u>",
        "<br>",
        "<hr>",
        "<p>",
        "</p>",
        "<table>",
        "<tr>",
        "<td>",
        "</table>",
        "<ul>",
        "<li>",
        "</ul>",
        "<blockquote>",
        "<h2>",
        "</h2>",
        "<b>",
        "</b>",
        "<code>",
        "</code>",
        "<kbd>",
        "</kbd>",
        "<pre>",
        "</pre>",
        "<code class='language-`'>",
        "<span class='math math-inline'>",
        "</span>",
        "a",
        " ",
        "\n\n",
        "&#10;&#10;",
        "&#13;",
        "https://x.org",
        "    ",
        "`",
        "```",
        "~~~",
        "$",
        "|",
        "\\",
        "[",
        "](u)",
        "&gt; ",
        "- ",
    ]);
    prop::collection::vec(piece, 0..15).prop_map(|pieces| pieces.concat())
}

/// Text of the page is text in the HTML that its Markdown gives.
fn check_text(html: &str, engine: HtmlEngine) {
    let markdown = to_markdown(html, engine, &HtmlToMarkdownOptions::default()).unwrap();
    for options in [
        MarkdownOptions::default(),
        MarkdownOptions::gfm(),
        everything(),
    ] {
        for engine in MarkdownEngine::ALL {
            let html = render(&markdown, *engine, &options).html;
            for tag in ["<x9", "</x9", "<!--x9"] {
                assert!(!html.contains(tag), "{engine}: {markdown:?} {html:?}");
            }
        }
    }
}

fn check_events(source: &str, engine: MarkdownEngine) {
    let options = everything();
    let events = events(source, engine, &options);
    let chars: Vec<char> = source.chars().collect();
    let mut open: Vec<(&Event, Span)> = Vec::new();
    let mut after_text = false;
    for (event, span) in &events {
        assert!(
            span.start <= span.end && span.end <= chars.len(),
            "{event:?} {span:?}"
        );
        assert!(
            !(after_text && matches!(event, Event::Text(_))),
            "split text"
        );
        after_text = matches!(event, Event::Text(_));
        if let Some((parent, around)) = open.last()
            && !matches!(event, Event::End(_) | Event::TaskListMarker { .. })
        {
            let inside = around.start <= span.start && span.end <= around.end;
            assert!(
                inside,
                "{event:?} {span:?} is outside of {parent:?} {around:?}"
            );
        }
        match event {
            Event::Start(_) => open.push((event, *span)),
            Event::End(tag) => {
                let (start, start_span) = open.pop().expect("End without Start");
                assert_eq!(start, &Event::Start(tag.clone()));
                assert_eq!(start_span, *span);
            }
            Event::Code(code) if !code.contains('|') => {
                let source: String = chars[span.start..span.end].iter().collect();
                assert!(source.contains('`'), "{code:?} is not at {source:?}");
            }
            _ => {}
        }
    }
    assert!(open.is_empty());
    let ids: Vec<_> = events
        .iter()
        .filter_map(|(event, _)| match event {
            Event::Start(mkconvert::Tag::Heading { id, .. }) => Some(id.clone()),
            _ => None,
        })
        .collect();
    let headings = render(source, engine, &options).headings;
    assert_eq!(ids, headings.into_iter().map(|h| h.id).collect::<Vec<_>>());
}

/// The headings are what a browser shows (footnote references aside).
fn check_headings(source: &str, engine: MarkdownEngine) {
    let options = MarkdownOptions {
        footnotes: false,
        raw_html: false,
        ..everything()
    };
    let document = render(source, engine, &options);
    let shown = mkconvert::extract_headings(&document.html);
    assert_eq!(document.headings, shown, "{engine}: {}", document.html);
}

proptest! {
    #[test]
    fn mdream_keeps_text_as_text(html in html()) {
        check_text(&html, HtmlEngine::Mdream);
    }

    #[test]
    fn htmd_keeps_text_as_text(html in html()) {
        check_text(&html, HtmlEngine::Htmd);
    }

    #[test]
    fn comrak_events_are_consistent(source in markdown()) {
        check_events(&source, MarkdownEngine::Comrak);
    }

    #[test]
    fn pulldown_cmark_events_are_consistent(source in markdown()) {
        check_events(&source, MarkdownEngine::PulldownCmark);
    }

    #[test]
    fn formatting_twice_changes_nothing(
        source in markdown(),
        wrap in prop::option::of(10_usize..100),
    ) {
        let format = FormatOptions { wrap, ..Default::default() };
        let once = format_markdown(&source, &everything(), format);
        assert_eq!(format_markdown(&once, &everything(), format), once);
    }

    #[test]
    fn formatting_keeps_html_over_several_lines(source in item_with_html()) {
        let html = |text: &str| {
            render(text, MarkdownEngine::Comrak, &everything())
                .html
                .replace("<!-- end list -->\n", "")
        };
        let formatted = format_markdown(&source, &everything(), FormatOptions::default());
        assert_eq!(html(&formatted), html(&source), "{formatted}");
    }

    #[test]
    fn headings_match_the_html(source in markdown()) {
        for engine in MarkdownEngine::ALL {
            check_headings(&source, *engine);
        }
    }
}
