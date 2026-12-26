//! Own htmd handlers for elements that lose their meaning with htmd's.

use htmd::Element;
use htmd::element_handler::{Context, ContextKind, HandlerResult, Handlers};
use htmd::node::Node;
use htmd::options::{
    CodeBlockFence, CodeBlockStyle, HeadingStyle, Options, TranslationMode as Mode,
};

/// A `<pre>` is a code block. htmd writes a fence only for `<pre><code>`, and what else is in the
/// `<pre>` goes behind it: "```Copy" doesn't close a block. It also keeps markup of the code.
///
/// `skipped` are the elements whose text doesn't belong to the document.
pub(super) fn pre(
    skipped: &[&str],
) -> impl Fn(&dyn Handlers, &Element<'_>) -> Option<HandlerResult> + use<> {
    let skipped: Vec<String> = skipped.iter().map(ToString::to_string).collect();
    move |handlers, element| {
        let options = handlers.options();
        if options.translation_mode == Mode::Faithful || element.context.literal {
            return handlers.fallback(element);
        }
        let mut text = String::new();
        push_code(element.node, &skipped, &mut text);
        let indented = options.code_block_style == CodeBlockStyle::Indented;
        let one_line = ancestors(element.node).any(|node| holds_one_line(&node));
        if text.trim().is_empty() {
            let is_code = |node: Node<'_>| node.tag_name() == Some("code");
            if one_line || indented || !element.node.children().iter().any(is_code) {
                return None;
            }
        }
        let code = text.strip_suffix('\n').unwrap_or(&text);
        if one_line {
            let space = |sibling: Option<Node<'_>>| if sibling.is_some() { " " } else { "" };
            let before = space(element.node.prev_sibling());
            let after = space(element.node.next_sibling());
            return Some(format!("{before}{}{after}", code_span(code)).into());
        }
        let block = if element.context.is_block() && !(indented && is_near_list(element.node)) {
            code_block(code, language(element.node).as_deref(), options)
        } else {
            // In the cell of a Markdown table a block ends up on one line. It's still code if it's
            // written like this.
            let plain = Options {
                code_block_style: CodeBlockStyle::Fenced,
                code_block_fence: CodeBlockFence::Backticks,
                ..Options::default()
            };
            code_block(code, None, &plain)
        };
        Some(format!("\n\n{block}\n\n").into())
    }
}

/// The text in `node` as a browser shows it in a `<pre>`.
fn push_code(node: &Node<'_>, skipped: &[String], text: &mut String) {
    for child in node.children().iter() {
        if let Some(part) = child.text() {
            text.push_str(part.as_ref());
        }
        let Some(tag) = child.tag_name() else {
            continue;
        };
        let block = matches!(tag, "div" | "p" | "li" | "tr");
        match tag {
            "br" => text.push('\n'),
            "button" => {}
            _ if skipped.iter().any(|name| name == tag) => {}
            _ => {
                if block {
                    end_line(text);
                }
                push_code(&child, skipped, text);
                if block {
                    end_line(text);
                }
            }
        }
    }
}

fn end_line(text: &mut String) {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
}

/// From a class like `language-python` of the `<code>` or the `<pre>`.
fn language(pre: &Node<'_>) -> Option<String> {
    let children = pre.children();
    let code = children.iter().find(|n| n.tag_name() == Some("code"));
    [code.as_ref(), Some(pre)]
        .into_iter()
        .flatten()
        .find_map(|node| {
            let class = node.attr("class")?;
            let mut names = class.as_ref().split_ascii_whitespace();
            let name = names.find_map(|name| name.strip_prefix("language-"))?;
            // "```a`" would not start a block.
            Some(name.to_owned()).filter(|name| !name.is_empty() && !name.contains('`'))
        })
}

