//! Note-line items (sections 8–14).

use super::cursor::{Cursor, is_word};
use super::line::string;
use super::syntax::{DurSyntax, EventSyntax, EventSyntaxKind, Item, ItemKind, NoteKey};
use super::words::{CONNECTORS, MARK_WORDS, MARKERS, NOTE_WORDS};
use super::{ErrorKind, ParseError};
use crate::model::{
    Accidental, Clef, Connector, Duration, Dynamic, Fraction, Head, Mark, Marker, Pitch, Placement,
    SpanKind, Step, Technique, Text, Tremolo, Value,
};

/// The items of a note line, to its end.
pub(crate) fn items(c: &mut Cursor) -> Result<Vec<Item>, ParseError> {
    sequence(c, false)
}

/// Items up to the end of the line, or up to `}` inside a tuplet.
fn sequence(c: &mut Cursor, in_group: bool) -> Result<Vec<Item>, ParseError> {
    let mut items: Vec<Item> = Vec::new();
    loop {
        let spaced = c.skip_ws();
        let Some(ch) = c.peek() else {
            return if in_group {
                Err(c.expected("'}' to close the tuplet"))
            } else {
                Ok(items)
            };
        };
        if !spaced && is_word(ch) && c.prev().is_some_and(is_word) {
            return Err(c.error(ErrorKind::NotSeparated));
        }
        let col = c.col();
        let kind = match ch {
            '}' if in_group => {
                c.bump();
                return Ok(items);
            }
            '~' if !c.starts_with("~gliss")
                && !c.starts_with("~port")
                && !matches!(
                    items.last(),
                    Some(Item {
                        kind: ItemKind::Event(_),
                        ..
                    })
                ) =>
            {
                c.bump();
                ItemKind::TieIn
            }
            '!' | '~' => {
                attach(c, &mut items)?;
                continue;
            }
            '.' if c.starts_with("...") => {
                c.eat_str("...");
                c.skip_ws();
                if c.peek() == Some('<') {
                    let at = c.col();
                    match marker(c)? {
                        ItemKind::Dynamic(d) => {
                            items.push(Item {
                                col,
                                kind: ItemKind::Reminder(d),
                            });
                            continue;
                        }
                        _ => {
                            return Err(c.error_at(
                                at,
                                ErrorKind::Expected {
                                    expected: "a dynamic such as <f> after '...'",
                                    found: c.rest_of_token(),
                                },
                            ));
                        }
                    }
                }
                let at = c.save();
                let w = c.take_while(|ch| ch.is_ascii_lowercase());
                if c.peek() != Some('(')
                    && let Ok(d) = w.parse::<Dynamic>()
                {
                    return Err(c.error_at(
                        col,
                        ErrorKind::BareDynamic {
                            found: format!("...{d}"),
                            write: format!("...<{d}>"),
                        },
                    ));
                }
                c.restore(at);
                let place = side(c);
                match span_open(c)? {
                    Some(kind) if place.is_none() || placeable(kind) => {
                        ItemKind::Continued(kind, place)
                    }
                    Some(_) => return Err(unplaceable(c, col)),
                    None => {
                        return Err(c.error_at(
                            col,
                            ErrorKind::Expected {
                                expected: "a span open or a dynamic after '...'",
                                found: c.rest_of_token(),
                            },
                        ));
                    }
                }
            }
            '(' => {
                c.bump();
                ItemKind::Open(SpanKind::Slur, None)
            }
            ')' => {
                c.bump();
                ItemKind::Close(SpanKind::Slur)
            }
            '[' => ItemKind::Event(chord(c)?),
            '{' => grace(c)?,
            '<' => marker(c)?,
            '^' | '_' if !placed_text(c) => {
                let place = side(c);
                match span_open(c)? {
                    Some(kind) if placeable(kind) => ItemKind::Open(kind, place),
                    _ => return Err(unplaceable(c, col)),
                }
            }
            '^' | '_' | '"' => ItemKind::Text(text(c)?),
            '8' if c.starts_with("8va") || c.starts_with("8vb") => {
                let kind = if c.starts_with("8va") {
                    SpanKind::Ottava8va
                } else {
                    SpanKind::Ottava8vb
                };
                c.eat_str("8va");
                c.eat_str("8vb");
                span_paren(c, kind)?
            }
            '0'..='9' => tuplet(c)?,
            'A'..='G' => ItemKind::Event(note(c)?),
            'a'..='g' if starts_pitch(c) => ItemKind::Event(note(c)?),
            'R' => {
                c.bump();
                ItemKind::Event(event(col, EventSyntaxKind::BarRest))
            }
            'a'..='z' => word(c, col)?,
            _ => return Err(c.expected("an event or a marking")),
        };
        items.push(Item { col, kind });
    }
}

