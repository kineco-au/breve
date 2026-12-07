//! Classifies a line by its first word and parses header, bar and label syntax.

use super::cursor::Cursor;
use super::syntax::{Label, Line, ParsedLine};
use super::words::LINE_TYPES;
use super::{ErrorKind, ParseError, beat, note};
use crate::model::extension::is_ext_word_char;
use crate::model::{
    BarForm, Barline, Clef, Exit, ExtArg, ExtValue, Extension, Fraction, GroupLevel, Interval,
    Jump, JumpLabel, JumpTarget, Key, Lyric, Meter, is_ext_name,
};
use std::ops::RangeInclusive;

/// `Ok(None)` for a blank or comment-only line.
pub(crate) fn parse_line(raw: &str, line: usize) -> Result<Option<ParsedLine>, ParseError> {
    let mut c = Cursor::new(strip_comment(raw), line);
    c.skip_ws();
    if c.at_end() {
        return Ok(None);
    }
    let start = c.save();
    let first = c.take_while(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    let content = match first.as_str() {
        "breve" => {
            space(&mut c)?;
            let major = c.number::<u32>("a version such as 0.1")?;
            if !c.eat('.') {
                return Err(c.expected("a version such as 0.1"));
            }
            let minor = c.number::<u32>("a version such as 0.1")?;
            c.finish()?;
            Line::Version(format!("{major}.{minor}"))
        }
        "title" => {
            space(&mut c)?;
            let s = string(&mut c)?;
            c.finish()?;
            Line::Title(s)
        }
        "composer" => {
            space(&mut c)?;
            let s = string(&mut c)?;
            c.finish()?;
            Line::Composer(s)
        }
        "instrument" => instrument(&mut c)?,
        "perc" => {
            space(&mut c)?;
            let mut staff = name(&mut c)?;
            if c.eat('.') {
                staff = format!("{staff}.{}", name(&mut c)?);
            }
            let mut sounds = Vec::new();
            while c.skip_ws() && !c.at_end() {
                let col = c.col();
                let (place, sound) = place_sound(&mut c)?;
                sounds.push((place, sound, col));
            }
            if sounds.is_empty() {
                return Err(c.expected("a sound such as B5x=splash"));
            }
            Line::Perc { staff, sounds }
        }
        "group" | "subgroup" => {
            let level = if first == "group" {
                GroupLevel::Group
            } else {
                GroupLevel::Subgroup
            };
            let mut names = Vec::new();
            while c.skip_ws() && !c.at_end() {
                let col = c.col();
                names.push((name(&mut c)?, col));
            }
            if names.is_empty() {
                return Err(c.expected("the instruments to join"));
            }
            Line::Group { level, names }
        }
        "ext" => ext(&mut c)?,
        "movement" => {
            space(&mut c)?;
            let number = c.number::<u32>("a movement number")?;
            let title = if c.skip_ws() && c.peek() == Some('"') {
                Some(string(&mut c)?)
            } else {
                None
            };
            c.finish()?;
            Line::Movement { number, title }
        }
        "bar" => bar(&mut c)?,
        "tempo" | "chords" => {
            c.skip_ws();
            if !c.eat(':') {
                return Err(c.expected("':'"));
            }
            if first == "tempo" {
                Line::Tempo(beat::tempo(&mut c)?)
            } else {
                Line::Chords(beat::chords(&mut c)?)
            }
        }
        _ if !c
            .peek_at_start(start)
            .is_some_and(|ch| ch.is_ascii_uppercase()) =>
        {
            c.restore(start);
            let word = c.rest_of_token();
            let word = word.trim_end_matches(':');
            return Err(c.error_at(start + 1, ErrorKind::unknown("line type", word, LINE_TYPES)));
        }
        _ => {
            c.restore(start);
            let (label, kind) = label(&mut c)?;
            match kind {
                LabelKind::Dyn => Line::Dyn {
                    label,
                    groups: beat::dyn_line(&mut c)?,
                },
                LabelKind::Lyrics(verse) => Line::Lyrics {
                    label,
                    verse,
                    syllables: lyrics(&mut c)?,
                },
                LabelKind::Notes => Line::Notes {
                    label,
                    items: note::items(&mut c)?,
                },
            }
        }
    };
    Ok(Some(ParsedLine { line, content }))
}

/// Cuts a `%` comment, ignoring `%` inside quoted text.
fn strip_comment(raw: &str) -> &str {
    let mut in_string = false;
    let mut escaped = false;
    for (i, ch) in raw.char_indices() {
        match ch {
            _ if escaped => escaped = false,
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            '%' if !in_string => return &raw[..i],
            _ => {}
        }
    }
    raw
}

fn space(c: &mut Cursor) -> Result<(), ParseError> {
    if c.skip_ws() {
        Ok(())
    } else {
        Err(c.expected("a space"))
    }
}

/// A quoted string with `\"` and `\\` escapes.
/// An `ext` line on its own, as a MusicXML file carries it (story 023).
pub(crate) fn ext_line(raw: &str) -> Option<Extension> {
    match parse_line(raw, 1).ok()??.content {
        Line::Ext { ext, .. } => Some(ext),
        _ => None,
    }
}

pub(crate) fn string(c: &mut Cursor) -> Result<String, ParseError> {
    if !c.eat('"') {
        return Err(c.expected("quoted text"));
    }
    let mut out = String::new();
    loop {
        match c.bump() {
            None => return Err(c.expected("a closing '\"'")),
            Some('"') => return Ok(out),
            Some('\\') => match c.bump() {
                Some(ch @ ('"' | '\\')) => out.push(ch),
                _ => return Err(c.expected("\\\" or \\\\")),
            },
            Some(ch) => out.push(ch),
        }
    }
}

/// `[A-Z][A-Za-z0-9_]*`: a capital first, so no name is a keyword.
/// `B5x=splash`: a percussion place and the sound it adds.
pub(crate) fn place_sound(
    c: &mut Cursor,
) -> Result<(crate::model::Place, crate::model::Sound), ParseError> {
    let col = c.col();
    let place = c.take_while(|ch| ch.is_ascii_alphanumeric());
    let place = place.parse::<crate::model::Place>().map_err(|_| {
        c.error_at(
            col,
            ErrorKind::Expected {
                expected: "a place such as B5x",
                found: place.clone(),
            },
        )
    })?;
    if !c.eat('=') {
        return Err(c.expected("'=' and a sound"));
    }
    let at = c.col();
    let word = c.take_while(|ch| ch.is_ascii_alphanumeric() || ch == '-');
    let sound = word.parse::<crate::model::Sound>().map_err(|_| {
        c.error_at(
            at,
            ErrorKind::unknown("sound", &word, crate::model::Sound::NAMES),
        )
    })?;
    Ok((place, sound))
}

pub(crate) fn name(c: &mut Cursor) -> Result<String, ParseError> {
    if !c.peek().is_some_and(|ch| ch.is_ascii_uppercase()) {
        return Err(c.expected("a name starting with a capital letter"));
    }
    Ok(c.take_while(|ch| ch.is_ascii_alphanumeric() || ch == '_'))
}

/// The rest of a space-separated token, with its column.
fn token(c: &mut Cursor) -> (String, usize) {
    let col = c.col();
    (c.take_while(|ch| !matches!(ch, ' ' | '\t')), col)
}

fn unknown(
    c: &Cursor,
    col: usize,
    what: &'static str,
    word: &str,
    valid: &'static [&'static str],
) -> ParseError {
    c.error_at(col, ErrorKind::unknown(what, word, valid))
}

