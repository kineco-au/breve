//! `tempo:`, `chords:` and `dyn:` lines (section 15).

use super::cursor::{Cursor, is_word};
use super::line::string;
use super::note::text;
use super::syntax::{DynItem, Group, TempoEntry};
use super::words::{self, DYN_WORDS, TEMPO_MARKS, TEMPO_WORDS};
use super::{ErrorKind, ParseError};
use crate::model::{ChordItem, ChordSymbol, Dynamic, Fraction, Quality, SpanKind, TempoItem};

/// `@2`, `@2.5` or `@1+1/3`: a beat counted from 1.
fn position(c: &mut Cursor) -> Result<Fraction, ParseError> {
    let col = c.col();
    let bad = |c: &Cursor| {
        c.error_at(
            col,
            ErrorKind::Expected {
                expected: "a beat position such as @1, @2.5 or @1+1/3",
                found: c.rest_of_token(),
            },
        )
    };
    if !c.eat('@') {
        return Err(bad(c));
    }
    let whole: i64 = c
        .digits()
        .and_then(|d| d.parse().ok())
        .ok_or_else(|| bad(c))?;
    let mut beat = Fraction::from_integer(whole);
    if c.eat('.') {
        let digits = c.digits().ok_or_else(|| bad(c))?;
        let den = u32::try_from(digits.len())
            .ok()
            .and_then(|n| 10i64.checked_pow(n));
        let part = den
            .zip(digits.parse::<i64>().ok())
            .and_then(|(den, num)| Fraction::checked_new(num, den))
            .ok_or_else(|| bad(c))?;
        beat = beat + part;
    } else if c.eat('+') {
        let num: i64 = c.number("a fraction of a beat")?;
        if !c.eat('/') {
            return Err(bad(c));
        }
        let den: i64 = c.number("a fraction of a beat")?;
        let part = Fraction::checked_new(num, den).ok_or_else(|| bad(c))?;
        beat = beat + part;
    }
    if beat < Fraction::ONE {
        return Err(bad(c));
    }
    Ok(beat)
}

/// `@` groups to the end of the line, each item read by `item`.
fn groups<T>(
    c: &mut Cursor,
    mut item: impl FnMut(&mut Cursor) -> Result<T, ParseError>,
) -> Result<Vec<Group<T>>, ParseError> {
    let mut groups = Vec::new();
    c.skip_ws();
    while !c.at_end() {
        let col = c.col();
        let beat = position(c)?;
        let mut items = Vec::new();
        loop {
            let spaced = c.skip_ws();
            let Some(ch) = c.peek() else { break };
            if !spaced && is_word(ch) && c.prev().is_some_and(is_word) {
                return Err(c.error(ErrorKind::NotSeparated));
            }
            if ch == '@' {
                break;
            }
            let col = c.col();
            items.push((item(c)?, col));
        }
        groups.push(Group { beat, col, items });
    }
    Ok(groups)
}

fn paren<T>(c: &mut Cursor, open: T, close: T) -> Result<T, ParseError> {
    c.skip_ws();
    if c.eat('(') {
        Ok(open)
    } else if c.eat(')') {
        Ok(close)
    } else {
        Err(c.expected("'(' or ')' after a span name"))
    }
}

fn word(c: &mut Cursor) -> String {
    c.take_while(|ch| ch.is_ascii_alphanumeric() || ch == '-')
}

