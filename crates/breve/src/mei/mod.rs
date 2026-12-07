//! The score model as MEI 5.1 (story 032; how each construct maps is in
//! `docs/mei.md`).

pub(crate) mod accidentals;

use std::collections::HashMap;
use std::ops::Range;

use crate::layout::{Break, Layout};
use crate::model::Bar;

use crate::model::score_repeats;
use crate::model::{
    Anchor, Barline, BeatScope, Clef, Connector, Duration, Event, EventId, EventKind, Exit,
    Fraction, GroupLevel, Interval, JumpTarget, Key, Lyric, Mark, Marker, Placement, Score,
    SpanKind, SpanLine, StaffId, Technique, TempoItem, Timing, Tremolo, Voice, VoiceItem,
};
use crate::xml::{self, El};
use accidentals::Accidentals;

const NS: &str = "http://www.music-encoding.org/ns/mei";

/// How a transposing instrument's notes are drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PitchMode {
    /// As the player reads them: transposed by the instrument's `sounds=`.
    #[default]
    Written,
    /// As they sound, as Breve stores them.
    Concert,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct MeiOptions {
    pub pitch: PitchMode,
    /// Drawn as a player's part: runs of resting bars as multi-bar rests, and
    /// the instrument's name in the page heads (story 044).
    pub part: bool,
}

/// The score, or fragment, as an MEI 5.1 document, at written pitch.
pub fn write(score: &Score) -> String {
    write_with(score, &MeiOptions::default())
}

pub fn write_with(score: &Score, options: &MeiOptions) -> String {
    write_laid_out(score, options, &Layout::default())
}

/// As [`write_with`], with the system and page breaks of `layout` as `sb`
/// and `pb` before their bars.
pub fn write_laid_out(score: &Score, options: &MeiOptions, layout: &Layout) -> String {
    let shift = match options.pitch {
        PitchMode::Concert => HashMap::new(),
        PitchMode::Written => written_shift(score),
    };
    let mei = |score: &Score, shift| {
        let mut m = Mei::new(score, shift, options.part);
        m.layout = layout.clone();
        xml::document(&m.document())
    };
    if shift.is_empty() {
        return mei(score, shift);
    }
    let written = transposed(score, &shift);
    mei(&written, shift)
}

/// Written from concert pitch, for each staff of a transposing instrument.
pub(crate) fn written_shift(score: &Score) -> HashMap<StaffId, Interval> {
    score
        .instruments()
        .iter()
        .filter_map(|i| i.sounds.map(|s| (i, s.inverted())))
        .flat_map(|(i, by)| i.staves.iter().map(move |s| (*s, by)))
        .collect()
}

/// The score with each transposing staff's notes moved to written pitch.
pub(crate) fn transposed(score: &Score, shift: &HashMap<StaffId, Interval>) -> Score {
    crate::transpose::written(score, shift)
}

struct Mei<'a> {
    score: &'a Score,
    /// Each event's successor in its voice, across bars.
    next: HashMap<EventId, EventId>,
    /// The events of each voice, in order, across bars.
    voices: HashMap<(StaffId, u8), Vec<EventId>>,
    accidentals: Accidentals,
    /// Notes that need `@tie`: `i` for a tie out of the document, `t` for one into it.
    tie_attrs: HashMap<String, &'static str>,
    /// Written from concert pitch, for each transposing staff drawn written.
    shift: HashMap<StaffId, Interval>,
    /// Each syllable's `wordpos` and `con`, by event and verse.
    syllables: HashMap<(EventId, u8), SylAttrs>,
    timing: Timing,
    /// The first bar of the movement whose `scoreDef` is being written.
    movement_start: std::cell::Cell<usize>,
    part: bool,
    layout: Layout,
}

/// A fermata's lift above where Verovio puts it, in half staff spaces
/// (`@vo`): Verovio sets it on the top line, touching a note in the top space.
const FERMATA_LIFT: u8 = 1;

