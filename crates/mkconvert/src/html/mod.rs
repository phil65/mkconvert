//! HTML → Markdown, one module per engine, and reading headings from HTML.

mod handlers;
mod headings;
mod htmd;
mod mdream;
mod page;
mod raw;
mod underscores;

pub use headings::{extract_headings, extract_title};
pub use page::{HtmlPage, convert_page};

use underscores::Underscores;

use crate::nesting::with_stack;
use crate::{HtmlEngine, HtmlToMarkdownOptions, Result, TranslationMode, split_front_matter};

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
    with_stack(|| {
        let hidden = Underscores::hide(html, options);
        let markdown = match engine {
            HtmlEngine::Mdream => mdream::convert(&hidden.html, options),
            HtmlEngine::Htmd => htmd::convert(&hidden.html, options)?,
        };
        Ok(finish(markdown, &hidden, engine, options))
    })
}

/// What the engines don't do: text stays text, all line ends are `\n`, a rule at the start is not the
/// start of front matter, and there is one line end after it.
fn finish(
    markdown: String,
    hidden: &Underscores<'_>,
    engine: HtmlEngine,
    options: &HtmlToMarkdownOptions,
) -> String {
    let mut markdown = hidden.restore(markdown);
    if markdown.contains('\r') {
        // From `&#13;`. Alone it's a line end for some parsers, so that the next line would have
        // no `> ` or indentation.
        markdown = markdown.replace("\r\n", "\n").replace('\r', " ");
    }
    if split_front_matter(&markdown).0.is_some() {
        markdown = markdown.replacen("---", "***", 1);
    }
    let keeps_html =
        engine == HtmlEngine::Htmd && options.htmd.translation_mode == TranslationMode::Faithful;
    if !keeps_html {
        markdown = raw::escape_tags_of_text(markdown, engine);
    }
    markdown.truncate(markdown.trim_end_matches(['\n', '\r']).len());
    if !markdown.is_empty() {
        markdown.push('\n');
    }
    markdown
}
