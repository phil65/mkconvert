//! Reading headings from any HTML.

use htmd::HtmlToMarkdown;
use htmd::node::{Node, Tree};

use crate::Heading;
use crate::nesting::{self, Kind};

/// All `<h1>` to `<h6>` of `html` in document order, with an HTML5 parser.
///
/// The headings of rendered Markdown are in [`Document::headings`](crate::Document::headings).
/// Those after elements nested more than 512 levels deep are left out.
#[must_use]
pub fn extract_headings(html: &str) -> Vec<Heading> {
    let Some(tree) = tree(html) else {
        return Vec::new();
    };
    let mut headings = Vec::new();
    // `find` visits every node in document order.
    tree.root().find(|node| {
        if let Some(level) = heading_level(node) {
            headings.push(Heading {
                level,
                text: text(node),
                id: node.attr("id").map(|id| id.as_ref().to_owned()),
            });
        }
        false
    });
    headings
}

/// The text of the first `<h1>` of `html`.
#[must_use]
pub fn extract_title(html: &str) -> Option<String> {
    let headings = extract_headings(html);
    headings.into_iter().find(|h| h.level == 1).map(|h| h.text)
}

/// `html` as an HTML5 parser reads it, up to where that would take very long.
pub(super) fn tree(html: &str) -> Option<Tree> {
    let html = nesting::readable(html, Kind::Document);
    // Reading from memory does not fail.
    HtmlToMarkdown::new().html_to_tree(html).ok()
}

fn heading_level(node: &Node<'_>) -> Option<u8> {
    match node.tag_name()?.as_bytes() {
        [b'h', level @ b'1'..=b'6'] => Some(level - b'0'),
        _ => None,
    }
}

/// The visible text in `element` with collapsed whitespace.
pub(super) fn text(element: &Node<'_>) -> String {
    let mut text = String::new();
    element.find(|node| {
        if let Some(part) = node.text() {
            text.push_str(part.as_ref());
        } else if node.tag_name() == Some("br") {
            text.push(' ');
        }
        false
    });
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::{extract_headings, extract_title};

    #[test]
    fn reads_headings() {
        let html = "<h2>B</h2><div><h1 id='x'>A <em>b</em>&amp;<br>c</h1></div><p>t</p>";
        let headings = extract_headings(html);
        assert_eq!(headings.len(), 2);
        assert_eq!((headings[0].level, headings[0].text.as_str()), (2, "B"));
        assert_eq!(headings[1].text, "A b& c");
        assert_eq!(headings[1].id.as_deref(), Some("x"));
        assert_eq!(extract_title(html).as_deref(), Some("A b& c"));
        assert_eq!(extract_title("<p>x</p>"), None);
    }

    #[test]
    fn headings_are_read_up_to_the_limit() {
        let html = format!("<h1>a</h1>{}<h2>b</h2>", "<div>".repeat(100_000));
        let headings = extract_headings(&html);
        assert_eq!(headings.len(), 1);
        assert_eq!(headings[0].text, "a");
        assert_eq!(extract_title(&html).as_deref(), Some("a"));
    }
}
