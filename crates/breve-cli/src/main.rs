use std::io::Read;
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};

mod serve;

#[derive(Parser)]
#[command(
    name = "breve",
    version = version_text(),
    about = "Check, convert, edit and render Breve music notation",
    long_about = "Check, convert, edit and render Breve music notation.

Two commands: `breve` needs only the library; `breve-render` links Verovio, so it is kept apart, and `breve render` runs it.",
    after_long_help = "Every command exits 0 on success, 1 when the input does not check or read, and 2 for usage and I/O errors. Messages go to standard error."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Check a Breve file and print every error.
    #[command(
        long_about = "Check a Breve file against the grammar and validation (SPEC.md section 16 and appendix A), and print every error.

Every error is printed as `FILE:LINE:COLUMN: bar N: message` (`<stdin>` for standard input), then the count. A valid file prints nothing. Only Breve is checked; other formats are read by `breve convert`.",
        after_long_help = "With --json, standard output holds `{\"valid\": …, \"errors\": [{\"line\", \"column\", \"bar\", \"token\", \"message\"}, …]}` instead."
    )]
    Check {
        /// The file, or `-` for standard input.
        file: String,
        /// Print the result as JSON on standard output.
        #[arg(long)]
        json: bool,
    },
    /// Convert between Breve, MusicXML, MIDI and MEI.
    #[command(
        long_about = "Convert between Breve, MusicXML, MIDI and MEI.

--from and --to name the formats: file names never choose one. IN `-` reads standard input, and OUT `-` writes standard output. OUT is overwritten.

Every pair converts through the score model, not through Breve text. System and page breaks read from MusicXML are written to MusicXML and MEI.

What the reader could not hold prints to standard error as one summary line: `IN: 3 × wedge (bars 4, 9 on Vn); 41 layout elements not kept`.",
        after_long_help = "Formats:

| Format | What it is | Read | Written |
|---|---|---|---|
| `breve` | Breve | yes | yes |
| `musicxml` | MusicXML | yes | yes |
| `mxl` | Compressed MusicXML | yes | yes |
| `midi` | Standard MIDI file | yes | yes |
| `mei` | MEI | no | yes |

Exits 0 when written, 1 when the input does not read, a range has no bars or --strict refused, and 2 for usage and I/O errors."
    )]
    Convert {
        /// The file to read, or `-` for standard input.
        #[arg(value_name = "IN")]
        input: String,
        /// The file to write, or `-` for standard output.
        #[arg(value_name = "OUT")]
        output: String,
        /// IN's format.
        #[arg(long, value_parser = ["breve", "musicxml", "mxl", "midi"])]
        from: String,
        /// What to write.
        #[arg(long, value_parser = ["breve", "musicxml", "mxl", "midi", "mei"])]
        to: String,
        /// Only these bars, `9-12`, or `2:9-12` in movement 2, written as a
        /// fragment with what is in force at its start.
        #[arg(long)]
        bars: Option<String>,
        /// Write nothing and exit 1 if the reader dropped any music; layout
        /// alone does not count.
        #[arg(long)]
        strict: bool,
        /// List every place something was dropped (`IN: skipped ELEMENT, bar
        /// N, STAFF`) and each layout element's count (`IN: layout print ×
        /// 14`), then the summary.
        #[arg(long)]
        verbose: bool,
    },
    /// Print a range of bars, or the header, as the edits take them back.
    #[command(
        long_about = "Print a range of bars of a Breve file as a fragment, with what is in force where it starts, or the header alone. What it prints is what `breve edit` takes back: edit it and write it with `breve edit FILE replace RANGE`, or `breve edit FILE header` for the header.",
        after_long_help = "Exits 0 when printed, 1 when the file does not read or the range has no bars, and 2 for usage and I/O errors."
    )]
    Bars {
        /// The Breve file.
        file: String,
        /// The bars: `9-12`, `9`, or `2:9-12` in movement 2.
        #[arg(required_unless_present = "header", conflicts_with = "header")]
        range: Option<String>,
        /// Only these staves, as labels (`Vn,Pf.R`); the `tempo:` and
        /// `chords:` lines are always printed.
        #[arg(long, value_delimiter = ',')]
        staves: Vec<String>,
        /// Print the header alone.
        #[arg(long)]
        header: bool,
    },
    /// Edit a Breve file's bars or header, or apply a batch of edits.
    #[command(
        long_about = "Edit a Breve file a few bars at a time: replace a range of bars, insert bars, delete them, or replace the header. The rules (what each edit may change, spans and ties crossing the bars written, and what is refused) are the library's, in docs/edit.md.

