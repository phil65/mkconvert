//! The comrak engine.

use std::fmt::Write as _;

use comrak::html::ChildRendering;
use comrak::nodes::{Attributes, NodeValue, Sourcepos, TableAlignment};
use comrak::{Arena, Node, Options, arena_tree::NodeEdge, create_formatter, parse_document};

use super::collapse;
use crate::event::{CharOffsets, Events};
use crate::slug::SlugRegistry;
use crate::{Alignment, Event, Heading, MarkdownOptions, Span, Tag};

pub(crate) fn options(o: &MarkdownOptions) -> Options<'static> {
    let mut options = Options::default();
    let ext = &mut options.extension;
    ext.table = o.tables;
    ext.strikethrough = o.strikethrough;
    ext.autolink = o.autolinks;
    ext.tasklist = o.task_lists;
    ext.footnotes = o.footnotes;
    ext.alerts = o.alerts;
    ext.math_dollars = o.math;
    ext.description_lists = o.definition_lists;
    ext.superscript = o.superscript;
    ext.subscript = o.subscript;
    ext.highlight = o.mark;
    ext.header_attributes = o.heading_attributes;
    ext.wikilinks_title_after_pipe = o.wikilinks;
    ext.underline = o.comrak.underline;
    ext.spoiler = o.comrak.spoiler;
    ext.greentext = o.comrak.greentext;
    ext.multiline_block_quotes = o.comrak.multiline_block_quotes;
    ext.math_code = o.comrak.math_code;
    let parse = &mut options.parse;
    parse.smart = o.smart_punctuation;
    parse.relaxed_autolinks = o.comrak.relaxed_autolinks;
    parse.relaxed_tasklist_matching = o.comrak.relaxed_task_lists;
    parse
        .default_info_string
        .clone_from(&o.comrak.default_info_string);
    let render = &mut options.render;
    render.hardbreaks = o.hard_breaks;
    render.r#unsafe = o.raw_html;
    render.escape = !o.raw_html;
    render.github_pre_lang = o.comrak.github_pre_lang;
    render.full_info_string = o.comrak.full_info_string;
    render.sourcepos = o.comrak.sourcepos;
    options
}

// Headings with the ids from the tree. comrak writes attributes only if raw HTML is allowed, and
// its own `header_id_prefix` adds a link to every heading.
create_formatter!(HeadingFormatter, {
    NodeValue::Heading(ref heading) => |context, node, entering| {
        if entering {
            context.cr()?;
            write!(context, "<h{}", heading.level)?;
            let data = node.data();
            if let Some(attributes) = &data.attrs {
                if let Some(id) = &attributes.id {
                    context.write_str(" id=\"")?;
                    context.escape(id)?;
                    context.write_str("\"")?;
                }
                if !attributes.classes.is_empty() {
                    context.write_str(" class=\"")?;
                    context.escape(&attributes.classes.join(" "))?;
                    context.write_str("\"")?;
                }
            }
            if context.options.render.sourcepos {
                write!(context, " data-sourcepos=\"{}\"", data.sourcepos)?;
            }
            context.write_str(">")?;
        } else {
            writeln!(context, "</h{}>", heading.level)?;
        }
        return Ok(ChildRendering::HTML);
    },
});

/// `lines_before` is the number of lines before `text` in the document, for `data-sourcepos`.
pub(super) fn render(
    text: &str,
    o: &MarkdownOptions,
    lines_before: usize,
) -> (String, Vec<Heading>) {
    let options = options(o);
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options);
    let headings = assign_ids(root, o);
    if options.render.sourcepos && lines_before > 0 {
        for node in root.descendants() {
            let position = &mut node.data_mut().sourcepos;
            // Line 0: no position.
            if position.start.line > 0 {
                position.start.line += lines_before;
                position.end.line += lines_before;
            }
        }
    }
    let mut html = String::with_capacity(text.len() * 3 / 2);
    HeadingFormatter::format_document(root, &options, &mut html)
        .expect("writing to a String does not fail");
    (html, headings)
}

