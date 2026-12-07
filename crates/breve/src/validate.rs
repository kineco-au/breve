//! The checks of `SPEC.md` section 16 that need the whole score (story 012).

use std::collections::HashMap;
use std::fmt;

use crate::model::{
    Anchor, Connector, Duration, EventId, EventKind, FormError, Fraction, Mark, Marker, Meter,
    Pitch, Place, Score, SpanKind, SpanLine, StaffId, Tremolo, VoiceItem,
};

/// A rule broken, and where in the model.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Problem {
    pub site: Site,
    pub kind: ProblemKind,
}

/// A place in the model. Bars are indexes into [`Score::bars`], not numbers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Site {
    Bar(usize),
    Voice {
        bar: usize,
        staff: StaffId,
        voice: u8,
    },
    Event(EventId),
    /// A `tempo:`, `chords:` or `dyn:` position.
    Beat {
        bar: usize,
        line: BeatLine,
        offset: Fraction,
    },
    /// One end of a span, by index into [`Score::spans`].
    Span {
        index: usize,
        end: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BeatLine {
    Tempo,
    Chords,
    Dyn { staff: StaffId, voice: u8 },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ProblemKind {
    /// A voice's durations do not add up to its bar's length: `len=` if the
    /// bar has one, otherwise the meter's.
    WrongLength {
        found: Fraction,
        expected: Fraction,
        meter: Meter,
        len: Option<Fraction>,
    },
    BarNotIncreasing {
        number: u32,
        previous: u32,
    },
    /// `bar 0` anywhere but first.
    PickupNotFirst,
    BarRestNotAlone,
    /// A tie to a note or chord with no pitch in common.
    TieMismatch,
    /// A tie to a rest, spacer or `R`.
    TieToRest,
    /// `~gliss` or `~port` to a rest, spacer or `R`.
    ConnectorToRest(Connector),
    /// A tremolo mark on a rest or grace note, or two on one event.
    TremoloNotOnNote,
    /// A measured tremolo whose value does not fit at least twice, exactly,
    /// into the note's written length.
    TremoloTooSlow(Tremolo),
    /// `beat` counts from 1, as written.
    BeatOutsideBar {
        beat: Fraction,
    },
    /// The same item twice at one beat of a `tempo:`, `chords:` or `dyn:`
    /// line.
    Repeated,
    /// Repeats, endings or jumps that cannot be played.
    Form(FormError),
    /// A connector, or a span, from one movement into the next; the other end
    /// is at this bar index.
    CrossesMovement {
        to: usize,
    },
    /// A pitched note on a percussion staff, or a hit on a pitched one.
    WrongStaffKind,
    /// A hit at a place with no sound.
    NoSound(Place),
    /// What a percussion staff does not take: `~gliss`, `!tr`, `8va(`, a
    /// clef change to or from percussion.
    NotOnPercussion(&'static str),
}

impl Problem {
    /// The index of the bar the problem is in.
    pub fn bar(&self, score: &Score) -> usize {
        match self.site {
            Site::Bar(bar) | Site::Voice { bar, .. } | Site::Beat { bar, .. } => bar,
            Site::Event(id) => score.event(id).at.bar,
            Site::Span { index, end } => {
                let span = &score.spans()[index];
                match if end { span.end } else { Some(span.start) } {
                    Some(Anchor::Event(id)) => score.event(id).at.bar,
                    Some(Anchor::Beat { bar, .. }) => bar,
                    Some(Anchor::Before(_)) | None => 0,
                }
            }
        }
    }
}

/// Every problem in the score, in bar order.
pub fn validate(score: &Score) -> Vec<Problem> {
    let mut problems = Vec::new();
    bar_numbers(score, &mut problems);
    lengths(score, &mut problems);
    connectors(score, &mut problems);
    tremolos(score, &mut problems);
    spans(score, &mut problems);
    positions(score, &mut problems);
    form(score, &mut problems);
    percussion(score, &mut problems);
    problems.sort_by_key(|p| p.bar(score));
    problems
}

/// Tremolo marks and groups (section 14): on notes and chords, at a value
/// that divides the written length.
fn tremolos(score: &Score, out: &mut Vec<Problem>) {
    fn fits(tremolo: Tremolo, written: Option<Duration>) -> bool {
        match (tremolo, written) {
            (Tremolo::Unmeasured, _) => true,
            (Tremolo::Measured(v), Some(d)) => {
                let n = d.length() / v.length();
                n.denom() == 1 && n.numer() >= 2
            }
            (Tremolo::Measured(_), None) => false,
        }
    }
    fn groups(
        score: &Score,
        items: &[VoiceItem],
        grace: &mut Vec<EventId>,
        out: &mut Vec<Problem>,
    ) {
        for item in items {
            match item {
                VoiceItem::Grace(g) => grace.extend(&g.events),
                VoiceItem::Tuplet(t) => {
                    if let Some(tremolo) = t.tremolo {
                        let first = t.items.iter().find_map(|i| match i {
                            VoiceItem::Event(id) => Some(*id),
                            _ => None,
                        });
                        if let Some(id) = first
                            && !fits(tremolo, score.event(id).kind.duration())
                        {
                            out.push(Problem {
                                site: Site::Event(id),
                                kind: ProblemKind::TremoloTooSlow(tremolo),
                            });
                        }
                    }
                    groups(score, &t.items, grace, out);
                }
                _ => {}
            }
        }
    }
    let mut grace = Vec::new();
    for bar in score.bars() {
        for voice in &bar.voices {
            groups(score, &voice.items, &mut grace, out);
        }
    }
    for (i, e) in score.events().iter().enumerate() {
        let marks: Vec<Tremolo> = e.marks.iter().filter_map(|m| m.tremolo()).collect();
        let Some(&tremolo) = marks.first() else {
            continue;
        };
        let id = EventId(i as u32);
        let kind = if marks.len() > 1 || !e.kind.is_sounding() || grace.contains(&id) {
            ProblemKind::TremoloNotOnNote
        } else if !fits(tremolo, e.kind.duration()) {
            ProblemKind::TremoloTooSlow(tremolo)
        } else {
            continue;
        };
        out.push(Problem {
            site: Site::Event(id),
            kind,
        });
    }
}

/// Repeats, endings and jumps, in a full score; a fragment may cut them.
fn form(score: &Score, out: &mut Vec<Problem>) {
    if score.header().is_none() {
        return;
    }
    let found = crate::model::score_repeats(score)
        .err()
        .or_else(|| crate::model::score_jumps(score).err());
    if let Some((bar, error)) = found {
        out.push(Problem {
            site: Site::Bar(bar),
            kind: ProblemKind::Form(error),
        });
    }
}

fn bar_numbers(score: &Score, out: &mut Vec<Problem>) {
    for (i, pair) in score.bars().windows(2).enumerate() {
        if score.starts_movement(i + 1) {
            continue;
        }
        let (previous, number) = (pair[0].number, pair[1].number);
        let kind = if number == 0 {
            ProblemKind::PickupNotFirst
        } else if number <= previous {
            ProblemKind::BarNotIncreasing { number, previous }
        } else {
            continue;
        };
        out.push(Problem {
            site: Site::Bar(i + 1),
            kind,
        });
    }
}

fn lengths(score: &Score, out: &mut Vec<Problem>) {
    let timing = score.timing();
    for (index, bar) in score.bars().iter().enumerate() {
        for voice in &bar.voices {
            let events = voice.events();
            if events.is_empty() {
                continue;
            }
            if events.len() > 1
                && let Some(&r) = events
                    .iter()
                    .find(|&&id| score.event(id).kind == EventKind::BarRest)
            {
                out.push(Problem {
                    site: Site::Event(r),
                    kind: ProblemKind::BarRestNotAlone,
                });
                continue;
            }
            let found = events
                .iter()
                .fold(Fraction::ZERO, |sum, &id| sum + timing.event(id).length);
            if found != bar.length() {
                out.push(Problem {
                    site: Site::Voice {
                        bar: index,
                        staff: voice.staff,
                        voice: voice.number,
                    },
                    kind: ProblemKind::WrongLength {
                        found,
                        expected: bar.length(),
                        meter: bar.meter,
                        len: bar.len,
                    },
                });
            }
        }
    }
}

/// What a tie matches its notes by: each pitch as spelled, or each place.
fn pitches(kind: &EventKind) -> Option<Vec<String>> {
    match kind {
        EventKind::Note { pitch, .. } => Some(vec![pitch.to_string()]),
        EventKind::Chord { pitches, .. } => Some(pitches.iter().map(Pitch::to_string).collect()),
        EventKind::Hit { hits, .. } => Some(hits.iter().map(|h| h.place.to_string()).collect()),
        _ => None,
    }
}

/// Percussion staves (section 7): hits only, each with a sound, and none of
/// what a pitched staff alone takes.
fn percussion(score: &Score, out: &mut Vec<Problem>) {
    for (i, event) in score.events().iter().enumerate() {
        let id = EventId(i as u32);
        let mut problem = |kind| {
            out.push(Problem {
                site: Site::Event(id),
                kind,
            })
        };
        let clef = score.percussion_clef(event.at.staff);
        match (&event.kind, clef) {
            (EventKind::Hit { .. }, None)
            | (EventKind::Note { .. } | EventKind::Chord { .. }, Some(_)) => {
                problem(ProblemKind::WrongStaffKind);
                continue;
            }
            (EventKind::Hit { hits, .. }, Some(_)) => {
                if let Some(h) = hits
                    .iter()
                    .find(|h| score.sound(event.at.staff, h.place).is_none())
                {
                    problem(ProblemKind::NoSound(h.place));
                }
            }
            _ => {}
        }
        if clef.is_none() {
            continue;
        }
        if let Some(c @ (Connector::Gliss | Connector::Port)) = event.connector {
            problem(ProblemKind::NotOnPercussion(c.token()));
        }
        for mark in &event.marks {
            if matches!(mark, Mark::Tr | Mark::Turn | Mark::Mord | Mark::Arp) {
                problem(ProblemKind::NotOnPercussion(match mark {
                    Mark::Tr => "!tr",
                    Mark::Turn => "!turn",
                    Mark::Mord => "!mord",
                    _ => "!arp",
                }));
            }
        }
    }
    for (index, span) in score.spans().iter().enumerate() {
        let name = match span.kind {
            SpanKind::Ottava8va => "8va(",
            SpanKind::Ottava8vb => "8vb(",
            _ => continue,
        };
        let staff = match span.start {
            Anchor::Event(id) => score.event(id).at.staff,
            Anchor::Before(SpanLine::Notes { staff, .. }) => staff,
            _ => continue,
        };
        if score.percussion_clef(staff).is_some() {
            out.push(Problem {
                site: Site::Span { index, end: false },
                kind: ProblemKind::NotOnPercussion(name),
            });
        }
    }
    for (s, staff) in score.staves().iter().enumerate() {
        let id = StaffId::from_index(s);
        let percussion = score.percussion_clef(id).is_some();
        let sounds = score.instruments()[staff.instrument].sounds.is_some();
        if percussion && sounds {
            out.push(Problem {
                site: Site::Bar(0),
                kind: ProblemKind::NotOnPercussion("sounds="),
            });
        }
        for (b, bar) in score.bars().iter().enumerate() {
            let Some(voice) = bar.voice(id, 1) else {
                continue;
            };
            let changes = voice.items.iter().any(|i| {
                matches!(i, VoiceItem::Marker(Marker::Clef(c)) if c.is_percussion() != percussion)
            });
            if changes {
                out.push(Problem {
                    site: Site::Voice {
                        bar: b,
                        staff: id,
                        voice: 1,
                    },
                    kind: ProblemKind::NotOnPercussion("a clef change to or from percussion"),
                });
            }
        }
    }
}

/// Ties and connectors reach the next event of their voice, across bars.
fn connectors(score: &Score, out: &mut Vec<Problem>) {
    let mut sequences: HashMap<(StaffId, u8), Vec<EventId>> = HashMap::new();
    for bar in score.bars() {
        for voice in &bar.voices {
            sequences
                .entry((voice.staff, voice.number))
                .or_default()
                .extend(voice.events());
        }
    }
    let mut found = Vec::new();
    for ids in sequences.values() {
        for pair in ids.windows(2) {
            let (from, to) = (score.event(pair[0]), score.event(pair[1]));
            let Some(connector) = from.connector else {
                continue;
            };
            if crosses(score, from.at.bar, to.at.bar) {
                found.push(Problem {
                    site: Site::Event(pair[0]),
                    kind: ProblemKind::CrossesMovement { to: to.at.bar },
                });
                continue;
            }
            let kind = match (connector, pitches(&from.kind), pitches(&to.kind)) {
                (Connector::Tie, _, None) => ProblemKind::TieToRest,
                (Connector::Tie, Some(a), Some(b)) if !a.iter().any(|p| b.contains(p)) => {
                    ProblemKind::TieMismatch
                }
                (Connector::Gliss | Connector::Port, _, None) => {
                    ProblemKind::ConnectorToRest(connector)
                }
                _ => continue,
            };
            found.push(Problem {
                site: Site::Event(pair[0]),
                kind,
            });
        }
    }
    found.sort_by_key(|p| match p.site {
        Site::Event(id) => id,
        _ => unreachable!(),
    });
    out.extend(found);
}

/// Whether two bars are in different movements.
fn crosses(score: &Score, a: usize, b: usize) -> bool {
    let movement = |bar| score.movement_of(bar).map(|m| m.number);
    !score.movements().is_empty() && movement(a) != movement(b)
}

/// Spans that open in one movement and close in another.
fn spans(score: &Score, out: &mut Vec<Problem>) {
    let bar = |a: Anchor| match a {
        Anchor::Event(id) => Some(score.event(id).at.bar),
        Anchor::Beat { bar, .. } => Some(bar),
        Anchor::Before(_) => None,
    };
    for (index, span) in score.spans().iter().enumerate() {
        if let (Some(a), Some(b)) = (bar(span.start), span.end.and_then(bar))
            && crosses(score, a, b)
        {
            out.push(Problem {
                site: Site::Span { index, end: false },
                kind: ProblemKind::CrossesMovement { to: b },
            });
        }
    }
}

fn positions(score: &Score, out: &mut Vec<Problem>) {
    let bars = score.bars();
    let outside = |bar: usize, offset: Fraction| {
        let b = &bars[bar];
        (offset >= b.length()).then(|| ProblemKind::BeatOutsideBar {
            beat: offset / b.meter.beat_length() + Fraction::ONE,
        })
    };
    for (index, bar) in bars.iter().enumerate() {
        let repeated = |line: BeatLine, offset: Fraction| Problem {
            site: Site::Beat {
                bar: index,
                line,
                offset,
            },
            kind: ProblemKind::Repeated,
        };
        for (k, item) in bar.tempo.iter().enumerate() {
            if bar.tempo[..k].contains(item) {
                out.push(repeated(BeatLine::Tempo, item.0));
            }
        }
        for (k, item) in bar.chords.iter().enumerate() {
            if bar.chords[..k].contains(item) {
                out.push(repeated(BeatLine::Chords, item.0));
            }
        }
        for voice in &bar.voices {
            for (k, item) in voice.dynamics.iter().enumerate() {
                if voice.dynamics[..k].contains(item) {
                    let line = BeatLine::Dyn {
                        staff: voice.staff,
                        voice: voice.number,
                    };
                    out.push(repeated(line, item.0));
                }
            }
        }
        let mut beat_lines: Vec<(BeatLine, Fraction)> = Vec::new();
        beat_lines.extend(bar.tempo.iter().map(|(o, _)| (BeatLine::Tempo, *o)));
        beat_lines.extend(bar.chords.iter().map(|(o, _)| (BeatLine::Chords, *o)));
        for voice in &bar.voices {
            let line = BeatLine::Dyn {
                staff: voice.staff,
                voice: voice.number,
            };
            beat_lines.extend(voice.dynamics.iter().map(|(o, _)| (line, *o)));
        }
        let mut seen = Vec::new();
        for (line, offset) in beat_lines {
            if seen.contains(&(line, offset)) {
                continue;
            }
            seen.push((line, offset));
            if let Some(kind) = outside(index, offset) {
                out.push(Problem {
                    site: Site::Beat {
                        bar: index,
                        line,
                        offset,
                    },
                    kind,
                });
            }
        }
    }
    for (index, span) in score.spans().iter().enumerate() {
        for (end, anchor) in [(false, Some(span.start)), (true, span.end)] {
            if let Some(Anchor::Beat { bar, offset, .. }) = anchor
                && let Some(kind) = outside(bar, offset)
            {
                out.push(Problem {
                    site: Site::Span { index, end },
                    kind,
                });
            }
        }
    }
}

/// A length in words: `a whole note`, `2 whole notes`, `3/4 of a whole note`.
fn wholes(length: Fraction) -> String {
    if length == Fraction::ONE {
        "a whole note".into()
    } else if length.denom() == 1 {
        format!("{length} whole notes")
    } else {
        format!("{length} of a whole note")
    }
}

/// A beat as written after `@`: `3`, `2.5`, `1+1/3`.
pub(crate) fn beat_text(beat: Fraction) -> String {
    let whole = beat.numer().div_euclid(beat.denom());
    let part = beat - Fraction::from_integer(whole);
    if part.is_zero() {
        return whole.to_string();
    }
    let mut den = part.denom();
    let (mut twos, mut fives) = (0u32, 0u32);
    while den % 2 == 0 {
        den /= 2;
        twos += 1;
    }
    while den % 5 == 0 {
        den /= 5;
        fives += 1;
    }
    if den == 1 {
        let digits = twos.max(fives);
        let scaled = part * Fraction::from_integer(10i64.pow(digits));
        format!(
            "{whole}.{:0>width$}",
            scaled.numer(),
            width = digits as usize
        )
    } else {
        format!("{whole}+{part}")
    }
}

impl fmt::Display for ProblemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProblemKind::WrongLength {
                found,
                expected,
                meter,
                len,
            } => {
                let by = match len {
                    Some(len) => format!("len={len}"),
                    None => format!("meter={meter}"),
                };
                write!(
                    f,
                    "the voice lasts {}, but the bar lasts {} ({by})",
                    wholes(*found),
                    wholes(*expected)
                )
            }
            ProblemKind::BarNotIncreasing { number, previous } => {
                write!(
                    f,
                    "bar {number} follows bar {previous}; bar numbers must increase"
                )
            }
            ProblemKind::PickupNotFirst => {
                f.write_str("only the first bar of a movement may be bar 0")
            }
            ProblemKind::CrossesMovement { .. } => {
                f.write_str("ties, connectors and spans end in the movement they start in")
            }
            ProblemKind::WrongStaffKind => f.write_str(
                "a percussion staff holds places such as G5x, and a pitched staff pitches",
            ),
            ProblemKind::NoSound(p) => write!(f, "{p} has no sound on this staff"),
            ProblemKind::NotOnPercussion(what) => {
                write!(f, "a percussion staff does not take {what}")
            }
            ProblemKind::BarRestNotAlone => f.write_str("R shares its line with another event"),
            ProblemKind::TieMismatch => f.write_str("a tie joins notes of different pitch"),
            ProblemKind::TieToRest => f.write_str("a tie reaches a rest, not a note"),
            ProblemKind::ConnectorToRest(c) => {
                write!(f, "{} reaches a rest, not a note", c.token())
            }
            ProblemKind::TremoloNotOnNote => {
                f.write_str("a tremolo goes on a note or chord, once, and not on a grace note")
            }
            ProblemKind::TremoloTooSlow(t) => write!(
                f,
                "trem{} must fit at least twice, exactly, into the note it repeats",
                t.suffix()
            ),
            ProblemKind::BeatOutsideBar { beat } => {
                write!(f, "@{} falls outside the bar", beat_text(*beat))
            }
            ProblemKind::Repeated => f.write_str("the same item twice at one beat"),
            ProblemKind::Form(e) => e.fmt(f),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl std::error::Error for Problem {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beats_print_as_written() {
        let t = |n, d| beat_text(Fraction::new(n, d));
        assert_eq!(t(3, 1), "3");
        assert_eq!(t(5, 2), "2.5");
        assert_eq!(t(13, 4), "3.25");
        assert_eq!(t(4, 3), "1+1/3");
        assert_eq!(t(21, 20), "1.05");
    }
}
