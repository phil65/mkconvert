//! Splitting off a leading front matter block.

/// Split a leading `---`-delimited front matter block off `text`: `(front_matter, body)`.
///
/// The block may end with `---` or `...`. It is returned unparsed (usually YAML). A byte order
/// mark before it is dropped with it. `front_matter` is `None` if there is none.
///
/// ```
/// use mkconvert::split_front_matter;
///
/// assert_eq!(split_front_matter("---\na: 1\n---\n# Hi"), (Some("a: 1\n"), "# Hi"));
/// assert_eq!(split_front_matter("# Hi"), (None, "# Hi"));
/// ```
#[must_use]
pub fn split_front_matter(text: &str) -> (Option<&str>, &str) {
    let source = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = source.split_inclusive('\n');
    let Some(first) = lines
        .next()
        .filter(|l| l.ends_with('\n') && is_marker(l, &["---"]))
    else {
        return (None, text);
    };
    let start = first.len();
    let mut end = start;
    for line in lines {
        let next = end + line.len();
        if is_marker(line, &["---", "..."]) {
            return (Some(&source[start..end]), &source[next..]);
        }
        end = next;
    }
    (None, text)
}

/// Whether `line` is one of `markers`, apart from trailing spaces and tabs and the line end.
fn is_marker(line: &str, markers: &[&str]) -> bool {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let line = line.strip_suffix('\r').unwrap_or(line);
    markers.contains(&line.trim_end_matches([' ', '\t']))
}

#[cfg(test)]
mod tests {
    use super::split_front_matter as split;

    #[test]
    fn splits_the_block() {
        assert_eq!(
            split("---\ntitle: x\n---\n# A\n"),
            (Some("title: x\n"), "# A\n")
        );
        assert_eq!(split("---\r\na: 1\r\n---  \r\nB"), (Some("a: 1\r\n"), "B"));
        assert_eq!(split("---\na: 1\n...\nB"), (Some("a: 1\n"), "B"));
        assert_eq!(split("---\n---\nB"), (Some(""), "B"));
        assert_eq!(split("---\na: 1\n---"), (Some("a: 1\n"), ""));
        assert_eq!(split("\u{feff}---\na: 1\n---\nB"), (Some("a: 1\n"), "B"));
    }

    #[test]
    fn leaves_other_text_alone() {
        for text in [
            "",
            "---",
            "---\nno end\n",
            "\n---\na\n---\n",
            "----\na\n---\n",
            "\u{feff}x",
        ] {
            assert_eq!(split(text), (None, text));
        }
    }
}
