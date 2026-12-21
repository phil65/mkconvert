//! What mkconvert promises on top of the engines.

use mkconvert::{
    Error, Event, FormatOptions, HtmlEngine, HtmlToMarkdownOptions, MarkdownEngine,
    MarkdownOptions, Tag, events, format_markdown, render, to_markdown,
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
