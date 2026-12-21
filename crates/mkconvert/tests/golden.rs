//! Compares with what mkconvert 3.x produced (recorded with `scripts/record_golden.py` of commit 8445aaf).
//!
//! The intended differences (`docs/migration-4.md`) are applied to the old output first.

use std::fmt::Write as _;

use mkconvert::{
    Alignment, Event, FormatOptions, HtmlEngine, HtmlToMarkdownOptions, MarkdownEngine,
    MarkdownOptions, Tag, events, format_markdown, render, to_markdown,
};
use serde_json::{Value, json};

fn records(json: &str) -> Vec<Value> {
    let data: Value = serde_json::from_str(json).unwrap();
    data["records"].as_array().unwrap().clone()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

/// All differences at once, to see what changed.
fn report(differences: &[(String, String, String)]) {
    let mut message = String::new();
    for (name, old, new) in differences {
        write!(message, "\n=== {name}\n--- 3.x\n{old}\n--- now\n{new}\n").unwrap();
    }
    assert!(differences.is_empty(), "{message}");
}

/// comrak's headings had a link to themselves.
fn without_anchors(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(end) = rest.find(" class=\"anchor\"></a>") {
        let start = rest[..end].rfind("<a href=").unwrap();
        out.push_str(&rest[..start]);
        rest = &rest[end + " class=\"anchor\"></a>".len()..];
    }
    out + rest
}

/// `{#own}` was replaced by the heading's slug.
fn explicit_id(old: &str, options: &MarkdownOptions) -> String {
    if options.heading_attributes {
        old.replace("\"über-uns\"", "\"own\"")
    } else {
        old.to_owned()
    }
}

#[test]
fn html_is_the_same() {
    let mut differences = Vec::new();
    for record in records(include_str!("golden/markdown.json")) {
        let engine: MarkdownEngine = text(&record["engine"]).parse().unwrap();
        let options: MarkdownOptions = serde_json::from_value(record["options"].clone()).unwrap();
        let name = format!("{engine} {}", text(&record["case"]));
        let document = render(text(&record["source"]), engine, &options);
        let old = explicit_id(&without_anchors(text(&record["html"])), &options);
        if old != document.html {
            differences.push((name.clone(), old, document.html.clone()));
        }
        assert_eq!(
            document.front_matter.as_deref(),
            record["front_matter"].as_str(),
            "{name}"
        );
        let headings: Vec<_> = document
            .headings
            .iter()
            .map(|h| json!([h.level, h.text, h.id]))
            .collect();
        let old = explicit_id(&record["headings"].to_string(), &options);
        let new = json!(headings).to_string();
        if old != new {
            differences.push((format!("{name} headings"), old, new));
        }
    }
    report(&differences);
}

/// `[kind, data, source]` per event: neighbouring texts joined, the source without the line ends
/// and blank lines around it (engines differ in whether a block includes them).
fn comparable(events: &[Value], source: &str) -> Vec<String> {
    let chars: Vec<char> = source.chars().collect();
    let mut joined: Vec<(Value, Value, usize, usize)> = Vec::new();
    for event in events {
        let offset = |i: usize| usize::try_from(event[2][i].as_u64().unwrap()).unwrap();
        if event[0] == "Text"
            && let Some((kind, data, _, end)) = joined.last_mut()
            && kind == "Text"
        {
            data["text"] = json!(format!(
                "{}{}",
                text(&data["text"]),
                text(&event[1]["text"])
            ));
            *end = offset(1);
            continue;
        }
        joined.push((event[0].clone(), event[1].clone(), offset(0), offset(1)));
    }
    joined
        .into_iter()
        .map(|(kind, data, start, end)| {
            let source: String = chars[start..end].iter().collect();
            // pulldown-cmark's definition lists include the block after them.
            let source = if data[0] == "DefinitionList" {
                ""
            } else {
                source.trim()
            };
            json!([kind, data, source]).to_string()
        })
        .collect()
}

#[test]
fn events_are_the_same() {
    let mut differences = Vec::new();
    for record in records(include_str!("golden/markdown.json")) {
        let Some(old) = record["events"].as_array() else {
            continue;
        };
        let source = text(&record["source"]);
        let options: MarkdownOptions = serde_json::from_value(record["options"].clone()).unwrap();
        for engine in MarkdownEngine::ALL {
            let options = MarkdownOptions {
                // The source has `a^2^`: superscript for comrak only.
                superscript: options.superscript
                    && !(*engine == MarkdownEngine::Comrak && source.contains("a^2^")),
                ..options.clone()
            };
            let new: Vec<Value> = events(source, *engine, &options)
                .into_iter()
                .map(|(event, span)| {
                    let (kind, data) = event_json(&event);
                    json!([kind, data, [span.start, span.end]])
                })
                .collect();
            let old: Vec<_> = comparable(old, source)
                .iter()
                .map(|line| explicit_id(line, &options))
                .collect();
            let new = comparable(&new, source);
            if old != new {
                let only = |a: &[String], b: &[String]| {
                    let lines: Vec<_> = a.iter().filter(|x| !b.contains(x)).cloned().collect();
                    lines.join("\n")
                };
                let name = format!("{engine} {}", text(&record["case"]));
                differences.push((name, only(&old, &new), only(&new, &old)));
            }
        }
    }
    report(&differences);
}

fn event_json(event: &Event) -> (&'static str, Value) {
    match event {
        Event::Start(tag) => ("Start", tag_json(tag)),
        Event::End(tag) => ("End", tag_json(tag)),
        Event::Text(text) => ("Text", json!({ "text": text })),
        Event::Code(text) => ("Code", json!({ "text": text })),
        Event::CodeBlock { code, info } => ("CodeBlock", json!({ "code": code, "info": info })),
        Event::SoftBreak => ("SoftBreak", json!({})),
        Event::HardBreak => ("HardBreak", json!({})),
        Event::ThematicBreak => ("ThematicBreak", json!({})),
        Event::Html { html, block } => ("Html", json!({ "html": html, "block": block })),
        Event::TaskListMarker { checked } => ("TaskListMarker", json!({ "checked": checked })),
        Event::Math { text, display } => ("Math", json!({ "text": text, "display": display })),
        Event::FootnoteReference { label } => ("FootnoteReference", json!({ "label": label })),
    }
}

fn tag_json(tag: &Tag) -> Value {
    let align = |a: &Option<Alignment>| match a {
        None => Value::Null,
        Some(a) => json!(format!("{a:?}").to_lowercase()),
    };
    match tag {
        Tag::Heading { level, id } => json!(["Heading", { "level": level, "id": id }]),
        Tag::Alert { kind, title: None } => json!(["Alert", { "kind": kind }]),
        Tag::List { ordered, start } => json!(["List", { "ordered": ordered, "start": start }]),
        Tag::Link { url, title } => json!(["Link", { "url": url, "title": title }]),
        Tag::Image { url, title } => json!(["Image", { "url": url, "title": title }]),
        Tag::Table { alignments } => {
            let alignments: Vec<_> = alignments.iter().map(align).collect();
            json!(["Table", { "alignments": alignments }])
        }
        Tag::TableCell { header, align: a } => {
            json!(["TableCell", { "header": header, "align": align(a) }])
        }
        Tag::FootnoteDefinition { label } => json!(["FootnoteDefinition", { "label": label }]),
        plain => json!([format!("{plain:?}"), {}]),
    }
}

#[test]
fn htmd_is_the_same() {
    let mut differences = Vec::new();
    for record in records(include_str!("golden/html_to_markdown.json")) {
        let options: HtmlToMarkdownOptions =
            serde_json::from_value(record["options"].clone()).unwrap();
        let new = to_markdown(text(&record["source"]), HtmlEngine::Htmd, &options).unwrap();
        let old = text(&record["markdown"]);
        if old != new.trim_end_matches('\n') {
            differences.push((text(&record["case"]).to_owned(), old.to_owned(), new));
        }
    }
    report(&differences);
}

#[test]
fn formatting_is_the_same() {
    let options = MarkdownOptions {
        footnotes: true,
        alerts: true,
        math: true,
        ..MarkdownOptions::gfm()
    };
    let mut differences = Vec::new();
    for record in records(include_str!("golden/format.json")) {
        let new = format_markdown(text(&record["source"]), &options, FormatOptions::default());
        // comrak now writes display math on one line.
        let old = text(&record["markdown"]).replace("$$\ny = 2\n$$", "$$ y = 2 $$");
        if old != new {
            differences.push(("format".to_owned(), old, new));
        }
    }
    report(&differences);
}
