//! `breve-render IN OUT`: a score as SVG pages or a PDF (story 052). Kept apart
//! from `breve` so that only rendering needs Verovio; `breve render` runs it.

use std::io::{Read, Write};
use std::process::ExitCode;

use breve::import::{Format, read};
use breve_render::cli::Args;
use breve_render::{Breaks, Options, Page, Renderer};
use clap::Parser;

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

/// The input, in the format `from` names, as Breve text: as written for
/// Breve, printed for other formats.
fn breve_text(input: &str, from: &str) -> Result<String, Fail> {
    let format = breve::export::Format::from_name(from)
        .and_then(breve::export::Format::reader)
        .ok_or_else(|| {
            usage(format!(
                "--from is breve, musicxml, mxl or midi, not {from}"
            ))
        })?;
    let bytes = if input == "-" {
        let mut b = Vec::new();
        std::io::stdin()
            .read_to_end(&mut b)
            .map_err(|e| usage(format!("standard input: {e}")))?;
        b
    } else {
        std::fs::read(input).map_err(|e| usage(format!("{input}: {e}")))?
    };
    let input = if input == "-" { "<stdin>" } else { input };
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
    let pdf = args.to == "pdf";
    if !pdf && args.output == "-" {
        return Err(usage(
            "SVG is written to files, a page each: give OUT, or --to pdf for standard output",
        ));
    }
    if pdf && args.one_system {
        return Err(usage("--one-system is for SVG: a PDF is laid out on pages"));
    }
    let page = match args.page.as_str() {
        "a4" => Page::A4,
        "letter" => Page::Letter,
        other => return Err(usage(format!("--page is a4 or letter, not {other}"))),
    };
    let mut text = breve_text(&args.input, &args.from)?;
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
