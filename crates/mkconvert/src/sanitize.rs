//! Cleaning HTML with ammonia.

use std::collections::{HashMap, HashSet};

use ammonia::Builder;

use crate::options::named_enum;

named_enum! {
    /// What [`sanitize`] lets through.
    SanitizePreset {
        /// ammonia's defaults: no ids, classes or checkboxes.
        Default = "default",
        /// Also what Markdown engines produce: ids, classes, titles, task list checkboxes, table
        /// alignment, footnote sections and math markup.
        Markdown = "markdown",
    }
}

/// Options for [`sanitize`].
#[derive(Debug, Clone)]
pub struct SanitizeOptions {
    /// What is let through.
    pub preset: SanitizePreset,
    /// More tags to let through.
    pub extra_tags: Vec<String>,
    /// More attributes to let through, per tag; `*` means all tags.
    pub extra_attributes: HashMap<String, Vec<String>>,
}

impl Default for SanitizeOptions {
    fn default() -> Self {
        Self {
            preset: SanitizePreset::Default,
            extra_tags: Vec::new(),
            extra_attributes: HashMap::new(),
        }
    }
}

const MARKDOWN_TAGS: [&str; 2] = ["input", "section"];

const MARKDOWN_ATTRIBUTES: [(&str, &[&str]); 11] = [
    ("*", &["id", "class"]),
    (
        "a",
        &[
            "title",
            "aria-label",
            "data-footnote-ref",
            "data-footnote-backref",
        ],
    ),
    ("img", &["title"]),
    ("abbr", &["title"]),
    ("pre", &["lang"]),
    ("code", &["data-math-style"]),
    ("span", &["data-math-style"]),
    ("section", &["data-footnotes"]),
    // only `text-align` survives
    ("th", &["style"]),
    ("td", &["style"]),
    // every `<input>` becomes a disabled checkbox
    ("input", &["checked"]),
];

/// Remove everything from `html` that isn't allowed, always including scripts, event handlers
/// and `javascript:` URLs.
///
/// Ids can shadow global JavaScript names (DOM clobbering); if that matters, prefix them with
/// [`MarkdownOptions::heading_id_prefix`](crate::MarkdownOptions::heading_id_prefix).
#[must_use]
pub fn sanitize(html: &str, options: &SanitizeOptions) -> String {
    let mut builder = Builder::default();
    if options.preset == SanitizePreset::Markdown {
        builder.add_tags(MARKDOWN_TAGS);
        for (tag, attributes) in MARKDOWN_ATTRIBUTES {
            allow(&mut builder, tag, attributes.iter().copied());
        }
        builder.set_tag_attribute_value("input", "type", "checkbox");
        builder.set_tag_attribute_value("input", "disabled", "");
        builder.filter_style_properties(HashSet::from(["text-align"]));
    }
    builder.add_tags(options.extra_tags.iter().map(String::as_str));
    for (tag, attributes) in &options.extra_attributes {
        allow(&mut builder, tag, attributes.iter().map(String::as_str));
    }
    builder.clean(html).to_string()
}

fn allow<'a>(
    builder: &mut Builder<'a>,
    tag: &'a str,
    attributes: impl IntoIterator<Item = &'a str>,
) {
    if tag == "*" {
        builder.add_generic_attributes(attributes);
    } else {
        builder.add_tag_attributes(tag, attributes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn markdown(html: &str) -> String {
        let options = SanitizeOptions {
            preset: SanitizePreset::Markdown,
            ..Default::default()
        };
        sanitize(html, &options)
    }

    #[test]
    fn removes_dangerous_html() {
        let html =
            "<h1 id=\"a\" onclick=\"x()\">A</h1><script>x</script><a href=\"javascript:x\">l</a>";
        assert_eq!(
            sanitize(html, &SanitizeOptions::default()),
            "<h1>A</h1><a rel=\"noopener noreferrer\">l</a>"
        );
        assert_eq!(
            markdown(html),
            "<h1 id=\"a\">A</h1><a rel=\"noopener noreferrer\">l</a>"
        );
    }

    #[test]
    fn inputs_are_disabled_checkboxes() {
        let html = markdown("<input type=\"text\" name=\"x\" value=\"y\"><input checked>");
        assert_eq!(html.matches("type=\"checkbox\"").count(), 2, "{html}");
        assert_eq!(html.matches("disabled").count(), 2, "{html}");
        assert!(
            !html.contains("name=") && !html.contains("value="),
            "{html}"
        );
    }

    #[test]
    fn style_is_only_text_align() {
        let html =
            markdown("<table><tr><td style=\"text-align: left; color: red\">x</td></tr></table>");
        assert!(html.contains("text-align"), "{html}");
        assert!(!html.contains("color"), "{html}");
    }

    #[test]
    fn extras_are_allowed() {
        let options = SanitizeOptions {
            extra_tags: vec!["video".into()],
            extra_attributes: HashMap::from([("*".into(), vec!["role".into()])]),
            ..Default::default()
        };
        assert_eq!(
            sanitize("<video role=\"x\" id=\"y\"></video>", &options),
            "<video role=\"x\"></video>"
        );
    }
}
