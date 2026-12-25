//! The pulldown-cmark engine.

use std::ops::Range;

use pulldown_cmark::{
    Alignment as CmarkAlignment, BlockQuoteKind, CodeBlockKind, CowStr, Event as Cmark, LinkType,
    Options, Parser, Tag as CmarkTag, TagEnd,
};

use super::collapse;
use crate::event::{CharOffsets, Events};
use crate::slug::SlugRegistry;
use crate::{Alignment, Event, Heading, MarkdownOptions, Span, Tag};

type Ranged<'a> = (Cmark<'a>, Range<usize>);

fn flags(o: &MarkdownOptions) -> Options {
    let mut flags = Options::empty();
    for (flag, enabled) in [
        (Options::ENABLE_TABLES, o.tables),
        (Options::ENABLE_STRIKETHROUGH, o.strikethrough),
        (Options::ENABLE_TASKLISTS, o.task_lists),
        (Options::ENABLE_FOOTNOTES, o.footnotes),
        (Options::ENABLE_GFM, o.alerts),
        (Options::ENABLE_MATH, o.math),
        (Options::ENABLE_DEFINITION_LIST, o.definition_lists),
        (Options::ENABLE_SMART_PUNCTUATION, o.smart_punctuation),
        (Options::ENABLE_HEADING_ATTRIBUTES, o.heading_attributes),
        (Options::ENABLE_SUPERSCRIPT, o.superscript),
        (Options::ENABLE_SUBSCRIPT, o.subscript),
        (Options::ENABLE_WIKILINKS, o.wikilinks),
    ] {
        flags.set(flag, enabled);
    }
    flags
}

/// pulldown-cmark's events with the options it has no flag for applied.
fn parse<'a>(text: &'a str, o: &MarkdownOptions) -> (Vec<Ranged<'a>>, Vec<Heading>) {
    let parser = Parser::new_ext(text, flags(o)).into_offset_iter();
    let mut events: Vec<Ranged<'a>> = parser
        .map(|(event, range)| (adapt(event, o), range))
        .collect();
    let mut registry = SlugRegistry::new(&o.heading_id_prefix);
    if o.heading_ids {
        // First, so that no automatic id takes one of them.
        for (event, _) in &events {
            if let Cmark::Start(CmarkTag::Heading { id: Some(id), .. }) = event {
                registry.explicit(id);
            }
        }
    }
    let mut headings = Vec::new();
    let mut start = None;
    for index in 0..events.len() {
        match &events[index].0 {
            Cmark::Start(CmarkTag::Heading { .. }) => start = Some(index),
            Cmark::End(TagEnd::Heading(_)) => {
                let Some(start) = start.take() else { continue };
                let heading_text = heading_text(&events[start + 1..index]);
                let Cmark::Start(CmarkTag::Heading { level, id, .. }) = &mut events[start].0 else {
                    continue;
                };
                if o.heading_ids {
                    let new = match id.as_deref() {
                        Some(explicit) => registry.explicit(explicit),
                        None => registry.slug(&heading_text),
                    };
                    *id = Some(CowStr::from(new));
                }
                headings.push(Heading {
                    level: *level as u8,
                    text: heading_text,
                    id: id.as_deref().map(str::to_owned),
                });
            }
            _ => {}
        }
    }
    (events, headings)
}

fn adapt<'a>(event: Cmark<'a>, o: &MarkdownOptions) -> Cmark<'a> {
    match event {
        Cmark::SoftBreak if o.hard_breaks => Cmark::HardBreak,
        Cmark::Html(html) | Cmark::InlineHtml(html) if !o.raw_html => Cmark::Text(html),
        Cmark::Start(CmarkTag::Heading {
            level, id, classes, ..
        }) => Cmark::Start(CmarkTag::Heading {
            level,
            id,
            classes,
            attrs: Vec::new(), // only id and classes, as with comrak
        }),
        Cmark::Start(CmarkTag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) if !o.raw_html && comrak::html::dangerous_url(&dest_url) => {
            Cmark::Start(CmarkTag::Link {
                link_type,
                dest_url: CowStr::Borrowed(""),
                title,
                id,
            })
        }
        Cmark::Start(CmarkTag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) if !o.raw_html && comrak::html::dangerous_url(&dest_url) => {
            Cmark::Start(CmarkTag::Image {
                link_type,
                dest_url: CowStr::Borrowed(""),
                title,
                id,
            })
        }
        other => other,
    }
}

