//! Cleaning HTML with ammonia.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use ammonia::Builder;

use crate::nesting::{self, Kind, with_stack};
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
    /// Put this in front of every id that doesn't start with it, and where attributes refer to ids:
    /// `#` links, `headers` of table cells, `for`, `aria-labelledby` etc.
    pub id_prefix: String,
    /// More tags to let through.
    ///
    /// `script` and `style` are always removed.
    pub extra_tags: Vec<String>,
    /// More attributes to let through, per tag; `*` means all tags.
    ///
    /// Links get `rel="noopener noreferrer"`, unless `rel` is one of the attributes for `a` or `*`:
    /// then they keep their own.
    pub extra_attributes: HashMap<String, Vec<String>>,
}

impl Default for SanitizeOptions {
    fn default() -> Self {
        Self {
            preset: SanitizePreset::Default,
            id_prefix: String::new(),
            extra_tags: Vec::new(),
            extra_attributes: HashMap::new(),
        }
    }
}

/// Removed with their content. ammonia panics if they are allowed.
const REMOVED_TAGS: [&str; 2] = ["script", "style"];

/// Attributes with one or more ids. Only `headers` of table cells is allowed by default.
const ID_LISTS: [&str; 13] = [
    "headers",
    "for",
    "form",
    "list",
    "itemref",
    "aria-activedescendant",
    "aria-controls",
    "aria-describedby",
    "aria-details",
    "aria-errormessage",
    "aria-flowto",
    "aria-labelledby",
    "aria-owns",
];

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
/// Ids can shadow global JavaScript names (DOM clobbering). [`SanitizePreset::Default`] drops them;
/// if you keep them, set [`SanitizeOptions::id_prefix`]. The `heading_id_prefix` of the Markdown
/// options is not enough: it leaves out the ids in raw HTML and those of footnotes.
///
/// HTML with elements nested more than 512 levels deep is not cleaned, but escaped, so that its source
/// is shown. The same goes for hundreds of unclosed elements that a parser would repeat in every
/// paragraph, for a tag with thousands of attributes, and for hundreds of kilobytes of `&`.
#[must_use]
pub fn sanitize(html: &str, options: &SanitizeOptions) -> String {
    if nesting::is_excessive(html, Kind::Fragment) {
        return html
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
    }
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
    let extra_tags = options.extra_tags.iter().map(String::as_str);
    builder.add_tags(extra_tags.filter(|tag| !REMOVED_TAGS.contains(tag)));
    for (tag, attributes) in &options.extra_attributes {
        if REMOVED_TAGS.contains(&tag.as_str()) {
            continue;
        }
        if matches!(tag.as_str(), "a" | "*") && attributes.iter().any(|name| name == "rel") {
            builder.link_rel(None); // ammonia allows only one of the two
        }
        allow(&mut builder, tag, attributes.iter().map(String::as_str));
    }
    if !options.id_prefix.is_empty() {
        let prefix = &options.id_prefix;
        builder.id_prefix(Some(prefix));
        let prefix = prefix.clone();
        builder.attribute_filter(move |tag, attribute, value| {
            Some(prefix_references(&prefix, tag, attribute, value))
        });
    }
    with_stack(|| builder.clean(html).to_string())
}

