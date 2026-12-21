# Options

The options are the same in Python, in Rust and on the command line (`-e tables`, `-d raw_html`,
`-X heading_id_prefix=h-`). In Python they are frozen dataclasses.

## ComrakOptions

Markdown options only comrak has (`MarkdownOptions.comrak`).

| Option | Default | |
|---|---|---|
| `underline` | `False` | `__underline__`. |
| `spoiler` | `False` | `\|\|spoiler\|\|`. |
| `greentext` | `False` | `>greentext` lines are no block quotes. |
| `multiline_block_quotes` | `False` | `>>>` fenced block quotes. |
| `math_code` | `False` | `` $`math`$ `` math syntax. |
| `relaxed_autolinks` | `False` | Looser autolink detection (with `autolinks`). |
| `relaxed_task_lists` | `False` | Any character as task list check mark (with `task_lists`). |
| `default_info_string` | `None` | Language of fenced code blocks without one. |
| `github_pre_lang` | `False` | GitHub-style `<pre lang="...">` code blocks. |
| `full_info_string` | `False` | Keep the rest of the info string as `data-meta`. |
| `sourcepos` | `False` | Add `data-sourcepos` attributes. |

## MarkdownOptions

Options for Markdown -> HTML and events.

The defaults are plain CommonMark: every extension off, raw HTML passed through. Only a
leading front matter block is dropped. comrak supports every option, pulldown-cmark all but
`autolinks`, `mark` and `comrak`.

| Option | Default | |
|---|---|---|
| `tables` | `False` | GFM pipe tables. |
| `strikethrough` | `False` | `~~text~~` -> `<del>`. |
| `autolinks` | `False` | Link bare URLs (`https://...`, `www.`) like GFM's autolink extension. |
| `task_lists` | `False` | `- [x] item` -> list items with checkboxes. |
| `footnotes` | `False` | `text[^1]` references and `[^1]: ...` definitions. |
| `heading_ids` | `False` | Give headings GitHub's anchors as ids, unique with `-1`, `-2`, ... suffixes. |
| `heading_id_prefix` | `""` | Put this in front of every heading id (with `heading_ids`), e.g. `"h-"`. |
| `alerts` | `False` | GitHub alerts: `> [!NOTE]`, `> [!WARNING]`, ... |
| `math` | `False` | `$inline$` and `$$display$$` math, rendered as markup for MathJax / KaTeX. |
| `definition_lists` | `False` | `Term` followed by `: definition` lines -> `<dl>`. |
| `superscript` | `False` | `^text^` -> `<sup>`. |
| `subscript` | `False` | `~text~` -> `<sub>` (with `strikethrough`, `~~text~~` stays `<del>`). |
| `mark` | `False` | `==text==` -> `<mark>`. |
| `heading_attributes` | `False` | `# Heading {#id .class}`: explicit id and classes for a heading. |
| `wikilinks` | `False` | `[[Page]]` -> a link to `Page`. |
| `hard_breaks` | `False` | Render every newline inside a paragraph as `<br>`. |
| `smart_punctuation` | `False` | Typographic quotes, dashes and ellipses. |
| `raw_html` | `True` | Pass raw HTML through. `False` shows it as text and empties `javascript:` and similar links. For untrusted input use `mkconvert.sanitize` on the result, too. |
| `front_matter` | `True` | Drop a leading `---`-delimited front matter block instead of rendering it. |
| `comrak` | `ComrakOptions()` | Options only comrak has. |

## HtmdOptions

HTML -> Markdown options only htmd has (`HtmlToMarkdownOptions.htmd`).

| Option | Default | |
|---|---|---|
| `hr_style` | `"dashes"` | `- - -`, `* * *` or `_ _ _` for `<hr>`. |
| `link_reference_style` | `"full"` | `[text][1]`, `[text][]` or `[text]` (with `link_style="reference"`). |
| `preformatted_code` | `False` | Keep the whitespace of inline `<code>` as is. |
| `pad_table_cells` | `True` | Pad table cells to the width of their column. |
| `ul_bullet_spacing` | `1` | Spaces after a bullet list marker. |
| `ol_number_spacing` | `1` | Spaces after an ordered list number. |
| `translation_mode` | `"pure"` | `"faithful"` keeps HTML that Markdown has no syntax for. |

## HtmlToMarkdownOptions

Options for HTML -> Markdown.

mdream only supports `skip_tags`, htmd supports all but `bullet_marker="+"`.

| Option | Default | |
|---|---|---|
| `heading_style` | `"atx"` | `# Heading` (atx) or underlined headings (setext, h1 / h2 only). |
| `bullet_marker` | `"-"` | Marker of unordered list items. |
| `code_block_style` | `"fenced"` | Fenced or indented code blocks. |
| `code_fence` | `"```"` | Fence of fenced code blocks. |
| `line_break` | `"spaces"` | `<br>` as two trailing spaces or a trailing backslash. |
| `link_style` | `"inline"` | `[text](url)` or `[text][1]` with the URLs collected at the end. |
| `skip_tags` | `()` | Tags to drop together with their content, e.g. `("nav", "aside")`. |
| `htmd` | `HtmdOptions()` | Options only htmd has. |

## As part of your own settings

The option classes work as fields of [pydantic](https://docs.pydantic.dev) models, although
mkconvert doesn't depend on it: values are validated, unknown names are errors, and the JSON schema
has a description for every option.

```python
from mkconvert import MarkdownOptions
from pydantic import BaseModel


class Settings(BaseModel):
    markdown: MarkdownOptions = MarkdownOptions.gfm()


Settings.model_validate({"markdown": {"tables": True, "comrak": {"spoiler": True}}})
```

`dataclasses.replace(options, tables=False)` makes a changed copy. Built directly, the classes
don't check types: a wrong one is a `TypeError` when the options are used.
