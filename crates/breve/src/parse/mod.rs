//! Breve text into the score model (stories 011 and 012).
//!
//! Two passes: each line is parsed on its own into a syntax tree, so an error
//! skips only its line; then the tree is built into a [`Score`] in document
//! order, resolving sticky durations, positions, staves and spans. The built
//! score is then validated, and every error is reported with its line, column,
//! bar and token.

// Errors carry their token and valid words; they are rare, so their size is fine.
#![allow(clippy::result_large_err)]

mod beat;
mod build;
mod cursor;
pub(crate) mod line;
mod note;
mod syntax;
mod words;

use std::collections::HashSet;
use std::fmt;

pub(crate) use note::inferred_normal;

use crate::model::{BuildError, Score};
use crate::spell::SpellError;
use crate::validate::{Problem, validate};

/// Parses and validates a full score or a fragment. Every error found is returned.
pub fn parse(text: &str) -> Result<Score, Vec<ParseError>> {
    let raw: Vec<&str> = text.lines().collect();
    let mut lines = Vec::new();
    let mut errors = Vec::new();
    for (index, line) in raw.iter().enumerate() {
        match line::parse_line(line, index + 1) {
            Ok(Some(parsed)) => lines.push(parsed),
            Ok(None) => {}
            Err(e) => errors.push(e),
        }
    }
    let bar_lines: Vec<(usize, u32)> = lines
        .iter()
        .filter_map(|l| match l.content {
            syntax::Line::Bar { number, .. } => Some((l.line, number)),
            _ => None,
        })
        .collect();
    let bar_of = |line: usize| bar_lines.iter().rposition(|&(at, _)| at <= line);
    let built = build::build(&lines);
    errors.extend(built.errors);
    if let Some(score) = &built.score {
        let failed: HashSet<usize> = errors.iter().filter_map(|e| bar_of(e.line)).collect();
        for problem in validate(score) {
            if !failed.contains(&problem.bar(score)) {
                errors.push(built.source.locate(score, problem));
            }
        }
    }
    if errors.is_empty() {
        return Ok(built.score.expect("a score is built when nothing failed"));
    }
    for e in &mut errors {
        e.bar = bar_of(e.line).map(|i| bar_lines[i].1);
        e.token = raw
            .get(e.line - 1)
            .map(|l| {
                l.chars()
                    .skip(e.column - 1)
                    .take_while(|c| !c.is_whitespace())
                    .collect()
            })
            .unwrap_or_default();
    }
    errors.sort_by_key(|e| (e.line, e.column));
    errors.dedup();
    Err(errors)
}

/// Where and what. Columns count characters from 1.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseError {
    pub line: usize,
    pub column: usize,
    /// The number of the bar the line is in; `None` in the header.
    pub bar: Option<u32>,
    /// The text at the column up to the next space; empty at the end of a line.
    pub token: String,
    pub kind: ErrorKind,
}

