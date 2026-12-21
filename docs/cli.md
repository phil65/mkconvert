# Command line

--8<-- "README.md:cli"

## Options

Every command reads stdin without a file. `html`, `format`, `events` and `compare` take these
([all options](options.md)):

| | |
|---|---|
| `--gfm` | tables, strikethrough, autolinks, task lists |
| `-e NAME,...` | turn options on |
| `-d NAME,...` | turn options off, e.g. `raw_html` |
| `-X KEY=VALUE` | set an option, e.g. `heading_id_prefix=h-`, or one only comrak has, e.g. `spoiler=true` |

`markdown` takes `--skip-tags` and `-X`, e.g. `-X heading_style=setext`.

The exit code is 0, 1 if `format --check` or `compare` found something, or 2 for errors.
