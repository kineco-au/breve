//! Snapping a notated rhythm to a coarser grid (`docs/quantise.md`).

use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use crate::model::{
    Anchor, Connector, Duration, Event, EventId, EventKind, Fraction, Location, Marker, Meter,
    Score, StaffId, Tuplet, Value, Voice, VoiceItem,
};
use crate::rebuild::{BeatLine, Item, Rebuilder, rebuild};
use crate::spell::{BarContext, SpellKind, spell};
use crate::transpose::Selection;
use crate::validate::validate;

/// What onsets snap to: a plain value (`1/8`), or a third of one (`1/12`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grid {
    step: Fraction,
    triplet: bool,
}

impl Grid {
    /// The distance between grid points, in whole notes.
    pub fn step(self) -> Fraction {
        self.step
    }

    /// A third of a plain value: notes on it are written in triplets.
    pub fn is_triplet(self) -> bool {
        self.triplet
    }
}

impl FromStr for Grid {
    type Err = String;

    /// `1/1` to `1/64`, or `1/6`, `1/12`, `1/24`, `1/48`.
    fn from_str(s: &str) -> Result<Grid, String> {
        let err = || {
            format!(
                "{s:?} is not a grid: give 1/1, 1/2, 1/4, 1/8, 1/16, 1/32 or 1/64, or a triplet grid, 1/6, 1/12, 1/24 or 1/48"
            )
        };
        let n: i64 = s
            .trim()
            .strip_prefix("1/")
            .and_then(|n| n.parse().ok())
            .ok_or_else(err)?;
        let triplet = match n {
            1 | 2 | 4 | 8 | 16 | 32 | 64 => false,
            6 | 12 | 24 | 48 => true,
            _ => return Err(err()),
        };
        Ok(Grid {
            step: Fraction::new(1, n),
            triplet,
        })
    }
}

impl std::fmt::Display for Grid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.step)
    }
}

/// The quantised score, and what it dropped.
#[derive(Clone, Debug)]
pub struct Quantised {
    pub score: Score,
    pub dropped: Vec<Dropped>,
}

/// A note, marking or beat item the quantised score no longer has.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Dropped {
    /// The bar's number as written.
    pub bar: u32,
    /// The staff or voice: `Vn`, `Pf.R v2`; `None` for the `tempo:` and
    /// `chords:` lines.
    pub part: Option<String>,
    pub what: String,
}

impl std::fmt::Display for Dropped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "bar {}", self.bar)?;
        if let Some(p) = &self.part {
            write!(f, ", {p}")?;
        }
        write!(f, ": {}", self.what)
    }
}

/// Why a quantisation was refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuantiseError {
    pub bar: Option<u32>,
    pub message: String,
}

