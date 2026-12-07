//! A score or fragment: instruments, staves, bars, events and spans.

use super::{
    BarForm, ChordItem, Clef, Event, EventId, Extension, Fraction, Interval, Key, Marker, Meter,
    Place, Sound, Span, TempoItem, Voice, VoiceItem, drum_set_sound,
};

/// The header of a full score (section 4). A fragment has none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Header {
    /// The language version after `breve`, e.g. `0.1`.
    pub version: String,
    pub title: Option<String>,
    pub composer: Option<String>,
    /// `ext` lines, in the order written.
    pub extensions: Vec<Extension>,
}

impl Header {
    pub fn new(version: &str) -> Header {
        Header {
            version: version.to_owned(),
            title: None,
            composer: None,
            extensions: Vec::new(),
        }
    }

    pub fn extension(&self, namespace: &str, key: &str) -> Option<&Extension> {
        self.extensions
            .iter()
            .find(|e| e.namespace == namespace && e.key == key)
    }
}

/// An index into [`Score::staves`], in score order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct StaffId(pub(crate) u32);

impl StaffId {
    pub fn index(self) -> usize {
        self.0 as usize
    }

    pub fn from_index(index: usize) -> StaffId {
        StaffId(index as u32)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Instrument {
    /// The name used on bar lines: `Vn`, `Pf`.
    pub short: String,
    /// The full name; `None` for an instrument inferred from a fragment.
    pub name: Option<String>,
    pub staves: Vec<StaffId>,
    /// What a written note sounds at (`sounds=-M2`); `None` for concert pitch.
    pub sounds: Option<Interval>,
    /// The name printed on systems after the first (`abbr="Vln."`).
    pub abbr: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Staff {
    /// Index into [`Score::instruments`].
    pub instrument: usize,
    /// The staff's own name in a multi-staff instrument: `R` of `Pf.R`.
    pub part: Option<String>,
    /// `None` for a staff inferred from a fragment.
    pub clef: Option<Clef>,
    /// Sounds a percussion staff adds (`perc Dr B5x=splash`), lowest first.
    pub added: Vec<(Place, Sound)>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bar {
    pub number: u32,
    /// The key in force, whether or not this bar changes it.
    pub key: Key,
    /// The meter in force, whether or not this bar changes it.
    pub meter: Meter,
    /// `len=`, for a bar whose length differs from its meter.
    pub len: Option<Fraction>,
    /// The `tempo:` line, at offsets in whole notes from the bar's start.
    pub tempo: Vec<(Fraction, TempoItem)>,
    /// The `chords:` line, likewise.
    pub chords: Vec<(Fraction, ChordItem)>,
    pub voices: Vec<Voice>,
    /// Repeats, endings, jumps, barline and rehearsal mark.
    pub form: BarForm,
}

impl Bar {
    /// `len=` if given, otherwise the meter's.
    pub fn length(&self) -> Fraction {
        self.len.unwrap_or_else(|| self.meter.bar_length())
    }

    pub fn voice(&self, staff: StaffId, number: u8) -> Option<&Voice> {
        self.voices
            .iter()
            .find(|v| v.staff == staff && v.number == number)
    }
}

/// A bracket (`group`) or a sub-bracket inside one (`subgroup`) joining
/// neighbouring instruments (section 4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Group {
    pub level: GroupLevel,
    /// Instrument indexes, in score order.
    pub instruments: std::ops::Range<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum GroupLevel {
    Group,
    Subgroup,
}

/// A movement of a score (section 5): its number, title and bars, by index.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Movement {
    pub number: u32,
    pub title: Option<String>,
    pub bars: std::ops::Range<usize>,
}

/// Built with [`ScoreBuilder`](super::ScoreBuilder), which keeps every ID valid.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Score {
    pub(crate) header: Option<Header>,
    pub(crate) instruments: Vec<Instrument>,
    pub(crate) staves: Vec<Staff>,
    pub(crate) bars: Vec<Bar>,
    pub(crate) events: Vec<Event>,
    pub(crate) spans: Vec<Span>,
    pub(crate) groups: Vec<Group>,
    /// Declared with `movement` lines; empty for a score of one movement.
    pub(crate) movements: Vec<Movement>,
}

impl Score {
    pub fn header(&self) -> Option<&Header> {
        self.header.as_ref()
    }

    pub fn is_fragment(&self) -> bool {
        self.header.is_none()
    }

    pub fn instruments(&self) -> &[Instrument] {
        &self.instruments
    }

    pub fn staves(&self) -> &[Staff] {
        &self.staves
    }

    pub fn bars(&self) -> &[Bar] {
        &self.bars
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    /// The events of a bar's voice that take a syllable (section 6); `None`
    /// if the voice has no line in the bar.
    pub fn syllable_events(&self, bar: usize, staff: StaffId, voice: u8) -> Option<Vec<EventId>> {
        super::voice::syllable_events(&self.bars, &self.events, bar, staff, voice)
    }

    /// Bar indexes in the order they sound: repeats taken with their endings
    /// and jumps followed, one movement after another. A fragment, or a form
    /// that does not check, plays straight through.
    pub fn play_order(&self) -> Vec<usize> {
        if self.header.is_none() {
            return (0..self.bars.len()).collect();
        }
        super::form::play_order(self)
    }

    /// The movements declared with `movement` lines; empty when there are none.
    pub fn movements(&self) -> &[Movement] {
        &self.movements
    }

    /// The bars of each movement, by index: the whole score when none are declared.
    pub fn movement_ranges(&self) -> Vec<std::ops::Range<usize>> {
        if self.movements.is_empty() {
            std::iter::once(0..self.bars.len()).collect()
        } else {
            self.movements.iter().map(|m| m.bars.clone()).collect()
        }
    }

    /// The movement a bar is in, if movements are declared.
    pub fn movement_of(&self, bar: usize) -> Option<&Movement> {
        self.movements.iter().find(|m| m.bars.contains(&bar))
    }

    /// Whether a bar opens its movement (the first bar opens the score).
    pub fn starts_movement(&self, bar: usize) -> bool {
        bar == 0 || self.movements.iter().any(|m| m.bars.start == bar)
    }

    /// Bar `number` of movement `movement`; movement 1 when none are declared.
    pub fn bar_at(&self, movement: u32, number: u32) -> Option<usize> {
        let range = match self.movements.iter().find(|m| m.number == movement) {
            Some(m) => m.bars.clone(),
            None if self.movements.is_empty() && movement == 1 => 0..self.bars.len(),
            None => return None,
        };
        range.into_iter().find(|&i| self.bars[i].number == number)
    }

    /// Groups, then subgroups, each in score order.
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn event(&self, id: EventId) -> &Event {
        &self.events[id.index()]
    }

    /// Resolves a label: `Vn`, `Pf.R`.
    pub fn staff(&self, label: &str) -> Option<StaffId> {
        (0..self.staves.len())
            .map(|i| StaffId(i as u32))
            .find(|&id| self.staff_label(id) == label)
    }

    /// The percussion clef of a staff: its header's, or in a fragment the
    /// clef its first line states.
    pub fn percussion_clef(&self, staff: StaffId) -> Option<Clef> {
        percussion_clef(&self.staves, &self.bars, staff)
    }

    /// The sound at a place of a percussion staff: fixed on `perc`, or added.
    pub fn sound(&self, staff: StaffId, place: Place) -> Option<Sound> {
        let clef = self.percussion_clef(staff)?;
        let fixed = if clef == Clef::Perc {
            drum_set_sound(place)
        } else {
            None
        };
        fixed.or_else(|| {
            self.staves[staff.index()]
                .added
                .iter()
                .find(|(p, _)| *p == place)
                .map(|(_, s)| *s)
        })
    }

    pub fn staff_label(&self, id: StaffId) -> String {
        let staff = &self.staves[id.index()];
        let short = &self.instruments[staff.instrument].short;
        match &staff.part {
            Some(part) => format!("{short}.{part}"),
            None => short.clone(),
        }
    }

    pub fn bar_by_number(&self, number: u32) -> Option<&Bar> {
        self.bars.iter().find(|b| b.number == number)
    }
}

/// Bars of one movement: `9-12`, `12`, `2:9-12` or `2:12` (section 5).
/// Without a movement, movement 1.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BarRange {
    pub movement: u32,
    pub bars: std::ops::RangeInclusive<u32>,
}

impl std::str::FromStr for BarRange {
    type Err = ();

    fn from_str(s: &str) -> Result<BarRange, ()> {
        let (movement, bars) = match s.split_once(':') {
            Some((m, b)) => (m.trim().parse().map_err(|_| ())?, b),
            None => (1, s),
        };
        let (a, b) = bars.split_once('-').unwrap_or((bars, bars));
        let (a, b): (u32, u32) = (
            a.trim().parse().map_err(|_| ())?,
            b.trim().parse().map_err(|_| ())?,
        );
        if a > b || movement == 0 {
            return Err(());
        }
        Ok(BarRange {
            movement,
            bars: a..=b,
        })
    }
}

/// A staff's clef if it is percussion: from the header, or else the first
/// clef in its first voice-1 line.
pub(crate) fn percussion_clef(staves: &[Staff], bars: &[Bar], staff: StaffId) -> Option<Clef> {
    let clef = staves.get(staff.index())?.clef.or_else(|| {
        bars.iter()
            .flat_map(|b| &b.voices)
            .find(|v| v.staff == staff && v.number == 1)
            .and_then(|v| {
                v.items.iter().find_map(|i| match i {
                    VoiceItem::Marker(Marker::Clef(c)) => Some(*c),
                    _ => None,
                })
            })
    })?;
    clef.is_percussion().then_some(clef)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_ranges_parse() {
        let r = |s: &str| s.parse::<BarRange>();
        assert_eq!(
            r("9-12"),
            Ok(BarRange {
                movement: 1,
                bars: 9..=12
            })
        );
        assert_eq!(
            r("2:12"),
            Ok(BarRange {
                movement: 2,
                bars: 12..=12
            })
        );
        assert!(r("12-9").is_err() && r("x").is_err() && r("0:1").is_err());
    }
}
