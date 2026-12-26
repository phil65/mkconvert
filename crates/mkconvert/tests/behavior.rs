//! What mkconvert promises on top of the engines.

use mkconvert::{
    CodeBlockStyle, CodeFence, Error, Event, FormatOptions, HeadingStyle, HtmlEngine,
    HtmlToMarkdownOptions, LineBreak, MarkdownEngine, MarkdownOptions, SanitizeOptions, Tag,
    TranslationMode, convert_page, events, extract_headings, extract_title, format_markdown,
    render, sanitize, to_markdown,
};

fn html(source: &str, options: &MarkdownOptions) -> [String; 2] {
    [MarkdownEngine::Comrak, MarkdownEngine::PulldownCmark]
        .map(|engine| render(source, engine, options).html)
}

#[test]
fn heading_ids_are_the_same_everywhere() {
    let options = MarkdownOptions {
        heading_ids: true,
        heading_attributes: true,
        footnotes: true,
        raw_html: false,
        heading_id_prefix: "p-".to_owned(),
        ..Default::default()
    };
    let source = "# A *b* `c`[^1]\n\n# A b c\n\n# B {#own .x}\n\n> # Own\n\n\
                  # ![alt](i.png) pic\n\n# !\n\nSetext\nline\n======\n\n[^1]: # In note\n";
    let expected = [
        "p-a-b-c",
        "p-a-b-c-1",
        "p-own",
        "p-own-1",
        "p-pic",
        "p-heading",
        "p-setext-line",
    ];
    for engine in MarkdownEngine::ALL {
        let document = render(source, *engine, &options);
        let ids: Vec<_> = document
            .headings
            .iter()
            .map(|h| h.id.clone().unwrap())
            .collect();
        assert_eq!(ids[..7], expected, "{engine}");
        assert_eq!(ids[7], "p-in-note", "{engine}");
        for id in &ids {
            assert!(
                document.html.contains(&format!(" id=\"{id}\"")),
                "{engine} {id}"
            );
        }
        assert!(
            document
                .html
                .contains("<h1 id=\"p-own\" class=\"x\">B</h1>"),
            "{engine}"
        );
        let event_ids: Vec<_> = events(source, *engine, &options)
            .into_iter()
            .filter_map(|(event, _)| match event {
                Event::Start(Tag::Heading { id, .. }) => id,
                _ => None,
            })
            .collect();
        assert_eq!(event_ids, ids, "{engine}");
    }
}

#[test]
fn a_byte_order_mark_is_not_part_of_the_text() {
    for front_matter in [true, false] {
        let options = MarkdownOptions {
            front_matter,
            ..Default::default()
        };
        for engine in MarkdownEngine::ALL {
            let document = render("\u{feff}# Hi\n", *engine, &options);
            assert_eq!(document.html, "<h1>Hi</h1>\n", "{engine}");
            assert_eq!(document.title(), Some("Hi"), "{engine}");
            // Spans count it.
            let events = events("\u{feff}# Hi", *engine, &options);
            assert_eq!((events[0].1.start, events[0].1.end), (1, 5), "{engine}");
        }
    }
}

#[test]
fn sourcepos_counts_the_front_matter() {
    let mut options = MarkdownOptions {
        footnotes: true,
        ..Default::default()
    };
    options.comrak.sourcepos = true;
    let body = "# Hi\n\n- a[^1]\n\n[^1]: b\n";
    for before in ["---\na: 1\n---\n", "\u{feff}---\r\n---\r\n\r\n"] {
        // The same positions as with empty lines instead of the front matter.
        let blank = "\n".repeat(before.matches('\n').count());
        let html = |before: &str| {
            let source = before.to_owned() + body;
            render(&source, MarkdownEngine::Comrak, &options).html
        };
        assert_eq!(html(before), html(&blank));
        assert!(
            html(before).contains("<h1 data-sourcepos=\"4:1-4:4\">"),
            "{}",
            html(before)
        );
    }
}

#[test]
fn explicit_ids_work_alone() {
    let options = MarkdownOptions {
        heading_attributes: true,
        ..Default::default()
    };
    for html in html("# A {#own}\n\n# B\n", &options) {
        assert_eq!(html, "<h1 id=\"own\">A</h1>\n<h1>B</h1>\n");
    }
}

#[test]
fn explicit_ids_go_before_automatic_ones() {
    let options = MarkdownOptions {
        heading_ids: true,
        heading_attributes: true,
        ..Default::default()
    };
    let source = "# Own\n\n# Own\n\n# Other {#own}\n\n# Third {#own-1}\n\n# Own\n";
    for engine in MarkdownEngine::ALL {
        let headings = render(source, *engine, &options).headings;
        let ids: Vec<_> = headings.iter().map(|h| h.id.as_deref().unwrap()).collect();
        assert_eq!(ids, ["own-2", "own-3", "own", "own-1", "own-4"], "{engine}");
    }
}

#[test]
fn without_raw_html_nothing_dangerous_is_rendered() {
    let options = MarkdownOptions {
        raw_html: false,
        heading_attributes: true,
        ..Default::default()
    };
    let source = "<script>x</script>\n\na <b onclick=\"x\">b</b> [l](javascript:x) ![i](vbscript:x)\n\n\
                  # H {onclick=x}\n";
    for html in html(source, &options) {
        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains("<b"), "{html}");
        assert!(!html.contains("javascript:"), "{html}");
        assert!(!html.contains("vbscript:"), "{html}");
        assert!(html.contains("<h1>H</h1>"), "{html}");
    }
}