impl QuantiseError {
    fn new(message: impl Into<String>) -> QuantiseError {
        QuantiseError {
            bar: None,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for QuantiseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(b) = self.bar {
            write!(f, "bar {b}: ")?;
        }
        f.write_str(&self.message)
    }
}

type Errors = Vec<QuantiseError>;

/// Snaps the selection's onsets to `grid`. With `triplets`, a tuplet whose
/// notes all fall on a grid two-thirds of the step is kept whole.
pub fn quantise(
    score: &Score,
    grid: Grid,
    triplets: bool,
    within: &Selection,
) -> Result<Quantised, Errors> {
    if triplets && grid.triplet {
        return Err(vec![QuantiseError::new(
            "a triplet grid writes triplets already; leave out --triplets",
        )]);
    }
    let bars = within
        .bar_indexes(score)
        .map_err(|e| vec![QuantiseError::new(e)])?;
    if grid.triplet {
        let compound: Vec<QuantiseError> = bars
            .iter()
            .map(|&b| &score.bars()[b])
            .filter(|bar| compound(bar.meter))
            .map(|bar| QuantiseError {
                bar: Some(bar.number),
                message: format!(
                    "a triplet grid does not fit {}, whose beat is already in threes",
                    bar.meter
                ),
            })
            .collect();
        if !compound.is_empty() {
            return Err(compound);
        }
    }
    let runs = runs(score, &bars, within);
    let mut q = Quantiser {
        score,
        grid,
        triplets,
        selected: bars.iter().copied().collect(),
        whole: within.parts.is_empty(),
        covered: runs
            .iter()
            .flat_map(|r| r.bars.iter().map(|&b| (b, r.staff, r.voice)))
            .collect(),
        anchored: anchored(score),
        out: HashMap::new(),
        dropped: Vec::new(),
        errors: Vec::new(),
    };
    for run in &runs {
        q.run(run);
    }
    if !q.errors.is_empty() {
        return Err(q.errors);
    }
    let mut dropped = std::mem::take(&mut q.dropped);
    let (mut out, lost) = rebuild(score, &mut q);
    let mut fit: Vec<(usize, StaffId, u8)> = q.covered.iter().copied().collect();
    fit.extend(runs.iter().filter_map(|r| {
        let next = r.bars.last()? + 1;
        (next < score.bars().len()).then_some((next, r.staff, r.voice))
    }));
    fit.sort();
    fit.dedup();
    for &(bar, staff, voice) in &fit {
        for what in fit_lyrics(&mut out, bar, staff, voice) {
            dropped.push(Dropped {
                bar: out.bars()[bar].number,
                part: Some(q.label(staff, voice)),
                what,
            });
        }
    }
    for l in lost {
        dropped.push(Dropped {
            bar: score.bars()[l.bar].number,
            part: l.staff.map(|s| score.staff_label(s)),
            what: l.what,
        });
    }
    let problems = validate(&out);
    if !problems.is_empty() {
        return Err(problems
            .iter()
            .map(|p| QuantiseError {
                bar: Some(out.bars()[p.bar(&out)].number),
                message: p.kind.to_string(),
            })
            .collect());
    }
    Ok(Quantised {
        score: out,
        dropped,
    })
}

/// Gives each note that takes a syllable one in every verse of its bar,
/// holding the syllable before where it has none, and takes a syllable off a
/// note that no longer takes one (now tied into, say), returning those.
pub(crate) fn fit_lyrics(score: &mut Score, bar: usize, staff: StaffId, voice: u8) -> Vec<String> {
    let Some(slots) = score.syllable_events(bar, staff, voice) else {
        return Vec::new();
    };
    let Some(v) = score.bars[bar].voice(staff, voice) else {
        return Vec::new();
    };
    let ids = v.events();
    let mut verses: Vec<u8> = ids
        .iter()
        .flat_map(|id| score.events[id.index()].lyrics.iter().map(|(v, _)| *v))
        .collect();
    verses.sort();
    verses.dedup();
    let mut report = Vec::new();
    for id in &ids {
        if slots.contains(id) {
            continue;
        }
        let e = &mut score.events[id.index()];
        for (_, lyric) in e.lyrics.drain(..) {
            if let crate::model::Lyric::Syllable { text, .. } = lyric {
                report.push(format!("syllable {text:?} dropped, its note tied into"));
            }
        }
    }
    for id in &slots {
        let e = &mut score.events[id.index()];
        for &verse in &verses {
            if e.lyrics.iter().all(|(v, _)| *v != verse) {
                e.lyrics.push((verse, crate::model::Lyric::Hold));
            }
        }
        e.lyrics.sort_by_key(|(v, _)| *v);
    }
    report
}

fn compound(m: Meter) -> bool {
    m.count() > 3 && m.count().is_multiple_of(3)
}

/// Events a span starts or ends at.
fn anchored(score: &Score) -> HashSet<EventId> {
    score
        .spans()
        .iter()
        .flat_map(|s| std::iter::once(s.start).chain(s.end))
        .filter_map(|a| match a {
            Anchor::Event(id) => Some(id),
            _ => None,
        })
        .collect()
}

/// A voice over consecutive selected bars of one movement.
struct Run {
    staff: StaffId,
    voice: u8,
    bars: Vec<usize>,
}

fn runs(score: &Score, bars: &[usize], within: &Selection) -> Vec<Run> {
    let mut open: HashMap<(StaffId, u8), Run> = HashMap::new();
    let mut out = Vec::new();
    let mut previous: Option<usize> = None;
    for &b in bars {
        let broken = previous.is_none_or(|p| p + 1 != b) || score.starts_movement(b);
        let here: HashSet<(StaffId, u8)> = score.bars()[b]
            .voices
            .iter()
            .filter(|v| within.covers(v.staff, v.number))
            .map(|v| (v.staff, v.number))
            .collect();
        let keys: Vec<(StaffId, u8)> = open.keys().copied().collect();
        for key in keys {
            if broken || !here.contains(&key) {
                out.push(open.remove(&key).expect("open"));
            }
        }
        for v in &score.bars()[b].voices {
            if here.contains(&(v.staff, v.number)) {
                open.entry((v.staff, v.number))
                    .or_insert_with(|| Run {
                        staff: v.staff,
                        voice: v.number,
                        bars: Vec::new(),
                    })
                    .bars
                    .push(b);
            }
        }
        previous = Some(b);
    }
    out.extend(open.into_values());
    out.sort_by_key(|r| (r.bars[0], r.staff, r.voice));
    out
}

/// A note, chord, or rest with something on it, as one sound: the notes tied
/// on from it, and the notes dropped onto it.
#[derive(Clone, Debug)]
struct Note {
    on: Fraction,
    end: Fraction,
    /// The first event's copy, carrying what goes on the first piece.
    event: Event,
    /// Every old event the note stands for.
    ids: Vec<EventId>,
    connector: Option<Connector>,
    graces: Vec<VoiceItem>,
}

/// A tuplet kept whole, or a tremolo pair, which does not move.
#[derive(Clone, Debug)]
struct Block {
    on: Fraction,
    end: Fraction,
    item: VoiceItem,
    fixed: bool,
    graces: Vec<VoiceItem>,
}

#[derive(Clone, Debug)]
enum Thing {
    Note(Note),
    Block(Block),
}

impl Thing {
    fn on(&self) -> Fraction {
        match self {
            Thing::Note(n) => n.on,
            Thing::Block(b) => b.on,
        }
    }
}

/// A voice's line over a run, before snapping.
struct Line {
    things: Vec<Thing>,
    markers: Vec<(Fraction, Marker)>,
    spacers: Vec<(Fraction, Fraction)>,
    /// The `R` of each bar of the run that has one.
    bar_rests: HashMap<usize, EventId>,
    graces_left: Vec<VoiceItem>,
}

struct Quantiser<'a> {
    score: &'a Score,
    grid: Grid,
    triplets: bool,
    selected: HashSet<usize>,
    whole: bool,
    /// Each voice of a bar being quantised.
    covered: HashSet<(usize, StaffId, u8)>,
    anchored: HashSet<EventId>,
    out: HashMap<(usize, StaffId, u8), Vec<Item>>,
    dropped: Vec<Dropped>,
    errors: Errors,
}

