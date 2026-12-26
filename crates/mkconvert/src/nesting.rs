//! Which HTML costs far more time and memory than its size suggests.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use html5ever::interface::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{
    Attribute, LocalName, ParseOpts, QualName, local_name, ns, parse_document, parse_fragment,
};

/// The deepest nesting that is processed; browsers stop at 512, too.
pub(crate) const MAX_DEPTH: usize = 512;

/// What the parser needs itself, e.g. for `<html>` and `<body>`.
const SPARE: usize = 16;

/// The limits are looked at before each `<`, and after this many bytes.
const CHUNK: usize = 1024;

/// The most attributes of one tag. The parser compares each with all before it.
const MAX_ATTRIBUTES: usize = 2000;

/// The most comparisons for the attributes of repeated `<html>` and `<body>` tags, which belong to one
/// element.
const MAX_MERGED: usize = 5_000_000;

/// The most bytes that are searched to escape the text of the result: each `&` costs a search up to
/// the end of its text. This many take a second or two.
const MAX_SEARCHED: usize = 40_000_000_000;

/// Runs `f` with enough stack for [`MAX_DEPTH`] levels: the engines recurse into elements. That takes up
/// to about 1 MB, in a debug build several, and a thread may have less (the main one on Windows has 1 MB).
pub(crate) fn with_stack<T>(f: impl FnOnce() -> T) -> T {
    stacker::maybe_grow(6 << 20, 8 << 20, f)
}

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
/// often that the document would be many times larger than `html`, or a tag has more than
/// [`MAX_ATTRIBUTES`].
///
/// An HTML5 parser looks through all open elements for many tags: without a limit the time grows
/// with the square of the size. It also opens unclosed `<b>`, `<font>` etc. again in every paragraph.
/// The same goes for the attributes of a tag, and for a [`Kind::Fragment`] with a megabyte of `&`.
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
    let input = StrTendril::from(html);
    let mut token = Token::default();
    let mut end = 0;
    while end < html.len() {
        let start = end;
        end = html.floor_char_boundary(start + CHUNK);
        let next = html.as_bytes()[start + 1..end].iter();
        if let Some(length) = next.clone().position(|byte| *byte == b'<') {
            end = start + 1 + length;
        }
        load.is_silent.set(true);
        #[expect(clippy::cast_possible_truncation, reason = "a tendril is not longer")]
        parser.process(input.subtendril(start as u32, (end - start) as u32));
        // The parser only shows a tag when it's complete.
        if !load.is_silent.get() || token.has_ended() {
            token = Token::start(&html[start..end]);
        } else {
            token.read(&html[start..end]);
        }
        if token.attributes > MAX_ATTRIBUTES
            || load.open.get() > MAX_DEPTH + SPARE
            || load.size.get() > max_size
            || load.attributes.get() > MAX_ATTRIBUTES
            || load.merged.get() > MAX_MERGED
            || (kind == Kind::Fragment && load.searched.get() > MAX_SEARCHED)
        {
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
    /// The attributes of the tag with the most of them.
    attributes: Cell<usize>,
    /// The comparisons for the attributes of repeated `<html>` and `<body>` tags.
    merged: Cell<usize>,
    /// The bytes that are searched to escape all text.
    searched: Cell<usize>,
    /// Whether nothing has come from the parser since this was set.
    is_silent: Cell<bool>,
}

/// A tag or comment that may not have ended yet, with the attributes so far.
#[derive(Default)]
struct Token {
    place: Option<Place>,
    attributes: usize,
}

/// A place in a tag, as in the [HTML standard](https://html.spec.whatwg.org/#tokenization), or where
/// there are no attributes.
#[derive(Clone, Copy)]
enum Place {
    TagName,
    BeforeName,
    Name,
    AfterName,
    BeforeValue,
    Value,
    Quoted(u8),
    Doctype,
    Comment,
}

impl Token {
    /// The one at the start of `html`, if any. There is no `<` further on in it.
    fn start(html: &str) -> Self {
        let Some(rest) = html.strip_prefix('<') else {
            return Self::default();
        };
        let name = rest.strip_prefix('/').unwrap_or(rest);
        let is_doctype = |name: &[u8]| name.eq_ignore_ascii_case(b"!doctype");
        let place = if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            Place::TagName
        } else if rest.as_bytes().get(..8).is_some_and(is_doctype) {
            Place::Doctype
        } else if rest.starts_with(['!', '?', '/']) {
            Place::Comment
        } else {
            return Self::default();
        };
        let mut token = Self {
            place: Some(place),
            attributes: 0,
        };
        token.read(name);
        token
    }

    fn has_ended(&self) -> bool {
        self.place.is_none()
    }

    fn read(&mut self, html: &str) {
        for byte in html.bytes() {
            let Some(place) = self.place else {
                return;
            };
            let is_space = matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c');
            self.place = Some(match (place, byte) {
                (Place::Comment, _) => return, // the parser shows its end
                (Place::Quoted(quote), _) if byte == quote => Place::BeforeName,
                (Place::Quoted(_), _) => place,
                (_, b'>') => {
                    self.place = None;
                    return;
                }
                (Place::Doctype, _) => place,
                (Place::BeforeValue, b'"' | b'\'') => Place::Quoted(byte),
                (Place::BeforeValue, _) if is_space => place,
                (Place::BeforeValue | Place::Value, _) if !is_space => Place::Value,
                (Place::Name | Place::AfterName, b'=') => Place::BeforeValue,
                (Place::Name | Place::AfterName, _) if is_space => Place::AfterName,
                (_, b'/') => Place::BeforeName,
                _ if is_space => Place::BeforeName,
                (Place::TagName | Place::Name, _) => place,
                _ => {
                    self.attributes += 1;
                    Place::Name
                }
            });
        }
    }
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
    /// The names of the attributes of all `<html>` and `<body>` tags.
    merged: RefCell<HashSet<LocalName>>,
    /// The length of the text the parser is adding to, and what has to be escaped in it.
    text: Cell<(usize, usize)>,
    /// The same for the text in tables, which goes before them.
    moved_text: Cell<(usize, usize)>,
}