#[test]
fn hard_breaks_apply_to_html_and_events() {
    let options = MarkdownOptions {
        hard_breaks: true,
        ..Default::default()
    };
    for html in html("a\nb\n", &options) {
        assert_eq!(html, "<p>a<br />\nb</p>\n");
    }
    for engine in MarkdownEngine::ALL {
        let events = events("a\nb\n", *engine, &options);
        assert!(events.iter().any(|(e, _)| *e == Event::HardBreak));
    }
}

#[test]
fn deep_markdown_does_not_crash() {
    let options = MarkdownOptions {
        heading_ids: true,
        ..MarkdownOptions::gfm()
    };
    let lists: String = (0..500)
        .map(|i| format!("{}- a\n", "  ".repeat(i)))
        .collect();
    for source in [
        "> ".repeat(20_000) + "a",
        "*a **a ".repeat(10_000),
        "[".repeat(20_000) + "a" + &"]".repeat(20_000),
        lists,
    ] {
        for engine in MarkdownEngine::ALL {
            let _ = render(&source, *engine, &options);
            let _ = events(&source, *engine, &options);
        }
        let _ = format_markdown(
            &source[..source.len().min(4000)],
            &options,
            FormatOptions::default(),
        );
    }
}

#[test]
fn deep_html_is_converted_or_an_error() {
    let options = HtmlToMarkdownOptions::default();
    for (open, close) in [
        ("<div>", "</div>"),
        ("<ul><li>", "</li></ul>"),
        ("<blockquote>", "</blockquote>"),
        ("<table><tr><td>", "</td></tr></table>"),
    ] {
        let nested = |levels: usize| {
            let depth = levels / open.matches('<').count();
            format!("{}deep text{}", open.repeat(depth), close.repeat(depth))
        };
        for engine in HtmlEngine::ALL {
            let markdown = to_markdown(&nested(300), *engine, &options).unwrap();
            assert!(markdown.contains("deep text"), "{engine} {open}");
        }
        let error = to_markdown(&nested(5000), HtmlEngine::Htmd, &options).unwrap_err();
        assert!(matches!(error, Error::TooDeep { limit: 512 }), "{error}");
        // mdream drops text that is nested more than about 500 levels deep.
        assert!(to_markdown(&nested(5000), HtmlEngine::Mdream, &options).is_ok());
    }
}

/// The main thread on Windows has 1 MB, others on macOS have 512 KB.
#[test]
fn deep_html_needs_no_large_stack() {
    let convert = || {
        let options = HtmlToMarkdownOptions::default();
        for (open, close) in [("<div>", "</div>"), ("<ul><li>", "</li></ul>")] {
            let depth = 500 / open.matches('<').count();
            let html = format!("{}deep{}", open.repeat(depth), close.repeat(depth));
            for engine in HtmlEngine::ALL {
                to_markdown(&html, *engine, &options).unwrap();
                convert_page(&html, *engine, &options).unwrap();
            }
            assert!(extract_headings(&html).is_empty());
            assert_eq!(extract_title(&html), None);
            assert!(sanitize(&html, &SanitizeOptions::default()).contains("deep"));
        }
    };
    let thread = std::thread::Builder::new().stack_size(400 << 10);
    thread.spawn(convert).unwrap().join().unwrap();
}

#[test]
fn html_engines_drop_what_is_not_shown() {
    let html = "<html><head><title>T</title><style>s{}</style></head><body><script>x()</script>\
                <nav>menu</nav><p>keep</p></body></html>";
    let options = HtmlToMarkdownOptions {
        skip_tags: vec!["NAV".to_owned()],
        ..Default::default()
    };
    for engine in HtmlEngine::ALL {
        assert_eq!(
            to_markdown(html, *engine, &options).unwrap(),
            "keep\n",
            "{engine}"
        );
        assert_eq!(to_markdown("", *engine, &options).unwrap(), "", "{engine}");
    }
}

#[test]
fn formatting_keeps_front_matter() {
    let format =
        |text| format_markdown(text, &MarkdownOptions::default(), FormatOptions::default());
    assert_eq!(
        format("---\ntitle:   x\ntags: [a,b]\n---\n* item\n"),
        "---\ntitle:   x\ntags: [a,b]\n---\n\n- item\n"
    );
    assert_eq!(format("---\na: 1\n---\n"), "---\na: 1\n---\n");
    assert_eq!(format("\"quoted\" <b>x</b>\n"), "\"quoted\" <b>x</b>\n");
}

#[test]
fn formatting_keeps_tex_comments_apart() {
    let options = MarkdownOptions {
        math: true,
        ..Default::default()
    };
    for (source, expected) in [
        ("$$\na = b % note\nc = d\n$$\n", None),
        ("> - text $a % note\n>   b + c$ end\n", None),
        // `\\` is a new row, the `%` after it a comment.
        ("$$\na &= b \\\\% first\nc &= d\n$$\n", None),
        // Would start a list without the indentation, which comrak doesn't keep.
        ("$$a % note\n     - b$$\n", Some("$$a % note\n    - b$$\n")),
        // No comment, or nothing after it.
        ("$$\n10 \\% a\nb\n$$\n", Some("$$ 10 \\% a b $$\n")),
        ("$$\na\nb % note$$\n", Some("$$ a b % note$$\n")),
    ] {
        let expected = expected.unwrap_or(source);
        let format = |text| format_markdown(text, &options, FormatOptions::default());
        assert_eq!(format(source), expected);
        assert_eq!(format(expected), expected);
    }
    let wrap = FormatOptions {
        wrap: Some(10),
        ..Default::default()
    };
    let source = "$$\na = b % note\nc = d\n$$\n";
    assert_eq!(format_markdown(source, &options, wrap), source);
}