fn event(col: usize, kind: EventSyntaxKind) -> EventSyntax {
    EventSyntax {
        col,
        kind,
        marks: Vec::new(),
        connector: None,
    }
}

/// A lowercase word: a rest, spacer, dynamic or span name.
fn word(c: &mut Cursor, col: usize) -> Result<ItemKind, ParseError> {
    let w = c.take_while(|ch| ch.is_ascii_lowercase());
    Ok(match w.as_str() {
        "r" => ItemKind::Event(event(col, EventSyntaxKind::Rest(opt_length(c)?))),
        "s" => ItemKind::Event(event(col, EventSyntaxKind::Spacer(opt_duration(c)?))),
        "cresc" => span_paren(c, SpanKind::Cresc)?,
        "dim" => span_paren(c, SpanKind::Dim)?,
        "tr" => span_paren(c, SpanKind::Trill)?,
        "ped" => span_paren(c, SpanKind::Pedal)?,
        "trem" => tremolo(c, col)?,
        _ => match w.parse::<Dynamic>() {
            Ok(_) => {
                return Err(c.error_at(
                    col,
                    ErrorKind::BareDynamic {
                        write: format!("<{w}>"),
                        found: w,
                    },
                ));
            }
            Err(_) => {
                return Err(c.error_at(col, ErrorKind::unknown("rest or span", &w, NOTE_WORDS)));
            }
        },
    })
}

/// A span open, `(` or `name(`, if there is one here.
fn span_open(c: &mut Cursor) -> Result<Option<SpanKind>, ParseError> {
    let start = c.save();
    if c.eat('(') {
        return Ok(Some(SpanKind::Slur));
    }
    let col = c.col();
    let item = if c.eat_str("8va") {
        span_paren(c, SpanKind::Ottava8va)?
    } else if c.eat_str("8vb") {
        span_paren(c, SpanKind::Ottava8vb)?
    } else if c.peek().is_some_and(|ch| ch.is_ascii_lowercase()) {
        word(c, col)?
    } else {
        c.restore(start);
        return Ok(None);
    };
    match item {
        ItemKind::Open(kind, _) => Ok(Some(kind)),
        _ => {
            c.restore(start);
            Ok(None)
        }
    }
}

/// `^` or `_` before a slur or hairpin opening: the side it is drawn on.
pub(crate) fn side(c: &mut Cursor) -> Option<Placement> {
    let place = if c.eat('^') {
        Placement::Above
    } else if c.eat('_') {
        Placement::Below
    } else {
        return None;
    };
    c.skip_ws();
    Some(place)
}

/// Whether the `^` or `_` here places text rather than a span.
fn placed_text(c: &Cursor) -> bool {
    let mut ahead = 1;
    while c.peek_at(ahead).is_some_and(char::is_whitespace) {
        ahead += 1;
    }
    c.peek_at(ahead) == Some('"')
}

pub(crate) fn placeable(kind: SpanKind) -> bool {
    matches!(kind, SpanKind::Slur | SpanKind::Cresc | SpanKind::Dim)
}

fn unplaceable(c: &Cursor, col: usize) -> ParseError {
    c.error_at(
        col,
        ErrorKind::Expected {
            expected: "text, a slur or a hairpin after '^' or '_'",
            found: c.rest_of_token(),
        },
    )
}

/// After a span's name: `(` opens it and `)` closes it, spaced or not.
fn span_paren(c: &mut Cursor, kind: SpanKind) -> Result<ItemKind, ParseError> {
    c.skip_ws();
    if c.eat('(') {
        Ok(ItemKind::Open(kind, None))
    } else if c.eat(')') {
        Ok(ItemKind::Close(kind))
    } else {
        Err(c.expected("'(' or ')' after a span name"))
    }
}