/// The value of an attribute that refers to ids, with `prefix` in front of them.
fn prefix_references<'a>(prefix: &str, tag: &str, attribute: &str, value: &'a str) -> Cow<'a, str> {
    match attribute {
        "href" | "usemap" => {
            // Browsers ignore spaces before a URL.
            let url = value.trim_start_matches(|c: char| c <= ' ');
            match url.strip_prefix('#') {
                Some(id) if !id.is_empty() && !id.starts_with(prefix) => {
                    Cow::Owned(format!("#{prefix}{id}"))
                }
                _ => Cow::Borrowed(value),
            }
        }
        // Links lead to these, too.
        "name" if matches!(tag, "a" | "map") && !value.starts_with(prefix) => {
            Cow::Owned(format!("{prefix}{value}"))
        }
        _ if ID_LISTS.contains(&attribute) => {
            let ids = value.split_ascii_whitespace().map(|id| {
                let missing = if id.starts_with(prefix) { "" } else { prefix };
                format!("{missing}{id}")
            });
            Cow::Owned(ids.collect::<Vec<_>>().join(" "))
        }
        _ => Cow::Borrowed(value),
    }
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
    fn ids_and_links_to_them_are_prefixed() {
        let options = SanitizeOptions {
            preset: SanitizePreset::Markdown,
            id_prefix: "u-".into(),
            ..Default::default()
        };
        for (html, expected) in [
            ("<h1 id=\"a\">A</h1>", "<h1 id=\"u-a\">A</h1>"),
            ("<h1 id=\"u-a\">A</h1>", "<h1 id=\"u-a\">A</h1>"),
            ("<div id></div>", "<div id=\"u-\"></div>"),
        ] {
            assert_eq!(sanitize(html, &options), expected);
        }
        for (href, expected) in [
            ("#a", "#u-a"),
            ("#u-a", "#u-a"),
            ("#", "#"),
            ("p.html#a", "p.html#a"),
            ("https://e.org/#a", "https://e.org/#a"),
            (" \n#a", "#u-a"),
        ] {
            assert_eq!(
                sanitize(&format!("<a href=\"{href}\">x</a>"), &options),
                format!("<a href=\"{expected}\" rel=\"noopener noreferrer\">x</a>")
            );
        }
        let cell = "<table><tbody><tr><td headers=\"a u-b  c\">x</td></tr></tbody></table>";
        let prefixed = cell.replace("a u-b  c", "u-a u-b u-c");
        assert_eq!(sanitize(cell, &options), prefixed);
        assert_eq!(sanitize(&prefixed, &options), prefixed);
        // Text that looks like a link to an id, in other attributes.
        let html = "<img title=\"#a\" alt=\"#a\">";
        assert_eq!(sanitize(html, &options), html);
    }

    #[test]
    fn references_in_extra_attributes_are_prefixed() {
        let names = ["name", "for", "aria-labelledby", "usemap"];
        let options = SanitizeOptions {
            id_prefix: "u-".into(),
            extra_tags: vec!["label".into()],
            extra_attributes: HashMap::from([(
                "*".into(),
                names.into_iter().map(String::from).collect(),
            )]),
            ..Default::default()
        };
        for (html, expected) in [
            ("<label for=\"a\"></label>", "<label for=\"u-a\"></label>"),
            (
                "<p aria-labelledby=\"a b\"></p>",
                "<p aria-labelledby=\"u-a u-b\"></p>",
            ),
            ("<map name=\"a\"></map>", "<map name=\"u-a\"></map>"),
            ("<img usemap=\"#a\">", "<img usemap=\"#u-a\">"),
            ("<p name=\"a\"></p>", "<p name=\"a\"></p>"),
        ] {
            assert_eq!(sanitize(html, &options), expected);
        }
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

    #[test]
    fn links_can_keep_their_rel() {
        let html = "<a rel=\"me\" href=\"https://e.org\">x</a>";
        for tag in ["a", "*"] {
            let options = SanitizeOptions {
                extra_attributes: HashMap::from([(tag.into(), vec!["rel".into()])]),
                ..Default::default()
            };
            assert!(sanitize(html, &options).contains("rel=\"me\""), "{tag}");
        }
        let html = sanitize(html, &SanitizeOptions::default());
        assert!(html.contains("rel=\"noopener noreferrer\""), "{html}");
    }

    #[test]
    fn excessive_nesting_is_escaped() {
        let nested = |open: &str, close: &str, depth| {
            format!("{}a &amp; b{}", open.repeat(depth), close.repeat(depth))
        };
        for (open, close) in [
            ("<blockquote>", "</blockquote>"),
            ("<div>", ""),
            ("<p><table><td></p>", ""),
        ] {
            assert!(markdown(&nested(open, close, 100)).contains('<'), "{open}");
            let html = nested(open, close, 100_000);
            let clean = markdown(&html);
            assert!(!clean.contains('<'), "{open}");
            assert!(clean.contains("a &amp;amp; b"), "{open}");
        }
        // Each paragraph would get all of the `<b>` before it.
        let html: String = (0..20_000).map(|i| format!("<p><b id=\"{i}\">x")).collect();
        assert!(!markdown(&html).contains('<'));
        let html = format!("{}{}", "<b title=x>".repeat(3), "<p>x".repeat(50_000));
        assert!(markdown(&html).starts_with("<b title=\"x\">"));
    }

    #[test]
    fn scripts_and_styles_cannot_be_allowed() {
        for tag in REMOVED_TAGS {
            let options = SanitizeOptions {
                extra_tags: vec![tag.into(), "video".into()],
                extra_attributes: HashMap::from([(tag.into(), vec!["src".into()])]),
                ..Default::default()
            };
            let html = format!("<{tag} src=\"x\">x</{tag}><video></video>");
            assert_eq!(sanitize(&html, &options), "<video></video>");
        }
    }
}