/// Whether an indented block would not be code here: at the start of a list item it gets `- ` before
/// it, and after a list it's a paragraph of the last item.
fn is_near_list(node: &Node<'_>) -> bool {
    let is_list = |node: &Node<'_>| matches!(node.tag_name(), Some("li" | "ul" | "ol"));
    // Up to the first one with something before it.
    let mut before = None;
    for node in std::iter::once(node.clone()).chain(ancestors(node)) {
        if is_list(&node) {
            return true;
        }
        before = previous(&node).find(|node| !is_blank(node));
        if before.is_some() {
            break;
        }
    }
    // Down to the last content of that.
    std::iter::successors(before, |node| {
        let last = node.last_child()?;
        if is_blank(&last) {
            previous(&last).find(|node| !is_blank(node))
        } else {
            Some(last)
        }
    })
    .any(|node| is_list(&node))
}

fn is_blank(node: &Node<'_>) -> bool {
    match (node.text(), node.tag_name()) {
        (Some(text), _) => text.as_ref().trim().is_empty(),
        (None, Some("img" | "hr")) => false,
        (None, Some("script" | "style" | "template")) => true,
        _ => node.first_child().is_none(),
    }
}

/// Elements whose Markdown has no room for a code block.
fn holds_one_line(node: &Node<'_>) -> bool {
    matches!(
        node.tag_name(),
        Some("a" | "b" | "strong" | "i" | "em" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
    )
}

fn code_span(code: &str) -> String {
    let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
    let fence = "`".repeat(longest_run(&code, '`') + 1);
    let space = if code.starts_with('`') || code.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{space}{code}{space}{fence}")
}

fn longest_run(code: &str, marker: char) -> usize {
    let runs = code.split(|c| c != marker).map(str::len);
    runs.max().unwrap_or_default()
}

fn code_block(code: &str, language: Option<&str>, options: &Options) -> String {
    if options.code_block_style == CodeBlockStyle::Indented {
        let lines: Vec<String> = code.lines().map(|line| format!("    {line}")).collect();
        return lines.join("\n");
    }
    let marker = match options.code_block_fence {
        CodeBlockFence::Tildes => '~',
        CodeBlockFence::Backticks => '`',
    };
    let fence = String::from(marker).repeat(3.max(longest_run(code, marker) + 1));
    format!("{fence}{}\n{code}\n{fence}", language.unwrap_or_default())
}

/// The heading `# a` ends with its line, so a line break in it is written as HTML.
pub(super) fn line_break(handlers: &dyn Handlers, element: &Element<'_>) -> Option<HandlerResult> {
    let setext = handlers.options().heading_style == HeadingStyle::Setex;
    let one_line = ancestors(element.node).any(|node| match node.tag_name() {
        Some("h1" | "h2") => !setext,
        Some("h3" | "h4" | "h5" | "h6") => true,
        _ => false,
    });
    if one_line {
        Some("<br>".into())
    } else {
        handlers.fallback(element)
    }
}

fn previous<'a>(node: &Node<'a>) -> impl Iterator<Item = Node<'a>> {
    std::iter::successors(node.prev_sibling(), Node::prev_sibling)
}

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

/// Bold and italic text: Markdown doesn't see the end of `**a:**b` and the start of `a**(b)**`,
/// where punctuation is inside and a letter outside. The punctuation goes outside there.
pub(super) fn emphasis(handlers: &dyn Handlers, element: &Element<'_>) -> Option<HandlerResult> {
    if handlers.options().translation_mode == Mode::Faithful {
        return faithful_emphasis(handlers, element);
    }
    let result = handlers.fallback(element)?;
    if element.context.literal {
        return Some(result);
    }
    let marker = marker(element.tag);
    let Some(text) = result
        .content
        .strip_prefix(marker)
        .and_then(|text| text.strip_suffix(marker))
    else {
        return Some(result); // empty, or with spaces around it
    };
    let (mut start, mut end) = (0, text.len());
    if follows(element.node, Direction::After).is_some_and(char::is_alphanumeric)
        && let Some(last) = element.node.last_child()
        && let Some(source) = last.text()
    {
        let mut source = source.as_ref().chars().rev();
        while let Some(c) = text[..end].chars().next_back()
            && is_movable(c)
            && source.next() == Some(c)
        {
            end -= c.len_utf8();
        }
        end = text[..end].trim_end().len();
        if text[..end].ends_with('\\') {
            end = text.len(); // was escaped
        }
    }
    if follows(element.node, Direction::Before).is_some_and(char::is_alphanumeric)
        && let Some(first) = element.node.first_child()
        && let Some(source) = first.text()
    {
        let mut source = source.as_ref().chars();
        while let Some(c) = text[start..end].chars().next()
            && is_movable(c)
            && source.next() == Some(c)
        {
            start += c.len_utf8();
        }
        start = end - text[start..end].trim_start().len();
    }
    let (before, inside, after) = (&text[..start], &text[start..end], &text[end..]);
    if inside.is_empty() {
        return Some(format!("{before}{after}").into());
    }
    Some(format!("{before}{marker}{inside}{marker}{after}").into())
}

