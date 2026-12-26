//! Text of a page that would be HTML in its Markdown.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::HtmlEngine;

/// The tags mdream writes itself, all without attributes. The other one is a [`link`].
const MDREAM_TAGS: [&str; 31] = [
    "address", "br", "center", "code", "dd", "details", "dl", "dt", "h1", "h2", "h3", "h4", "h5",
    "h6", "hr", "ins", "li", "mark", "ol", "pre", "sub", "summary", "sup", "table", "td", "th",
    "thead", "tr", "u", "ul", "a",
];

/// The same for htmd, which has no links as HTML.
const HTMD_TAGS: [&str; 1] = ["br"];

/// mdream doesn't escape text in these as Markdown until there is a blank line in them. A link in
/// them is always an `<a>`, and one that could run a script is left out.
const REGIONS: [&str; 6] = ["address", "dd", "details", "dl", "dt", "summary"];

/// How often the Markdown is parsed until nothing is found any more. Once is nearly always enough.
const ROUNDS: usize = 5;

/// Write `<` as `&lt;` where a Markdown parser finds HTML that the engine hasn't written, and the same
/// for links that could run a script.
///
/// The `\<` of the engines is text in CommonMark. But the backslash is no escape for Python-Markdown,
/// and in `https://e.org\<b>` it's part of the link if bare URLs are links. So this is `&lt;`, too.
///
/// mdream keeps some elements as HTML, like `<details>` and `<dl>`. Until the next blank line
/// Markdown has no meaning there: neither the backslash of `\<b>` nor the marker of a code block
/// keeps a tag from being one. If such an element is in the middle of a line, it's the other way round:
/// mdream escapes nothing there, but Markdown is read. Both engines also have rare cases where what
/// they write as code is none.
pub(super) fn escape_tags_of_text(mut markdown: String, engine: HtmlEngine) -> String {
    let has = |tag: &str| markdown.contains(&format!("<{tag}>"));
    let may_have_links =
        (markdown.contains("](") || markdown.contains("]:")) && REGIONS.iter().any(|tag| has(tag));
    if !may_have_links
        && !markdown.contains("\\<")
        && tags_of_text(&markdown, 0..markdown.len(), engine)
            .next()
            .is_none()
    {
        return markdown;
    }
    let tables = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    // What is code depends on them: "$`$ <b>`".
    let math = markdown
        .contains('$')
        .then_some(tables | Options::ENABLE_MATH);
    // What is indented after them is no code.
    let definitions = markdown
        .contains("\n: ")
        .then_some(tables | Options::ENABLE_DEFINITION_LIST);
    for _ in 0..ROUNDS {
        let mut found: Vec<usize> = Vec::new();
        for options in [Some(Options::empty()), Some(tables), math, definitions]
            .into_iter()
            .flatten()
        {
            find(&markdown, options, engine, &mut found);
        }
        if found.is_empty() {
            return markdown;
        }
        found.sort_unstable();
        found.dedup();
        markdown = escape(&markdown, found.into_iter(), engine);
    }
    // Safe, but code shows `&lt;`.
    let places = tags_of_text(&markdown, 0..markdown.len(), engine);
    escape(&markdown, places, engine)
}

