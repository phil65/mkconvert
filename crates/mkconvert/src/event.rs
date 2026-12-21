//! The parse events every Markdown engine is mapped to.

/// Column / cell alignment in a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    /// `:--`
    Left,
    /// `:-:`
    Center,
    /// `--:`
    Right,
}

/// Container elements, carried by [`Event::Start`] and [`Event::End`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tag {
    /// A paragraph. The items of tight lists hold their text without one.
    Paragraph,
    /// A heading.
    Heading {
        /// 1 to 6.
        level: u8,
        /// Its `id`, if it has one.
        id: Option<String>,
    },
    /// A block quote.
    BlockQuote,
    /// A GitHub alert (`> [!NOTE]`).
    Alert {
        /// `note`, `tip`, `important`, `warning` or `caution`.
        kind: String,
        /// The title, if the document gives one (`> [!NOTE] Title`, comrak only).
        title: Option<String>,
    },
    /// An ordered or unordered list.
    List {
        /// Whether the items are numbered.
        ordered: bool,
        /// The first number (1 for unordered lists).
        start: u64,
    },
    /// An item of a list.
    ListItem,
    /// `*text*`
    Emphasis,
    /// `**text**`
    Strong,
    /// `~~text~~`
    Strikethrough,
    /// `^text^`
    Superscript,
    /// `~text~`
    Subscript,
    /// `==text==`
    Mark,
    /// A link.
    Link {
        /// Its target.
        url: String,
        /// Its title, or empty.
        title: String,
    },
    /// An image; the events inside hold the alternative text.
    Image {
        /// Its source.
        url: String,
        /// Its title, or empty.
        title: String,
    },
    /// A table.
    Table {
        /// One per column.
        alignments: Vec<Option<Alignment>>,
    },
    /// The header of a table.
    TableHead,
    /// The rows below the header; missing if there are none.
    TableBody,
    /// A row.
    TableRow,
    /// A cell.
    TableCell {
        /// Whether it is in the header.
        header: bool,
        /// The alignment of its column.
        align: Option<Alignment>,
    },
    /// A footnote definition (`[^label]: ...`).
    FootnoteDefinition {
        /// The label.
        label: String,
    },
    /// A definition list.
    DefinitionList,
    /// A term in a definition list.
    DefinitionTerm,
    /// A description in a definition list.
    DefinitionDescription,
}

/// One step of walking a parsed document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A container starts.
    Start(Tag),
    /// The container with the same tag ends.
    End(Tag),
    /// Text, with entities and escapes resolved.
    Text(String),
    /// Inline code.
    Code(String),
    /// A code block.
    CodeBlock {
        /// The code.
        code: String,
        /// The info string (`python title="x"`), or empty.
        info: String,
    },
    /// A line break in the source that is a space in the text.
    SoftBreak,
    /// A line break (`<br>`).
    HardBreak,
    /// A horizontal rule.
    ThematicBreak,
    /// Raw HTML.
    Html {
        /// The HTML.
        html: String,
        /// Whether it is a block of its own.
        block: bool,
    },
    /// The checkbox of a task list item.
    TaskListMarker {
        /// `[x]`
        checked: bool,
    },
    /// Math.
    Math {
        /// The TeX source.
        text: String,
        /// `$$...$$`
        display: bool,
    },
    /// A footnote reference (`[^label]`).
    FootnoteReference {
        /// The label.
        label: String,
    },
}

/// Where an event is in the source: a range of characters (not bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// First character.
    pub start: usize,
    /// After the last character.
    pub end: usize,
}

impl Span {
    pub(crate) fn shifted(self, offset: usize) -> Self {
        Self {
            start: self.start + offset,
            end: self.end + offset,
        }
    }
}

/// Collects events; joins neighbouring texts (parsers split them at entities and escapes).
#[derive(Default)]
pub(crate) struct Events(pub(crate) Vec<(Event, Span)>);

impl Events {
    pub(crate) fn push(&mut self, event: Event, span: Span) {
        if let Event::Text(text) = &event {
            if text.is_empty() {
                return;
            }
            if let Some((Event::Text(before), before_span)) = self.0.last_mut() {
                before.push_str(text);
                before_span.end = before_span.end.max(span.end);
                return;
            }
        }
        self.0.push((event, span));
    }
}

/// Turns byte offsets into character offsets.
pub(crate) struct CharOffsets {
    /// For every 64th byte the number of characters that start before it; `None` for ASCII.
    checkpoints: Option<Vec<usize>>,
}

const STEP: usize = 64;

impl CharOffsets {
    pub(crate) fn new(text: &str) -> Self {
        let checkpoints = (!text.is_ascii()).then(|| {
            let mut count = 0;
            let mut points = Vec::with_capacity(text.len() / STEP + 1);
            for chunk in text.as_bytes().chunks(STEP) {
                points.push(count);
                count += chunk.iter().filter(|b| is_char_start(**b)).count();
            }
            points.push(count);
            points
        });
        Self { checkpoints }
    }

    /// The character offset of byte `offset` of `text`, the text this was made for.
    pub(crate) fn get(&self, text: &str, offset: usize) -> usize {
        let Some(points) = &self.checkpoints else {
            return offset;
        };
        let block = offset / STEP;
        let rest = &text.as_bytes()[block * STEP..offset];
        points[block] + rest.iter().filter(|b| is_char_start(**b)).count()
    }
}

fn is_char_start(byte: u8) -> bool {
    byte & 0b1100_0000 != 0b1000_0000
}

#[cfg(test)]
mod tests {
    use super::CharOffsets;

    #[test]
    fn char_offsets_match_counting() {
        for text in ["", "abc", "é", &"aé好𝄞 ".repeat(40)] {
            let offsets = CharOffsets::new(text);
            for (chars, (bytes, _)) in text.char_indices().enumerate() {
                assert_eq!(offsets.get(text, bytes), chars);
            }
            assert_eq!(offsets.get(text, text.len()), text.chars().count());
        }
    }
}
