//! The htmd engine.

use htmd::HtmlToMarkdown;
use htmd::node::Tree;
use htmd::options::{
    BrStyle, BulletListMarker, CodeBlockFence, CodeBlockStyle as HtmdCodeBlockStyle,
    HeadingStyle as HtmdHeadingStyle, HrStyle as HtmdHrStyle,
    LinkReferenceStyle as HtmdReferenceStyle, LinkStyle as HtmdLinkStyle, NestingDepthLimit,
    Options, TranslationMode as HtmdTranslationMode,
};

use super::handlers;
use crate::nesting::{self, Kind, MAX_DEPTH};
use crate::{
    CodeBlockStyle, CodeFence, Error, HeadingStyle, HrStyle, HtmlToMarkdownOptions, LineBreak,
    LinkReferenceStyle, LinkStyle, ListMarker, Result, TranslationMode,
};

/// Never part of the text.
const INVISIBLE: [&str; 5] = ["head", "script", "style", "template", "noscript"];

pub(super) fn convert(html: &str, o: &HtmlToMarkdownOptions) -> Result<String> {
    Ok(convert_with_tree(html, o)?.0)
}

/// The Markdown and the tree it was made from.
pub(super) fn convert_with_tree(html: &str, o: &HtmlToMarkdownOptions) -> Result<(String, Tree)> {
    if nesting::is_excessive(html, Kind::Document) {
        return Err(Error::TooDeep { limit: MAX_DEPTH });
    }
    let converter = converter(o);
    let tree = converter.html_to_tree(html)?;
    Ok((converter.convert(&tree).map_err(error)?, tree))
}

fn converter(o: &HtmlToMarkdownOptions) -> HtmlToMarkdown {
    let options = Options {
        heading_style: match o.heading_style {
            HeadingStyle::Atx => HtmdHeadingStyle::Atx,
            HeadingStyle::Setext => HtmdHeadingStyle::Setex,
        },
        bullet_list_marker: match o.bullet_marker {
            ListMarker::Star => BulletListMarker::Asterisk,
            ListMarker::Dash | ListMarker::Plus => BulletListMarker::Dash,
        },
        code_block_style: match o.code_block_style {
            CodeBlockStyle::Fenced => HtmdCodeBlockStyle::Fenced,
            CodeBlockStyle::Indented => HtmdCodeBlockStyle::Indented,
        },
        code_block_fence: match o.code_fence {
            CodeFence::Backticks => CodeBlockFence::Backticks,
            CodeFence::Tildes => CodeBlockFence::Tildes,
        },
        br_style: match o.line_break {
            LineBreak::Spaces => BrStyle::TwoSpaces,
            LineBreak::Backslash => BrStyle::Backslash,
        },
        link_style: match o.link_style {
            LinkStyle::Inline => HtmdLinkStyle::Inlined,
            LinkStyle::Reference => HtmdLinkStyle::Referenced,
        },
        hr_style: match o.htmd.hr_style {
            HrStyle::Dashes => HtmdHrStyle::Dashes,
            HrStyle::Asterisks => HtmdHrStyle::Asterisks,
            HrStyle::Underscores => HtmdHrStyle::Underscores,
        },
        link_reference_style: match o.htmd.link_reference_style {
            LinkReferenceStyle::Full => HtmdReferenceStyle::Full,
            LinkReferenceStyle::Collapsed => HtmdReferenceStyle::Collapsed,
            LinkReferenceStyle::Shortcut => HtmdReferenceStyle::Shortcut,
        },
        translation_mode: match o.htmd.translation_mode {
            TranslationMode::Pure => HtmdTranslationMode::Pure,
            TranslationMode::Faithful => HtmdTranslationMode::Faithful,
        },
        preformatted_code: o.htmd.preformatted_code,
        pad_table_cells: o.htmd.pad_table_cells,
        ul_bullet_spacing: o.htmd.ul_bullet_spacing,
        ol_number_spacing: o.htmd.ol_number_spacing,
        // htmd recurses into elements: without a limit a few thousand levels overflow the stack,
        // which aborts the process.
        nesting_depth_limit: NestingDepthLimit::Error(MAX_DEPTH),
        ..Options::default()
    };
    let skipped: Vec<String> = o.skip_tags.iter().map(|t| t.to_lowercase()).collect();
    let mut tags: Vec<&str> = skipped.iter().map(String::as_str).collect();
    tags.extend(INVISIBLE);
    HtmlToMarkdown::builder()
        .options(options)
        .add_handler(vec!["pre"], handlers::pre(&tags))
        .add_handler(vec!["table"], handlers::table)
        .add_handler(vec!["blockquote", "li", "ol"], handlers::container)
        .add_handler(vec!["span"], handlers::span)
        .add_handler(vec!["br"], handlers::line_break)
        .add_handler(vec!["b", "strong", "i", "em"], handlers::emphasis)
        .skip_tags(tags)
        .build()
}

fn error(error: std::io::Error) -> Error {
    if error.kind() == std::io::ErrorKind::InvalidData {
        Error::TooDeep { limit: MAX_DEPTH }
    } else {
        error.into()
    }
}
