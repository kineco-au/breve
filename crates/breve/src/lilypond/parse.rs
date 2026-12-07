//! A LilyPond file parsed into its scores and header: variables expanded
//! where used, default durations filled in, includes read, and what Breve
//! does not read passed over and noted.

use std::collections::HashMap;

use crate::model::{Fraction, Placement};

use super::ast::{
    ChordNote, Cmd, Dur, Event, EventKind, Function, Hairpin, LyPitch, Music, Post, Syllable, Value,
};
use super::pitch::{drum_name, language_of_include, note_name};
use super::scan::{At, Scanner};

/// Where a file could not be read, and why.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseError {
    /// The included file it is in; `None` for the file read.
    pub file: Option<String>,
    pub line: u32,
    pub col: u32,
    pub message: String,
}

pub(crate) struct ScoreBlock {
    pub(crate) music: Music,
    pub(crate) header: Vec<(String, Value)>,
    /// With `\midi` and no `\layout`: a score for playing, not printing.
    pub(crate) midi_only: bool,
    /// Written in a file the main file includes.
    pub(crate) included: bool,
}

#[derive(Default)]
pub(crate) struct Parsed {
    pub(crate) version: Option<String>,
    pub(crate) header: Vec<(String, Value)>,
    pub(crate) scores: Vec<ScoreBlock>,
    /// What was passed over: its description, whether it is layout only.
    pub(crate) skipped: Vec<(String, bool)>,
}

/// LilyPond's own files, which `\include` reads from its installation.
const SYSTEM_INCLUDES: &[&str] = &[
    "gregorian.ly",
    "articulate.ly",
    "event-listener.ly",
    "predefined-guitar-fretboards.ly",
    "predefined-guitar-ninth-fretboards.ly",
    "predefined-ukulele-fretboards.ly",
    "predefined-mandolin-fretboards.ly",
    "lilypond-book-preamble.ly",
    "init.ly",
    "festival.ly",
    "makam.ly",
    "arabic.ly",
    "hel-arabic.ly",
    "turkish-makam.ly",
    "graceful-sacred.ly",
    "string-tunings-init.ly",
    "chord-modifiers-init.ly",
];

const DYNAMICS: &[&str] = &[
    "ppppp", "pppp", "ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "ffff", "fffff", "fp", "sf",
    "sff", "sp", "spp", "sfz", "rfz", "fz", "sfp", "rf", "n",
];

/// Marks written `\name` after a note.
const MARKS: &[&str] = &[
    "staccato",
    "staccatissimo",
    "tenuto",
    "accent",
    "marcato",
    "portato",
    "fermata",
    "shortfermata",
    "longfermata",
    "verylongfermata",
    "trill",
    "prall",
    "prallprall",
    "prallmordent",
    "upprall",
    "downprall",
    "mordent",
    "turn",
    "reverseturn",
    "upbow",
    "downbow",
    "open",
    "stopped",
    "flageolet",
    "thumb",
    "lheel",
    "rheel",
    "ltoe",
    "rtoe",
    "snappizzicato",
    "espressivo",
    "segno",
    "coda",
    "varcoda",
    "arpeggio",
    "halfopen",
    "fermataMarkup",
];

/// Commands of placement or appearance only, with no arguments.
const LAYOUT: &[&str] = &[
    "stemUp",
    "stemDown",
    "stemNeutral",
    "slurUp",
    "slurDown",
    "slurNeutral",
    "slurDashed",
    "slurDotted",
    "slurSolid",
    "phrasingSlurUp",
    "phrasingSlurDown",
    "phrasingSlurNeutral",
    "phrasingSlurDashed",
    "phrasingSlurSolid",
    "tieUp",
    "tieDown",
    "tieNeutral",
    "tieDashed",
    "tieDotted",
    "tieSolid",
    "dynamicUp",
    "dynamicDown",
    "dynamicNeutral",
    "dotsUp",
    "dotsDown",
    "dotsNeutral",
    "tupletUp",
    "tupletDown",
    "tupletNeutral",
    "textSpannerUp",
    "textSpannerDown",
    "textSpannerNeutral",
    "arpeggioArrowUp",
    "arpeggioArrowDown",
    "arpeggioNormal",
    "arpeggioBracket",
    "arpeggioParenthesis",
    "break",
    "pageBreak",
    "noBreak",
    "noPageBreak",
    "pageTurn",
    "noPageTurn",
    "allowPageTurn",
    "autoBeamOff",
    "autoBeamOn",
    "noBeam",
    "numericTimeSignature",
    "defaultTimeSignature",
    "compressFullBarRests",
    "expandFullBarRests",
    "compressEmptyMeasures",
    "expandEmptyMeasures",
    "hideNotes",
    "unHideNotes",
    "showStaffSwitch",
    "hideStaffSwitch",
    "textLengthOn",
    "textLengthOff",
    "markLengthOn",
    "markLengthOff",
    "mergeDifferentlyDottedOn",
    "mergeDifferentlyDottedOff",
    "mergeDifferentlyHeadedOn",
    "mergeDifferentlyHeadedOff",
    "shiftOn",
    "shiftOnn",
    "shiftOnnn",
    "shiftOff",
    "teeny",
    "tiny",
    "small",
    "normalsize",
    "large",
    "huge",
    "easyHeadsOn",
    "easyHeadsOff",
    "xNotesOn",
    "xNotesOff",
    "harmonicsOn",
    "harmonicsOff",
    "improvisationOn",
    "improvisationOff",
    "accidentalStyle",
    "sustainUp",
    "setTextCresc",
    "setTextDecresc",
    "setTextDim",
    "setHairpinCresc",
    "setHairpinDecresc",
    "setHairpinDim",
    "crescTextCresc",
    "dimTextDecresc",
    "dimTextDecr",
    "dimTextDim",
    "crescHairpin",
    "dimHairpin",
    "fatText",
    "emptyText",
    "frenchChords",
    "germanChords",
    "semiGermanChords",
    "italianChords",
    "powerChords",
    "ignoreMelismata",
    "unsetMelismata",
    "melismaOn",
    "startGroup",
    "stopGroup",
    "startTextSpan",
    "stopTextSpan",
    "laissezVibrer",
    "repeatTie",
    "cueClefUnset",
    "partCombineApart",
    "partCombineChords",
    "partCombineUnisono",
    "partCombineSoloI",
    "partCombineSoloII",
    "partCombineAutomatic",
    "partcombineApart",
    "partcombineChords",
    "partcombineUnisono",
    "partcombineSoloI",
    "partcombineSoloII",
    "partcombineAutomatic",
    "voiceNeutralStyle",
    "voiceOneStyle",
    "voiceTwoStyle",
    "voiceThreeStyle",
    "voiceFourStyle",
    "bassFigureExtendersOn",
    "bassFigureExtendersOff",
    "deadNotesOn",
    "deadNotesOff",
    "ambitusAfter",
    "balloonLengthOn",
    "balloonLengthOff",
    "predefinedFretboardsOff",
    "predefinedFretboardsOn",
    "newSpacingSection",
    "pointAndClickOff",
    "pointAndClickOn",
    "RemoveEmptyStaves",
    "RemoveAllEmptyStaves",
    "kievanOn",
    "kievanOff",
    "endSpanners",
    "musicLength",
    "slurHalfDashed",
    "slurHalfSolid",
    "tieHalfDashed",
    "tieHalfSolid",
    "phrasingSlurHalfDashed",
    "phrasingSlurHalfSolid",
    "phrasingSlurDotted",
    "bracketOpenSymbol",
    "bracketCloseSymbol",
    "palmMuteOn",
    "palmMuteOff",
    "staffHighlight",
    "stopStaffHighlight",
];

pub(crate) type Includes<'a> = &'a dyn Fn(&str) -> Option<String>;

pub(crate) struct Parser<'a> {
    s: Scanner,
    file: Option<String>,
    includes: Includes<'a>,
    depth: u32,
    vars: HashMap<String, Value>,
    language: String,
    last_dur: Dur,
    last_chord: Option<Vec<ChordNote>>,
    /// Inside `\lyricmode`, `\lyricsto` or `\addlyrics`.
    lyric: bool,
    /// Inside `\drummode`: notes are drum names.
    drums: bool,
    pub(crate) out: Parsed,
}

type R<T> = Result<T, ParseError>;

