//! Onsets and sounding lengths, derived from the written values.

use super::{EventId, EventKind, Fraction, Score, VoiceItem};

/// All values in whole notes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EventTiming {
    /// From the start of the event's bar.
    pub onset: Fraction,
    /// From the start of the first bar.
    pub score_onset: Fraction,
    /// The written length times every enclosing tuplet's factor; zero for a grace note.
    pub length: Fraction,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Timing {
    events: Vec<EventTiming>,
    bar_onsets: Vec<Fraction>,
}

impl Timing {
    pub fn event(&self, id: EventId) -> EventTiming {
        self.events[id.index()]
    }

    /// Onset of the bar at `index` from the start of the first bar.
    pub fn bar_onset(&self, index: usize) -> Fraction {
        self.bar_onsets[index]
    }
}

impl Score {
    /// Computes timing in one pass; the written values are not changed.
    pub fn timing(&self) -> Timing {
        let zero = EventTiming {
            onset: Fraction::ZERO,
            score_onset: Fraction::ZERO,
            length: Fraction::ZERO,
        };
        let mut events = vec![zero; self.events.len()];
        let mut bar_onsets = Vec::with_capacity(self.bars.len());
        let mut bar_onset = Fraction::ZERO;
        for bar in &self.bars {
            bar_onsets.push(bar_onset);
            for voice in &bar.voices {
                let mut walk = Walk {
                    score: self,
                    events: &mut events,
                    bar_onset,
                    bar_length: bar.length(),
                    cursor: Fraction::ZERO,
                };
                walk.items(&voice.items, Fraction::ONE);
            }
            bar_onset = bar_onset + bar.length();
        }
        Timing { events, bar_onsets }
    }
}

struct Walk<'a> {
    score: &'a Score,
    events: &'a mut [EventTiming],
    bar_onset: Fraction,
    bar_length: Fraction,
    cursor: Fraction,
}

impl Walk<'_> {
    fn items(&mut self, items: &[VoiceItem], factor: Fraction) {
        for item in items {
            match item {
                VoiceItem::Event(id) => {
                    let length = match &self.score.event(*id).kind {
                        EventKind::BarRest => self.bar_length,
                        kind => kind.duration().map_or(Fraction::ZERO, |d| d.length()) * factor,
                    };
                    self.place(*id, length);
                    self.cursor = self.cursor + length;
                }
                VoiceItem::Tuplet(t) => self.items(&t.items, factor * t.factor()),
                VoiceItem::Grace(g) => {
                    for id in &g.events {
                        self.place(*id, Fraction::ZERO);
                    }
                }
                VoiceItem::Marker(_) => {}
            }
        }
    }

    fn place(&mut self, id: EventId, length: Fraction) {
        self.events[id.index()] = EventTiming {
            onset: self.cursor,
            score_onset: self.bar_onset + self.cursor,
            length,
        };
    }
}
