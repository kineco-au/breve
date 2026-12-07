//! A copy of a score with some voices' content replaced, keeping spans and
//! lyrics on the notes that stand for the old ones (`docs/quantise.md`).

use std::collections::HashMap;

use crate::model::{
    Anchor, BeatScope, Dynamic, Event, EventId, Fraction, GraceGroup, Location, Marker, Score,
    Span, StaffId, Tremolo, Tuplet, Voice, VoiceItem,
};

/// A voice's content as a rebuild writes it.
#[derive(Clone, Debug)]
pub(crate) enum Item {
    /// An event of the score, copied as it is.
    Old(EventId),
    /// A new event. Spans starting at an event in `starts` start at its first
    /// such event; spans ending at one in `ends` end at its last.
    New {
        event: Event,
        starts: Vec<EventId>,
        ends: Vec<EventId>,
    },
    Tuplet {
        actual: u32,
        normal: u32,
        tremolo: Option<Tremolo>,
        items: Vec<Item>,
    },
    Grace {
        slashed: bool,
        items: Vec<Item>,
    },
    Marker(Marker),
}

impl Item {
    /// A voice item as it is.
    pub(crate) fn copied(item: &VoiceItem) -> Item {
        match item {
            VoiceItem::Event(id) => Item::Old(*id),
            VoiceItem::Tuplet(t) => Item::Tuplet {
                actual: t.actual,
                normal: t.normal,
                tremolo: t.tremolo,
                items: t.items.iter().map(Item::copied).collect(),
            },
            VoiceItem::Grace(g) => Item::Grace {
                slashed: g.slashed,
                items: g.events.iter().map(|id| Item::Old(*id)).collect(),
            },
            VoiceItem::Marker(m) => Item::Marker(*m),
        }
    }
}

/// A beat-positioned line, for moving its offsets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BeatLine {
    Tempo,
    Chords,
    Dyn(StaffId, u8),
}

pub(crate) trait Rebuilder {
    /// New content for a voice of a bar, or `None` to copy it.
    fn voice(&mut self, bar: usize, voice: &Voice) -> Option<Vec<Item>>;

    /// Where an item on a beat-positioned line of a bar goes.
    fn offset(&mut self, bar: usize, line: BeatLine, offset: Fraction) -> Fraction {
        let _ = (bar, line);
        offset
    }

    /// A voice's `dyn:` line in a bar, or `None` to move its own by `offset`.
    fn dynamics(&mut self, bar: usize, voice: &Voice) -> Option<Vec<(Fraction, Dynamic)>> {
        let _ = (bar, voice);
        None
    }

    /// The bar and offset a span's beat anchor goes to.
    fn beat(&mut self, bar: usize, line: BeatLine, offset: Fraction) -> (usize, Fraction) {
        (bar, self.offset(bar, line, offset))
    }
}

/// Something a rebuild could not keep: a beat item that met another, or a
/// span whose ends are gone or now meet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Lost {
    pub bar: usize,
    pub staff: Option<StaffId>,
    pub what: String,
}

/// The rebuilt score, not yet validated, and what it lost.
pub(crate) fn rebuild(score: &Score, r: &mut impl Rebuilder) -> (Score, Vec<Lost>) {
    let mut out = score.clone();
    out.events.clear();
    let mut lost = Vec::new();
    let mut ids = Ids::default();
    for (b, bar) in score.bars.iter().enumerate() {
        for (v, voice) in bar.voices.iter().enumerate() {
            let at = Location {
                bar: b,
                staff: voice.staff,
                voice: voice.number,
            };
            let items = r
                .voice(b, voice)
                .unwrap_or_else(|| voice.items.iter().map(Item::copied).collect());
            let placed = place(score, &mut out.events, &mut ids, at, items);
            let line = BeatLine::Dyn(voice.staff, voice.number);
            let dynamics = match r.dynamics(b, voice) {
                Some(d) => d,
                None => moved(&voice.dynamics, |o| r.offset(b, line, o), |d| d.to_string())
                    .into_iter()
                    .filter_map(|x| keep(x, b, Some(voice.staff), &mut lost))
                    .collect(),
            };
            let target = &mut out.bars[b].voices[v];
            target.items = placed;
            target.dynamics = dynamics;
        }
        let tempo = moved(&bar.tempo, |o| r.offset(b, BeatLine::Tempo, o), tempo_name);
        out.bars[b].tempo = tempo
            .into_iter()
            .filter_map(|x| keep(x, b, None, &mut lost))
            .collect();
        let chords = moved(
            &bar.chords,
            |o| r.offset(b, BeatLine::Chords, o),
            chord_name,
        );
        out.bars[b].chords = chords
            .into_iter()
            .filter_map(|x| keep(x, b, None, &mut lost))
            .collect();
    }
    out.spans = score
        .spans
        .iter()
        .filter_map(|s| span(score, s, &ids, r, &mut lost))
        .collect();
    (out, lost)
}

#[derive(Default)]
struct Ids {
    first: HashMap<EventId, EventId>,
    last: HashMap<EventId, EventId>,
}