#[test]
fn formatting_keeps_html_of_tasks() {
    for source in [
        "- [ ] <!-- owner: me --> Fix it\n",
        "- [x] <details><summary>x</summary>y</details>\n",
        "- [ ] <b>raw</b> <!-- c -->\n",
        // The later lines would start a quote and a list without the indentation.
        "- [ ] <a href=\"https://e.org\"\n      >docs</a> read\n",
        "- [ ] <!-- notes:\n      - one\n      - two\n      --> Task\n",
    ] {
        let options = MarkdownOptions::gfm();
        assert_eq!(
            format_markdown(source, &options, FormatOptions::default()),
            source
        );
    }
}

#[test]
fn formatting_again_changes_nothing() {
    for (source, wrap, expected) in [
        ("A long\ntitle\n=====\n", Some(88), "# A long title\n"),
        (
            "one two three\n4five six\n",
            Some(16),
            "one two\nthree 4five six\n",
        ),
        ("a\n\\\nb\n", Some(88), "a&#32;\\\nb\n"),
        ("+\n-\n", None, "- \n\n<!-- end list -->\n\n- \n"),
    ] {
        let format = FormatOptions {
            wrap,
            ..Default::default()
        };
        let formatted = format_markdown(source, &MarkdownOptions::default(), format);
        assert_eq!(formatted, expected);
        let again = format_markdown(&formatted, &MarkdownOptions::default(), format);
        assert_eq!(again, formatted);
    }
}

#[test]
fn formatting_keeps_what_is_not_rendered() {
    let options = MarkdownOptions {
        footnotes: true,
        ..Default::default()
    };
    for (source, expected) in [
        (
            "[//]: # (TODO: check)\n\nText\n\n[//]: # (Later)\n",
            "[//]: # \"TODO: check\"\n\nText\n\n[//]: # \"Later\"\n",
        ),
        // Reference links become inline links, then their definitions have no use.
        (
            "[a][used] ![b][] [é]\r\n\r\n[used]: /u\r\n[b]: /b 'B'\r\n[É]: /e\r\n[later]: </l>\r\n",
            "[a](/u) ![b](/b \"B\") [é](/e)\n\n[later]: /l\n",
        ),
        ("[a](/u)\n\n[later]: /u\n", "[a](/u)\n\n[later]: /u\n"),
        (
            "- [x]\n\n  [x]: /x\n  [y]: /y\n\n> [z]: /z\n",
            "- [x](/x)\n  \n  [y]: /y\n\n> [z]: /z\n",
        ),
        ("[only]: /used\n[only]\n", "[only](/used)\n"),
        // Footnotes stay where they are.
        (
            "One[^1]\n\n[^1]: First.\n\nTwo\n\n[^2]: Not used yet.\n",
            "One[^1]\n\n[^1]:\n    First.\n\nTwo\n\n[^2]:\n    Not used yet.\n",
        ),
        ("```text\n[a]: /a\n```\n", "```text\n[a]: /a\n```\n"),
    ] {
        let format = |text| format_markdown(text, &options, FormatOptions::default());
        assert_eq!(format(source), expected);
        assert_eq!(format(expected), expected);
    }
}

#[test]
fn formatting_writes_one_kind_of_line_end() {
    let format =
        |text| format_markdown(text, &MarkdownOptions::default(), FormatOptions::default());
    assert_eq!(
        format("---\r\na: 1\r\n---\r\n# Hi\r\n"),
        "---\na: 1\n---\n\n# Hi\n"
    );
    assert_eq!(format("---\r\na: 1\r\n---\r\n"), "---\na: 1\n---\n");
}

/// The events without their spans.
fn plain_events(source: &str, engine: MarkdownEngine, options: &MarkdownOptions) -> Vec<Event> {
    let events = events(source, engine, options);
    events.into_iter().map(|(event, _)| event).collect()
}

fn text(text: &str) -> Event {
    Event::Text(text.to_owned())
}

#[test]
fn dangerous_urls_are_empty_in_events_too() {
    let options = MarkdownOptions {
        raw_html: false,
        ..Default::default()
    };
    for engine in MarkdownEngine::ALL {
        for event in plain_events(
            "[a](javascript:x) ![b](vbscript:x) [c](/ok)",
            *engine,
            &options,
        ) {
            if let Event::Start(Tag::Link { url, .. } | Tag::Image { url, .. }) = event {
                assert!(url.is_empty() || url == "/ok", "{engine}: {url}");
            }
        }
    }
}

#[test]
fn html_shown_as_text_counts_as_heading_text() {
    let options = MarkdownOptions {
        raw_html: false,
        heading_ids: true,
        ..Default::default()
    };
    for engine in MarkdownEngine::ALL {
        let document = render("# Hello <b>world</b>\n", *engine, &options);
        assert_eq!(document.title(), Some("Hello <b>world</b>"), "{engine}");
        assert_eq!(
            document.headings,
            mkconvert::extract_headings(&document.html),
            "{engine}"
        );
    }
}

