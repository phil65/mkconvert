//! Heading ids: GitHub's anchors, the same for every engine.

use std::collections::HashSet;

use comrak::Anchorizer;

/// GitHub's heading anchors: lowercase, punctuation dropped, each space becomes `-`.
///
/// Letters, combining marks and digits of every script are kept, as are `-` and `_`.
///
/// ```
/// assert_eq!(mkconvert::github_slug("C++ & C#"), "c--c");
/// assert_eq!(mkconvert::github_slug("Ünïcode Straße"), "ünïcode-straße");
/// ```
#[must_use]
pub fn github_slug(text: &str) -> String {
    // The fresh anchorizer has nothing to number, except that it gives empty ids a number: hence
    // the digit in front.
    let slug = Anchorizer::new().anchorize(&format!("0{}", text.trim()));
    slug[1..].to_owned()
}

/// Hands out unique ids: repeats get `-1`, `-2`, ... (as on GitHub).
pub(crate) struct SlugRegistry {
    prefix: String,
    used: HashSet<String>,
}

impl SlugRegistry {
    pub(crate) fn new(prefix: &str) -> Self {
        Self {
            prefix: prefix.to_owned(),
            used: HashSet::new(),
        }
    }

    /// An unused id for a heading with this text.
    pub(crate) fn slug(&mut self, text: &str) -> String {
        let slug = github_slug(text);
        let base = format!(
            "{}{}",
            self.prefix,
            if slug.is_empty() { "heading" } else { &slug }
        );
        let mut id = base.clone();
        let mut counter = 0;
        while !self.used.insert(id.clone()) {
            counter += 1;
            id = format!("{base}-{counter}");
        }
        id
    }

    /// The final form of an id written in the document (`# Title {#id}`), which is kept.
    pub(crate) fn explicit(&mut self, id: &str) -> String {
        let id = format!("{}{id}", self.prefix);
        self.used.insert(id.clone());
        id
    }
}

#[cfg(test)]
mod tests {
    use super::{SlugRegistry, github_slug};

    #[test]
    fn slugs_like_github() {
        for (text, slug) in [
            ("Hello World!", "hello-world"),
            ("Ünïcode Straße", "ünïcode-straße"),
            ("C++ & C#", "c--c"),
            ("a_b-c", "a_b-c"),
            ("  padded  ", "padded"),
            ("1. Intro", "1-intro"),
            ("!?", ""),
            ("हिन्दी", "हिन्दी"), // vowel signs are combining marks
        ] {
            assert_eq!(github_slug(text), slug);
        }
    }

    #[test]
    fn repeats_are_numbered() {
        let mut ids = SlugRegistry::new("h-");
        assert_eq!(ids.slug("A"), "h-a");
        assert_eq!(ids.slug("A"), "h-a-1");
        assert_eq!(ids.slug("A 1"), "h-a-1-1");
        assert_eq!(ids.slug("!"), "h-heading");
        assert_eq!(ids.explicit("own"), "h-own");
        assert_eq!(ids.slug("own"), "h-own-1");
    }
}