The content (Breve bars as a fragment, or for `header` the header alone) comes from standard input, or from --content FILE. It is numbered as the bars it writes: `bar 9` for a replace of bar 9, and for an insert after bar 12, `bar 13`.

The file is rewritten in place, in canonical form, unless -o names another file, or `-` for standard output. A refused edit changes nothing: its errors are printed as `breve check` prints them, with the line and column in the content.",
        after_long_help = "A batch, --steps STEPS, applies several edits as one, all or none. STEPS is a JSON file: a list of steps, each with `edit` (`replace`, `insert`, `delete` or `header`) and what that edit takes: `bars` (`9-12`), `parts` (`[\"Vn\", \"Pf.R v2\"]`), `after` (`\"12\"`, `\"2:0\"`) and `content`. Every step names bars, and numbers its content, as they were before the first, so a delete does not move the bars a later step names. A bar an earlier step removed cannot be named. Errors say which step failed, counting from 1.

Exits 0 when written, 1 when the file does not read or an edit is refused, and 2 for usage and I/O errors."
    )]
    Edit {
        /// The Breve file.
        file: String,
        /// Write the result here instead of FILE; `-` for standard output.
        #[arg(short, long, global = true, value_name = "OUT")]
        output: Option<String>,
        /// Print a refused edit's errors as JSON on standard output, as
        /// `breve check --json` prints a file's.
        #[arg(long, global = true)]
        json: bool,
        /// Apply a batch of edits from this JSON file.
        #[arg(long, value_name = "STEPS")]
        steps: Option<String>,
        #[command(subcommand)]
        edit: Option<EditCommand>,
    },
    /// Open a score in the browser, to edit its markup beside its drawing.
    #[command(
        long_about = "Open a Breve file in the browser, to edit its markup beside its drawing.

Serves one page on 127.0.0.1 (or --address), prints its URL on standard output, and opens it in the browser. The page shows the markup and the score drawn as SVG. The drawing follows the markup as it is typed, and its errors are listed as they appear; the file is written only by Save, and not while the markup has errors. Export PDF saves the markup as it stands as a PDF, through the browser's save dialog where it has one. Ctrl-C stops the server.

Drawing runs `breve-render` from the PATH, as `breve render` does. Without it, the markup can still be edited and saved.