/// The same as htmd's, which converts the content again if it can only be written as HTML. With
/// nested elements that is twice the work for every level.
fn faithful_emphasis(handlers: &dyn Handlers, element: &Element<'_>) -> Option<HandlerResult> {
    if !element.node.attrs().is_empty() {
        return handlers.fallback(element); // HTML at once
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

/// A `<span>` is only its content, or math.
pub(super) fn span(handlers: &dyn Handlers, element: &Element<'_>) -> Option<HandlerResult> {
    // htmd writes math only if there is nothing but text.
    let only_text = element
        .node
        .first_child()
        .is_none_or(|child| child.text().is_some() && child.next_sibling().is_none());
    if only_text || handlers.options().translation_mode == Mode::Faithful {
        let mut result = handlers.fallback(element)?;
        if result.content.starts_with('$') {
            result.content = space_out(&result.content);
        }
        return Some(result);
    }
    let content = handlers.walk_children_content(element.node, element.context);
    // Other blocks are put into the line, but code has to stay a block.
    let is_code = |text: &str| {
        ["```", "~~~", "    "]
            .iter()
            .any(|start| text.contains(start))
    };
    if element.context.literal || is_code(&content) {
        return Some(content.into());
    }
    Some(content.trim_matches('\n').into())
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

/// Punctuation that is no Markdown syntax in the middle of a line.
fn is_movable(c: char) -> bool {
    matches!(
        c,
        '!' | '"' | '\'' | '(' | ')' | ',' | '-' | '.' | '/' | ':' | '?' | '%'
        | '¡' | '«' | '»' | '¿'
        | '\u{2010}'..='\u{2027}' // dashes, quotes, ellipsis
        | '\u{2030}'..='\u{205E}'
        | '\u{3001}'..='\u{3003}' // CJK
        | '\u{3008}'..='\u{3011}'
        | '\u{3014}'..='\u{301F}'
        | '\u{FF01}'..='\u{FF0F}' // full width
        | '\u{FF1A}'..='\u{FF20}'
        | '\u{FF3B}'..='\u{FF40}'
        | '\u{FF5B}'..='\u{FF65}'
    )
}

#[derive(Clone, Copy)]
enum Direction {
    Before,
    After,
}

/// The character before or after `node`, if it's text of the same line.
fn follows(node: &Node<'_>, direction: Direction) -> Option<char> {
    let mut node = node.clone();
    loop {
        let sibling = match direction {
            Direction::Before => node.prev_sibling(),
            Direction::After => node.next_sibling(),
        };
        node = match sibling {
            Some(sibling) => sibling,
            None => {
                node = node.parent()?;
                if is_plain(&node) {
                    continue;
                }
                return None;
            }
        };
        // Into elements without a syntax of their own.
        while is_plain(&node) {
            let child = match direction {
                Direction::Before => node.last_child(),
                Direction::After => node.first_child(),
            };
            match child {
                Some(child) => node = child,
                None => break,
            }
        }
        if let Some(text) = node.text() {
            return match direction {
                Direction::Before => text.as_ref().chars().next_back(),
                Direction::After => text.as_ref().chars().next(),
            };
        }
        if node.tag_name().is_some() && !is_plain(&node) {
            return None;
        }
    }
}

fn is_plain(node: &Node<'_>) -> bool {
    matches!(node.tag_name(), Some("span" | "font" | "u" | "small"))
}