impl ParseError {
    pub(crate) fn new(line: usize, column: usize, kind: ErrorKind) -> ParseError {
        ParseError {
            line,
            column,
            bar: None,
            token: String::new(),
            kind,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ErrorKind {
    /// The text does not match the grammar here.
    Expected {
        expected: &'static str,
        found: String,
    },
    /// Two words with no space between them.
    NotSeparated,
    /// A word not in its closed vocabulary, with the valid ones.
    Unknown {
        what: &'static str,
        word: String,
        valid: &'static [&'static str],
        /// The valid word within two edits, if any.
        suggestion: Option<String>,
    },
    VoiceOutOfRange(String),
    MarkWithoutEvent,
    /// `! stacc` or `~ gliss`.
    SpaceInsideToken,
    /// A length that cannot be spelled (section 17).
    Spell(SpellError),
    /// The length shorthand inside a tuplet or grace group, where every event
    /// is a written value.
    ShorthandInGroup,
    MissingDuration,
    MissingKey,
    MissingMeter,
    /// A dynamic, text or leading `~` with no event after it on its line.
    NothingToStart,
    /// A dynamic written as a bare word, the form before Breve 0.2: `f` for
    /// `<f>`.
    BareDynamic {
        found: String,
        write: String,
    },
    /// An instrument's `clef=` list does not match its staves.
    ClefCount {
        staves: usize,
        clefs: usize,
    },
    /// A clef change in a voice other than voice 1.
    ClefNotInVoice1,
    /// `<breath>` or `<caesura>` with no event before it on its line.
    NothingBefore,
    /// Two bar-line attributes that cannot go together.
    BarConflict(&'static str),
    /// A lyrics line before its voice's note line, or with none in the bar.
    LyricsWithoutNotes,
    /// A verse with more or fewer syllables than the bar has notes for them.
    LyricCount {
        verse: u8,
        syllables: usize,
        notes: usize,
    },
    /// `<staff=…>` naming a staff of another instrument.
    StaffOfAnotherInstrument(String),
    /// `...` or a leading `~` in a document with a header.
    ContinuedInFullScore,
    /// `...` or a leading `~` after its line has had an event, or on a beat
    /// line anywhere but `@1` of the first bar.
    ContinuedNotFirst,
    /// A span opened with no event after it in its voice.
    SpanNeverStarted(&'static str),
    SpanNotOpen(&'static str),
    UnknownStaff {
        label: String,
        declared: Vec<String>,
    },
    /// Two lines for the same voice, `tempo:`, `chords:` or `dyn:` in one bar.
    DuplicateLine(String),
    ContentBeforeBar,
    HeaderAfterBar,
    /// A header line before `breve`.
    HeaderWithoutVersion,
    /// An inferred instrument used both with and without staff parts.
    MixedStaves(String),
    /// A `movement` line whose number is not the next.
    MovementOrder {
        expected: u32,
        found: u32,
    },
    /// A second `movement` line in a fragment, which holds one movement.
    MovementInFragment,
    /// The full name as a quoted word after the short name: the form before
    /// `name=`.
    PositionalName(String),
    /// An instrument in a full score with no `name=`.
    MissingName(String),
    /// An `ext` namespace and key, or a name within one line, given twice.
    ExtensionRepeated(String),
    /// A note with an accidental on a percussion staff, and the place meant.
    PercussionAccidental {
        found: String,
        write: String,
    },
    /// A percussion place with no sound, and the places that have one.
    NoSound {
        place: String,
        valid: Vec<String>,
    },
    /// A notehead, `!open` or `!ghost` on a staff that is not percussion.
    PercussionOnly(String),
    /// `!open` or `!ghost` after a chord's brackets.
    PercussionMarkOnChord(String),
    /// `!open` on a note other than the closed hi-hat.
    OpenOffHiHat(String),
    /// `<B5x=splash>` other than at the start of a fragment's staff's first
    /// voice-1 line.
    SoundNotAtStart,
    Build(BuildError),
    /// A rule of section 16 checked on the built score.
    Invalid(Box<Problem>),
}

impl ErrorKind {
    /// An unknown word, suggesting the nearest valid one.
    pub(crate) fn unknown(
        what: &'static str,
        word: &str,
        valid: &'static [&'static str],
    ) -> ErrorKind {
        ErrorKind::Unknown {
            what,
            word: word.to_owned(),
            valid,
            suggestion: words::suggest(word, valid).map(str::to_owned),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: ", self.line, self.column)?;
        if let Some(bar) = self.bar {
            write!(f, "bar {bar}: ")?;
        }
        write!(f, "{}", self.kind)
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::Expected { expected, found } if found.is_empty() => {
                write!(f, "expected {expected}, found the end of the line")
            }
            ErrorKind::Expected { expected, found } => {
                write!(f, "expected {expected}, found {found:?}")
            }
            ErrorKind::NotSeparated => f.write_str("two words not separated by a space"),
            ErrorKind::Unknown {
                what,
                word,
                valid,
                suggestion,
            } => {
                write!(f, "unknown {what} {word:?}")?;
                if let Some(s) = suggestion {
                    write!(f, ", did you mean {s:?}?")?;
                } else if !valid.is_empty() {
                    f.write_str(".")?;
                }
                if !valid.is_empty() {
                    write!(f, " Valid: {}", valid.join(", "))?;
                }
                Ok(())
            }
            ErrorKind::VoiceOutOfRange(v) => write!(f, "voice {v:?} is not v1 to v9"),
            ErrorKind::MarkWithoutEvent => {
                f.write_str("a mark or connector with no event before it")
            }
            ErrorKind::SpaceInsideToken => f.write_str("a space inside a mark or connector"),
            ErrorKind::Spell(e) => write!(f, "{e}"),
            ErrorKind::ShorthandInGroup => {
                f.write_str("a length such as :5/8 cannot be used inside a tuplet or grace group")
            }
            ErrorKind::MissingDuration => f.write_str("the first event on a line needs a duration"),
            ErrorKind::MissingKey => f.write_str("the first bar must give key="),
            ErrorKind::MissingMeter => f.write_str("the first bar must give meter="),
            ErrorKind::BareDynamic { found, write } => {
                write!(
                    f,
                    "a dynamic is written in angle brackets: {write}, not {found}"
                )
            }
            ErrorKind::NothingToStart => {
                f.write_str("a dynamic, text, change or leading ~ with no event after it")
            }
            ErrorKind::ClefCount { staves, clefs } => write!(
                f,
                "{clefs} clef{} for {staves} {}: give one clef per staff",
                if *clefs == 1 { "" } else { "s" },
                if *staves == 1 { "staff" } else { "staves" }
            ),
            ErrorKind::NothingBefore => f.write_str("a breath or caesura with no event before it"),
            ErrorKind::BarConflict(why) => f.write_str(why),
            ErrorKind::LyricsWithoutNotes => {
                f.write_str("a lyrics line follows its voice's note line in the same bar")
            }
            ErrorKind::LyricCount {
                verse,
                syllables,
                notes,
            } => write!(
                f,
                "verse {verse} has {syllables} syllable{} for {notes} note{}",
                if *syllables == 1 { "" } else { "s" },
                if *notes == 1 { "" } else { "s" }
            ),
            ErrorKind::StaffOfAnotherInstrument(s) => {
                write!(
                    f,
                    "notes can only cross to another staff of their own instrument, not {s:?}"
                )
            }
            ErrorKind::ClefNotInVoice1 => {
                f.write_str("a clef belongs to the staff: change it in voice 1's line")
            }
            ErrorKind::ContinuedInFullScore => f.write_str(
                "... and a leading ~ mark a fragment's start; a full score has nothing before it",
            ),
            ErrorKind::ContinuedNotFirst => f.write_str(
                "... and a leading ~ come before a voice's first event, or at @1 of the first bar",
            ),
            ErrorKind::SpanNeverStarted(s) => write!(f, "{s} opened with no event after it"),
            ErrorKind::SpanNotOpen(s) => write!(f, "{s} closed but never opened"),
            ErrorKind::UnknownStaff { label, declared } => {
                write!(f, "staff {label:?} is not declared")?;
                match words::suggest_owned(label, declared) {
                    Some(s) => write!(f, ", did you mean {s:?}?")?,
                    None => f.write_str(".")?,
                }
                write!(f, " Declared: {}", declared.join(", "))
            }
            ErrorKind::DuplicateLine(l) => write!(f, "a second {l:?} line in this bar"),
            ErrorKind::ContentBeforeBar => f.write_str("a content line before the first bar"),
            ErrorKind::HeaderAfterBar => f.write_str("a header line after the first bar"),
            ErrorKind::HeaderWithoutVersion => f.write_str("the header must start with `breve`"),
            ErrorKind::MixedStaves(i) => {
                write!(f, "{i:?} is used both with and without a staff part")
            }
            ErrorKind::MovementOrder { expected, found } => {
                write!(f, "movement {found} where movement {expected} comes next")
            }
            ErrorKind::MovementInFragment => {
                f.write_str("a fragment holds one movement; read each movement on its own")
            }
            ErrorKind::PositionalName(n) => {
                write!(
                    f,
                    "an instrument's full name is an attribute: write name={n:?}"
                )
            }
            ErrorKind::MissingName(s) => {
                write!(
                    f,
                    "instrument {s} has no name=; a full score names every instrument"
                )
            }
            ErrorKind::ExtensionRepeated(what) => write!(f, "{what} is given more than once"),
            ErrorKind::PercussionAccidental { found, write } => write!(
                f,
                "a percussion staff's notes are places and take no accidental: write {write}, not {found}"
            ),
            ErrorKind::NoSound { place, valid } => write!(
                f,
                "{place} has no sound on this staff: add one with a perc line, or use a place that has one. Places with a sound: {}",
                valid.join(", ")
            ),
            ErrorKind::PercussionOnly(w) => {
                write!(f, "{w} is written only on a percussion staff")
            }
            ErrorKind::PercussionMarkOnChord(m) => write!(
                f,
                "{m} marks one note of a chord: write it inside the brackets, after the note"
            ),
            ErrorKind::OpenOffHiHat(p) => {
                write!(f, "!open plays the closed hi-hat open, not {p}")
            }
            ErrorKind::SoundNotAtStart => f.write_str(
                "a sound such as <B5x=splash> is stated only at the start of a fragment's staff's first line, after its clef; a score adds sounds in its header",
            ),
            ErrorKind::Build(e) => write!(f, "{e}"),
            ErrorKind::Invalid(p) => write!(f, "{p}"),
        }
    }
}

impl std::error::Error for ParseError {}
