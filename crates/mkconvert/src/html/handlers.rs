//! Own htmd handlers for elements that lose their meaning with htmd's.

use htmd::Element;
use htmd::element_handler::{HandlerResult, Handlers};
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
        let block = element.context.is_block() && !element.context.literal;
        if options.translation_mode == Mode::Faithful || !block {
            return handlers.fallback(element);
        }
        let mut text = String::new();
        push_code(element.node, &skipped, &mut text);
        if text.trim().is_empty() {
            return handlers.fallback(element);
        }
        let code = text.strip_suffix('\n').unwrap_or(&text);
        let block = code_block(code, language(element.node).as_deref(), options);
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
            Some(name.to_owned()).filter(|name| !name.is_empty())
        })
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
    let longest = code
        .split(|c| c != marker)
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = String::from(marker).repeat(3.max(longest + 1));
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

fn ancestors<'a>(node: &Node<'a>) -> impl Iterator<Item = Node<'a>> {
    std::iter::successors(node.parent(), Node::parent)
}

/// Bold and italic text: Markdown doesn't see the end of `**a:**b` and the start of `a**(b)**`,
/// where punctuation is inside and a letter outside. The punctuation goes outside there.
pub(super) fn emphasis(handlers: &dyn Handlers, element: &Element<'_>) -> Option<HandlerResult> {
    let result = handlers.fallback(element)?;
    if handlers.options().translation_mode == Mode::Faithful || element.context.literal {
        return Some(result);
    }
    let marker = match element.tag {
        "b" | "strong" => "**",
        _ => "*",
    };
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