#[test]
fn delimiters_without_meaning_stay_text() {
    let subscript = MarkdownOptions {
        subscript: true,
        ..Default::default()
    };
    for engine in MarkdownEngine::ALL {
        let events = plain_events("# ~~a~~\n", *engine, &subscript);
        assert_eq!(events[1], text("~~a~~"), "{engine}");
        let headings = render("# ~~a~~\n", *engine, &subscript).headings;
        assert_eq!(headings[0].text, "~~a~~", "{engine}");
    }
    let mut spoiler = MarkdownOptions::default();
    spoiler.comrak.spoiler = true;
    let events = events("é |a|\n", MarkdownEngine::Comrak, &spoiler);
    assert_eq!(events[1].0, text("é |a|"));
    assert_eq!((events[1].1.start, events[1].1.end), (0, 5));
}

#[test]
fn html_blocks_are_one_event_each() {
    let html = |html: &str| Event::Html {
        html: html.to_owned(),
        block: true,
    };
    let options = MarkdownOptions::default();
    for engine in MarkdownEngine::ALL {
        let quoted = plain_events("> <div>\n> a\n> </div>\n", *engine, &options);
        assert_eq!(quoted[1..2], [html("<div>\na\n</div>\n")], "{engine}");
        assert_eq!(quoted.len(), 3, "{engine}");
        let two = plain_events("<!-- a -->\n<!-- b -->\n", *engine, &options);
        assert_eq!(
            two,
            [html("<!-- a -->\n"), html("<!-- b -->\n")],
            "{engine}"
        );
        let indented = plain_events("  <div>\n  a\n\n> - <!-- b -->\n", *engine, &options);
        assert_eq!(indented[0], html("  <div>\n  a\n"), "{engine}");
        let nested = plain_events("> -   <!-- b -->\n", *engine, &options);
        assert_eq!(nested[3], html("<!-- b -->\n"), "{engine}");
        let shown = MarkdownOptions {
            raw_html: false,
            ..Default::default()
        };
        let shown = plain_events("  <div>\n", *engine, &shown);
        assert_eq!(shown, [text("  <div>\n")], "{engine}");
    }
}

#[test]
fn reference_spans_include_the_label() {
    let source = "é [docs][] ![docs][] [t][docs] [docs] [t](/u) [docs][]\n\n[docs]: /u\n";
    let chars: Vec<_> = source.chars().collect();
    for engine in MarkdownEngine::ALL {
        let spans: Vec<String> = events(source, *engine, &MarkdownOptions::default())
            .into_iter()
            .filter(|(event, _)| matches!(event, Event::End(Tag::Link { .. } | Tag::Image { .. })))
            .map(|(_, span)| chars[span.start..span.end].iter().collect())
            .collect();
        let expected = [
            "[docs][]",
            "![docs][]",
            "[t][docs]",
            "[docs]",
            "[t](/u)",
            "[docs][]",
        ];
        assert_eq!(spans, expected, "{engine}");
    }
}

#[test]
fn checkbox_spans_count_characters() {
    let mut options = MarkdownOptions {
        footnotes: true,
        ..MarkdownOptions::gfm()
    };
    options.comrak.relaxed_task_lists = true;
    for (source, marker) in [("[^é]: - [x] a\n\n[^é]\n", "[x]"), ("- [✓] a\n", "[✓]")] {
        let events = events(source, MarkdownEngine::Comrak, &options);
        let is_marker = |event: &Event| matches!(event, Event::TaskListMarker { checked: true });
        let (_, span) = events.iter().find(|(event, _)| is_marker(event)).unwrap();
        let chars = source.chars().skip(span.start).take(span.end - span.start);
        assert_eq!(chars.collect::<String>(), marker);
    }
}

#[test]
fn the_engine_with_the_fewest_gaps_is_chosen() {
    let options = HtmlToMarkdownOptions {
        heading_style: mkconvert::HeadingStyle::Setext,
        bullet_marker: mkconvert::ListMarker::Plus,
        ..Default::default()
    };
    assert_eq!(HtmlEngine::for_options(&options), HtmlEngine::Htmd);
}

#[test]
fn alert_titles_are_in_the_events() {
    let options = MarkdownOptions {
        alerts: true,
        ..Default::default()
    };
    let events = plain_events("> [!NOTE] Mine\n> a\n", MarkdownEngine::Comrak, &options);
    let alert = Tag::Alert {
        kind: "note".to_owned(),
        title: Some("Mine".to_owned()),
    };
    assert_eq!(events[0], Event::Start(alert));
}