impl<'a> Parser<'a> {
    pub(crate) fn new(text: &str, includes: Includes<'a>) -> Parser<'a> {
        Parser {
            s: Scanner::new(text),
            file: None,
            includes,
            depth: 0,
            vars: HashMap::new(),
            language: "nederlands".into(),
            last_dur: Dur::QUARTER,
            last_chord: None,
            lyric: false,
            drums: false,
            out: Parsed::default(),
        }
    }

    fn error(&self, at: At, message: impl Into<String>) -> ParseError {
        ParseError {
            file: self.file.clone(),
            line: at.line,
            col: at.col,
            message: message.into(),
        }
    }

    fn skip(&mut self, what: impl Into<String>, layout: bool) {
        self.out.skipped.push((what.into(), layout));
    }

    fn skipped(&mut self, what: impl Into<String>, layout: bool, at: At) -> Music {
        Music::Skipped {
            what: what.into(),
            layout,
            at,
        }
    }

    /// Reads the whole file.
    pub(crate) fn file(&mut self) -> R<()> {
        loop {
            self.s.blank();
            if self.s.done() {
                return Ok(());
            }
            self.toplevel(None)?;
        }
    }

    /// One top-level item; `book` gathers a `\book`'s scores.
    fn toplevel(&mut self, book: Option<&mut Vec<ScoreBlock>>) -> R<()> {
        let at = self.s.at();
        match self.s.peek() {
            Some('\\') => {
                let save = self.s.clone();
                self.s.bump();
                let name = self.s.name();
                match name.as_str() {
                    "version" => {
                        self.s.blank();
                        let v = self
                            .s
                            .string()
                            .ok_or_else(|| self.error(at, "\\version without a version"))?;
                        if self.out.version.is_none() {
                            self.out.version = Some(v);
                        }
                    }
                    "include" => {
                        self.s.blank();
                        let f = self
                            .s
                            .string()
                            .ok_or_else(|| self.error(at, "\\include without a file"))?;
                        self.include(&f, at)?;
                    }
                    "language" => {
                        self.s.blank();
                        if let Some(l) = self.s.string() {
                            self.language = l;
                        }
                    }
                    "header" => {
                        let h = self.header()?;
                        self.out.header.extend(h);
                    }
                    "paper" | "layout" | "midi" => {
                        self.s.blank();
                        self.s.skip_block();
                        self.skip(format!("\\{name}"), true);
                    }
                    "score" => {
                        let s = self.score_block(at)?;
                        match book {
                            Some(b) => b.push(s),
                            None => self.out.scores.push(s),
                        }
                    }
                    "book" | "bookpart" => {
                        self.s.blank();
                        if !self.s.eat("{") {
                            return Err(self.error(at, format!("\\{name} without {{")));
                        }
                        let mut scores = Vec::new();
                        loop {
                            self.s.blank();
                            match self.s.peek() {
                                None => {
                                    return Err(self.error(at, format!("\\{name} is not closed")));
                                }
                                Some('}') => {
                                    self.s.bump();
                                    break;
                                }
                                _ => self.toplevel(Some(&mut scores))?,
                            }
                        }
                        match book {
                            Some(b) => b.extend(scores),
                            None => self.out.scores.extend(scores),
                        }
                    }
                    "markup" | "markuplist" => {
                        self.markup_arg(&mut Vec::new());
                        self.skip("text between scores (\\markup)", true);
                    }
                    "pointAndClickOff" | "pointAndClickOn" => {}
                    _ => {
                        self.s = save;
                        self.toplevel_music(book)?;
                    }
                }
            }
            Some('#' | '$') => {
                self.s.scheme();
                self.skip("Scheme expression", true);
            }
            Some(c) if c.is_alphabetic() || c == '"' => {
                let save = self.s.clone();
                let name = if c == '"' {
                    self.s.string().unwrap_or_default()
                } else {
                    self.s.name()
                };
                self.s.blank();
                if !name.is_empty() && self.s.peek() == Some('=') && self.s.peek_at(1) != Some('=')
                {
                    self.s.bump();
                    self.s.blank();
                    let value = self.value()?;
                    self.vars.insert(name, value);
                } else {
                    self.s = save;
                    self.toplevel_music(book)?;
                }
            }
            Some('{' | '<') => self.toplevel_music(book)?,
            Some(_) => {
                self.s.bump();
                self.skip("text outside music", false);
                let _ = at;
            }
            None => {}
        }
        Ok(())
    }

    fn toplevel_music(&mut self, book: Option<&mut Vec<ScoreBlock>>) -> R<()> {
        let music = self.music()?;
        let block = ScoreBlock {
            music,
            header: Vec::new(),
            midi_only: false,
            included: self.depth > 0,
        };
        match book {
            Some(b) => b.push(block),
            None => self.out.scores.push(block),
        }
        Ok(())
    }

    fn include(&mut self, file: &str, at: At) -> R<()> {
        if let Some(l) = language_of_include(file) {
            self.language = l.to_owned();
            return Ok(());
        }
        if SYSTEM_INCLUDES.contains(&file) {
            self.skip(format!("\\include \"{file}\""), true);
            return Ok(());
        }
        if self.depth >= 8 {
            return Err(self.error(at, format!("\\include \"{file}\" nests too deep")));
        }
        let Some(text) = (self.includes)(file) else {
            self.skip(format!("\\include \"{file}\", not found"), false);
            return Ok(());
        };
        let outer = std::mem::replace(&mut self.s, Scanner::new(&text));
        let outer_file = self.file.replace(file.to_owned());
        self.depth += 1;
        let result = self.file();
        self.depth -= 1;
        self.s = outer;
        self.file = outer_file;
        result
    }

    /// A file included inside music: its music, in place.
    fn music_include(&mut self, file: &str, at: At) -> R<Option<Music>> {
        if SYSTEM_INCLUDES.contains(&file) {
            return Ok(Some(self.skipped(
                format!("\\include \"{file}\""),
                true,
                at,
            )));
        }
        if self.depth >= 8 {
            return Err(self.error(at, format!("\\include \"{file}\" nests too deep")));
        }
        let Some(text) = (self.includes)(file) else {
            return Ok(Some(self.skipped(
                format!("\\include \"{file}\", not found"),
                false,
                at,
            )));
        };
        let outer = std::mem::replace(&mut self.s, Scanner::new(&text));
        let outer_file = self.file.replace(file.to_owned());
        self.depth += 1;
        let mut items = Vec::new();
        let result = loop {
            match self.item() {
                Ok(Some(m)) => items.push(m),
                Ok(None) => {
                    self.s.blank();
                    if self.s.done() {
                        break Ok(());
                    }
                    let here = self.s.at();
                    break Err(self.error(here, "unexpected text in an included file"));
                }
                Err(e) => break Err(e),
            }
        };
        self.depth -= 1;
        self.s = outer;
        self.file = outer_file;
        result.map(|()| Some(Music::Seq(items)))
    }

    fn score_block(&mut self, at: At) -> R<ScoreBlock> {
        self.s.blank();
        if !self.s.eat("{") {
            return Err(self.error(at, "\\score without {"));
        }
        let mut music = None;
        let mut header = Vec::new();
        let (mut layout, mut midi) = (false, false);
        loop {
            self.s.blank();
            match self.s.peek() {
                None => return Err(self.error(at, "\\score is not closed")),
                Some('}') => {
                    self.s.bump();
                    break;
                }
                Some('\\') => {
                    let save = self.s.clone();
                    self.s.bump();
                    let name = self.s.name();
                    match name.as_str() {
                        "header" => header.extend(self.header()?),
                        "layout" | "midi" | "paper" => {
                            layout |= name == "layout";
                            midi |= name == "midi";
                            self.s.blank();
                            self.s.skip_block();
                        }
                        _ => {
                            self.s = save;
                            let m = self.music()?;
                            if music.is_none() {
                                music = Some(m);
                            }
                        }
                    }
                }
                _ => {
                    let m = self.music()?;
                    if music.is_none() {
                        music = Some(m);
                    }
                }
            }
        }
        Ok(ScoreBlock {
            music: music.unwrap_or(Music::Seq(Vec::new())),
            header,
            midi_only: midi && !layout,
            included: self.depth > 0,
        })
    }

    fn header(&mut self) -> R<Vec<(String, Value)>> {
        let at = self.s.at();
        self.s.blank();
        if !self.s.eat("{") {
            return Err(self.error(at, "\\header without {"));
        }
        let mut out = Vec::new();
        loop {
            self.s.blank();
            match self.s.peek() {
                None => return Err(self.error(at, "\\header is not closed")),
                Some('}') => {
                    self.s.bump();
                    return Ok(out);
                }
                Some(c) if c.is_alphabetic() => {
                    let key = self.s.name();
                    self.s.blank();
                    if self.s.eat("=") {
                        self.s.blank();
                        let v = self.simple_value();
                        out.push((key, v));
                    }
                }
                Some('#' | '$') => {
                    self.s.scheme();
                }
                Some('"') => {
                    self.s.string();
                }
                Some(_) => {
                    self.s.bump();
                }
            }
        }
    }

    /// A header field's or property's value: a string, markup, number,
    /// Scheme, or a bare word.
    fn simple_value(&mut self) -> Value {
        match self.s.peek() {
            Some('"') => Value::Text(self.s.string().unwrap_or_default()),
            Some('#' | '$') => Value::Scheme(self.s.scheme()),
            Some('\\') => {
                let save = self.s.clone();
                self.s.bump();
                let name = self.s.name();
                match name.as_str() {
                    "markup" => {
                        let mut words = Vec::new();
                        self.markup_arg(&mut words);
                        Value::Text(join_words(&words))
                    }
                    "default" => Value::Other,
                    _ => match self.vars.get(&name) {
                        Some(v) => v.clone(),
                        None => {
                            self.s = save;
                            self.s.bump();
                            self.s.name();
                            Value::Other
                        }
                    },
                }
            }
            Some(c) if c.is_ascii_digit() || c == '-' || c == '.' => {
                let mut t = String::new();
                while let Some(c) = self.s.peek() {
                    if c.is_ascii_digit() || c == '-' || c == '.' {
                        t.push(c);
                        self.s.bump();
                    } else {
                        break;
                    }
                }
                t.parse().map(Value::Number).unwrap_or(Value::Other)
            }
            Some(c) if c.is_alphabetic() => Value::Text(self.s.name()),
            _ => Value::Other,
        }
    }

    /// A variable's value.
    fn value(&mut self) -> R<Value> {
        let at = self.s.at();
        match self.s.peek() {
            Some('"') => Ok(Value::Text(self.s.string().unwrap_or_default())),
            Some('#' | '$') => {
                let scheme = self.s.scheme();
                let body = scheme
                    .trim_start_matches(['#', '$'])
                    .trim_start_matches('(');
                for f in [
                    "define-music-function",
                    "define-scheme-function",
                    "define-void-function",
                    "define-event-function",
                ] {
                    if body.trim_start().starts_with(f) {
                        return Ok(Value::Function(function_of(&scheme)));
                    }
                }
                Ok(Value::Scheme(scheme))
            }
            Some(c)
                if c.is_ascii_digit()
                    || (c == '-' && self.s.peek_at(1).is_some_and(|d| d.is_ascii_digit())) =>
            {
                Ok(self.simple_value())
            }
            Some('\\') => {
                let save = self.s.clone();
                self.s.bump();
                let name = self.s.name();
                match name.as_str() {
                    "markup" => {
                        let mut words = Vec::new();
                        self.markup_arg(&mut words);
                        Ok(Value::Text(join_words(&words)))
                    }
                    "markuplist" => {
                        self.markup_arg(&mut Vec::new());
                        Ok(Value::Other)
                    }
                    "with" => Ok(Value::With(self.with_block()?)),
                    "context"
                        if {
                            self.s.blank();
                            self.s.peek() != Some('{')
                        } =>
                    {
                        self.s = save;
                        Ok(Value::Music(Box::new(self.music()?)))
                    }
                    "layout" | "paper" | "midi" | "header" | "context" => {
                        self.s.blank();
                        self.s.skip_block();
                        Ok(Value::Other)
                    }
                    "drummode" | "drums" => {
                        self.s = save;
                        Ok(Value::Music(Box::new(self.music()?)))
                    }
                    "chordmode" | "chords" | "figuremode" | "figures" => {
                        self.s.blank();
                        self.s.skip_block();
                        self.skip(format!("\\{name}"), false);
                        Ok(Value::Other)
                    }
                    "tweak" => {
                        self.s = save;
                        let mut posts = Vec::new();
                        self.posts(&mut posts)?;
                        Ok(Value::Music(Box::new(Music::Event(Event {
                            kind: EventKind::Skip,
                            dur: Dur {
                                factor: Fraction::ZERO,
                                ..Dur::QUARTER
                            },
                            post: posts,
                            at,
                        }))))
                    }
                    n if DYNAMICS.contains(&n) || MARKS.contains(&n) => {
                        self.s = save;
                        let mut posts = Vec::new();
                        self.posts(&mut posts)?;
                        Ok(posts_value(posts, at))
                    }
                    _ => {
                        self.s = save;
                        Ok(Value::Music(Box::new(self.music()?)))
                    }
                }
            }
            Some('-' | '^' | '_') => {
                let mut posts = Vec::new();
                self.posts(&mut posts)?;
                Ok(posts_value(posts, at))
            }
            _ => Ok(Value::Music(Box::new(self.music()?))),
        }
    }

    fn with_block(&mut self) -> R<Vec<(String, Value)>> {
        let at = self.s.at();
        self.s.blank();
        if !self.s.eat("{") {
            return Err(self.error(at, "\\with without {"));
        }
        let mut out = Vec::new();
        loop {
            self.s.blank();
            match self.s.peek() {
                None => return Err(self.error(at, "\\with is not closed")),
                Some('}') => {
                    self.s.bump();
                    return Ok(out);
                }
                Some('\\') => {
                    self.s.bump();
                    let name = self.s.name();
                    match name.as_str() {
                        "override" => self.override_args(),
                        "revert" => self.path(),
                        "set" => {
                            let (_, prop, v) = self.set_args();
                            out.push((prop, v));
                        }
                        _ => {
                            self.s.blank();
                            if self.s.peek() == Some('"') {
                                self.s.string();
                            } else if self.s.peek().is_some_and(char::is_alphabetic) {
                                self.s.name();
                            }
                        }
                    }
                }
                Some(c) if c.is_alphabetic() => {
                    let key = self.path_text();
                    self.s.blank();
                    if self.s.eat("=") {
                        self.s.blank();
                        let v = self.simple_value();
                        out.push((key, v));
                    }
                }
                Some('#' | '$') => {
                    self.s.scheme();
                }
                Some(_) => {
                    self.s.bump();
                }
            }
        }
    }

    // ---- music ----

    /// One music expression, with any `\addlyrics` after it.
    pub(crate) fn music(&mut self) -> R<Music> {
        let at = self.s.at();
        let m = self
            .item()?
            .ok_or_else(|| self.error(at, "music expected"))?;
        let mut verses = Vec::new();
        loop {
            let save = self.s.clone();
            self.s.blank();
            if self.s.eat("\\addlyrics") && !self.s.peek().is_some_and(char::is_alphabetic) {
                self.s.blank();
                let lyric = std::mem::replace(&mut self.lyric, true);
                let v = self.music();
                self.lyric = lyric;
                verses.push(v?);
            } else {
                self.s = save;
                break;
            }
        }
        Ok(if verses.is_empty() {
            m
        } else {
            Music::AddLyrics {
                music: Box::new(m),
                verses,
            }
        })
    }

    /// One item of a sequence: `None` at its end (`}`, `>>`, `\\`).
    fn item(&mut self) -> R<Option<Music>> {
        loop {
            self.s.blank();
            let at = self.s.at();
            let Some(c) = self.s.peek() else {
                return Ok(None);
            };
            if self.lyric {
                return self.lyric_item();
            }
            return Ok(Some(match c {
                '}' => return Ok(None),
                '>' if self.s.peek_at(1) == Some('>') => return Ok(None),
                '{' => {
                    self.s.bump();
                    Music::Seq(self.sequence(at, "}")?)
                }
                '<' if self.s.peek_at(1) == Some('<') => {
                    self.s.bump();
                    self.s.bump();
                    self.simultaneous(at, ">>")?
                }
                '<' => self.chord(at)?,
                '|' => {
                    self.s.bump();
                    continue;
                }
                '\\' if self.s.peek_at(1) == Some('\\') => return Ok(None),
                '\\' => match self.command(at)? {
                    Some(m) => m,
                    None => continue,
                },
                '#' | '$' => {
                    let text = self.s.scheme();
                    self.skipped(format!("Scheme expression {}", brief(&text)), true, at)
                }
                c if c.is_alphabetic() => self.note_word(at)?,
                '"' => {
                    let text = self.s.string().unwrap_or_default();
                    self.skipped(format!("text \"{}\" in music", brief(&text)), false, at)
                }
                '~' | '(' | ')' | '[' | ']' | '-' | '^' | '_' => {
                    // Post-events with no note before them: as LilyPond
                    // takes them, on the last note; here, read and dropped.
                    let mut posts = Vec::new();
                    self.posts(&mut posts)?;
                    if posts.is_empty() {
                        self.s.bump();
                    }
                    Music::Event(Event {
                        kind: EventKind::Skip,
                        dur: Dur {
                            factor: Fraction::ZERO,
                            ..Dur::QUARTER
                        },
                        post: posts,
                        at,
                    })
                }
                _ => {
                    self.s.bump();
                    self.skipped(format!("'{c}'"), false, at)
                }
            }));
        }
    }

    fn sequence(&mut self, at: At, close: &str) -> R<Vec<Music>> {
        let mut items = Vec::new();
        loop {
            match self.item()? {
                Some(m) => {
                    let m = self.addlyrics_after(m)?;
                    items.push(m);
                }
                None => {
                    self.s.blank();
                    if self.s.eat(close) {
                        return Ok(items);
                    }
                    if self.s.done() {
                        return Err(
                            self.error(at, format!("music opened here is not closed with {close}"))
                        );
                    }
                    // A stray `>>` or `\\` inside `{ }`.
                    let stray = self.s.at();
                    self.s.bump();
                    self.s.eat(">");
                    self.s.eat("\\");
                    items.push(self.skipped("misplaced >> or \\\\", false, stray));
                }
            }
        }
    }

    fn addlyrics_after(&mut self, m: Music) -> R<Music> {
        let mut verses = Vec::new();
        loop {
            let save = self.s.clone();
            self.s.blank();
            if self.s.eat("\\addlyrics") && !self.s.peek().is_some_and(char::is_alphabetic) {
                self.s.blank();
                let lyric = std::mem::replace(&mut self.lyric, true);
                let v = self.music();
                self.lyric = lyric;
                verses.push(v?);
            } else {
                self.s = save;
                break;
            }
        }
        Ok(if verses.is_empty() {
            m
        } else {
            Music::AddLyrics {
                music: Box::new(m),
                verses,
            }
        })
    }

    /// `<< … >>`, or `\simultaneous { … }` closed by `}`.
    fn simultaneous(&mut self, at: At, close: &str) -> R<Music> {
        let mut groups: Vec<Vec<Music>> = vec![Vec::new()];
        let mut split = false;
        loop {
            match self.item()? {
                Some(m) => {
                    let m = self.addlyrics_after(m)?;
                    groups.last_mut().expect("a group").push(m);
                }
                None => {
                    self.s.blank();
                    if self.s.eat(close) {
                        break;
                    }
                    if self.s.eat("\\\\") {
                        split = true;
                        groups.push(Vec::new());
                        continue;
                    }
                    if self.s.done() {
                        return Err(
                            self.error(at, format!("music opened here is not closed with {close}"))
                        );
                    }
                    let stray = self.s.at();
                    self.s.bump();
                    groups.last_mut().expect("a group").push(self.skipped(
                        "misplaced }",
                        false,
                        stray,
                    ));
                }
            }
        }
        let parts = if split {
            groups
                .into_iter()
                .map(|mut g| {
                    if g.len() == 1 {
                        g.pop().expect("one")
                    } else {
                        Music::Sim {
                            parts: g,
                            split: false,
                        }
                    }
                })
                .collect()
        } else {
            groups.pop().expect("a group")
        };
        Ok(Music::Sim { parts, split })
    }

    // ---- events ----

    fn note_word(&mut self, at: At) -> R<Music> {
        let save = self.s.clone();
        let mut word = String::new();
        while let Some(c) = self.s.peek() {
            if c.is_alphabetic()
                || (c == '-'
                    && !word.is_empty()
                    && self.s.peek_at(1).is_some_and(char::is_alphabetic)
                    && self.language == "english")
            {
                word.push(c);
                self.s.bump();
            } else {
                break;
            }
        }
        let kind = match word.as_str() {
            "r" => EventKind::Rest,
            "R" => EventKind::BarRest,
            "s" => EventKind::Skip,
            "q" => match self.last_chord.clone() {
                Some(c) => EventKind::Chord(
                    c.into_iter()
                        .map(|(p, f, _, _)| (p, f, None, Vec::new()))
                        .collect(),
                ),
                None => {
                    return Ok(self.skipped("q with no chord before it", false, at));
                }
            },
            _ if self.drums => match drum_name(&word) {
                Some(sound) => EventKind::Drums(vec![sound]),
                None => return Ok(self.skipped(format!("drum \"{word}\""), false, at)),
            },
            _ => match self.pitch_after(&word) {
                Some((pitch, forced, check)) => EventKind::Note {
                    pitch,
                    forced,
                    check,
                },
                None => {
                    self.s = save;
                    self.s.name();
                    return Ok(self.skipped(format!("word \"{word}\" in music"), false, at));
                }
            },
        };
        self.event(kind, at)
    }

    /// A note name's octave marks, `!` or `?`, and octave check, after its
    /// name.
    fn pitch_after(&mut self, word: &str) -> Option<(LyPitch, bool, Option<i32>)> {
        let (step, quarter_alter) = note_name(&self.language, word)?;
        let octave = self.octave_marks();
        let mut forced = false;
        if self.s.eat("!") {
            forced = true;
        } else {
            self.s.eat("?");
        }
        let check = if self.s.peek() == Some('=') && self.s.peek_at(1) != Some('=') {
            self.s.bump();
            Some(self.octave_marks())
        } else {
            None
        };
        let mut pitch = LyPitch::new(step, quarter_alter.div_euclid(2), octave);
        if quarter_alter % 2 != 0 {
            pitch.quarter = true;
            pitch.alter = (quarter_alter as f64 / 2.0).round() as i32;
        }
        Some((pitch, forced, check))
    }

    /// `'` and `,`, which may stand apart from the note name: `a '`.
    fn octave_marks(&mut self) -> i32 {
        let mut octave = 0;
        loop {
            let save = self.s.clone();
            self.s.blank();
            match self.s.peek() {
                Some('\'') => octave += 1,
                Some(',') => octave -= 1,
                _ => {
                    self.s = save;
                    return octave;
                }
            }
            self.s.bump();
        }
    }

    /// A pitch alone, as `\relative`, `\key` and `\transpose` take one.
    fn pitch(&mut self) -> Option<LyPitch> {
        self.s.blank();
        let save = self.s.clone();
        let word = self.s.name();
        match self.pitch_after(&word) {
            Some((p, _, _)) => Some(p),
            None => {
                self.s = save;
                None
            }
        }
    }

    fn chord(&mut self, at: At) -> R<Music> {
        self.s.bump();
        let mut notes = Vec::new();
        let mut drums = Vec::new();
        loop {
            self.s.blank();
            match self.s.peek() {
                None => return Err(self.error(at, "< opened here is not closed with >")),
                Some('>') => {
                    self.s.bump();
                    break;
                }
                Some(c) if c.is_alphabetic() => {
                    let note_at = self.s.at();
                    let word = self.s.name();
                    if self.drums {
                        match drum_name(&word) {
                            Some(sound) => {
                                let mut posts = Vec::new();
                                self.posts(&mut posts)?;
                                drums.push(sound);
                            }
                            None => self.skip(format!("drum \"{word}\""), false),
                        }
                        continue;
                    }
                    match self.pitch_after(&word) {
                        Some((p, forced, check)) => {
                            let mut posts = Vec::new();
                            self.posts(&mut posts)?;
                            notes.push((p, forced, check, posts));
                        }
                        None => {
                            self.skip(format!("word \"{word}\" in a chord"), false);
                            let _ = note_at;
                        }
                    }
                }
                Some('\\') => {
                    // `\tweak` and the like inside a chord.
                    let mut posts = Vec::new();
                    self.posts(&mut posts)?;
                    if posts.is_empty() {
                        self.s.bump();
                        self.s.name();
                    }
                }
                Some('#' | '$') => {
                    self.s.scheme();
                }
                Some(_) => {
                    self.s.bump();
                }
            }
        }
        if !drums.is_empty() {
            return self.event(EventKind::Drums(drums), at);
        }
        if notes.is_empty() {
            return Ok(self.skipped("empty chord", false, at));
        }
        self.last_chord = Some(notes.clone());
        self.event(EventKind::Chord(notes), at)
    }

    fn event(&mut self, kind: EventKind, at: At) -> R<Music> {
        // A duration may stand apart from its note: `fis 8.`.
        let save = self.s.clone();
        self.s.blank();
        if !self.s.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.s = save;
        }
        let dur = match self.duration() {
            Some(d) => {
                self.last_dur = d;
                d
            }
            None => self.last_dur,
        };
        let mut kind = kind;
        let save = self.s.clone();
        self.s.blank();
        if self.s.eat("\\rest") && !self.s.peek().is_some_and(char::is_alphabetic) {
            kind = EventKind::Rest;
        } else {
            self.s = save;
        }
        let mut post = Vec::new();
        self.posts(&mut post)?;
        Ok(Music::Event(Event {
            kind,
            dur,
            post,
            at,
        }))
    }

