//! Text of a page that would be HTML in its Markdown.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag};

/// The tags the engines write themselves, all without attributes. The other one is a [`link`].
const TAGS: [&str; 31] = [
    "address", "br", "center", "code", "dd", "details", "dl", "dt", "h1", "h2", "h3", "h4", "h5",
    "h6", "hr", "ins", "li", "mark", "ol", "pre", "sub", "summary", "sup", "table", "td", "th",
    "thead", "tr", "u", "ul", "a",
];

/// mdream doesn't escape text in these as Markdown until there is a blank line in them. A link in
/// them is always an `<a>`, and one that could run a script is left out.
const REGIONS: [&str; 6] = ["address", "dd", "details", "dl", "dt", "summary"];

/// How often the Markdown is parsed until nothing is found any more. Once is nearly always enough.
const ROUNDS: usize = 5;

/// Write `<` as `&lt;` where a Markdown parser finds HTML that the engine hasn't written, and the same
/// for links that could run a script.
///
/// mdream keeps some elements as HTML, like `<details>` and `<dl>`. Until the next blank line
/// Markdown has no meaning there: neither the backslash of `\<b>` nor the marker of a code block
/// keeps a tag from being one. If such an element is in the middle of a line, it's the other way round:
/// mdream escapes nothing there, but Markdown is read. Both engines also have rare cases where what
/// they write as code is none.
pub(super) fn escape_tags_of_text(mut markdown: String) -> String {
    let has = |tag: &str| markdown.contains(&format!("<{tag}>"));
    let may_have_links =
        (markdown.contains("](") || markdown.contains("]:")) && REGIONS.iter().any(|tag| has(tag));
    if !may_have_links && tags_of_text(&markdown, 0..markdown.len()).next().is_none() {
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
    for _ in 0..ROUNDS {
        let mut found: Vec<usize> = Vec::new();
        for options in [Some(Options::empty()), Some(tables), math]
            .into_iter()
            .flatten()
        {
            find(&markdown, options, &mut found);
        }
        if found.is_empty() {
            return markdown;
        }
        found.sort_unstable();
        found.dedup();
        markdown = escape(&markdown, found.into_iter());
    }
    // Safe, but code shows `&lt;`.
    escape(&markdown, tags_of_text(&markdown, 0..markdown.len()))
}

/// Add the places where something has to be escaped.
fn find(markdown: &str, options: Options, found: &mut Vec<usize>) {
    let mut regions = 0_usize;
    for (event, range) in Parser::new_ext(markdown, options).into_offset_iter() {
        match event {
            Event::Html(_) | Event::InlineHtml(_) => {
                for (at, _) in markdown[range.clone()].match_indices('<') {
                    let rest = &markdown[range.start + at + 1..];
                    if REGIONS.iter().any(|tag| is_tag(rest, tag)) {
                        regions += 1;
                    } else if let Some(rest) = rest.strip_prefix('/')
                        && REGIONS.iter().any(|tag| is_tag(rest, tag))
                    {
                        regions = regions.saturating_sub(1);
                    }
                }
                found.extend(tags_of_text(markdown, range));
            }
            Event::Start(Tag::Link { dest_url, .. }) if regions > 0 && !is_harmless(&dest_url) => {
                found.push(range.start);
            }
            _ => {}
        }
    }
}

/// Where in `range` tags, comments etc. start that are the page's text.
fn tags_of_text(markdown: &str, range: Range<usize>) -> impl Iterator<Item = usize> {
    markdown[range.clone()]
        .match_indices('<')
        .map(move |(index, _)| range.start + index)
        .filter(|&at| {
            let rest = &markdown[at + 1..];
            rest.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'))
                && !is_known(rest)
        })
}

/// `rest` is what comes after a `<`.
fn is_known(rest: &str) -> bool {
    let name = rest.strip_prefix('/').unwrap_or(rest);
    TAGS.iter().any(|tag| is_tag(name, tag))
        || link(rest).is_some_and(|(_, tag)| rest.starts_with(&tag))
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
/// A link only gets one for its line breaks: at a blank line, the HTML would end in the middle of it.
fn escape(markdown: &str, places: impl Iterator<Item = usize>) -> String {
    let mut escaped = String::with_capacity(markdown.len() + markdown.len() / 16);
    let mut copied = 0;
    for at in places {
        if at < copied {
            continue;
        }
        let before = &markdown[copied..at];
        copied = at + 1;
        if let Some((len, tag)) = link(&markdown[at + 1..]) {
            escaped.push_str(before);
            escaped.push('<');
            escaped.push_str(&tag);
            copied += len;
            continue;
        }
        let backslashes = before.len() - before.trim_end_matches('\\').len();
        escaped.push_str(&before[..before.len() - backslashes % 2]);
        escaped.push_str(if markdown[at..].starts_with('[') {
            "&#91;"
        } else {
            "&lt;"
        });
    }
    escaped.push_str(&markdown[copied..]);
    escaped
}
