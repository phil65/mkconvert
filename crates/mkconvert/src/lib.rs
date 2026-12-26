//! One API over Rust Markdown engines.
//!
//! - Markdown → HTML ([`render`]) and parse events with source positions ([`events`]) with
//!   [comrak](https://docs.rs/comrak) or [pulldown-cmark](https://docs.rs/pulldown-cmark)
//! - HTML → Markdown ([`to_markdown`]) with [mdream](https://docs.rs/mdream) or
//!   [htmd](https://docs.rs/htmd)
//! - [`format_markdown`] normalizes Markdown, [`sanitize`] cleans HTML
//!
//! The features `markdown`, `html` and `sanitize` (all on by default) select these three parts with
//! their engines. [`MarkdownOptions`] and [`HtmlToMarkdownOptions`] are always there.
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
#[cfg(feature = "markdown")]
mod event;
#[cfg(feature = "markdown")]
mod format;
mod front_matter;
#[cfg(feature = "html")]
mod html;
#[cfg(any(feature = "html", feature = "sanitize"))]
mod nesting;
mod options;
#[cfg(feature = "markdown")]
mod parse;
#[cfg(feature = "sanitize")]
mod sanitize;
#[cfg(feature = "markdown")]
mod slug;

pub use document::{Document, Heading};
pub use error::{Error, Result};
#[cfg(feature = "markdown")]
pub use event::{Alignment, Event, Span, Tag};
#[cfg(feature = "markdown")]
pub use format::{FormatOptions, format_markdown};
pub use front_matter::split_front_matter;
#[cfg(feature = "html")]
pub use html::{HtmlPage, convert_page, extract_headings, extract_title, to_markdown};
pub use options::{
    CodeBlockStyle, CodeFence, ComrakOptions, HeadingStyle, HrStyle, HtmdOptions, HtmlEngine,
    HtmlToMarkdownOptions, LineBreak, LinkReferenceStyle, LinkStyle, ListMarker, MarkdownEngine,
    MarkdownOptions, TranslationMode,
};
#[cfg(feature = "markdown")]
pub use parse::{events, render};
#[cfg(feature = "sanitize")]
pub use sanitize::{SanitizeOptions, SanitizePreset, sanitize};
#[cfg(feature = "markdown")]
pub use slug::github_slug;
