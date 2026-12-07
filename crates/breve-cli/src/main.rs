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
        long_about = "Convert between Breve, MusicXML, MIDI and MEI, and from LilyPond.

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
| `lilypond` | LilyPond 2.6 and later | yes | no |

A LilyPond file's `\\include`s are read from beside it; from standard input they are not found.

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
        #[arg(long, value_parser = ["breve", "musicxml", "mxl", "midi", "lilypond"])]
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

The content (Breve bars as a fragment, or for `header` the header alone) comes from standard input, or from --content FILE. It is numbered as the bars it writes, `bar 9` for a replace of bar 9 and `bar 13` for an insert after bar 12; content numbered for other bars, as `breve bars` printed them, is renumbered so.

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
    /// Copy bars, or some parts' bars, to another place in a Breve file.
    #[command(
        long_about = "Copy a range of bars, or some staves' or voices' bars, to another place in a Breve file, and print it in canonical form. The rules are the library's, in docs/edit.md.

--after BAR inserts the copy after BAR (`0` before the first, `2:0` before movement 2's first), numbered from there; the bars after move along. --at BAR writes it over the bars from BAR instead. --parts copies only those staves or voices (`Vn`, `Pf.R v2`), over bars of the same meter and length, so it needs --at; --to names the parts they go to, as many, in order. Pitches are copied at concert pitch, and the destination keeps its clef and `sounds=`. --transpose INTERVAL (`+M2`, `-P5`) transposes the copy on the way, as `breve transpose` would.

The copy is cut at the range's edges: a slur or hairpin crossing into it starts at its first note, one crossing out ends at its last, and ties and glides across them are dropped. The key, meter, tempo, clef and dynamic in force at the source are stated at the copy's start where they differ from the destination's, and the destination's are stated again after it. --from OTHER copies from another Breve file, whose staves must all be in FILE.

The score goes to standard output unless -o names another file, or --in-place rewrites FILE. A refused copy writes nothing.",
        after_long_help = "With --json, a refused copy prints `{\"valid\": false, \"errors\": [{\"bar\", \"message\"}, …]}` on standard output.

Exits 0 when written, 1 when a file does not read or the copy is refused, and 2 for usage and I/O errors."
    )]
    Copy {
        #[command(flatten)]
        args: CopyArgs,
        /// Copy from this Breve file instead of FILE.
        #[arg(long, value_name = "OTHER")]
        from: Option<String>,
    },
    /// Move bars, or some parts' bars, to another place in a Breve file.
    #[command(
        long_about = "Move a range of bars, or some staves' or voices' bars, to another place in a Breve file, and print it in canonical form: `breve copy`, then the range removed. Moved bars are deleted and the bars after renumbered; moved parts leave a whole-bar rest (`R`) in each bar they left. A move whose destination overlaps the bars it moves, in the same parts, is refused. The rules are the library's, in docs/edit.md; the arguments are `breve copy`'s, without --from.",
        after_long_help = "With --json, a refused move prints `{\"valid\": false, \"errors\": [{\"bar\", \"message\"}, …]}` on standard output.

Exits 0 when written, 1 when the file does not read or the move is refused, and 2 for usage and I/O errors."
    )]
    Move {
        #[command(flatten)]
        args: CopyArgs,
    },
    /// Upgrade a Breve 0.1, 0.2 or 0.3 file to the current version.
    #[command(
        long_about = "Upgrade a file written in an older Breve to the current version, and print it. Since 0.2, dynamics are written in angle brackets and 0.1's bare ones are refused: each is bracketed where it stands (`mf` becomes `<mf>`, `...f` becomes `...<f>`). An older `breve 0.x` line becomes the current one. Everything else, comments and spacing included, is kept as written; a file in the current version comes back unchanged.

The result goes to standard output unless -o names another file, or --in-place rewrites FILE. A file that still does not read once upgraded prints its errors, as `breve check` does, and nothing is written.",
        after_long_help = "With --json, a file that does not read prints `{\"valid\": false, \"errors\": [{\"line\", \"column\", \"bar\", \"token\", \"message\"}, …]}` on standard output.