fn heading_text(events: &[Ranged<'_>]) -> String {
    let mut text = String::new();
    let mut images = 0;
    for (event, _) in events {
        match event {
            Cmark::Start(CmarkTag::Image { .. }) => images += 1,
            Cmark::End(TagEnd::Image) => images -= 1,
            _ if images > 0 => {}
            Cmark::Text(part)
            | Cmark::Code(part)
            | Cmark::InlineMath(part)
            | Cmark::DisplayMath(part) => text.push_str(part),
            Cmark::SoftBreak | Cmark::HardBreak => text.push(' '),
            _ => {}
        }
    }
    collapse(&text)
}

pub(super) fn render(text: &str, o: &MarkdownOptions) -> (String, Vec<Heading>) {
    let (events, headings) = parse(text, o);
    let mut html = String::with_capacity(text.len() * 3 / 2);
    pulldown_cmark::html::push_html(&mut html, events.into_iter().map(|(event, _)| event));
    (html, headings)
}

pub(super) fn events(text: &str, o: &MarkdownOptions) -> Events {
    let offsets = CharOffsets::new(text);
    let mut converter = Converter {
        raw_html: o.raw_html,
        ..Converter::default()
    };
    for (event, mut range) in parse(text, o).0 {
        // pulldown-cmark leaves the `[]` out of the range of `[text][]`.
        if let Cmark::Start(CmarkTag::Link { link_type, .. } | CmarkTag::Image { link_type, .. }) =
            &event
            && *link_type == LinkType::Collapsed
            && text[range.end..].starts_with("[]")
        {
            range.end += 2;
        }
        let span = Span {
            start: offsets.get(text, range.start),
            end: offsets.get(text, range.end),
        };
        converter.event(event, span);
    }
    converter.events
}

#[derive(Default)]
struct Converter {
    events: Events,
    /// Open containers.
    stack: Vec<(Tag, Span)>,
    /// The code block being read.
    code: Option<(String, String)>,
    /// The HTML block being read, if it isn't shown as text.
    html: Option<String>,
    raw_html: bool,
    /// The table being read: column alignments, the next column, the span of its body.
    alignments: Vec<Option<Alignment>>,
    column: usize,
    in_head: bool,
    body: Option<Span>,
}

impl Converter {
    fn event(&mut self, event: Cmark<'_>, mut span: Span) {
        // Now and then an item ends one line end after its list.
        if let Some((_, parent)) = self.stack.last() {
            span.end = span.end.min(parent.end).max(span.start);
        }
        let event = match event {
            Cmark::Text(text) => {
                if let Some((code, _)) = &mut self.code {
                    code.push_str(&text);
                    return;
                }
                // The indentation of the first line of an HTML block.
                if let Some(html) = &mut self.html {
                    html.push_str(&text);
                    return;
                }
                Event::Text(text.into_string())
            }
            Cmark::Code(code) => Event::Code(code.into_string()),
            Cmark::InlineMath(text) => Event::Math {
                text: text.into_string(),
                display: false,
            },
            Cmark::DisplayMath(text) => Event::Math {
                text: text.into_string(),
                display: true,
            },
            Cmark::Html(html) => {
                // The lines of an HTML block.
                self.html.get_or_insert_default().push_str(&html);
                return;
            }
            Cmark::InlineHtml(html) => Event::Html {
                html: html.into_string(),
                block: false,
            },
            Cmark::FootnoteReference(label) => Event::FootnoteReference {
                label: label.into_string(),
            },
            Cmark::SoftBreak => Event::SoftBreak,
            Cmark::HardBreak => Event::HardBreak,
            Cmark::Rule => Event::ThematicBreak,
            Cmark::TaskListMarker(checked) => Event::TaskListMarker { checked },
            Cmark::Start(tag) => return self.start(tag, span),
            Cmark::End(tag) => return self.end(tag, span),
        };
        self.events.push(event, span);
    }

    fn open(&mut self, tag: Tag, span: Span) {
        self.events.push(Event::Start(tag.clone()), span);
        self.stack.push((tag, span));
    }

    fn close(&mut self) {
        if let Some((tag, span)) = self.stack.pop() {
            self.events.push(Event::End(tag), span);
        }
    }

    fn start(&mut self, tag: CmarkTag<'_>, span: Span) {
        let tag = match tag {
            CmarkTag::MetadataBlock(_) => return,
            CmarkTag::HtmlBlock => {
                self.html = self.raw_html.then(String::new);
                return;
            }
            CmarkTag::CodeBlock(kind) => {
                let info = match kind {
                    CodeBlockKind::Fenced(info) => info.trim().to_owned(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((String::new(), info));
                return;
            }
            CmarkTag::Paragraph => Tag::Paragraph,
            CmarkTag::Heading { level, id, .. } => Tag::Heading {
                level: level as u8,
                id: id.map(CowStr::into_string),
            },
            CmarkTag::BlockQuote(None) => Tag::BlockQuote,
            CmarkTag::BlockQuote(Some(kind)) => Tag::Alert {
                kind: match kind {
                    BlockQuoteKind::Note => "note",
                    BlockQuoteKind::Tip => "tip",
                    BlockQuoteKind::Important => "important",
                    BlockQuoteKind::Warning => "warning",
                    BlockQuoteKind::Caution => "caution",
                }
                .to_owned(),
                title: None,
            },
            CmarkTag::List(start) => Tag::List {
                ordered: start.is_some(),
                start: start.unwrap_or(1),
            },
            CmarkTag::Item => Tag::ListItem,
            CmarkTag::Emphasis => Tag::Emphasis,
            CmarkTag::Strong => Tag::Strong,
            CmarkTag::Strikethrough => Tag::Strikethrough,
            CmarkTag::Superscript => Tag::Superscript,
            CmarkTag::Subscript => Tag::Subscript,
            CmarkTag::Link {
                link_type,
                dest_url,
                title,
                ..
            } => Tag::Link {
                url: match link_type {
                    LinkType::Email => format!("mailto:{dest_url}"),
                    _ => dest_url.into_string(),
                },
                title: title.into_string(),
            },
            CmarkTag::Image {
                dest_url, title, ..
            } => Tag::Image {
                url: dest_url.into_string(),
                title: title.into_string(),
            },
            CmarkTag::FootnoteDefinition(label) => Tag::FootnoteDefinition {
                label: label.into_string(),
            },
            CmarkTag::DefinitionList => Tag::DefinitionList,
            CmarkTag::DefinitionListTitle => Tag::DefinitionTerm,
            CmarkTag::DefinitionListDefinition => Tag::DefinitionDescription,
            CmarkTag::Table(alignments) => {
                self.alignments = alignments.into_iter().map(alignment).collect();
                Tag::Table {
                    alignments: self.alignments.clone(),
                }
            }
            CmarkTag::TableHead => {
                self.in_head = true;
                self.column = 0;
                self.open(Tag::TableHead, span);
                Tag::TableRow
            }
            CmarkTag::TableRow => {
                self.column = 0;
                if self.body.is_none() {
                    let end = self.stack.last().map_or(span.end, |(_, table)| table.end);
                    let body = Span {
                        start: span.start,
                        end,
                    };
                    self.body = Some(body);
                    self.open(Tag::TableBody, body);
                }
                Tag::TableRow
            }
            CmarkTag::TableCell => {
                let align = self.alignments.get(self.column).copied().flatten();
                self.column += 1;
                Tag::TableCell {
                    header: self.in_head,
                    align,
                }
            }
        };
        self.open(tag, span);
    }

    fn end(&mut self, tag: TagEnd, span: Span) {
        match tag {
            TagEnd::MetadataBlock(_) => {}
            TagEnd::HtmlBlock => {
                if let Some(html) = self.html.take() {
                    self.events.push(Event::Html { html, block: true }, span);
                }
            }
            TagEnd::CodeBlock => {
                if let Some((code, info)) = self.code.take() {
                    self.events.push(Event::CodeBlock { code, info }, span);
                }
            }
            TagEnd::TableHead => {
                self.in_head = false;
                self.close();
                self.close();
            }
            TagEnd::Table => {
                if self.body.take().is_some() {
                    self.close();
                }
                self.close();
            }
            _ => self.close(),
        }
    }
}

fn alignment(alignment: CmarkAlignment) -> Option<Alignment> {
    match alignment {
        CmarkAlignment::None => None,
        CmarkAlignment::Left => Some(Alignment::Left),
        CmarkAlignment::Center => Some(Alignment::Center),
        CmarkAlignment::Right => Some(Alignment::Right),
    }
}
