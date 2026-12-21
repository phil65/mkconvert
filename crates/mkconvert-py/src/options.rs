//! Reading the option dataclasses.

use std::str::FromStr;

use mkconvert::{ComrakOptions, HtmdOptions, HtmlToMarkdownOptions, MarkdownOptions};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;

/// An enum given by its name.
#[derive(Clone, Copy)]
pub struct Named<T>(pub T);

impl<T: FromStr<Err = String>> FromPyObject<'_, '_> for Named<T> {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let name: String = obj.extract()?;
        name.parse().map(Self).map_err(PyValueError::new_err)
    }
}

/// One attribute of an options object. The dataclasses don't check types themselves, so the
/// error names the option.
fn field<T>(obj: &Bound<'_, PyAny>, name: &str) -> PyResult<T>
where
    T: for<'a, 'py> FromPyObject<'a, 'py>,
{
    let value = obj.getattr(name)?;
    let result: PyResult<T> = value.extract::<T>().map_err(Into::into);
    result.map_err(|error| {
        let class = obj.get_type();
        let class = class
            .name()
            .map_or_else(|_| "options".into(), |n| n.to_string());
        let message = format!("{class}.{name}: {}", error.value(obj.py()));
        if error.is_instance_of::<PyValueError>(obj.py()) {
            PyValueError::new_err(message)
        } else {
            PyTypeError::new_err(message)
        }
    })
}

/// A struct of options from the attributes with the same names; `as` names the Python type of
/// enums and nested options, which are unwrapped.
macro_rules! read_options {
    ($obj:expr, $options:ident { $($name:ident,)* ; $($wrapped:ident as $type:ty,)* }) => {
        $options {
            $($name: field($obj, stringify!($name))?,)*
            $($wrapped: field::<$type>($obj, stringify!($wrapped))?.0,)*
        }
    };
}

macro_rules! options_from_python {
    ($(#[$meta:meta])* $wrapper:ident, $options:ident { $($fields:tt)* }) => {
        $(#[$meta])*
        pub struct $wrapper(pub $options);

        impl FromPyObject<'_, '_> for $wrapper {
            type Error = PyErr;

            fn extract(obj: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
                let obj = &*obj;
                Ok(Self(read_options!(obj, $options { $($fields)* })))
            }
        }
    };
}

options_from_python! {
    /// `mkconvert.ComrakOptions`
    Comrak, ComrakOptions {
        underline,
        spoiler,
        greentext,
        multiline_block_quotes,
        math_code,
        relaxed_autolinks,
        relaxed_task_lists,
        default_info_string,
        github_pre_lang,
        full_info_string,
        sourcepos,
        ;
    }
}

options_from_python! {
    /// `mkconvert.MarkdownOptions`
    Options, MarkdownOptions {
        tables,
        strikethrough,
        autolinks,
        task_lists,
        footnotes,
        heading_ids,
        heading_id_prefix,
        alerts,
        math,
        definition_lists,
        superscript,
        subscript,
        mark,
        heading_attributes,
        wikilinks,
        hard_breaks,
        smart_punctuation,
        raw_html,
        front_matter,
        ;
        comrak as Comrak,
    }
}

options_from_python! {
    /// `mkconvert.HtmdOptions`
    Htmd, HtmdOptions {
        preformatted_code,
        pad_table_cells,
        ul_bullet_spacing,
        ol_number_spacing,
        ;
        hr_style as Named<_>,
        link_reference_style as Named<_>,
        translation_mode as Named<_>,
    }
}

options_from_python! {
    /// `mkconvert.HtmlToMarkdownOptions`
    HtmlOptions, HtmlToMarkdownOptions {
        skip_tags,
        ;
        heading_style as Named<_>,
        bullet_marker as Named<_>,
        code_block_style as Named<_>,
        code_fence as Named<_>,
        line_break as Named<_>,
        link_style as Named<_>,
        htmd as Htmd,
    }
}