impl<'a> Mei<'a> {
    fn new(score: &'a Score, shift: HashMap<StaffId, Interval>, part: bool) -> Mei<'a> {
        let mut voices: HashMap<(StaffId, u8), Vec<EventId>> = HashMap::new();
        for bar in score.bars() {
            for voice in &bar.voices {
                voices
                    .entry((voice.staff, voice.number))
                    .or_default()
                    .extend(voice.events());
            }
        }
        let next = voices
            .values()
            .flat_map(|ids| ids.windows(2).map(|w| (w[0], w[1])))
            .collect();
        let timing = score.timing();
        let syllables = syllables(score, &voices);
        let key = |bar: usize, staff: StaffId| staff_key(score, &shift, bar, staff);
        let accidentals = Accidentals::new(score, &timing, &next, &key);
        Mei {
            movement_start: std::cell::Cell::new(0),
            timing,
            score,
            next,
            voices,
            accidentals,
            tie_attrs: HashMap::new(),
            shift,
            syllables,
            part,
            layout: Layout::default(),
        }
    }

    fn document(mut self) -> El {
        let controls = self.controls();
        let header = self.score.header();
        let mut title_stmt =
            El::new("titleStmt").child(match header.and_then(|h| h.title.as_ref()) {
                Some(t) => El::new("title").text(t),
                None => El::new("title"),
            });
        if let Some(c) = header.and_then(|h| h.composer.as_ref()) {
            title_stmt.push(El::new("composer").text(c));
        }
        let head = El::new("meiHead").child(
            El::new("fileDesc")
                .child(title_stmt)
                .child(El::new("pubStmt")),
        );
        let endings = self.endings();
        let mut controls = controls;
        let declared = self.score.movements().to_vec();
        let mut mdivs = Vec::new();
        for (k, range) in self.score.movement_ranges().into_iter().enumerate() {
            let mut section = El::new("section").attr(
                "xml:id",
                if k == 0 {
                    "section".to_owned()
                } else {
                    format!("section-m{}", k + 1)
                },
            );
            let mut ending: Option<(usize, El)> = None;
            let mut skip_to = range.start;
            for index in range.clone() {
                if index < skip_to {
                    continue;
                }
                let run = if self.part {
                    self.rest_run(index, range.end, &controls)
                } else {
                    1
                };
                let bar = &self.score.bars()[index];
                if let Some((end, el)) = endings.get(&index) {
                    ending = Some((*end, el.clone()));
                }
                let target = match &mut ending {
                    Some((_, el)) => el,
                    None => &mut section,
                };
                if index > range.start {
                    let previous = &self.score.bars()[index - 1];
                    if previous.key != bar.key || previous.meter != bar.meter {
                        target.push(self.change(index, previous, bar));
                    }
                }
                let mut here = controls.remove(&index).unwrap_or_default();
                if index == range.start
                    && let Some(m) = declared.get(k)
                    && let Some(title) = &m.title
                {
                    // Verovio draws no heading for an `mdiv`, so the title is a
                    // direction over the movement's first bar.
                    here.push(
                        El::new("dir")
                            .attr("xml:id", format!("movement-{}", m.number))
                            .attr("staff", 1)
                            .attr("tstamp", "0")
                            .attr("place", "above")
                            .child(
                                El::new("rend")
                                    .attr("fontweight", "bold")
                                    .attr("fontsize", "large")
                                    .text(title),
                            ),
                    );
                }
                if index > range.start
                    && let Some(b) = self.layout.breaks.get(&index)
                {
                    let name = match b {
                        Break::System => "sb",
                        Break::Page => "pb",
                    };
                    target.push(El::new(name).attr("xml:id", format!("{name}-{index}")));
                }
                let measure = if run > 1 {
                    skip_to = index + run;
                    self.multi_rest(index, run, here)
                } else {
                    self.measure(index, here)
                };
                target.push(measure);
                if ending.as_ref().is_some_and(|(end, _)| *end == index + 1) {
                    let (_, el) = ending.take().expect("checked");
                    section.push(el);
                }
            }
            self.movement_start.set(range.start);
            let mut def = self.score_def();
            let mut mdiv = El::new("mdiv").attr("xml:id", "mdiv");
            if let Some(m) = declared.get(k) {
                mdiv.set("n", m.number);
                if let Some(t) = &m.title {
                    mdiv.set("label", t);
                }
            }
            if k > 0 {
                let suffix = format!("-m{}", k + 1);
                // Only the movement's own definitions repeat IDs; its bars and
                // events are numbered by index already.
                def.suffix_ids(&suffix);
                mdiv.suffix_ids(&suffix);
            }
            let score = El::new("score")
                .attr(
                    "xml:id",
                    if k == 0 {
                        "score".to_owned()
                    } else {
                        format!("score-m{}", k + 1)
                    },
                )
                .child(def)
                .child(section);
            mdivs.push(mdiv.child(score));
        }
        El::new("mei")
            .attr("xmlns", NS)
            .attr("meiversion", "5.1")
            .child(head)
            .child(El::new("music").child(mdivs.into_iter().fold(El::new("body"), El::child)))
    }

    /// Each ending's opening `ending`, by its first bar, with the bar after it.
    fn endings(&self) -> HashMap<usize, (usize, El)> {
        let bars = self.score.bars();
        let mut out = HashMap::new();
        for repeat in score_repeats(self.score).unwrap_or_default() {
            for (n, (range, _)) in repeat.endings.iter().enumerate() {
                let label: Vec<String> = bars[range.start]
                    .form
                    .passes
                    .iter()
                    .map(|r| {
                        if r.start() == r.end() {
                            format!("{}.", r.start())
                        } else {
                            format!("{}.–{}.", r.start(), r.end())
                        }
                    })
                    .collect();
                let el = El::new("ending")
                    .attr("xml:id", format!("ending-{}", range.start))
                    .attr("n", n + 1)
                    .attr("label", label.join(", "));
                out.insert(range.start, (range.end, el));
            }
        }
        out
    }

    /// The key a staff is drawn in.
    fn key(&self, bar: usize, staff: StaffId) -> Key {
        staff_key(self.score, &self.shift, bar, staff)
    }

    fn staff_n(&self, staff: StaffId) -> usize {
        staff.index() + 1
    }

    /// A `scoreDef` between bars where the key or meter changes.
    fn change(&self, index: usize, previous: &Bar, bar: &Bar) -> El {
        let mut change = El::new("scoreDef").attr("xml:id", format!("m{index}-def"));
        if previous.key != bar.key {
            change.set("keysig", keysig(bar.key));
            let mut staves: Vec<StaffId> = self.shift.keys().copied().collect();
            staves.sort();
            if !staves.is_empty() {
                let mut grp = El::new("staffGrp").attr("xml:id", format!("m{index}-staffgrp"));
                for s in staves {
                    let n = self.staff_n(s);
                    grp.push(
                        El::new("staffDef")
                            .attr("xml:id", format!("m{index}-staffdef-{n}"))
                            .attr("n", n)
                            .attr("keysig", keysig(self.key(index, s))),
                    );
                }
                change.push(grp);
            }
        }
        if previous.meter != bar.meter {
            change.set("meter.count", bar.meter.count());
            change.set("meter.unit", bar.meter.unit().denominator());
        }
        change
    }

    fn score_def(&self) -> El {
        let mut def = El::new("scoreDef").attr("xml:id", "scoredef");
        if let Some(first) = self.score.bars().get(self.movement_start.get()) {
            def.set("keysig", keysig(first.key));
            def.set("meter.count", first.meter.count());
            def.set("meter.unit", first.meter.unit().denominator());
        }
        let start = self.movement_start.get();
        if start == 0 {
            for head in page_heads(self.score, self.part) {
                def.push(head);
            }
        }
        let mut group = El::new("staffGrp").attr("xml:id", "staffgrp");
        if self.score.staves().is_empty() {
            group.push(placeholder_staff());
        }
        let mut open: Vec<(usize, El)> = Vec::new();
        for (index, instrument) in self.score.instruments().iter().enumerate() {
            for g in self
                .score
                .groups()
                .iter()
                .filter(|g| g.instruments.start == index)
            {
                let (symbol, word) = match g.level {
                    GroupLevel::Group => ("bracket", "group"),
                    GroupLevel::Subgroup => ("bracketsq", "subgroup"),
                };
                let el = El::new("staffGrp")
                    .attr("xml:id", format!("{word}-{index}"))
                    .attr("symbol", symbol)
                    .attr("bar.thru", "true");
                open.push((g.instruments.end, el));
            }
            let target: &mut El = match open.last_mut() {
                Some((_, el)) => el,
                None => &mut group,
            };
            let label = instrument.name.as_deref().unwrap_or(&instrument.short);
            let abbr = |id: String| {
                instrument
                    .abbr
                    .as_ref()
                    .map(|a| El::new("labelAbbr").attr("xml:id", id).text(a))
            };
            match instrument.staves.as_slice() {
                [one] => {
                    let n = self.staff_n(*one);
                    let label = El::new("label")
                        .attr("xml:id", format!("label-{n}"))
                        .text(label);
                    let mut def = self.staff_def(*one);
                    // A part's name is in its page heads, not beside its staff.
                    if !self.part {
                        def.push(label);
                        if let Some(a) = abbr(format!("labelabbr-{n}")) {
                            def.push(a);
                        }
                    }
                    target.push(def);
                }
                staves => {
                    let n = self.staff_n(staves[0]);
                    let mut inner = El::new("staffGrp")
                        .attr("xml:id", format!("staffgrp-{n}"))
                        .attr("symbol", "brace")
                        .attr("bar.thru", "true");
                    if !self.part {
                        inner.push(
                            El::new("label")
                                .attr("xml:id", format!("label-grp-{n}"))
                                .text(label),
                        );
                        if let Some(a) = abbr(format!("labelabbr-grp-{n}")) {
                            inner.push(a);
                        }
                    }
                    for &s in staves {
                        inner.push(self.staff_def(s));
                    }
                    target.push(inner);
                }
            }
            while open.last().is_some_and(|(end, _)| *end == index + 1) {
                let (_, done) = open.pop().expect("checked");
                match open.last_mut() {
                    Some((_, outer)) => outer.push(done),
                    None => group.push(done),
                }
            }
        }
        def.child(group)
    }

    fn staff_def(&self, staff: StaffId) -> El {
        let start = self.movement_start.get();
        let clef = if start > 0 {
            crate::print::clefs_in_force(self.score, start)
                .get(&staff)
                .copied()
        } else {
            None
        };
        let clef = clef
            .or(self.score.staves()[staff.index()].clef)
            .or_else(|| self.opening_clef(staff).map(|(_, c)| c))
            .unwrap_or_else(|| self.inferred_clef(staff));
        let (shape, line) = clef_shape(clef);
        let mut def = El::new("staffDef")
            .attr("xml:id", format!("staffdef-{}", self.staff_n(staff)))
            .attr("n", self.staff_n(staff))
            .attr("lines", clef.lines())
            .attr("clef.shape", shape)
            .attr("clef.line", line);
        if clef.is_percussion() {
            def.set("keysig", "0");
        }
        if let Some(by) = self.shift.get(&staff) {
            if !self.score.bars().is_empty() {
                def.set("keysig", keysig(self.key(start, staff)));
            }
            let sounds = by.inverted();
            def.set("trans.diat", sounds.steps());
            def.set("trans.semi", sounds.semitones());
        }
        def
    }

    /// A clef change opening a staff's first voice 1 line, with that bar's
    /// index: in a fragment it states the clef, so it goes in the `staffDef`.
    fn opening_clef(&self, staff: StaffId) -> Option<(usize, Clef)> {
        let (index, voice) = self.score.bars().iter().enumerate().find_map(|(i, b)| {
            b.voice(staff, 1)
                .filter(|v| !v.items.is_empty())
                .map(|v| (i, v))
        })?;
        match voice.items.first() {
            Some(VoiceItem::Marker(Marker::Clef(c))) => Some((index, *c)),
            _ => None,
        }
    }

    /// Bass if the staff's notes average below middle C, otherwise treble.
    fn inferred_clef(&self, staff: StaffId) -> Clef {
        let semitones: Vec<i32> = self
            .score
            .events()
            .iter()
            .filter(|e| e.at.staff == staff)
            .flat_map(|e| pitches(&e.kind).iter().map(|p| p.semitone()))
            .collect();
        let sum: i32 = semitones.iter().sum();
        if !semitones.is_empty() && sum < 60 * semitones.len() as i32 {
            Clef::Bass
        } else {
            Clef::Treble
        }
    }

    /// Whether a bar is only rests.
    fn resting(&self, index: usize) -> bool {
        let bar = &self.score.bars()[index];
        bar.len.is_none()
            && bar.voices.iter().all(|v| {
                v.dynamics.is_empty()
                    && v.items.iter().all(|item| match item {
                        VoiceItem::Event(id) => {
                            let e = self.score.event(*id);
                            matches!(e.kind, EventKind::Rest(_) | EventKind::BarRest)
                                && e.marks.is_empty()
                                && e.dynamic.is_none()
                                && e.texts.is_empty()
                        }
                        _ => false,
                    })
            })
    }

    /// How many bars from `start` make one multi-bar rest: 1 if none. The
    /// first bar may carry what starts at a bar (a rehearsal mark, a repeat
    /// start, a tempo); a run stops before a bar that carries any of these or
    /// changes key or meter, and after one that ends with a barline, a repeat
    /// or a jump. Endings are never combined.
    fn rest_run(&self, start: usize, end: usize, controls: &HashMap<usize, Vec<El>>) -> usize {
        let bars = self.score.bars();
        if !self.resting(start) || !bars[start].form.passes.is_empty() {
            return 1;
        }
        let mut k = start + 1;
        while k < end {
            let (prev, bar) = (&bars[k - 1].form, &bars[k]);
            let closed = prev.barline.is_some()
                || prev.repeat_end.is_some()
                || prev.jump.is_some()
                || prev.exit.is_some();
            let starts = &bar.form;
            let marked = starts.rehearsal.is_some()
                || starts.repeat_start
                || !starts.passes.is_empty()
                || starts.label.is_some()
                || !bar.tempo.is_empty()
                || !bar.chords.is_empty()
                || bars[k - 1].key != bar.key
                || bars[k - 1].meter != bar.meter
                || controls.get(&k).is_some_and(|c| !c.is_empty());
            if closed || marked || !self.resting(k) || self.layout.breaks.contains_key(&k) {
                break;
            }
            k += 1;
        }
        k - start
    }

    /// One measure standing for `count` resting bars from `index`, with the
    /// first bar's controls and left barline and the last bar's right.
    fn multi_rest(&self, index: usize, count: usize, controls: Vec<El>) -> El {
        let bar = &self.score.bars()[index];
        let mut measure = El::new("measure")
            .attr("n", bar.number)
            .attr("xml:id", format!("m{index}"));
        self.barlines(&mut measure, bar, &self.score.bars()[index + count - 1]);
        for s in 0..self.score.staves().len() {
            let n = self.staff_n(StaffId(s as u32));
            measure.push(
                El::new("staff")
                    .attr("xml:id", format!("m{index}-s{n}"))
                    .attr("n", n)
                    .child(
                        El::new("layer")
                            .attr("xml:id", format!("m{index}-s{n}-l1"))
                            .attr("n", 1)
                            .child(
                                El::new("multiRest")
                                    .attr("xml:id", format!("m{index}-s{n}-rest"))
                                    .attr("num", count),
                            ),
                    ),
            );
        }
        for c in controls {
            measure.push(c);
        }
        measure
    }

    /// A measure's left barline from its first bar and right from its last.
    fn barlines(&self, measure: &mut El, first: &Bar, last: &Bar) {
        if first.form.repeat_start {
            measure.set("left", "rptstart");
        }
        let right = match (last.form.repeat_end, last.form.barline) {
            (Some(_), _) => Some("rptend"),
            (None, Some(Barline::Double)) => Some("dbl"),
            (None, Some(Barline::Dashed)) => Some("dashed"),
            (None, Some(Barline::Final)) => Some("end"),
            (None, None) => None,
        };
        if let Some(right) = right {
            measure.set("right", right);
        }
    }

    fn measure(&self, index: usize, controls: Vec<El>) -> El {
        let bar = &self.score.bars()[index];
        let mut measure = El::new("measure")
            .attr("n", bar.number)
            .attr("xml:id", format!("m{index}"));
        if bar.len.is_some() {
            measure.set("metcon", "false");
        }
        self.barlines(&mut measure, bar, bar);
        if self.score.staves().is_empty() {
            measure.push(
                El::new("staff")
                    .attr("xml:id", format!("m{index}-s1"))
                    .attr("n", 1)
                    .child(
                        El::new("layer")
                            .attr("xml:id", format!("m{index}-s1-l1"))
                            .attr("n", 1)
                            .child(El::new("mSpace").attr("xml:id", format!("m{index}-space"))),
                    ),
            );
        }
        for s in 0..self.score.staves().len() {
            let staff = StaffId(s as u32);
            let n = self.staff_n(staff);
            let mut el = El::new("staff")
                .attr("xml:id", format!("m{index}-s{n}"))
                .attr("n", n);
            let mut voices: Vec<_> = bar
                .voices
                .iter()
                .filter(|v| v.staff == staff && !v.items.is_empty())
                .collect();
            voices.sort_by_key(|v| v.number);
            if voices.is_empty() {
                let rest = El::new("mRest").attr("xml:id", format!("m{index}-s{n}-rest"));
                el.push(
                    El::new("layer")
                        .attr("xml:id", format!("m{index}-s{n}-l1"))
                        .attr("n", 1)
                        .child(rest),
                );
            }
            for voice in voices {
                let id = format!("m{index}-s{n}-l{}", voice.number);
                let mut layer = El::new("layer").attr("xml:id", &id).attr("n", voice.number);
                let mut items = voice.items.as_slice();
                let in_staff_def = self.score.staves()[staff.index()].clef.is_none()
                    && voice.number == 1
                    && self
                        .opening_clef(staff)
                        .is_some_and(|(bar, _)| bar == index);
                if in_staff_def {
                    items = &items[1..];
                }
                let mut draw = staff;
                let skipped = voice.items.len() - items.len();
                let beams: Vec<Range<usize>> =
                    crate::beam::groups(self.score, &self.timing, index, &voice.items)
                        .into_iter()
                        .filter(|r| r.start >= skipped)
                        .map(|r| r.start - skipped..r.end - skipped)
                        .collect();
                self.items(items, &beams, &mut layer, &id, staff, &mut draw);
                el.push(layer);
            }
            measure.push(el);
        }
        for c in controls {
            measure.push(c);
        }
        measure
    }

    /// A layer's or tuplet's items; `prefix` names the clef changes in it.
    /// `draw` is the staff the events are drawn on, `home` unless a
    /// `<staff=…>` moved them; events away from home carry `staff`.
    fn items(
        &self,
        items: &[VoiceItem],
        beams: &[Range<usize>],
        parent: &mut El,
        prefix: &str,
        home: StaffId,
        draw: &mut StaffId,
    ) {
        let placed = |el: El, draw: StaffId| {
            if draw == home {
                el
            } else {
                el.attr("staff", self.staff_n(draw))
            }
        };
        let mut beam: Option<El> = None;
        for (k, item) in items.iter().enumerate() {
            if let Some(r) = beams.iter().find(|r| r.start == k) {
                beam = Some(
                    El::new("beam").attr_opt(
                        "xml:id",
                        items[r.clone()]
                            .iter()
                            .find_map(first_event)
                            .map(|e| format!("b{}", e.index())),
                    ),
                );
            }
            {
                let parent: &mut El = match beam.as_mut() {
                    Some(b) => b,
                    None => &mut *parent,
                };
                match item {
                    VoiceItem::Marker(Marker::Staff(s)) => *draw = *s,
                    VoiceItem::Marker(Marker::Clef(clef)) => {
                        let (shape, line) = clef_shape(*clef);
                        parent.push(
                            El::new("clef")
                                .attr("xml:id", format!("{prefix}-k{k}"))
                                .attr("shape", shape)
                                .attr("line", line),
                        );
                    }
                    VoiceItem::Marker(_) => {}
                    VoiceItem::Event(id) => {
                        let el = placed(self.event(*id), *draw);
                        match self.score.event(*id).tremolo() {
                            Some(t) if self.score.event(*id).kind.is_sounding() => parent.push(
                                tremolo(
                                    El::new("bTrem").attr("xml:id", format!("bt{}", id.index())),
                                    t,
                                )
                                .child(el),
                            ),
                            _ => parent.push(el),
                        }
                    }
                    VoiceItem::Tuplet(t) if t.tremolo.is_some() => {
                        let first = t.items.first().and_then(first_event);
                        let mut group = tremolo(
                            El::new("fTrem")
                                .attr_opt("xml:id", first.map(|e| format!("ft{}", e.index()))),
                            t.tremolo.expect("a tremolo"),
                        );
                        let inner = format!("{prefix}-t{k}");
                        self.items(&t.items, &[], &mut group, &inner, home, draw);
                        parent.push(group);
                    }
                    VoiceItem::Tuplet(t) => {
                        let first = t.items.first().and_then(first_event);
                        let mut tuplet = El::new("tuplet")
                            .attr_opt("xml:id", first.map(|e| format!("t{}", e.index())))
                            .attr("num", t.actual)
                            .attr("numbase", t.normal);
                        let inner = format!("{prefix}-t{k}");
                        let groups = crate::beam::tuplet_groups(self.score, &t.items);
                        self.items(&t.items, &groups, &mut tuplet, &inner, home, draw);
                        parent.push(tuplet);
                    }
                    VoiceItem::Grace(g) => {
                        let mut grace =
                            crate::beam::grace_beamed(self.score, &g.events).then(|| {
                                El::new("beam").attr("xml:id", format!("b{}", g.events[0].index()))
                            });
                        for &id in &g.events {
                            let el = placed(self.event(id), *draw);
                            // MEI's `unacc` is the slashed acciaccatura; `acc` is unslashed.
                            let el = el.attr("grace", if g.slashed { "unacc" } else { "acc" });
                            match grace.as_mut() {
                                Some(b) => b.push(el),
                                None => parent.push(el),
                            }
                        }
                        if let Some(b) = grace {
                            parent.push(b);
                        }
                    }
                }
            }
            if beams.iter().any(|r| r.end == k + 1)
                && let Some(b) = beam.take()
            {
                parent.push(b);
            }
        }
    }

    /// `verse` and `syl` for each of the event's syllables; a hold has none.
    fn verses(&self, el: &mut El, id: EventId, xml_id: &str) {
        for (verse, lyric) in &self.score.event(id).lyrics {
            let Lyric::Syllable { text, .. } = lyric else {
                continue;
            };
            let (wordpos, con) = self.syllables[&(id, *verse)];
            el.push(
                El::new("verse")
                    .attr("xml:id", format!("{xml_id}-v{verse}"))
                    .attr("n", verse)
                    .child(
                        El::new("syl")
                            .attr("xml:id", format!("{xml_id}-v{verse}-s"))
                            .attr_opt("wordpos", wordpos)
                            .attr_opt("con", con)
                            .text(text),
                    ),
            );
        }
    }

    fn event(&self, id: EventId) -> El {
        let event = self.score.event(id);
        let xml_id = event_id(id);
        match &event.kind {
            EventKind::Note { pitch, duration } => {
                let note = El::new("note").attr("xml:id", &xml_id);
                let note = self.pitch(note, *pitch, id, 0, &xml_id);
                let mut note = with_duration(note, *duration).attr_opt("artic", artic(event));
                self.verses(&mut note, id, &xml_id);
                note
            }
            EventKind::Chord { pitches, duration } => {
                let mut chord = with_duration(El::new("chord").attr("xml:id", &xml_id), *duration)
                    .attr_opt("artic", artic(event));
                for (k, p) in pitches.iter().enumerate() {
                    let note_id = format!("{xml_id}-{k}");
                    let note = El::new("note").attr("xml:id", &note_id);
                    chord.push(self.pitch(note, *p, id, k, &note_id));
                }
                self.verses(&mut chord, id, &xml_id);
                chord
            }
            EventKind::Hit { hits, duration } => {
                let lines = self
                    .score
                    .percussion_clef(event.at.staff)
                    .map_or(5, |c| c.lines());
                let hit = |h: &crate::model::Hit, note_id: &str, artic: Option<String>| {
                    let artic = match (artic, h.open) {
                        (Some(a), true) => Some(format!("{a} open")),
                        (None, true) => Some("open".to_owned()),
                        (a, false) => a,
                    };
                    El::new("note")
                        .attr("xml:id", note_id)
                        .attr("loc", h.place.loc(lines))
                        .attr_opt("head.shape", h.place.head.map(head_shape))
                        .attr_opt("head.mod", h.ghost.then_some("paren"))
                        .attr_opt("artic", artic)
                        .attr_opt("tie", self.tie_attrs.get(note_id))
                };
                if let [one] = hits.as_slice() {
                    let mut note = with_duration(hit(one, &xml_id, artic(event)), *duration);
                    self.verses(&mut note, id, &xml_id);
                    note
                } else {
                    let mut chord =
                        with_duration(El::new("chord").attr("xml:id", &xml_id), *duration)
                            .attr_opt("artic", artic(event));
                    for (k, h) in hits.iter().enumerate() {
                        chord.push(hit(h, &format!("{xml_id}-{k}"), None));
                    }
                    self.verses(&mut chord, id, &xml_id);
                    chord
                }
            }
            EventKind::Rest(d) => with_duration(El::new("rest").attr("xml:id", &xml_id), *d),
            EventKind::Spacer(d) => with_duration(El::new("space").attr("xml:id", &xml_id), *d),
            EventKind::BarRest => El::new("mRest").attr("xml:id", &xml_id),
        }
    }

    fn pitch(
        &self,
        note: El,
        pitch: crate::model::Pitch,
        id: EventId,
        k: usize,
        xml_id: &str,
    ) -> El {
        let (accid, ges) = self.accidentals.of(id, k);
        note.attr("pname", pitch.step().letter().to_ascii_lowercase())
            .attr("oct", pitch.octave())
            .attr_opt("accid", accid)
            .attr_opt("accid.ges", ges)
            .attr_opt("tie", self.tie_attrs.get(xml_id))
    }

    /// Every control event, by the index of the bar it starts in, with IDs
    /// `c{n}` in document order. Also fills `tie_attrs`, which the notes read.
    fn controls(&mut self) -> HashMap<usize, Vec<El>> {
        let mut out: HashMap<usize, Vec<El>> = HashMap::new();
        let score = self.score;
        for (i, event) in score.events().iter().enumerate() {
            let id = EventId(i as u32);
            for el in self.event_controls(id, event) {
                out.entry(event.at.bar).or_default().push(el);
            }
        }
        for (index, span) in score.spans().iter().enumerate() {
            if let Some((bar, el)) = self.span(index, span.kind, span.start, span.end, span.place) {
                out.entry(bar).or_default().push(el);
            }
        }
        let timing = score.timing();
        for (index, bar) in score.bars().iter().enumerate() {
            let els = self.form_controls(index, &timing);
            out.entry(index).or_default().extend(els);
            for voice in &bar.voices {
                let els = self.marker_controls(index, voice, &timing);
                out.entry(index).or_default().extend(els);
            }
        }
        for (index, bar) in score.bars().iter().enumerate() {
            let list = out.entry(index).or_default();
            list.extend(self.tempo(index));
            for (offset, item) in &bar.chords {
                let text = match item {
                    crate::model::ChordItem::Symbol(s) => s.to_string(),
                    crate::model::ChordItem::Text(t) => t.clone(),
                };
                list.push(
                    El::new("harm")
                        .attr("staff", 1)
                        .attr("tstamp", self.tstamp(index, *offset))
                        .text(&text),
                );
            }
            for voice in &bar.voices {
                for (offset, d) in &voice.dynamics {
                    list.push(
                        El::new("dynam")
                            .attr("staff", self.staff_n(voice.staff))
                            .attr("layer", voice.number)
                            .attr("tstamp", self.tstamp(index, *offset))
                            .text(d.name()),
                    );
                }
            }
        }
        let mut n = 0;
        for index in 0..score.bars().len() {
            for el in out.get_mut(&index).into_iter().flatten() {
                el.set("xml:id", format!("c{n}"));
                n += 1;
            }
        }
        out
    }

    /// Rehearsal marks, signs, exits, jumps and play counts, above the top staff.
    fn form_controls(&self, index: usize, timing: &Timing) -> Vec<El> {
        let bar = &self.score.bars()[index];
        let form = &bar.form;
        let last = bar
            .voices
            .iter()
            .min_by_key(|v| (v.staff, v.number))
            .and_then(|v| v.events().last().copied())
            .map_or_else(
                || "1".to_owned(),
                |id| self.tstamp(index, timing.event(id).onset),
            );
        let above = |name: &'static str, tstamp: &str| {
            El::new(name)
                .attr("staff", 1)
                .attr("tstamp", tstamp)
                .attr("place", "above")
        };
        let mut out = Vec::new();
        if let Some(r) = &form.rehearsal {
            out.push(
                above("reh", "1").child(
                    El::new("rend")
                        .attr("xml:id", format!("m{index}-reh-box"))
                        .attr("rend", "box")
                        .text(r),
                ),
            );
        }
        if let Some(label) = form.label {
            out.push(above("repeatMark", "1").attr("func", label.name()));
        }
        if let Some(exit) = form.exit {
            let (func, text) = match exit {
                Exit::Coda => ("coda", "To Coda"),
                Exit::Fine => ("fine", "Fine"),
            };
            out.push(above("repeatMark", &last).attr("func", func).text(text));
        }
        if let Some(jump) = form.jump {
            let (func, mut text) = match jump.target {
                JumpTarget::Start => ("daCapo", "D.C.".to_owned()),
                JumpTarget::Segno => ("dalSegno", "D.S.".to_owned()),
            };
            match jump.then {
                Some(Exit::Coda) => text.push_str(" al Coda"),
                Some(Exit::Fine) => text.push_str(" al Fine"),
                None => {}
            }
            if jump.retake {
                text.push_str(" (con rip.)");
            }
            out.push(above("repeatMark", &last).attr("func", func).text(&text));
        }
        if let Some(plays) = form.repeat_end.filter(|n| *n > 2) {
            out.push(above("dir", &last).text(&format!("Play {plays} times")));
        }
        out
    }