#[test]
fn pages_have_markdown_title_and_meta() {
    let html = "<!doctype html><html><head><meta charset=utf-8><title>
                A &amp; <b>B</b>  &#x1F600; </title>
                <META NAME=' Author ' CONTENT='Ada &quot;L&quot;  Lovelace'>
                <meta name=author content=second><meta name=description content=' '>
                <meta property='og:title' content=x><style>s{}</style></head>
                <body><svg><title>icon</title></svg><nav>menu</nav><h1>Hi</h1>
                <p>a <a href='/b?c=1&amp;d' title=t>link</a></p></body></html>";
    for skip_tags in [vec![], vec!["nav".to_owned()], vec!["head".to_owned()]] {
        let options = HtmlToMarkdownOptions {
            skip_tags,
            ..Default::default()
        };
        for engine in HtmlEngine::ALL {
            let page = mkconvert::convert_page(html, *engine, &options).unwrap();
            assert_eq!(
                page.markdown,
                to_markdown(html, *engine, &options).unwrap(),
                "{engine}"
            );
            assert_eq!(
                page.title.as_deref(),
                Some("A & <b>B</b> \u{1F600}"),
                "{engine}"
            );
            assert_eq!(page.meta("author"), Some("Ada \"L\" Lovelace"), "{engine}");
            assert_eq!(page.meta.len(), 2, "{engine}: {:?}", page.meta);
        }
    }
    // Not the page's own title, or none at all.
    for html in [
        "<svg><g><title>icon</title></g></svg>",
        "<template><title>x</title><meta name=author content=x></template>",
        "<!-- <title>x</title> -->",
    ] {
        for engine in HtmlEngine::ALL {
            let html = format!("<body>{html}<TITLE>Late</TITLE><meta name=DC.Title content=x>");
            let page = mkconvert::convert_page(&html, *engine, &Default::default()).unwrap();
            assert_eq!(page.title.as_deref(), Some("Late"), "{engine}: {html}");
            assert_eq!(
                page.meta,
                [("dc.title".into(), "x".into())],
                "{engine}: {html}"
            );
            assert_eq!(page.meta("DC.Title"), Some("x"));
        }
    }
    for engine in HtmlEngine::ALL {
        let page = mkconvert::convert_page("<title> </title>", *engine, &Default::default());
        assert_eq!(page.unwrap(), mkconvert::HtmlPage::default(), "{engine}");
    }
}

/// Without a limit while parsing, this would take many minutes.
#[test]
fn unclosed_tags_end_in_an_error() {
    let options = HtmlToMarkdownOptions::default();
    let html = "<title>T</title><h1>H</h1>".to_owned() + &"<b><i>x</p>".repeat(200_000);
    let error = to_markdown(&html, HtmlEngine::Htmd, &options).unwrap_err();
    assert!(matches!(error, Error::TooDeep { limit: 512 }), "{error}");
    assert!(mkconvert::convert_page(&html, HtmlEngine::Htmd, &options).is_err());
    let page = mkconvert::convert_page(&html, HtmlEngine::Mdream, &options).unwrap();
    assert_eq!(page.title.as_deref(), Some("T"));
    assert_eq!(mkconvert::extract_title(&html).as_deref(), Some("H"));
}

#[test]
fn deep_pages_are_converted_or_an_error() {
    let deep = "<svg>".to_owned() + &"<g>".repeat(5_000) + &"<title>a</title>".repeat(100);
    let options = HtmlToMarkdownOptions::default();
    let page = mkconvert::convert_page(&deep, HtmlEngine::Mdream, &options).unwrap();
    assert_eq!(page.title, None);
    let error = mkconvert::convert_page(&deep, HtmlEngine::Htmd, &options).unwrap_err();
    assert!(matches!(error, mkconvert::Error::TooDeep { limit: 512 }));
}

#[test]
fn spans_are_inside_of_their_container() {
    let options = MarkdownOptions {
        definition_lists: true,
        ..MarkdownOptions::gfm()
    };
    let events = mkconvert::events(
        "*```\n: 1. |-|-|\n\t- a",
        MarkdownEngine::PulldownCmark,
        &options,
    );
    let end = |wanted: fn(&Tag) -> bool| {
        let mut events = events.iter();
        let found = events.find(|(event, _)| matches!(event, Event::Start(tag) if wanted(tag)));
        found.unwrap().1.end
    };
    assert!(end(|t| matches!(t, Tag::ListItem)) <= end(|t| matches!(t, Tag::List { .. })));
}

fn htmd(html: &str, options: &HtmlToMarkdownOptions) -> String {
    to_markdown(html, HtmlEngine::Htmd, options).unwrap()
}

#[test]
fn htmd_makes_code_blocks_of_preformatted_text() {
    for (html, expected) in [
        (
            "<pre>def f():\n    return 1\n\n# comment\n* x\n</pre><p>after</p>",
            "```\ndef f():\n    return 1\n\n# comment\n* x\n```\n\nafter\n",
        ),
        // As in manual pages, which have it without a class.
        (
            "<pre class=\"x language-sh\"><b>ls</b> [<i>file</i>]<br>```</pre>",
            "````sh\nls [file]\n```\n````\n",
        ),
        (
            "<ul><li>a<pre><div>b</div><div>c</div></pre></li></ul>",
            "- a\n\n  ```\n  b\n  c\n  ```\n",
        ),
        (
            "<pre>a<script>b</script><nav>c</nav></pre><pre> </pre>",
            "```\na\n```\n",
        ),
    ] {
        let options = HtmlToMarkdownOptions {
            skip_tags: vec!["NAV".to_owned()],
            ..Default::default()
        };
        assert_eq!(htmd(html, &options), expected);
    }
    let options = HtmlToMarkdownOptions {
        code_block_style: CodeBlockStyle::Indented,
        ..Default::default()
    };
    assert_eq!(htmd("<pre>a\n  b</pre>", &options), "    a\n      b\n");
}