Only requests to the printed address are answered, and saves from other sites are refused.",
        after_long_help = "Exits 0 when stopped, and 2 when FILE cannot be read or the port cannot be used."
    )]
    Serve {
        /// The Breve file to edit.
        file: String,
        /// The address to listen on. Another than 127.0.0.1 can expose the
        /// file to the network: it is for a container, whose port is published
        /// to the host's 127.0.0.1.
        #[arg(long, env = "BREVE_SERVE_ADDRESS", default_value = "127.0.0.1")]
        address: std::net::IpAddr,
        /// The port to listen on; 0 picks a free one.
        #[arg(long, env = "BREVE_SERVE_PORT", default_value_t = 0)]
        port: u16,
        /// Print the URL without opening the browser.
        #[arg(long)]
        no_open: bool,
    },
    /// Render to SVG or PDF, through `breve-render`.
    #[command(
        disable_help_flag = true,
        long_about = "Render to SVG or PDF: runs `breve-render` from the PATH with the same arguments, and passes its exit code through. Without `breve-render` on the PATH, says so and exits 2. Its arguments are `breve-render`'s: see `breve-render --help`."
    )]
    Render {
        /// `breve-render`'s arguments.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

#[derive(Subcommand)]
enum EditCommand {
    /// Write the content in place of a range of bars.
    Replace {
        /// The bars: `9-12`, `9`, or `2:9-12` in movement 2.
        range: String,
        /// Only these staves or voices (`Vn,Pf.R v2`); others are kept.
        /// Without it, every staff, and the bars' key, meter and form may
        /// change.
        #[arg(long, value_delimiter = ',')]
        parts: Vec<String>,
        /// Read the content from this file instead of standard input.
        #[arg(long, value_name = "FILE")]
        content: Option<String>,
    },
    /// Insert the content's bars after a bar.
    Insert {
        /// The bar to insert after: `12`, `0` before the first, `2:0` before
        /// movement 2's first.
        #[arg(long)]
        after: String,
        /// Read the content from this file instead of standard input.
        #[arg(long, value_name = "FILE")]
        content: Option<String>,
    },
    /// Delete a range of bars.
    Delete {
        /// The bars: `9-12`, `9`, or `2:9-12` in movement 2.
        range: String,
    },
    /// Replace the header, keeping every bar.
    Header {
        /// Read the header from this file instead of standard input.
        #[arg(long, value_name = "FILE")]
        content: Option<String>,
    },
}

/// Valid, invalid, and usage or I/O errors.
const VALID: u8 = 0;
const INVALID: u8 = 1;
const USAGE: u8 = 2;

fn version_text() -> String {
    format!(
        "{} (Breve {})",
        env!("CARGO_PKG_VERSION"),
        breve::language_version()
    )
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    ExitCode::from(match cli.command {
        Some(Commands::Check { file, json }) => check(&file, json),
        Some(Commands::Serve {
            file,
            address,
            port,
            no_open,
        }) => serve::serve(&file, address, port, !no_open),
        Some(Commands::Render { args }) => render(&args),
        Some(Commands::Bars {
            file,
            range,
            staves,
            header,
        }) => report(bars(&file, range.as_deref(), &staves, header)),
        Some(Commands::Edit {
            file,
            output,
            json,
            steps,
            edit,
        }) => edit_file(&file, output.as_deref(), json, steps.as_deref(), edit),
        Some(Commands::Convert {
            input,
            output,
            from,
            to,
            bars,
            strict,
            verbose,
        }) => match convert(&Conversion {
            input: &input,
            output: &output,
            from: &from,
            to: &to,
            bars: bars.as_deref(),
            strict,
            verbose,
        }) {
            Ok(()) => VALID,
            Err((code, message)) => {
                eprintln!("breve: {message}");
                code
            }
        },
        None => {
            eprintln!("breve: give a command; see breve --help");
            USAGE
        }
    })
}

/// The text of `file`, or standard input for `-`.
fn read_text(file: &str) -> Result<String, String> {
    if file == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| format!("standard input: {e}"))?;
        return Ok(text);
    }
    std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))
}

/// A parse error, as `--json` prints it.
fn error_json(e: &breve::ParseError) -> serde_json::Value {
    serde_json::json!({
        "line": e.line,
        "column": e.column,
        "bar": e.bar,
        "token": e.token,
        "message": e.kind.to_string(),
    })
}

fn check(file: &str, json: bool) -> u8 {
    let text = match read_text(file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("breve: {e}");
            return USAGE;
        }
    };
    let errors = match breve::parse(&text) {
        Ok(_) => Vec::new(),
        Err(errors) => errors,
    };
    let name = if file == "-" { "<stdin>" } else { file };
    if json {
        let out = serde_json::json!({
            "valid": errors.is_empty(),
            "errors": errors.iter().map(error_json).collect::<Vec<_>>(),
        });
        println!("{out}");
    } else if !errors.is_empty() {
        for e in &errors {
            eprintln!("{name}:{e}");
        }
        let n = errors.len();
        eprintln!("{n} error{}", if n == 1 { "" } else { "s" });
    }
    if errors.is_empty() { VALID } else { INVALID }
}

/// Prints a command's failure, unless it printed its own, and gives its exit
/// code.
fn report(result: Result<(), (u8, String)>) -> u8 {
    match result {
        Ok(()) => VALID,
        Err((code, message)) => {
            if !message.is_empty() {
                eprintln!("breve: {message}");
            }
            code
        }
    }
}

/// A Breve file read as a score. Another format is refused (convert it
/// first), and parse errors are printed as `breve check` prints them.
fn read_breve(file: &str) -> Result<breve::model::Score, (u8, String)> {
    let ext = std::path::Path::new(file)
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some(format) = breve::export::Format::from_extension(&ext)
        && format != breve::export::Format::Breve
    {
        return Err((
            USAGE,
            format!(
                "{file} is {}: convert it to Breve first (breve convert)",
                format.name()
            ),
        ));
    }
    let text = read_text(file).map_err(|e| (USAGE, e))?;
    if text.trim().is_empty() {
        let name = if file == "-" { "<stdin>" } else { file };
        return Err((INVALID, format!("{name}: empty, no score")));
    }
    breve::parse(&text).map_err(|errors| {
        let name = if file == "-" { "<stdin>" } else { file };
        for e in &errors {
            eprintln!("{name}:{e}");
        }
        let n = errors.len();
        (
            INVALID,
            format!("{n} error{}", if n == 1 { "" } else { "s" }),
        )
    })
}

