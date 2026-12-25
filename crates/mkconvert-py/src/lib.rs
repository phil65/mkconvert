//! Python bindings: the native half of the `mkconvert` package.
//!
//! Options are read from the attributes of the Python dataclasses, events are built as instances
//! of the classes in `mkconvert.events`. Conversions run without the GIL.

mod events;
mod options;

use std::collections::HashMap;

use mkconvert::{
    Document, FormatOptions, Heading, HtmlEngine, HtmlToMarkdownOptions, MarkdownEngine,
    MarkdownOptions, SanitizeOptions,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyList;
use rayon::prelude::*;

use options::{HtmlOptions, Named, Options};

/// `(level, text, id)`
type PyHeading = (u8, String, Option<String>);
/// `(html, front_matter, headings)`
type PyDocument = (String, Option<String>, Vec<PyHeading>);

fn headings(headings: Vec<Heading>) -> Vec<PyHeading> {
    let headings = headings.into_iter();
    headings.map(|h| (h.level, h.text, h.id)).collect()
}

fn document(document: Document) -> PyDocument {
    let Document {
        html,
        front_matter,
        headings: list,
    } = document;
    (html, front_matter, headings(list))
}

/// The parser to use and the options it doesn't support.
#[pyfunction]
fn choose_parser(
    options: Options,
    parser: Option<Named<MarkdownEngine>>,
) -> (&'static str, Vec<&'static str>) {
    let options = options.0;
    let engine = parser.map_or_else(|| MarkdownEngine::for_options(&options), |p| p.0);
    (engine.as_str(), engine.unsupported(&options))
}

/// The converter to use and the options it doesn't support.
#[pyfunction]
fn choose_converter(
    options: HtmlOptions,
    converter: Option<Named<HtmlEngine>>,
) -> (&'static str, Vec<&'static str>) {
    let options = options.0;
    let engine = converter.map_or_else(|| HtmlEngine::for_options(&options), |c| c.0);
    (engine.as_str(), engine.unsupported(&options))
}

#[pyfunction]
fn to_html(py: Python<'_>, text: &str, parser: Named<MarkdownEngine>, options: Options) -> String {
    py.detach(|| mkconvert::render(text, parser.0, &options.0).html)
}

#[pyfunction]
fn render(
    py: Python<'_>,
    text: &str,
    parser: Named<MarkdownEngine>,
    options: Options,
) -> PyDocument {
    py.detach(|| document(mkconvert::render(text, parser.0, &options.0)))
}

#[pyfunction]
fn render_many(
    py: Python<'_>,
    texts: Vec<String>,
    parser: Named<MarkdownEngine>,
    options: Options,
) -> Vec<PyDocument> {
    let render = |text: &String| document(mkconvert::render(text, parser.0, &options.0));
    py.detach(|| texts.par_iter().map(render).collect())
}

#[pyfunction]
fn parse_events<'py>(
    py: Python<'py>,
    text: &str,
    parser: Named<MarkdownEngine>,
    options: Options,
    spans: bool,
) -> PyResult<Bound<'py, PyList>> {
    let parsed = py.detach(|| mkconvert::events(text, parser.0, &options.0));
    events::to_python(py, parsed, spans)
}

fn convert_html(
    html: &str,
    engine: HtmlEngine,
    options: &HtmlToMarkdownOptions,
) -> Result<String, String> {
    mkconvert::to_markdown(html, engine, options).map_err(|error| error.to_string())
}

#[pyfunction]
fn to_markdown(
    py: Python<'_>,
    html: &str,
    converter: Named<HtmlEngine>,
    options: HtmlOptions,
) -> PyResult<String> {
    py.detach(|| convert_html(html, converter.0, &options.0))
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn to_markdown_many(
    py: Python<'_>,
    htmls: Vec<String>,
    converter: Named<HtmlEngine>,
    options: HtmlOptions,
) -> PyResult<Vec<String>> {
    let convert = |html: &String| convert_html(html, converter.0, &options.0);
    py.detach(|| htmls.par_iter().map(convert).collect::<Result<_, _>>())
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn format_markdown(
    py: Python<'_>,
    text: &str,
    options: Options,
    wrap: Option<usize>,
    list_marker: Named<mkconvert::ListMarker>,
) -> String {
    let options: MarkdownOptions = options.0;
    let format = FormatOptions {
        wrap,
        list_marker: list_marker.0,
    };
    py.detach(|| mkconvert::format_markdown(text, &options, format))
}

#[pyfunction]
fn sanitize(
    py: Python<'_>,
    html: &str,
    preset: Named<mkconvert::SanitizePreset>,
    extra_tags: Vec<String>,
    extra_attributes: HashMap<String, Vec<String>>,
    id_prefix: String,
) -> String {
    let options = SanitizeOptions {
        preset: preset.0,
        extra_tags,
        extra_attributes,
        id_prefix,
    };
    py.detach(|| mkconvert::sanitize(html, &options))
}

#[pyfunction]
fn extract_headings(py: Python<'_>, html: &str) -> Vec<PyHeading> {
    py.detach(|| headings(mkconvert::extract_headings(html)))
}

#[pyfunction]
fn extract_title(py: Python<'_>, html: &str) -> Option<String> {
    py.detach(|| mkconvert::extract_title(html))
}

#[pyfunction]
fn split_front_matter(text: &str) -> (Option<&str>, &str) {
    mkconvert::split_front_matter(text)
}

#[pyfunction]
fn github_slug(text: &str) -> String {
    mkconvert::github_slug(text)
}

/// Run the command line with `argv` (program name first) and return its exit code.
#[pyfunction]
fn cli_main(py: Python<'_>, argv: Vec<String>) -> i32 {
    py.detach(|| mkconvert_cli::main_from_args(argv))
}

#[pymodule(gil_used = false)]
fn _mkconvert(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_function(wrap_pyfunction!(choose_parser, m)?)?;
    m.add_function(wrap_pyfunction!(choose_converter, m)?)?;
    m.add_function(wrap_pyfunction!(to_html, m)?)?;
    m.add_function(wrap_pyfunction!(render, m)?)?;
    m.add_function(wrap_pyfunction!(render_many, m)?)?;
    m.add_function(wrap_pyfunction!(parse_events, m)?)?;
    m.add_function(wrap_pyfunction!(to_markdown, m)?)?;
    m.add_function(wrap_pyfunction!(to_markdown_many, m)?)?;
    m.add_function(wrap_pyfunction!(format_markdown, m)?)?;
    m.add_function(wrap_pyfunction!(sanitize, m)?)?;
    m.add_function(wrap_pyfunction!(extract_headings, m)?)?;
    m.add_function(wrap_pyfunction!(extract_title, m)?)?;
    m.add_function(wrap_pyfunction!(split_front_matter, m)?)?;
    m.add_function(wrap_pyfunction!(github_slug, m)?)?;
    m.add_function(wrap_pyfunction!(cli_main, m)?)?;
    Ok(())
}
