//! The `mkconvert` command line, shared by the binary and the Python package.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};

use clap::{Args, Parser, Subcommand};
use mkconvert::{
    FormatOptions, HtmlEngine, HtmlToMarkdownOptions, ListMarker, MarkdownEngine, MarkdownOptions,
    SanitizeOptions, SanitizePreset, events, format_markdown, render, sanitize, to_markdown,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use similar::TextDiff;

/// Convert Markdown <-> HTML, format Markdown, show what a parser sees.
#[derive(Parser)]
#[command(name = "mkconvert", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Markdown -> HTML
    Html {
        /// Markdown file (`-`: stdin)
        #[arg(default_value = "-")]
        file: String,
        /// Parser: comrak or pulldown-cmark (default: comrak)
        #[arg(short, long)]
        parser: Option<MarkdownEngine>,
        /// Output file (default: stdout)
        #[arg(short, long)]
        output: Option<String>,
        /// Remove scripts, event handlers and other unsafe HTML
        #[arg(long)]
        sanitize: bool,
        #[command(flatten)]
        options: MarkdownArgs,
    },
    /// HTML -> Markdown
    Markdown {
        /// HTML file (`-`: stdin)
        #[arg(default_value = "-")]
        file: String,
        /// Converter: mdream or htmd (default: the first that supports the options)
        #[arg(short, long)]
        converter: Option<HtmlEngine>,
        /// Output file (default: stdout)
        #[arg(short, long)]
        output: Option<String>,
        /// Drop these elements (repeat or comma-separate)
        #[arg(long, value_delimiter = ',', value_name = "TAG")]
        skip_tags: Vec<String>,
        /// Set an option, e.g. `heading_style=setext` or `hr_style=asterisks`
        #[arg(short = 'X', value_name = "KEY=VALUE")]
        set: Vec<String>,
    },
    /// Normalize Markdown files
    Format {
        /// Markdown files (`-`: stdin)
        #[arg(default_value = "-")]
        files: Vec<String>,
        /// Wrap paragraphs at this width
        #[arg(long)]
        wrap: Option<usize>,
        /// Marker of unordered lists: `-`, `*` or `+`
        #[arg(long, default_value = "-", allow_hyphen_values = true)]
        list_marker: ListMarker,
        /// Rewrite the files
        #[arg(short, long, conflicts_with = "check")]
        in_place: bool,
        /// Exit with 1 if a file would change
        #[arg(long)]
        check: bool,
        #[command(flatten)]
        options: MarkdownArgs,
    },
    /// Print the parse events
    Events {
        /// Markdown file (`-`: stdin)
        #[arg(default_value = "-")]
        file: String,
        /// Parser: comrak or pulldown-cmark (default: comrak)
        #[arg(short, long)]
        parser: Option<MarkdownEngine>,
        /// With source offsets
        #[arg(long)]
        spans: bool,
        #[command(flatten)]
        options: MarkdownArgs,
    },
    /// Compare the HTML of the parsers; exits with 1 if it differs
    Compare {
        /// Markdown file (`-`: stdin)
        #[arg(default_value = "-")]
        file: String,
        /// Also compare whitespace between tags
        #[arg(long)]
        exact: bool,
        #[command(flatten)]
        options: MarkdownArgs,
    },
    /// List the engines and the options they lack
    List,
}

#[derive(Args)]
struct MarkdownArgs {
    /// Tables, strikethrough, autolinks and task lists
    #[arg(long)]
    gfm: bool,
    /// Turn options on (repeat or comma-separate), e.g. `footnotes,heading_ids`
    #[arg(short, long, value_delimiter = ',', value_name = "OPTION")]
    enable: Vec<String>,
    /// Turn options off, e.g. `raw_html`
    #[arg(short, long, value_delimiter = ',', value_name = "OPTION")]
    disable: Vec<String>,
    /// Set an option, e.g. `heading_id_prefix=h-` or comrak's `spoiler=true`
    #[arg(short = 'X', value_name = "KEY=VALUE")]
    set: Vec<String>,
}

impl MarkdownArgs {
    fn options(&self) -> Result<MarkdownOptions, String> {
        let base = if self.gfm {
            MarkdownOptions::gfm()
        } else {
            MarkdownOptions::default()
        };
        let mut changes = Vec::new();
        for (names, value) in [(&self.enable, true), (&self.disable, false)] {
            changes.extend(names.iter().map(|name| (name.clone(), Value::Bool(value))));
        }
        for item in &self.set {
            changes.push(key_value(item)?);
        }
        with_changes(&base, changes, "comrak")
    }
}