/// A mark or connector, added to the event just before it.
fn attach(c: &mut Cursor, items: &mut [Item]) -> Result<(), ParseError> {
    let col = c.col();
    let sigil = c.bump();
    let name = c.take_while(|ch| ch.is_ascii_alphanumeric());
    let target = match items.last_mut() {
        Some(Item {
            kind: ItemKind::Event(e),
            ..
        }) => e,
        _ => return Err(c.error_at(col, ErrorKind::MarkWithoutEvent)),
    };
    if sigil == Some('!') {
        if name.is_empty() {
            return Err(if matches!(c.peek(), Some(' ' | '\t')) {
                c.error_at(col, ErrorKind::SpaceInsideToken)
            } else {
                c.expected("a mark name after '!'")
            });
        }
        if name == "open" || name == "ghost" {
            return match &mut target.kind {
                EventSyntaxKind::Note(key, _) => {
                    key_mark(key, &name);
                    Ok(())
                }
                EventSyntaxKind::Chord(..) => {
                    Err(c.error_at(col, ErrorKind::PercussionMarkOnChord(format!("!{name}"))))
                }
                _ => Err(c.error_at(
                    col,
                    ErrorKind::Expected {
                        expected: "a note before the mark",
                        found: format!("!{name}"),
                    },
                )),
            };
        }
        let mark = name
            .parse::<Mark>()
            .map_err(|_| c.error_at(col, ErrorKind::unknown("mark", &name, MARK_WORDS)))?;
        let allowed = !matches!(target.kind, EventSyntaxKind::Spacer(_));
        if !allowed || target.connector.is_some() {
            return Err(c.error_at(
                col,
                ErrorKind::Expected {
                    expected: "a note, chord or rest before the mark",
                    found: format!("!{name}"),
                },
            ));
        }
        if let Err(i) = target.marks.binary_search(&mark) {
            target.marks.insert(i, mark);
        }
    } else {
        let connector = match name.as_str() {
            "" => Connector::Tie,
            "gliss" => Connector::Gliss,
            "port" => Connector::Port,
            _ => {
                return Err(c.error_at(
                    col,
                    ErrorKind::unknown("connector", &format!("~{name}"), CONNECTORS),
                ));
            }
        };
        let sounding = matches!(
            target.kind,
            EventSyntaxKind::Note(..) | EventSyntaxKind::Chord(..)
        );
        if !sounding || target.connector.is_some() {
            return Err(c.error_at(
                col,
                ErrorKind::Expected {
                    expected: "a note or chord before the connector",
                    found: connector.token().to_owned(),
                },
            ));
        }
        target.connector = Some(connector);
    }
    Ok(())
}

/// Whether a pitch starts here, in either case: a letter, an optional
/// accidental and the octave, which no lowercase word of a note line has.
fn starts_pitch(c: &mut Cursor) -> bool {
    let at = c.save();
    let found = pitch(c).is_ok();
    c.restore(at);
    found
}

/// A pitch, its letter in either case: `C#4`, `c#4`.
pub(crate) fn pitch(c: &mut Cursor) -> Result<Pitch, ParseError> {
    let col = c.col();
    let step = c
        .peek()
        .map(|ch| ch.to_ascii_uppercase())
        .and_then(Step::from_letter)
        .ok_or_else(|| c.expected("a pitch"))?;
    c.bump();
    let accidental = if c.eat_str("bb") {
        Some(Accidental::DoubleFlat)
    } else {
        let single = match c.peek() {
            Some('b') => Some(Accidental::Flat),
            Some('#') => Some(Accidental::Sharp),
            Some('x') => Some(Accidental::DoubleSharp),
            Some('n') => Some(Accidental::Natural),
            _ => None,
        };
        if single.is_some() {
            c.bump();
        }
        single
    };
    let octave = match c.peek() {
        Some(d @ '0'..='9') => {
            c.bump();
            d as u8 - b'0'
        }
        _ => {
            return Err(c.error_at(
                col,
                ErrorKind::Expected {
                    expected: "a pitch with an octave, such as C4",
                    found: c.rest_of_token(),
                },
            ));
        }
    };
    Ok(Pitch::new(step, accidental, octave).expect("octave is one digit"))
}

/// A written duration, or the `:5/8` shorthand, if present.
fn opt_length(c: &mut Cursor) -> Result<Option<DurSyntax>, ParseError> {
    if c.peek() != Some(':') {
        return Ok(opt_duration(c)?.map(DurSyntax::Written));
    }
    let col = c.col();
    c.bump();
    let bad = |c: &Cursor| {
        c.error_at(
            col,
            ErrorKind::Expected {
                expected: "a length such as :5/8",
                found: c.rest_of_token(),
            },
        )
    };
    let num: i64 = c
        .digits()
        .and_then(|d| d.parse().ok())
        .ok_or_else(|| bad(c))?;
    if !c.eat('/') {
        return Err(bad(c));
    }
    let den: i64 = c
        .digits()
        .and_then(|d| d.parse().ok())
        .ok_or_else(|| bad(c))?;
    let length = Fraction::checked_new(num, den).ok_or_else(|| bad(c))?;
    Ok(Some(DurSyntax::Length(length, col)))
}