/// A range of bars as the commands write them: `9-12`, `9`, `2:9-12`.
fn range_of(text: &str) -> Result<breve::model::BarRange, (u8, String)> {
    text.parse().map_err(|_| {
        (
            USAGE,
            format!("{text:?} is not a range such as 9-12, or 2:9-12 in movement 2"),
        )
    })
}

/// A bar to insert after: `12`, `0`, or `2:0` in movement 2.
fn after_of(text: &str) -> Result<(u32, u32), (u8, String)> {
    let (movement, bar) = match text.split_once(':') {
        Some((m, b)) => (m.trim().parse().ok(), b.trim().parse().ok()),
        None => (Some(1), text.trim().parse().ok()),
    };
    movement.zip(bar).ok_or_else(|| {
        (
            USAGE,
            format!("{text:?} is not a bar such as 12, 0, or 2:0 in movement 2"),
        )
    })
}

fn bars(
    file: &str,
    range: Option<&str>,
    staves: &[String],
    header: bool,
) -> Result<(), (u8, String)> {
    let score = read_breve(file)?;
    let text = if header {
        breve::print_header(&score)
    } else {
        let range = range_of(range.unwrap_or_default())?;
        if staves.is_empty() {
            breve::print_range(&score, range.movement, range.bars)
        } else {
            let mut ids = Vec::new();
            for label in staves {
                let staff = score.staff(label.trim()).ok_or_else(|| {
                    let all: Vec<String> = (0..score.staves().len())
                        .map(|i| score.staff_label(breve::model::StaffId::from_index(i)))
                        .collect();
                    (
                        INVALID,
                        format!(
                            "{file}: no staff {label:?}; the staves are {}",
                            all.join(", ")
                        ),
                    )
                })?;
                ids.push(staff);
            }
            breve::print_staves(&score, range.movement, range.bars, &ids)
        }
    }
    .map_err(|e| (INVALID, format!("{file}: {e}")))?;
    print!("{text}");
    Ok(())
}

/// The content an edit writes: from `--content FILE`, else standard input.
fn content_of(content: Option<&str>) -> Result<(String, String), (u8, String)> {
    let path = content.unwrap_or("-");
    let text = read_text(path).map_err(|e| (USAGE, e))?;
    let name = if path == "-" { "<stdin>" } else { path };
    Ok((name.to_owned(), text))
}

/// A batch's steps, from its JSON file.
fn steps_of(path: &str) -> Result<(Vec<breve::edit::Step>, Vec<String>), (u8, String)> {
    use breve::edit::Step;
    let text = read_text(path).map_err(|e| (USAGE, e))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| (USAGE, format!("{path}: {e}")))?;
    let list = json
        .as_array()
        .ok_or_else(|| (USAGE, format!("{path}: a list of steps")))?;
    let mut steps = Vec::new();
    for (k, step) in list.iter().enumerate() {
        let at = |message: String| (USAGE, format!("{path}: step {}: {message}", k + 1));
        let content = || {
            step["content"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| at("needs `content`".into()))
        };
        let range = || {
            step["bars"]
                .as_str()
                .ok_or_else(|| at("needs `bars`".into()))
                .and_then(|b| range_of(b).map_err(|(_, m)| at(m)))
        };
        steps.push(match step["edit"].as_str() {
            Some("replace") => Step::Replace {
                range: range()?,
                parts: match &step["parts"] {
                    serde_json::Value::Null => Vec::new(),
                    serde_json::Value::Array(list) => list
                        .iter()
                        .map(|p| p.as_str().map(str::to_owned))
                        .collect::<Option<Vec<_>>>()
                        .ok_or_else(|| at("`parts` is a list of labels".into()))?,
                    _ => return Err(at("`parts` is a list of labels".into())),
                },
                content: content()?,
            },
            Some("insert") => {
                let after = match &step["after"] {
                    serde_json::Value::String(t) => t.clone(),
                    serde_json::Value::Number(n) => n.to_string(),
                    _ => return Err(at("needs `after`".into())),
                };
                let (movement, after) = after_of(&after).map_err(|(_, m)| at(m))?;
                Step::Insert {
                    movement,
                    after,
                    content: content()?,
                }
            }
            Some("delete") => Step::Delete { range: range()? },
            Some("header") => Step::Header {
                content: content()?,
            },
            _ => {
                return Err(at("`edit` is replace, insert, delete or header".into()));
            }
        });
    }
    let names = (1..=steps.len())
        .map(|k| format!("{path}: step {k}"))
        .collect();
    Ok((steps, names))
}