/// `KEY=VALUE`, the value as JSON if possible (`true`, `3`).
fn key_value(item: &str) -> Result<(String, Value), String> {
    let (key, value) = item
        .split_once('=')
        .ok_or_else(|| format!("expected KEY=VALUE, got {item:?}"))?;
    let value = serde_json::from_str(value).unwrap_or_else(|_| Value::String(value.to_owned()));
    Ok((key.to_owned(), value))
}

/// `base` with some options changed: common ones, or those in `engine`, the options of one engine.
fn with_changes<T: Serialize + DeserializeOwned>(
    base: &T,
    changes: Vec<(String, Value)>,
    engine: &str,
) -> Result<T, String> {
    let Ok(Value::Object(mut options)) = serde_json::to_value(base) else {
        unreachable!("options are structs");
    };
    for (name, value) in changes {
        let key = name.trim().replace('-', "_");
        if let Some(option) = options.get_mut(&key).filter(|_| key != engine) {
            *option = value;
        } else if let Some(Value::Object(special)) = options.get_mut(engine)
            && special.contains_key(&key)
        {
            special.insert(key, value);
        } else {
            return Err(format!(
                "unknown option {name:?}; choose from: {}",
                option_names(&options, engine).join(", ")
            ));
        }
    }
    serde_json::from_value(Value::Object(options)).map_err(|error| error.to_string())
}

fn option_names(options: &Map<String, Value>, engine: &str) -> Vec<String> {
    let mut names: Vec<String> = options.keys().filter(|k| *k != engine).cloned().collect();
    if let Some(Value::Object(special)) = options.get(engine) {
        names.extend(special.keys().map(|key| format!("{key} ({engine})")));
    }
    names
}

/// Run the command line with `args` (the first one is the program name) and return the exit code:
/// 0 on success, 1 if `format --check` or `compare` found something, 2 on errors.
pub fn main_from_args<I, T>(args: I) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) => {
            // Help and version go to stdout with exit code 0, usage errors to stderr with 2.
            let _ = error.print();
            return error.exit_code();
        }
    };
    match run(cli.command) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("mkconvert: error: {error}");
            2
        }
    }
}

fn run(command: Command) -> Result<i32, String> {
    match command {
        Command::Html {
            file,
            parser,
            output,
            sanitize: clean,
            options,
        } => {
            let options = options.options()?;
            let engine = markdown_engine(parser, &options);
            let mut html = render(&read(&file)?, engine, &options).html;
            if clean {
                let preset = SanitizePreset::Markdown;
                html = sanitize(
                    &html,
                    &SanitizeOptions {
                        preset,
                        extra_tags: Vec::new(),
                        extra_attributes: HashMap::new(),
                    },
                );
            }
            write(&html, output.as_deref())?;
            Ok(0)
        }
        Command::Markdown {
            file,
            converter,
            output,
            skip_tags,
            set,
        } => {
            let base = HtmlToMarkdownOptions {
                skip_tags,
                ..Default::default()
            };
            let changes = set
                .iter()
                .map(|item| key_value(item))
                .collect::<Result<_, _>>()?;
            let options = with_changes(&base, changes, "htmd")?;
            let engine = converter.unwrap_or_else(|| HtmlEngine::for_options(&options));
            warn(engine.as_str(), &engine.unsupported(&options));
            let html = read(&file)?;
            let markdown = to_markdown(&html, engine, &options).map_err(|e| e.to_string())?;
            write(&markdown, output.as_deref())?;
            Ok(0)
        }
        Command::Format {
            files,
            wrap,
            list_marker,
            in_place,
            check,
            options,
        } => {
            let options = options.options()?;
            let format = FormatOptions { wrap, list_marker };
            let mut code = 0;
            for path in &files {
                let text = read(path)?;
                let formatted = format_markdown(&text, &options, format);
                if check {
                    if formatted != text {
                        eprintln!("would reformat {path}");
                        code = 1;
                    }
                } else if in_place && path != "-" {
                    if formatted != text {
                        write(&formatted, Some(path))?;
                    }
                } else {
                    write(&formatted, None)?;
                }
            }
            Ok(code)
        }
        Command::Events {
            file,
            parser,
            spans,
            options,
        } => {
            let options = options.options()?;
            let engine = markdown_engine(parser, &options);
            let mut out = String::new();
            for (event, span) in events(&read(&file)?, engine, &options) {
                if spans {
                    let place = format!("{}:{}", span.start, span.end);
                    out += &format!("{place:>11}  {event:?}\n");
                } else {
                    out += &format!("{event:?}\n");
                }
            }
            write(&out, None)?;
            Ok(0)
        }
        Command::Compare {
            file,
            exact,
            options,
        } => compare(&read(&file)?, exact, &options.options()?),
        Command::List => {
            write(&list(), None)?;
            Ok(0)
        }
    }
}