    /// Techniques and mutes as directions on the next event; breaths and
    /// caesuras at the end of the event before them.
    fn marker_controls(&self, bar: usize, voice: &Voice, timing: &Timing) -> Vec<El> {
        fn flat(items: &[VoiceItem], out: &mut Vec<Result<EventId, Marker>>) {
            for item in items {
                match item {
                    VoiceItem::Event(id) => out.push(Ok(*id)),
                    VoiceItem::Tuplet(t) => flat(&t.items, out),
                    VoiceItem::Grace(g) => out.extend(g.events.iter().map(|id| Ok(*id))),
                    VoiceItem::Marker(m) => out.push(Err(*m)),
                }
            }
        }
        let mut items = Vec::new();
        flat(&voice.items, &mut items);
        let staff = self.staff_n(voice.staff);
        let mut out = Vec::new();
        let mut pending: Vec<&'static str> = Vec::new();
        let mut last: Option<EventId> = None;
        for item in items {
            match item {
                Ok(id) => {
                    for text in pending.drain(..) {
                        out.push(
                            El::new("dir")
                                .attr("staff", staff)
                                .attr("startid", format!("#{}", event_id(id)))
                                .attr("place", "above")
                                .text(text),
                        );
                    }
                    last = Some(id);
                }
                Err(Marker::Technique(Technique::Pizz)) => pending.push("pizz."),
                Err(Marker::Technique(Technique::Arco)) => pending.push("arco"),
                Err(Marker::Mute(true)) => pending.push("con sord."),
                Err(Marker::Mute(false)) => pending.push("senza sord."),
                Err(m @ (Marker::Breath | Marker::Caesura)) => {
                    let Some(prev) = last else { continue };
                    let t = timing.event(prev);
                    let name = if m == Marker::Breath {
                        "breath"
                    } else {
                        "caesura"
                    };
                    out.push(
                        El::new(name)
                            .attr("staff", staff)
                            .attr("tstamp", self.tstamp(bar, t.onset + t.length)),
                    );
                }
                Err(_) => {}
            }
        }
        out
    }