pub(crate) fn tempo(c: &mut Cursor) -> Result<Vec<Group<TempoEntry>>, ParseError> {
    groups(c, |c| {
        let col = c.col();
        if c.eat_str("...") {
            c.skip_ws();
            if c.eat_str("tempo=") {
                return Ok(TempoEntry::Reminder(c.number("a tempo after tempo=")?));
            }
            let w = word(c);
            let kind = match w.as_str() {
                "rit" => SpanKind::Rit { to: None },
                "accel" => SpanKind::Accel { to: None },
                _ => return Err(continued_expected(c, col)),
            };
            c.skip_ws();
            if !c.eat('(') {
                return Err(continued_expected(c, col));
            }
            let before = c.save();
            if c.skip_ws() && c.eat_str("to=") {
                let to = Some(c.number("a tempo after to=")?);
                return Ok(TempoEntry::Continued(match kind {
                    SpanKind::Rit { .. } => SpanKind::Rit { to },
                    _ => SpanKind::Accel { to },
                }));
            }
            c.restore(before);
            return Ok(TempoEntry::Continued(kind));
        }
        match c.peek() {
            Some('"' | '^' | '_') => return Ok(TempoEntry::Item(TempoItem::Text(text(c)?))),
            Some('!') => {
                c.bump();
                let name = word(c);
                return match name.as_str() {
                    "ferm" => Ok(TempoEntry::Item(TempoItem::Fermata)),
                    "" if matches!(c.peek(), Some(' ' | '\t')) => {
                        Err(c.error_at(col, ErrorKind::SpaceInsideToken))
                    }
                    _ => Err(c.error_at(
                        col,
                        ErrorKind::unknown("tempo mark", &format!("!{name}"), TEMPO_MARKS),
                    )),
                };
            }
            _ => {}
        }
        let w = word(c);
        match w.as_str() {
            "tempo" if c.eat('=') => Ok(TempoEntry::Item(TempoItem::Tempo(
                c.number("a tempo in quarter notes per minute")?,
            ))),
            "a-tempo" => Ok(TempoEntry::Item(TempoItem::ATempo)),
            "rit" | "accel" => {
                let make = |to| {
                    if w == "rit" {
                        SpanKind::Rit { to }
                    } else {
                        SpanKind::Accel { to }
                    }
                };
                let entry = paren(
                    c,
                    TempoEntry::Open(make(None)),
                    TempoEntry::Close(make(None)),
                )?;
                if let TempoEntry::Open(_) | TempoEntry::Continued(_) = entry {
                    let before = c.save();
                    if c.skip_ws() && c.eat_str("to=") {
                        return Ok(TempoEntry::Open(make(Some(c.number("a tempo after to=")?))));
                    }
                    c.restore(before);
                }
                Ok(entry)
            }
            _ => Err(c.error_at(
                col,
                ErrorKind::unknown(
                    "tempo item",
                    &if w.is_empty() { c.rest_of_token() } else { w },
                    TEMPO_WORDS,
                ),
            )),
        }
    })
}

pub(crate) fn chords(c: &mut Cursor) -> Result<Vec<Group<ChordItem>>, ParseError> {
    groups(c, |c| {
        let col = c.col();
        if c.peek() == Some('"') {
            return Ok(ChordItem::Text(string(c)?));
        }
        let token = c.take_while(|ch| !matches!(ch, ' ' | '\t' | '"' | '@'));
        token
            .parse::<ChordSymbol>()
            .map(ChordItem::Symbol)
            .map_err(|_| c.error_at(col, unknown_chord(&token)))
    })
}

/// The qualities are listed; the suggestion respells the symbol with the
/// nearest one: `Dmin7` → `Dm7`.
fn unknown_chord(token: &str) -> ErrorKind {
    let root_len = token.char_indices().nth(1).map_or(token.len(), |(i, _)| i);
    let root_len = match token[root_len..].chars().next() {
        Some('#' | 'b') => root_len + 1,
        _ => root_len,
    };
    let (root, rest) = token.split_at(root_len.min(token.len()));
    let quality = rest.split('/').next().unwrap_or_default();
    let suggestion = words::within(quality, Quality::NAMES, 2)
        .map(|q| format!("{root}{q}{}", &rest[quality.len()..]))
        .filter(|s| s.parse::<ChordSymbol>().is_ok());
    ErrorKind::Unknown {
        what: "chord symbol",
        word: token.to_owned(),
        valid: Quality::NAMES,
        suggestion,
    }
}