fn edit_file(
    file: &str,
    output: Option<&str>,
    json: bool,
    steps: Option<&str>,
    edit: Option<EditCommand>,
) -> u8 {
    report(edit_run(file, output, json, steps, edit))
}

fn edit_run(
    file: &str,
    output: Option<&str>,
    json: bool,
    steps: Option<&str>,
    edit: Option<EditCommand>,
) -> Result<(), (u8, String)> {
    use breve::edit::Step;
    let score = read_breve(file)?;
    let reads_stdin = match &edit {
        Some(EditCommand::Replace { content, .. })
        | Some(EditCommand::Insert { content, .. })
        | Some(EditCommand::Header { content }) => content.is_none(),
        _ => false,
    };
    if file == "-" && reads_stdin {
        return Err((
            USAGE,
            "with the file on standard input, give the content with --content".into(),
        ));
    }
    let (batch, sources): (Vec<Step>, Vec<String>) = match (steps, edit) {
        (Some(path), None) => steps_of(path)?,
        (None, Some(edit)) => {
            let (step, source) = match edit {
                EditCommand::Replace {
                    range,
                    parts,
                    content,
                } => {
                    let range = range_of(&range)?;
                    let (name, text) = content_of(content.as_deref())?;
                    (
                        Step::Replace {
                            range,
                            parts,
                            content: text,
                        },
                        name,
                    )
                }
                EditCommand::Insert { after, content } => {
                    let (movement, after) = after_of(&after)?;
                    let (name, text) = content_of(content.as_deref())?;
                    (
                        Step::Insert {
                            movement,
                            after,
                            content: text,
                        },
                        name,
                    )
                }
                EditCommand::Delete { range } => (
                    Step::Delete {
                        range: range_of(&range)?,
                    },
                    file.to_owned(),
                ),
                EditCommand::Header { content } => {
                    let (name, text) = content_of(content.as_deref())?;
                    (Step::Header { content: text }, name)
                }
            };
            (vec![step], vec![source])
        }
        (Some(_), Some(_)) => {
            return Err((USAGE, "give --steps or an edit, not both".into()));
        }
        (None, None) => {
            return Err((
                USAGE,
                "give an edit (replace, insert, delete, header) or --steps".into(),
            ));
        }
    };
    let edited = match breve::edit::batch(&score, &batch) {
        Ok(edited) => edited,
        Err(refused) => {
            let several = steps.is_some();
            if json {
                let out = serde_json::json!({
                    "valid": false,
                    "step": several.then_some(refused.step + 1),
                    "errors": refused.errors.iter().map(|e| serde_json::json!({
                        "line": e.line,
                        "column": e.column,
                        "bar": e.bar,
                        "token": e.token,
                        "message": e.message,
                    })).collect::<Vec<_>>(),
                });
                println!("{out}");
            } else {
                let source = &sources[refused.step];
                for e in &refused.errors {
                    if e.line.is_some() {
                        eprintln!("{source}:{e}");
                    } else {
                        eprintln!("{source}: {e}");
                    }
                }
            }
            return Err((INVALID, String::new()));
        }
    };
    let text = breve::print(&edited.score).map_err(|e| (INVALID, e.to_string()))?;
    let out = output.unwrap_or(file);
    if out == "-" {
        print!("{text}");
    } else {
        std::fs::write(out, text).map_err(|e| (USAGE, format!("{out}: {e}")))?;
    }
    Ok(())
}

struct Conversion<'a> {
    input: &'a str,
    output: &'a str,
    from: &'a str,
    to: &'a str,
    bars: Option<&'a str>,
    strict: bool,
    verbose: bool,
}

