//! Markdown → HTML and events, one module per engine.

pub(crate) mod comrak;
mod pulldown;

use crate::event::Events;
use crate::{Document, Event, MarkdownEngine, MarkdownOptions, Span, split_front_matter};

/// Convert Markdown to HTML.
///
/// Options the engine doesn't support are ignored, see [`MarkdownEngine::unsupported`].
#[must_use]
pub fn render(text: &str, engine: MarkdownEngine, options: &MarkdownOptions) -> Document {
    let (front_matter, body) = split(text, options);
    let (html, headings) = match engine {
        MarkdownEngine::Comrak => {
            let removed = &text[..text.len() - body.len()];
            comrak::render(body, options, removed.matches('\n').count())
        }
        MarkdownEngine::PulldownCmark => pulldown::render(body, options),
    };
    Document {
        html,
        front_matter: front_matter.map(str::to_owned),
        headings,
    }
}

/// Parse Markdown to events, each with its place in `text`.
///
/// The start and end event of a container both have the span of the whole container.
/// Options the engine doesn't support are ignored, see [`MarkdownEngine::unsupported`].
#[must_use]
pub fn events(text: &str, engine: MarkdownEngine, options: &MarkdownOptions) -> Vec<(Event, Span)> {
    let (_, body) = split(text, options);
    let Events(mut events) = match engine {
        MarkdownEngine::Comrak => comrak::events(body, options),
        MarkdownEngine::PulldownCmark => pulldown::events(body, options),
    };
    let offset = text[..text.len() - body.len()].chars().count();
    if offset > 0 {
        for (_, span) in &mut events {
            *span = span.shifted(offset);
        }
    }
    events
}

/// The front matter and the text to parse: without a byte order mark, which pulldown-cmark would
/// take for a part of the first line.
fn split<'a>(text: &'a str, options: &MarkdownOptions) -> (Option<&'a str>, &'a str) {
    let (front_matter, body) = if options.front_matter {
        split_front_matter(text)
    } else {
        (None, text)
    };
    match front_matter {
        Some(_) => (front_matter, body),
        None => (None, body.strip_prefix('\u{feff}').unwrap_or(body)),
    }
}

/// Text with every run of whitespace as one space.
fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
