//! Markdown and metadata of a whole HTML page.

use htmd::node::{Node, Tree};

use super::{
    Underscores, finish,
    headings::{text, tree},
};
use crate::nesting::with_stack;
use crate::{HtmlEngine, HtmlToMarkdownOptions, Result};

/// An HTML page as Markdown, with what its `<head>` says about it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct HtmlPage {
    /// The same as [`to_markdown`](crate::to_markdown) returns.
    pub markdown: String,
    /// The text of the first `<title>` that isn't blank; those of SVG images don't count.
    pub title: Option<String>,
    /// Name and content of every `<meta name="..." content="...">` in document order. Names are
    /// lowercase; blank ones are left out.
    pub meta: Vec<(String, String)>,
}

impl HtmlPage {
    /// The first `<meta>` content with this name in any case, e.g. `author` or `description`.
    #[must_use]
    pub fn meta(&self, name: &str) -> Option<&str> {
        let name = name.to_lowercase();
        let (_, content) = self.meta.iter().find(|(n, _)| *n == name)?;
        Some(content)
    }

    fn new(markdown: String, tree: Option<&Tree>) -> Self {
        let mut page = Self {
            markdown,
            ..Self::default()
        };
        let Some(tree) = tree else {
            return page;
        };
        // `find` visits every node in document order, without the inert content of `<template>`.
        tree.root().find(|node| {
            match node.tag_name() {
                Some("title") if page.title.is_none() && !in_svg(node) => {
                    page.title = Some(text(node)).filter(|title| !title.is_empty());
                }
                Some("meta") => {
                    let attr = |name| node.attr(name).map(|value| collapse(value.as_ref()));
                    if let (Some(name), Some(content)) = (attr("name"), attr("content"))
                        && !name.is_empty()
                        && !content.is_empty()
                    {
                        page.meta.push((name.to_lowercase(), content));
                    }
                }
                _ => {}
            }
            false
        });
        page
    }
}

fn in_svg(node: &Node<'_>) -> bool {
    std::iter::successors(node.parent(), Node::parent).any(|n| n.tag_name() == Some("svg"))
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Convert an HTML page to Markdown and read its title and `<meta>` elements.
///
/// They are read from an HTML5 parser's tree, the same for both engines. htmd makes the Markdown from
/// that tree, too; mdream has its own parser, so that the page is parsed twice. What comes after
/// elements nested more than 512 levels deep is not looked at for them.
///
/// ```
/// use mkconvert::{HtmlEngine, HtmlToMarkdownOptions, convert_page};
///
/// let html = "<title>Report</title><meta name=author content=Ada><h1>Hi</h1>";
/// let page = convert_page(html, HtmlEngine::Htmd, &HtmlToMarkdownOptions::default())?;
/// assert_eq!(page.markdown, "# Hi\n");
/// assert_eq!(page.title.as_deref(), Some("Report"));
/// assert_eq!(page.meta("author"), Some("Ada"));
/// # Ok::<(), mkconvert::Error>(())
/// ```
///
/// # Errors
///
/// The same as [`to_markdown`](crate::to_markdown).
pub fn convert_page(
    html: &str,
    engine: HtmlEngine,
    options: &HtmlToMarkdownOptions,
) -> Result<HtmlPage> {
    with_stack(|| {
        let hidden = Underscores::hide(html, options);
        let (markdown, tree) = match engine {
            HtmlEngine::Mdream => (
                super::mdream::convert(&hidden.html, options),
                tree(&hidden.html),
            ),
            HtmlEngine::Htmd => {
                let (markdown, tree) = super::htmd::convert_with_tree(&hidden.html, options)?;
                (markdown, Some(tree))
            }
        };
        let mut page = HtmlPage::new(finish(markdown, &hidden, engine, options), tree.as_ref());
        page.title = page.title.map(|title| hidden.restore(title));
        for (name, content) in &mut page.meta {
            *name = hidden.restore(std::mem::take(name));
            *content = hidden.restore(std::mem::take(content));
        }
        Ok(page)
    })
}