    fn event_controls(&mut self, id: EventId, event: &Event) -> Vec<El> {
        let staff = self.staff_n(event.at.staff);
        let start = format!("#{}", event_id(id));
        let at = |name: &'static str| El::new(name).attr("staff", staff).attr("startid", &start);
        let mut out = Vec::new();
        if let Some(d) = event.dynamic {
            out.push(at("dynam").text(d.name()));
        }
        if let Some(d) = event.reminder {
            out.push(at("dynam").text(&format!("({})", d.name())));
        }
        for text in &event.texts {
            let place = match text.placement {
                Some(Placement::Above) => Some("above"),
                Some(Placement::Below) => Some("below"),
                None => None,
            };
            out.push(at("dir").attr_opt("place", place).text(&text.text));
        }
        for mark in &event.marks {
            let name = match mark {
                Mark::Ferm => "fermata",
                Mark::Tr => "trill",
                Mark::Turn => "turn",
                Mark::Mord => "mordent",
                Mark::Arp => "arpeg",
                _ => continue,
            };
            out.push(match mark {
                Mark::Ferm => at(name).attr("vo", FERMATA_LIFT),
                _ => at(name),
            });
        }
        let score = self.score;
        let notes = |e: EventId| note_ids(score, e);
        // A tie cut by a fragment's edge is also drawn, as a half tie from or
        // to the bar line: Verovio draws nothing for `@tie` alone.
        if event.tied_in {
            for (_, n) in notes(id) {
                out.push(
                    El::new("tie")
                        .attr("staff", staff)
                        .attr("tstamp", "0")
                        .attr("endid", format!("#{n}")),
                );
                self.tie_attrs.insert(n, "t");
            }
        }
        match (event.connector, self.next.get(&id).copied()) {
            (Some(Connector::Tie), None) => {
                let bar = event.at.bar;
                let end = self.tstamp(bar, self.score.bars()[bar].length());
                for (_, n) in notes(id) {
                    out.push(
                        El::new("tie")
                            .attr("staff", staff)
                            .attr("startid", format!("#{n}"))
                            .attr("tstamp2", format!("0m+{end}")),
                    );
                    self.tie_attrs.insert(n, "i");
                }
            }
            (Some(Connector::Tie), Some(to)) => {
                let ends = notes(to);
                for (p, from) in notes(id) {
                    if let Some((_, end)) = ends.iter().find(|(q, _)| *q == p) {
                        out.push(
                            El::new("tie")
                                .attr("staff", staff)
                                .attr("startid", format!("#{from}"))
                                .attr("endid", format!("#{end}")),
                        );
                    }
                }
            }
            (Some(c @ (Connector::Gliss | Connector::Port)), Some(to))
                if self.score.event(to).kind.is_sounding() =>
            {
                let el = at("gliss").attr("endid", format!("#{}", event_id(to)));
                out.push(if c == Connector::Port {
                    el.attr("type", "port")
                } else {
                    el
                });
            }
            _ => {}
        }
        out
    }

