//! Markdown → Markdown.

use comrak::options::ListStyleType;

use crate::options::named_enum;
use crate::{MarkdownOptions, parse, split_front_matter};

named_enum! {
    /// Marker of unordered list items.
    ListMarker {
        /// `-`
        Dash = "-",
        /// `*`
        Star = "*",
        /// `+`
        Plus = "+",
    }
}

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
/// only change the HTML are ignored. A leading front matter block is kept as it is. A list
/// directly before another list or an indented block is closed with `<!-- end list -->`.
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
        head = format!("{}\n", text[..text.len() - rest.len()].trim_end());
        body = rest;
        if body.trim().is_empty() {
            return head;
        }
        head.push('\n');
    }
    let syntax = MarkdownOptions {
        heading_ids: false,
        hard_breaks: false,
        smart_punctuation: false,
        raw_html: true,
        ..options.clone()
    };
    let mut comrak_options = parse::comrak::options(&syntax);
    comrak_options.render.width = format.wrap.unwrap_or(0);
    comrak_options.render.list_style = match format.list_marker {
        ListMarker::Dash => ListStyleType::Dash,
        ListMarker::Star => ListStyleType::Star,
        ListMarker::Plus => ListStyleType::Plus,
    };
    let arena = comrak::Arena::new();
    let root = comrak::parse_document(&arena, body, &comrak_options);
    comrak::format_commonmark(root, &comrak_options, &mut head)
        .expect("writing to a String does not fail");
    head
}