impl Meter {
    fn element(&self, name: QualName, integration_point: bool) -> Rc<Element> {
        self.load.is_silent.set(false);
        self.load.open.update(|open| open + 1);
        Rc::new(Element {
            name,
            integration_point,
            load: Rc::clone(&self.load),
        })
    }

    /// The time to escape a text: from each `&`, the rest is searched for a `<`.
    fn add_text(&self, all: &Cell<(usize, usize)>, text: &str) {
        let escaped = |byte: &&u8| matches!(byte, b'&' | 0xC2);
        let special = text.as_bytes().iter().filter(escaped).count();
        let (len, before) = all.get();
        all.set((len + text.len(), before + special));
        let searched = len * special + text.len() * (before + special);
        self.load.searched.update(|sum| sum + searched);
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
        self.load.attributes.update(|most| most.max(attrs.len()));
        self.element(name, flags.mathml_annotation_xml_integration_point)
    }

    fn elem_name<'a>(&'a self, target: &'a Rc<Element>) -> &'a QualName {
        self.load.is_silent.set(false);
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

    fn append(&self, _: &Rc<Element>, child: NodeOrText<Rc<Element>>) {
        self.load.is_silent.set(false);
        match child {
            NodeOrText::AppendText(text) => self.add_text(&self.text, &text),
            NodeOrText::AppendNode(_) => self.text.set((0, 0)),
        }
    }

    fn append_based_on_parent_node(
        &self,
        _: &Rc<Element>,
        _: &Rc<Element>,
        child: NodeOrText<Rc<Element>>,
    ) {
        if let NodeOrText::AppendText(text) = child {
            self.add_text(&self.moved_text, &text);
        }
    }

    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}
    fn set_quirks_mode(&self, _: QuirksMode) {}

    fn append_before_sibling(&self, _: &Rc<Element>, child: NodeOrText<Rc<Element>>) {
        if let NodeOrText::AppendText(text) = child {
            self.add_text(&self.moved_text, &text);
        }
    }

    fn add_attrs_if_missing(&self, _: &Rc<Element>, attrs: Vec<Attribute>) {
        self.load.is_silent.set(false);
        let mut merged = self.merged.borrow_mut();
        let compared = (merged.len() + 1) * (attrs.len() + 1);
        self.load.merged.update(|all| all + compared);
        merged.extend(attrs.into_iter().map(|a| a.name.local));
    }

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
    fn attributes() {
        let named = |count| -> String { (0..count).map(|i| format!("a{i}='b>' ")).collect() };
        let bare = |count| -> String { (0..count).map(|i| format!("a{i}\n")).collect() };
        for kind in [Kind::Document, Kind::Fragment] {
            for many in [named(1), bare(1)].iter().zip([named(9000), bare(9000)]) {
                let (few, many) = many;
                for before in [
                    "",
                    "<p title=\"<b\">",
                    "<script>a<!--</script>",
                    "&am",
                    "<!doctype a>",
                ] {
                    for tag in ["<p", "</p", "<p a='\"<b'"] {
                        assert!(!is_excessive(&format!("{before}{tag} {few}>x"), kind));
                        let html = format!("{before}{tag} {many}");
                        let part = readable(&html, kind);
                        assert!(part.len() < html.len() / 2, "{before}");
                        assert!(is_excessive(&format!("{html}>x"), kind), "{before}{tag}");
                    }
                }
            }
            // All of them are for one element.
            assert!(!is_excessive(&"<html a=b><body c=d>".repeat(20_000), kind));
        }
        let html: String = (0..20_000).map(|i| format!("<html a{i}=b>")).collect();
        assert!(is_excessive(&html, Kind::Document));
    }

    #[test]
    fn much_text_in_one_place() {
        let words = "a b=\"c\" d='e' ".repeat(20_000);
        for html in [
            format!("<p title='{}'>x", words.replace('\'', "")),
            format!(
                "<p data-json='{{\"a\": \"b<c {}\"}}'>x",
                "d ".repeat(50_000)
            ),
            format!("<p title=\"{}\">x", "a<br>b ".repeat(50_000)),
            format!("<!-- {words} -->x"),
            format!("<!-- <p a=b> a<b {words}</p> -->x"),
            format!("<!doctype html><!doctype html>a &lt;b {words}"),
            format!("<script>if (a<b) {{ {words} }}</script>x"),
            format!("<style>{words}</style>x"),
            format!("<pre>a &lt;b {words}</pre>x"),
            format!("<textarea><p {words}</textarea>x"),
            format!(
                "<img src=\"data:image/png;base64,{}\">x",
                "aB/+\n".repeat(200_000)
            ),
            format!("{}<p>x", " \n".repeat(50_000)),
        ] {
            for kind in [Kind::Document, Kind::Fragment] {
                assert_eq!(readable(&html, kind).len(), html.len(), "{}", &html[..30]);
            }
        }
    }

    #[test]
    fn much_to_escape() {
        let many = "&".repeat(800_000);
        for (html, takes_long) in [
            (many.clone(), true),
            (many.replace("&&", "&</b>"), true),
            (format!("<table>{}", "&<tr>".repeat(400_000)), true),
            ("&<br>".repeat(400_000), false),
            ("a&amp;b ".repeat(20_000), false),
        ] {
            assert_eq!(is_excessive(&html, Kind::Fragment), takes_long);
            assert!(!is_excessive(&html, Kind::Document));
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