    /// The staff an event is drawn on: its own, unless a `<staff=…>` before
    /// it in its bar moved it.
    fn drawn_staff(&self, id: EventId) -> StaffId {
        fn walk(items: &[VoiceItem], id: EventId, draw: &mut StaffId) -> bool {
            for item in items {
                match item {
                    VoiceItem::Marker(Marker::Staff(s)) => *draw = *s,
                    VoiceItem::Event(e) if *e == id => return true,
                    VoiceItem::Tuplet(t) if walk(&t.items, id, draw) => return true,
                    VoiceItem::Grace(g) if g.events.contains(&id) => return true,
                    _ => {}
                }
            }
            false
        }
        let at = self.score.event(id).at;
        let mut draw = at.staff;
        if let Some(v) = self.score.bars()[at.bar]
            .voices
            .iter()
            .find(|v| v.staff == at.staff && v.number == at.voice)
        {
            walk(&v.items, id, &mut draw);
        }
        draw
    }

    /// The side a slur between notes drawn on two staves curves to: toward
    /// its voice's own staff, which Verovio's own choice crosses the beam
    /// from or loops around.
    fn cross_staff_side(&self, first: EventId, last: EventId) -> Option<&'static str> {
        let (a, b) = (self.drawn_staff(first), self.drawn_staff(last));
        if a == b {
            return None;
        }
        let home = self.score.event(first).at.staff;
        let higher = if a.0 < b.0 { a } else { b };
        Some(if home.0 > higher.0 { "below" } else { "above" })
    }

    /// A span as a control event, and the bar it starts in.
    fn span(
        &self,
        _index: usize,
        kind: SpanKind,
        start: Anchor,
        end: Option<Anchor>,
        place: Option<Placement>,
    ) -> Option<(usize, El)> {
        let (name, extra): (&'static str, Vec<(&'static str, &'static str)>) = match kind {
            SpanKind::Slur => ("slur", vec![]),
            SpanKind::Cresc => ("hairpin", vec![("form", "cres")]),
            SpanKind::Dim => ("hairpin", vec![("form", "dim")]),
            SpanKind::Trill => ("trill", vec![("extender", "true")]),
            SpanKind::Ottava8va => ("octave", vec![("dis", "8"), ("dis.place", "above")]),
            SpanKind::Ottava8vb => ("octave", vec![("dis", "8"), ("dis.place", "below")]),
            SpanKind::Pedal => ("pedal", vec![("dir", "down"), ("form", "line")]),
            SpanKind::Rit { .. } | SpanKind::Accel { .. } => ("dir", vec![("extender", "true")]),
        };
        let mut el = El::new(name);
        for (k, v) in extra {
            el.set(k, v);
        }
        let side = |p: Placement| match p {
            Placement::Above => "above",
            Placement::Below => "below",
        };
        match (kind, place) {
            (SpanKind::Slur, Some(p)) => el.set("curvedir", side(p)),
            (SpanKind::Cresc | SpanKind::Dim, Some(p)) => el.set("place", side(p)),
            _ => {}
        }
        let line = |a: Anchor| -> SpanLine {
            match a {
                Anchor::Event(id) => {
                    let at = self.score.event(id).at;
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
                Anchor::Before(l) => l,
            }
        };
        let start_line = line(start);
        let start_bar = match start_line {
            SpanLine::Notes { staff, voice } => {
                let first = match start {
                    Anchor::Event(id) => id,
                    _ => *self.voices.get(&(staff, voice))?.first()?,
                };
                let start_bar = self.score.event(first).at.bar;
                el.set("staff", self.staff_n(staff));
                // Cut by a fragment's start: drawn open from the bar line.
                let continued = matches!(start, Anchor::Before(_));
                if continued {
                    el.set("layer", voice);
                    el.set("tstamp", "0");
                } else {
                    el.set("startid", format!("#{}", event_id(first)));
                }
                match end {
                    Some(Anchor::Event(last)) if continued && kind != SpanKind::Slur => {
                        // From the bar line to the end of the note it closes on,
                        // which an `endid` would collapse to nothing.
                        let t = self.timing.event(last);
                        let bar = self.score.event(last).at.bar;
                        let beat = self.tstamp(bar, t.onset + t.length);
                        el.set("tstamp2", format!("{}m+{beat}", bar - start_bar));
                    }
                    Some(Anchor::Event(last)) => {
                        if kind == SpanKind::Slur
                            && !continued
                            && place.is_none()
                            && let Some(dir) = self.cross_staff_side(first, last)
                        {
                            el.set("curvedir", dir);
                        }
                        el.set("endid", format!("#{}", event_id(last)))
                    }
                    _ => {
                        // Cut by a fragment's end: drawn open to the last bar line.
                        let last = self.score.bars().len() - 1;
                        let beat = self.tstamp(last, self.score.bars()[last].length());
                        el.set("tstamp2", format!("{}m+{beat}", last - start_bar));
                    }
                }
                start_bar
            }
            SpanLine::Dyn { .. } | SpanLine::Tempo => {
                let (bar, offset) = match start {
                    Anchor::Beat { bar, offset, .. } => (bar, offset),
                    _ => (0, Fraction::ZERO),
                };
                let continued = matches!(start, Anchor::Before(_));
                match start_line {
                    SpanLine::Dyn { staff, voice } => {
                        el.set("staff", self.staff_n(staff));
                        el.set("layer", voice);
                    }
                    _ => el.set("staff", 1),
                }
                el.set(
                    "tstamp",
                    if continued {
                        "0".to_owned()
                    } else {
                        self.tstamp(bar, offset)
                    },
                );
                let (end_bar, end_beat) = match end {
                    Some(Anchor::Beat {
                        bar: b, offset: o, ..
                    }) => (b, self.tstamp(b, o)),
                    _ => {
                        let last = self.score.bars().len() - 1;
                        (last, self.tstamp(last, self.score.bars()[last].length()))
                    }
                };
                el.set("tstamp2", format!("{}m+{end_beat}", end_bar - bar));
                bar
            }
        };
        let el = match kind {
            SpanKind::Rit { .. } => el.text("rit."),
            SpanKind::Accel { .. } => el.text("accel."),
            _ => el,
        };
        Some((start_bar, el))
    }

    fn tempo(&self, index: usize) -> Vec<El> {
        let bar = &self.score.bars()[index];
        let mut out = Vec::new();
        let mut offsets: Vec<Fraction> = bar.tempo.iter().map(|(o, _)| *o).collect();
        offsets.dedup();
        for offset in offsets {
            let items: Vec<&TempoItem> = bar
                .tempo
                .iter()
                .filter(|(o, _)| *o == offset)
                .map(|(_, i)| i)
                .collect();
            let tstamp = self.tstamp(index, offset);
            let bpm = items.iter().find_map(|i| match i {
                TempoItem::Tempo(n) => Some(*n),
                _ => None,
            });
            let texts: Vec<&crate::model::Text> = items
                .iter()
                .filter_map(|i| match i {
                    TempoItem::Text(t) => Some(t),
                    _ => None,
                })
                .collect();
            let tempo = |text: Option<&crate::model::Text>, bpm: Option<u32>| {
                let place = text.and_then(|t| t.placement).map(|p| match p {
                    Placement::Above => "above",
                    Placement::Below => "below",
                });
                let el = El::new("tempo")
                    .attr("staff", 1)
                    .attr("tstamp", &tstamp)
                    .attr_opt("place", place)
                    .attr_opt("midi.bpm", bpm)
                    .attr_opt("mm", bpm)
                    .attr_opt("mm.unit", bpm.map(|_| 4));
                // Verovio draws a tempo's text only: the metronome mark is
                // written out, its note in the music font.
                let el = match (text, bpm) {
                    (Some(t), Some(_)) => el.text(&format!("{} ", t.text)),
                    (Some(t), None) => el.text(&t.text),
                    (None, _) => el,
                };
                match bpm {
                    Some(n) => el
                        .child(El::new("rend").attr("glyph.auth", "smufl").text("\u{E1D5}"))
                        .text(&format!(" = {n}")),
                    None => el,
                }
            };
            match texts.split_first() {
                Some((first, rest)) => {
                    out.push(tempo(Some(first), bpm));
                    for t in rest {
                        out.push(tempo(Some(t), None));
                    }
                }
                None if bpm.is_some() => out.push(tempo(None, bpm)),
                None => {}
            }
            for item in &items {
                match item {
                    TempoItem::ATempo => out.push(
                        El::new("tempo")
                            .attr("staff", 1)
                            .attr("tstamp", &tstamp)
                            .text("a tempo"),
                    ),
                    TempoItem::Fermata => {
                        // On the note each staff starts there, so it centres
                        // on its head; a beat drawn alone sits a little left.
                        let mut unheld = Vec::new();
                        for s in 0..self.score.staves().len().max(1) {
                            let staff = StaffId::from_index(s);
                            match self.starting_at(index, staff, offset) {
                                Some(id) => out.push(
                                    El::new("fermata")
                                        .attr("staff", self.staff_n(staff))
                                        .attr("vo", FERMATA_LIFT)
                                        .attr("startid", format!("#{}", event_id(id))),
                                ),
                                None => unheld.push(self.staff_n(staff).to_string()),
                            }
                        }
                        if !unheld.is_empty() {
                            out.push(
                                El::new("fermata")
                                    .attr("staff", unheld.join(" "))
                                    .attr("vo", FERMATA_LIFT)
                                    .attr("tstamp", &tstamp),
                            );
                        }
                    }
                    // A reminder in brackets: "(♩ = 72)".
                    TempoItem::Reminder(n) => out.push(
                        El::new("tempo")
                            .attr("staff", 1)
                            .attr("tstamp", &tstamp)
                            .attr("place", "above")
                            .attr("midi.bpm", n)
                            .attr("mm", n)
                            .attr("mm.unit", 4)
                            .text("(")
                            .child(El::new("rend").attr("glyph.auth", "smufl").text("\u{E1D5}"))
                            .text(&format!(" = {n})")),
                    ),
                    _ => {}
                }
            }
        }
        out
    }

    /// The note, chord or rest a staff starts at `offset` in bar `bar`, from
    /// its lowest-numbered voice; grace notes and spacers are passed over.
    fn starting_at(&self, bar: usize, staff: StaffId, offset: Fraction) -> Option<EventId> {
        let mut numbers: Vec<u8> = self
            .voices
            .keys()
            .filter(|(s, _)| *s == staff)
            .map(|(_, v)| *v)
            .collect();
        numbers.sort_unstable();
        numbers.into_iter().find_map(|v| {
            self.voices[&(staff, v)].iter().copied().find(|&id| {
                let event = self.score.event(id);
                let t = self.timing.event(id);
                event.at.bar == bar
                    && t.onset == offset
                    && (t.length > Fraction::ZERO
                        || matches!(event.kind, crate::model::EventKind::BarRest))
                    && !matches!(event.kind, crate::model::EventKind::Spacer(_))
            })
        })
    }

    /// An offset as MEI's `tstamp`: beats of the meter's unit, from 1.
    fn tstamp(&self, bar: usize, offset: Fraction) -> String {
        let unit = self.score.bars()[bar].meter.unit().length();
        decimal(offset / unit + Fraction::ONE)
    }
}