    /// A duration, if one is written here.
    fn duration(&mut self) -> Option<Dur> {
        let log = if let Some(n) = self.s.digits() {
            if n == 0 || !n.is_power_of_two() {
                return None;
            }
            n.trailing_zeros() as i32
        } else if self.s.starts_with("\\breve") {
            self.s.eat("\\breve");
            -1
        } else if self.s.starts_with("\\longa") {
            self.s.eat("\\longa");
            -2
        } else if self.s.starts_with("\\maxima") {
            self.s.eat("\\maxima");
            -3
        } else {
            return None;
        };
        let mut dots = 0;
        while self.s.eat(".") {
            dots += 1;
        }
        let mut factor = Fraction::ONE;
        // `R2*8`, or `R2 * 8`.
        loop {
            let save = self.s.clone();
            self.s.blank();
            if !self.s.eat("*") {
                self.s = save;
                break;
            }
            self.s.blank();
            // `s1*0` is a moment of no length, as markup is often hung on.
            let n = self.s.digits().unwrap_or(1);
            let d = if self.s.eat("/") {
                self.s.digits().unwrap_or(1).max(1)
            } else {
                1
            };
            factor = factor * Fraction::new(i64::from(n), i64::from(d));
        }
        Some(Dur { log, dots, factor })
    }