/// Set the final id of every heading in the tree.
fn assign_ids<'a>(root: Node<'a>, o: &MarkdownOptions) -> Vec<Heading> {
    let mut registry = SlugRegistry::new(&o.heading_id_prefix);
    let mut headings = Vec::new();
    for node in root.descendants() {
        let NodeValue::Heading(heading) = &node.data().value else {
            continue;
        };
        let level = heading.level;
        let text = heading_text(node, o);
        headings.push((
            node,
            Heading {
                level,
                text,
                id: None,
            },
        ));
    }
    if o.heading_ids {
        // First, so that no automatic id takes one of them.
        for (node, _) in &headings {
            if let Some(id) = node.data().attrs.as_ref().and_then(|a| a.id.as_deref()) {
                registry.explicit(id);
            }
        }
    }
    for (node, heading) in &mut headings {
        let mut data = node.data_mut();
        let explicit = data.attrs.as_ref().and_then(|a| a.id.clone());
        heading.id = match explicit {
            Some(id) if o.heading_ids => Some(registry.explicit(&id)),
            None if o.heading_ids => Some(registry.slug(&heading.text)),
            explicit => explicit,
        };
        if heading.id.is_some() {
            let attributes = data.attrs.get_or_insert_with(Box::<Attributes>::default);
            attributes.id.clone_from(&heading.id);
        }
    }
    headings.into_iter().map(|(_, heading)| heading).collect()
}

fn heading_text<'a>(heading: Node<'a>, o: &MarkdownOptions) -> String {
    let mut text = String::new();
    let mut images = 0;
    for edge in heading.traverse() {
        match edge {
            NodeEdge::Start(node) => match &node.data().value {
                NodeValue::Image(_) => images += 1,
                _ if images > 0 => {}
                NodeValue::Text(part) => text.push_str(part),
                NodeValue::Code(code) => text.push_str(&code.literal),
                NodeValue::Math(math) => text.push_str(&math.literal),
                NodeValue::HtmlInline(html) if !o.raw_html => text.push_str(html),
                NodeValue::EscapedTag(delimiter) => text.push_str(delimiter),
                NodeValue::SoftBreak | NodeValue::LineBreak => text.push(' '),
                _ => {}
            },
            NodeEdge::End(node) => match &node.data().value {
                NodeValue::Image(_) => images -= 1,
                NodeValue::EscapedTag(delimiter) if images == 0 => text.push_str(delimiter),
                _ => {}
            },
        }
    }
    collapse(&text)
}

pub(super) fn events(text: &str, o: &MarkdownOptions) -> Events {
    let options = options(o);
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options);
    assign_ids(root, o);
    let lines = Lines::new(text);
    let mut events = Events::default();
    // Whether the body of the innermost table has started (tables don't nest) and its span.
    let mut body: Option<Span> = None;
    // The number of the cell in its row.
    let mut column = 0;
    // The checkbox of the item just started: it goes into the item's first paragraph, if any.
    let mut checkbox: Option<(Event, Span)> = None;
    for edge in root.traverse() {
        let (node, entering) = match edge {
            NodeEdge::Start(node) => (node, true),
            NodeEdge::End(node) => (node, false),
        };
        let data = node.data();
        let span = lines.span(data.sourcepos);
        // Leaves: once, when entering.
        if let Some(event) = leaf(&data.value, o) {
            if entering {
                if let Some((marker, span)) = checkbox.take() {
                    events.push(marker, span);
                }
                events.push(event, span);
            }
            continue;
        }
        if matches!(data.value, NodeValue::Paragraph) && in_tight_item(node) {
            continue;
        }
        if let NodeValue::EscapedTag(delimiter) = &data.value {
            // Delimiters that turned out to mean nothing, around their content.
            let len = delimiter.chars().count();
            let place = if entering {
                Span {
                    start: span.start,
                    end: (span.start + len).min(span.end),
                }
            } else {
                Span {
                    start: span.end.saturating_sub(len).max(span.start),
                    end: span.end,
                }
            };
            if let Some((marker, span)) = checkbox.take() {
                events.push(marker, span);
            }
            events.push(Event::Text(delimiter.to_string()), place);
            continue;
        }
        let Some(tag) = tag(node, &data.value, column, o) else {
            continue;
        };
        match &data.value {
            NodeValue::TableRow(_) => column = 0,
            NodeValue::TableCell if !entering => column += 1,
            _ => {}
        }
        let is_paragraph = tag == Tag::Paragraph;
        if (!entering || !is_paragraph)
            && let Some((marker, span)) = checkbox.take()
        {
            events.push(marker, span);
        }
        if entering {
            if let NodeValue::TableRow(row) = &data.value {
                if row.header {
                    events.push(Event::Start(Tag::TableHead), span);
                } else if body.is_none() {
                    let table = node
                        .parent()
                        .map_or(span, |t| lines.span(t.data().sourcepos));
                    let body_span = Span {
                        start: span.start,
                        end: table.end.max(span.end),
                    };
                    body = Some(body_span);
                    events.push(Event::Start(Tag::TableBody), body_span);
                }
            }
            events.push(Event::Start(tag), span);
            if let NodeValue::TaskItem(item) = &data.value {
                let checked = item.symbol.is_some();
                // comrak has the position of the character in the brackets.
                let symbol = lines.span(item.symbol_sourcepos);
                let marker = Span {
                    start: symbol.start.saturating_sub(1),
                    end: symbol.end + 1,
                };
                checkbox = Some((Event::TaskListMarker { checked }, marker));
            } else if let Some((marker, span)) = checkbox.take() {
                events.push(marker, span);
            }
        } else {
            if matches!(data.value, NodeValue::Table(_))
                && let Some(span) = body.take()
            {
                events.push(Event::End(Tag::TableBody), span);
            }
            events.push(Event::End(tag), span);
            if matches!(&data.value, NodeValue::TableRow(row) if row.header) {
                events.push(Event::End(Tag::TableHead), span);
            }
        }
    }
    events
}

