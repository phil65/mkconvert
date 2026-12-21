//! Common options and which engine supports what.

use serde::{Deserialize, Serialize};

/// An enum whose variants have a fixed name, as used in Python, on the command line and in serde.
macro_rules! named_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident = $text:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        pub enum $name {
            $($(#[$variant_meta])* #[serde(rename = $text)] $variant,)+
        }

        impl $name {
            /// Every variant.
            pub const ALL: &[Self] = &[$(Self::$variant,)+];

            /// The variant's name.
            #[must_use]
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text,)+ }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl std::str::FromStr for $name {
            type Err = String;

            fn from_str(name: &str) -> Result<Self, String> {
                Self::ALL.iter().copied().find(|v| v.as_str() == name).ok_or_else(|| {
                    let names: Vec<_> = Self::ALL.iter().map(|v| format!("{:?}", v.as_str())).collect();
                    format!("{name:?} is not one of {}", names.join(", "))
                })
            }
        }
    };
}
#[cfg(feature = "sanitize")]
pub(crate) use named_enum;

named_enum! {
    /// Parsers for Markdown → HTML and events.
    MarkdownEngine {
        /// [comrak](https://docs.rs/comrak): supports every option.
        Comrak = "comrak",
        /// [pulldown-cmark](https://docs.rs/pulldown-cmark): faster.
        PulldownCmark = "pulldown-cmark",
    }
}

named_enum! {
    /// Converters for HTML → Markdown.
    HtmlEngine {
        /// [mdream](https://docs.rs/mdream): fast, keeps the most, fixed output style.
        Mdream = "mdream",
        /// [htmd](https://docs.rs/htmd): configurable output style.
        Htmd = "htmd",
    }
}

/// Options for Markdown → HTML and events.
///
/// The defaults are plain CommonMark: every extension off, raw HTML passed through. Only a
/// leading front matter block is dropped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[expect(clippy::struct_excessive_bools, reason = "independent switches")]
pub struct MarkdownOptions {
    /// GFM pipe tables.
    pub tables: bool,
    /// `~~text~~` → `<del>`.
    pub strikethrough: bool,
    /// Link bare URLs (`https://...`, `www.`) like GFM's autolink extension.
    pub autolinks: bool,
    /// `- [x] item` → list items with checkboxes.
    pub task_lists: bool,
    /// `text[^1]` references and `[^1]: ...` definitions.
    pub footnotes: bool,
    /// Give headings GitHub's anchors as ids, unique with `-1`, `-2`, ... suffixes.
    pub heading_ids: bool,
    /// Put this in front of every heading id (with `heading_ids`).
    pub heading_id_prefix: String,
    /// GitHub alerts: `> [!NOTE]`, `> [!WARNING]`, ...
    pub alerts: bool,
    /// `$inline$` and `$$display$$` math, rendered as markup for MathJax / KaTeX.
    pub math: bool,
    /// `Term` followed by `: definition` lines → `<dl>`.
    pub definition_lists: bool,
    /// `^text^` → `<sup>`.
    pub superscript: bool,
    /// `~text~` → `<sub>` (with `strikethrough`, `~~text~~` stays `<del>`).
    pub subscript: bool,
    /// `==text==` → `<mark>`.
    pub mark: bool,
    /// `# Heading {#id .class}`: explicit id and classes for a heading.
    pub heading_attributes: bool,
    /// `[[Page]]` → a link to `Page`.
    pub wikilinks: bool,
    /// Render every newline inside a paragraph as `<br>`.
    pub hard_breaks: bool,
    /// Typographic quotes, dashes and ellipses.
    pub smart_punctuation: bool,
    /// Pass raw HTML through. `false` shows it as text and empties `javascript:` and similar
    /// links. For untrusted input use [`sanitize`](crate::sanitize) on the result, too.
    pub raw_html: bool,
    /// Drop a leading `---`-delimited front matter block instead of rendering it.
    pub front_matter: bool,
    /// Options only comrak has.
    pub comrak: ComrakOptions,
}

impl Default for MarkdownOptions {
    fn default() -> Self {
        Self {
            tables: false,
            strikethrough: false,
            autolinks: false,
            task_lists: false,
            footnotes: false,
            heading_ids: false,
            heading_id_prefix: String::new(),
            alerts: false,
            math: false,
            definition_lists: false,
            superscript: false,
            subscript: false,
            mark: false,
            heading_attributes: false,
            wikilinks: false,
            hard_breaks: false,
            smart_punctuation: false,
            raw_html: true,
            front_matter: true,
            comrak: ComrakOptions::default(),
        }
    }
}