/// Add the places where something has to be escaped.
fn find(markdown: &str, options: Options, engine: HtmlEngine, found: &mut Vec<usize>) {
    let mut regions = 0_usize;
    let mut has_image = false;
    let mut in_code = false;
    // How far the events are, without the end of the link or image around them.
    let mut done = 0;
    let mut words = Words::default();
    let is_escaped = |at: &usize| backslashes(&markdown[..*at]) % 2 == 1;
    let parser = Parser::new_ext(markdown, options);
    for (_, definition) in parser.reference_definitions().iter() {
        found.extend(tags(markdown, definition.span.clone()).filter(is_escaped));
    }
    for (event, range) in parser.into_offset_iter() {
        let end = range.end;
        if let Event::Start(Tag::Link { .. } | Tag::Image { .. }) = event {
            words.start_link(markdown, range.start);
        }
        match event {
            Event::Html(_) | Event::InlineHtml(_) => {
                // In a region mdream leaves a backslash of the page before its own tags as it is, but
                // there is one before all others in the text of images.
                let image = markdown[range.clone()]
                    .find("![")
                    .map(|at| range.start + at);
                for at in tags(markdown, range.clone()) {
                    let rest = &markdown[at + 1..];
                    if is_escaped(&at)
                        && (regions == 0 || has_image || image.is_some_and(|image| image < at))
                    {
                        found.push(at);
                    } else if REGIONS.iter().any(|tag| is_tag(rest, tag)) {
                        regions += 1;
                    } else if let Some(rest) = rest.strip_prefix('/')
                        && REGIONS.iter().any(|tag| is_tag(rest, tag))
                    {
                        regions = regions.saturating_sub(1);
                    }
                }
                // Such a text can have several lines.
                has_image |= image.is_some();
                found.extend(tags_of_text(markdown, range, engine));
            }
            Event::End(TagEnd::HtmlBlock) => has_image = false,
            // It starts after a backslash.
            Event::Text(_) if !in_code => found.extend(tags(markdown, range)),
            Event::Start(Tag::Link { dest_url, .. }) if regions > 0 && !is_harmless(&dest_url) => {
                found.push(range.start);
                done = range.start;
                continue;
            }
            Event::Start(tag) => {
                in_code = matches!(tag, Tag::CodeBlock(_));
                done = range.start;
                continue;
            }
            Event::Code(_) => {
                if words.is_url(markdown, range.start)
                    && tags(markdown, range.clone()).next().is_some()
                {
                    found.push(range.start);
                }
            }
            // The URL and title come after the text.
            Event::End(TagEnd::Link | TagEnd::Image) => {
                let is_bracket = |at: &usize| markdown[..*at].ends_with("](");
                found.extend(tags(markdown, done.min(end)..end).filter(|at| !is_bracket(at)));
                words.end_link(end);
            }
            Event::End(TagEnd::CodeBlock) => in_code = false,
            _ => {}
        }
        done = done.max(end);
    }
}

/// Finds bare URLs, which some parsers make a link up to the next space or `<`.
#[derive(Default)]
struct Words {
    end: usize,
    has_url: bool,
    /// The same at the start of the links and images around this place.
    before_links: Vec<bool>,
}

impl Words {
    /// The URL of a link or image is no bare one, but one before it can go on behind it.
    fn start_link(&mut self, markdown: &str, start: usize) {
        let has_url = self.is_url(markdown, start);
        self.before_links.push(has_url);
    }

    fn end_link(&mut self, end: usize) {
        self.end = self.end.max(end);
        self.has_url = self.before_links.pop().unwrap_or(false);
    }

    /// Whether the word before `end` has a URL. `end` must not get smaller.
    fn is_url(&mut self, markdown: &str, end: usize) -> bool {
        for at in self.end..end {
            let rest = &markdown.as_bytes()[at..end];
            if matches!(rest[0], b' ' | b'\n' | b'\t' | b'<') {
                self.has_url = false;
            } else if rest.starts_with(b"://") || rest.starts_with(b"www.") {
                self.has_url = true;
            }
        }
        self.end = self.end.max(end);
        self.has_url
    }
}

/// Where in `range` tags, comments etc. start that are the page's text.
fn tags_of_text(
    markdown: &str,
    range: Range<usize>,
    engine: HtmlEngine,
) -> impl Iterator<Item = usize> {
    tags(markdown, range).filter(move |at| !is_known(&markdown[at + 1..], engine))
}

/// Where in `range` tags, comments etc. start.
fn tags(markdown: &str, range: Range<usize>) -> impl Iterator<Item = usize> {
    markdown[range.clone()]
        .match_indices('<')
        .map(move |(index, _)| range.start + index)
        .filter(|at| starts_tag(&markdown[at + 1..]))
}