    /// What follows a note: ties, slurs, dynamics, marks, text.
    fn posts(&mut self, out: &mut Vec<Post>) -> R<()> {
        loop {
            let save = self.s.clone();
            self.s.blank();
            let at = self.s.at();
            match self.s.peek() {
                Some('~') => {
                    self.s.bump();
                    out.push(Post::Tie);
                }
                Some('(') => {
                    self.s.bump();
                    out.push(Post::Slur {
                        start: true,
                        phrasing: false,
                        place: None,
                    });
                }
                Some(')') => {
                    self.s.bump();
                    out.push(Post::Slur {
                        start: false,
                        phrasing: false,
                        place: None,
                    });
                }
                Some('[' | ']') => {
                    self.s.bump();
                }
                Some(':') => {
                    self.s.bump();
                    out.push(Post::Tremolo(self.s.digits()));
                }
                Some(d @ ('-' | '^' | '_')) => {
                    let place = match d {
                        '^' => Some(Placement::Above),
                        '_' => Some(Placement::Below),
                        _ => None,
                    };
                    self.s.bump();
                    if !self.directed(place, out, at)? {
                        self.s = save;
                        return Ok(());
                    }
                }
                Some('\\') => {
                    if !self.post_command(None, out)? {
                        self.s = save;
                        return Ok(());
                    }
                }
                _ => {
                    self.s = save;
                    return Ok(());
                }
            }
        }
    }