/// `/4`, `/8.`, `/2..` if present.
fn opt_duration(c: &mut Cursor) -> Result<Option<Duration>, ParseError> {
    if c.peek() != Some('/') {
        return Ok(None);
    }
    let col = c.col();
    c.bump();
    let bad = |c: &Cursor| {
        c.error_at(
            col,
            ErrorKind::Expected {
                expected: "a duration such as /4",
                found: c.rest_of_token(),
            },
        )
    };
    let value = c
        .digits()
        .and_then(|d| d.parse().ok())
        .and_then(Value::from_denominator)
        .ok_or_else(|| bad(c))?;
    let dots = c.take_while(|ch| ch == '.').len();
    Duration::new(value, dots as u8)
        .map(Some)
        .ok_or_else(|| bad(c))
}

/// A pitch, or a percussion place with its notehead: `C#5`, `G5x`.
fn key(c: &mut Cursor) -> Result<NoteKey, ParseError> {
    let col = c.col();
    let pitch = pitch(c)?;
    let head = match c.peek() {
        Some(h @ ('x' | 'd' | 't')) if !c.peek_at(1).is_some_and(|n| n.is_ascii_alphanumeric()) => {
            c.bump();
            h.to_string().parse::<Head>().ok()
        }
        _ => None,
    };
    Ok(NoteKey {
        pitch,
        head,
        open: false,
        ghost: false,
        col,
    })
}

fn key_mark(key: &mut NoteKey, name: &str) {
    if name == "open" {
        key.open = true;
    } else {
        key.ghost = true;
    }
}

fn note(c: &mut Cursor) -> Result<EventSyntax, ParseError> {
    let col = c.col();
    let k = key(c)?;
    Ok(event(col, EventSyntaxKind::Note(k, opt_length(c)?)))
}

/// A chord member, with `!open` or `!ghost` after it.
fn chord_key(c: &mut Cursor) -> Result<NoteKey, ParseError> {
    let mut k = key(c)?;
    while c.starts_with("!open") || c.starts_with("!ghost") {
        c.bump();
        let name = c.take_while(|ch| ch.is_ascii_alphanumeric());
        key_mark(&mut k, &name);
    }
    Ok(k)
}

fn chord(c: &mut Cursor) -> Result<EventSyntax, ParseError> {
    let col = c.col();
    c.bump();
    c.skip_ws();
    let mut keys = vec![chord_key(c)?];
    loop {
        let spaced = c.skip_ws();
        if c.eat(']') {
            break;
        }
        if !spaced {
            return Err(c.expected("a space or ']'"));
        }
        keys.push(chord_key(c)?);
    }
    Ok(event(col, EventSyntaxKind::Chord(keys, opt_length(c)?)))
}

fn grace(c: &mut Cursor) -> Result<ItemKind, ParseError> {
    c.bump();
    c.skip_ws();
    let slashed = c.eat('/');
    c.skip_ws();
    let mut events = Vec::new();
    loop {
        let e = match c.peek() {
            Some('[') => chord(c)?,
            Some('A'..='G' | 'a'..='g') => note(c)?,
            _ => return Err(c.expected("a grace note or chord")),
        };
        events.push(e);
        let spaced = c.skip_ws();
        if c.eat('}') {
            return Ok(ItemKind::Grace { events, slashed });
        }
        if !spaced {
            return Err(c.expected("a space or '}'"));
        }
    }
}