#[test]
fn htmd_closes_code_blocks() {
    let options = HtmlToMarkdownOptions::default();
    for (html, expected) in [
        (
            "<pre><code>x = 1\n</code><button>Copy</button></pre><h2>Next</h2>",
            "```\nx = 1\n```\n\n## Next\n",
        ),
        (
            "<pre><button>Copy</button><code>x</code></pre><p>a</p>",
            "```\nx\n```\n\na\n",
        ),
        (
            "<pre><span>$ </span><code class=\"language-sh\">ls <b>x</b></code> # y</pre>",
            "```sh\n$ ls x # y\n```\n",
        ),
        (
            "<pre><code>a</code>\n<code>b</code></pre>",
            "```\na\nb\n```\n",
        ),
        ("<pre><code></code></pre>", "```\n\n```\n"),
    ] {
        assert_eq!(htmd(html, &options), expected);
    }
}

#[test]
fn underscores_in_words_are_not_escaped() {
    let html = "<title>my_title</title><p>See https://e.org/my_page__1, <b>first_last@e.org</b> \
                or _x_ y_ <a href=\"/a_b\">é_1</a> <code>a\\_b</code></p>\
                <pre><code class=\"language-my_lang\">c_d</code></pre>";
    let expected = "See https://e.org/my_page__1, **first_last@e.org** or \\_x\\_ y\\_ \
                    [é_1](/a_b) `a\\_b`\n\n```my_lang\nc_d\n```\n";
    let options = HtmlToMarkdownOptions::default();
    for engine in HtmlEngine::ALL {
        assert_eq!(
            to_markdown(html, *engine, &options).unwrap(),
            expected,
            "{engine}"
        );
        let page = mkconvert::convert_page(html, *engine, &options).unwrap();
        assert_eq!(page.markdown, expected, "{engine}");
        assert_eq!(page.title.as_deref(), Some("my_title"), "{engine}");
        // Characters of the HTML that could be taken for the one used inside.
        let private: String = ('\u{E000}'..'\u{E010}').collect();
        for html in [format!("<p>{private}</p>"), "<p>\u{E000}</p>".to_owned()] {
            let markdown = to_markdown(&html.replace("</p>", "a_b</p>"), *engine, &options);
            let text = html.replace("<p>", "").replace("</p>", "a_b\n");
            assert_eq!(markdown.unwrap().replace('\\', ""), text, "{engine}");
        }
    }
    let options = HtmlToMarkdownOptions {
        skip_tags: vec!["x_y".to_owned()],
        ..Default::default()
    };
    for engine in HtmlEngine::ALL {
        let markdown = to_markdown("a<x_y>b</x_y>", *engine, &options).unwrap();
        assert_eq!(markdown, "a\n", "{engine}");
    }
}

#[test]
fn htmd_emphasis_can_be_read_next_to_letters() {
    let options = HtmlToMarkdownOptions::default();
    for (html, expected) in [
        ("<b>Note:</b>text", "**Note**:text\n"),
        ("<b>Note:</b> text", "**Note:** text\n"),
        (
            "<span><b>Note :</b></span><!-- --><span>text</span>",
            "**Note** :text\n",
        ),
        ("見て<b>「重要」</b>です", "見て「**重要**」です\n"),
        ("a<i>(b)</i>, c", "a(*b)*, c\n"),
        ("a<b>?!</b>b", "a?!b\n"),
        ("a<b>b</b>c", "a**b**c\n"),
        // These are left to the engine.
        ("<b><a href=\"/x\">a</a></b>b", "**[a](/x)**b\n"),
        ("<b>a*</b>b", "**a\\***b\n"),
        ("<p><b>a:</b></p>b", "**a:**\n\nb\n"),
    ] {
        assert_eq!(htmd(html, &options), expected, "{html}");
    }
}

#[test]
fn htmd_keeps_headings_on_one_line() {
    let html = "<h1>Part 1<br>Title</h1><h3>a<br><b>b<br>c</b></h3><p>d<br>e</p>";
    let mut options = HtmlToMarkdownOptions::default();
    assert_eq!(
        htmd(html, &options),
        "# Part 1<br>Title\n\n### a<br>**b<br>c**\n\nd  \ne\n"
    );
    options.heading_style = HeadingStyle::Setext;
    options.line_break = LineBreak::Backslash;
    assert_eq!(
        htmd(html, &options),
        "Part 1\\\nTitle\n=============\n\n### a<br>**b<br>c**\n\nd\\\ne\n"
    );
}

#[test]
fn htmd_converts_nested_elements_once() {
    let mut options = HtmlToMarkdownOptions::default();
    let depth = 60; // twice the work per level would never end
    let html = format!(
        "{}a{}",
        "<table><caption>".repeat(depth),
        "</caption><thead></thead></table>".repeat(depth)
    );
    assert_eq!(htmd(&html, &options), "a\n");
    options.htmd.translation_mode = TranslationMode::Faithful;
    let html = format!("{}a{}", "<b><i>".repeat(depth), "</i></b>".repeat(depth));
    assert!(htmd(&html, &options).contains("<b>*a*</b>"));
    for (html, expected) in [
        ("x <b>a <i>b</i>c </b>d", "x **a *b*c** d\n"),
        (
            "<em>(a)</em><b></b><i>\u{1F600}</i>",
            "<em>(a)</em><b></b><i>\u{1F600}</i>\n",
        ),
        (
            "<strong class=\"x\">a</strong>",
            "<strong class=\"x\">a</strong>\n",
        ),
    ] {
        assert_eq!(htmd(html, &options), expected);
    }
}