fn ext_name(c: &mut Cursor, what: &'static str) -> Result<String, ParseError> {
    space(c)?;
    let col = c.col();
    let word = c.take_while(|ch| !matches!(ch, ' ' | '\t'));
    if is_ext_name(&word) {
        Ok(word)
    } else {
        Err(c.error_at(
            col,
            ErrorKind::Expected {
                expected: what,
                found: word,
            },
        ))
    }
}

fn ext_word(c: &mut Cursor) -> Result<String, ParseError> {
    let word = c.take_while(is_ext_word_char);
    if word.is_empty() {
        return Err(c.expected("a word, quoted text or name=value"));
    }
    Ok(word)
}

/// `ext midi program Vn=41 Pf=1` (section 4).
fn ext(c: &mut Cursor) -> Result<Line, ParseError> {
    let namespace = ext_name(c, "a namespace such as midi")?;
    let key = ext_name(c, "a key such as program")?;
    let mut args = Vec::new();
    let mut cols = Vec::new();
    while c.skip_ws() && !c.at_end() {
        cols.push(c.col());
        let arg = if c.peek() == Some('"') {
            ExtArg::Text(string(c)?)
        } else {
            let word = ext_word(c)?;
            if c.eat('=') {
                let value = if c.peek() == Some('"') {
                    ExtValue::Text(string(c)?)
                } else {
                    ExtValue::Word(ext_word(c)?)
                };
                ExtArg::Pair { name: word, value }
            } else {
                ExtArg::Word(word)
            }
        };
        if !c.at_end() && !matches!(c.peek(), Some(' ' | '\t')) {
            return Err(c.error_at(c.col(), ErrorKind::NotSeparated));
        }
        args.push(arg);
    }
    Ok(Line::Ext {
        ext: Extension {
            namespace,
            key,
            args,
        },
        cols,
    })
}