Exits 0 when written, 1 when the file does not read once upgraded, and 2 for usage and I/O errors."
    )]
    Upgrade {
        /// The Breve file, or `-` for standard input.
        file: String,
        /// Write the result here instead of standard output; not FILE itself.
        #[arg(short, long, value_name = "OUT", conflicts_with = "in_place")]
        output: Option<String>,
        /// Rewrite FILE with the result.
        #[arg(long)]
        in_place: bool,
        /// Print the errors of a file that does not read as JSON on standard output.
        #[arg(long)]
        json: bool,
    },
    /// Transpose a Breve file, or some of its bars and parts.
    #[command(
        long_about = "Transpose a Breve file by an interval, or to a key, and print it in canonical form.

The interval is written as an instrument's `sounds=` is: a sign, a quality (`P`, `M`, `m`, `A`, `d`) and a number, so `+M2` is up a major second and `-P5` down a perfect fifth. The interval decides the spelling: C up an augmented unison is C#, and up a minor second Db. --to KEY transposes to a key instead, from the key of the first bar transposed, the nearer way unless --up or --down says which; it must be major or minor as that key is.

Every note, chord and grace note moves, with the key and the `chords:` line. Breve is at concert pitch, so each instrument's `sounds=` stays. --bars and --parts transpose only some bars or parts: a range of bars gets a key change at its start and the old key back after it, and some parts leave the key as it is. A key past seven sharps or flats is written as the key with fewer, and its notes follow.

The score goes to standard output unless -o names another file, or --in-place rewrites FILE. A note that would leave octaves 0-9 refuses the whole transposition, naming each: nothing is written.",
        after_long_help = "With --json, a refused transposition prints `{\"valid\": false, \"errors\": [{\"bar\", \"part\", \"note\", \"message\"}, …]}` on standard output.

Exits 0 when written, 1 when the file does not read or the transposition is refused, and 2 for usage and I/O errors."
    )]
    Transpose {
        /// The Breve file, or `-` for standard input.
        file: String,
        /// The interval: `+M2`, `-P5`, `+m3`.
        #[arg(
            allow_hyphen_values = true,
            required_unless_present = "to",
            conflicts_with = "to"
        )]
        interval: Option<String>,
        /// Transpose to this key instead: `D`, `Bb`, `F#m`.
        #[arg(long, value_name = "KEY")]
        to: Option<String>,
        /// With --to, move up.
        #[arg(long, requires = "to", conflicts_with = "down")]
        up: bool,
        /// With --to, move down.
        #[arg(long, requires = "to")]
        down: bool,
        /// Only these bars: `9-12`, `9`, or `2:9-12` in movement 2.
        #[arg(long, value_name = "RANGE")]
        bars: Option<String>,
        /// Only these staves or voices (`Vn,Pf.R v2`); the key stays.
        #[arg(long, value_delimiter = ',')]
        parts: Vec<String>,
        /// Write the result here instead of standard output; not FILE itself.
        #[arg(short, long, value_name = "OUT", conflicts_with = "in_place")]
        output: Option<String>,
        /// Rewrite FILE with the result.
        #[arg(long)]
        in_place: bool,
        /// Print a refused transposition's errors as JSON on standard output.
        #[arg(long)]
        json: bool,
    },
    /// Snap a Breve file's rhythm to a coarser grid.
    #[command(
        visible_alias = "quantise",
        long_about = "Snap a Breve file's rhythm to a coarser grid, and print it in canonical form. Quantising simplifies notated rhythm: every onset moves to the nearest point of GRID in its bar (halfway goes later), and values are written again to fit. The rules are the library's, in docs/quantise.md.

GRID is a plain value, 1/1, 1/2, 1/4, 1/8, 1/16, 1/32 or 1/64, or a triplet grid, a third of one: 1/6, 1/12, 1/24 or 1/48, which writes beats off the plain values as triplets. A triplet grid does not fit a compound meter.

A note lasts until its own end, snapped, or the next note, and tied notes are one note. Notes that snap to one onset in a voice keep the first: the others are dropped, and their marks, dynamic, text, lyrics and grace notes go to it where it has none. Rests are what is left between notes. With --triplets a tuplet whose notes fall on the grid's triplet points is kept whole; otherwise its notes are quantised as plain notes. Tremolo pairs stay as they are. The `tempo:`, `chords:` and `dyn:` lines snap with the notes.

