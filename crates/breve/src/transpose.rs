//! Transposing a score, or some of its bars and parts (`docs/transpose.md`).

use std::collections::{HashMap, HashSet};

use crate::edit::Part;
use crate::model::{
    Accidental, BarRange, ChordItem, Connector, EventId, EventKind, Interval, Key, Pitch, Root,
    Score, StaffId,
};
use crate::validate::validate;

/// Which bars and parts an operation applies to: no `bars` is every bar, and
/// no `parts` every staff.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Selection {
    pub bars: Option<BarRange>,
    pub parts: Vec<Part>,
}

impl Selection {
    /// The whole score.
    pub fn all() -> Selection {
        Selection::default()
    }

    /// The indexes of the bars selected, in order; an error names a range
    /// with no bars.
    pub fn bar_indexes(&self, score: &Score) -> Result<Vec<usize>, String> {
        let Some(range) = &self.bars else {
            return Ok((0..score.bars().len()).collect());
        };
        let movement = score
            .movement_ranges()
            .into_iter()
            .enumerate()
            .find(|(k, _)| match score.movements().get(*k) {
                Some(m) => m.number == range.movement,
                None => range.movement == 1,
            })
            .map(|(_, r)| r)
            .ok_or_else(|| format!("no movement {}", range.movement))?;
        let found: Vec<usize> = movement
            .filter(|&i| range.bars.contains(&score.bars()[i].number))
            .collect();
        if found.is_empty() {
            return Err(format!(
                "no bar numbered {} to {}",
                range.bars.start(),
                range.bars.end()
            ));
        }
        Ok(found)
    }

    /// Whether a voice of a staff is selected.
    pub fn covers(&self, staff: StaffId, voice: u8) -> bool {
        self.parts.is_empty()
            || self.parts.iter().any(|p| match *p {
                Part::Staff(s) => s == staff,
                Part::Voice(s, v) => s == staff && v == voice,
            })
    }
}

/// A transposition refused: a note it cannot write, or a selection or result
/// that does not stand.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TransposeError {
    /// The bar's number as written.
    pub bar: Option<u32>,
    /// The staff's label: `Vn`, `Pf.R`.
    pub part: Option<String>,
    /// The note as it was before transposing.
    pub note: Option<Pitch>,
    pub message: String,
}

