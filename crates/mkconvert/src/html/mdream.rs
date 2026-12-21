//! The mdream engine.

use mdream::types::{FilterConfig, HtmlToMarkdownOptions as MdreamOptions, PluginConfig};

use crate::HtmlToMarkdownOptions;

pub(super) fn convert(html: &str, o: &HtmlToMarkdownOptions) -> String {
    let mut options = MdreamOptions::default();
    if !o.skip_tags.is_empty() {
        options.plugins = Some(PluginConfig {
            filter: Some(FilterConfig {
                exclude: Some(o.skip_tags.iter().map(|t| t.to_lowercase()).collect()),
                ..Default::default()
            }),
            ..Default::default()
        });
    }
    mdream::html_to_markdown(html, options)
}