#[test]
fn htmd_keeps_preformatted_text_literal_everywhere() {
    let options = HtmlToMarkdownOptions::default();
    let tildes = HtmlToMarkdownOptions {
        code_fence: CodeFence::Tildes,
        ..Default::default()
    };
    let indented = HtmlToMarkdownOptions {
        code_block_style: CodeBlockStyle::Indented,
        ..Default::default()
    };
    // Also in cells of a layout table, as Sphinx uses it for line numbers.
    let html = "<table><tr><td><pre>1\n2</pre></td><td><pre>a *b*\n&lt;c></pre></td></tr></table>";
    for options in [&options, &tildes, &indented] {
        assert_eq!(
            htmd(html, options),
            "```\n1\n2\n```\n\n```\na *b*\n<c>\n```\n"
        );
    }
    let html = "<table><tr><th>a</th></tr><tr><td><pre><code class=\"language-x\">*b*|\n&lt;c>\
                </code></pre></td></tr></table>";
    for options in [&options, &tildes, &indented] {
        let markdown = htmd(html, options);
        assert!(markdown.contains("| ``` *b*\\| <c> ``` |"), "{markdown}");
    }
    for (html, expected) in [
        ("<h2><pre>*a*\n&lt;b></pre></h2>", "## `*a* <b>`\n"),
        (
            "<a href=\"/u\"><pre>a\n`b`</pre></a>",
            "[`` a `b` ``](/u)\n",
        ),
        ("<b>a<pre>&lt;b></pre></b>", "**a `<b>`**\n"),
        ("a<span><pre>b</pre></span>c", "a\n\n```\nb\n```\n\nc\n"),
        ("a<span>\n b\n</span>c", "a b c\n"),
        ("<pre class=\"language-`x\">a</pre>", "```\na\n```\n"),
        ("<pre><button>*a*</button></pre>b", "b\n"),
        (
            "<span class=\"math math-inline\">a &lt;b &lt; c</span>",
            "$a < b < c$\n",
        ),
        (
            "<span class=\"math math-inline\">[a](b)</span>",
            "$[a] (b)$\n",
        ),
    ] {
        assert_eq!(htmd(html, &options), expected);
    }
    // Indented text at the start or the end of a list item is a paragraph.
    for (html, expected) in [
        ("<ul><li><pre>a</pre></li></ul>", "- ```\n  a\n  ```\n"),
        ("<ul><li>a<pre>b</pre></li></ul>", "- a\n\n      b\n"),
        (
            "<div><ol><li>a</li>\n</ol>\n</div> <pre>b</pre><p>c</p><pre>d</pre>",
            "1. a\n\n```\nb\n```\n\nc\n\n    d\n",
        ),
    ] {
        assert_eq!(htmd(html, &indented), expected);
    }
}

#[test]
fn text_stays_out_of_the_html() {
    let options = HtmlToMarkdownOptions::default();
    let mdream = |html: &str| to_markdown(html, HtmlEngine::Mdream, &options).unwrap();
    let gfm = MarkdownOptions::gfm();
    let image = "<img alt=\"&lt;b x_y=1>\" src=\"/u\">";
    for (html, expected) in [
        // The backslash of `\<` has no meaning in an HTML block.
        (
            format!("<details>{image}</details>"),
            "<details>![&lt;b x_y=1>](/u)</details>\n",
        ),
        (
            format!("<dl><dt>T</dt><dd>{image}</dd></dl>"),
            "<dl><dt>T</dt>\n<dd>![&lt;b x_y=1>](/u)</dd>\n</dl>\n",
        ),
        ("<sup><br>&lt;b></sup>".into(), "<sup>  \n&lt;b></sup>\n"),
        // No code is code there either.
        (
            "<sup><br><code>&lt;b></code></sup>".into(),
            "<sup>  \n`&lt;b>`</sup>\n",
        ),
        ("<td><hr>&lt;b></td>".into(), "<hr>&lt;b>\n"),
        // Python-Markdown doesn't know it anywhere.
        (
            format!("<p>{image} &lt;b> <code>&lt;b></code> 1 &lt; 2 &lt;3</p>"),
            "![&lt;b x_y=1>](/u) &lt;b> `<b>` 1 < 2 <3\n",
        ),
        // Bare URLs that become links go up to the next space or `<`.
        (
            "<p>https://e.org&lt;b> https://e.org<code>&lt;b></code> <code>&lt;b></code></p>"
                .into(),
            "https://e.org&lt;b> https://e.org `<b>` `<b>`\n",
        ),
        (
            "<p><a href=\"https://e.org\">a</a>、<code>&lt;b></code></p>".into(),
            "[a](https://e.org)、`<b>`\n",
        ),
        ("<pre>a\\&lt;b></pre>".into(), "```\na\\<b>\n```\n"),
        (
            "<details><p>a &lt;b></p><pre>&lt;b></pre>\
             <p><a href=\"/a_b?c&amp;d\" title=\"&lt;\">e</a></p></details>"
                .into(),
            "<details>\n\na &lt;b&gt;\n\n```\n<b>\n```\n\n\
             <a href=\"/a_b?c&amp;d\" title=\"&lt;\">e</a>\n\n</details>\n",
        ),
    ] {
        let markdown = mdream(&html);
        assert_eq!(markdown, expected);
        let page = mkconvert::convert_page(&html, HtmlEngine::Mdream, &options).unwrap();
        assert_eq!(page.markdown, markdown);
        for engine in MarkdownEngine::ALL {
            let html = render(&markdown, *engine, &gfm).html;
            assert!(!html.contains("<b"), "{engine}: {html}");
        }
    }
    // At a blank line, the HTML would end in the middle of the tag, and at the next `"` its title.
    let link = "<a href=\"/a\" title=\"b\n\n- c\">d</a><a href=\"/ e=1 \">f</a>";
    let markdown = mdream(&format!("<dl><dd>{link}</dd></dl>"));
    let links = "<a href=\"/a\" title=\"b&#10;&#10;- c\">d</a><a href=\"/ e=1\">f</a>";
    assert_eq!(markdown, format!("<dl><dd>{links}</dd>\n</dl>\n"));
    let quoted = mdream(&format!(
        "<blockquote><dl><dd>{link}</dd></dl></blockquote>"
    ));
    assert_eq!(quoted, format!("> <dl><dd>{links}</dd>\n> </dl>\n"));
    // Without the first rule, the code would start after the second one.
    let markdown = mdream("<hr><pre>a\n---\n&lt;b></pre>");
    assert_eq!(markdown, "***\n\n```\na\n---\n<b>\n```\n");
    assert_eq!(mdream("<hr>a"), "---\n\na\n");
    // htmd has a few such cases, too.
    let html = "<table><code>~~~<table><code>&lt;b>";
    assert!(!htmd(html, &options).contains("<b>"));
    let mut faithful = options.clone();
    faithful.htmd.translation_mode = TranslationMode::Faithful;
    let html = format!("<details>{image}</details>");
    let markdown = to_markdown(&html, HtmlEngine::Mdream, &faithful).unwrap();
    assert_eq!(markdown, mdream(&html));
    // The other way round: Markdown is read in the middle of a line.
    let markdown =
        mdream("a<dt>[b](javascript:c) [d](/e)</dt><p><a href=\"javascript:f\">g</a></p>");
    assert!(
        markdown.contains("&#91;b](javascript:c) [d](/e)"),
        "{markdown}"
    );
    assert!(markdown.contains("[g](javascript:f)"), "{markdown}");
}

