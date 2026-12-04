//! A voice's content within one bar (sections 6, 12 and 13).

use super::{Bar, Clef, Connector, Dynamic, Event, EventId, Fraction, StaffId, Value};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum VoiceItem {
    Event(EventId),
    Tuplet(Tuplet),
    /// Grace notes before the next event; they take no time.
    Grace(GraceGroup),
    /// A change from this point on (`<…>`, section 14); it takes no time.
    Marker(Marker),
}

/// What a `<…>` changes, or marks between two events.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Marker {
    Clef(Clef),
    /// `<pizz>`, `<arco>`: until changed.
    Technique(Technique),
    /// `<mute=on>`, `<mute=off>`: con sord., senza sord.
    Mute(bool),
    /// `<breath>` and `<caesura>`, after the event before them.
    Breath,
    Caesura,
    /// `<staff=Pf.L>`: the voice's following events are drawn on this staff,
    /// until the next change or the end of the line.
    Staff(StaffId),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Technique {
    Pizz,
    Arco,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GraceGroup {
    pub events: Vec<EventId>,
    /// Drawn with a slash: an acciaccatura (`{/…}`, section 13).
    pub slashed: bool,
}

/// `actual` notes in the time of `normal`: 3:2 is a triplet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tuplet {
    pub actual: u32,
    pub normal: u32,
    pub items: Vec<VoiceItem>,
    /// Two notes or chords alternating (`trem16{…}`, section 12), always 2:1:
    /// the pair lasts as long as one of them.
    pub tremolo: Option<Tremolo>,
}

/// How fast a tremolo goes (section 14): in notes of a value, or as fast as
/// possible.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tremolo {
    Measured(Value),
    Unmeasured,
}

impl Tremolo {
    /// The values a measured tremolo can take: eighths to thirty-seconds.
    pub const VALUES: [Value; 3] = [Value::Eighth, Value::Sixteenth, Value::ThirtySecond];

    /// As written after `trem`: `16`, or nothing when unmeasured.
    pub fn suffix(self) -> String {
        match self {
            Tremolo::Measured(v) => v.denominator().to_string(),
            Tremolo::Unmeasured => String::new(),
        }
    }

    /// From what follows `trem`: `""`, `8`, `16` or `32`.
    pub fn from_suffix(s: &str) -> Option<Tremolo> {
        if s.is_empty() {
            return Some(Tremolo::Unmeasured);
        }
        let v = Value::from_denominator(s.parse().ok()?)?;
        Tremolo::VALUES.contains(&v).then_some(Tremolo::Measured(v))
    }
}

impl Tuplet {
    /// What each written length inside is multiplied by: `normal / actual`.
    pub fn factor(&self) -> Fraction {
        Fraction::new(self.normal.into(), self.actual.into())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Voice {
    pub staff: StaffId,
    /// 1 to 9.
    pub number: u8,
    pub items: Vec<VoiceItem>,
    /// The voice's `dyn:` line: dynamics at offsets in whole notes from the bar's start.
    pub dynamics: Vec<(Fraction, Dynamic)>,
}

impl Voice {
    /// Every event in order, through tuplets and grace groups.
    pub fn events(&self) -> Vec<EventId> {
        fn walk(items: &[VoiceItem], out: &mut Vec<EventId>) {
            for item in items {
                match item {
                    VoiceItem::Event(id) => out.push(*id),
                    VoiceItem::Tuplet(t) => walk(&t.items, out),
                    VoiceItem::Grace(g) => out.extend(&g.events),
                    VoiceItem::Marker(_) => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.items, &mut out);
        out
    }

    /// Every event in order through tuplets, grace notes left out.
    pub(crate) fn main_events(&self) -> Vec<EventId> {
        fn walk(items: &[VoiceItem], out: &mut Vec<EventId>) {
            for item in items {
                match item {
                    VoiceItem::Event(id) => out.push(*id),
                    VoiceItem::Tuplet(t) => walk(&t.items, out),
                    VoiceItem::Grace(_) | VoiceItem::Marker(_) => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.items, &mut out);
        out
    }
}

/// The events of a bar's voice that take a syllable, in order: notes and
/// chords, not grace notes, and not tied into from the event before them in
/// the voice (a grace note included, however many bars back). `None` if the voice has no
/// line in the bar.
pub(crate) fn syllable_events(
    bars: &[Bar],
    events: &[Event],
    bar: usize,
    staff: StaffId,
    voice: u8,
) -> Option<Vec<EventId>> {
    let find = |b: usize| {
        bars[b]
            .voices
            .iter()
            .find(|v| v.staff == staff && v.number == voice)
    };
    let this = find(bar)?;
    let mut previous = (0..bar)
        .rev()
        .find_map(|b| find(b).and_then(|v| v.events().last().copied()));
    let main = this.main_events();
    let mut out = Vec::new();
    for id in this.events() {
        let event = &events[id.index()];
        let tied = event.tied_in
            || previous.is_some_and(|p| events[p.index()].connector == Some(Connector::Tie));
        if event.kind.is_sounding() && !tied && main.contains(&id) {
            out.push(id);
        }
        previous = Some(id);
    }
    Some(out)
}