fn instrument(c: &mut Cursor) -> Result<Line, ParseError> {
    space(c)?;
    let short = name(c)?;
    let mut full = None;
    let mut abbr = None;
    let mut parts: Option<(Vec<String>, usize)> = None;
    let mut clefs: Option<(Vec<Clef>, usize)> = None;
    let mut sounds = None;
    while c.skip_ws() && !c.at_end() {
        if c.peek() == Some('"') {
            let col = c.col();
            let old = string(c)?;
            return Err(c.error_at(col, ErrorKind::PositionalName(old)));
        }
        if c.starts_with("name=") || c.starts_with("abbr=") {
            let is_name = c.starts_with("name=");
            for _ in 0..5 {
                c.bump();
            }
            let text = string(c)?;
            if is_name {
                full = Some(text);
            } else {
                abbr = Some(text);
            }
            continue;
        }
        let (attr, col) = token(c);
        if let Some(list) = attr.strip_prefix("clef=") {
            let mut at = col + 5;
            let mut found = Vec::new();
            for word in list.split(',') {
                found.push(
                    word.parse::<Clef>()
                        .map_err(|_| unknown(c, at, "clef", word, Clef::NAMES))?,
                );
                at += word.chars().count() + 1;
            }
            clefs = Some((found, col));
        } else if let Some(interval) = attr.strip_prefix("sounds=") {
            sounds = Some(interval.parse::<Interval>().map_err(|_| {
                c.error_at(
                    col + 7,
                    ErrorKind::Expected {
                        expected: "an interval such as -M2, -P5 or +P8",
                        found: interval.to_owned(),
                    },
                )
            })?);
        } else if let Some(list) = attr.strip_prefix("staves=") {
            let mut at = col + 7;
            let mut found = Vec::new();
            for part in list.split(',') {
                let mut pc = Cursor::new(part, 0);
                if !(name(&mut pc).is_ok() && pc.at_end()) {
                    return Err(c.error_at(
                        at,
                        ErrorKind::Expected {
                            expected: "a staff name",
                            found: part.to_owned(),
                        },
                    ));
                }
                found.push(part.to_owned());
                at += part.chars().count() + 1;
            }
            parts = Some((found, col));
        } else {
            return Err(c.error_at(
                col,
                ErrorKind::Expected {
                    expected: "name=, abbr=, clef=, staves= or sounds=",
                    found: attr,
                },
            ));
        }
    }
    let names: Vec<Option<String>> = match &parts {
        Some((p, _)) => p.iter().cloned().map(Some).collect(),
        None => vec![None],
    };
    let staves = match clefs {
        None => names.into_iter().map(|n| (n, None)).collect(),
        Some((clefs, _)) if clefs.len() == names.len() => names
            .into_iter()
            .zip(clefs)
            .map(|(n, clef)| (n, Some(clef)))
            .collect(),
        Some((clefs, col)) => {
            return Err(c.error_at(
                col,
                ErrorKind::ClefCount {
                    staves: names.len(),
                    clefs: clefs.len(),
                },
            ));
        }
    };
    c.finish()?;
    Ok(Line::Instrument {
        short,
        name: full,
        abbr,
        staves,
        sounds,
    })
}