impl Rebuilder for Quantiser<'_> {
    fn voice(&mut self, bar: usize, voice: &Voice) -> Option<Vec<Item>> {
        self.out.remove(&(bar, voice.staff, voice.number))
    }

    fn offset(&mut self, bar: usize, line: BeatLine, offset: Fraction) -> Fraction {
        let moves = self.selected.contains(&bar)
            && match line {
                BeatLine::Tempo | BeatLine::Chords => self.whole,
                BeatLine::Dyn(staff, voice) => self.runs_cover(bar, staff, voice),
            };
        if !moves {
            return offset;
        }
        let snapped = self.snap(bar, offset);
        if snapped < self.score.bars()[bar].length() {
            return snapped;
        }
        self.below_end(bar)
    }
}

impl Quantiser<'_> {
    fn runs_cover(&self, bar: usize, staff: StaffId, voice: u8) -> bool {
        self.covered.contains(&(bar, staff, voice))
    }

    fn label(&self, staff: StaffId, voice: u8) -> String {
        let label = self.score.staff_label(staff);
        if voice > 1 {
            format!("{label} v{voice}")
        } else {
            label
        }
    }

    fn drop(&mut self, bar: usize, run: &Run, what: String) {
        self.dropped.push(Dropped {
            bar: self.score.bars()[bar].number,
            part: Some(self.label(run.staff, run.voice)),
            what,
        });
    }

    /// An offset in a bar moved to the nearest grid point, counted in
    /// metric time so a pickup's grid falls on its beats; halves go later.
    fn snap(&self, bar: usize, x: Fraction) -> Fraction {
        let b = &self.score.bars()[bar];
        let shift = BarContext::of(b, bar == 0).shift();
        let step = self.grid.step;
        let k = floor((x + shift) / step + Fraction::new(1, 2));
        (step * int(k) - shift).clamp(Fraction::ZERO, b.length())
    }

    /// The last grid point before a bar's end.
    fn below_end(&self, bar: usize) -> Fraction {
        let b = &self.score.bars()[bar];
        let shift = BarContext::of(b, bar == 0).shift();
        let step = self.grid.step;
        let k = floor((b.length() + shift) / step);
        let mut point = step * int(k) - shift;
        if point >= b.length() {
            point = point - step;
        }
        point.max(Fraction::ZERO)
    }

    fn run(&mut self, run: &Run) {
        let starts: Vec<Fraction> = run
            .bars
            .iter()
            .scan(Fraction::ZERO, |at, &b| {
                let here = *at;
                *at = *at + self.score.bars()[b].length();
                Some(here)
            })
            .collect();
        let last = run.bars.len() - 1;
        let end = starts[last] + self.score.bars()[run.bars[last]].length();
        let ruler = Ruler {
            bars: &run.bars,
            starts: &starts,
            end,
        };
        let mut line = self.line(run, &ruler);
        for g in std::mem::take(&mut line.graces_left) {
            let bar = *run.bars.last().expect("a run has bars");
            self.drop(
                bar,
                run,
                "grace notes dropped, with no note after them".into(),
            );
            let _ = g;
        }
        let things = self.collide(run, &ruler, std::mem::take(&mut line.things));
        let things = self.ends(&ruler, things);
        let mut starts_at: Vec<Fraction> = starts.clone();
        for t in &things {
            match t {
                Thing::Note(n) => starts_at.extend([n.on, n.end]),
                Thing::Block(b) => starts_at.extend([b.on, b.end]),
            }
        }
        starts_at.retain(|&x| x < end);
        starts_at.sort();
        starts_at.dedup();
        let mut markers: Vec<(Fraction, Marker)> = line
            .markers
            .iter()
            .map(|&(at, m)| {
                let t = self.snap_line(&ruler, at, true);
                let t = if after(m) {
                    let ends: Vec<Fraction> = starts_at
                        .iter()
                        .copied()
                        .filter(|&x| x > Fraction::ZERO)
                        .chain([end])
                        .collect();
                    ends.iter()
                        .copied()
                        .filter(|&x| x <= t)
                        .max()
                        .unwrap_or(ends[0])
                } else {
                    starts_at
                        .iter()
                        .copied()
                        .find(|&x| x >= t)
                        .or_else(|| starts_at.last().copied())
                        .unwrap_or(Fraction::ZERO)
                };
                (t, m)
            })
            .collect();
        markers.sort_by_key(|&(t, _)| t);
        for (i, &bar) in run.bars.iter().enumerate() {
            match self.emit(run, &ruler, i, &things, &markers, &line) {
                Ok(items) => {
                    self.out.insert((bar, run.staff, run.voice), items);
                }
                Err(message) => self.errors.push(QuantiseError {
                    bar: Some(self.score.bars()[bar].number),
                    message,
                }),
            }
        }
    }

    /// A position on the line snapped in its bar; `end` takes a position on
    /// a barline as the end of the bar before.
    fn snap_line(&self, ruler: &Ruler, at: Fraction, end: bool) -> Fraction {
        let i = ruler.bar_at(at, end);
        ruler.starts[i] + self.snap(ruler.bars[i], at - ruler.starts[i])
    }

    /// The run's notes, kept tuplets and tremolo pairs, markers, spacers and
    /// `R` bars, in order, at their positions on the line.
    fn line(&mut self, run: &Run, ruler: &Ruler) -> Line {
        let timing = self.score.timing();
        let mut line = Line {
            things: Vec::new(),
            markers: Vec::new(),
            spacers: Vec::new(),
            bar_rests: HashMap::new(),
            graces_left: Vec::new(),
        };
        let mut markers: Vec<Marker> = Vec::new();
        for (i, &bar) in run.bars.iter().enumerate() {
            let voice = self.score.bars()[bar]
                .voice(run.staff, run.voice)
                .expect("a run's voice is in each of its bars");
            let at = |id: EventId| ruler.starts[i] + timing.event(id).onset;
            let mut stack: Vec<std::slice::Iter<VoiceItem>> = vec![voice.items.iter()];
            while let Some(top) = stack.last_mut() {
                let Some(item) = top.next() else {
                    stack.pop();
                    continue;
                };
                match item {
                    VoiceItem::Marker(m) => markers.push(*m),
                    VoiceItem::Grace(_) => line.graces_left.push(item.clone()),
                    VoiceItem::Tuplet(t) => {
                        let ids = Voice {
                            staff: run.staff,
                            number: run.voice,
                            items: t.items.clone(),
                            dynamics: Vec::new(),
                        }
                        .events();
                        let first = ids
                            .iter()
                            .copied()
                            .find(|id| timing.event(*id).length > Fraction::ZERO);
                        let Some(first) = first else { continue };
                        let on = at(first);
                        let end = ids
                            .iter()
                            .map(|id| at(*id) + timing.event(*id).length)
                            .max()
                            .unwrap_or(on);
                        let keep =
                            t.tremolo.is_some() || (self.triplets && self.fits(t, &ids, &timing));
                        if !keep {
                            stack.push(t.items.iter());
                            continue;
                        }
                        for m in markers.drain(..) {
                            line.markers.push((on, m));
                        }
                        line.things.push(Thing::Block(Block {
                            on,
                            end,
                            item: item.clone(),
                            fixed: t.tremolo.is_some(),
                            graces: std::mem::take(&mut line.graces_left),
                        }));
                    }
                    VoiceItem::Event(id) => {
                        let e = self.score.event(*id);
                        let on = at(*id);
                        let held = !markers.is_empty();
                        for m in markers.drain(..) {
                            line.markers.push((on, m));
                        }
                        let length = timing.event(*id).length;
                        match &e.kind {
                            EventKind::BarRest => {
                                line.bar_rests.insert(i, *id);
                            }
                            EventKind::Spacer(_) | EventKind::Rest(_)
                                if e.marks.is_empty()
                                    && e.texts.is_empty()
                                    && e.dynamic.is_none()
                                    && !self.anchored.contains(id) =>
                            {
                                if matches!(e.kind, EventKind::Spacer(_)) {
                                    line.spacers.push((on, on + length));
                                }
                            }
                            _ => self.note(&mut line, *id, on, on + length, held),
                        }
                    }
                }
            }
        }
        for m in markers {
            line.markers.push((ruler.end, m));
        }
        line
    }

    /// Adds a note to the line, or extends the note tied into it.
    fn note(&mut self, line: &mut Line, id: EventId, on: Fraction, end: Fraction, held: bool) {
        let e = self.score.event(id);
        if !held
            && let Some(Thing::Note(previous)) = line.things.last_mut()
            && previous.connector == Some(Connector::Tie)
            && previous.end == on
            && previous.event.kind.is_sounding()
            && pitches(&previous.event.kind) == pitches(&e.kind)
            && line.graces_left.is_empty()
        {
            previous.end = end;
            previous.ids.push(id);
            previous.connector = e.connector;
            return;
        }
        let mut event = e.clone();
        event.connector = None;
        line.things.push(Thing::Note(Note {
            on,
            end,
            event,
            ids: vec![id],
            connector: e.connector,
            graces: std::mem::take(&mut line.graces_left),
        }));
    }

    /// Whether a tuplet's notes all fall on the grid's triplet points,
    /// counted from its start.
    fn fits(&self, t: &Tuplet, ids: &[EventId], timing: &crate::model::Timing) -> bool {
        let point = self.grid.step * Fraction::new(2, 3);
        let Some(start) = ids.first().map(|id| timing.event(*id).onset) else {
            return false;
        };
        t.tremolo.is_none()
            && ids.iter().all(|id| {
                let d = (timing.event(*id).onset - start) / point;
                d.denom() == 1
            })
    }

    /// Snaps onsets and resolves notes that meet: the first stays.
    fn collide(&mut self, run: &Run, ruler: &Ruler, things: Vec<Thing>) -> Vec<Thing> {
        let mut kept: Vec<Thing> = Vec::new();
        for thing in things {
            let mut thing = thing;
            let on = match &thing {
                Thing::Block(b) if b.fixed => b.on,
                Thing::Note(n) if n.event.tied_in || n.event.reminder.is_some() => n.on,
                _ => {
                    let mut on = self.snap_line(ruler, thing.on(), false);
                    if on >= ruler.end {
                        let last = ruler.bars.len() - 1;
                        on = ruler.starts[last] + self.below_end(ruler.bars[last]);
                    }
                    on
                }
            };
            match &mut thing {
                Thing::Note(n) => n.on = on,
                Thing::Block(b) => {
                    b.end = b.end - b.on + on;
                    b.on = on;
                }
            }
            if let Thing::Block(b) = &thing
                && b.fixed
            {
                while kept.last().is_some_and(|k| k.on() >= on) {
                    let gone = kept.pop().expect("checked");
                    self.lost(run, ruler, &gone, "under a tremolo");
                }
            }
            let meets = kept.last().is_some_and(|k| match k {
                Thing::Note(n) => on <= n.on,
                Thing::Block(b) => on < b.end,
            });
            if !meets {
                kept.push(thing);
                continue;
            }
            match (kept.last_mut().expect("checked"), thing) {
                (Thing::Note(k), Thing::Note(n))
                    if k.event.kind.is_sounding() || !n.event.kind.is_sounding() =>
                {
                    let report = self.absorb(k, n);
                    for what in report {
                        let bar = ruler.bars[ruler.bar_at(on, false)];
                        self.drop(bar, run, what);
                    }
                }
                (Thing::Note(k), Thing::Note(n)) => {
                    let rest = std::mem::replace(k, n);
                    k.ids.extend(rest.ids.iter().copied());
                    self.lost(run, ruler, &Thing::Note(rest), "under a note");
                }
                (_, thing) => self.lost(run, ruler, &thing, "under a tuplet or tremolo"),
            }
        }
        kept
    }

    /// Moves a dropped note's markings onto the note it met, where it has
    /// none of its own; what cannot move is returned to report.
    fn absorb(&self, k: &mut Note, n: Note) -> Vec<String> {
        let mut report = vec![format!(
            "{} dropped, on the onset of {}",
            name(&n.event.kind),
            name(&k.event.kind)
        )];
        k.ids.extend(n.ids);
        k.end = k.end.max(n.end);
        let spacer = matches!(k.event.kind, EventKind::Spacer(_));
        let sounding = k.event.kind.is_sounding();
        let (into, mut from) = (&mut k.event, n.event);
        if spacer {
            if !from.marks.is_empty() || from.dynamic.is_some() || !from.texts.is_empty() {
                report.push("its markings dropped, onto a spacer".into());
            }
            from.marks.clear();
            from.dynamic = None;
            from.texts.clear();
        }
        if into.marks.is_empty() {
            into.marks = from.marks;
        } else if !from.marks.is_empty() {
            report.push(format!("its marks {} dropped", marks(&from.marks)));
        }
        match (into.dynamic, from.dynamic) {
            (None, d) => into.dynamic = d,
            (Some(_), Some(d)) => report.push(format!("its dynamic <{d}> dropped")),
            _ => {}
        }
        if into.texts.is_empty() {
            into.texts = from.texts;
        } else if !from.texts.is_empty() {
            report.push("its text dropped".into());
        }
        if into.kind.is_sounding() {
            for (verse, lyric) in from.lyrics {
                if into.lyrics.iter().all(|(v, _)| *v != verse) {
                    into.lyrics.push((verse, lyric));
                    into.lyrics.sort_by_key(|(v, _)| *v);
                } else if let crate::model::Lyric::Syllable { text, .. } = lyric {
                    report.push(format!("its syllable {text:?} dropped"));
                }
            }
        }
        let continued = k.event.tied_in || k.event.reminder.is_some();
        if k.graces.is_empty() && !continued && sounding {
            k.graces = n.graces;
        } else if !n.graces.is_empty() {
            report.push("its grace notes dropped".into());
        }
        report
    }

    fn lost(&mut self, run: &Run, ruler: &Ruler, thing: &Thing, why: &str) {
        let bar = ruler.bars[ruler.bar_at(thing.on(), false)];
        let what = match thing {
            Thing::Note(n) => format!("{} dropped, {why}", name(&n.event.kind)),
            Thing::Block(_) => format!("a tuplet dropped, {why}"),
        };
        self.drop(bar, run, what);
    }

    /// Each note ends at its own snapped end or the next onset, whichever is
    /// first, and lasts at least one grid step.
    fn ends(&self, ruler: &Ruler, mut things: Vec<Thing>) -> Vec<Thing> {
        let ons: Vec<Fraction> = things.iter().map(Thing::on).collect();
        for (i, thing) in things.iter_mut().enumerate() {
            let next = ons.get(i + 1).copied().unwrap_or(ruler.end);
            if let Thing::Note(n) = thing {
                let mut own = self.snap_line(ruler, n.end, true);
                if own <= n.on {
                    own = n.on + self.grid.step;
                }
                n.end = own.min(next).min(ruler.end);
            }
        }
        things
    }

    /// One bar of the run's voice, written out.
    fn emit(
        &self,
        run: &Run,
        ruler: &Ruler,
        i: usize,
        things: &[Thing],
        markers: &[(Fraction, Marker)],
        line: &Line,
    ) -> Result<Vec<Item>, String> {
        let bar_index = run.bars[i];
        let bar = &self.score.bars()[bar_index];
        let (start, end) = (ruler.starts[i], ruler.starts[i] + bar.length());
        let ctx = BarContext::of(bar, bar_index == 0);
        let at = Location {
            bar: bar_index,
            staff: run.staff,
            voice: run.voice,
        };
        let mut pieces: Vec<Piece> = Vec::new();
        let mut cursor = start;
        for (k, thing) in things.iter().enumerate() {
            let (on, off) = match thing {
                Thing::Note(n) => (n.on, n.end),
                Thing::Block(b) => (b.on, b.end),
            };
            if off <= start || on >= end {
                continue;
            }
            if on > cursor {
                pieces.push(Piece::gap(cursor, on));
            }
            let (a, b) = (on.max(start), off.min(end));
            pieces.push(Piece {
                on: a,
                off: b,
                thing: Some(k),
                first: a == on,
                last: b == off,
            });
            cursor = cursor.max(b);
        }
        if cursor < end {
            pieces.push(Piece::gap(cursor, end));
        }
        if pieces.iter().all(|p| p.thing.is_none())
            && let Some(id) = line.bar_rests.get(&i)
        {
            let last_bar = i + 1 == ruler.bars.len();
            let here: Vec<(Fraction, Marker)> = markers
                .iter()
                .copied()
                .filter(|&(t, m)| {
                    t >= start
                        && !(after(m) && t == start && i > 0)
                        && (t < end || ((last_bar || after(m)) && t == end))
                })
                .collect();
            let (lead, rest): (Vec<_>, Vec<_>) = here
                .into_iter()
                .partition(|&(t, m)| t == start && !after(m));
            let mut items: Vec<Item> = lead.into_iter().map(|(_, m)| Item::Marker(m)).collect();
            items.push(Item::Old(*id));
            items.extend(rest.into_iter().map(|(_, m)| Item::Marker(m)));
            return Ok(items);
        }
        let triplet_beats = if self.grid.triplet {
            self.triplet_beats(bar, &ctx, start, &pieces)
        } else {
            Vec::new()
        };
        let pieces = split_at(pieces, &triplet_beats);
        let mut items: Vec<Item> = Vec::new();
        let mut open: Option<(usize, Vec<Item>)> = None;
        let mut marker_at = 0;
        let last_bar = i + 1 == ruler.bars.len();
        for piece in &pieces {
            let window = triplet_beats
                .iter()
                .position(|&(s, e)| piece.on >= s && piece.off <= e);
            if open.as_ref().is_some_and(|(w, _)| Some(*w) != window) {
                let (_, inner) = open.take().expect("checked");
                items.push(tuplet(inner));
            }
            let target = match (window, &mut open) {
                (Some(w), None) => {
                    open = Some((w, Vec::new()));
                    &mut open.as_mut().expect("set").1
                }
                (Some(_), Some((_, inner))) => inner,
                (None, _) => &mut items,
            };
            while marker_at < markers.len() && markers[marker_at].0 <= piece.on {
                let (t, m) = markers[marker_at];
                let belongs_before = after(m) && t == start && i > 0;
                if t >= start && !belongs_before {
                    target.push(Item::Marker(m));
                }
                marker_at += 1;
            }
            let lengths = match window {
                Some(_) => {
                    plain_values((piece.off - piece.on) * Fraction::new(3, 2)).ok_or_else(|| {
                        format!(
                            "a length of {} cannot be written in a triplet",
                            piece.off - piece.on
                        )
                    })?
                }
                None => {
                    let kind = match piece.thing.map(|k| &things[k]) {
                        Some(Thing::Note(n)) if n.event.kind.is_sounding() => SpellKind::Note,
                        _ => SpellKind::Rest,
                    };
                    match piece.thing.map(|k| &things[k]) {
                        Some(Thing::Block(_)) => Vec::new(),
                        _ => spell(&ctx, piece.on - start, piece.off - piece.on, kind)
                            .map_err(|e| e.to_string())?,
                    }
                }
            };
            match piece.thing.map(|k| &things[k]) {
                None => {
                    let spacer = line
                        .spacers
                        .iter()
                        .any(|&(s, e)| piece.on >= s && piece.on < e);
                    for d in lengths {
                        let kind = if spacer {
                            EventKind::Spacer(d)
                        } else {
                            EventKind::Rest(d)
                        };
                        target.push(Item::New {
                            event: blank(kind, at),
                            starts: Vec::new(),
                            ends: Vec::new(),
                        });
                    }
                }
                Some(Thing::Block(b)) => {
                    if piece.first {
                        target.extend(b.graces.iter().map(Item::copied));
                        target.push(Item::copied(&b.item));
                    }
                }
                Some(Thing::Note(n)) => {
                    if piece.first {
                        target.extend(n.graces.iter().map(Item::copied));
                    }
                    let count = lengths.len();
                    for (j, d) in lengths.into_iter().enumerate() {
                        let first = piece.first && j == 0;
                        let last = piece.last && j + 1 == count;
                        target.push(self.piece(n, d, first, last, at));
                    }
                }
            }
        }
        if let Some((_, inner)) = open.take() {
            items.push(tuplet(inner));
        }
        while marker_at < markers.len() {
            let (t, m) = markers[marker_at];
            if t >= start && (t < end || ((last_bar || after(m)) && t == end)) {
                items.push(Item::Marker(markers[marker_at].1));
            }
            marker_at += 1;
        }
        Ok(items)
    }

    /// A piece of a note: the first carries its markings and lyrics, the
    /// last its connector, and each is tied to the next.
    fn piece(&self, n: &Note, d: Duration, first: bool, last: bool, at: Location) -> Item {
        piece(&n.event, &n.ids, n.connector, d, first, last, at)
    }

    /// The beats of a bar, as positions on the line, that hold a boundary
    /// off the plain values: written as triplets.
    fn triplet_beats(
        &self,
        bar: &crate::model::Bar,
        ctx: &BarContext,
        start: Fraction,
        pieces: &[Piece],
    ) -> Vec<(Fraction, Fraction)> {
        let beat = bar.meter.unit().length();
        let shift = ctx.shift();
        let len = bar.length();
        let mut out = Vec::new();
        let mut k = 0;
        loop {
            let s = (beat * int(k) - shift).max(Fraction::ZERO);
            let e = (beat * int(k + 1) - shift).min(len);
            k += 1;
            if e <= Fraction::ZERO {
                continue;
            }
            if s >= len {
                break;
            }
            let (s, e) = (start + s, start + e);
            let off = pieces
                .iter()
                .flat_map(|p| [p.on, p.off])
                .any(|x| x > s && x < e && !power_of_two((x - start).denom()));
            if off {
                out.push((s, e));
            }
        }
        out
    }
}