/// Tags of the page's text that have the name of one that mdream writes itself.
#[test]
fn known_tags_of_text_stay_text() {
    let options = HtmlToMarkdownOptions::default();
    let link = "&lt;a href=&quot;https://e.org&quot;>";
    let image = format!("<img alt=\"&lt;h1>{link}\n&lt;h1>\" src=\"/u\">");
    for (html, expected) in [
        (
            image.clone(),
            "![&lt;h1>&lt;a href=\"https://e.org\">\n&lt;h1>](/u)\n",
        ),
        (
            format!("<details>{image}</details>"),
            "<details>![&lt;h1>&lt;a href=\"https://e.org\">\n&lt;h1>](/u)</details>\n",
        ),
        // The backslash is one of the page.
        (
            "<details>C:\\<br>a</details>".into(),
            "<details>C:\\<br>a</details>\n",
        ),
    ] {
        let markdown = to_markdown(&html, HtmlEngine::Mdream, &options).unwrap();
        assert_eq!(markdown, expected);
    }
}

/// `&#13;` is a line end for some parsers, and the next line has no `> ` then.
#[test]
fn a_carriage_return_is_no_line_end() {
    let options = HtmlToMarkdownOptions::default();
    let html = "<blockquote><pre>a&#13;&lt;b>\r\nc&#13;&#10;d</pre></blockquote>";
    for engine in HtmlEngine::ALL {
        let markdown = to_markdown(html, *engine, &options).unwrap();
        assert!(!markdown.contains('\r'), "{markdown:?}");
        for engine in MarkdownEngine::ALL {
            let html = render(&markdown, *engine, &MarkdownOptions::default()).html;
            assert!(!html.contains("<b>"), "{engine}: {html}");
        }
    }
}

/// Each level writes its `> ` again in front of every line.
#[test]
fn deep_quotes_and_lists_stay_small() {
    let options = HtmlToMarkdownOptions::default();
    for (open, close) in [
        ("<blockquote>", "</blockquote>"),
        ("<ul><li>", "</li></ul>"),
        ("<ol><li>", "</li></ol>"),
    ] {
        let nested = |depth: usize| {
            let html = format!("{}a<p>b</p>{}", open.repeat(depth), close.repeat(depth));
            htmd(&html, &options)
        };
        assert!(nested(200).len() < nested(50).len() * 2, "{open}");
        assert!(nested(200).contains("a\n"), "{open}");
        assert!(nested(200).ends_with("b\n"), "{open}");
    }
    let quotes = htmd(
        &"<blockquote>".repeat(50).replace("quote>", "quote>a"),
        &options,
    );
    assert!(quotes.contains(&format!("{}a\n", "> ".repeat(50))));
}

#[test]
fn cells_know_their_column() {
    let source = "| a | b |\n|---|--:|\n| c | d |\n| e |\n";
    let options = MarkdownOptions::gfm();
    for engine in MarkdownEngine::ALL {
        let aligned: Vec<_> = events(source, *engine, &options)
            .into_iter()
            .filter_map(|(event, _)| match event {
                Event::Start(Tag::TableCell { align, .. }) => Some(align.is_some()),
                _ => None,
            })
            .collect();
        assert_eq!(aligned, [false, true].repeat(3), "{engine}");
    }
}