/// `<clef=tenor>`, `<tenor>`, `<pizz>`, `<staff=Pf.L>` and the other changes.
fn marker(c: &mut Cursor) -> Result<ItemKind, ParseError> {
    let col = c.col();
    c.bump();
    let word = c.take_while(|ch| !matches!(ch, '>' | ' ' | '\t'));
    if !c.eat('>') {
        return Err(c.expected("'>' to close the change"));
    }
    if let Ok(d) = word.parse::<Dynamic>() {
        return Ok(ItemKind::Dynamic(d));
    }
    let marker = match word.as_str() {
        "pizz" => Marker::Technique(Technique::Pizz),
        "arco" => Marker::Technique(Technique::Arco),
        "mute=on" => Marker::Mute(true),
        "mute=off" => Marker::Mute(false),
        "breath" => Marker::Breath,
        "caesura" => Marker::Caesura,
        _ => {
            if let Some(label) = word.strip_prefix("staff=") {
                return Ok(ItemKind::StaffChange(label.to_owned()));
            }
            if word.starts_with(|ch: char| ch.is_ascii_alphabetic())
                && word.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
                && word.contains('=')
            {
                let mut inner = Cursor::new(&word, c.line());
                inner.offset(col);
                let (place, sound) = super::line::place_sound(&mut inner)?;
                if !inner.at_end() {
                    return Err(c.error_at(col, ErrorKind::unknown("change", &word, MARKERS)));
                }
                return Ok(ItemKind::Sound(place, sound));
            }
            let clef = word.strip_prefix("clef=").unwrap_or(&word);
            Marker::Clef(
                clef.parse::<Clef>()
                    .map_err(|_| c.error_at(col, ErrorKind::unknown("change", &word, MARKERS)))?,
            )
        }
    };
    Ok(ItemKind::Marker(marker))
}

/// `n:m{…}` or the `n{…}` shorthand.
fn tuplet(c: &mut Cursor) -> Result<ItemKind, ParseError> {
    let col = c.col();
    let actual = c.number::<u32>("a tuplet ratio")?;
    let normal = if c.eat(':') {
        Some(c.number::<u32>("a tuplet ratio")?)
    } else {
        inferred_normal(actual)
    };
    let normal = match normal {
        Some(n) if n > 0 && actual > 0 => n,
        _ => {
            return Err(c.error_at(
                col,
                ErrorKind::Expected {
                    expected: "a tuplet ratio such as 3:2",
                    found: actual.to_string(),
                },
            ));
        }
    };
    c.skip_ws();
    if !c.eat('{') {
        return Err(c.expected("'{' after the tuplet ratio"));
    }
    let items = sequence(c, true)?;
    Ok(ItemKind::Tuplet {
        actual,
        normal,
        items,
        tremolo: None,
    })
}

/// `trem{…}`, `trem16{…}`: two notes or chords alternating.
fn tremolo(c: &mut Cursor, col: usize) -> Result<ItemKind, ParseError> {
    let digits = c.take_while(|ch| ch.is_ascii_digit());
    let tremolo = Tremolo::from_suffix(&digits).ok_or_else(|| {
        c.error_at(
            col,
            ErrorKind::Expected {
                expected: "trem, trem8, trem16 or trem32 before '{'",
                found: format!("trem{digits}"),
            },
        )
    })?;
    if !c.eat('{') {
        return Err(c.expected("'{' after trem"));
    }
    let items = sequence(c, true)?;
    Ok(ItemKind::Tuplet {
        actual: 2,
        normal: 1,
        items,
        tremolo: Some(tremolo),
    })
}

/// The table in section 12: 2→3, 3→2, 4→3, otherwise the largest power of two below `n`.
pub(crate) fn inferred_normal(n: u32) -> Option<u32> {
    match n {
        0 | 1 => None,
        2 => Some(3),
        3 => Some(2),
        4 => Some(3),
        _ => {
            let mut m = 1;
            while m * 2 < n {
                m *= 2;
            }
            Some(m)
        }
    }
}