--bars and --parts quantise only some bars or parts. The score goes to standard output unless -o names another file, or --in-place rewrites FILE. What was dropped is listed on standard error.",
        after_long_help = "With --json, standard output holds `{\"valid\": true, \"score\": …, \"dropped\": [{\"bar\", \"part\", \"what\"}, …]}`, without `score` when -o or --in-place writes it, or `{\"valid\": false, \"errors\": [{\"bar\", \"message\"}, …]}`.

Exits 0 when written, 1 when the file does not read or the quantisation is refused, and 2 for usage and I/O errors."
    )]
    Quantize {
        /// The Breve file, or `-` for standard input.
        file: String,
        /// The grid: `1/8`, `1/16`, or a triplet grid such as `1/12`.
        grid: String,
        /// Keep tuplets whose notes fall on the grid's triplet points.
        #[arg(long)]
        triplets: bool,
        /// Only these bars: `9-12`, `9`, or `2:9-12` in movement 2.
        #[arg(long, value_name = "RANGE")]
        bars: Option<String>,
        /// Only these staves or voices (`Vn,Pf.R v2`).
        #[arg(long, value_delimiter = ',')]
        parts: Vec<String>,
        /// Write the result here instead of standard output; not FILE itself.
        #[arg(short, long, value_name = "OUT", conflicts_with = "in_place")]
        output: Option<String>,
        /// Rewrite FILE with the result.
        #[arg(long)]
        in_place: bool,
        /// Print the result, or the errors, as JSON on standard output.
        #[arg(long)]
        json: bool,
    },
    /// Multiply a Breve file's note values by a factor (not a musical scale).
    #[command(
        long_about = "Multiply a Breve file's note values by a factor, and print it in canonical form: augmentation and diminution, as 2/2 in half notes becomes 2/4 in quarters. It scales note values; it has nothing to do with musical scales. The rules are the library's, in docs/scale.md.

FACTOR is 1/8, 1/4, 1/2, 1, 2, 4 or 8, or 3/16, 3/8, 3/4, 3/2, 3, 6 or 12, as a fraction or a decimal (0.5, 1.5).