fn continued_expected(c: &Cursor, col: usize) -> ParseError {
    c.error_at(
        col,
        ErrorKind::Expected {
            expected: "a span open after '...'",
            found: c.rest_of_token(),
        },
    )
}

pub(crate) fn dyn_line(c: &mut Cursor) -> Result<Vec<Group<DynItem>>, ParseError> {
    groups(c, |c| {
        let col = c.col();
        if c.eat_str("...") {
            c.skip_ws();
            let place = super::note::side(c);
            let kind = match c.take_while(|ch| ch.is_ascii_lowercase()).as_str() {
                "cresc" => SpanKind::Cresc,
                "dim" => SpanKind::Dim,
                _ => return Err(continued_expected(c, col)),
            };
            c.skip_ws();
            return if c.eat('(') {
                Ok(DynItem::Continued(kind, place))
            } else {
                Err(continued_expected(c, col))
            };
        }
        if c.eat('<') {
            let w = c.take_while(|ch| ch.is_ascii_lowercase());
            return match (w.parse::<Dynamic>(), c.eat('>')) {
                (Ok(d), true) => Ok(DynItem::Dynamic(d)),
                _ => Err(c.error_at(
                    col,
                    ErrorKind::unknown("dynamic", &format!("<{w}>"), DYN_WORDS),
                )),
            };
        }
        let place = super::note::side(c);
        let w = c.take_while(|ch| ch.is_ascii_lowercase());
        let hairpin = match w.as_str() {
            "cresc" => Some(SpanKind::Cresc),
            "dim" => Some(SpanKind::Dim),
            _ => None,
        };
        if let Some(kind) = hairpin {
            let item = paren(c, DynItem::Open(kind, place), DynItem::Close(kind))?;
            return match item {
                DynItem::Close(_) if place.is_some() => Err(c.error_at(
                    col,
                    ErrorKind::Expected {
                        expected: "a hairpin opening after '^' or '_'",
                        found: format!("{w})"),
                    },
                )),
                item => Ok(item),
            };
        }
        if place.is_some() {
            return Err(c.error_at(
                col,
                ErrorKind::Expected {
                    expected: "a hairpin opening after '^' or '_'",
                    found: w,
                },
            ));
        }
        match w.as_str() {
            _ if w.parse::<Dynamic>().is_ok() => Err(c.error_at(
                col,
                ErrorKind::BareDynamic {
                    write: format!("<{w}>"),
                    found: w,
                },
            )),
            _ => {
                let word = if w.is_empty() {
                    c.rest_of_token()
                } else {
                    w.clone()
                };
                Err(c.error_at(
                    col,
                    ErrorKind::unknown("dynamic or hairpin", &word, DYN_WORDS),
                ))
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Placement;

    fn f(n: i64, d: i64) -> Fraction {
        Fraction::new(n, d)
    }

    #[test]
    fn positions() {
        let beat = |s: &str| position(&mut Cursor::new(s, 1));
        assert_eq!(beat("@1"), Ok(f(1, 1)));
        assert_eq!(beat("@2.5"), Ok(f(5, 2)));
        assert_eq!(beat("@1+1/3"), Ok(f(4, 3)));
        assert_eq!(beat("@3.25"), Ok(f(13, 4)));
        for bad in ["1", "@", "@0", "@1.", "@1+1", "@1+1/0", "@x"] {
            assert!(beat(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn tempo_lines() {
        let g = tempo(&mut Cursor::new(
            " @1 tempo=72 \"Andante\"  @3 rit( to=56",
            1,
        ))
        .unwrap();
        assert_eq!(g.len(), 2);
        assert!(matches!(
            g[0].items[0].0,
            TempoEntry::Item(TempoItem::Tempo(72))
        ));
        assert!(
            matches!(&g[0].items[1].0, TempoEntry::Item(TempoItem::Text(t)) if t.text == "Andante")
        );
        assert!(matches!(
            g[1].items[0].0,
            TempoEntry::Open(SpanKind::Rit { to: Some(56) })
        ));
        let g = tempo(&mut Cursor::new("@1 rit ) a-tempo @4 !ferm @2 accel(", 1)).unwrap();
        assert!(matches!(
            g[0].items[0].0,
            TempoEntry::Close(SpanKind::Rit { .. })
        ));
        assert!(matches!(
            g[0].items[1].0,
            TempoEntry::Item(TempoItem::ATempo)
        ));
        assert!(matches!(
            g[1].items[0].0,
            TempoEntry::Item(TempoItem::Fermata)
        ));
        assert!(matches!(
            g[2].items[0].0,
            TempoEntry::Open(SpanKind::Accel { to: None })
        ));
    }

    #[test]
    fn chord_lines() {
        let g = chords(&mut Cursor::new("@1 D  @3 G/B \"N.C.\"", 1)).unwrap();
        assert!(matches!(&g[0].items[0].0, ChordItem::Symbol(s) if s.to_string() == "D"));
        assert!(matches!(&g[1].items[1].0, ChordItem::Text(t) if t == "N.C."));
        let e = chords(&mut Cursor::new("@1 Dmin7", 1)).unwrap_err();
        assert_eq!(e.column, 4);
        assert!(matches!(
            e.kind,
            ErrorKind::Unknown {
                what: "chord symbol",
                suggestion: Some(ref s),
                ..
            } if s == "Dm7"
        ));
    }

    #[test]
    fn dyn_lines() {
        let g = dyn_line(&mut Cursor::new("@1 <p> cresc(  @3 cresc) dim(", 1)).unwrap();
        assert!(matches!(g[0].items[0].0, DynItem::Dynamic(Dynamic::P)));
        assert!(matches!(
            g[0].items[1].0,
            DynItem::Open(SpanKind::Cresc, None)
        ));
        assert!(matches!(g[1].items[0].0, DynItem::Close(SpanKind::Cresc)));
        assert!(matches!(
            g[1].items[1].0,
            DynItem::Open(SpanKind::Dim, None)
        ));
        assert!(dyn_line(&mut Cursor::new("@1 loud", 1)).is_err());
        assert!(dyn_line(&mut Cursor::new("@1 <loud>", 1)).is_err());
        assert!(matches!(
            dyn_line(&mut Cursor::new("@1 p", 1)).unwrap_err().kind,
            ErrorKind::BareDynamic { ref write, .. } if write == "<p>"
        ));
        let g = dyn_line(&mut Cursor::new("@1 ...dim( <p>", 1)).unwrap();
        assert!(matches!(
            g[0].items[0].0,
            DynItem::Continued(SpanKind::Dim, None)
        ));
        assert!(dyn_line(&mut Cursor::new("@1 ...dim)", 1)).is_err());
        let g = tempo(&mut Cursor::new("@1 ...rit( to=56 @3 rit)", 1)).unwrap();
        assert!(matches!(
            g[0].items[0].0,
            TempoEntry::Continued(SpanKind::Rit { to: Some(56) })
        ));
        assert!(dyn_line(&mut Cursor::new("p", 1)).is_err());
        assert!(matches!(
            dyn_line(&mut Cursor::new("@1p", 1)).unwrap_err().kind,
            ErrorKind::NotSeparated
        ));
    }

    #[test]
    fn a_side_before_a_dyn_line_hairpin() {
        let g = dyn_line(&mut Cursor::new("@1 ^cresc( @3 cresc) _dim(", 1)).unwrap();
        assert!(matches!(
            g[0].items[0].0,
            DynItem::Open(SpanKind::Cresc, Some(Placement::Above))
        ));
        assert!(matches!(
            g[1].items[1].0,
            DynItem::Open(SpanKind::Dim, Some(Placement::Below))
        ));
        assert!(dyn_line(&mut Cursor::new("@1 ^cresc)", 1)).is_err());
        assert!(dyn_line(&mut Cursor::new("@1 ^<p>", 1)).is_err());
    }
}
