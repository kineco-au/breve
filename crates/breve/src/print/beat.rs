//! `tempo:`, `chords:` and `dyn:` lines: groups by beat, items in order.

use super::notes::text_token;
use super::spans::{BeatTarget, Open};
use super::{Printer, quote, tempo_rank};
use crate::model::{ChordItem, Fraction, SpanKind, StaffId, TempoItem};
use crate::validate::beat_text;

impl Printer<'_> {
    pub(super) fn tempo_line(&self, bar: usize) -> Option<String> {
        let items = &self.score.bars()[bar].tempo;
        let mut offsets: Vec<Fraction> = items.iter().map(|(o, _)| *o).collect();
        offsets.extend(self.spans.offsets(bar, BeatTarget::Tempo));
        let reminder = self.context.tempo.filter(|_| bar == self.range.start);
        if reminder.is_some() {
            offsets.push(Fraction::ZERO);
        }
        self.groups(bar, offsets, |offset, tokens| {
            if let Some(n) = reminder.filter(|_| offset.is_zero()) {
                let dots = if self.plain { "" } else { "..." };
                tokens.push(format!("{dots}tempo={n}"));
            }
            for (_, item) in items.iter().filter(|(o, _)| *o == offset) {
                if let TempoItem::Reminder(n) = item {
                    tokens.push(format!("...tempo={n}"));
                }
            }
            self.opens(bar, BeatTarget::Tempo, offset, true, tokens);
            self.closes(bar, BeatTarget::Tempo, offset, tokens);
            let at: Vec<&TempoItem> = items
                .iter()
                .filter(|(o, _)| *o == offset)
                .map(|(_, i)| i)
                .collect();
            for item in at
                .iter()
                .filter(|i| tempo_rank(i) < 2 && !matches!(i, TempoItem::Reminder(_)))
            {
                tokens.push(match item {
                    TempoItem::Tempo(n) => format!("tempo={n}"),
                    TempoItem::Text(t) => text_token(t),
                    _ => unreachable!(),
                });
            }
            self.opens(bar, BeatTarget::Tempo, offset, false, tokens);
            for item in at.iter().filter(|i| tempo_rank(i) >= 2) {
                tokens.push(match item {
                    TempoItem::ATempo => "a-tempo".into(),
                    TempoItem::Fermata => "!ferm".into(),
                    _ => unreachable!(),
                });
            }
        })
    }

    pub(super) fn chords_line(&self, bar: usize) -> Option<String> {
        let items = &self.score.bars()[bar].chords;
        let offsets = items.iter().map(|(o, _)| *o).collect();
        self.groups(bar, offsets, |offset, tokens| {
            for (_, item) in items.iter().filter(|(o, _)| *o == offset) {
                tokens.push(match item {
                    ChordItem::Symbol(s) => s.to_string(),
                    ChordItem::Text(t) => quote(t),
                });
            }
        })
    }

    pub(super) fn dyn_line(&self, bar: usize, staff: StaffId, voice: u8) -> Option<String> {
        let target = BeatTarget::Dyn(staff, voice);
        let dynamics = self.score.bars()[bar]
            .voice(staff, voice)
            .map_or(&[][..], |v| v.dynamics.as_slice());
        let mut offsets: Vec<Fraction> = dynamics.iter().map(|(o, _)| *o).collect();
        offsets.extend(self.spans.offsets(bar, target));
        self.groups(bar, offsets, |offset, tokens| {
            self.opens(bar, target, offset, true, tokens);
            self.closes(bar, target, offset, tokens);
            for (_, d) in dynamics.iter().filter(|(o, _)| *o == offset) {
                tokens.push(format!("<{}>", d.name()));
            }
            self.opens(bar, target, offset, false, tokens);
        })
    }

    /// `@` groups in beat order, one per distinct offset; `None` if empty.
    fn groups(
        &self,
        bar: usize,
        mut offsets: Vec<Fraction>,
        mut group: impl FnMut(Fraction, &mut Vec<String>),
    ) -> Option<String> {
        offsets.sort();
        offsets.dedup();
        if offsets.is_empty() {
            return None;
        }
        let beat = self.score.bars()[bar].meter.beat_length();
        let mut tokens = Vec::new();
        for offset in offsets {
            tokens.push(format!("@{}", beat_text(offset / beat + Fraction::ONE)));
            group(offset, &mut tokens);
        }
        Some(tokens.join(" "))
    }

    fn closes(&self, bar: usize, target: BeatTarget, offset: Fraction, tokens: &mut Vec<String>) {
        if let Some(closes) = self.spans.beat_close.get(&(bar, target, offset)) {
            for kind in closes {
                tokens.push(format!("{})", kind.name().expect("not a slur")));
            }
        }
    }

    /// The continued opens (`...`), which come first in their group so that a
    /// span cut at the start can close there, or the others.
    fn opens(
        &self,
        bar: usize,
        target: BeatTarget,
        offset: Fraction,
        continued_only: bool,
        tokens: &mut Vec<String>,
    ) {
        if let Some(opens) = self.spans.beat_open.get(&(bar, target, offset)) {
            for &(kind, continued, place) in opens.iter().filter(|o| o.1 == continued_only) {
                tokens.push(open_token((kind, continued, place)));
                if let SpanKind::Rit { to: Some(to) } | SpanKind::Accel { to: Some(to) } = kind {
                    tokens.push(format!("to={to}"));
                }
            }
        }
    }
}

fn open_token((kind, continued, place): Open) -> String {
    format!(
        "{}{}{}(",
        if continued { "..." } else { "" },
        super::notes::side(place),
        kind.name().expect("not a slur")
    )
}
