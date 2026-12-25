//! Own htmd handlers for elements that htmd converts more than once, or without escaping their text.

use htmd::Element;
use htmd::element_handler::{Context, ContextKind, HandlerResult, Handlers};
use htmd::node::Node;
use htmd::options::TranslationMode as Mode;

fn ancestors<'a>(node: &Node<'a>) -> impl Iterator<Item = Node<'a>> {
    std::iter::successors(node.parent(), Node::parent)
}

/// How many quotes and list items around each other are written as such.
const MAX_CONTAINERS: usize = 50;

/// Quotes and list items are only their content if they are nested absurdly deep; in an `<ol>`, htmd
/// writes the items there. Each writes its `> ` or indentation in front of all lines, and again those
/// of the ones inside it: with 500 levels a kilobyte for every line, copied 500 times.
pub(super) fn container(handlers: &dyn Handlers, element: &Element<'_>) -> Option<HandlerResult> {
    let is_container = |node: &Node<'_>| matches!(node.tag_name(), Some("blockquote" | "li"));
    if ancestors(element.node).filter(is_container).count() < MAX_CONTAINERS {
        return handlers.fallback(element);
    }
    let content = handlers.walk_children_content(element.node, Context::BLOCK);
    let content = content.trim_matches('\n');
    (!content.is_empty()).then(|| format!("\n\n{content}\n\n").into())
}

/// htmd's own converts the content of bold and italic text again if it can only be written as HTML.
/// With nested elements that is twice the work for every level.
pub(super) fn emphasis(handlers: &dyn Handlers, element: &Element<'_>) -> Option<HandlerResult> {
    if handlers.options().translation_mode != Mode::Faithful || !element.node.attrs().is_empty() {
        return handlers.fallback(element);
    }
    let context = Context {
        kind: ContextKind::Inline,
        ..element.context
    };
    let content = handlers.walk_children_content(element.node, context);
    let text = content.trim();
    let is_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    if !is_word(text.chars().next()) || !is_word(text.chars().next_back()) {
        let content = format!("<{0}>{content}</{0}>", element.tag);
        return Some(HandlerResult {
            content,
            markdown_translated: false,
        });
    }
    let marker = marker(element.tag);
    let start = content.len() - content.trim_start().len();
    let (before, after) = (&content[..start], &content[start + text.len()..]);
    Some(format!("{before}{marker}{text}{marker}{after}").into())
}

fn marker(tag: &str) -> &'static str {
    match tag {
        "b" | "strong" => "**",
        _ => "*",
    }
}

/// htmd converts a table without cells twice, and so the tables in its caption four times, etc.
pub(super) fn table(handlers: &dyn Handlers, element: &Element<'_>) -> Option<HandlerResult> {
    let cell = |node: &Node<'_>| matches!(node.tag_name(), Some("td" | "th"));
    let has_cells = element.node.children().iter().any(|section| {
        let rows = section.children();
        rows.iter()
            .any(|row| cell(&row) || row.children().iter().any(|node| cell(&node)))
    });
    if has_cells || handlers.options().translation_mode == Mode::Faithful {
        return handlers.fallback(element);
    }
    let content = handlers.walk_children_content(element.node, element.context);
    let content = content.trim_matches('\n');
    (!content.is_empty()).then(|| format!("\n\n{content}\n\n").into())
}

/// A `<span>` can be math.
pub(super) fn span(handlers: &dyn Handlers, element: &Element<'_>) -> Option<HandlerResult> {
    let mut result = handlers.fallback(element)?;
    if result.content.starts_with('$') {
        result.content = space_out(&result.content);
    }
    Some(result)
}

/// `a<b` as `a< b` and `[a](b)` as `[a] (b)`: the same for TeX, but no tag and no link where math is
/// not supported.
fn space_out(math: &str) -> String {
    let mut spaced = String::with_capacity(math.len());
    let mut chars = math.chars().peekable();
    while let Some(c) = chars.next() {
        spaced.push(c);
        let starts_tag = |next: &char| next.is_ascii_alphabetic() || "/!?".contains(*next);
        if (c == '<' && chars.peek().is_some_and(starts_tag))
            || (c == ']' && chars.peek() == Some(&'('))
        {
            spaced.push(' ');
        }
    }
    spaced
}