    /// What follows `-`, `^` or `_`: false if it is not a post-event.
    fn directed(&mut self, place: Option<Placement>, out: &mut Vec<Post>, at: At) -> R<bool> {
        let mark = |n: &str| Post::Mark(n.to_owned(), place);
        match self.s.peek() {
            Some('.') => {
                self.s.bump();
                out.push(mark("staccato"));
            }
            Some('!') => {
                self.s.bump();
                out.push(mark("staccatissimo"));
            }
            Some('|') => {
                self.s.bump();
                out.push(mark("staccatissimo"));
            }
            Some('-') => {
                self.s.bump();
                out.push(mark("tenuto"));
            }
            Some('>') => {
                self.s.bump();
                out.push(mark("accent"));
            }
            Some('^') => {
                self.s.bump();
                out.push(mark("marcato"));
            }
            Some('_') => {
                self.s.bump();
                out.push(mark("portato"));
            }
            Some('+') => {
                self.s.bump();
                out.push(mark("stopped"));
            }
            Some('~') => {
                self.s.bump();
                out.push(Post::Tie);
            }
            Some('(') => {
                self.s.bump();
                out.push(Post::Slur {
                    start: true,
                    phrasing: false,
                    place,
                });
            }
            Some(')') => {
                self.s.bump();
                out.push(Post::Slur {
                    start: false,
                    phrasing: false,
                    place,
                });
            }
            Some('[' | ']') => {
                self.s.bump();
            }
            Some(c) if c.is_ascii_digit() => {
                self.s.digits();
                out.push(Post::Layout("fingering".into()));
            }
            Some('"') => {
                let t = self.s.string().unwrap_or_default();
                out.push(Post::Text(t, place));
            }
            Some('#' | '$') => {
                let t = self.s.scheme();
                match Value::Scheme(t).text() {
                    Some(text) => out.push(Post::Text(text, place)),
                    None => out.push(Post::Skipped("Scheme after a note".into())),
                }
            }
            Some('\\') => return self.post_command(place, out),
            _ => {
                let _ = at;
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// A `\command` after a note: false if it is not one.
    fn post_command(&mut self, place: Option<Placement>, out: &mut Vec<Post>) -> R<bool> {
        let save = self.s.clone();
        self.s.bump();
        if self.s.eat("(") {
            out.push(Post::Slur {
                start: true,
                phrasing: true,
                place,
            });
            return Ok(true);
        }
        if self.s.eat(")") {
            out.push(Post::Slur {
                start: false,
                phrasing: true,
                place,
            });
            return Ok(true);
        }
        if self.s.eat("<") {
            out.push(Post::Hairpin(Hairpin::Cresc, place));
            return Ok(true);
        }
        if self.s.eat(">") {
            out.push(Post::Hairpin(Hairpin::Dim, place));
            return Ok(true);
        }
        if self.s.eat("!") {
            out.push(Post::Hairpin(Hairpin::End, place));
            return Ok(true);
        }
        if self.s.eat("[") || self.s.eat("]") {
            return Ok(true);
        }
        let name = self.s.name();
        let post = match name.as_str() {
            n if DYNAMICS.contains(&n) => Post::Dynamic(n.to_owned(), place),
            n if MARKS.contains(&n) => Post::Mark(n.to_owned(), place),
            // `\cr`, `\decr` and `\rc`: before 2.8, `\<`, `\>` and `\!`.
            "cresc" | "cr" => Post::Hairpin(Hairpin::Cresc, place),
            "decresc" | "dim" | "decr" => Post::Hairpin(Hairpin::Dim, place),
            "endcresc" | "enddecresc" | "enddim" | "rc" | "rced" => {
                Post::Hairpin(Hairpin::End, place)
            }
            "glissando" => Post::Glissando,
            "startTrillSpan" => Post::TrillSpan(true),
            "stopTrillSpan" => Post::TrillSpan(false),
            "sustainOn" | "sustainDown" => Post::Pedal(true),
            "sustainOff" | "sustainUp" => Post::Pedal(false),
            "sostenutoOn" | "sostenutoDown" | "sostenutoOff" | "sostenutoUp" | "unaCorda"
            | "treCorde" => Post::Skipped(format!("\\{name}")),
            "breathe" => Post::Breathe,
            "melisma" => Post::Melisma(true),
            "melismaEnd" => Post::Melisma(false),
            "markup" => {
                let mut words = Vec::new();
                self.markup_arg(&mut words);
                Post::Text(join_words(&words), place)
            }
            "tweak" => {
                self.tweak_args();
                return Ok(true);
            }
            "laissezVibrer" | "repeatTie" | "startTextSpan" | "stopTextSpan" | "harmonic"
            | "noBeam" | "startGroup" | "stopGroup" | "bendAfter" | "parenthesize" => {
                if name == "bendAfter" {
                    self.s.blank();
                    self.s.scheme();
                }
                Post::Layout(format!("\\{name}"))
            }
            "finger" => {
                self.s.blank();
                self.simple_value();
                Post::Layout("fingering".into())
            }
            _ => match self.vars.get(&name) {
                Some(Value::Text(t)) if place.is_some() || !t.is_empty() => {
                    Post::Text(t.clone(), place)
                }
                Some(Value::Music(m))
                    if let Music::Event(Event {
                        kind: EventKind::Skip,
                        dur,
                        post,
                        ..
                    }) = m.as_ref()
                        && dur.factor.is_zero() =>
                {
                    out.extend(post.clone());
                    return Ok(true);
                }
                _ => {
                    self.s = save;
                    return Ok(false);
                }
            },
        };
        out.push(post);
        Ok(true)
    }

    // ---- commands ----

    /// A `\command` in music: `None` when it gives no music (it was read
    /// past and noted).
    fn command(&mut self, at: At) -> R<Option<Music>> {
        let save = self.s.clone();
        self.s.bump();
        let name = self.s.name();
        if name.is_empty() {
            // `\(`, `\<` and the like with no note before them.
            self.s = save;
            let mut posts = Vec::new();
            self.posts(&mut posts)?;
            if posts.is_empty() {
                self.s.bump();
                self.s.bump();
            }
            return Ok(Some(Music::Event(Event {
                kind: EventKind::Skip,
                dur: Dur {
                    factor: Fraction::ZERO,
                    ..Dur::QUARTER
                },
                post: posts,
                at,
            })));
        }
        if let Some(v) = self.vars.get(&name).cloned() {
            return Ok(Some(match v {
                Value::Music(m) => *m,
                Value::Function(f) => self.function(&name, &f, at)?,
                _ => self.skipped(format!("\\{name}"), true, at),
            }));
        }
        let cmd = |c: Cmd| Ok(Some(Music::Cmd(c, at)));
        match name.as_str() {
            "simultaneous" | "sequential" => {
                self.s.blank();
                if !self.s.eat("{") {
                    return Err(self.error(at, format!("\\{name} without {{")));
                }
                if name == "simultaneous" {
                    Ok(Some(self.simultaneous(at, "}")?))
                } else {
                    Ok(Some(Music::Seq(self.sequence(at, "}")?)))
                }
            }
            "relative" => {
                let start = self.pitch();
                let body = self.music()?;
                Ok(Some(Music::Relative {
                    start,
                    body: Box::new(body),
                }))
            }
            "fixed" => {
                let start = self.pitch().unwrap_or(LyPitch::new(0, 0, 0));
                let body = self.music()?;
                Ok(Some(Music::Fixed {
                    start,
                    body: Box::new(body),
                }))
            }
            "include" | "language" => {
                self.s.blank();
                let file = self.s.string().unwrap_or_default();
                if name == "language" {
                    self.language = file;
                    return Ok(None);
                }
                if let Some(l) = language_of_include(&file) {
                    self.language = l.to_owned();
                    return Ok(None);
                }
                self.music_include(&file, at)
            }
            "notes" | "notemode" => Ok(Some(self.music()?)),
            "absolute" | "unfoldRepeats" | "displayLilyMusic" | "killCues" | "autochange"
            | "autoChange" | "makeClusters" | "single" | "inStaffSegno" => {
                if matches!(name.as_str(), "autochange" | "autoChange" | "makeClusters") {
                    self.skip(format!("\\{name}"), false);
                }
                Ok(Some(self.music()?))
            }
            "transpose" => {
                let from = self.pitch();
                let to = self.pitch();
                let body = self.music()?;
                Ok(Some(match (from, to) {
                    (Some(from), Some(to)) => Music::Transpose {
                        from,
                        to,
                        body: Box::new(body),
                    },
                    _ => body,
                }))
            }
            "transposition" => match self.pitch() {
                Some(p) => cmd(Cmd::Transposition(p)),
                None => Ok(Some(self.skipped("\\transposition", false, at))),
            },
            "new" | "context" => self.context(name == "new", at).map(Some),
            "repeat" => self.repeat(at).map(Some),
            "times" | "tuplet" => {
                self.s.blank();
                let (a, b) = self.fraction().unwrap_or((1, 1));
                let (actual, normal) = if name == "times" { (b, a) } else { (a, b) };
                let save = self.s.clone();
                self.s.blank();
                let group = self.duration().map(Dur::length);
                if group.is_none() {
                    self.s = save;
                }
                let body = self.music()?;
                Ok(Some(Music::Tuplet {
                    actual: actual.max(1),
                    normal: normal.max(1),
                    group,
                    body: Box::new(body),
                }))
            }
            "scaleDurations" => {
                self.s.blank();
                let factor = match self.fraction() {
                    Some((n, d)) => Fraction::new(i64::from(n), i64::from(d.max(1))),
                    None => {
                        let s = self.s.scheme();
                        scheme_pair(&s).unwrap_or(Fraction::ONE)
                    }
                };
                let body = self.music()?;
                Ok(Some(Music::Scale {
                    factor,
                    body: Box::new(body),
                }))
            }
            "grace" | "appoggiatura" | "acciaccatura" | "slashedGrace" => {
                let body = self.music()?;
                Ok(Some(Music::Grace {
                    slashed: matches!(name.as_str(), "acciaccatura" | "slashedGrace"),
                    body: Box::new(body),
                }))
            }
            "afterGrace" => {
                self.s.blank();
                let save = self.s.clone();
                if self.fraction().is_none() {
                    self.s = save;
                }
                let main = self.music()?;
                let grace = self.music()?;
                Ok(Some(Music::AfterGrace {
                    main: Box::new(main),
                    grace: Box::new(grace),
                }))
            }
            "lyricmode" | "lyrics" => {
                self.s.blank();
                let lyric = std::mem::replace(&mut self.lyric, true);
                let m = self.music();
                self.lyric = lyric;
                Ok(Some(m?))
            }
            "lyricsto" => {
                self.s.blank();
                let voice = if self.s.peek() == Some('"') {
                    self.s.string().unwrap_or_default()
                } else if self.s.peek() == Some('#') {
                    Value::Scheme(self.s.scheme()).text().unwrap_or_default()
                } else {
                    self.s.name()
                };
                self.s.blank();
                let lyric = std::mem::replace(&mut self.lyric, true);
                let m = self.music();
                self.lyric = lyric;
                Ok(Some(Music::LyricsTo {
                    voice,
                    lyrics: Box::new(m?),
                }))
            }
            // `\pitchedTrill b\startTrillSpan cis`: the note, then the trill's pitch.
            "pitchedTrill" => {
                let m = self.music()?;
                self.s.blank();
                self.pitch();
                self.skip("\\pitchedTrill's second pitch".to_owned(), false);
                Ok(Some(m))
            }
            "partcombine" | "partCombine" => {
                let a = self.music()?;
                let b = self.music()?;
                Ok(Some(Music::PartCombine(Box::new(a), Box::new(b))))
            }
            "tag" | "keepWithTag" | "removeWithTag" => {
                self.s.blank();
                let tags = symbols(&self.s.scheme());
                let body = Box::new(self.music()?);
                Ok(Some(match name.as_str() {
                    "tag" => Music::Tagged { tags, body },
                    _ => Music::TagFilter {
                        keep: name == "keepWithTag",
                        tags,
                        body,
                    },
                }))
            }
            "pushToTag" | "appendToTag" => {
                self.s.blank();
                self.s.scheme();
                self.music()?;
                Ok(Some(self.music()?))
            }
            "cueDuring" | "transposedCueDuring" | "quoteDuring" => {
                self.s.blank();
                self.s.string();
                self.s.blank();
                if name == "transposedCueDuring" {
                    self.pitch();
                }
                if name != "quoteDuring" {
                    self.s.blank();
                    self.s.scheme();
                }
                self.skip(format!("\\{name}"), false);
                Ok(Some(self.music()?))
            }
            "addQuote" => {
                self.s.blank();
                self.s.string();
                self.music()?;
                Ok(None)
            }
            "drummode" | "drums" => {
                self.s.blank();
                let drums = std::mem::replace(&mut self.drums, true);
                let m = self.music();
                self.drums = drums;
                let m = m?;
                Ok(Some(if name == "drums" {
                    Music::Context {
                        kind: "DrumStaff".into(),
                        name: None,
                        new: true,
                        with: Vec::new(),
                        body: Box::new(m),
                    }
                } else {
                    m
                }))
            }
            "chordmode" | "chords" | "figuremode" | "figures" | "markuplist" => {
                self.s.blank();
                if !self.s.skip_block() {
                    self.music()?;
                }
                Ok(Some(self.skipped(format!("\\{name}"), false, at)))
            }
            "markup" => {
                self.markup_arg(&mut Vec::new());
                Ok(Some(self.skipped("\\markup on its own", false, at)))
            }
            "key" => {
                let tonic = self.pitch();
                self.s.blank();
                let mode = if self.s.eat("\\") {
                    self.s.name()
                } else {
                    "major".into()
                };
                match tonic {
                    Some(tonic) => cmd(Cmd::Key { tonic, mode }),
                    None => Ok(Some(self.skipped("\\key", false, at))),
                }
            }
            "time" => {
                self.s.blank();
                if matches!(self.s.peek(), Some('#' | '$')) {
                    self.s.scheme();
                    self.s.blank();
                }
                let save = self.s.clone();
                // `\time 2,2,3 7/8`: the beat grouping first.
                self.s.digits();
                if self.s.peek() == Some(',') {
                    while self.s.eat(",") {
                        self.s.digits();
                    }
                    self.s.blank();
                } else {
                    self.s = save;
                }
                match self.fraction() {
                    Some((count, unit)) => cmd(Cmd::Time { count, unit }),
                    None => Ok(Some(self.skipped("\\time", false, at))),
                }
            }
            "partial" => {
                self.s.blank();
                match self.duration() {
                    Some(d) => cmd(Cmd::Partial(d)),
                    None => Ok(Some(self.skipped("\\partial", false, at))),
                }
            }
            "clef" => {
                self.s.blank();
                let name = if self.s.peek() == Some('"') {
                    self.s.string().unwrap_or_default()
                } else if matches!(self.s.peek(), Some('#' | '$')) {
                    Value::Scheme(self.s.scheme()).text().unwrap_or_default()
                } else {
                    let mut w = String::new();
                    while let Some(c) = self.s.peek() {
                        if c.is_alphanumeric() || matches!(c, '_' | '^' | '-') {
                            w.push(c);
                            self.s.bump();
                        } else {
                            break;
                        }
                    }
                    w
                };
                cmd(Cmd::Clef(name))
            }
            "bar" => {
                self.s.blank();
                let b = self.s.string().unwrap_or_default();
                cmd(Cmd::Bar(b))
            }
            "mark" => {
                self.s.blank();
                let text = match self.s.peek() {
                    Some('"') => self.s.string(),
                    Some('#' | '$') => {
                        let s = self.s.scheme();
                        if let Ok(n) = s.trim_start_matches(['#', '$']).parse::<u32>() {
                            return cmd(Cmd::MarkNumber(n));
                        }
                        Value::Scheme(s).text()
                    }
                    Some('\\') => {
                        self.s.bump();
                        let w = self.s.name();
                        if w == "markup" {
                            let mut words = Vec::new();
                            self.markup_arg(&mut words);
                            let t = join_words(&words);
                            (!t.is_empty()).then_some(t)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                cmd(Cmd::Mark(text))
            }
            "tempo" => self.tempo(at).map(Some),
            "change" => {
                self.s.blank();
                self.s.name();
                self.s.blank();
                self.s.eat("=");
                self.s.blank();
                let staff = if self.s.peek() == Some('"') {
                    self.s.string().unwrap_or_default()
                } else {
                    self.s.name()
                };
                cmd(Cmd::ChangeStaff(staff))
            }
            "ottava" => {
                self.s.blank();
                let s = self.s.scheme();
                let n = s.trim_start_matches('#').parse::<i32>().unwrap_or(0);
                cmd(Cmd::Ottava(n))
            }
            // Before 2.16: `\tupletSpan 8`, a bracket each eighth.
            "tupletSpan" => {
                self.s.blank();
                let value = match self.duration() {
                    Some(d) => {
                        let l = d.length();
                        Value::Scheme(format!("#(ly:make-moment {} {})", l.numer(), l.denom()))
                    }
                    None => {
                        self.s.eat("\\default");
                        Value::Other
                    }
                };
                cmd(Cmd::Set {
                    context: String::new(),
                    property: "tupletSpannerDuration".into(),
                    value,
                })
            }
            "set" => {
                let (context, property, value) = self.set_args();
                cmd(Cmd::Set {
                    context,
                    property,
                    value,
                })
            }
            "unset" | "revert" | "omit" | "hide" => {
                self.path();
                Ok(Some(self.skipped(format!("\\{name}"), true, at)))
            }
            "override" => {
                self.override_args();
                Ok(Some(self.skipped("\\override", true, at)))
            }
            "once" | "undo" | "temporary" => Ok(None),
            "tweak" => {
                self.tweak_args();
                Ok(None)
            }
            "shape" => {
                self.s.blank();
                self.s.scheme();
                self.s.blank();
                if self.s.peek().is_some_and(char::is_uppercase) {
                    self.path();
                }
                Ok(Some(self.skipped("\\shape", true, at)))
            }
            "alterBroken" => {
                self.s.blank();
                self.s.scheme();
                self.s.blank();
                self.s.scheme();
                self.path();
                Ok(Some(self.skipped("\\alterBroken", true, at)))
            }
            "voices" => {
                self.s.blank();
                while self.s.digits().is_some() {
                    self.s.eat(",");
                }
                Ok(None)
            }
            "skip" => {
                self.s.blank();
                let dur = self.duration().unwrap_or(self.last_dur);
                Ok(Some(Music::Event(Event {
                    kind: EventKind::Skip,
                    dur,
                    post: Vec::new(),
                    at,
                })))
            }
            "cadenzaOn" => cmd(Cmd::CadenzaOn),
            "cadenzaOff" => cmd(Cmd::CadenzaOff),
            "voiceOne" => cmd(Cmd::Voice(1)),
            "voiceTwo" => cmd(Cmd::Voice(2)),
            "voiceThree" => cmd(Cmd::Voice(3)),
            "voiceFour" => cmd(Cmd::Voice(4)),
            "oneVoice" => cmd(Cmd::Voice(0)),
            "barNumberCheck" | "applyContext" | "applyOutput" | "label" | "instrumentSwitch"
            | "spacingTweaks" | "applyMusic" | "styledNoteHeads" | "magnifyMusic"
            | "magnifyStaff" | "footnote" => {
                self.s.blank();
                match self.s.peek() {
                    Some('#' | '$') => {
                        self.s.scheme();
                    }
                    Some('"') => {
                        self.s.string();
                    }
                    _ => {}
                }
                if matches!(name.as_str(), "applyMusic" | "magnifyMusic") {
                    return Ok(Some(self.music()?));
                }
                if name == "applyOutput" {
                    self.s.blank();
                    if self.s.peek() == Some('#') {
                        self.s.scheme();
                    } else {
                        self.path();
                    }
                }
                Ok(Some(self.skipped(format!("\\{name}"), true, at)))
            }
            "accidentalStyle" => {
                self.path();
                Ok(Some(self.skipped("\\accidentalStyle", true, at)))
            }
            "parallelMusic" => {
                self.s.blank();
                self.s.scheme();
                self.s.blank();
                self.s.skip_block();
                Ok(Some(self.skipped("\\parallelMusic", false, at)))
            }
            "breathe" => Ok(Some(Music::Event(Event {
                kind: EventKind::Skip,
                dur: Dur {
                    factor: Fraction::ZERO,
                    ..Dur::QUARTER
                },
                post: vec![Post::Breathe],
                at,
            }))),
            n if LAYOUT.contains(&n) => Ok(Some(self.skipped(format!("\\{n}"), true, at))),
            _ => {
                // Dynamics, marks and the like with no note before them.
                self.s = save;
                let mut posts = Vec::new();
                if self.post_command(None, &mut posts)? {
                    return Ok(Some(Music::Event(Event {
                        kind: EventKind::Skip,
                        dur: Dur {
                            factor: Fraction::ZERO,
                            ..Dur::QUARTER
                        },
                        post: posts,
                        at,
                    })));
                }
                self.s.bump();
                self.s.name();
                Ok(Some(self.skipped(format!("\\{name}"), false, at)))
            }
        }
    }

    /// A function the file defines: its arguments read by their types,
    /// and the music among them kept.
    /// A call of a music function the file defines: expanded when its body
    /// is LilyPond, otherwise its music arguments in turn.
    fn function(&mut self, name: &str, f: &Function, at: At) -> R<Music> {
        let mut music = Vec::new();
        let mut args = Vec::new();
        for p in &f.preds {
            self.s.blank();
            let start = self.s.pos();
            match p.as_str() {
                "ly:music?" => {
                    let m = self.music()?;
                    music.push(m.clone());
                    args.push(Arg::Music(m));
                    continue;
                }
                "ly:pitch?" => {
                    self.pitch();
                }
                "ly:duration?" => {
                    self.duration();
                }
                "markup?" | "cheap-markup?" => match self.s.peek() {
                    Some('\\') => {
                        self.s.bump();
                        if self.s.name() == "markup" {
                            self.markup_arg(&mut Vec::new());
                        }
                    }
                    _ => {
                        self.simple_value();
                    }
                },
                _ => match self.s.peek() {
                    Some('#' | '$') => {
                        self.s.scheme();
                    }
                    Some('"') => {
                        self.s.string();
                    }
                    Some(c) if c.is_ascii_digit() || c == '-' => {
                        self.simple_value();
                    }
                    Some(c) if c.is_alphabetic() => self.path(),
                    Some('\\') => {
                        self.s.bump();
                        self.s.name();
                    }
                    _ => {}
                },
            }
            args.push(Arg::Text(self.s.since(start).trim().to_owned()));
        }
        if let Some(body) = &f.body
            && f.params.len() == args.len()
            && self.depth < 8
            && let Some(m) = self.expand(body, &f.params, args)
        {
            return Ok(m);
        }
        let mut out = vec![self.skipped(format!("\\{name} (a music function)"), false, at)];
        out.extend(music);
        Ok(Music::Seq(out))
    }

    /// A function's body read with its arguments in place of its
    /// parameters, or `None` if it does not read.
    fn expand(&mut self, body: &str, params: &[String], args: Vec<Arg>) -> Option<Music> {
        let mut values = Vec::new();
        for (p, a) in params.iter().zip(args) {
            let text = match a {
                Arg::Music(m) => {
                    let var = format!("breveArg{}", letters(self.vars.len()));
                    self.vars.insert(var.clone(), Value::Music(Box::new(m)));
                    format!("\\{var}")
                }
                Arg::Text(t) => t,
            };
            values.push((p.as_str(), text));
        }
        let text = substitute(body, &values);
        let outer = std::mem::replace(&mut self.s, Scanner::new(&text));
        let skipped = self.out.skipped.len();
        self.depth += 1;
        let mut items = Vec::new();
        let result = loop {
            match self.item() {
                Ok(Some(m)) => items.push(m),
                Ok(None) => {
                    self.s.blank();
                    if self.s.done() {
                        break true;
                    }
                    break false;
                }
                Err(_) => break false,
            }
        };
        self.depth -= 1;
        self.s = outer;
        if !result {
            self.out.skipped.truncate(skipped);
            return None;
        }
        Some(Music::Seq(items))
    }

    fn context(&mut self, new: bool, at: At) -> R<Music> {
        self.s.blank();
        let kind = self.s.name();
        if kind.is_empty() {
            return Err(self.error(at, "a context's type expected"));
        }
        self.s.blank();
        let mut name = None;
        if self.s.peek() == Some('=') && self.s.peek_at(1) != Some('=') {
            self.s.bump();
            self.s.blank();
            name = Some(if self.s.peek() == Some('"') {
                self.s.string().unwrap_or_default()
            } else if matches!(self.s.peek(), Some('#' | '$')) {
                Value::Scheme(self.s.scheme()).text().unwrap_or_default()
            } else {
                self.s.name()
            });
        }
        self.s.blank();
        let mut with = Vec::new();
        if self.s.starts_with("\\with") {
            self.s.eat("\\with");
            self.s.blank();
            if self.s.peek() == Some('{') {
                with = self.with_block()?;
            } else if self.s.eat("\\") {
                let v = self.s.name();
                if let Some(Value::With(w)) = self.vars.get(&v) {
                    with = w.clone();
                }
            }
        }
        // A Lyrics context's music is not lyrics unless `\lyricsto` or
        // `\lyricmode` makes it so: `{ s1 }` there is a skip.
        let lyric = self.lyric;
        let body = self.music();
        self.lyric = lyric;
        Ok(Music::Context {
            kind,
            name,
            new,
            with,
            body: Box::new(body?),
        })
    }

    fn repeat(&mut self, at: At) -> R<Music> {
        self.s.blank();
        let kind = if self.s.peek() == Some('"') {
            self.s.string().unwrap_or_default()
        } else {
            self.s.name()
        };
        self.s.blank();
        let count = match self.s.peek() {
            Some('#') => {
                let s = self.s.scheme();
                s.trim_start_matches('#').parse().unwrap_or(2)
            }
            _ => self.s.digits().unwrap_or(2),
        };
        let body = self.music()?;
        let mut alternatives = Vec::new();
        let save = self.s.clone();
        self.s.blank();
        if self.s.eat("\\alternative") {
            self.s.blank();
            if self.s.eat("{") {
                let alt_at = self.s.at();
                loop {
                    match self.item()? {
                        Some(m) => alternatives.push(m),
                        None => {
                            self.s.blank();
                            if self.s.eat("}") {
                                break;
                            }
                            if self.s.done() {
                                return Err(self.error(alt_at, "\\alternative is not closed"));
                            }
                            self.s.bump();
                        }
                    }
                }
            }
        } else {
            self.s = save;
        }
        if self.lyric {
            // Lyrics repeated: unfolded, or sung once for a volta.
            let mut syllables = Vec::new();
            let times = if kind == "unfold" { count } else { 1 };
            for _ in 0..times {
                collect_syllables(&body, &mut syllables);
            }
            for a in &alternatives {
                collect_syllables(a, &mut syllables);
            }
            return Ok(Music::Lyrics(syllables));
        }
        Ok(Music::Repeat {
            kind,
            count: count.max(1),
            body: Box::new(body),
            alternatives,
            at,
        })
    }

    fn tempo(&mut self, at: At) -> R<Music> {
        self.s.blank();
        let mut text = None;
        match self.s.peek() {
            Some('"') => text = self.s.string(),
            Some('\\') if self.s.starts_with("\\markup") => {
                self.s.eat("\\markup");
                let mut words = Vec::new();
                self.markup_arg(&mut words);
                text = Some(join_words(&words));
            }
            Some('\\') => {
                let save = self.s.clone();
                self.s.bump();
                let v = self.s.name();
                match self.vars.get(&v) {
                    Some(Value::Text(t)) => text = Some(t.clone()),
                    _ => self.s = save,
                }
            }
            Some('#') => text = Value::Scheme(self.s.scheme()).text(),
            _ => {}
        }
        self.s.blank();
        let save = self.s.clone();
        let mut unit = None;
        let mut bpm = None;
        if let Some(d) = self.duration() {
            self.s.blank();
            if self.s.eat("=") {
                self.s.blank();
                bpm = self.s.digits();
                if self.s.eat("-") || self.s.eat(" - ") {
                    self.s.blank();
                    self.s.digits();
                }
                unit = Some(d);
            } else {
                self.s = save;
            }
        } else {
            self.s = save;
        }
        Ok(Music::Cmd(Cmd::Tempo { text, unit, bpm }, at))
    }

    fn fraction(&mut self) -> Option<(u32, u32)> {
        let save = self.s.clone();
        let a = self.s.digits();
        if let Some(a) = a
            && self.s.eat("/")
            && let Some(b) = self.s.digits()
        {
            return Some((a, b));
        }
        self.s = save;
        None
    }

    /// A grob or property path: `Staff.NoteHead.color`, or old `#'prop`
    /// parts after it.
    fn path(&mut self) {
        self.s.blank();
        self.path_text();
        loop {
            let save = self.s.clone();
            self.s.blank();
            if self.s.peek() == Some('#') && self.s.peek_at(1) == Some('\'') {
                self.s.scheme();
            } else {
                self.s = save;
                return;
            }
        }
    }

    fn path_text(&mut self) -> String {
        let mut out = String::new();
        loop {
            let part = self.s.name();
            out.push_str(&part);
            if part.is_empty() || self.s.peek() != Some('.') {
                return out;
            }
            self.s.bump();
            out.push('.');
        }
    }

    fn override_args(&mut self) {
        self.path();
        self.s.blank();
        if self.s.eat("=") {
            self.s.blank();
            self.simple_value();
        } else if matches!(self.s.peek(), Some('#' | '$')) {
            self.s.scheme();
        }
    }

    fn set_args(&mut self) -> (String, String, Value) {
        self.s.blank();
        let path = self.path_text();
        let (context, property) = match path.rsplit_once('.') {
            Some((c, p)) => (c.to_owned(), p.to_owned()),
            None => (String::new(), path),
        };
        self.s.blank();
        let value = if self.s.eat("=") {
            self.s.blank();
            self.simple_value()
        } else {
            Value::Other
        };
        (context, property, value)
    }

    fn tweak_args(&mut self) {
        self.s.blank();
        if matches!(self.s.peek(), Some('#' | '$')) {
            self.s.scheme();
        } else {
            self.path_text();
        }
        self.s.blank();
        self.simple_value();
    }

    // ---- markup ----

    /// One markup argument's words: `{ … }`, a string, a word, or a
    /// markup command with its arguments.
    fn markup_arg(&mut self, out: &mut Vec<String>) {
        self.s.blank();
        match self.s.peek() {
            Some('{') => {
                self.s.bump();
                loop {
                    self.s.blank();
                    match self.s.peek() {
                        None => return,
                        Some('}') => {
                            self.s.bump();
                            return;
                        }
                        _ => {
                            let before = self.s.at();
                            self.markup_arg(out);
                            if self.s.at() == before {
                                self.s.bump();
                            }
                        }
                    }
                }
            }
            Some('"') => {
                if let Some(t) = self.s.string() {
                    out.push(t);
                }
            }
            Some('#' | '$') => {
                let t = self.s.scheme();
                if let Some(text) = Value::Scheme(t).text() {
                    out.push(text);
                }
            }
            Some('\\') => {
                self.s.bump();
                let name = self.s.name();
                if let Some(Value::Text(t)) = self.vars.get(&name) {
                    out.push(t.clone());
                    return;
                }
                let mut schemes = 0;
                loop {
                    self.s.blank();
                    if matches!(self.s.peek(), Some('#' | '$')) {
                        self.s.scheme();
                        schemes += 1;
                    } else {
                        break;
                    }
                }
                let _ = schemes;
                if MARKUP_NO_ARG.contains(&name.as_str()) {
                    if matches!(name.as_str(), "note" | "rest") && self.s.peek() == Some('{') {
                        self.s.skip_block();
                        self.s.blank();
                        if self.s.peek() == Some('#') {
                            self.s.scheme();
                        }
                    }
                    return;
                }
                if MARKUP_TWO_ARGS.contains(&name.as_str()) {
                    self.markup_arg(out);
                }
                self.markup_arg(out);
            }
            Some(c) if c != '}' => {
                let mut w = String::new();
                while let Some(c) = self.s.peek() {
                    if c.is_whitespace() || matches!(c, '{' | '}' | '\\' | '"' | '#') {
                        break;
                    }
                    w.push(c);
                    self.s.bump();
                }
                if !w.is_empty() {
                    out.push(w);
                }
            }
            _ => {}
        }
    }

    // ---- lyrics ----

    fn lyric_item(&mut self) -> R<Option<Music>> {
        let at = self.s.at();
        let Some(c) = self.s.peek() else {
            return Ok(None);
        };
        match c {
            '}' => Ok(None),
            '>' if self.s.peek_at(1) == Some('>') => Ok(None),
            '{' => {
                self.s.bump();
                let items = self.sequence(at, "}")?;
                let mut syllables = Vec::new();
                for m in &items {
                    collect_syllables(m, &mut syllables);
                }
                Ok(Some(Music::Lyrics(syllables)))
            }
            '<' if self.s.peek_at(1) == Some('<') => {
                self.s.bump();
                self.s.bump();
                Ok(Some(self.simultaneous(at, ">>")?))
            }
            '\\' if self.s.peek_at(1) == Some('\\') => Ok(None),
            '\\' => {
                let save = self.s.clone();
                self.s.bump();
                let name = self.s.name();
                match name.as_str() {
                    "skip" => {
                        self.s.blank();
                        let dur = self.duration();
                        Ok(Some(Music::Lyrics(vec![Syllable::Skip(dur)])))
                    }
                    "markup" => {
                        let mut words = Vec::new();
                        self.markup_arg(&mut words);
                        let dur = self.duration();
                        Ok(Some(Music::Lyrics(vec![Syllable::Word {
                            text: join_words(&words),
                            dur,
                        }])))
                    }
                    "set" | "unset" | "override" | "revert" | "once" | "tweak" | "repeat"
                    | "new" | "context" | "lyricmode" | "lyrics" | "lyricsto" | "addlyrics"
                    | "times" | "tuplet" | "tag" | "keepWithTag" | "removeWithTag" => {
                        self.s = save;
                        let lyric = std::mem::replace(&mut self.lyric, false);
                        let m = if matches!(
                            name.as_str(),
                            "set" | "unset" | "override" | "revert" | "once" | "tweak"
                        ) {
                            self.command(at)
                                .map(|m| m.unwrap_or(Music::Seq(Vec::new())))
                        } else {
                            self.lyric = true;
                            self.command(at)
                                .map(|m| m.unwrap_or(Music::Seq(Vec::new())))
                        };
                        self.lyric = lyric;
                        Ok(Some(m?))
                    }
                    _ => match self.vars.get(&name).cloned() {
                        Some(Value::Music(m)) => Ok(Some(*m)),
                        Some(Value::Text(t)) => Ok(Some(Music::Lyrics(vec![Syllable::Word {
                            text: t,
                            dur: None,
                        }]))),
                        _ => {
                            self.skip(format!("\\{name} in lyrics"), true);
                            Ok(Some(Music::Lyrics(Vec::new())))
                        }
                    },
                }
            }
            '#' | '$' => {
                self.s.scheme();
                self.skip("Scheme in lyrics", true);
                Ok(Some(Music::Lyrics(Vec::new())))
            }
            '"' => {
                let text = self.s.string().unwrap_or_default();
                let dur = self.duration();
                Ok(Some(Music::Lyrics(vec![Syllable::Word { text, dur }])))
            }
            '|' => {
                self.s.bump();
                Ok(Some(Music::Lyrics(Vec::new())))
            }
            c if c.is_ascii_digit() => {
                // A duration alone: the last syllable's, already read.
                self.duration();
                Ok(Some(Music::Lyrics(Vec::new())))
            }
            _ => {
                let mut w = String::new();
                while let Some(c) = self.s.peek() {
                    if c.is_whitespace() || c.is_ascii_digit() || matches!(c, '{' | '}') {
                        break;
                    }
                    w.push(c);
                    self.s.bump();
                }
                let dur = self.duration();
                let s = match w.as_str() {
                    "--" => Syllable::Hyphen,
                    "__" => Syllable::Extender,
                    "_" => Syllable::Skip(dur),
                    _ => Syllable::Word {
                        text: w.replace('_', " "),
                        dur,
                    },
                };
                Ok(Some(Music::Lyrics(vec![s])))
            }
        }
    }
}

/// Markup commands that take only Scheme arguments.
const MARKUP_NO_ARG: &[&str] = &[
    "hspace",
    "vspace",
    "char",
    "musicglyph",
    "fromproperty",
    "null",
    "strut",
    "doubleflat",
    "flat",
    "natural",
    "sharp",
    "doublesharp",
    "semiflat",
    "semisharp",
    "sesquiflat",
    "sesquisharp",
    "draw-line",
    "draw-hline",
    "draw-circle",
    "draw-dashed-line",
    "draw-dotted-line",
    "note",
    "note-by-number",
    "rest",
    "rest-by-number",
    "fermata",
    "eyeglasses",
    "arrow-head",
    "beam",
    "epsfile",
    "filled-box",
    "triangle",
    "verbatim-file",
    "page-ref",
    "fret-diagram",
    "fret-diagram-terse",
    "harp-pedal",
    "woodwind-diagram",
    "segno",
    "coda",
    "varcoda",
    "maintainer",
    "footer",
    "score",
];

const MARKUP_TWO_ARGS: &[&str] = &["combine", "overlay", "put-adjacent"];

fn join_words(words: &[String]) -> String {
    words
        .iter()
        .flat_map(|w| w.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
}

fn brief(text: &str) -> String {
    let t: String = text.chars().take(32).collect();
    if text.chars().count() > 32 {
        format!("{t}…")
    } else {
        t
    }
}

fn posts_value(post: Vec<Post>, at: At) -> Value {
    Value::Music(Box::new(Music::Event(Event {
        kind: EventKind::Skip,
        dur: Dur {
            factor: Fraction::ZERO,
            ..Dur::QUARTER
        },
        post,
        at,
    })))
}

/// The argument predicates of a `define-music-function`, from its Scheme.
/// A function from its definition: `(define-music-function (parser
/// location a b) (pred? pred?) body)`, or since 2.20 without `parser
/// location`.
fn function_of(scheme: &str) -> Function {
    let mut lists = Vec::new();
    let chars: Vec<char> = scheme.chars().collect();
    let mut depth = 0;
    let mut start = None;
    let mut after = chars.len();
    for (i, c) in chars.iter().enumerate() {
        match c {
            '(' => {
                depth += 1;
                if depth == 2 {
                    start = Some(i + 1);
                }
            }
            ')' => {
                if depth == 2
                    && let Some(s) = start.take()
                {
                    lists.push(chars[s..i].iter().collect::<String>());
                    if lists.len() == 2 {
                        after = i + 1;
                        break;
                    }
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    let params = lists.first().map_or(Vec::new(), |p| {
        p.split_whitespace()
            .filter(|p| !matches!(*p, "parser" | "location"))
            .map(str::to_owned)
            .collect()
    });
    let preds = lists.get(1).map_or(Vec::new(), |p| {
        p.split_whitespace()
            // `(ly:music? (make-music …))`: an optional argument's default.
            .map(|p| p.trim_matches(|c| c == '(' || c == ')').to_owned())
            .filter(|p| p.ends_with('?'))
            .collect()
    });
    let rest: String = chars[after..].iter().collect();
    let rest = rest.trim();
    let body = rest
        .strip_prefix("#{")
        .and_then(|r| r.trim_end().strip_suffix(')'))
        .and_then(|r| r.trim_end().strip_suffix("#}"))
        .map(str::to_owned);
    Function {
        params,
        preds,
        body,
    }
}

/// An argument of a function call: music, or what was written.
enum Arg {
    Music(Music),
    Text(String),
}

/// `body` with each `$name`, `#$name` and `#name` of a parameter replaced.
fn substitute(body: &str, values: &[(&str, String)]) -> String {
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '#' || c == '$' {
            let mut j = i + 1;
            let hash = c == '#';
            if hash && chars.get(j) == Some(&'$') {
                j += 1;
            }
            let end = (j..chars.len())
                .find(|&k| {
                    !(chars[k].is_alphanumeric() || matches!(chars[k], '-' | '_' | '?' | '!'))
                })
                .unwrap_or(chars.len());
            let word: String = chars[j..end].iter().collect();
            if let Some((_, v)) = values.iter().find(|(p, _)| *p == word) {
                if hash && v.starts_with('"') {
                    out.push('#');
                }
                out.push_str(v);
                i = end;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `0` as `a`, `25` as `z`, `26` as `ba`: a number in a variable's name.
fn letters(n: usize) -> String {
    let mut n = n;
    let mut out = Vec::new();
    loop {
        out.push((b'a' + (n % 26) as u8) as char);
        n /= 26;
        if n == 0 {
            break;
        }
    }
    out.iter().rev().collect()
}

/// The symbols of `#'midi` or `#'(a b)`.
fn symbols(scheme: &str) -> Vec<String> {
    scheme
        .trim_start_matches(['#', '$', '\''])
        .trim_matches(['(', ')'])
        .split_whitespace()
        .map(|s| s.trim_matches(['\'', '"']).to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

fn scheme_pair(s: &str) -> Option<Fraction> {
    let inner = s.trim_start_matches(['#', '\'']).trim_matches(['(', ')']);
    let (a, b) = inner.split_once('.')?;
    let n: i64 = a.trim().parse().ok()?;
    let d: i64 = b.trim().parse().ok()?;
    (d != 0).then(|| Fraction::new(n, d))
}

/// The syllables of lyric music, in order.
pub(crate) fn collect_syllables(m: &Music, out: &mut Vec<Syllable>) {
    match m {
        Music::Lyrics(s) => out.extend(s.iter().cloned()),
        Music::Seq(items) => {
            for i in items {
                collect_syllables(i, out);
            }
        }
        Music::Context { body, .. } => collect_syllables(body, out),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Parsed {
        let none = |_: &str| None;
        let mut p = Parser::new(text, &none);
        p.file().unwrap_or_else(|e| panic!("{e:?}"));
        p.out
    }

    fn events(m: &Music, out: &mut Vec<Event>) {
        match m {
            Music::Event(e) => out.push(e.clone()),
            Music::Seq(v) | Music::Sim { parts: v, .. } => v.iter().for_each(|x| events(x, out)),
            Music::Relative { body, .. }
            | Music::Context { body, .. }
            | Music::Tuplet { body, .. }
            | Music::Grace { body, .. }
            | Music::Transpose { body, .. } => events(body, out),
            _ => {}
        }
    }

    fn all_events(p: &Parsed) -> Vec<Event> {
        let mut out = Vec::new();
        for s in &p.scores {
            events(&s.music, &mut out);
        }
        out
    }

    #[test]
    fn durations_carry_over_and_dots_and_factors_read() {
        let p = parse("{ c4 d e8. f16 g2*3/4 r R1*2 }");
        let lens: Vec<Fraction> = all_events(&p).iter().map(|e| e.dur.length()).collect();
        assert_eq!(
            lens,
            [
                Fraction::new(1, 4),
                Fraction::new(1, 4),
                Fraction::new(3, 16),
                Fraction::new(1, 16),
                Fraction::new(3, 8),
                Fraction::new(3, 8),
                Fraction::new(2, 1),
            ]
        );
    }

    #[test]
    fn variables_are_expanded_where_used() {
        let p = parse("melody = { c'4 d' }\n\\score { \\new Staff \\melody }");
        assert_eq!(p.scores.len(), 1);
        assert_eq!(all_events(&p).len(), 2);
    }

    #[test]
    fn posts_are_read() {
        let p =
            parse("{ c4-.\\p( d-> ^\"dolce\" e\\< f\\!) g~ g:16 a^\\markup { \\italic espr. } }");
        let posts: Vec<Vec<Post>> = all_events(&p).into_iter().map(|e| e.post).collect();
        assert!(posts[0].contains(&Post::Mark("staccato".into(), None)));
        assert!(posts[0].contains(&Post::Dynamic("p".into(), None)));
        assert!(posts[1].contains(&Post::Text("dolce".into(), Some(Placement::Above))));
        assert!(posts[2].contains(&Post::Hairpin(Hairpin::Cresc, None)));
        assert!(posts[4].contains(&Post::Tie));
        assert!(posts[5].contains(&Post::Tremolo(Some(16))));
        assert!(posts[6].contains(&Post::Text("espr.".into(), Some(Placement::Above))));
    }

    #[test]
    fn layout_is_read_past() {
        let p = parse(
            "\\paper { line-width = 18\\cm }\n#(set-global-staff-size 19)\n{ \\override Beam.damping = #2 \\once \\override TextScript #'padding = #3 \\shape #'((0 . 1)) Slur c4 \\stemUp d \\set Staff.instrumentName = #\"Vn\" e }",
        );
        assert_eq!(all_events(&p).len(), 3);
    }

    #[test]
    fn a_music_function_keeps_its_music() {
        let p = parse(
            "hl = #(define-music-function (parser location c m) (number? ly:music?) #{ $m #})\n{ \\hl #2 { c4 d } e }",
        );
        assert_eq!(all_events(&p).len(), 3);
    }

    #[test]
    fn english_note_names_after_an_include() {
        let p = parse("\\include \"english.ly\"\n{ bf4 fs }");
        let e = all_events(&p);
        assert!(
            matches!(e[0].kind, EventKind::Note { pitch, .. } if pitch.step == 6 && pitch.alter == -1)
        );
    }

    #[test]
    fn lyrics_split_into_syllables() {
        let p = parse("{ c4 d e } \\addlyrics { Hel -- lo __ _ world4 }");
        let Music::AddLyrics { verses, .. } = &p.scores[0].music else {
            panic!("{:?}", p.scores[0].music);
        };
        let mut s = Vec::new();
        collect_syllables(&verses[0], &mut s);
        assert_eq!(s.len(), 6);
        assert_eq!(s[1], Syllable::Hyphen);
        assert_eq!(s[3], Syllable::Extender);
        assert!(matches!(&s[5], Syllable::Word { text, dur: Some(_) } if text == "world"));
    }

    #[test]
    fn unclosed_music_is_an_error_with_its_place() {
        let none = |_: &str| None;
        let mut p = Parser::new("\\score {\n  { c4 d", &none);
        let e = p.file().unwrap_err();
        assert_eq!((e.line, e.col), (2, 3));
    }

    #[test]
    fn the_parts_of_a_music_function() {
        let f = function_of("#(define-music-function (parser location n m) (number? ly:music?) m)");
        assert_eq!(f.params, ["n", "m"]);
        assert_eq!(f.preds, ["number?", "ly:music?"]);
        assert_eq!(f.body, None);
        let f =
            function_of("#(define-music-function (name music) (string? ly:music?) #{ $music #})");
        assert_eq!(f.params, ["name", "music"]);
        assert_eq!(f.body.as_deref(), Some(" $music "));
    }

    #[test]
    fn a_function_with_a_lilypond_body_is_expanded() {
        let none = |_: &str| None;
        let text = r#"
named = #(define-music-function (parser location name music) (string? ly:music?) #{
  \new Staff { \set Staff.instrumentName = #$name $music }
#})
both = #(define-music-function (parser location a b) (ly:music? ly:music?)
  #{ \tag #'print $a \tag #'midi $b #})
\score { \removeWithTag #'midi \named "Flute" { \both { c'4 } { d'4 } } }
"#;
        let mut p = Parser::new(text, &none);
        p.file().unwrap();
        let shown = format!("{:?}", p.out.scores[0].music);
        assert!(shown.contains("kind: \"Staff\""), "{shown}");
        assert!(shown.contains("Scheme(\"#\\\"Flute\\\"\")"), "{shown}");
        assert!(
            shown.contains("TagFilter { keep: false, tags: [\"midi\"]"),
            "{shown}"
        );
        assert!(shown.contains("Tagged { tags: [\"print\"]"), "{shown}");
        assert!(!shown.contains("a music function"), "{shown}");
    }

    #[test]
    fn substitution_replaces_whole_parameter_names() {
        let values = [("music", "\\x".to_owned()), ("name", "\"A\"".to_owned())];
        assert_eq!(
            substitute("$music $musicA #$name #name", &values),
            "\\x $musicA #\"A\" #\"A\""
        );
    }
}
