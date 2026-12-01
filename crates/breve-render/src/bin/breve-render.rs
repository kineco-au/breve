//! `breve-render IN OUT`: a score as SVG pages or a PDF (story 052). Kept apart
//! from `breve` so that only rendering needs Verovio; `breve render` runs it.

use std::io::{Read, Write};
use std::path::Path;
use std::process::ExitCode;

use breve::import::{Format, read};
use breve_render::{Breaks, Options, Page, Renderer};
use clap::Parser;

/// Render a score to SVG or PDF, chosen by OUT's extension.
#[derive(Parser)]
#[command(name = "breve-render", version)]
struct Args {
    /// Breve, MusicXML (.musicxml, .xml) or MIDI (.mid, .midi); `-` reads Breve
    /// from standard input.
    input: String,
    /// `.svg` (several pages are written as NAME-1.svg, NAME-2.svg, …) or
    /// `.pdf`; `-` writes a PDF to standard output.
    output: String,
    /// Only these bars, in context: `9-12`, `9`, or `2:9-12` in movement 2.
    #[arg(long, conflicts_with = "part")]
    bars: Option<String>,
    /// One instrument's part, by its short name (`Vn`), with multi-bar rests.
    #[arg(long)]
    part: Option<String>,
    /// `a4` or `letter`.
    #[arg(long, default_value = "a4")]
    page: String,
    /// Transposing instruments at concert pitch.
    #[arg(long)]
    concert: bool,
    /// One system on one page, as wide as it needs (SVG only).
    #[arg(long)]
    one_system: bool,
    /// Leave the Breve out of a PDF's metadata.
    #[arg(long)]
    no_source: bool,
}

const INVALID: u8 = 1;
const USAGE: u8 = 2;

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, message)) => {
            eprintln!("breve-render: {message}");
            ExitCode::from(code)
        }
    }
}

type Fail = (u8, String);

fn usage(message: impl Into<String>) -> Fail {
    (USAGE, message.into())
}

fn extension(path: &str) -> Option<String> {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
}

/// The input as Breve text: as written for Breve, printed for other formats.
fn breve_text(input: &str) -> Result<String, Fail> {
    if input == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| usage(format!("standard input: {e}")))?;
        return Ok(text);
    }
    let format = extension(input)
        .and_then(|e| Format::from_extension(&e))
        .ok_or_else(|| {
            usage(format!(
                "{input}: give a .breve, .musicxml, .xml, .mxl, .mid or .midi file"
            ))
        })?;
    let bytes = std::fs::read(input).map_err(|e| usage(format!("{input}: {e}")))?;
    let import = read(&bytes, format).map_err(|e| (INVALID, format!("{input}: {e}")))?;
    let report = import.report();
    if report != breve::import::Report::default() {
        eprintln!("{input}: {}", report.summary());
    }
    if format == Format::Breve {
        return String::from_utf8(bytes).map_err(|_| usage(format!("{input}: not UTF-8")));
    }
    breve::print(&import.score).map_err(|e| (INVALID, format!("{input}: {e}")))
}

fn run(args: Args) -> Result<(), Fail> {
    let pdf = match extension(&args.output).as_deref() {
        Some("pdf") => true,
        Some("svg") => false,
        _ if args.output == "-" => true,
        _ => return Err(usage("OUT must end in .svg or .pdf, or be - for a PDF")),
    };
    if pdf && args.one_system {
        return Err(usage("--one-system is for SVG: a PDF is laid out on pages"));
    }
    let page = match args.page.as_str() {
        "a4" => Page::A4,
        "letter" => Page::Letter,
        other => return Err(usage(format!("--page is a4 or letter, not {other}"))),
    };
    let mut text = breve_text(&args.input)?;
    if let Some(bars) = &args.bars {
        let range: breve::model::BarRange = bars
            .parse()
            .map_err(|_| usage("--bars is a range such as 9-12, or 2:9-12 in movement 2"))?;
        text = breve_render::fragment_of(&text, &range).map_err(|e| (INVALID, e.to_string()))?;
    }
    let options = Options {
        page,
        concert: args.concert,
        breaks: if args.one_system {
            Breaks::None
        } else {
            Breaks::Auto
        },
        embed_source: !args.no_source,
        ..Options::default()
    };
    let renderer = Renderer::new().map_err(|e| usage(e.to_string()))?;
    let failed = |e: breve_render::RenderError| (INVALID, e.to_string());
    if pdf {
        let bytes = match &args.part {
            Some(short) => renderer.part_pdf(&text, short, &options),
            None => renderer.pdf(&text, &options),
        }
        .map_err(failed)?;
        if args.output == "-" {
            std::io::stdout()
                .write_all(&bytes)
                .map_err(|e| usage(e.to_string()))?;
        } else {
            write(&args.output, &bytes)?;
            println!("{}", args.output);
        }
        return Ok(());
    }
    let pages = match &args.part {
        Some(short) => renderer.part(&text, short, &options),
        None => renderer.breve(&text, &options),
    }
    .map_err(failed)?;
    let names: Vec<String> = if pages.len() == 1 {
        vec![args.output.clone()]
    } else {
        let stem = args.output.strip_suffix(".svg").unwrap_or(&args.output);
        (1..=pages.len())
            .map(|n| format!("{stem}-{n}.svg"))
            .collect()
    };
    for (name, svg) in names.iter().zip(&pages) {
        write(name, svg.as_bytes())?;
        println!("{name}");
    }
    Ok(())
}

fn write(path: &str, bytes: &[u8]) -> Result<(), Fail> {
    std::fs::write(path, bytes).map_err(|e| usage(format!("{path}: {e}")))
}
