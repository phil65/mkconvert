//! Underscores that need no escape.

use std::borrow::Cow;

use crate::HtmlToMarkdownOptions;

/// HTML in which another character stands for every `_` between letters or digits.
///
/// Such a `_` is never emphasis, but both engines escape it: `my\_page`. Where bare URLs and e-mail
/// addresses become links, the backslash is part of them.
pub(super) struct Underscores<'a> {
    pub(super) html: Cow<'a, str>,
    stand_in: Option<char>,
}

impl<'a> Underscores<'a> {
    pub(super) fn hide(html: &'a str, options: &HtmlToMarkdownOptions) -> Self {
        let mut hidden = Self {
            html: Cow::Borrowed(html),
            stand_in: None,
        };
        // Names of elements have to stay the same.
        if !html.contains('_') || options.skip_tags.iter().any(|tag| tag.contains('_')) {
            return hidden;
        }
        // From a range for private use, so that nearly always the first one is free.
        let Some(stand_in) = ('\u{E000}'..'\u{E008}').find(|c| !html.contains(*c)) else {
            return hidden;
        };
        let mut text = String::with_capacity(html.len() + html.len() / 8);
        let mut rest = html;
        while let Some(start) = rest.find('_') {
            let length = rest[start..].len() - rest[start..].trim_start_matches('_').len();
            let (before, after) = (&rest[..start], &rest[start + length..]);
            text.push_str(before);
            // Before a run is never a `_`, so `before` has the character if there is one.
            let inside = before
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
                && after.chars().next().is_some_and(char::is_alphanumeric);
            text.extend(std::iter::repeat_n(
                if inside { stand_in } else { '_' },
                length,
            ));
            rest = after;
        }
        text.push_str(rest);
        hidden.html = Cow::Owned(text);
        hidden.stand_in = Some(stand_in);
        hidden
    }

    /// Undo it in what was made of the HTML.
    pub(super) fn restore(&self, text: String) -> String {
        match self.stand_in {
            Some(stand_in) if text.contains(stand_in) => text.replace(stand_in, "_"),
            _ => text,
        }
    }
}