/// The title block on the first page, and from the second the title small
/// with the page number on the right (story 042). None for a fragment. They
/// carry no IDs: a one-page score never draws the running heads.
fn page_heads(score: &Score, part: bool) -> Vec<El> {
    let Some(header) = score.header() else {
        return Vec::new();
    };
    let part_name = match score.instruments() {
        [one] if part => one.name.clone(),
        _ => None,
    };
    let rend = |halign: &str, valign: &str| {
        El::new("rend")
            .attr("halign", halign)
            .attr("valign", valign)
    };
    let mut first = El::new("pgHead").attr("func", "first");
    if let Some(t) = &header.title {
        first
            .push(rend("center", "top").child(El::new("rend").attr("fontsize", "x-large").text(t)));
    }
    if let Some(name) = &part_name {
        first.push(rend("left", "bottom").text(name));
    }
    if let Some(c) = &header.composer {
        first.push(rend("right", "bottom").text(c));
    }
    let running = |func: &str, edge: &str| {
        let mut head = El::new("pgHead").attr("func", func);
        let number = || rend(edge, "top").child(El::new("num").attr("label", "page").text("#"));
        if edge == "left" {
            head.push(number());
        }
        if let Some(name) = &part_name {
            head.push(rend("left", "top").text(name));
        }
        if let Some(t) = &header.title {
            head.push(
                rend("center", "top").child(El::new("rend").attr("fontsize", "small").text(t)),
            );
        }
        if edge == "right" {
            head.push(number());
        }
        head
    };
    // MEI's alternating `alt1`/`alt2` would put the number at the outer edge,
    // but Verovio 6.4.1 draws only `first` and `all`. It writes the page
    // number into a `num label="page"` that holds `#`.
    vec![first, running("all", "right")]
}

