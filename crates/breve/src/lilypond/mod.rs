//! LilyPond read into the score model (story 115): the part of the language
//! engraved scores use, from LilyPond 2.6 on. What Breve cannot hold, and
//! what this reader passes over (layout, Scheme, unknown commands), is
//! listed in [`Import::skipped`]. See `docs/lilypond.md`.

mod ast;
mod eval;
mod parse;
mod pitch;
mod scan;

use std::fmt;

use crate::import::Import;
use crate::model::Fraction;

pub use parse::ParseError;

use ast::Value;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReadError {
    /// The file does not parse: where, and why.
    Syntax(ParseError),
    /// Written for LilyPond before 2.6.
    Version(String),
    /// No music in it.
    Empty,
    /// The score read is not valid Breve.
    Invalid(Vec<String>),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Syntax(e) => match &e.file {
                Some(file) => write!(f, "{file}:{}:{}: {}", e.line, e.col, e.message),
                None => write!(f, "{}:{}: {}", e.line, e.col, e.message),
            },
            ReadError::Version(v) => write!(
                f,
                "written for LilyPond {v}: only LilyPond 2.6 and later is read"
            ),
            ReadError::Empty => f.write_str("the file has no music"),
            ReadError::Invalid(why) => write!(f, "the score read is not valid: {}", why.join("; ")),
        }
    }
}

impl std::error::Error for ReadError {}

/// Reads a LilyPond file; an `\include` of another file is reported as not
/// found. Use [`read_with`] to read included files.
pub fn read(text: &str) -> Result<Import, ReadError> {
    read_with(text, &|_| None)
}

/// Reads a LilyPond file, reading each file it includes by name through
/// `includes`, as the files beside it.
pub fn read_with(
    text: &str,
    includes: &dyn Fn(&str) -> Option<String>,
) -> Result<Import, ReadError> {
    let mut p = parse::Parser::new(text, includes);
    p.file().map_err(ReadError::Syntax)?;
    let parsed = p.out;
    let version = parsed.version.as_deref().and_then(version_of);
    if let Some((major, minor)) = version
        && (major, minor) < (2, 6)
    {
        return Err(ReadError::Version(
            parsed.version.clone().unwrap_or_default(),
        ));
    }
    if parsed.scores.is_empty() {
        return Err(ReadError::Empty);
    }
    let new_relative = version.is_none_or(|v| v >= (2, 18));
    let mut e = eval::Eval::new(new_relative);
    for (what, layout) in &parsed.skipped {
        if *layout {
            e.timeline.skip_layout(what);
        } else {
            e.timeline.skip(what, None, None);
        }
    }
    // Scores only for MIDI are passed over, and so are an included file's
    // own scores when the main file has some: unless that leaves none.
    let printed = parsed.scores.iter().any(|s| !s.midi_only);
    let own = parsed
        .scores
        .iter()
        .any(|s| !s.included && !(printed && s.midi_only));
    let mut t = Fraction::ZERO;
    for s in parsed
        .scores
        .iter()
        .filter(|s| !(printed && s.midi_only) && !(own && s.included))
    {
        let title = field(&s.header, "piece").or_else(|| field(&s.header, "title"));
        t = e.score(&s.music, t, title);
    }
    let title = field(&parsed.header, "title").map(|title| match field(&parsed.header, "opus") {
        Some(opus) if !title.contains(&opus) => format!("{title}, {opus}"),
        _ => title,
    });
    let composer = field(&parsed.header, "composer");
    // A part's file names its instrument; otherwise Mutopia's list of
    // instruments: `Voice, Piano`, `Violin and Piano`.
    let instruments: Vec<String> = field(&parsed.header, "instrument")
        .or_else(|| field(&parsed.header, "mutopiainstrument"))
        .map(|i| {
            i.replace(" and ", ",")
                .split([',', '&', '/'])
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let timeline = e.finish(t, title, composer, &instruments);
    if timeline.parts.iter().all(|p| p.measures.is_empty()) {
        return Err(ReadError::Empty);
    }
    timeline.finish().map_err(ReadError::Invalid)
}

fn field(header: &[(String, Value)], key: &str) -> Option<String> {
    header
        .iter()
        .rev()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| v.text())
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|t| !t.is_empty())
}

fn version_of(v: &str) -> Option<(u32, u32)> {
    let mut parts = v.split('.');
    let major = parts.next()?.trim().parse().ok()?;
    let minor = parts.next()?.trim().parse().ok()?;
    Some((major, minor))
}
