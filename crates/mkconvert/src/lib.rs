//! One API over Rust Markdown engines.
//!
//! - Markdown → HTML ([`render`]) and parse events with source positions ([`events`]) with
//!   [comrak](https://docs.rs/comrak) or [pulldown-cmark](https://docs.rs/pulldown-cmark)
//! - HTML → Markdown ([`to_markdown`]) with [mdream](https://docs.rs/mdream) or
//!   [htmd](https://docs.rs/htmd)
//! - [`format_markdown`] normalizes Markdown, [`sanitize`] cleans HTML
//!
//! One option model covers all engines. What an engine cannot do is ignored; ask
//! [`MarkdownEngine::unsupported`] / [`HtmlEngine::unsupported`] first.
//!
//! ```
//! use mkconvert::{MarkdownEngine, MarkdownOptions, render};
//!
//! let options = MarkdownOptions { heading_ids: true, ..MarkdownOptions::gfm() };
//! let document = render("# Hello\n\n~~old~~ new", MarkdownEngine::Comrak, &options);
//! assert_eq!(document.html, "<h1 id=\"hello\">Hello</h1>\n<p><del>old</del> new</p>\n");
//! assert_eq!(document.title(), Some("Hello"));
//! ```

#![warn(missing_docs)]

mod document;
mod error;
mod event;
mod format;
mod front_matter;
mod html;
mod options;
mod parse;
mod sanitize;
mod slug;

pub use document::{Document, Heading};
pub use error::{Error, Result};
pub use event::{Alignment, Event, Span, Tag};
pub use format::{FormatOptions, ListMarker, format_markdown};
pub use front_matter::split_front_matter;
pub use html::{extract_headings, extract_title, to_markdown};
pub use options::{
    CodeBlockStyle, CodeFence, ComrakOptions, HeadingStyle, HrStyle, HtmdOptions, HtmlEngine,
    HtmlToMarkdownOptions, LineBreak, LinkReferenceStyle, LinkStyle, MarkdownEngine,
    MarkdownOptions, TranslationMode,
};
pub use parse::{events, render};
pub use sanitize::{SanitizeOptions, SanitizePreset, sanitize};
pub use slug::github_slug;