impl MarkdownOptions {
    /// GitHub Flavored Markdown: tables, strikethrough, autolinks and task lists.
    #[must_use]
    pub fn gfm() -> Self {
        Self {
            tables: true,
            strikethrough: true,
            autolinks: true,
            task_lists: true,
            ..Self::default()
        }
    }
}

/// Markdown options only comrak has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[expect(clippy::struct_excessive_bools, reason = "independent switches")]
pub struct ComrakOptions {
    /// `__underline__`.
    pub underline: bool,
    /// `||spoiler||`.
    pub spoiler: bool,
    /// `>greentext` lines are no block quotes.
    pub greentext: bool,
    /// `>>>` fenced block quotes.
    pub multiline_block_quotes: bool,
    /// `` $`math`$ ``.
    pub math_code: bool,
    /// Looser autolink detection (with `autolinks`).
    pub relaxed_autolinks: bool,
    /// Any character as task list check mark (with `task_lists`).
    pub relaxed_task_lists: bool,
    /// Language of fenced code blocks without one.
    pub default_info_string: Option<String>,
    /// GitHub-style `<pre lang="...">` code blocks.
    pub github_pre_lang: bool,
    /// Keep the rest of the info string as `data-meta`.
    pub full_info_string: bool,
    /// Add `data-sourcepos` attributes.
    pub sourcepos: bool,
}

impl MarkdownEngine {
    /// Names of the options that are set but that this engine ignores.
    #[must_use]
    pub fn unsupported(self, options: &MarkdownOptions) -> Vec<&'static str> {
        let checks: &[(&str, bool)] = match self {
            Self::Comrak => &[],
            Self::PulldownCmark => &[
                ("autolinks", options.autolinks),
                ("mark", options.mark),
                ("comrak", options.comrak != ComrakOptions::default()),
            ],
        };
        set_names(checks)
    }

    /// The first engine that supports every option that is set, or else the most of them.
    #[must_use]
    pub fn for_options(options: &MarkdownOptions) -> Self {
        first_supporting(Self::ALL, |engine| engine.unsupported(options))
    }
}

named_enum! {
    /// How headings are written.
    HeadingStyle {
        /// `# Heading`
        Atx = "atx",
        /// Underlined (levels 1 and 2).
        Setext = "setext",
    }
}
named_enum! {
    /// How code blocks are written.
    CodeBlockStyle {
        /// Between fences.
        Fenced = "fenced",
        /// Indented by four spaces.
        Indented = "indented",
    }
}
named_enum! {
    /// The fence of fenced code blocks.
    CodeFence {
        /// Three backticks.
        Backticks = "```",
        /// `~~~`
        Tildes = "~~~",
    }
}
named_enum! {
    /// How `<br>` is written.
    LineBreak {
        /// Two trailing spaces.
        Spaces = "spaces",
        /// A trailing backslash.
        Backslash = "backslash",
    }
}
named_enum! {
    /// How links are written.
    LinkStyle {
        /// `[text](url)`
        Inline = "inline",
        /// `[text][1]` with the URLs at the end.
        Reference = "reference",
    }
}
named_enum! {
    /// How `<hr>` is written.
    HrStyle {
        /// `- - -`
        Dashes = "dashes",
        /// `* * *`
        Asterisks = "asterisks",
        /// `_ _ _`
        Underscores = "underscores",
    }
}
named_enum! {
    /// The form of reference links.
    LinkReferenceStyle {
        /// `[text][1]`
        Full = "full",
        /// `[text][]`
        Collapsed = "collapsed",
        /// `[text]`
        Shortcut = "shortcut",
    }
}
named_enum! {
    /// What happens to HTML that Markdown has no syntax for.
    TranslationMode {
        /// Only its text is kept.
        Pure = "pure",
        /// It stays as HTML.
        Faithful = "faithful",
    }
}

named_enum! {
    /// Marker of unordered list items.
    ListMarker {
        /// `-`
        Dash = "-",
        /// `*`
        Star = "*",
        /// `+`
        Plus = "+",
    }
}

/// Options for HTML → Markdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HtmlToMarkdownOptions {
    /// `# Heading` or underlined headings.
    pub heading_style: HeadingStyle,
    /// Marker of unordered list items: `-` or `*`.
    pub bullet_marker: ListMarker,
    /// Fenced or indented code blocks.
    pub code_block_style: CodeBlockStyle,
    /// The fence of fenced code blocks.
    pub code_fence: CodeFence,
    /// `<br>` as two trailing spaces or a trailing backslash.
    pub line_break: LineBreak,
    /// Inline or reference links.
    pub link_style: LinkStyle,
    /// Tags to drop together with their content, e.g. `nav`.
    pub skip_tags: Vec<String>,
    /// Options only htmd has.
    pub htmd: HtmdOptions,
}

