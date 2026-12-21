//! Building the event dataclasses of `mkconvert.events`.

use mkconvert::{Alignment, Event, Span, Tag};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyList, PyTuple};

type ClassAndInstance = (Py<PyAny>, Option<Py<PyAny>>);

/// Per name in `NAMES`: the class, and its one instance if it has no fields. The instances are
/// immutable, so all events share them.
static CLASSES: PyOnceLock<Vec<ClassAndInstance>> = PyOnceLock::new();

macro_rules! classes {
    ($($name:ident)+) => {
        #[derive(Clone, Copy)]
        enum Class { $($name,)+ }
        const NAMES: &[&str] = &[$(stringify!($name),)+];
    };
}

classes! {
    Start End Text Code CodeBlock SoftBreak HardBreak ThematicBreak Html TaskListMarker Math
    FootnoteReference Span Paragraph Heading BlockQuote Alert List ListItem Emphasis Strong
    Strikethrough Superscript Subscript Mark Link Image Table TableHead TableBody TableRow
    TableCell FootnoteDefinition DefinitionList DefinitionTerm DefinitionDescription
}

struct Builder<'py> {
    py: Python<'py>,
    classes: &'py [ClassAndInstance],
}

/// The events as Python objects, or `(event, span)` tuples.
pub fn to_python(
    py: Python<'_>,
    events: Vec<(Event, Span)>,
    spans: bool,
) -> PyResult<Bound<'_, PyList>> {
    let classes = CLASSES.get_or_try_init(py, || {
        let module = py.import("mkconvert.events")?;
        let classes = NAMES.iter().map(|name| {
            let class = module.getattr(*name)?;
            let fields = class.getattr("__dataclass_fields__")?.len()?;
            let instance = if fields == 0 {
                Some(class.call0()?.unbind())
            } else {
                None
            };
            Ok((class.unbind(), instance))
        });
        classes.collect::<PyResult<_>>()
    })?;
    let builder = Builder { py, classes };
    let list = PyList::empty(py);
    for (event, span) in events {
        let event = builder.event(event)?;
        if spans {
            let span = builder.make(Class::Span, (span.start, span.end))?;
            list.append((event, span))?;
        } else {
            list.append(event)?;
        }
    }
    Ok(list)
}

impl<'py> Builder<'py> {
    fn make(
        &self,
        class: Class,
        args: impl IntoPyObject<'py, Target = PyTuple, Output = Bound<'py, PyTuple>, Error = PyErr>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let args = args.into_pyobject(self.py)?;
        self.classes[class as usize].0.bind(self.py).call1(args)
    }

    fn plain(&self, class: Class) -> PyResult<Bound<'py, PyAny>> {
        match &self.classes[class as usize] {
            (_, Some(instance)) => Ok(instance.bind(self.py).clone()),
            (class, None) => class.bind(self.py).call0(),
        }
    }

    fn event(&self, event: Event) -> PyResult<Bound<'py, PyAny>> {
        match event {
            Event::Start(tag) => self.make(Class::Start, (self.tag(tag)?,)),
            Event::End(tag) => self.make(Class::End, (self.tag(tag)?,)),
            Event::Text(text) => self.make(Class::Text, (text,)),
            Event::Code(text) => self.make(Class::Code, (text,)),
            Event::CodeBlock { code, info } => self.make(Class::CodeBlock, (code, info)),
            Event::SoftBreak => self.plain(Class::SoftBreak),
            Event::HardBreak => self.plain(Class::HardBreak),
            Event::ThematicBreak => self.plain(Class::ThematicBreak),
            Event::Html { html, block } => self.make(Class::Html, (html, block)),
            Event::TaskListMarker { checked } => self.make(Class::TaskListMarker, (checked,)),
            Event::Math { text, display } => self.make(Class::Math, (text, display)),
            Event::FootnoteReference { label } => self.make(Class::FootnoteReference, (label,)),
        }
    }

    fn tag(&self, tag: Tag) -> PyResult<Bound<'py, PyAny>> {
        match tag {
            Tag::Paragraph => self.plain(Class::Paragraph),
            Tag::Heading { level, id } => self.make(Class::Heading, (level, id)),
            Tag::BlockQuote => self.plain(Class::BlockQuote),
            Tag::Alert { kind, title } => self.make(Class::Alert, (kind, title)),
            Tag::List { ordered, start } => self.make(Class::List, (ordered, start)),
            Tag::ListItem => self.plain(Class::ListItem),
            Tag::Emphasis => self.plain(Class::Emphasis),
            Tag::Strong => self.plain(Class::Strong),
            Tag::Strikethrough => self.plain(Class::Strikethrough),
            Tag::Superscript => self.plain(Class::Superscript),
            Tag::Subscript => self.plain(Class::Subscript),
            Tag::Mark => self.plain(Class::Mark),
            Tag::Link { url, title } => self.make(Class::Link, (url, title)),
            Tag::Image { url, title } => self.make(Class::Image, (url, title)),
            Tag::Table { alignments } => {
                let alignments = PyTuple::new(self.py, alignments.into_iter().map(alignment))?;
                self.make(Class::Table, (alignments,))
            }
            Tag::TableHead => self.plain(Class::TableHead),
            Tag::TableBody => self.plain(Class::TableBody),
            Tag::TableRow => self.plain(Class::TableRow),
            Tag::TableCell { header, align } => {
                self.make(Class::TableCell, (header, alignment(align)))
            }
            Tag::FootnoteDefinition { label } => self.make(Class::FootnoteDefinition, (label,)),
            Tag::DefinitionList => self.plain(Class::DefinitionList),
            Tag::DefinitionTerm => self.plain(Class::DefinitionTerm),
            Tag::DefinitionDescription => self.plain(Class::DefinitionDescription),
        }
    }
}

fn alignment(alignment: Option<Alignment>) -> Option<&'static str> {
    alignment.map(|alignment| match alignment {
        Alignment::Left => "left",
        Alignment::Center => "center",
        Alignment::Right => "right",
    })
}