fn leaf(value: &NodeValue, o: &MarkdownOptions) -> Option<Event> {
    Some(match value {
        NodeValue::Text(text) => Event::Text(text.to_string()),
        NodeValue::Code(code) => Event::Code(code.literal.clone()),
        NodeValue::CodeBlock(block) => Event::CodeBlock {
            code: block.literal.clone(),
            info: block.info.clone(),
        },
        NodeValue::SoftBreak if o.hard_breaks => Event::HardBreak,
        NodeValue::SoftBreak => Event::SoftBreak,
        NodeValue::LineBreak => Event::HardBreak,
        NodeValue::ThematicBreak(_) => Event::ThematicBreak,
        NodeValue::HtmlBlock(block) if o.raw_html => Event::Html {
            html: block.literal.clone(),
            block: true,
        },
        NodeValue::HtmlBlock(block) => Event::Text(block.literal.clone()),
        NodeValue::HtmlInline(html) if o.raw_html => Event::Html {
            html: html.clone(),
            block: false,
        },
        NodeValue::HtmlInline(html) => Event::Text(html.clone()),
        NodeValue::Math(math) => Event::Math {
            text: math.literal.clone(),
            display: math.display_math,
        },
        NodeValue::MathBlock(math) => Event::Math {
            text: math.literal.clone(),
            display: true,
        },
        NodeValue::FootnoteReference(reference) => Event::FootnoteReference {
            label: reference.name.clone(),
        },
        _ => return None,
    })
}