fn place(
    score: &Score,
    events: &mut Vec<Event>,
    ids: &mut Ids,
    at: Location,
    items: Vec<Item>,
) -> Vec<VoiceItem> {
    let mut out = Vec::new();
    for item in items {
        out.push(match item {
            Item::Old(id) => {
                let new = push(events, score.event(id).clone(), at);
                ids.first.entry(id).or_insert(new);
                ids.last.insert(id, new);
                VoiceItem::Event(new)
            }
            Item::New {
                event,
                starts,
                ends,
            } => {
                let new = push(events, event, at);
                for s in starts {
                    ids.first.entry(s).or_insert(new);
                }
                for e in ends {
                    ids.last.insert(e, new);
                }
                VoiceItem::Event(new)
            }
            Item::Tuplet {
                actual,
                normal,
                tremolo,
                items,
            } => VoiceItem::Tuplet(Tuplet {
                actual,
                normal,
                tremolo,
                items: place(score, events, ids, at, items),
            }),
            Item::Grace { slashed, items } => {
                let events = place(score, events, ids, at, items)
                    .into_iter()
                    .filter_map(|i| match i {
                        VoiceItem::Event(id) => Some(id),
                        _ => None,
                    })
                    .collect();
                VoiceItem::Grace(GraceGroup { events, slashed })
            }
            Item::Marker(m) => VoiceItem::Marker(m),
        });
    }
    out
}

fn push(events: &mut Vec<Event>, mut event: Event, at: Location) -> EventId {
    event.at = at;
    events.push(event);
    EventId(events.len() as u32 - 1)
}

/// Items moved to new offsets, in order, each with whether it met an item
/// that was at another offset before (and so is lost) and its name.
fn moved<T: Clone>(
    items: &[(Fraction, T)],
    mut to: impl FnMut(Fraction) -> Fraction,
    name: impl Fn(&T) -> String,
) -> Vec<((Fraction, T), bool, String)> {
    let mut out: Vec<((Fraction, T), bool, String)> = Vec::new();
    let mut previous: Option<(Fraction, Fraction)> = None;
    for (offset, item) in items {
        let new = to(*offset);
        let met = previous.is_some_and(|(old, now)| now == new && old != *offset);
        if !met {
            previous = Some((*offset, new));
        }
        out.push(((new, item.clone()), met, name(item)));
    }
    out
}

fn keep<T>(
    (item, met, name): ((Fraction, T), bool, String),
    bar: usize,
    staff: Option<StaffId>,
    lost: &mut Vec<Lost>,
) -> Option<(Fraction, T)> {
    if met {
        lost.push(Lost {
            bar,
            staff,
            what: format!("{name} dropped, on the beat of another"),
        });
        return None;
    }
    Some(item)
}

fn tempo_name(item: &crate::model::TempoItem) -> String {
    use crate::model::TempoItem;
    match item {
        TempoItem::Tempo(t) | TempoItem::Reminder(t) => format!("tempo={t}"),
        TempoItem::Text(t) => format!("{:?}", t.text),
        TempoItem::ATempo => "a-tempo".into(),
        TempoItem::Fermata => "!ferm".into(),
    }
}

fn chord_name(item: &crate::model::ChordItem) -> String {
    use crate::model::ChordItem;
    match item {
        ChordItem::Symbol(s) => format!("chord {s}"),
        ChordItem::Text(t) => format!("{t:?}"),
    }
}

fn span(
    score: &Score,
    s: &Span,
    ids: &Ids,
    r: &mut impl Rebuilder,
    lost: &mut Vec<Lost>,
) -> Option<Span> {
    let mut beat = |a: Anchor| match a {
        Anchor::Beat { bar, offset, scope } => {
            let line = match scope {
                BeatScope::Score => BeatLine::Tempo,
                BeatScope::Voice { staff, voice } => BeatLine::Dyn(staff, voice),
            };
            let (bar, offset) = r.beat(bar, line, offset);
            Anchor::Beat { bar, offset, scope }
        }
        other => other,
    };
    let start = match beat(s.start) {
        Anchor::Event(id) => ids.first.get(&id).map(|n| Anchor::Event(*n)),
        other => Some(other),
    };
    let end = s.end.map(|e| match beat(e) {
        Anchor::Event(id) => ids.last.get(&id).map(|n| Anchor::Event(*n)),
        other => Some(other),
    });
    let collapsed = match (s.start, s.end, start, end) {
        (a, Some(b), Some(x), Some(Some(y))) => a != b && x == y,
        _ => false,
    };
    if let Some(start) = start
        && end.is_none_or(|e| e.is_some())
        && !collapsed
    {
        return Some(Span {
            kind: s.kind,
            place: s.place,
            start,
            end: end.flatten(),
        });
    }
    let (bar, staff) = match s.start {
        Anchor::Event(id) => (score.event(id).at.bar, Some(score.event(id).at.staff)),
        Anchor::Beat { bar, .. } => (bar, None),
        Anchor::Before(_) => (0, None),
    };
    let name = s.kind.name().unwrap_or("slur");
    lost.push(Lost {
        bar,
        staff,
        what: if collapsed {
            format!("{name} dropped, its notes merged into one")
        } else {
            format!("{name} dropped, with the note it was on")
        },
    });
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Copy;

    impl Rebuilder for Copy {
        fn voice(&mut self, _: usize, _: &Voice) -> Option<Vec<Item>> {
            None
        }
    }

    #[test]
    fn copying_gives_back_the_score() {
        let text = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=4/4\ntempo: @1 tempo=96\nVn: <f> (C5/8 D5) 3{E5/8 F5 G5} {/A5/16} B5/4 trem16{C5/4 D5}\nVn lyrics: la la la la la la la la\n\nbar 2\nVn: B5/2~ B5/8 cresc( C6/8 D6/4 cresc)\n";
        let score = crate::parse(text).unwrap();
        let (out, lost) = rebuild(&score, &mut Copy);
        assert!(lost.is_empty());
        assert_eq!(crate::print(&out).unwrap(), crate::print(&score).unwrap());
    }
}