fn power_of_two(n: i64) -> bool {
    n > 0 && (n & (n - 1)) == 0
}

/// Positions on a run's line: where each bar starts, and the end.
struct Ruler<'a> {
    bars: &'a [usize],
    starts: &'a [Fraction],
    end: Fraction,
}

impl Ruler<'_> {
    /// The bar a position is in; with `end`, one on a barline is in the bar
    /// before.
    fn bar_at(&self, at: Fraction, end: bool) -> usize {
        self.starts
            .iter()
            .rposition(|&s| if end { s < at } else { s <= at })
            .unwrap_or(0)
    }
}

/// A stretch of one bar: a gap, or part of a note or block.
#[derive(Clone, Copy, Debug)]
struct Piece {
    on: Fraction,
    off: Fraction,
    thing: Option<usize>,
    first: bool,
    last: bool,
}

impl Piece {
    fn gap(on: Fraction, off: Fraction) -> Piece {
        Piece {
            on,
            off,
            thing: None,
            first: true,
            last: true,
        }
    }
}

/// Pieces cut at the edges of triplet beats.
fn split_at(pieces: Vec<Piece>, beats: &[(Fraction, Fraction)]) -> Vec<Piece> {
    let mut cuts: Vec<Fraction> = beats.iter().flat_map(|&(s, e)| [s, e]).collect();
    cuts.sort();
    cuts.dedup();
    let mut out = Vec::new();
    for p in pieces {
        let mut on = p.on;
        for &c in cuts.iter().filter(|&&c| c > p.on && c < p.off) {
            out.push(Piece {
                on,
                off: c,
                first: p.first && on == p.on,
                last: false,
                ..p
            });
            on = c;
        }
        out.push(Piece {
            on,
            first: p.first && on == p.on,
            ..p
        });
    }
    out
}