/// The tag of a container; `None` for nodes without one, whose children still count. `column` is only
/// for table cells.
fn tag<'a>(node: Node<'a>, value: &NodeValue, column: usize, o: &MarkdownOptions) -> Option<Tag> {
    // As in the HTML.
    let url = |url: &str| {
        let dangerous = !o.raw_html && comrak::html::dangerous_url(url);
        if dangerous {
            String::new()
        } else {
            url.to_owned()
        }
    };
    Some(match value {
        NodeValue::Paragraph => Tag::Paragraph,
        NodeValue::Heading(heading) => Tag::Heading {
            level: heading.level,
            id: node.data().attrs.as_ref().and_then(|a| a.id.clone()),
        },
        NodeValue::BlockQuote | NodeValue::MultilineBlockQuote(_) => Tag::BlockQuote,
        NodeValue::Alert(alert) => Tag::Alert {
            kind: alert.alert_type.default_title().to_lowercase(),
            title: alert.title.clone(),
        },
        NodeValue::List(list) => {
            let ordered = list.list_type == comrak::nodes::ListType::Ordered;
            Tag::List {
                ordered,
                start: if ordered { list.start as u64 } else { 1 },
            }
        }
        NodeValue::Item(_) | NodeValue::TaskItem(_) => Tag::ListItem,
        NodeValue::Emph(_) => Tag::Emphasis,
        NodeValue::Strong(_) => Tag::Strong,
        NodeValue::Strikethrough(_) => Tag::Strikethrough,
        NodeValue::Superscript => Tag::Superscript,
        NodeValue::Subscript => Tag::Subscript,
        NodeValue::Highlight => Tag::Mark,
        NodeValue::Link(link) => Tag::Link {
            url: url(&link.url),
            title: link.title.clone(),
        },
        NodeValue::WikiLink(link) => Tag::Link {
            url: url(&link.url),
            title: String::new(),
        },
        NodeValue::Image(link) => Tag::Image {
            url: url(&link.url),
            title: link.title.clone(),
        },
        NodeValue::Table(table) => Tag::Table {
            alignments: table.alignments.iter().copied().map(alignment).collect(),
        },
        NodeValue::TableRow(_) => Tag::TableRow,
        NodeValue::TableCell => table_cell(node, column),
        NodeValue::FootnoteDefinition(definition) => Tag::FootnoteDefinition {
            label: definition.name.clone(),
        },
        NodeValue::DescriptionList => Tag::DefinitionList,
        NodeValue::DescriptionTerm => Tag::DefinitionTerm,
        NodeValue::DescriptionDetails => Tag::DefinitionDescription,
        _ => return None,
    })
}

fn table_cell<'a>(cell: Node<'a>, column: usize) -> Tag {
    let row = cell.parent();
    let header =
        row.is_some_and(|row| matches!(&row.data().value, NodeValue::TableRow(r) if r.header));
    let align = row.and_then(|row| row.parent()).and_then(|table| {
        let data = table.data();
        let NodeValue::Table(table) = &data.value else {
            return None;
        };
        alignment(*table.alignments.get(column)?)
    });
    Tag::TableCell { header, align }
}

fn alignment(alignment: TableAlignment) -> Option<Alignment> {
    match alignment {
        TableAlignment::None => None,
        TableAlignment::Left => Some(Alignment::Left),
        TableAlignment::Center => Some(Alignment::Center),
        TableAlignment::Right => Some(Alignment::Right),
    }
}

/// Whether HTML shows this paragraph without a `<p>`.
fn in_tight_item<'a>(paragraph: Node<'a>) -> bool {
    let Some(item) = paragraph.parent() else {
        return false;
    };
    match &item.data().value {
        NodeValue::Item(_) | NodeValue::TaskItem(_) => item
            .parent()
            .is_some_and(|list| matches!(&list.data().value, NodeValue::List(l) if l.tight)),
        NodeValue::DescriptionTerm => true,
        NodeValue::DescriptionDetails => item
            .parent()
            .is_some_and(|i| matches!(&i.data().value, NodeValue::DescriptionItem(d) if d.tight)),
        _ => false,
    }
}

/// Turns comrak's lines and columns (in bytes) into character offsets.
struct Lines<'a> {
    text: &'a str,
    offsets: CharOffsets,
    /// The offset of the first byte of each line.
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Self {
        let bytes = text.as_bytes();
        let ends = bytes.iter().enumerate().filter(|&(i, byte)| {
            *byte == b'\n' || (*byte == b'\r' && bytes.get(i + 1) != Some(&b'\n'))
        });
        let starts = std::iter::once(0).chain(ends.map(|(i, _)| i + 1)).collect();
        Self {
            text,
            offsets: CharOffsets::new(text),
            starts,
        }
    }

    /// Positions count from 1 and include the last byte.
    fn span(&self, position: Sourcepos) -> Span {
        let offset = |line: usize, column: usize| {
            let start = self.starts.get(line.saturating_sub(1));
            let byte = start.map_or(self.text.len(), |start| start + column);
            self.offsets.get(self.text, byte.min(self.text.len()))
        };
        let start = offset(position.start.line, position.start.column.saturating_sub(1));
        let end = offset(position.end.line, position.end.column);
        Span {
            start,
            end: end.max(start),
        }
    }
}
