//! The result of rendering Markdown.

/// A heading of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// 1 to 6.
    pub level: u8,
    /// Visible text: no markup, no footnote references, no image texts.
    pub text: String,
    /// The heading's `id`, if it has one.
    pub id: Option<String>,
}

/// Rendered HTML with what a page around it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The rendered HTML.
    pub html: String,
    /// The unparsed front matter block, if there was one and it wasn't rendered.
    pub front_matter: Option<String>,
    /// All headings in document order.
    pub headings: Vec<Heading>,
}

impl Document {
    /// The text of the first level 1 heading.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        let heading = self.headings.iter().find(|h| h.level == 1)?;
        Some(&heading.text)
    }
}