/// The number of them at the end of `text`.
fn backslashes(text: &str) -> usize {
    text.len() - text.trim_end_matches('\\').len()
}

/// Whether `rest`, what comes after a `<`, makes it the start of a tag, a comment etc.
fn starts_tag(rest: &str) -> bool {
    rest.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'))
}

/// `rest` is what comes after a `<`.
fn is_known(rest: &str, engine: HtmlEngine) -> bool {
    let name = rest.strip_prefix('/').unwrap_or(rest);
    match engine {
        HtmlEngine::Htmd => HTMD_TAGS.iter().any(|tag| is_tag(name, tag)),
        HtmlEngine::Mdream => {
            MDREAM_TAGS.iter().any(|tag| is_tag(name, tag))
                || link(rest).is_some_and(|(_, tag)| rest.starts_with(&tag))
        }
    }
}

fn is_tag(rest: &str, name: &str) -> bool {
    rest.strip_prefix(name)
        .is_some_and(|rest| rest.starts_with('>'))
}

/// The length of a tag like `a href="..." title="...">` as mdream writes it, and the tag on one line.
/// It has only harmless URLs, and entities for some characters.
fn link(rest: &str) -> Option<(usize, String)> {
    let value = |rest: &str, name: &str| -> Option<usize> {
        let end = rest.strip_prefix(name)?.find('"')?;
        Some(name.len() + end + 1)
    };
    let mut len = value(rest, "a href=\"")?;
    len += value(&rest[len..], " title=\"").unwrap_or(0);
    if !rest[len..].starts_with('>') {
        return None;
    }
    let mut lines = rest[..len].split(['\n', '\r']);
    let mut tag = lines.next()?.to_owned();
    for line in lines {
        // With the indentation or the `>` of the block around it
        tag.push_str("&#10;");
        tag.push_str(line.trim_start_matches([' ', '\t', '>']));
    }
    let known = |after: &str| {
        let entities = ["amp;", "lt;", "gt;", "quot;", "#10;", "#91;", "#93;"];
        entities.iter().any(|entity| after.starts_with(entity))
    };
    let url = tag.split('"').nth(1)?;
    let is_link = !tag.contains(['<', '>', '[', ']'])
        && tag.split('&').skip(1).all(known)
        && is_harmless(&url.replace("&#10;", ""));
    tag.push('>');
    is_link.then_some((len + 1, tag))
}

/// Whether a click on `url` can't run a script.
fn is_harmless(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once(':') else {
        return true;
    };
    // Browsers ignore these.
    let scheme = scheme.replace(['\t', '\n', '\r'], "").to_ascii_lowercase();
    let scheme = scheme.trim_start_matches(|c: char| c <= ' ');
    let is_part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    !scheme.chars().all(is_part) || matches!(scheme, "http" | "https" | "mailto" | "tel" | "ftp")
}

/// `markdown` with an entity for the `<` or `[` at `places`. A backslash before it would be shown.
/// A link of mdream only gets one for its line breaks: at a blank line, the HTML would end in the
/// middle of it. Code gets a space before it.
fn escape(markdown: &str, places: impl Iterator<Item = usize>, engine: HtmlEngine) -> String {
    let mut escaped = String::with_capacity(markdown.len() + markdown.len() / 16);
    let mut copied = 0;
    for at in places {
        if at < copied {
            continue;
        }
        let before = &markdown[copied..at];
        copied = at + 1;
        let is_escaped = backslashes(before) % 2 == 1;
        if !is_escaped
            && engine == HtmlEngine::Mdream
            && let Some((len, tag)) = link(&markdown[at + 1..])
        {
            escaped.push_str(before);
            escaped.push('<');
            escaped.push_str(&tag);
            copied += len;
            continue;
        }
        escaped.push_str(&before[..before.len() - usize::from(is_escaped)]);
        escaped.push_str(match markdown.as_bytes()[at] {
            b'[' => "&#91;",
            b'`' => " `",
            _ => "&lt;",
        });
    }
    escaped.push_str(&markdown[copied..]);
    escaped
}
