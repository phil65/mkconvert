# Known quirks

What still differs between the engines, although the options are the same.

## HTML

| | comrak | pulldown-cmark |
|---|---|---|
| Alerts | `<div class="markdown-alert markdown-alert-note">` with a title | `<blockquote class="markdown-alert-note">` without one |
| Alert with a title (`> [!NOTE] Title`) | an alert with that title | a block quote that starts with `[!NOTE] Title` |
| `![[pic.png]]` (`wikilinks`) | a link | an image |
| Table alignment | `align="right"` | `style="text-align: right"` |
| Math | `<span data-math-style="inline">` | `<span class="math math-inline">` |
| Footnotes | a section at the end, with links back | where they are defined, no links back |
| `a^2^` (`superscript`) | `a<sup>2</sup>` | stays as it is: it needs a space or punctuation before the `^` |

## Events

- Spans of block elements include the line end with pulldown-cmark, not with comrak.
- comrak gives footnote definitions at the end and leaves out the unused ones.

## HTML → Markdown

- Task list checkboxes are dropped by both converters.
- htmd drops strikethrough and table alignment.
- htmd refuses HTML that is nested more than 512 levels deep. mdream converts it, but drops text
  below about 500 levels.
- mdream keeps some elements as HTML, e.g. `<details>` and `<dl>`.
- Where a `<` of the text could start a tag, it's written as `&lt;`, not as `\<`: Python-Markdown and bare
  URLs that become links don't know that escape. With htmd's `translation_mode="faithful"` it is `\<`.
- `extract_headings` and `extract_title` read HTML up to where it is nested more than 512 levels deep.
- The limit of 512 levels also applies to unclosed elements like `<b>` that a parser repeats in
  every paragraph. HTML with a tag that has more than 2000 attributes is treated the same.
- htmd writes the innermost of more than 50 quotes and lists in each other without `> ` or a bullet.

## Sanitizing

- HTML that is nested more than 512 levels deep is escaped instead of cleaned: its source is shown.
  The same goes for a tag with more than 2000 attributes, and for a single text of several hundred
  kilobytes that is full of `&`.

## Formatting

- Display math on lines of its own is written on one line: `$$ y = 2 $$`. Math with a TeX comment
  (`%`) keeps its lines.
- `<!-- end list -->` is put between a list and a following list or indented code block.
- Reference links become inline links. Link definitions stay if no link refers to them, and so do
  comments: `[//]: # (text)` is written as `[//]: # "text"`.

## Front matter

A document that starts with `---` and has another `---` line further down loses what is between
them, because this is nearly always front matter. `front_matter=False` renders it.