fn convert(c: &Conversion) -> Result<(), (u8, String)> {
    use breve::export::Format;
    let named = |name: &str, which: &str| {
        Format::from_name(name).ok_or_else(|| (USAGE, format!("--{which} {name} is not a format")))
    };
    let from = named(c.from, "from")?;
    let to = named(c.to, "to")?;
    let Some(reader) = from.reader() else {
        return Err((USAGE, format!("{} is written, not read", from.name())));
    };
    let name = if c.input == "-" { "<stdin>" } else { c.input };
    let bytes = if c.input == "-" {
        let mut b = Vec::new();
        std::io::stdin()
            .read_to_end(&mut b)
            .map_err(|e| (USAGE, format!("standard input: {e}")))?;
        b
    } else {
        std::fs::read(c.input).map_err(|e| (USAGE, format!("{}: {e}", c.input)))?
    };
    // An empty input is a stage before this that failed: refused, not
    // converted to an empty score.
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Err((INVALID, format!("{name}: empty, nothing to convert")));
    }
    let imported =
        breve::import::read(&bytes, reader).map_err(|e| (INVALID, format!("{name}: {e}")))?;
    let report = imported.report();
    if c.verbose {
        for s in imported
            .skipped
            .iter()
            .filter(|s| s.kind == breve::import::Kind::Music)
        {
            let bar = s.bar.map(|b| format!(", bar {b}")).unwrap_or_default();
            let staff = s
                .staff
                .as_ref()
                .map(|s| format!(", {s}"))
                .unwrap_or_default();
            eprintln!("{name}: skipped {}{bar}{staff}", s.element);
        }
        for (element, n) in &report.layout {
            eprintln!("{name}: layout {element} × {n}");
        }
    }
    if report != breve::import::Report::default() {
        eprintln!("{name}: {}", report.summary());
    }
    if c.strict && report.music() > 0 {
        let n = report.music();
        return Err((
            INVALID,
            format!("{name}: {n} dropped; --strict writes nothing"),
        ));
    }
    let (score, layout) = match c.bars {
        None => (imported.score, imported.layout),
        Some(bars) => {
            let range: breve::model::BarRange = bars.parse().map_err(|_| {
                (
                    USAGE,
                    "--bars is a range such as 9-12, or 2:9-12 in movement 2".to_owned(),
                )
            })?;
            let score = &imported.score;
            let text = breve::print_range(score, range.movement, range.bars.clone())
                .map_err(|e| (INVALID, format!("{name}: {e}")))?;
            let indexes: Vec<usize> = (0..score.bars().len())
                .filter(|&i| {
                    score.movement_of(i).map_or(1, |m| m.number) == range.movement
                        && range.bars.contains(&score.bars()[i].number)
                })
                .collect();
            let first = indexes.first().copied().unwrap_or(0);
            let end = indexes.last().map_or(0, |l| l + 1);
            let fragment = breve::parse(&text)
                .map_err(|_| (INVALID, format!("{name}: the range does not read back")))?;
            (fragment, imported.layout.range(first, end))
        }
    };
    let out =
        breve::export::write(&score, &layout, to).map_err(|e| (INVALID, format!("{name}: {e}")))?;
    if c.output == "-" {
        use std::io::Write;
        std::io::stdout()
            .write_all(&out)
            .map_err(|e| (USAGE, e.to_string()))?;
    } else {
        std::fs::write(c.output, &out).map_err(|e| (USAGE, format!("{}: {e}", c.output)))?;
    }
    Ok(())
}

