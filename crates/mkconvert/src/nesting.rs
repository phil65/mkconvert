//! Which HTML costs far more time and memory than its size suggests.

use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;

use html5ever::interface::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{Attribute, ParseOpts, QualName, local_name, ns, parse_document, parse_fragment};

/// The deepest nesting that is processed; browsers stop at 512, too.
pub(crate) const MAX_DEPTH: usize = 512;

/// What the parser needs itself, e.g. for `<html>` and `<body>`.
const SPARE: usize = 16;

/// The limits are looked at after this many bytes.
const CHUNK: usize = 1024;

/// How HTML is parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(all(feature = "html", feature = "sanitize")), allow(dead_code))]
pub(crate) enum Kind {
    /// A whole page, as htmd does it.
    Document,
    /// The content of a `<div>`, as ammonia does it.
    Fragment,
}

/// Whether elements are nested more than [`MAX_DEPTH`] levels deep, or unclosed ones repeated so
/// often that the document would be many times larger than `html`.
///
/// An HTML5 parser looks through all open elements for many tags: without a limit the time grows
/// with the square of the size. It also opens unclosed `<b>`, `<font>` etc. again in every paragraph.
pub(crate) fn is_excessive(html: &str, kind: Kind) -> bool {
    limit(html, kind).is_some()
}

/// `html` up to about where it becomes [excessive](is_excessive).
#[cfg_attr(not(feature = "html"), allow(dead_code))]
pub(crate) fn readable(html: &str, kind: Kind) -> &str {
    limit(html, kind).map_or(html, |end| &html[..end])
}

/// How far the parser got when `html` became excessive.
fn limit(html: &str, kind: Kind) -> Option<usize> {
    let meter = Meter::default();
    let load = Rc::clone(&meter.load);
    let options = ParseOpts::default();
    let mut parser = match kind {
        Kind::Document => parse_document(meter, options),
        Kind::Fragment => {
            let div = QualName::new(None, ns!(html), local_name!("div"));
            parse_fragment(meter, options, div, Vec::new(), false)
        }
    };
    let max_size = 100_000 + html.len() * 10;
    let mut end = 0;
    while end < html.len() {
        let start = end;
        end = html.floor_char_boundary(start + CHUNK);
        parser.process(StrTendril::from(&html[start..end]));
        if load.open.get() > MAX_DEPTH + SPARE || load.size.get() > max_size {
            return Some(end);
        }
    }
    None
}

/// What the parser has done so far.
#[derive(Default)]
struct Load {
    /// The elements that the parser holds: open ones, and unclosed ones it will open again.
    open: Cell<usize>,
    /// The size of all start tags.
    size: Cell<usize>,
}

/// An element, without a tree around it: only the parser keeps it alive.
struct Element {
    name: QualName,
    integration_point: bool,
    load: Rc<Load>,
}

impl Drop for Element {
    fn drop(&mut self) {
        self.load.open.update(|open| open - 1);
    }
}

/// Follows what an HTML parser does without building the document.
#[derive(Default)]
struct Meter {
    load: Rc<Load>,
}

impl Meter {
    fn element(&self, name: QualName, integration_point: bool) -> Rc<Element> {
        self.load.open.update(|open| open + 1);
        Rc::new(Element {
            name,
            integration_point,
            load: Rc::clone(&self.load),
        })
    }

    /// For what is no element, but needs a handle.
    fn other(&self) -> Rc<Element> {
        self.element(QualName::new(None, ns!(), local_name!("")), false)
    }
}

impl TreeSink for Meter {
    type Handle = Rc<Element>;
    type Output = ();
    type ElemName<'a> = &'a QualName;

    fn create_element(
        &self,
        name: QualName,
        attrs: Vec<Attribute>,
        flags: ElementFlags,
    ) -> Rc<Element> {
        let attributes = attrs.iter().map(|a| a.name.local.len() + a.value.len() + 4);
        let size = name.local.len() + 2 + attributes.sum::<usize>();
        self.load.size.update(|all| all + size);
        self.element(name, flags.mathml_annotation_xml_integration_point)
    }

    fn elem_name<'a>(&'a self, target: &'a Rc<Element>) -> &'a QualName {
        &target.name
    }

    fn same_node(&self, x: &Rc<Element>, y: &Rc<Element>) -> bool {
        Rc::ptr_eq(x, y)
    }

    fn is_mathml_annotation_xml_integration_point(&self, handle: &Rc<Element>) -> bool {
        handle.integration_point
    }

    fn get_document(&self) -> Rc<Element> {
        self.other()
    }

    fn create_comment(&self, _: StrTendril) -> Rc<Element> {
        self.other()
    }

    fn create_pi(&self, _: StrTendril, _: StrTendril) -> Rc<Element> {
        self.other()
    }

    fn get_template_contents(&self, _: &Rc<Element>) -> Rc<Element> {
        self.other()
    }

    fn finish(self) {}
    fn parse_error(&self, _: Cow<'static, str>) {}
    fn append(&self, _: &Rc<Element>, _: NodeOrText<Rc<Element>>) {}
    fn append_based_on_parent_node(
        &self,
        _: &Rc<Element>,
        _: &Rc<Element>,
        _: NodeOrText<Rc<Element>>,
    ) {
    }
    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}
    fn set_quirks_mode(&self, _: QuirksMode) {}
    fn append_before_sibling(&self, _: &Rc<Element>, _: NodeOrText<Rc<Element>>) {}
    fn add_attrs_if_missing(&self, _: &Rc<Element>, _: Vec<Attribute>) {}
    fn remove_from_parent(&self, _: &Rc<Element>) {}
    fn reparent_children(&self, _: &Rc<Element>, _: &Rc<Element>) {}
}

#[cfg(test)]
mod tests {
    use super::{Kind, is_excessive, readable};

    #[test]
    fn levels() {
        // How often each can be repeated: only elements that stay open, or are opened again, count.
        for (html, fine, too_deep) in [
            ("<div>", 500, 530),
            ("<p>a<br>", 20_000, usize::MAX),
            ("<ul><li>a<li>b</ul>", 20_000, usize::MAX),
            ("<svg><path/><g></g></svg>", 20_000, usize::MAX),
            ("<b><i>x</p>", 250, 265),
            ("<table><tr><td>", 125, 135),
            ("<template><p>", 125, 265),
        ] {
            for kind in [Kind::Document, Kind::Fragment] {
                assert!(!is_excessive(&html.repeat(fine), kind), "{html}");
                if too_deep < usize::MAX {
                    assert!(is_excessive(&html.repeat(too_deep), kind), "{html}");
                }
            }
        }
    }

    #[test]
    fn reads_up_to_the_limit() {
        let deep = "é<div>".repeat(100_000);
        let part = readable(&deep, Kind::Document);
        assert!((3_500..10_000).contains(&part.len()), "{}", part.len());
        assert_eq!(readable("<p>é", Kind::Document), "<p>é");
    }
}
