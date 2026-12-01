//! Which accidentals print: Breve spells every pitch in full, a score prints a
//! sign only where the key or the bar so far does not already give it.

use std::collections::HashMap;

use super::fifths;
use crate::model::{
    Accidental, Connector, EventId, EventKind, Key, Pitch, Score, StaffId, Step, Timing,
};

/// `accid` (printed) and `accid.ges` (sounding only) for one note.
type Shown = (Option<&'static str>, Option<&'static str>);

/// What prints for each note of each event, by event and index in its chord.
pub(crate) struct Accidentals {
    notes: HashMap<(EventId, usize), Shown>,
}

/// How many semitones the key alters each step by.
fn key_alter(fifths: i32, step: Step) -> i32 {
    const SHARPS: [Step; 7] = [
        Step::F,
        Step::C,
        Step::G,
        Step::D,
        Step::A,
        Step::E,
        Step::B,
    ];
    const FLATS: [Step; 7] = [
        Step::B,
        Step::E,
        Step::A,
        Step::D,
        Step::G,
        Step::C,
        Step::F,
    ];
    if fifths > 0 && SHARPS[..fifths.min(7) as usize].contains(&step) {
        1
    } else if fifths < 0 && FLATS[..(-fifths).min(7) as usize].contains(&step) {
        -1
    } else {
        0
    }
}

fn printed(alter: i32) -> &'static str {
    match alter {
        -2 => "ff",
        -1 => "f",
        1 => "s",
        2 => "x",
        _ => "n",
    }
}

fn sounding(alter: i32) -> Option<&'static str> {
    match alter {
        -2 => Some("ff"),
        -1 => Some("f"),
        1 => Some("s"),
        2 => Some("ss"),
        _ => None,
    }
}

fn pitches(kind: &EventKind) -> &[Pitch] {
    match kind {
        EventKind::Note { pitch, .. } => std::slice::from_ref(pitch),
        EventKind::Chord { pitches, .. } => pitches,
        _ => &[],
    }
}

impl Accidentals {
    /// `key` gives the key each bar's staff is drawn in.
    pub fn new(
        score: &Score,
        timing: &Timing,
        next: &HashMap<EventId, EventId>,
        key: &dyn Fn(usize, StaffId) -> Key,
    ) -> Accidentals {
        let tied_from: HashMap<EventId, EventId> = next
            .iter()
            .filter(|(from, _)| score.event(**from).connector == Some(Connector::Tie))
            .map(|(from, to)| (*to, *from))
            .collect();
        let mut notes = HashMap::new();
        for (index, bar) in score.bars().iter().enumerate() {
            let mut staves: HashMap<_, Vec<EventId>> = HashMap::new();
            for voice in &bar.voices {
                staves
                    .entry(voice.staff)
                    .or_default()
                    .extend(voice.events());
            }
            for (staff, ids) in staves.iter_mut() {
                let key = fifths(key(index, *staff));
                ids.sort_by_key(|id| (timing.event(*id).onset, *id));
                let mut state: HashMap<(Step, u8), i32> = HashMap::new();
                for &id in ids.iter() {
                    let tied = tied_from
                        .get(&id)
                        .map(|from| pitches(&score.event(*from).kind))
                        .unwrap_or(&[]);
                    for (k, p) in pitches(&score.event(id).kind).iter().enumerate() {
                        let alter = p.accidental().map_or(0, Accidental::alter);
                        let slot = (p.step(), p.octave());
                        let current = *state.get(&slot).unwrap_or(&key_alter(key, p.step()));
                        let shown = if p.accidental() == Some(Accidental::Natural) {
                            state.insert(slot, 0);
                            (Some("n"), None)
                        } else if tied.contains(p) {
                            (None, sounding(alter))
                        } else if alter != current {
                            state.insert(slot, alter);
                            (Some(printed(alter)), None)
                        } else {
                            (None, sounding(alter))
                        };
                        notes.insert((id, k), shown);
                    }
                }
            }
        }
        Accidentals { notes }
    }

    pub fn of(&self, id: EventId, k: usize) -> Shown {
        self.notes.get(&(id, k)).copied().unwrap_or((None, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn shown(text: &str) -> Vec<Shown> {
        let score = parse(text).unwrap();
        let timing = score.timing();
        let mut next = HashMap::new();
        for w in (0..score.events().len()).collect::<Vec<_>>().windows(2) {
            next.insert(EventId(w[0] as u32), EventId(w[1] as u32));
        }
        let a = Accidentals::new(&score, &timing, &next, &|bar, _| score.bars()[bar].key);
        (0..score.events().len())
            .map(|i| a.of(EventId(i as u32), 0))
            .collect()
    }

    #[test]
    fn signs_print_against_the_key_and_the_bar() {
        assert_eq!(
            shown("bar 1 key=D meter=4/4\nVn: F#5/4 F5 F5 F#5\n"),
            vec![
                (None, Some("s")),
                (Some("n"), None),
                (None, None),
                (Some("s"), None)
            ]
        );
    }

    #[test]
    fn a_new_bar_starts_from_the_key() {
        assert_eq!(
            shown("bar 1 key=C meter=2/4\nVn: C#5/4 C#5\nbar 2\nVn: C#5/2\n"),
            vec![(Some("s"), None), (None, Some("s")), (Some("s"), None)]
        );
    }

    #[test]
    fn a_tied_note_does_not_reprint_its_sign() {
        assert_eq!(
            shown("bar 1 key=C meter=2/4\nVn: C5/4 C#5~\nbar 2\nVn: C#5/4 C#5\n"),
            vec![
                (None, None),
                (Some("s"), None),
                (None, Some("s")),
                (Some("s"), None)
            ]
        );
    }

    #[test]
    fn a_forced_natural_always_prints() {
        assert_eq!(
            shown("bar 1 key=C meter=2/4\nVn: Cn5/4 Gx4\n"),
            vec![(Some("n"), None), (Some("x"), None)]
        );
    }
}