impl TransposeError {
    fn new(message: impl Into<String>) -> TransposeError {
        TransposeError {
            bar: None,
            part: None,
            note: None,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for TransposeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(b) = self.bar {
            write!(f, "bar {b}")?;
            if let Some(p) = &self.part {
                write!(f, ", {p}")?;
            }
            f.write_str(": ")?;
        }
        f.write_str(&self.message)
    }
}

/// The score with the selection moved by `by`: notes, chords and grace notes
/// of the selected parts, and with every staff selected, the bars' keys and
/// chord symbols. Refused, with every note it cannot write, if any pitch
/// leaves octaves 0–9.
pub fn transpose(
    score: &Score,
    by: Interval,
    within: &Selection,
) -> Result<Score, Vec<TransposeError>> {
    let bars = within
        .bar_indexes(score)
        .map_err(|e| vec![TransposeError::new(e)])?;
    let whole = within.parts.is_empty();
    let mut out = score.clone();
    let mut errors = Vec::new();
    let mut moved = HashSet::new();
    for &index in &bars {
        let bar = &score.bars()[index];
        let (key, steps, semis) = bar.key.transposed(by);
        for voice in &bar.voices {
            if !within.covers(voice.staff, voice.number) {
                continue;
            }
            moved.extend(voice.events());
            for pitch in move_events(&mut out, &voice.events(), steps, semis) {
                errors.push(TransposeError {
                    bar: Some(bar.number),
                    part: Some(score.staff_label(voice.staff)),
                    note: Some(pitch),
                    message: format!("{pitch} moved {by} leaves the octaves Breve writes (0–9)"),
                });
            }
        }
        if whole {
            let moved = &mut out.bars[index];
            moved.key = key;
            for (_, item) in &mut moved.chords {
                if let ChordItem::Symbol(symbol) = item {
                    symbol.root = move_root(symbol.root, steps, semis);
                    if let Some(bass) = &mut symbol.bass {
                        *bass = move_root(*bass, steps, semis);
                    }
                }
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    follow_ties(score, &mut out, &moved);
    let problems = validate(&out);
    if problems.is_empty() {
        return Ok(out);
    }
    Err(problems
        .iter()
        .map(|p| TransposeError {
            bar: Some(out.bars()[p.bar(&out)].number),
            ..TransposeError::new(p.kind.to_string())
        })
        .collect())
}

/// The score with each staff in `shift` moved to written pitch, for drawing:
/// notes only, keeping any pitch that cannot move. Keys and chord symbols
/// are left to the writer.
pub(crate) fn written(score: &Score, shift: &HashMap<StaffId, Interval>) -> Score {
    let mut out = score.clone();
    for bar in score.bars() {
        for voice in &bar.voices {
            let Some(by) = shift.get(&voice.staff) else {
                continue;
            };
            let (_, steps, semis) = bar.key.transposed(*by);
            move_events(&mut out, &voice.events(), steps, semis);
        }
    }
    out
}

/// Gives a note tied from a moved note the same spelling, where the two
/// bars' keys moved their letters differently (one re-spelled past seven
/// accidentals). Both ends must have moved.
fn follow_ties(score: &Score, out: &mut Score, moved: &HashSet<EventId>) {
    let mut sequences: HashMap<(StaffId, u8), Vec<EventId>> = HashMap::new();
    for bar in score.bars() {
        for voice in &bar.voices {
            sequences
                .entry((voice.staff, voice.number))
                .or_default()
                .extend(voice.events());
        }
    }
    for ids in sequences.values() {
        for pair in ids.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            if score.event(from).connector != Some(Connector::Tie)
                || !moved.contains(&from)
                || !moved.contains(&to)
            {
                continue;
            }
            let pairs: Vec<(Pitch, Pitch)> = pitches(&score.event(from).kind)
                .into_iter()
                .zip(pitches(&out.events[from.index()].kind))
                .collect();
            let before = pitches(&score.event(to).kind);
            let mut after = pitches(&out.events[to.index()].kind);
            for (b, a) in before.iter().zip(after.iter_mut()) {
                if let Some((_, spelled)) = pairs.iter().find(|(old, _)| old == b) {
                    *a = *spelled;
                }
            }
            match &mut out.events[to.index()].kind {
                EventKind::Note { pitch, .. } => *pitch = after[0],
                EventKind::Chord { pitches, .. } => *pitches = after,
                _ => {}
            }
        }
    }
}

fn pitches(kind: &EventKind) -> Vec<Pitch> {
    match kind {
        EventKind::Note { pitch, .. } => vec![*pitch],
        EventKind::Chord { pitches, .. } => pitches.clone(),
        _ => Vec::new(),
    }
}

/// Moves the events' pitches in `out`, returning those that cannot move,
/// which are left as they were.
fn move_events(out: &mut Score, ids: &[EventId], steps: i32, semis: i32) -> Vec<Pitch> {
    let mut failed = Vec::new();
    for &id in ids {
        let pitches: Vec<&mut Pitch> = match &mut out.events[id.index()].kind {
            EventKind::Note { pitch, .. } => vec![pitch],
            EventKind::Chord { pitches, .. } => pitches.iter_mut().collect(),
            _ => Vec::new(),
        };
        for p in pitches {
            match move_pitch(*p, steps, semis) {
                Some(moved) => *p = moved,
                None => failed.push(*p),
            }
        }
    }
    failed
}

/// The pitch moved, on the interval's letter when no more than a double
/// sharp or flat writes it, otherwise on the letter next to it. A forced
/// natural stays forced when the new pitch is natural too.
fn move_pitch(p: Pitch, steps: i32, semis: i32) -> Option<Pitch> {
    let moved = p
        .shift(steps, semis)
        .or_else(|| p.shift(steps + 1, semis))
        .or_else(|| p.shift(steps - 1, semis))?;
    if p.accidental() == Some(Accidental::Natural) && moved.accidental().is_none() {
        return Pitch::new(moved.step(), Some(Accidental::Natural), moved.octave());
    }
    Some(moved)
}

/// A chord symbol's root or bass moved, on the letter next to the
/// interval's where a chord symbol's single sharp or flat cannot write it.
fn move_root(root: Root, steps: i32, semis: i32) -> Root {
    let pitch = Pitch::new(root.step, root.accidental, 4).expect("octave 4");
    [steps, steps + 1, steps - 1, steps + 2, steps - 2]
        .into_iter()
        .filter_map(|s| pitch.shift(s, semis))
        .find(|p| {
            !matches!(
                p.accidental(),
                Some(Accidental::DoubleSharp | Accidental::DoubleFlat)
            )
        })
        .map_or(root, |p| Root {
            step: p.step(),
            accidental: p.accidental(),
        })
}

impl Key {
    /// The interval from this key's tonic to `to`'s: up when `up` is
    /// `Some(true)`, down when `Some(false)`, otherwise the nearer way, and up
    /// for a tritone. Refused when the keys differ in mode.
    pub fn interval_to(self, to: Key, up: Option<bool>) -> Result<Interval, String> {
        if self.is_minor() != to.is_minor() {
            let mode = |k: Key| if k.is_minor() { "minor" } else { "major" };
            return Err(format!(
                "{self} is {}, so the key to move to must be {} too, not {to}",
                mode(self),
                mode(self),
            ));
        }
        let from = Pitch::new(self.tonic(), self.accidental(), 4).expect("octave 4");
        let letters = (to.tonic().index() - from.step().index()).rem_euclid(7);
        let target = Pitch::new(to.tonic(), to.accidental(), 4)
            .expect("octave 4")
            .semitone();
        let semis = target - from.semitone()
            + if to.tonic().index() < from.step().index() {
                12
            } else {
                0
            };
        let (rise, fall) = if letters == 0 {
            match semis {
                0 => ((0, 0), (0, 0)),
                s if s > 0 => ((0, s), (-7, s - 12)),
                s => ((7, s + 12), (0, s)),
            }
        } else {
            ((letters, semis), (letters - 7, semis - 12))
        };
        let (steps, semis) = match up {
            Some(true) => rise,
            Some(false) => fall,
            None if rise.1.abs() <= fall.1.abs() => rise,
            None => fall,
        };
        Interval::from_steps(steps, semis)
            .ok_or_else(|| format!("no interval moves {self} to {to}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &str) -> Key {
        s.parse().unwrap()
    }

    fn to(from: &str, target: &str, up: Option<bool>) -> String {
        key(from)
            .interval_to(key(target), up)
            .map(|i| i.to_string())
            .unwrap_or_else(|e| e)
    }

    #[test]
    fn intervals_between_keys() {
        assert_eq!(to("C", "D", None), "+M2");
        assert_eq!(to("C", "Bb", None), "-M2");
        assert_eq!(to("C", "Bb", Some(true)), "+m7");
        assert_eq!(to("C", "A", None), "-m3");
        assert_eq!(to("C", "F#", None), "+A4");
        assert_eq!(to("C", "Gb", None), "+d5");
        assert_eq!(to("C", "Gb", Some(false)), "-A4");
        assert_eq!(to("Bb", "Eb", None), "+P4");
        assert_eq!(to("Am", "Em", None), "-P4");
        assert_eq!(to("C", "C", None), "+P1");
        assert_eq!(to("C", "C#", None), "+A1");
        assert_eq!(to("C", "C#", Some(false)), "-d8");
        assert_eq!(to("C", "Cb", None), "-A1");
        assert!(to("C", "Am", None).contains("major"));
    }

    #[test]
    fn pitches_move_and_fall_back_to_a_letter_that_writes_them() {
        let p = |s: &str| s.parse::<Pitch>().unwrap();
        let m = |s: &str, steps, semis| move_pitch(p(s), steps, semis).map(|p| p.to_string());
        assert_eq!(m("C4", 1, 2).as_deref(), Some("D4"));
        assert_eq!(m("Bx4", 1, 3).as_deref(), Some("Dx5"));
        assert_eq!(m("Gn4", 1, 2).as_deref(), Some("An4"));
        assert_eq!(m("Bn4", 1, 2).as_deref(), Some("C#5"));
        assert_eq!(m("G9", 7, 12), None);
    }

    #[test]
    fn chord_roots_keep_to_one_sharp_or_flat() {
        let r = |step, accidental| Root { step, accidental };
        use crate::model::Step;
        let up = |root: Root, by: &str| {
            let i: Interval = by.parse().unwrap();
            move_root(root, i.steps(), i.semitones()).to_string()
        };
        assert_eq!(up(r(Step::C, None), "+M2"), "D");
        assert_eq!(up(r(Step::B, Some(Accidental::Sharp)), "+M2"), "D");
        assert_eq!(up(r(Step::F, Some(Accidental::Flat)), "-M2"), "D");
        assert_eq!(up(r(Step::E, Some(Accidental::Sharp)), "+A1"), "F#");
    }
}