Every value is multiplied where it stands, so the notation is kept: C/4. halved is C/8. A length one value does not write is tied, and a tuplet whose notes all come out as plain values loses its bracket. The meter scales with the values: a power of two changes its unit (2/2 halved is 2/4), and 3/2 makes a simple meter compound (2/4 becomes 6/8); --meter chooses another of the same length. The tempo:, chords: and dyn: lines keep their place in the music. --scale-tempo multiplies tempo= and rit( to= by the factor, so the music sounds as before.

--bars scales only some bars, with the new meter there and the old one back after. --parts scales only some staves or voices: the meter stays, the parts are written again across the bars, a part scaled down is padded with rests, and one scaled up runs on into bars added after the range, with every other part resting in them. The score goes to standard output unless -o names another file, or --in-place rewrites FILE. Bars added and tempos rounded are listed on standard error.",
        after_long_help = "With --json, standard output holds `{\"valid\": true, \"score\": …, \"added\": N, \"notes\": […]}`, without `score` when -o or --in-place writes it, or `{\"valid\": false, \"errors\": [{\"bar\", \"part\", \"message\"}, …]}`.

Exits 0 when written, 1 when the file does not read or the scaling is refused, and 2 for usage and I/O errors."
    )]
    Scale {
        /// The Breve file, or `-` for standard input.
        file: String,
        /// The factor: `1/2` or `0.5`, `2`, `3/2` or `1.5` …
        factor: String,
        /// The meter of the bars scaled, if not the one the rule gives.
        #[arg(long)]
        meter: Option<String>,
        /// Multiply `tempo=` and `rit( to=` too, so the music sounds as before.
        #[arg(long)]
        scale_tempo: bool,
        /// Only these bars: `9-12`, `9`, or `2:9-12` in movement 2.
        #[arg(long, value_name = "RANGE")]
        bars: Option<String>,
        /// Only these staves or voices (`Vn,Pf.R v2`).
        #[arg(long, value_delimiter = ',')]
        parts: Vec<String>,
        /// Write the result here instead of standard output; not FILE itself.
        #[arg(short, long, value_name = "OUT", conflicts_with = "in_place")]
        output: Option<String>,
        /// Rewrite FILE with the result.
        #[arg(long)]
        in_place: bool,
        /// Print the result, or the errors, as JSON on standard output.
        #[arg(long)]
        json: bool,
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
        Some(Commands::Scale {
            file,
            factor,
            meter,
            scale_tempo,
            bars,
            parts,
            output,
            in_place,
            json,
        }) => report(scale(&Scaling {
            file: &file,
            factor: &factor,
            meter: meter.as_deref(),
            scale_tempo,
            bars: bars.as_deref(),
            parts: &parts,
            output: output.as_deref(),
            in_place,
            json,
        })),
        Some(Commands::Quantize {
            file,
            grid,
            triplets,
            bars,
            parts,
            output,
            in_place,
            json,
        }) => report(quantize(&Quantization {
            file: &file,
            grid: &grid,
            triplets,
            bars: bars.as_deref(),
            parts: &parts,
            output: output.as_deref(),
            in_place,
            json,
        })),
        Some(Commands::Copy { args, from }) => report(copy(&args, from.as_deref(), false)),
        Some(Commands::Move { args }) => report(copy(&args, None, true)),
        Some(Commands::Upgrade {
            file,
            output,
            in_place,
            json,
        }) => report(upgrade(&file, output.as_deref(), in_place, json)),
        Some(Commands::Transpose {
            file,
            interval,
            to,
            up,
            down,
            bars,
            parts,
            output,
            in_place,
            json,
        }) => report(transpose(&Transposition {
            file: &file,
            interval: interval.as_deref(),
            to: to.as_deref(),
            up: (up || down).then_some(up),
            bars: bars.as_deref(),
            parts: &parts,
            output: output.as_deref(),
            in_place,
            json,
        })),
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
    if let Some(format) = breve::import::Format::from_extension(&ext)
        .map(breve::import::Format::name)
        .or_else(|| breve::export::Format::from_extension(&ext).map(breve::export::Format::name))
        && format != "breve"
    {
        return Err((
            USAGE,
            format!(
                "{file} is {}: convert it to Breve first (breve convert)",
                format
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

struct Scaling<'a> {
    file: &'a str,
    factor: &'a str,
    meter: Option<&'a str>,
    scale_tempo: bool,
    bars: Option<&'a str>,
    parts: &'a [String],
    output: Option<&'a str>,
    in_place: bool,
    json: bool,
}

fn scale(s: &Scaling) -> Result<(), (u8, String)> {
    use breve::scale::{Factor, ScaleOptions, scale};
    use breve::transpose::Selection;
    let target = destination(s.file, s.output, s.in_place)?;
    let factor: Factor = s.factor.parse().map_err(|e| (USAGE, e))?;
    let meter = s
        .meter
        .map(|m| {
            m.parse::<breve::model::Meter>()
                .map_err(|_| (USAGE, format!("{m:?} is not a meter such as 6/8")))
        })
        .transpose()?;
    if !s.parts.is_empty() && (meter.is_some() || s.scale_tempo) {
        return Err((
            USAGE,
            "with --parts the meter and tempo stay: leave out --meter and --scale-tempo".into(),
        ));
    }
    let score = read_breve(s.file)?;
    let name = if s.file == "-" { "<stdin>" } else { s.file };
    let bars = s.bars.map(range_of).transpose()?;
    let labels: Vec<&str> = s.parts.iter().map(String::as_str).collect();
    let parts = breve::edit::parts(&score, &labels).map_err(|errors| {
        let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
        (INVALID, format!("{name}: {}", messages.join("; ")))
    })?;
    let opts = ScaleOptions {
        meter,
        tempo: s.scale_tempo,
    };
    let out = match scale(&score, factor, &Selection { bars, parts }, &opts) {
        Ok(out) => out,
        Err(errors) => {
            if s.json {
                let out = serde_json::json!({
                    "valid": false,
                    "errors": errors.iter().map(|e| serde_json::json!({
                        "bar": e.bar,
                        "part": e.part,
                        "message": e.message,
                    })).collect::<Vec<_>>(),
                });
                println!("{out}");
            } else {
                for e in &errors {
                    eprintln!("{name}: {e}");
                }
            }
            return Err((INVALID, String::new()));
        }
    };
    let text = breve::print(&out.score).map_err(|e| (INVALID, e.to_string()))?;
    if let Some(path) = target {
        std::fs::write(path, &text).map_err(|e| (USAGE, format!("{path}: {e}")))?;
    }
    if s.json {
        let mut value = serde_json::json!({"valid": true, "added": out.added, "notes": out.notes});
        if target.is_none() {
            value["score"] = serde_json::Value::String(text);
        }
        println!("{value}");
        return Ok(());
    }
    for n in &out.notes {
        eprintln!("{name}: {n}");
    }
    if target.is_none() {
        print!("{text}");
    }
    Ok(())
}

struct Quantization<'a> {
    file: &'a str,
    grid: &'a str,
    triplets: bool,
    bars: Option<&'a str>,
    parts: &'a [String],
    output: Option<&'a str>,
    in_place: bool,
    json: bool,
}

fn quantize(q: &Quantization) -> Result<(), (u8, String)> {
    use breve::quantise::{Grid, quantise};
    use breve::transpose::Selection;
    let target = destination(q.file, q.output, q.in_place)?;
    let grid: Grid = q.grid.parse().map_err(|e| (USAGE, e))?;
    if q.triplets && grid.is_triplet() {
        return Err((
            USAGE,
            format!("{} is a triplet grid already; leave out --triplets", q.grid),
        ));
    }
    let score = read_breve(q.file)?;
    let name = if q.file == "-" { "<stdin>" } else { q.file };
    let bars = q.bars.map(range_of).transpose()?;
    let labels: Vec<&str> = q.parts.iter().map(String::as_str).collect();
    let parts = breve::edit::parts(&score, &labels).map_err(|errors| {
        let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
        (INVALID, format!("{name}: {}", messages.join("; ")))
    })?;
    let out = match quantise(&score, grid, q.triplets, &Selection { bars, parts }) {
        Ok(out) => out,
        Err(errors) => {
            if q.json {
                let out = serde_json::json!({
                    "valid": false,
                    "errors": errors.iter().map(|e| serde_json::json!({
                        "bar": e.bar,
                        "message": e.message,
                    })).collect::<Vec<_>>(),
                });
                println!("{out}");
            } else {
                for e in &errors {
                    eprintln!("{name}: {e}");
                }
            }
            return Err((INVALID, String::new()));
        }
    };
    let text = breve::print(&out.score).map_err(|e| (INVALID, e.to_string()))?;
    if let Some(path) = target {
        std::fs::write(path, &text).map_err(|e| (USAGE, format!("{path}: {e}")))?;
    }
    if q.json {
        let dropped: Vec<serde_json::Value> = out
            .dropped
            .iter()
            .map(|d| serde_json::json!({"bar": d.bar, "part": d.part, "what": d.what}))
            .collect();
        let mut value = serde_json::json!({"valid": true, "dropped": dropped});
        if target.is_none() {
            value["score"] = serde_json::Value::String(text);
        }
        println!("{value}");
        return Ok(());
    }
    for d in &out.dropped {
        eprintln!("{name}: {d}");
    }
    if target.is_none() {
        print!("{text}");
    }
    Ok(())
}

fn upgrade(
    file: &str,
    output: Option<&str>,
    in_place: bool,
    json: bool,
) -> Result<(), (u8, String)> {
    let target = destination(file, output, in_place)?;
    let text = read_text(file).map_err(|e| (USAGE, e))?;
    let name = if file == "-" { "<stdin>" } else { file };
    let out = match breve::upgrade(&text) {
        Ok(out) => out,
        Err(errors) => {
            if json {
                let out = serde_json::json!({
                    "valid": false,
                    "errors": errors.iter().map(error_json).collect::<Vec<_>>(),
                });
                println!("{out}");
            } else {
                for e in &errors {
                    eprintln!("{name}:{e}");
                }
            }
            return Err((INVALID, String::new()));
        }
    };
    match target {
        None => print!("{out}"),
        Some(path) => std::fs::write(path, out).map_err(|e| (USAGE, format!("{path}: {e}")))?,
    }
    Ok(())
}

/// What `breve copy` and `breve move` take.
#[derive(clap::Args)]
struct CopyArgs {
    /// The Breve file, or `-` for standard input.
    file: String,
    /// The bars: `9-12`, `9`, or `2:9-12` in movement 2.
    range: String,
    /// Insert after this bar: `12`, `0` before the first, `2:0` in movement 2.
    #[arg(
        long,
        value_name = "BAR",
        allow_hyphen_values = true,
        required_unless_present = "at",
        conflicts_with = "at"
    )]
    after: Option<String>,
    /// Write over the bars from this one: `12`, or `2:12` in movement 2.
    #[arg(long, value_name = "BAR")]
    at: Option<String>,
    /// Only these staves or voices (`Vn,Pf.R v2`); needs --at.
    #[arg(long, value_delimiter = ',')]
    parts: Vec<String>,
    /// The parts they go to, as many as --parts; without it, the same.
    #[arg(long, value_delimiter = ',', requires = "parts")]
    to: Vec<String>,
    /// Transpose the copy by this interval: `+M2`, `-P5`.
    #[arg(long, value_name = "INTERVAL", allow_hyphen_values = true)]
    transpose: Option<String>,
    /// Write the result here instead of standard output; not FILE itself.
    #[arg(short, long, value_name = "OUT", conflicts_with = "in_place")]
    output: Option<String>,
    /// Rewrite FILE with the result.
    #[arg(long)]
    in_place: bool,
    /// Print a refused copy's errors as JSON on standard output.
    #[arg(long)]
    json: bool,
}

fn copy(args: &CopyArgs, from: Option<&str>, remove: bool) -> Result<(), (u8, String)> {
    use breve::edit::{Destination, Passage};
    let target = destination(&args.file, args.output.as_deref(), args.in_place)?;
    if from == Some("-") && args.file == "-" {
        return Err((
            USAGE,
            "FILE and --from cannot both be standard input".into(),
        ));
    }
    let score = read_breve(&args.file)?;
    let other = from.map(read_breve).transpose()?;
    let name = if args.file == "-" {
        "<stdin>"
    } else {
        &args.file
    };
    let bars = range_of(&args.range)?;
    let dest = match (&args.after, &args.at) {
        (Some(after), _) => {
            let (movement, after) = after_of(after)?;
            Destination::After { movement, after }
        }
        (None, Some(at)) => {
            let (movement, bar) = after_of(at)?;
            Destination::At { movement, bar }
        }
        (None, None) => return Err((USAGE, "give --after BAR or --at BAR".into())),
    };
    let transpose = args
        .transpose
        .as_deref()
        .map(|text| {
            text.parse::<breve::model::Interval>().map_err(|_| {
                (
                    USAGE,
                    format!("{text:?} is not an interval such as +M2 or -P5"),
                )
            })
        })
        .transpose()?;
    let what = Passage {
        bars,
        parts: args.parts.clone(),
        to: args.to.clone(),
        transpose,
    };
    let out = if remove {
        breve::edit::move_bars(&score, &what, &dest)
    } else {
        breve::edit::copy(&score, other.as_ref(), &what, &dest)
    };
    let out = match out {
        Ok(out) => out,
        Err(errors) => {
            if args.json {
                let out = serde_json::json!({
                    "valid": false,
                    "errors": errors.iter().map(|e| serde_json::json!({
                        "bar": e.bar,
                        "message": e.message,
                    })).collect::<Vec<_>>(),
                });
                println!("{out}");
            } else {
                for e in &errors {
                    eprintln!("{name}: {e}");
                }
            }
            return Err((INVALID, String::new()));
        }
    };
    let text = breve::print(&out.score).map_err(|e| (INVALID, e.to_string()))?;
    match target {
        None => print!("{text}"),
        Some(path) => std::fs::write(path, text).map_err(|e| (USAGE, format!("{path}: {e}")))?,
    }
    Ok(())
}

struct Transposition<'a> {
    file: &'a str,
    interval: Option<&'a str>,
    to: Option<&'a str>,
    /// `Some(true)` for --up, `Some(false)` for --down.
    up: Option<bool>,
    bars: Option<&'a str>,
    parts: &'a [String],
    output: Option<&'a str>,
    in_place: bool,
    json: bool,
}