fn markdown_engine(chosen: Option<MarkdownEngine>, options: &MarkdownOptions) -> MarkdownEngine {
    let engine = chosen.unwrap_or_else(|| MarkdownEngine::for_options(options));
    warn(engine.as_str(), &engine.unsupported(options));
    engine
}

fn warn(engine: &str, unsupported: &[&str]) {
    if !unsupported.is_empty() {
        let names = unsupported.join(", ");
        eprintln!("mkconvert: warning: {engine} does not support {names}; ignored");
    }
}

fn compare(text: &str, exact: bool, options: &MarkdownOptions) -> Result<i32, String> {
    let [first, second] = [MarkdownEngine::Comrak, MarkdownEngine::PulldownCmark].map(|engine| {
        warn(engine.as_str(), &engine.unsupported(options));
        let html = render(text, engine, options).html;
        (engine, if exact { html } else { one_tag_per_line(&html) })
    });
    if first.1 == second.1 {
        write("identical output\n", None)?;
        return Ok(0);
    }
    let diff = TextDiff::from_lines(&first.1, &second.1);
    let diff = diff
        .unified_diff()
        .header(first.0.as_str(), second.0.as_str())
        .to_string();
    write(&diff, None)?;
    Ok(1)
}

/// One tag per line, without the whitespace between tags (layout, not content).
fn one_tag_per_line(html: &str) -> String {
    let mut out = String::with_capacity(html.len() * 5 / 4);
    for (i, part) in html.split('>').enumerate() {
        if i > 0 {
            out.push('>');
            if part.trim_start().starts_with('<') {
                out.push('\n');
                out.push_str(part.trim_start());
                continue;
            }
        }
        out.push_str(part);
    }
    let lines: Vec<_> = out.trim().lines().map(str::trim).collect();
    lines.join("\n") + "\n"
}

fn list() -> String {
    // Every option set, so that `unsupported` names all that an engine lacks.
    let mut markdown = MarkdownOptions {
        autolinks: true,
        mark: true,
        ..Default::default()
    };
    markdown.comrak.spoiler = true;
    let set = |changes: &[&str]| {
        let changes = changes
            .iter()
            .filter_map(|item| key_value(item).ok())
            .collect();
        with_changes(&HtmlToMarkdownOptions::default(), changes, "htmd").unwrap_or_default()
    };
    let html = set(&[
        "heading_style=setext",
        "bullet_marker=*",
        "code_block_style=indented",
        "code_fence=~~~",
        "line_break=backslash",
        "link_style=reference",
        "hr_style=asterisks",
    ]);
    let line = |name: &str, unsupported: Vec<&str>| {
        let lacks = match unsupported.as_slice() {
            [] => "all options".to_owned(),
            names => format!("all options but {}", names.join(", ")),
        };
        format!("  {name:<16}{lacks}\n")
    };
    let mut out = "Parsers (Markdown -> HTML, events)\n".to_owned();
    for engine in MarkdownEngine::ALL {
        out += &line(engine.as_str(), engine.unsupported(&markdown));
    }
    out += "Converters (HTML -> Markdown)\n";
    for engine in HtmlEngine::ALL {
        out += &line(engine.as_str(), engine.unsupported(&html));
    }
    out
}

fn read(path: &str) -> Result<String, String> {
    let text = if path == "-" {
        let mut text = String::new();
        io::stdin().read_to_string(&mut text).map(|_| text)
    } else {
        fs::read_to_string(path)
    };
    text.map_err(|error| format!("{path}: {error}"))
}

fn write(text: &str, path: Option<&str>) -> Result<(), String> {
    if let Some(path) = path.filter(|path| *path != "-") {
        return fs::write(path, text).map_err(|error| format!("{path}: {error}"));
    }
    let mut out = io::stdout().lock();
    let end = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let written = write!(out, "{text}{end}").and_then(|()| out.flush());
    match written {
        // The reader has seen enough, e.g. `head`.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other.map_err(|error| format!("stdout: {error}")),
    }
}