fn bar(c: &mut Cursor) -> Result<Line, ParseError> {
    space(c)?;
    let number = c.number::<u32>("a bar number")?;
    let (mut key, mut meter, mut len) = (None, None, None);
    let mut form = BarForm::default();
    let mut repeat_end = None;
    let mut repeats = None;
    let mut goto: Option<(JumpTarget, usize)> = None;
    let (mut then, mut retake) = (None, None);
    while c.skip_ws() && !c.at_end() {
        let (attr, col) = token(c);
        let (name, value) = attr.split_once('=').unwrap_or((attr.as_str(), ""));
        let at = col + name.chars().count() + 1;
        let word =
            |valid: &'static [&'static str], what: &'static str| -> Result<usize, ParseError> {
                valid
                    .iter()
                    .position(|w| *w == value)
                    .ok_or_else(|| unknown(c, at, what, value, valid))
            };
        if let Some(v) = attr.strip_prefix("key=") {
            key = Some(
                v.parse::<Key>()
                    .map_err(|_| unknown(c, col + 4, "key", v, Key::COMMON))?,
            );
        } else if let Some(v) = attr.strip_prefix("meter=") {
            meter = Some(
                v.parse::<Meter>()
                    .map_err(|_| unknown(c, col + 6, "meter", v, &[]))?,
            );
        } else if let Some(v) = attr.strip_prefix("len=") {
            len = Some(
                v.parse::<Fraction>()
                    .map_err(|_| unknown(c, col + 4, "length", v, &[]))?,
            );
        } else if name == "repeat" {
            match word(&["start", "end", "start-end"], "repeat")? {
                0 => form.repeat_start = true,
                1 => repeat_end = Some(col),
                _ => {
                    form.repeat_start = true;
                    repeat_end = Some(col);
                }
            }
        } else if name == "repeats" {
            match value.parse::<u32>() {
                Ok(n) if n >= 3 => repeats = Some((n, col)),
                _ => {
                    return Err(c.error_at(
                        at,
                        ErrorKind::Expected {
                            expected: "a count of 3 or more (two plays is repeat=end)",
                            found: value.to_owned(),
                        },
                    ));
                }
            }
        } else if name == "passes" {
            form.passes = passes(value).ok_or_else(|| {
                c.error_at(
                    at,
                    ErrorKind::Expected {
                        expected: "passes such as 1-4, 5 or 1,3, in order",
                        found: value.to_owned(),
                    },
                )
            })?;
        } else if name == "barline" {
            form.barline = Some(Barline::ALL[word(Barline::NAMES, "barline")?]);
        } else if name == "label" {
            form.label = Some(JumpLabel::ALL[word(JumpLabel::NAMES, "label")?]);
        } else if name == "exit" {
            form.exit = Some(Exit::ALL[word(Exit::NAMES, "exit")?]);
        } else if name == "goto" {
            goto = Some((
                JumpTarget::ALL[word(JumpTarget::NAMES, "jump target")?],
                col,
            ));
        } else if name == "then" {
            then = Some((Exit::ALL[word(Exit::NAMES, "exit")?], col));
        } else if name == "retake" {
            word(&["yes"], "retake")?;
            retake = Some(col);
        } else if name == "rehearsal" {
            if value.is_empty() || !value.chars().all(|ch| ch.is_ascii_alphanumeric()) {
                return Err(c.error_at(
                    at,
                    ErrorKind::Expected {
                        expected: "a rehearsal mark of letters and digits",
                        found: value.to_owned(),
                    },
                ));
            }
            form.rehearsal = Some(value.to_owned());
        } else {
            return Err(c.error_at(
                col,
                ErrorKind::Expected {
                    expected: "key=, meter=, len=, repeat=, repeats=, passes=, barline=, label=, exit=, goto=, then=, retake= or rehearsal=",
                    found: attr,
                },
            ));
        }
    }
    form.repeat_end = match (repeat_end, repeats) {
        (Some(_), Some((_, col))) => {
            return Err(c.error_at(
                col,
                ErrorKind::BarConflict("repeats= stands for repeat=end: write one or the other"),
            ));
        }
        (Some(_), None) => Some(2),
        (None, Some((n, _))) => Some(n),
        (None, None) => None,
    };
    match goto {
        Some((target, _)) => {
            form.jump = Some(Jump {
                target,
                then: then.map(|(e, _)| e),
                retake: retake.is_some(),
            });
        }
        None => {
            if let Some(col) = then.map(|(_, col)| col).or(retake) {
                return Err(c.error_at(
                    col,
                    ErrorKind::BarConflict("then= and retake= go with goto="),
                ));
            }
        }
    }
    c.finish()?;
    Ok(Line::Bar {
        number,
        key,
        meter,
        len,
        form,
    })
}

