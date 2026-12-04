//! Which span tokens go before and after each event and in each beat group.

use std::collections::HashMap;
use std::ops::Range;

use crate::model::{
    Anchor, BeatScope, EventId, Fraction, Placement, Score, Span, SpanKind, SpanLine, StaffId,
};

/// A beat-positioned line a span is written on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum BeatTarget {
    Tempo,
    Dyn(StaffId, u8),
}

/// A span open: its kind, whether it continues from before (`...`), and its
/// side when written (`^`, `_`).
pub(crate) type Open = (SpanKind, bool, Option<Placement>);

#[derive(Default)]
pub(crate) struct Spans {
    pub before: HashMap<EventId, Vec<Open>>,
    pub after: HashMap<EventId, Vec<SpanKind>>,
    pub beat_open: HashMap<(usize, BeatTarget, Fraction), Vec<Open>>,
    pub beat_close: HashMap<(usize, BeatTarget, Fraction), Vec<SpanKind>>,
}

enum Place {
    Before,
    Inside,
    After,
}

impl Spans {
    /// Indexes the spans for the bars in `range`. A span cut at the range's
    /// start is continued with `...`; one cut at its end has no close.
    pub fn index(score: &Score, range: &Range<usize>) -> Spans {
        let mut out = Spans::default();
        let place = |bar: usize| {
            if bar < range.start {
                Place::Before
            } else if bar < range.end {
                Place::Inside
            } else {
                Place::After
            }
        };
        let first_in_range = first_events(score, range);
        for span in score.spans() {
            let start = match span.start {
                Anchor::Before(_) => Place::Before,
                anchor => place(anchor_bar(score, anchor)),
            };
            let end = span
                .end
                .map_or(Place::After, |a| place(anchor_bar(score, a)));
            if matches!(start, Place::After) || matches!(end, Place::Before) {
                continue;
            }
            match start {
                Place::Inside => out.open(span.start, (span.kind, false, span.place)),
                _ => match line(score, span.start) {
                    SpanLine::Notes { staff, voice } => {
                        let Some(&first) = first_in_range.get(&(staff, voice)) else {
                            continue;
                        };
                        out.before
                            .entry(first)
                            .or_default()
                            .push((span.kind, true, span.place));
                    }
                    SpanLine::Dyn { staff, voice } => {
                        out.at_start(range.start, BeatTarget::Dyn(staff, voice), span)
                    }
                    SpanLine::Tempo => out.at_start(range.start, BeatTarget::Tempo, span),
                },
            }
            if let (Place::Inside, Some(anchor)) = (end, span.end) {
                out.close(anchor, span.kind);
            }
        }
        out.sort();
        out
    }

    fn open(&mut self, anchor: Anchor, open: Open) {
        match anchor {
            Anchor::Event(id) => self.before.entry(id).or_default().push(open),
            Anchor::Beat { bar, offset, scope } => self
                .beat_open
                .entry((bar, target_of(scope), offset))
                .or_default()
                .push(open),
            Anchor::Before(_) => unreachable!("a span inside the range starts in it"),
        }
    }

    fn at_start(&mut self, bar: usize, target: BeatTarget, span: &Span) {
        self.beat_open
            .entry((bar, target, Fraction::ZERO))
            .or_default()
            .push((span.kind, true, span.place));
    }

    fn close(&mut self, anchor: Anchor, kind: SpanKind) {
        match anchor {
            Anchor::Event(id) => self.after.entry(id).or_default().push(kind),
            Anchor::Beat { bar, offset, scope } => self
                .beat_close
                .entry((bar, target_of(scope), offset))
                .or_default()
                .push(kind),
            Anchor::Before(_) => {}
        }
    }

    /// Continued opens first, then span-table order.
    fn sort(&mut self) {
        for opens in self.before.values_mut().chain(self.beat_open.values_mut()) {
            opens.sort_by_key(|&(kind, continued, _)| (!continued, kind.rank()));
        }
        for closes in self.after.values_mut().chain(self.beat_close.values_mut()) {
            closes.sort_by_key(|kind| kind.rank());
        }
    }

    /// The voices with a `dyn:` span token in a bar.
    pub fn dyn_voices(&self, bar: usize) -> Vec<(StaffId, u8)> {
        self.beat_open
            .keys()
            .chain(self.beat_close.keys())
            .filter_map(|&(b, target, _)| match target {
                BeatTarget::Dyn(staff, voice) if b == bar => Some((staff, voice)),
                _ => None,
            })
            .collect()
    }

    /// The offsets with a span token on a beat line in a bar.
    pub fn offsets(&self, bar: usize, target: BeatTarget) -> Vec<Fraction> {
        self.beat_open
            .keys()
            .chain(self.beat_close.keys())
            .filter(|&&(b, t, _)| b == bar && t == target)
            .map(|&(_, _, offset)| offset)
            .collect()
    }
}

fn target_of(scope: BeatScope) -> BeatTarget {
    match scope {
        BeatScope::Score => BeatTarget::Tempo,
        BeatScope::Voice { staff, voice } => BeatTarget::Dyn(staff, voice),
    }
}

fn anchor_bar(score: &Score, anchor: Anchor) -> usize {
    match anchor {
        Anchor::Event(id) => score.event(id).at.bar,
        Anchor::Beat { bar, .. } => bar,
        Anchor::Before(_) => 0,
    }
}

/// The line a span is written on, from its start.
fn line(score: &Score, anchor: Anchor) -> SpanLine {
    match anchor {
        Anchor::Event(id) => {
            let at = score.event(id).at;
            SpanLine::Notes {
                staff: at.staff,
                voice: at.voice,
            }
        }
        Anchor::Beat {
            scope: BeatScope::Score,
            ..
        } => SpanLine::Tempo,
        Anchor::Beat {
            scope: BeatScope::Voice { staff, voice },
            ..
        } => SpanLine::Dyn { staff, voice },
        Anchor::Before(line) => line,
    }
}

/// Each voice's first event in the range.
fn first_events(score: &Score, range: &Range<usize>) -> HashMap<(StaffId, u8), EventId> {
    let mut out = HashMap::new();
    for bar in &score.bars()[range.clone()] {
        for voice in &bar.voices {
            if let Some(&first) = voice.events().first() {
                out.entry((voice.staff, voice.number)).or_insert(first);
            }
        }
    }
    out
}
