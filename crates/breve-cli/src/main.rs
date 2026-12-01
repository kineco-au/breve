use std::io::Read;
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "breve", version = version_text(), about = "Check, convert and render Breve music notation")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Check a Breve file and print every error (story 050).
    Check {
        /// The file, or `-` for standard input.
        file: String,
        /// Print the result as JSON on standard output.
        #[arg(long)]
        json: bool,
    },
    /// Convert between Breve, MusicXML, MIDI and MEI (story 051).
    Convert {
        /// The file to read, or `-` for standard input.
        input: String,
        /// The file to write, or `-` for standard output.
        output: String,
        /// The input's format, if not its extension's: breve, musicxml, mxl, midi.
        #[arg(long)]
        from: Option<String>,
        /// The output's format, if not its extension's: breve, musicxml, mxl, midi, mei.
        #[arg(long)]
        to: Option<String>,
        /// Only these bars: `9-12`, or `2:9-12` in movement 2.
        #[arg(long)]
        bars: Option<String>,
        /// Write nothing and exit 1 if the reader dropped any music; layout
        /// alone does not count.
        #[arg(long)]
        strict: bool,
        /// List every place something was dropped, not just the summary.
        #[arg(long)]
        verbose: bool,
    },
    /// Render to SVG or PDF, through the `breve-render` binary (story 052).
    #[command(disable_help_flag = true)]
    Render {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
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
        Some(Commands::Render { args }) => render(&args),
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
            from: from.as_deref(),
            to: to.as_deref(),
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

struct Conversion<'a> {
    input: &'a str,
    output: &'a str,
    from: Option<&'a str>,
    to: Option<&'a str>,
    bars: Option<&'a str>,
    strict: bool,
    verbose: bool,
}

/// A file's format: the flag's if given, else its extension's.
fn format_of(
    flag: Option<&str>,
    path: &str,
    which: &str,
) -> Result<Option<breve::export::Format>, (u8, String)> {
    use breve::export::Format;
    if let Some(name) = flag {
        return Format::from_name(name).map(Some).ok_or_else(|| {
            (
                USAGE,
                format!("--{which} is breve, musicxml, mxl, midi or mei, not {name}"),
            )
        });
    }
    if path == "-" {
        return Ok(None);
    }
    let ext = std::path::Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    Format::from_extension(&ext).map(Some).ok_or_else(|| {
        (
            USAGE,
            format!(
                "{path}: give a .breve, .musicxml, .xml, .mxl, .mid, .midi or .mei file, or --{which}"
            ),
        )
    })
}

fn convert(c: &Conversion) -> Result<(), (u8, String)> {
    use breve::export::Format;
    let from = format_of(c.from, c.input, "from")?.unwrap_or(Format::Breve);
    let Some(to) = format_of(c.to, c.output, "to")? else {
        return Err((USAGE, "writing to standard output needs --to".into()));
    };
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
            format!("{} (Breve 0.1)", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
