//! HTML → Markdown, one module per engine, and reading headings from HTML.

mod handlers;
mod headings;
mod htmd;
mod mdream;
mod page;

pub use headings::{extract_headings, extract_title};
pub use page::{HtmlPage, convert_page};

use crate::{HtmlEngine, HtmlToMarkdownOptions, Result};

/// Convert HTML to Markdown.
///
/// Options the engine doesn't support are ignored, see [`HtmlEngine::unsupported`].
///
/// ```
/// use mkconvert::{HtmlEngine, HtmlToMarkdownOptions, to_markdown};
///
/// let options = HtmlToMarkdownOptions::default();
/// let markdown = to_markdown("<h1>Hi</h1><p><b>you</b></p>", HtmlEngine::Mdream, &options)?;
/// assert_eq!(markdown, "# Hi\n\n**you**\n");
/// # Ok::<(), mkconvert::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::TooDeep`](crate::Error::TooDeep) if htmd gets elements nested more than 512 levels deep.
pub fn to_markdown(
    html: &str,
    engine: HtmlEngine,
    options: &HtmlToMarkdownOptions,
) -> Result<String> {
    Ok(one_line_end(match engine {
        HtmlEngine::Mdream => mdream::convert(html, options),
        HtmlEngine::Htmd => htmd::convert(html, options)?,
    }))
}

/// One line end after the text, whatever the engine does.
fn one_line_end(mut markdown: String) -> String {
    markdown.truncate(markdown.trim_end_matches(['\n', '\r']).len());
    if !markdown.is_empty() {
        markdown.push('\n');
    }
    markdown
}