/// A piece of a note: the first carries its markings and lyrics, the last
/// its connector, and each is tied to the next. Spans on `ids` start at the
/// first piece and end at the last.
pub(crate) fn piece(
    event: &Event,
    ids: &[EventId],
    connector: Option<Connector>,
    d: Duration,
    first: bool,
    last: bool,
    at: Location,
) -> Item {
    let kind = match &event.kind {
        EventKind::Note { pitch, .. } => EventKind::Note {
            pitch: *pitch,
            duration: d,
        },
        EventKind::Chord { pitches, .. } => EventKind::Chord {
            pitches: pitches.clone(),
            duration: d,
        },
        EventKind::Hit { hits, .. } => EventKind::Hit {
            hits: hits.clone(),
            duration: d,
        },
        EventKind::Spacer(_) => EventKind::Spacer(d),
        _ => EventKind::Rest(d),
    };
    let mut out = if first {
        let mut e = event.clone();
        e.kind = kind.clone();
        e
    } else {
        let mut e = blank(kind.clone(), at);
        e.marks = event
            .marks
            .iter()
            .copied()
            .filter(|m| m.tremolo().is_some())
            .collect();
        e
    };
    out.connector = if last {
        connector
    } else if kind.is_sounding() {
        Some(Connector::Tie)
    } else {
        None
    };
    Item::New {
        event: out,
        starts: if first { ids.to_vec() } else { Vec::new() },
        ends: if last { ids.to_vec() } else { Vec::new() },
    }
}