/// `1-4`, `5`, `1,3`: ascending, from 1, without overlap.
fn passes(value: &str) -> Option<Vec<RangeInclusive<u32>>> {
    let mut out: Vec<RangeInclusive<u32>> = Vec::new();
    for part in value.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
        if a == 0 || b < a || out.last().is_some_and(|r| *r.end() >= a) {
            return None;
        }
        out.push(a..=b);
    }
    Some(out)
}

/// What follows a staff label: notes, or the voice's `dyn:` or `lyrics N:` line.
#[derive(Debug, PartialEq)]
enum LabelKind {
    Notes,
    Dyn,
    Lyrics(u8),
}

/// A lyrics line's syllables (section 6).
fn lyrics(c: &mut Cursor) -> Result<Vec<(Lyric, usize)>, ParseError> {
    let mut out = Vec::new();
    while c.skip_ws() && !c.at_end() {
        let col = c.col();
        let lyric = if c.peek() == Some('"') {
            let text = string(c)?;
            let joined = c.eat('-');
            if !(c.at_end() || c.peek().is_some_and(|ch| matches!(ch, ' ' | '\t'))) {
                return Err(c.expected("a space after the syllable"));
            }
            Lyric::Syllable { text, joined }
        } else {
            let (word, _) = token(c);
            match word.as_str() {
                "_" => Lyric::Hold,
                w if w == "-" || w.contains('"') => {
                    return Err(c.error_at(
                        col,
                        ErrorKind::Expected {
                            expected: "a syllable, _, or quoted text",
                            found: word,
                        },
                    ));
                }
                w => match w.strip_suffix('-') {
                    Some(text) => Lyric::Syllable {
                        text: text.to_owned(),
                        joined: true,
                    },
                    None => Lyric::Syllable {
                        text: w.to_owned(),
                        joined: false,
                    },
                },
            }
        };
        out.push((lyric, col));
    }
    Ok(out)
}