fn transpose(t: &Transposition) -> Result<(), (u8, String)> {
    use breve::transpose::{Selection, transpose};
    let target = destination(t.file, t.output, t.in_place)?;
    let score = read_breve(t.file)?;
    let name = if t.file == "-" { "<stdin>" } else { t.file };
    let bars = t.bars.map(range_of).transpose()?;
    let labels: Vec<&str> = t.parts.iter().map(String::as_str).collect();
    let parts = breve::edit::parts(&score, &labels).map_err(|errors| {
        let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
        (INVALID, format!("{name}: {}", messages.join("; ")))
    })?;
    let within = Selection { bars, parts };
    let by = match (t.interval, t.to) {
        (Some(text), _) => text.parse::<breve::model::Interval>().map_err(|_| {
            (
                USAGE,
                format!("{text:?} is not an interval such as +M2 or -P5"),
            )
        })?,
        (None, Some(text)) => {
            let target: breve::model::Key = text
                .parse()
                .map_err(|_| (USAGE, format!("{text:?} is not a key such as D, Bb or F#m")))?;
            let first = within
                .bar_indexes(&score)
                .map_err(|e| (INVALID, format!("{name}: {e}")))?[0];
            score.bars()[first]
                .key
                .interval_to(target, t.up)
                .map_err(|e| (USAGE, e))?
        }
        (None, None) => return Err((USAGE, "give an interval or --to KEY".into())),
    };
    let out = match transpose(&score, by, &within) {
        Ok(out) => out,
        Err(errors) => {
            if t.json {
                let out = serde_json::json!({
                    "valid": false,
                    "errors": errors.iter().map(|e| serde_json::json!({
                        "bar": e.bar,
                        "part": e.part,
                        "note": e.note.map(|n| n.to_string()),
                        "message": e.message,
                    })).collect::<Vec<_>>(),
                });
                println!("{out}");
            } else {
                for e in &errors {
                    eprintln!("{name}: {e}");
                }
            }
            return Err((INVALID, String::new()));
        }
    };
    let text = breve::print(&out).map_err(|e| (INVALID, e.to_string()))?;
    match target {
        None => print!("{text}"),
        Some(path) => std::fs::write(path, text).map_err(|e| (USAGE, format!("{path}: {e}")))?,
    }
    Ok(())
}