/// A marker that follows the event before it rather than leading the next.
fn after(m: Marker) -> bool {
    matches!(m, Marker::Breath | Marker::Caesura)
}

fn tuplet(items: Vec<Item>) -> Item {
    Item::Tuplet {
        actual: 3,
        normal: 2,
        tremolo: None,
        items,
    }
}

pub(crate) fn blank(kind: EventKind, at: Location) -> Event {
    Event {
        kind,
        marks: Vec::new(),
        connector: None,
        dynamic: None,
        texts: Vec::new(),
        tied_in: false,
        lyrics: Vec::new(),
        reminder: None,
        at,
    }
}

/// Its notes as a tie matches them: pitches, or percussion places.
fn pitches(kind: &EventKind) -> Vec<String> {
    match kind {
        EventKind::Note { pitch, .. } => vec![pitch.to_string()],
        EventKind::Chord { pitches, .. } => pitches.iter().map(ToString::to_string).collect(),
        EventKind::Hit { hits, .. } => hits.iter().map(|h| h.place.to_string()).collect(),
        _ => Vec::new(),
    }
}

/// A note as a report names it: `E5`, `[C4 E4]`, `a rest`.
pub(crate) fn name(kind: &EventKind) -> String {
    match kind {
        EventKind::Note { pitch, .. } => pitch.to_string(),
        EventKind::Chord { pitches, .. } => format!(
            "[{}]",
            pitches
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        ),
        EventKind::Hit { hits, .. } if hits.len() == 1 => hits[0].place.to_string(),
        EventKind::Hit { hits, .. } => format!(
            "[{}]",
            hits.iter()
                .map(|h| h.place.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        ),
        _ => "a rest".into(),
    }
}

fn marks(marks: &[crate::model::Mark]) -> String {
    marks
        .iter()
        .map(|m| format!("!{m}"))
        .collect::<Vec<_>>()
        .join("")
}

/// Plain and dotted values adding up to a length, longest first.
pub(crate) fn plain_values(mut length: Fraction) -> Option<Vec<Duration>> {
    let mut candidates: Vec<Duration> = Value::ALL
        .iter()
        .flat_map(|&v| (0..=1).filter_map(move |d| Duration::new(v, d)))
        .collect();
    candidates.sort_by_key(|d| std::cmp::Reverse(d.length()));
    let mut out = Vec::new();
    while length > Fraction::ZERO {
        let d = candidates.iter().copied().find(|d| d.length() <= length)?;
        out.push(d);
        length = length - d.length();
    }
    Some(out)
}

fn floor(f: Fraction) -> i64 {
    f.numer().div_euclid(f.denom())
}

fn int(n: i64) -> Fraction {
    Fraction::from_integer(n)
}
