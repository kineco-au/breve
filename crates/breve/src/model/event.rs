//! Notes, chords, rests and what attaches to them (sections 9–11 and 14).

use super::{Duration, Hit, Pitch, StaffId, Tremolo, Value};

vocabulary!(
    /// A mark on one event (section 14).
    Mark, "mark" {
        Stacc => "stacc",
        Stacciss => "stacciss",
        Ten => "ten",
        Acc => "acc",
        Marc => "marc",
        Ferm => "ferm",
        Tr => "tr",
        Turn => "turn",
        Mord => "mord",
        Arp => "arp",
        Trem => "trem",
        Trem8 => "trem8",
        Trem16 => "trem16",
        Trem32 => "trem32",
    }
);

impl Mark {
    /// The tremolo this mark repeats its note in, if it is one.
    pub fn tremolo(self) -> Option<Tremolo> {
        match self {
            Mark::Trem => Some(Tremolo::Unmeasured),
            Mark::Trem8 => Some(Tremolo::Measured(Value::Eighth)),
            Mark::Trem16 => Some(Tremolo::Measured(Value::Sixteenth)),
            Mark::Trem32 => Some(Tremolo::Measured(Value::ThirtySecond)),
            _ => None,
        }
    }

    /// The mark for a repeated-note tremolo.
    pub fn for_tremolo(tremolo: Tremolo) -> Mark {
        match tremolo {
            Tremolo::Measured(Value::Eighth) => Mark::Trem8,
            Tremolo::Measured(Value::Sixteenth) => Mark::Trem16,
            Tremolo::Measured(Value::ThirtySecond) => Mark::Trem32,
            _ => Mark::Trem,
        }
    }
}

vocabulary!(
    /// A dynamic (section 14).
    Dynamic, "dynamic" {
        Pppp => "pppp",
        Ppp => "ppp",
        Pp => "pp",
        P => "p",
        Mp => "mp",
        Mf => "mf",
        F => "f",
        Ff => "ff",
        Fff => "fff",
        Ffff => "ffff",
        Fp => "fp",
        Sf => "sf",
        Sfz => "sfz",
        Fz => "fz",
        Rfz => "rfz",
    }
);

/// A connector to the next event in the voice (section 11).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Connector {
    Tie,
    Gliss,
    Port,
}

impl Connector {
    pub const ALL: &'static [Connector] = &[Connector::Tie, Connector::Gliss, Connector::Port];

    /// The token as written: `~`, `~gliss`, `~port`.
    pub fn token(self) -> &'static str {
        match self {
            Connector::Tie => "~",
            Connector::Gliss => "~gliss",
            Connector::Port => "~port",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Placement {
    Above,
    Below,
}

/// Quoted text, with its placement when written with `^` or `_`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Text {
    pub text: String,
    pub placement: Option<Placement>,
}

impl Text {
    pub fn new(text: &str) -> Text {
        Text {
            text: text.to_owned(),
            placement: None,
        }
    }

    pub fn placed(text: &str, placement: Placement) -> Text {
        Text {
            text: text.to_owned(),
            placement: Some(placement),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum EventKind {
    Note {
        pitch: Pitch,
        duration: Duration,
    },
    Chord {
        pitches: Vec<Pitch>,
        duration: Duration,
    },
    /// Notes of a percussion staff struck together: one, or a chord.
    Hit {
        hits: Vec<Hit>,
        duration: Duration,
    },
    Rest(Duration),
    Spacer(Duration),
    /// `R`: rest for the whole bar, whatever its length.
    BarRest,
}

impl EventKind {
    /// The written duration; `None` for a whole-bar rest.
    pub fn duration(&self) -> Option<Duration> {
        match self {
            EventKind::Note { duration, .. }
            | EventKind::Chord { duration, .. }
            | EventKind::Hit { duration, .. }
            | EventKind::Rest(duration)
            | EventKind::Spacer(duration) => Some(*duration),
            EventKind::BarRest => None,
        }
    }

    /// Notes and chords: what can carry a connector or be a grace note.
    pub fn is_sounding(&self) -> bool {
        matches!(
            self,
            EventKind::Note { .. } | EventKind::Chord { .. } | EventKind::Hit { .. }
        )
    }
}

/// An index into [`Score::events`](super::Score::events), stable within one score.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct EventId(pub(crate) u32);

impl EventId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Where an event is: bar index (not number), staff and voice.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Location {
    pub bar: usize,
    pub staff: StaffId,
    pub voice: u8,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Event {
    pub kind: EventKind,
    /// A set, kept in table order.
    pub marks: Vec<Mark>,
    pub connector: Option<Connector>,
    /// Dynamic and texts that start at this event (section 14).
    pub dynamic: Option<Dynamic>,
    pub texts: Vec<Text>,
    /// Tied from a note before the document: a fragment's leading `~`.
    pub tied_in: bool,
    /// Its syllable in each verse that has one, by verse number (section 6).
    pub lyrics: Vec<(u8, Lyric)>,
    /// `...f`: the dynamic in force from before a fragment, a reminder and
    /// not a marking (section 14).
    pub reminder: Option<Dynamic>,
    pub at: Location,
}

impl Event {
    /// The tremolo it is repeated in (`!trem16`), if any.
    pub fn tremolo(&self) -> Option<Tremolo> {
        self.marks.iter().find_map(|m| m.tremolo())
    }
}

/// What a note sings in one verse.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Lyric {
    /// `joined`: a hyphen to the next syllable (`Twin-`).
    Syllable { text: String, joined: bool },
    /// `_`: the syllable before is held over this note.
    Hold,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocabularies_parse_and_list_in_table_order() {
        assert_eq!("stacciss".parse::<Mark>(), Ok(Mark::Stacciss));
        assert_eq!(Mark::ALL.first(), Some(&Mark::Stacc));
        assert_eq!(Mark::ALL.len(), 14);
        assert_eq!(
            Mark::Trem16.tremolo(),
            Some(Tremolo::Measured(Value::Sixteenth))
        );
        for t in Mark::ALL.iter().filter_map(|m| m.tremolo()) {
            assert_eq!(Mark::for_tremolo(t).tremolo(), Some(t));
        }
        assert_eq!("sfz".parse::<Dynamic>(), Ok(Dynamic::Sfz));
        assert_eq!(Dynamic::ALL.len(), 15);
        let err = "staccato".parse::<Mark>().unwrap_err();
        assert_eq!(err.to_string(), "invalid mark \"staccato\"");
    }

    #[test]
    fn durations_of_kinds() {
        let d: Duration = "/4".parse().unwrap();
        assert_eq!(EventKind::Rest(d).duration(), Some(d));
        assert_eq!(EventKind::BarRest.duration(), None);
        assert!(!EventKind::Spacer(d).is_sounding());
    }
}