/// A staff label and its colon, and the kind of line it starts.
fn label(c: &mut Cursor) -> Result<(Label, LabelKind), ParseError> {
    let col = c.col();
    let mut staff = name(c)?;
    if c.eat('.') {
        staff.push('.');
        staff.push_str(&name(c)?);
    }
    let mut voice = 1;
    let after_name = c.save();
    if c.skip_ws() && c.peek() == Some('v') && c.peek_at(1).is_some_and(|d| d.is_ascii_digit()) {
        let vcol = c.col();
        c.bump();
        let digits = c.digits().unwrap_or_default();
        match digits.as_str() {
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                voice = digits.parse().unwrap_or(1);
            }
            _ => return Err(c.error_at(vcol, ErrorKind::VoiceOutOfRange(format!("v{digits}")))),
        }
    } else {
        c.restore(after_name);
    }
    let after_voice = c.save();
    let word = |c: &mut Cursor, w: &str| {
        c.eat_str(w) && !c.peek().is_some_and(|ch| ch.is_ascii_alphanumeric())
    };
    c.skip_ws();
    let kind = if word(c, "dyn") {
        LabelKind::Dyn
    } else if word(c, "lyrics") {
        let after_word = c.save();
        c.skip_ws();
        let vcol = c.col();
        match c.digits() {
            None => {
                c.restore(after_word);
                LabelKind::Lyrics(1)
            }
            Some(d) => match d.parse::<u8>() {
                Ok(n @ 1..=9) => LabelKind::Lyrics(n),
                _ => {
                    return Err(c.error_at(
                        vcol,
                        ErrorKind::Expected {
                            expected: "a verse from 1 to 9",
                            found: d,
                        },
                    ));
                }
            },
        }
    } else {
        c.restore(after_voice);
        LabelKind::Notes
    };
    c.skip_ws();
    if !c.eat(':') {
        return Err(c.expected("':' after the staff"));
    }
    Ok((Label { staff, voice, col }, kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(s: &str) -> Line {
        parse_line(s, 1).unwrap().unwrap().content
    }

    fn err(s: &str) -> (usize, ErrorKind) {
        let e = parse_line(s, 1).err().unwrap();
        (e.column, e.kind)
    }

    #[test]
    fn blank_and_comment_lines() {
        assert!(parse_line("", 1).unwrap().is_none());
        assert!(parse_line("   % a comment", 1).unwrap().is_none());
    }

    #[test]
    fn comments_end_lines_but_not_strings() {
        assert_eq!(
            strip_comment("title \"50% off\" % note"),
            "title \"50% off\" "
        );
        assert_eq!(
            strip_comment("title \"a \\\" %\" %x"),
            "title \"a \\\" %\" "
        );
    }

    #[test]
    fn header_lines() {
        assert!(matches!(line("breve 0.4"), Line::Version(v) if v == "0.4"));
        assert!(matches!(line("title \"Say \\\"hi\\\"\""), Line::Title(t) if t == "Say \"hi\""));
        match line(
            "instrument Pf name=\"Piano\" abbr=\"Pno. \\\"P\\\"\" staves=R,L clef=treble,bass",
        ) {
            Line::Instrument {
                short,
                name,
                abbr,
                staves,
                sounds,
            } => {
                assert_eq!(
                    (short.as_str(), name.as_deref(), abbr.as_deref()),
                    ("Pf", Some("Piano"), Some("Pno. \"P\""))
                );
                assert_eq!(sounds, None);
                assert_eq!(
                    staves,
                    vec![
                        (Some("R".into()), Some(Clef::Treble)),
                        (Some("L".into()), Some(Clef::Bass))
                    ]
                );
            }
            _ => panic!(),
        }
    }

    #[test]
    fn header_errors() {
        assert!(matches!(
            err("instrument tempo \"T\""),
            (12, ErrorKind::Expected { expected, .. }) if expected.contains("capital")
        ));
        assert!(matches!(
            err("instrument Pf name=\"P\" staves=r,L").1,
            ErrorKind::Expected {
                expected: "a staff name",
                ..
            }
        ));
        assert!(matches!(
            err("instrument Vn name=\"V\" clef=soprano"),
            (29, ErrorKind::Unknown { what: "clef", .. })
        ));
        assert!(matches!(
            err("title Sonatina").1,
            ErrorKind::Expected { .. }
        ));
        assert!(matches!(err("breve 1").1, ErrorKind::Expected { .. }));
        assert_eq!(
            err("instrument Vn \"Violin\" clef=treble"),
            (15, ErrorKind::PositionalName("Violin".into()))
        );
        assert_eq!(
            ErrorKind::PositionalName("Violin".into()).to_string(),
            "an instrument's full name is an attribute: write name=\"Violin\""
        );
    }

    #[test]
    fn clefs_and_staves() {
        let staves = |s: &str| match line(s) {
            Line::Instrument { staves, .. } => staves,
            _ => panic!("{s}"),
        };
        assert_eq!(
            staves("instrument Vc name=\"Cello\" clef=bass"),
            vec![(None, Some(Clef::Bass))]
        );
        assert_eq!(staves("instrument Vc name=\"Cello\""), vec![(None, None)]);
        assert_eq!(
            staves("instrument Pf name=\"Piano\" clef=treble,bass staves=R,L"),
            vec![
                (Some("R".into()), Some(Clef::Treble)),
                (Some("L".into()), Some(Clef::Bass))
            ]
        );
        assert_eq!(
            err("instrument Pf name=\"Piano\" staves=R,L clef=treble"),
            (
                39,
                ErrorKind::ClefCount {
                    staves: 2,
                    clefs: 1
                }
            )
        );
        assert!(matches!(
            err("instrument Vc name=\"C\" staff=bass").1,
            ErrorKind::Expected { .. }
        ));
    }

    #[test]
    fn bar_lines() {
        match line("bar 0  key=G  meter=3/4  len=1/4") {
            Line::Bar {
                number,
                key,
                meter,
                len,
                ..
            } => {
                assert_eq!(number, 0);
                assert_eq!(key.unwrap().to_string(), "G");
                assert_eq!(meter.unwrap().to_string(), "3/4");
                assert_eq!(len, Some(Fraction::new(1, 4)));
            }
            _ => panic!(),
        }
        assert!(matches!(err("bar 1  key = C").0, 8));
        assert!(matches!(
            err("bar 1 key=H"),
            (11, ErrorKind::Unknown { what: "key", .. })
        ));
    }

    #[test]
    fn labels() {
        for (s, staff, voice, is_dyn) in [
            ("Vn: R", "Vn", 1, false),
            ("Pf.R v2: R", "Pf.R", 2, false),
            ("Vn dyn: @1 <p>", "Vn", 1, true),
            ("Pf.R v2 dyn: @1 <p>", "Pf.R", 2, true),
            ("Hn_2 :R", "Hn_2", 1, false),
        ] {
            match line(s) {
                Line::Notes { label, .. } => {
                    assert!(!is_dyn, "{s}");
                    assert_eq!((label.staff.as_str(), label.voice), (staff, voice));
                }
                Line::Dyn { label, .. } => {
                    assert!(is_dyn, "{s}");
                    assert_eq!((label.staff.as_str(), label.voice), (staff, voice));
                }
                _ => panic!("{s}"),
            }
        }
        assert_eq!(
            err("Pf.R v10: C5/1"),
            (6, ErrorKind::VoiceOutOfRange("v10".into()))
        );
        assert_eq!(
            err("Pf.R v0: C5/1").1,
            ErrorKind::VoiceOutOfRange("v0".into())
        );
        assert!(matches!(err("Vn C5/1").1, ErrorKind::Expected { .. }));
        assert!(matches!(err("tempo @1 p").1, ErrorKind::Expected { .. }));
        assert!(matches!(
            err("tmepo: @1 tempo=60"),
            (1, ErrorKind::Unknown { what: "line type", suggestion: Some(ref s), .. }) if s == "tempo:"
        ));
        assert!(matches!(
            err("vn: C5/1"),
            (
                1,
                ErrorKind::Unknown {
                    what: "line type",
                    ..
                }
            )
        ));
        assert!(matches!(err("Pf.r: C5/1").1, ErrorKind::Expected { .. }));
    }

    #[test]
    fn lyrics_lines() {
        let syl = |text: &str, joined| Lyric::Syllable {
            text: text.into(),
            joined,
        };
        match line("Sop v2 lyrics 2: Twin- kle _ \"New York\" \"-\" \"a\"-") {
            Line::Lyrics {
                label,
                verse,
                syllables,
            } => {
                assert_eq!((label.staff.as_str(), label.voice, verse), ("Sop", 2, 2));
                let lyrics: Vec<Lyric> = syllables.into_iter().map(|(l, _)| l).collect();
                assert_eq!(
                    lyrics,
                    vec![
                        syl("Twin", true),
                        syl("kle", false),
                        Lyric::Hold,
                        syl("New York", false),
                        syl("-", false),
                        syl("a", true),
                    ]
                );
            }
            _ => panic!(),
        }
        assert!(matches!(
            line("Sop lyrics: la"),
            Line::Lyrics { verse: 1, .. }
        ));
        assert!(matches!(
            err("Sop lyrics 0: la"),
            (12, ErrorKind::Expected { .. })
        ));
        assert!(matches!(
            err("Sop lyrics: la -"),
            (16, ErrorKind::Expected { .. })
        ));
    }
}