/// Runs `breve-render` from the `PATH` with the same arguments.
fn render(args: &[String]) -> u8 {
    match Command::new("breve-render").args(args).status() {
        Ok(status) => status.code().map_or(USAGE, |c| c.clamp(0, 255) as u8),
        Err(_) => {
            eprintln!(
                "breve: breve render needs the breve-render binary, built with Verovio; see the README"
            );
            USAGE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn version_names_tool_and_language() {
        assert_eq!(
            version_text(),
            format!("{} (Breve 0.2)", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    const GENERATED: &str = "<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->";

    /// The file a command's section goes in: `breve.md`, `breve-render.md`,
    /// and for `breve edit replace`, `edit-replace.md`.
    fn section_file(heading: &str) -> String {
        match heading.strip_prefix("breve ") {
            Some(path) => format!("{}.md", path.replace(' ', "-")),
            None => format!("{heading}.md"),
        }
    }

    /// The command a section's heading names.
    fn command_at<'a>(
        breve: &'a clap::Command,
        render: &'a clap::Command,
        heading: &str,
    ) -> &'a clap::Command {
        if heading == "breve-render" {
            return render;
        }
        let mut command = breve;
        for name in heading.split(' ').skip(1) {
            command = command
                .find_subcommand(name)
                .unwrap_or_else(|| panic!("no command `{heading}`"));
        }
        command
    }

    /// `docs/cli/`, generated from both commands' help (story 096): a README
    /// linking to one file per command.
    fn cli_docs() -> Vec<(String, String)> {
        let options = clap_markdown::MarkdownOptions::new()
            .show_footer(false)
            .show_table_of_contents(false);
        let breve = Cli::command();
        let render = breve_render::cli::Args::command();
        let markdown = format!(
            "{}\n{}",
            clap_markdown::help_markdown_command_custom(&breve, &options),
            clap_markdown::help_markdown_command_custom(&render, &options)
        );
        let mut sections: Vec<(String, Vec<&str>)> = Vec::new();
        for line in markdown.lines() {
            if let Some(name) = line.strip_prefix("## `").and_then(|l| l.strip_suffix('`')) {
                sections.push((name.to_owned(), Vec::new()));
            } else if let Some((_, body)) = sections.last_mut() {
                body.push(line);
            }
        }
        let tidy = |text: String| {
            let mut text = text.trim().to_owned() + "\n";
            while text.contains("\n\n\n") {
                text = text.replace("\n\n\n", "\n\n");
            }
            text
        };
        let mut files = Vec::new();
        let mut index = Vec::new();
        for (heading, body) in &sections {
            let file = section_file(heading);
            let command = command_at(&breve, &render, heading);
            let mut body = body.join("\n");
            // A section's list of subcommands links to their files.
            for sub in command.get_subcommands() {
                let name = sub.get_name();
                let target = section_file(&format!("{heading} {name}"));
                body = body.replace(
                    &format!("* `{name}` —"),
                    &format!("* [`{name}`]({target}) —"),
                );
            }
            files.push((
                file.clone(),
                tidy(format!("# `{heading}`\n\n{GENERATED}\n\n{body}")),
            ));
            let about = command
                .get_about()
                .map(ToString::to_string)
                .unwrap_or_default();
            index.push(format!(
                "| [`{heading}`]({file}) | {} |",
                about.trim_end_matches('.')
            ));
        }
        let readme = format!(
            "# The command line\n\n{GENERATED}\n\nTwo commands: `breve` needs only the library; `breve-render` links Verovio, so it is kept apart, and `breve render` runs it. Exit codes and what every command shares are in [`breve`](breve.md); the [examples](../../README.md#examples) in the root README pipe a score through edits to MIDI, audio, MEI and MusicXML.\n\n| Command | What it does |\n|---|---|\n{}\n",
            index.join("\n")
        );
        files.insert(0, ("README.md".to_owned(), readme));
        files
    }

    /// `BREVE_BLESS=1` rewrites them, and removes any file left from a
    /// command that is gone (the `cli-docs` script).
    #[test]
    fn the_docs_match_the_commands() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/cli");
        let docs = cli_docs();
        let names: Vec<&str> = docs.iter().map(|(n, _)| n.as_str()).collect();
        if std::env::var_os("BREVE_BLESS").is_some() {
            std::fs::create_dir_all(&dir).unwrap();
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if !names.contains(&name.as_str()) {
                    std::fs::remove_file(&path).unwrap();
                }
            }
            for (name, text) in &docs {
                std::fs::write(dir.join(name), text).unwrap();
            }
        }
        let mut stale: Vec<String> = Vec::new();
        for (name, text) in &docs {
            if std::fs::read_to_string(dir.join(name)).unwrap_or_default() != *text {
                stale.push(name.clone());
            }
        }
        for entry in std::fs::read_dir(&dir).into_iter().flatten() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            if !names.contains(&name.as_str()) {
                stale.push(name);
            }
        }
        assert!(
            stale.is_empty(),
            "docs/cli/ is out of date ({}): run the cli-docs script",
            stale.join(", ")
        );
    }
}