/// Each pitch of a note or chord, with the ID of its `note`.
/// Each note of an event, by what a tie matches it on (its pitch or
/// place), with its ID.
fn note_ids(score: &Score, e: EventId) -> Vec<(String, String)> {
    match &score.event(e).kind {
        EventKind::Note { pitch, .. } => vec![(pitch.to_string(), event_id(e))],
        EventKind::Chord { pitches, .. } => pitches
            .iter()
            .enumerate()
            .map(|(k, p)| (p.to_string(), format!("{}-{k}", event_id(e))))
            .collect(),
        EventKind::Hit { hits, .. } if hits.len() == 1 => {
            vec![(hits[0].place.to_string(), event_id(e))]
        }
        EventKind::Hit { hits, .. } => hits
            .iter()
            .enumerate()
            .map(|(k, h)| (h.place.to_string(), format!("{}-{k}", event_id(e))))
            .collect(),
        _ => Vec::new(),
    }
}

/// The one staff of a fragment with no staves, such as a `tempo:` line alone,
/// since MEI needs one to hang its control events on.
fn placeholder_staff() -> El {
    El::new("staffDef")
        .attr("n", 1)
        .attr("lines", 5)
        .attr("clef.shape", "G")
        .attr("clef.line", 2)
}

/// The first event in an item, which names a tuplet that starts with it.
fn first_event(item: &VoiceItem) -> Option<EventId> {
    match item {
        VoiceItem::Event(id) => Some(*id),
        VoiceItem::Tuplet(t) => t.items.first().and_then(first_event),
        VoiceItem::Grace(g) => g.events.first().copied(),
        VoiceItem::Marker(_) => None,
    }
}