/// Where a command that prints by default writes: `None` for standard
/// output, FILE for --in-place, or -o's file, which may not be FILE.
fn destination<'a>(
    file: &'a str,
    output: Option<&'a str>,
    in_place: bool,
) -> Result<Option<&'a str>, (u8, String)> {
    if in_place {
        if file == "-" {
            return Err((USAGE, "--in-place needs a file, not standard input".into()));
        }
        return Ok(Some(file));
    }
    match output {
        None | Some("-") => Ok(None),
        Some(out) => {
            let same = |a: &str, b: &str| match (std::fs::canonicalize(a), std::fs::canonicalize(b))
            {
                (Ok(a), Ok(b)) => a == b,
                _ => a == b,
            };
            if file != "-" && same(file, out) {
                return Err((
                    USAGE,
                    format!("-o names {file} itself: use --in-place to rewrite it"),
                ));
            }
            Ok(Some(out))
        }
    }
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
    let reader = breve::import::Format::from_name(c.from).ok_or_else(|| {
        let why = match Format::from_name(c.from) {
            Some(f) => format!("{} is written, not read", f.name()),
            None => format!("--from {} is not a format", c.from),
        };
        (USAGE, why)
    })?;
    let to =
        Format::from_name(c.to).ok_or_else(|| (USAGE, format!("--to {} is not a format", c.to)))?;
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
    let beside = std::path::Path::new(c.input)
        .parent()
        .map(std::path::Path::to_path_buf)
        .filter(|_| c.input != "-");
    let includes = |file: &str| {
        let dir = beside.as_ref()?;
        std::fs::read_to_string(dir.join(file)).ok()
    };
    let imported = breve::import::read_with(&bytes, reader, &includes)
        .map_err(|e| (INVALID, format!("{name}: {e}")))?;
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
            format!(
                "{} (Breve {})",
                env!("CARGO_PKG_VERSION"),
                breve::language_version()
            )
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