impl Default for HtmlToMarkdownOptions {
    fn default() -> Self {
        Self {
            heading_style: HeadingStyle::Atx,
            bullet_marker: ListMarker::Dash,
            code_block_style: CodeBlockStyle::Fenced,
            code_fence: CodeFence::Backticks,
            line_break: LineBreak::Spaces,
            link_style: LinkStyle::Inline,
            skip_tags: Vec::new(),
            htmd: HtmdOptions::default(),
        }
    }
}

/// HTML → Markdown options only htmd has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HtmdOptions {
    /// `- - -`, `* * *` or `_ _ _` for `<hr>`.
    pub hr_style: HrStyle,
    /// Reference link form (with `link_style`).
    pub link_reference_style: LinkReferenceStyle,
    /// Keep the whitespace of inline `<code>` as is.
    pub preformatted_code: bool,
    /// Pad table cells to the width of their column.
    pub pad_table_cells: bool,
    /// Spaces after a bullet list marker.
    pub ul_bullet_spacing: u8,
    /// Spaces after an ordered list number.
    pub ol_number_spacing: u8,
    /// Keep HTML that Markdown has no syntax for.
    pub translation_mode: TranslationMode,
}

impl Default for HtmdOptions {
    fn default() -> Self {
        Self {
            hr_style: HrStyle::Dashes,
            link_reference_style: LinkReferenceStyle::Full,
            preformatted_code: false,
            pad_table_cells: true,
            ul_bullet_spacing: 1,
            ol_number_spacing: 1,
            translation_mode: TranslationMode::Pure,
        }
    }
}

impl HtmlEngine {
    /// Names of the options that are set but that this engine ignores.
    #[must_use]
    pub fn unsupported(self, options: &HtmlToMarkdownOptions) -> Vec<&'static str> {
        let default = HtmlToMarkdownOptions::default();
        let o = options;
        match self {
            Self::Mdream => set_names(&[
                ("heading_style", o.heading_style != default.heading_style),
                ("bullet_marker", o.bullet_marker != default.bullet_marker),
                (
                    "code_block_style",
                    o.code_block_style != default.code_block_style,
                ),
                ("code_fence", o.code_fence != default.code_fence),
                ("line_break", o.line_break != default.line_break),
                ("link_style", o.link_style != default.link_style),
                ("htmd", o.htmd != default.htmd),
            ]),
            Self::Htmd => set_names(&[("bullet_marker", o.bullet_marker == ListMarker::Plus)]),
        }
    }

    /// The first engine that supports every option that is set, or else the most of them.
    #[must_use]
    pub fn for_options(options: &HtmlToMarkdownOptions) -> Self {
        first_supporting(Self::ALL, |engine| engine.unsupported(options))
    }
}

fn set_names(checks: &[(&'static str, bool)]) -> Vec<&'static str> {
    checks
        .iter()
        .filter_map(|&(name, set)| set.then_some(name))
        .collect()
}

fn first_supporting<E: Copy>(all: &[E], unsupported: impl Fn(E) -> Vec<&'static str>) -> E {
    let best = all.iter().copied().min_by_key(|&e| unsupported(e).len());
    best.unwrap_or(all[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comrak_supports_everything_pulldown_cmark_does_not() {
        let mut options = MarkdownOptions::gfm();
        assert_eq!(
            MarkdownEngine::PulldownCmark.unsupported(&options),
            ["autolinks"]
        );
        options.mark = true;
        options.comrak.spoiler = true;
        assert_eq!(
            MarkdownEngine::PulldownCmark.unsupported(&options),
            ["autolinks", "mark", "comrak"]
        );
        assert!(MarkdownEngine::Comrak.unsupported(&options).is_empty());
        assert_eq!(
            MarkdownEngine::for_options(&options),
            MarkdownEngine::Comrak
        );
    }

    #[test]
    fn html_engine_follows_the_options() {
        let mut options = HtmlToMarkdownOptions {
            skip_tags: vec!["nav".into()],
            ..Default::default()
        };
        assert_eq!(HtmlEngine::for_options(&options), HtmlEngine::Mdream);
        options.heading_style = HeadingStyle::Setext;
        assert_eq!(HtmlEngine::Mdream.unsupported(&options), ["heading_style"]);
        assert_eq!(HtmlEngine::for_options(&options), HtmlEngine::Htmd);
    }

    #[test]
    fn names_round_trip() {
        for engine in MarkdownEngine::ALL {
            assert_eq!(engine.as_str().parse(), Ok(*engine));
        }
        let error = "x".parse::<HeadingStyle>().unwrap_err();
        assert_eq!(error, r#""x" is not one of "atx", "setext""#);
    }
}