/// MEI's clef shape and staff line.
fn clef_shape(clef: Clef) -> (&'static str, u8) {
    match clef {
        Clef::Treble => ("G", 2),
        Clef::Bass => ("F", 4),
        Clef::Alto => ("C", 3),
        Clef::Tenor => ("C", 4),
        Clef::Perc => ("perc", 3),
        Clef::Perc1 => ("perc", 1),
    }
}

/// MEI's notehead shape.
fn head_shape(head: crate::model::Head) -> &'static str {
    match head {
        crate::model::Head::X => "x",
        crate::model::Head::Diamond => "diamond",
        crate::model::Head::Triangle => "isotriangle",
    }
}

fn event_id(id: EventId) -> String {
    format!("e{}", id.index())
}

fn with_duration(el: El, d: Duration) -> El {
    let el = el.attr("dur", d.value().denominator());
    if d.dots() > 0 {
        el.attr("dots", d.dots())
    } else {
        el
    }
}

/// `bTrem` or `fTrem` at its speed: `unitdur`, and `form="unmeas"` drawn
/// with three strokes when unmeasured.
fn tremolo(el: El, tremolo: Tremolo) -> El {
    match tremolo {
        Tremolo::Measured(v) => el.attr("unitdur", v.denominator()),
        Tremolo::Unmeasured => el.attr("unitdur", 32).attr("form", "unmeas"),
    }
}

fn artic(event: &Event) -> Option<String> {
    let names: Vec<&str> = event
        .marks
        .iter()
        .filter_map(|m| match m {
            Mark::Stacc => Some("stacc"),
            Mark::Stacciss => Some("stacciss"),
            Mark::Ten => Some("ten"),
            Mark::Acc => Some("acc"),
            Mark::Marc => Some("marc"),
            _ => None,
        })
        .collect();
    (!names.is_empty() && event.kind.is_sounding()).then(|| names.join(" "))
}

fn pitches(kind: &EventKind) -> &[crate::model::Pitch] {
    match kind {
        EventKind::Note { pitch, .. } => std::slice::from_ref(pitch),
        EventKind::Chord { pitches, .. } => pitches,
        _ => &[],
    }
}

/// A syllable's `wordpos` and `con`.
pub(crate) type SylAttrs = (Option<&'static str>, Option<&'static str>);

/// Each syllable's position in its word and its connector, walking each
/// voice's verses across bars: `con="d"` to a joined syllable, `con="u"` for
/// one a hold extends.
pub(crate) fn syllables(
    score: &Score,
    voices: &HashMap<(StaffId, u8), Vec<EventId>>,
) -> HashMap<(EventId, u8), SylAttrs> {
    let mut out = HashMap::new();
    for ids in voices.values() {
        for verse in 1..=9u8 {
            let mut previous: Option<(EventId, bool)> = None;
            for &id in ids {
                let lyric = score
                    .event(id)
                    .lyrics
                    .iter()
                    .find(|(v, _)| *v == verse)
                    .map(|(_, l)| l);
                match lyric {
                    Some(Lyric::Syllable { joined, .. }) => {
                        let starts = !previous.is_some_and(|(_, j)| j);
                        let wordpos = match (starts, *joined) {
                            (true, false) => None,
                            (true, true) => Some("i"),
                            (false, true) => Some("m"),
                            (false, false) => Some("t"),
                        };
                        out.insert((id, verse), (wordpos, joined.then_some("d")));
                        previous = Some((id, *joined));
                    }
                    Some(Lyric::Hold) => {
                        if let Some((p, false)) = previous
                            && let Some(entry) = out.get_mut(&(p, verse))
                        {
                            entry.1 = Some("u");
                        }
                    }
                    None => {}
                }
            }
        }
    }
    out
}

/// A bar's key as a staff is drawn: transposed when the staff is.
pub(crate) fn staff_key(
    score: &Score,
    shift: &HashMap<StaffId, Interval>,
    bar: usize,
    staff: StaffId,
) -> Key {
    let key = score.bars()[bar].key;
    shift.get(&staff).map_or(key, |by| key.transpose(*by))
}

pub(crate) fn fifths(key: Key) -> i32 {
    key.fifths()
}

/// MEI's `keysig`: `0`, `2s`, `3f`.
fn keysig(key: Key) -> String {
    match fifths(key) {
        0 => "0".into(),
        n if n > 0 => format!("{n}s"),
        n => format!("{}f", -n),
    }
}

/// A fraction as a decimal: exact where it terminates, else to four places.
fn decimal(x: Fraction) -> String {
    let whole = x.numer().div_euclid(x.denom());
    let part = x - Fraction::from_integer(whole);
    if part.is_zero() {
        return whole.to_string();
    }
    let scaled = part * Fraction::from_integer(10_000);
    let digits = (scaled.numer() * 2 + scaled.denom()).div_euclid(2 * scaled.denom());
    let s = format!("{whole}.{digits:04}");
    s.trim_end_matches('0').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_signatures() {
        let k = |s: &str| keysig(s.parse().unwrap());
        assert_eq!(k("C"), "0");
        assert_eq!(k("D"), "2s");
        assert_eq!(k("Bb"), "2f");
        assert_eq!(k("F#m"), "3s");
        assert_eq!(k("Cm"), "3f");
        assert_eq!(k("Cb"), "7f");
        assert_eq!(k("C#"), "7s");
        assert_eq!(k("Am"), "0");
    }

    #[test]
    fn decimals() {
        let d = |n, den| decimal(Fraction::new(n, den));
        assert_eq!(d(3, 1), "3");
        assert_eq!(d(5, 2), "2.5");
        assert_eq!(d(4, 3), "1.3333");
        assert_eq!(d(5, 3), "1.6667");
        assert_eq!(d(17, 16), "1.0625");
    }
}
