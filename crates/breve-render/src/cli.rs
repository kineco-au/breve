//! `breve-render`'s arguments, here so the command line's docs can be
//! generated from them (`cli-docs`).

use clap::Parser;

/// Render a score to SVG or PDF.
#[derive(Parser)]
#[command(
    name = "breve-render",
    version,
    long_about = "Render a score to SVG or PDF.

`breve-render` links Verovio, so it is a command of its own; `breve render` runs it with the same arguments.

--from names IN's format: Breve, MusicXML, compressed MusicXML or MIDI; `-` reads it from standard input. File names never choose a format. Whatever an import drops is printed as its summary, as `breve convert` prints it. Other formats are printed as Breve before rendering, so `--bars` and the PDF's embedded Breve work for all of them.

--to names what is written. `svg` writes one page as OUT, several as OUT-1.svg, OUT-2.svg, … (OUT without its `.svg`). `pdf` writes one PDF; `-` writes it to standard output. The files written are listed on standard output.",
    after_long_help = "Exits 0 when written, 1 when the input does not read or a part is unknown (the score's parts are listed), and 2 for usage and I/O errors. Messages go to standard error."
)]
pub struct Args {
    /// The score to read, or `-` for standard input.
    #[arg(value_name = "IN")]
    pub input: String,
    /// The file to write, or `-` for a PDF on standard output.
    #[arg(value_name = "OUT")]
    pub output: String,
    /// IN's format.
    #[arg(long, value_parser = ["breve", "musicxml", "mxl", "midi"])]
    pub from: String,
    /// What to write.
    #[arg(long, value_parser = ["svg", "pdf"])]
    pub to: String,
    /// Only these bars, drawn in context: `9-12`, `9`, or `2:9-12` in movement 2.
    #[arg(long, conflicts_with = "part")]
    pub bars: Option<String>,
    /// One instrument's part, by its short name (`Vn`), with multi-bar rests
    /// and its name in the page heads.
    #[arg(long)]
    pub part: Option<String>,
    /// The page size.
    #[arg(long, default_value = "a4", value_parser = ["a4", "letter"])]
    pub page: String,
    /// Transposing instruments at concert pitch.
    #[arg(long)]
    pub concert: bool,
    /// One system on one page, as wide as it needs (SVG only).
    #[arg(long)]
    pub one_system: bool,
    /// Leave the Breve out of a PDF's metadata.
    #[arg(long)]
    pub no_source: bool,
}