pub(crate) fn text(c: &mut Cursor) -> Result<Text, ParseError> {
    let placement = if c.eat('^') {
        Some(Placement::Above)
    } else if c.eat('_') {
        Some(Placement::Below)
    } else {
        None
    };
    c.skip_ws();
    let s = string(c)?;
    Ok(Text { text: s, placement })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Vec<Item> {
        items(&mut Cursor::new(s, 1)).unwrap()
    }

    fn err(s: &str) -> (usize, ErrorKind) {
        let e = items(&mut Cursor::new(s, 1)).err().unwrap();
        (e.column, e.kind)
    }

    fn event_of(item: &Item) -> &EventSyntax {
        match &item.kind {
            ItemKind::Event(e) => e,
            _ => panic!("not an event"),
        }
    }

    #[test]
    fn notes_with_sticky_and_explicit_durations() {
        let items = parse("D5/4 F#5 A5/8.");
        assert_eq!(items.len(), 3);
        assert!(matches!(
            event_of(&items[1]).kind,
            EventSyntaxKind::Note(_, None)
        ));
        match &event_of(&items[2]).kind {
            EventSyntaxKind::Note(p, Some(DurSyntax::Written(d))) => {
                assert_eq!(p.pitch.to_string(), "A5");
                assert_eq!(d.to_string(), "/8.");
            }
            _ => panic!(),
        }
    }

    #[test]
    fn marks_and_connectors_with_any_spacing() {
        for s in ["C5/4!stacc!acc~", "C5/4 !stacc !acc ~", "C5/4!acc !stacc~"] {
            let items = parse(s);
            let e = event_of(&items[0]);
            assert_eq!(e.marks, vec![Mark::Stacc, Mark::Acc], "{s}");
            assert_eq!(e.connector, Some(Connector::Tie), "{s}");
        }
        assert_eq!(
            event_of(&parse("D5/4~gliss")[0]).connector,
            Some(Connector::Gliss)
        );
        assert_eq!(
            event_of(&parse("F#5/2 ~ F#5/8")[0]).connector,
            Some(Connector::Tie)
        );
    }

    #[test]
    fn longest_match_for_marks_and_dynamics() {
        assert_eq!(
            event_of(&parse("C5/4!stacciss")[0]).marks,
            vec![Mark::Stacciss]
        );
        assert!(matches!(
            parse("<rfz> C5/4")[0].kind,
            ItemKind::Dynamic(Dynamic::Rfz)
        ));
        assert!(matches!(
            parse("<sfz> C5/4")[0].kind,
            ItemKind::Dynamic(Dynamic::Sfz)
        ));
        assert!(matches!(
            event_of(&parse("s/2")[0]).kind,
            EventSyntaxKind::Spacer(Some(_))
        ));
        assert!(matches!(
            event_of(&parse("C5/8 r")[1]).kind,
            EventSyntaxKind::Rest(None)
        ));
    }

    #[test]
    fn spans_and_slurs_with_any_spacing() {
        for s in ["cresc( D5/4 cresc)", "cresc ( D5/4 cresc )"] {
            let items = parse(s);
            assert!(
                matches!(items[0].kind, ItemKind::Open(SpanKind::Cresc, None)),
                "{s}"
            );
            assert!(
                matches!(items[2].kind, ItemKind::Close(SpanKind::Cresc)),
                "{s}"
            );
        }
        let items = parse("(F#5/8 E5 D5 C#5)");
        assert!(matches!(
            items[0].kind,
            ItemKind::Open(SpanKind::Slur, None)
        ));
        assert!(matches!(items[5].kind, ItemKind::Close(SpanKind::Slur)));
        assert!(matches!(
            parse("8va( C6/1 8va)")[0].kind,
            ItemKind::Open(SpanKind::Ottava8va, None)
        ));
        assert!(matches!(
            parse("tr( C6/1 tr)")[2].kind,
            ItemKind::Close(SpanKind::Trill)
        ));
    }

    #[test]
    fn chords_tuplets_and_grace_groups() {
        match &event_of(&parse("[D4 F#4 A4]/1!arp")[0]).kind {
            EventSyntaxKind::Chord(p, Some(_)) => assert_eq!(p.len(), 3),
            _ => panic!(),
        }
        for (s, actual, normal) in [
            ("3:2{B4/8 C#5 D5}", 3, 2),
            ("3{B4/8 C#5 D5}", 3, 2),
            ("5{C4/16 D4 E4 F4 G4}", 5, 4),
            ("2 {C5/8. D5}", 2, 3),
        ] {
            match &parse(s)[0].kind {
                ItemKind::Tuplet {
                    actual: a,
                    normal: n,
                    ..
                } => assert_eq!((*a, *n), (actual, normal), "{s}"),
                _ => panic!("{s}"),
            }
        }
        match &parse("3{3{C5/16 D5 E5} F5/8 G5}")[0].kind {
            ItemKind::Tuplet { items, .. } => {
                assert!(matches!(items[0].kind, ItemKind::Tuplet { .. }))
            }
            _ => panic!(),
        }
        match &parse("{C#5/16 D#5} E5/2")[0].kind {
            ItemKind::Grace { events, slashed } => {
                assert_eq!((events.len(), *slashed), (2, false))
            }
            _ => panic!(),
        }
    }

    #[test]
    fn changes_in_the_line() {
        let items = parse("C3/4 <clef=tenor> D4 <bass> E3");
        assert!(matches!(
            items[1].kind,
            ItemKind::Marker(Marker::Clef(Clef::Tenor))
        ));
        assert!(matches!(
            items[3].kind,
            ItemKind::Marker(Marker::Clef(Clef::Bass))
        ));
        assert!(matches!(
            err("C3/4 <clef=soprano> D4"),
            (6, ErrorKind::Unknown { what: "change", .. })
        ));
        assert!(matches!(
            err("C3/4 <clef = bass> D4"),
            (_, ErrorKind::Expected { .. })
        ));
    }

    #[test]
    fn slashed_grace_groups() {
        for s in ["{/C#5/8} D5/4", "{ / C#5/8} D5/4"] {
            assert!(
                matches!(&parse(s)[0].kind, ItemKind::Grace { slashed: true, .. }),
                "{s}"
            );
        }
        assert!(matches!(err("{/} D5/4"), (_, ErrorKind::Expected { .. })));
    }

    #[test]
    fn tuplet_inference_table() {
        let table: Vec<_> = (1..=9).map(inferred_normal).collect();
        assert_eq!(
            table,
            vec![
                None,
                Some(3),
                Some(2),
                Some(3),
                Some(4),
                Some(4),
                Some(4),
                Some(4),
                Some(8)
            ]
        );
    }

    #[test]
    fn dynamics_are_in_angle_brackets() {
        assert!(matches!(
            parse("<ff> C5/4")[0].kind,
            ItemKind::Dynamic(Dynamic::Ff)
        ));
        assert!(matches!(
            parse("<p> cresc( C5/4")[0].kind,
            ItemKind::Dynamic(Dynamic::P)
        ));
        assert!(matches!(
            parse("...<f> C5/4")[0].kind,
            ItemKind::Reminder(Dynamic::F)
        ));
        assert!(matches!(
            parse("... <f> C5/4")[0].kind,
            ItemKind::Reminder(Dynamic::F)
        ));
        assert_eq!(
            err("ff C5/4"),
            (
                1,
                ErrorKind::BareDynamic {
                    found: "ff".into(),
                    write: "<ff>".into()
                }
            )
        );
        assert_eq!(
            err("C5/4 sfz D5"),
            (
                6,
                ErrorKind::BareDynamic {
                    found: "sfz".into(),
                    write: "<sfz>".into()
                }
            )
        );
        assert_eq!(
            err("...f C5/4"),
            (
                1,
                ErrorKind::BareDynamic {
                    found: "...f".into(),
                    write: "...<f>".into()
                }
            )
        );
        assert!(matches!(
            err("...<pizz> C5/4"),
            (4, ErrorKind::Expected { .. })
        ));
        assert!(matches!(
            err("<fzz> C5/4"),
            (1, ErrorKind::Unknown { ref suggestion, .. }) if suggestion.as_deref() == Some("fz")
        ));
    }

    #[test]
    fn pitches_read_in_either_case() {
        let pitch_of = |s: &str| match &event_of(&parse(s)[0]).kind {
            EventSyntaxKind::Note(p, _) => p.pitch.to_string(),
            other => panic!("{other:?}"),
        };
        assert_eq!(pitch_of("c#5/4"), "C#5");
        assert_eq!(pitch_of("bb3/4"), "Bb3");
        assert_eq!(pitch_of("bbb3/4"), "Bbb3");
        assert_eq!(pitch_of("en4"), "En4");
        assert_eq!(pitch_of("fx5"), "Fx5");
        assert!(matches!(
            &event_of(&parse("[d4 f#4 A4]/2")[0]).kind,
            EventSyntaxKind::Chord(p, _) if p.len() == 3
        ));
        assert!(matches!(parse("{a4/8} b4/4")[1].kind, ItemKind::Event(_)));
        assert!(matches!(
            parse("dim( d4/4 dim)")[0].kind,
            ItemKind::Open(SpanKind::Dim, None)
        ));
        assert!(matches!(
            parse("cresc( c5/4")[0].kind,
            ItemKind::Open(SpanKind::Cresc, None)
        ));
        assert!(matches!(parse("d4/4 r")[1].kind, ItemKind::Event(_)));
    }

    #[test]
    fn a_side_before_a_slur_or_hairpin_opening() {
        let items = parse("^cresc( _(C5/4 D5) ^ dim( E5 ^\"solo\" F5");
        assert!(matches!(
            items[0].kind,
            ItemKind::Open(SpanKind::Cresc, Some(Placement::Above))
        ));
        assert!(matches!(
            items[1].kind,
            ItemKind::Open(SpanKind::Slur, Some(Placement::Below))
        ));
        assert!(matches!(
            items[5].kind,
            ItemKind::Open(SpanKind::Dim, Some(Placement::Above))
        ));
        assert!(matches!(&items[7].kind, ItemKind::Text(t) if t.text == "solo"));
        let continued = parse("..._cresc( C5/1");
        assert!(matches!(
            continued[0].kind,
            ItemKind::Continued(SpanKind::Cresc, Some(Placement::Below))
        ));
        for bad in ["^tr( C5/1 tr)", "^cresc) C5/1", "_ped( C5/1"] {
            assert_eq!(err(bad).0, 1, "{bad}");
        }
    }

    #[test]
    fn text_with_placement() {
        let items = parse("<mp> \"dolce\" ^\"solo\" _ \"sotto voce\" A4/2");
        assert!(matches!(&items[1].kind, ItemKind::Text(t) if t.placement.is_none()));
        assert!(
            matches!(&items[2].kind, ItemKind::Text(t) if t.placement == Some(Placement::Above))
        );
        assert!(matches!(&items[3].kind, ItemKind::Text(t) if t.text == "sotto voce"));
    }

    #[test]
    fn length_shorthand_on_notes_chords_and_rests() {
        let items = parse("C5:5/8 [C4 E4]:1/4 r:3/8 s/4");
        let lengths: Vec<Option<Fraction>> = items
            .iter()
            .map(|i| match &event_of(i).kind {
                EventSyntaxKind::Note(_, Some(DurSyntax::Length(l, _)))
                | EventSyntaxKind::Chord(_, Some(DurSyntax::Length(l, _)))
                | EventSyntaxKind::Rest(Some(DurSyntax::Length(l, _))) => Some(*l),
                _ => None,
            })
            .collect();
        assert_eq!(
            lengths,
            vec![
                Some(Fraction::new(5, 8)),
                Some(Fraction::new(1, 4)),
                Some(Fraction::new(3, 8)),
                None
            ]
        );
    }

    #[test]
    fn continuation_markers() {
        let items = parse("...cresc( ...(~F#5/2 ... ped( G5");
        assert!(matches!(parse("(~F#5/2")[1].kind, ItemKind::TieIn));
        assert!(matches!(
            items[0].kind,
            ItemKind::Continued(SpanKind::Cresc, None)
        ));
        assert!(matches!(
            items[1].kind,
            ItemKind::Continued(SpanKind::Slur, None)
        ));
        assert!(matches!(items[2].kind, ItemKind::TieIn));
        assert!(matches!(
            items[4].kind,
            ItemKind::Continued(SpanKind::Pedal, None)
        ));
        assert!(matches!(parse("<p> ~[C4 E4]/2")[1].kind, ItemKind::TieIn));
        assert!(matches!(err("...C5/4"), (1, ErrorKind::Expected { .. })));
        assert!(matches!(
            err("...cresc) C5/4"),
            (1, ErrorKind::Expected { .. })
        ));
        assert_eq!(
            event_of(&parse("C5/4 ~ C5")[0]).connector,
            Some(Connector::Tie)
        );
    }

    #[test]
    fn errors_name_their_column() {
        assert_eq!(err("!stacc C5/1"), (1, ErrorKind::MarkWithoutEvent));
        assert_eq!(err("C5/4D5/4 E5/2"), (5, ErrorKind::NotSeparated));
        assert!(matches!(
            err("C5/1!staccato"),
            (5, ErrorKind::Unknown { what: "mark", .. })
        ));
        assert_eq!(err("C5/1 ! stacc"), (6, ErrorKind::SpaceInsideToken));
        assert!(matches!(err("C5:5"), (3, ErrorKind::Expected { .. })));
        assert!(matches!(err("C5:5/0"), (3, ErrorKind::Expected { .. })));
        assert!(matches!(err("C5/3"), (3, ErrorKind::Expected { .. })));
        assert!(matches!(err("C/4"), (1, ErrorKind::Expected { .. })));
        assert!(matches!(err("cresc D5/4"), (7, ErrorKind::Expected { .. })));
        assert!(matches!(
            err("loud D5/4"),
            (
                1,
                ErrorKind::Unknown {
                    what: "rest or span",
                    ..
                }
            )
        ));
        assert!(matches!(err("r/4~"), (4, ErrorKind::Expected { .. })));
        assert!(matches!(
            err("3{C5/8 D5 E5"),
            (_, ErrorKind::Expected { .. })
        ));
        assert!(matches!(err("1{C5/4}"), (1, ErrorKind::Expected { .. })));
        assert!(matches!(
            err("C5/4 ~foo"),
            (
                6,
                ErrorKind::Unknown {
                    what: "connector",
                    ..
                }
            )
        ));
    }
}
