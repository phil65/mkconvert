//! Markdown → Markdown.

use std::collections::HashSet;

use comrak::Node;
use comrak::nodes::NodeValue;
use comrak::options::ListStyleType;

use crate::{ListMarker, MarkdownOptions, parse, split_front_matter};

/// How [`format_markdown`] writes Markdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatOptions {
    /// Wrap paragraphs at this width; `None` keeps the line breaks.
    pub wrap: Option<usize>,
    /// Marker of unordered list items.
    pub list_marker: ListMarker,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            wrap: None,
            list_marker: ListMarker::Dash,
        }
    }
}

/// Normalize Markdown: list markers, emphasis, code fences, table pipes.
///
/// `options` says which syntax to recognize, so that e.g. tables stay tables; the options that
/// only change the HTML are ignored. A leading front matter block is kept as it is. Line ends
/// are `\n`, there too. Reference links become inline links; the definitions no link refers to
/// (also comments like `[//]: # (text)`) and unused footnotes are kept. A list directly before another list or an indented block is closed with
/// `<!-- end list -->`.
///
/// ```
/// use mkconvert::{FormatOptions, MarkdownOptions, format_markdown};
///
/// let options = MarkdownOptions::gfm();
/// let formatted = format_markdown("Title\n===\n* a\n", &options, FormatOptions::default());
/// assert_eq!(formatted, "# Title\n\n- a\n");
/// ```
#[must_use]
pub fn format_markdown(text: &str, options: &MarkdownOptions, format: FormatOptions) -> String {
    let mut head = String::new();
    let mut body = text;
    if options.front_matter
        && let (Some(_), rest) = split_front_matter(text)
    {
        head = text[..text.len() - rest.len()]
            .trim_end()
            .replace("\r\n", "\n")
            + "\n";
        body = rest;
    }
    let syntax = MarkdownOptions {
        heading_ids: false,
        hard_breaks: false,
        smart_punctuation: false,
        raw_html: true,
        ..options.clone()
    };
    let mut comrak_options = parse::comrak::options(&syntax);
    // Without these comrak drops what isn't rendered: link definitions, comments written as such
    // (`[//]: # (text)`) and footnotes nothing refers to.
    comrak_options.parse.leave_link_reference_definitions = true;
    comrak_options.parse.leave_footnote_definitions = true;
    comrak_options.render.width = format.wrap.unwrap_or(0);
    comrak_options.render.list_style = match format.list_marker {
        ListMarker::Dash => ListStyleType::Dash,
        ListMarker::Star => ListStyleType::Star,
        ListMarker::Plus => ListStyleType::Plus,
    };
    let mut formatted = write(body, &comrak_options);
    // Some of comrak's choices depend on line breaks that it then changes: `# Title` or an
    // underlined title, where to wrap. Two runs are nearly always enough, three were at most
    // needed for random text.
    for _ in 0..5 {
        let again = write(&formatted, &comrak_options);
        if again == formatted {
            break;
        }
        formatted = again;
    }
    if !head.is_empty() && !formatted.is_empty() {
        head.push('\n');
    }
    head + &formatted
}

fn write(text: &str, options: &comrak::Options<'_>) -> String {
    let arena = comrak::Arena::new();
    let root = comrak::parse_document(&arena, text, options);
    drop_used_definitions(root, text);
    for node in root.descendants() {
        keep_as_written(node);
    }
    let mut formatted = String::with_capacity(text.len());
    comrak::format_commonmark(root, options, &mut formatted)
        .expect("writing to a String does not fail");
    formatted
}

/// Remove the link definitions that aren't needed any more, because comrak writes the links that
/// refer to them as inline links.
fn drop_used_definitions<'a>(root: Node<'a>, text: &str) {
    let definitions: Vec<_> = root
        .descendants()
        .filter(|node| matches!(node.data().value, NodeValue::LinkReferenceDefinition(_)))
        .collect();
    if definitions.is_empty() {
        return;
    }
    let text = text.replace("\r\n", "\n");
    let lines: Vec<&str> = text.split(['\n', '\r']).collect();
    let mut used = HashSet::new();
    for node in root.descendants() {
        let node = node.data();
        if let NodeValue::Link(link) | NodeValue::Image(link) = &node.value {
            // `[text][label]`, `[label][]` or `[label]`, but not `[text](url)`.
            let end = node.sourcepos.end;
            let line = end.line.checked_sub(1).and_then(|index| lines.get(index));
            let last = line.and_then(|line| line.as_bytes().get(end.column.checked_sub(1)?));
            if last == Some(&b']') {
                used.insert((link.url.clone(), link.title.clone()));
            }
        }
    }
    for node in definitions {
        let is_used = match &node.data().value {
            NodeValue::LinkReferenceDefinition(definition) => {
                used.contains(&(definition.url.clone(), definition.title.clone()))
            }
            _ => false,
        };
        if is_used {
            node.detach();
        }
    }
}

/// Replace what comrak's writer gets wrong by raw nodes, which it copies.
fn keep_as_written<'a>(node: Node<'a>) {
    let raw = match &node.data().value {
        // comrak escapes it as if it started an HTML block, but the checkbox is before it.
        NodeValue::HtmlInline(html) if starts_task(node) => indent_blocks(html),
        // comrak joins the lines, which would make the rest of the formula part of the comment.
        // A heading has to stay on one line.
        NodeValue::Math(math)
            if math.dollar_math
                && comments_inside(&math.literal)
                && !node
                    .ancestors()
                    .any(|a| matches!(a.data().value, NodeValue::Heading(_))) =>
        {
            let fence = if math.display_math { "$$" } else { "$" };
            format!("{fence}{}{fence}", indent_blocks(&math.literal))
        }
        _ => return,
    };
    node.data_mut().value = NodeValue::Raw(raw);
}

/// Whether `node` comes directly after the checkbox of a task list item.
fn starts_task<'a>(node: Node<'a>) -> bool {
    node.previous_sibling().is_none()
        && node.parent().is_some_and(|paragraph| {
            paragraph.previous_sibling().is_none()
                && matches!(paragraph.data().value, NodeValue::Paragraph)
                && paragraph
                    .parent()
                    .is_some_and(|item| matches!(item.data().value, NodeValue::TaskItem(_)))
        })
}

/// Whether a line of this TeX, except the last, has a comment (`%`, but not `\%`).
fn comments_inside(tex: &str) -> bool {
    let mut escaped = false;
    let mut comment = false;
    for char in tex.chars() {
        match char {
            '\n' if comment => return true,
            '%' if !escaped => comment = true,
            _ => {}
        }
        escaped = char == '\\' && !escaped;
    }
    false
}

/// `text` with the lines indented that would start a block, e.g. a list (`- b`).
fn indent_blocks(text: &str) -> String {
    let mut indented = String::with_capacity(text.len());
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let starts_block =
            line.starts_with(|c: char| c.is_ascii_digit() || "#>-+*=_`~<|:[".contains(c));
        if index > 0 && starts_block {
            indented.push_str("    ");
        }
        indented.push_str(line);
    }
    indented
}
