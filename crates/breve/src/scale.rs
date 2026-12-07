//! Multiplying note values by a factor (`docs/scale.md`).

use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use crate::model::{
    Anchor, Bar, Connector, Duration, Dynamic, Event, EventId, EventKind, Fraction, Location, Mark,
    Meter, Score, SpanKind, StaffId, TempoItem, Tremolo, Value, Voice, VoiceItem,
};
use crate::quantise::{blank, fit_lyrics, name, piece, plain_values};
use crate::rebuild::{BeatLine, Item, Rebuilder, rebuild};
use crate::spell::{BarContext, SpellKind, spell};
use crate::transpose::Selection;
use crate::validate::validate;

/// A factor note values are multiplied by: a power of two from 1/8 to 8, or
/// one of those times 3/2.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Factor {
    /// The power of two.
    k: i32,
    /// Times 3/2.
    three: bool,
}

impl Factor {
    /// The factors accepted, as their error lists them.
    pub const LIST: &'static str = "1/8, 1/4, 1/2, 1, 2, 4 or 8, or 3/16, 3/8, 3/4, 3/2, 3, 6 or 12 (as fractions or decimals)";

    fn all() -> impl Iterator<Item = Factor> {
        (-3..=3).flat_map(|k| [false, true].map(|three| Factor { k, three }))
    }

    pub fn fraction(self) -> Fraction {
        let two = if self.k >= 0 {
            Fraction::from_integer(1 << self.k)
        } else {
            Fraction::new(1, 1 << -self.k)
        };
        if self.three {
            two * Fraction::new(3, 2)
        } else {
            two
        }
    }
}

impl FromStr for Factor {
    type Err = String;

    /// `1/2`, `0.5`, `3/2`, `1.5`, `3` …
    fn from_str(s: &str) -> Result<Factor, String> {
        let err = || format!("{s:?} is not a factor: give {}", Factor::LIST);
        let value = exact(s.trim()).ok_or_else(err)?;
        Factor::all()
            .find(|f| f.fraction() == value)
            .ok_or_else(err)
    }
}

/// A fraction (`3/16`), a decimal (`0.1875`) or a whole number, exactly.
fn exact(s: &str) -> Option<Fraction> {
    if let Some((n, d)) = s.split_once('/') {
        let (n, d): (i64, i64) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
        return (n > 0 && d > 0).then(|| Fraction::new(n, d));
    }
    let (whole, part) = s.split_once('.').unwrap_or((s, ""));
    if part.len() > 6 || !part.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let scale = 10i64.pow(part.len() as u32);
    let part: i64 = if part.is_empty() {
        0
    } else {
        part.parse().ok()?
    };
    let value = Fraction::new(whole * scale + part, scale);
    (value > Fraction::ZERO).then_some(value)
}

impl std::fmt::Display for Factor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.fraction())
    }
}

/// What a scaling may change besides the values.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct ScaleOptions {
    /// The meter of the bars scaled, instead of the one the rule gives.
    pub meter: Option<Meter>,
    /// Scale `tempo=` and `rit( to=` so the music sounds as before.
    pub tempo: bool,
}

/// The scaled score, the bars it gained, and what to tell the user.
#[derive(Clone, Debug)]
pub struct Scaled {
    pub score: Score,
    pub added: u32,
    pub notes: Vec<String>,
}

/// Why a scaling was refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScaleError {
    pub bar: Option<u32>,
    /// The staff or voice: `Vn`, `Pf.R v2`.
    pub part: Option<String>,
    pub message: String,
}

impl ScaleError {
    fn new(message: impl Into<String>) -> ScaleError {
        ScaleError {
            bar: None,
            part: None,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ScaleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.bar, &self.part) {
            (Some(b), Some(p)) => write!(f, "bar {b}, {p}: ")?,
            (Some(b), None) => write!(f, "bar {b}: ")?,
            (None, Some(p)) => write!(f, "{p}: ")?,
            (None, None) => {}
        }
        f.write_str(&self.message)
    }
}

type Errors = Vec<ScaleError>;

/// Multiplies the selection's note values by `by`. With every part the
/// values are scaled where they stand and the meter with them; with some
/// parts, those parts are written again across the bars, gaining bars after
/// the range where they need them.
pub fn scale(
    score: &Score,
    by: Factor,
    within: &Selection,
    opts: &ScaleOptions,
) -> Result<Scaled, Errors> {
    let bars = within
        .bar_indexes(score)
        .map_err(|e| vec![ScaleError::new(e)])?;
    if within.parts.is_empty() || by.fraction() == Fraction::from_integer(1) {
        in_place(score, by.fraction(), &bars, opts)
    } else if opts.meter.is_some() {
        Err(vec![ScaleError::new(
            "with some parts the meter stays: leave out --meter",
        )])
    } else if opts.tempo {
        Err(vec![ScaleError::new(
            "with some parts the tempo stays: leave out --scale-tempo",
        )])
    } else {
        flowed(score, by.fraction(), &bars, within)
    }
}

/// The meter `by` turns `m` into: a power of two changes the unit; 3/2 makes
/// a simple meter's beats dotted, or grows a compound meter's count.
pub fn scaled_meter(m: Meter, by: Factor) -> Option<Meter> {
    let (mut count, mut denom) = (i64::from(m.count()), i64::from(m.unit().denominator()));
    if by.three {
        if compound(m) && count % 2 == 0 {
            count = count * 3 / 2;
        } else {
            count *= 3;
            denom *= 2;
        }
    }
    let mut k = by.k;
    while k > 0 && denom > 1 {
        denom /= 2;
        k -= 1;
    }
    count <<= k.max(0);
    while k < 0 && denom < 128 {
        denom *= 2;
        k += 1;
    }
    while k < 0 && count % 2 == 0 {
        count /= 2;
        k += 1;
    }
    if k < 0 {
        return None;
    }
    Meter::new(
        u32::try_from(count).ok()?,
        Value::from_denominator(denom as u32)?,
    )
}

fn compound(m: Meter) -> bool {
    m.count() > 3 && m.count().is_multiple_of(3)
}

fn label(score: &Score, staff: StaffId, voice: u8) -> String {
    let label = score.staff_label(staff);
    if voice > 1 {
        format!("{label} v{voice}")
    } else {
        label
    }
}

/// The value with up to two dots that is `length` long.
fn single(length: Fraction) -> Option<Duration> {
    Value::ALL
        .iter()
        .flat_map(|&v| (0..=2).filter_map(move |d| Duration::new(v, d)))
        .find(|d| d.length() == length)
}

fn with_duration(kind: &EventKind, d: Duration) -> EventKind {
    match kind {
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
        EventKind::Rest(_) => EventKind::Rest(d),
        EventKind::BarRest => EventKind::BarRest,
    }
}

/// A tremolo's strokes scaled, where Breve writes them; otherwise as they were.
fn tremolo(t: Tremolo, by: Fraction) -> Tremolo {
    match t {
        Tremolo::Measured(v) => Tremolo::VALUES
            .into_iter()
            .find(|w| w.length() == v.length() * by)
            .map_or(t, Tremolo::Measured),
        Tremolo::Unmeasured => t,
    }
}

fn marks(marks: &[Mark], by: Fraction) -> Vec<Mark> {
    marks
        .iter()
        .map(|m| match m.tremolo() {
            Some(t) => Mark::for_tremolo(tremolo(t, by)),
            None => *m,
        })
        .collect()
}

fn kind_of(kind: &EventKind) -> SpellKind {
    if kind.is_sounding() {
        SpellKind::Note
    } else {
        SpellKind::Rest
    }
}

fn tempo_scaled(n: u32, by: Fraction, bar: u32, notes: &mut Vec<String>) -> Option<u32> {
    let exact = Fraction::from_integer(i64::from(n)) * by;
    let rounded = (exact.numer() * 2 + exact.denom()).div_euclid(exact.denom() * 2);
    if exact.denom() != 1 {
        notes.push(format!(
            "bar {bar}: tempo={n} scaled is {exact}, written {rounded}"
        ));
    }
    u32::try_from(rounded).ok().filter(|&t| t >= 1)
}

// Every part: values scaled where they stand.

struct InPlace<'a> {
    score: &'a Score,
    by: Fraction,
    selected: HashSet<usize>,
    /// Each selected bar with its new meter and length.
    bars: HashMap<usize, Bar>,
    out: HashMap<(usize, StaffId, u8), Vec<Item>>,
    errors: Errors,
}

fn in_place(
    score: &Score,
    by: Fraction,
    bars: &[usize],
    opts: &ScaleOptions,
) -> Result<Scaled, Errors> {
    let factor = Factor::all()
        .find(|f| f.fraction() == by)
        .expect("a factor");
    let mut new_bars = HashMap::new();
    let mut errors = Vec::new();
    for &b in bars {
        let bar = &score.bars()[b];
        let meter = match opts.meter {
            Some(m) if m.bar_length() == bar.meter.bar_length() * by => Some(m),
            Some(m) => {
                errors.push(ScaleError {
                    bar: Some(bar.number),
                    part: None,
                    message: format!("{m} is not the length of {} scaled by {by}", bar.meter),
                });
                None
            }
            None => scaled_meter(bar.meter, factor).or_else(|| {
                errors.push(ScaleError {
                    bar: Some(bar.number),
                    part: None,
                    message: format!("{} scaled by {by} is not a meter Breve writes", bar.meter),
                });
                None
            }),
        };
        let Some(meter) = meter else { continue };
        let mut new = bar.clone();
        new.meter = meter;
        new.len = bar.len.map(|l| l * by);
        new_bars.insert(b, new);
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut s = InPlace {
        score,
        by,
        selected: bars.iter().copied().collect(),
        bars: new_bars,
        out: HashMap::new(),
        errors: Vec::new(),
    };
    let timing = score.timing();
    for &b in bars {
        for voice in &score.bars()[b].voices {
            let items = s.items(b, voice, &voice.items, None, &timing);
            s.out.insert((b, voice.staff, voice.number), items);
        }
    }
    if !s.errors.is_empty() {
        return Err(s.errors);
    }
    let (mut out, lost) = rebuild(score, &mut s);
    let mut notes: Vec<String> = lost
        .into_iter()
        .map(|l| format!("bar {}: {}", score.bars()[l.bar].number, l.what))
        .collect();
    for (&b, bar) in &s.bars {
        out.bars[b].meter = bar.meter;
        out.bars[b].len = bar.len;
    }
    if opts.tempo {
        let mut errors = Vec::new();
        for &b in bars {
            let number = out.bars[b].number;
            for (_, item) in &mut out.bars[b].tempo {
                if let TempoItem::Tempo(n) | TempoItem::Reminder(n) = item {
                    match tempo_scaled(*n, by, number, &mut notes) {
                        Some(t) => *n = t,
                        None => errors.push(ScaleError {
                            bar: Some(number),
                            part: None,
                            message: format!("tempo={n} scaled by {by} is below 1"),
                        }),
                    }
                }
            }
        }
        for span in &mut out.spans {
            let bar = match span.start {
                Anchor::Beat { bar, .. } => bar,
                Anchor::Event(id) => out.events[id.index()].at.bar,
                Anchor::Before(_) => continue,
            };
            if !s.selected.contains(&bar) {
                continue;
            }
            let number = out.bars[bar].number;
            if let SpanKind::Rit { to: Some(n) } | SpanKind::Accel { to: Some(n) } = &mut span.kind
            {
                match tempo_scaled(*n, by, number, &mut notes) {
                    Some(t) => *n = t,
                    None => errors.push(ScaleError {
                        bar: Some(number),
                        part: None,
                        message: format!("to={n} scaled by {by} is below 1"),
                    }),
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
    }
    validated(out, 0, notes)
}

fn validated(out: Score, added: u32, notes: Vec<String>) -> Result<Scaled, Errors> {
    let problems = validate(&out);
    if !problems.is_empty() {
        return Err(problems
            .iter()
            .map(|p| ScaleError {
                bar: Some(out.bars()[p.bar(&out)].number),
                part: None,
                message: p.kind.to_string(),
            })
            .collect());
    }
    Ok(Scaled {
        score: out,
        added,
        notes,
    })
}

impl Rebuilder for InPlace<'_> {
    fn voice(&mut self, bar: usize, voice: &Voice) -> Option<Vec<Item>> {
        self.out.remove(&(bar, voice.staff, voice.number))
    }

    fn offset(&mut self, bar: usize, _: BeatLine, offset: Fraction) -> Fraction {
        if self.selected.contains(&bar) {
            offset * self.by
        } else {
            offset
        }
    }
}

impl InPlace<'_> {
    fn refuse(&mut self, bar: usize, voice: &Voice, message: String) {
        self.errors.push(ScaleError {
            bar: Some(self.score.bars()[bar].number),
            part: Some(label(self.score, voice.staff, voice.number)),
            message,
        });
    }

    /// A voice's items scaled; `ratio` is the tuplet they are in.
    fn items(
        &mut self,
        bar: usize,
        voice: &Voice,
        items: &[VoiceItem],
        ratio: Option<Fraction>,
        timing: &crate::model::Timing,
    ) -> Vec<Item> {
        let mut out = Vec::new();
        for item in items {
            match item {
                VoiceItem::Marker(m) => out.push(Item::Marker(*m)),
                VoiceItem::Grace(g) => {
                    let mut events = Vec::new();
                    for id in &g.events {
                        match self.alone(*id) {
                            Some(item) => events.push(item),
                            None => {
                                let e = self.score.event(*id);
                                let message = format!(
                                    "the grace note {} scaled by {} is no single value",
                                    name(&e.kind),
                                    self.by
                                );
                                self.refuse(bar, voice, message);
                            }
                        }
                    }
                    out.push(Item::Grace {
                        slashed: g.slashed,
                        items: events,
                    });
                }
                VoiceItem::Tuplet(t) => {
                    let inner = Fraction::new(i64::from(t.normal), i64::from(t.actual));
                    let ids = Voice {
                        items: t.items.clone(),
                        dynamics: Vec::new(),
                        ..voice.clone()
                    }
                    .events();
                    let plain = t.tremolo.is_none()
                        && ratio.is_none()
                        && t.items.iter().all(|i| !matches!(i, VoiceItem::Tuplet(_)))
                        && ids.iter().all(|id| {
                            self.score
                                .event(*id)
                                .kind
                                .duration()
                                .is_some_and(|d| single(d.length() * inner * self.by).is_some())
                        });
                    if plain {
                        for i in &t.items {
                            match i {
                                VoiceItem::Event(id) => {
                                    let e = self.score.event(*id);
                                    let d = e.kind.duration().expect("checked");
                                    let d = single(d.length() * inner * self.by).expect("checked");
                                    out.push(self.event(*id, d));
                                }
                                other => {
                                    out.extend(self.items(
                                        bar,
                                        voice,
                                        std::slice::from_ref(other),
                                        None,
                                        timing,
                                    ));
                                }
                            }
                        }
                    } else {
                        let within = ratio.unwrap_or(Fraction::from_integer(1)) * inner;
                        let items = self.items(bar, voice, &t.items, Some(within), timing);
                        out.push(Item::Tuplet {
                            actual: t.actual,
                            normal: t.normal,
                            tremolo: t.tremolo.map(|tr| tremolo(tr, self.by)),
                            items,
                        });
                    }
                }
                VoiceItem::Event(id) => {
                    let e = self.score.event(*id);
                    if matches!(e.kind, EventKind::BarRest) {
                        out.push(Item::Old(*id));
                        continue;
                    }
                    if let Some(item) = self.alone(*id) {
                        out.push(item);
                        continue;
                    }
                    let d = e.kind.duration().expect("not a bar rest");
                    let length = d.length() * self.by;
                    let pieces = match ratio {
                        Some(_) => plain_values(length).ok_or_else(|| "no values".to_string()),
                        None => {
                            let ctx = BarContext::of(&self.bars[&bar], bar == 0);
                            let onset = timing.event(*id).onset * self.by;
                            spell(&ctx, onset, length, kind_of(&e.kind)).map_err(|e| e.to_string())
                        }
                    };
                    match pieces {
                        Ok(pieces) => {
                            let mut event = e.clone();
                            event.marks = marks(&e.marks, self.by);
                            let at = e.at;
                            let count = pieces.len();
                            for (j, d) in pieces.into_iter().enumerate() {
                                out.push(piece(
                                    &event,
                                    &[*id],
                                    e.connector,
                                    d,
                                    j == 0,
                                    j + 1 == count,
                                    at,
                                ));
                            }
                        }
                        Err(why) => {
                            let message = format!(
                                "{}{d} scaled by {} cannot be written ({why})",
                                name(&e.kind),
                                self.by
                            );
                            self.refuse(bar, voice, message);
                        }
                    }
                }
            }
        }
        out
    }

    /// An event whose scaled value is one value.
    fn alone(&self, id: EventId) -> Option<Item> {
        let d = self.score.event(id).kind.duration()?;
        single(d.length() * self.by).map(|d| self.event(id, d))
    }

    fn event(&self, id: EventId, d: Duration) -> Item {
        let e = self.score.event(id);
        let mut event = e.clone();
        event.kind = with_duration(&e.kind, d);
        event.marks = marks(&e.marks, self.by);
        Item::New {
            event,
            starts: vec![id],
            ends: vec![id],
        }
    }
}

// Some parts: written again across the bars.

/// Consecutive selected bars of one movement.
fn groups(score: &Score, bars: &[usize]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for &b in bars {
        match out.last_mut() {
            Some(g) if b > 0 && g.last() == Some(&(b - 1)) && !score.starts_movement(b) => {
                g.push(b)
            }
            _ => out.push(vec![b]),
        }
    }
    out
}

fn ceil(f: Fraction) -> i64 {
    (f.numer() + f.denom() - 1).div_euclid(f.denom())
}

fn flowed(
    score: &Score,
    by: Fraction,
    bars: &[usize],
    within: &Selection,
) -> Result<Scaled, Errors> {
    let mut groups = groups(score, bars);
    let mut base = score.clone();
    let mut notes = Vec::new();
    let mut added_total = 0u32;
    // Bars are added from the last range back, so earlier indexes hold.
    let mut added: Vec<usize> = vec![0; groups.len()];
    for (g, group) in groups.iter().enumerate().rev() {
        let length: Fraction = group
            .iter()
            .map(|&b| score.bars()[b].length())
            .fold(Fraction::ZERO, |a, l| a + l);
        let need = length * by;
        if need <= length {
            continue;
        }
        let last = &score.bars()[*group.last().expect("a group has bars")];
        let n = ceil((need - length) / last.meter.bar_length()) as usize;
        let last_index = *group.last().expect("a group has bars");
        for voice in &last.voices {
            let ids = voice.events();
            if let Some(id) = ids.last()
                && base.events[id.index()].connector.is_some()
                && last_index + 1 < score.bars().len()
                && !score.starts_movement(last_index + 1)
            {
                base.events[id.index()].connector = None;
                notes.push(format!(
                    "bar {}, {}: the {} out of {} dropped, bars added after it",
                    last.number,
                    label(score, voice.staff, voice.number),
                    match score.event(*id).connector {
                        Some(Connector::Tie) => "tie",
                        _ => "glissando",
                    },
                    name(&score.event(*id).kind)
                ));
            }
        }
        add_bars(&mut base, last_index, n);
        added[g] = n;
        added_total += n as u32;
        notes.push(format!(
            "{n} bar{} added after bar {}",
            if n == 1 { "" } else { "s" },
            last.number
        ));
    }
    let mut shift = 0;
    for (g, group) in groups.iter_mut().enumerate() {
        let n = added[g];
        for b in group.iter_mut() {
            *b += shift;
        }
        let last = *group.last().expect("a group has bars");
        group.extend((1..=n).map(|k| last + k));
        shift += n;
    }
    let mut f = Flow {
        score: &base,
        by,
        out: HashMap::new(),
        dynamics: HashMap::new(),
        beats: HashMap::new(),
        notes: Vec::new(),
        errors: Vec::new(),
    };
    for (g, group) in groups.iter().enumerate() {
        let original = &group[..group.len() - added[g]];
        f.group(group, original, within);
    }
    if !f.errors.is_empty() {
        return Err(f.errors);
    }
    notes.append(&mut f.notes);
    let (mut out, lost) = rebuild(&base, &mut f);
    beat_ends(&mut out);
    for (&(staff, voice), groups) in &f.beats {
        for (target, _) in groups {
            for &bar in target {
                for what in fit_lyrics(&mut out, bar, staff, voice) {
                    notes.push(format!(
                        "bar {}, {}: {what}",
                        out.bars()[bar].number,
                        label(&out, staff, voice)
                    ));
                }
            }
        }
    }
    notes.extend(
        lost.into_iter()
            .map(|l| format!("bar {}: {}", base.bars()[l.bar].number, l.what)),
    );
    validated(out, added_total, notes)
}

/// A span from a `dyn:` line that ends on a note ends on that note's beat
/// instead: with parts moved and bars added, its note may no longer be the
/// score's last, after which the close is written on the line it opened on.
fn beat_ends(out: &mut Score) {
    let timing = out.timing();
    for span in &mut out.spans {
        if let (
            Anchor::Beat {
                scope: crate::model::BeatScope::Voice { staff, voice },
                ..
            },
            Some(Anchor::Event(id)),
        ) = (span.start, span.end)
        {
            span.end = Some(Anchor::Beat {
                bar: out.events[id.index()].at.bar,
                offset: timing.event(id).onset,
                scope: crate::model::BeatScope::Voice { staff, voice },
            });
        }
    }
}

/// Adds `n` bars of whole-bar rests after bar `after`, in its key and meter
/// and with its voices, moving the bars after along. Spans and lines run on
/// through them, as they would through any bar.
fn add_bars(score: &mut Score, after: usize, n: usize) {
    for e in &mut score.events {
        if e.at.bar > after {
            e.at.bar += n;
        }
    }
    for span in &mut score.spans {
        for anchor in std::iter::once(&mut span.start).chain(span.end.as_mut()) {
            if let Anchor::Beat { bar, .. } = anchor
                && *bar > after
            {
                *bar += n;
            }
        }
    }
    let movement = score.movements.iter().position(|m| m.bars.contains(&after));
    for (k, m) in score.movements.iter_mut().enumerate() {
        if Some(k) == movement {
            m.bars.end += n;
        } else if m.bars.start > after {
            m.bars.start += n;
            m.bars.end += n;
        }
    }
    let end = movement.map_or(score.bars.len(), |k| score.movements[k].bars.end - n);
    for bar in &mut score.bars[after + 1..end] {
        bar.number += n as u32;
    }
    let like = score.bars[after].clone();
    let mut new = Vec::new();
    for k in 1..=n {
        let mut voices = Vec::new();
        for v in &like.voices {
            score.events.push(blank(
                EventKind::BarRest,
                Location {
                    bar: after + k,
                    staff: v.staff,
                    voice: v.number,
                },
            ));
            let id = EventId(score.events.len() as u32 - 1);
            voices.push(Voice {
                staff: v.staff,
                number: v.number,
                items: vec![VoiceItem::Event(id)],
                dynamics: Vec::new(),
            });
        }
        new.push(Bar {
            number: like.number + k as u32,
            key: like.key,
            meter: like.meter,
            len: None,
            tempo: Vec::new(),
            chords: Vec::new(),
            voices,
            form: Default::default(),
        });
    }
    score.bars.splice(after + 1..after + 1, new);
}

/// What a voice holds over a range, at positions from its start, scaled.
enum Entry {
    Note {
        on: Fraction,
        length: Fraction,
        id: EventId,
    },
    Block {
        on: Fraction,
        length: Fraction,
        item: Item,
    },
    Marker(crate::model::Marker),
    Grace(Item),
}

/// A range a voice is laid out over: its bars, and where each starts.
type Range = (Vec<usize>, Vec<Fraction>);

struct Flow<'a> {
    score: &'a Score,
    by: Fraction,
    out: HashMap<(usize, StaffId, u8), Vec<Item>>,
    dynamics: HashMap<(usize, StaffId, u8), Vec<(Fraction, Dynamic)>>,
    /// Where a flowed voice's beat positions go: by its bars, their starts.
    beats: HashMap<(StaffId, u8), Vec<Range>>,
    notes: Vec<String>,
    errors: Errors,
}

impl Rebuilder for Flow<'_> {
    fn voice(&mut self, bar: usize, voice: &Voice) -> Option<Vec<Item>> {
        self.out.remove(&(bar, voice.staff, voice.number))
    }

    fn dynamics(&mut self, bar: usize, voice: &Voice) -> Option<Vec<(Fraction, Dynamic)>> {
        let key = (voice.staff, voice.number);
        let flowed = self
            .beats
            .get(&key)
            .is_some_and(|groups| groups.iter().any(|(target, _)| target.contains(&bar)));
        flowed.then(|| {
            self.dynamics
                .remove(&(bar, voice.staff, voice.number))
                .unwrap_or_default()
        })
    }

    fn beat(&mut self, bar: usize, line: BeatLine, offset: Fraction) -> (usize, Fraction) {
        let BeatLine::Dyn(staff, voice) = line else {
            return (bar, offset);
        };
        self.place(staff, voice, bar, offset)
            .unwrap_or((bar, offset))
    }
}

impl Flow<'_> {
    fn refuse(&mut self, bar: usize, staff: StaffId, voice: u8, message: String) {
        self.errors.push(ScaleError {
            bar: Some(self.score.bars()[bar].number),
            part: Some(label(self.score, staff, voice)),
            message,
        });
    }

    /// Where a beat position in a flowed voice's bar goes.
    fn place(
        &self,
        staff: StaffId,
        voice: u8,
        bar: usize,
        offset: Fraction,
    ) -> Option<(usize, Fraction)> {
        self.beats
            .get(&(staff, voice))?
            .iter()
            .find_map(|(target, starts)| {
                let i = target.iter().position(|&b| b == bar)?;
                let at = (starts[i] + offset) * self.by;
                Some(locate(self.score, target, starts, at))
            })
    }

    fn group(&mut self, target: &[usize], original: &[usize], within: &Selection) {
        let mut starts = Vec::new();
        let mut at = Fraction::ZERO;
        for &b in target {
            starts.push(at);
            at = at + self.score.bars()[b].length();
        }
        let end = at;
        let mut voices: Vec<(StaffId, u8)> = Vec::new();
        for &b in original {
            for v in &self.score.bars()[b].voices {
                if within.covers(v.staff, v.number) && !voices.contains(&(v.staff, v.number)) {
                    voices.push((v.staff, v.number));
                }
            }
        }
        for (staff, voice) in voices {
            if let Some(&b) = original
                .iter()
                .find(|&&b| self.score.bars()[b].voice(staff, voice).is_none())
            {
                self.refuse(
                    b,
                    staff,
                    voice,
                    "the voice is not in every bar scaled, so it cannot be written across them"
                        .into(),
                );
                continue;
            }
            self.beats
                .entry((staff, voice))
                .or_default()
                .push((target.to_vec(), starts.clone()));
            self.dyn_line(target, original, &starts, staff, voice);
            let entries = self.entries(original, &starts, staff, voice);
            self.lay(target, &starts, end, staff, voice, entries);
        }
    }

    fn dyn_line(
        &mut self,
        target: &[usize],
        original: &[usize],
        starts: &[Fraction],
        staff: StaffId,
        voice: u8,
    ) {
        for (i, &b) in original.iter().enumerate() {
            let v = self.score.bars()[b].voice(staff, voice).expect("checked");
            for (offset, d) in &v.dynamics {
                let (bar, at) = locate(self.score, target, starts, (starts[i] + *offset) * self.by);
                self.dynamics
                    .entry((bar, staff, voice))
                    .or_default()
                    .push((at, *d));
            }
        }
        for &b in target {
            if let Some(d) = self.dynamics.get_mut(&(b, staff, voice)) {
                d.sort_by_key(|(at, _)| *at);
            }
        }
    }

    fn entries(
        &mut self,
        original: &[usize],
        starts: &[Fraction],
        staff: StaffId,
        voice: u8,
    ) -> Vec<Entry> {
        let timing = self.score.timing();
        let mut out = Vec::new();
        for (i, &b) in original.iter().enumerate() {
            let v = self.score.bars()[b].voice(staff, voice).expect("checked");
            let by = self.by;
            let at = |id: EventId| (starts[i] + timing.event(id).onset) * by;
            for item in &v.items {
                match item {
                    VoiceItem::Marker(m) => out.push(Entry::Marker(*m)),
                    VoiceItem::Grace(g) => {
                        let mut items = Vec::new();
                        for id in &g.events {
                            let e = self.score.event(*id);
                            match e.kind.duration().and_then(|d| single(d.length() * self.by)) {
                                Some(d) => items.push(scaled_event(e, *id, d, self.by)),
                                None => {
                                    let message = format!(
                                        "the grace note {} scaled by {} is no single value",
                                        name(&e.kind),
                                        self.by
                                    );
                                    self.refuse(b, staff, voice, message);
                                }
                            }
                        }
                        out.push(Entry::Grace(Item::Grace {
                            slashed: g.slashed,
                            items,
                        }));
                    }
                    VoiceItem::Event(id) => {
                        if matches!(self.score.event(*id).kind, EventKind::BarRest) {
                            continue;
                        }
                        out.push(Entry::Note {
                            on: at(*id),
                            length: timing.event(*id).length * self.by,
                            id: *id,
                        });
                    }
                    VoiceItem::Tuplet(_) => {
                        let ids = Voice {
                            staff,
                            number: voice,
                            items: vec![item.clone()],
                            dynamics: Vec::new(),
                        }
                        .events();
                        let Some(first) = ids.first() else { continue };
                        let on = at(*first);
                        let length = ids
                            .iter()
                            .map(|id| timing.event(*id).length)
                            .fold(Fraction::ZERO, |a, l| a + l)
                            * self.by;
                        let plain = ids
                            .iter()
                            .all(|id| single(timing.event(*id).length * self.by).is_some())
                            && !matches!(item, VoiceItem::Tuplet(t) if t.tremolo.is_some()
                            || t.items.iter().any(|i| matches!(i, VoiceItem::Tuplet(_))));
                        if plain {
                            if let VoiceItem::Tuplet(t) = item {
                                for i in &t.items {
                                    match i {
                                        VoiceItem::Event(id) => out.push(Entry::Note {
                                            on: at(*id),
                                            length: timing.event(*id).length * self.by,
                                            id: *id,
                                        }),
                                        VoiceItem::Marker(m) => out.push(Entry::Marker(*m)),
                                        VoiceItem::Grace(g) => {
                                            out.push(Entry::Grace(Item::Grace {
                                                slashed: g.slashed,
                                                items: g
                                                    .events
                                                    .iter()
                                                    .filter_map(|id| {
                                                        let e = self.score.event(*id);
                                                        let d = single(
                                                            e.kind.duration()?.length() * self.by,
                                                        )?;
                                                        Some(scaled_event(e, *id, d, self.by))
                                                    })
                                                    .collect(),
                                            }))
                                        }
                                        VoiceItem::Tuplet(_) => {}
                                    }
                                }
                            }
                            continue;
                        }
                        let mut inner = InPlace {
                            score: self.score,
                            by: self.by,
                            selected: HashSet::new(),
                            bars: HashMap::new(),
                            out: HashMap::new(),
                            errors: Vec::new(),
                        };
                        let v = Voice {
                            staff,
                            number: voice,
                            items: Vec::new(),
                            dynamics: Vec::new(),
                        };
                        let VoiceItem::Tuplet(t) = item else {
                            unreachable!()
                        };
                        let ratio = Fraction::new(i64::from(t.normal), i64::from(t.actual));
                        let items = inner.items(b, &v, &t.items, Some(ratio), &timing);
                        self.errors.append(&mut inner.errors);
                        out.push(Entry::Block {
                            on,
                            length,
                            item: Item::Tuplet {
                                actual: t.actual,
                                normal: t.normal,
                                tremolo: t.tremolo.map(|tr| tremolo(tr, self.by)),
                                items,
                            },
                        });
                    }
                }
            }
        }
        out
    }

    /// The entries written over the target bars, gaps as rests.
    fn lay(
        &mut self,
        target: &[usize],
        starts: &[Fraction],
        end: Fraction,
        staff: StaffId,
        voice: u8,
        entries: Vec<Entry>,
    ) {
        let mut bars: Vec<Vec<Item>> = vec![Vec::new(); target.len()];
        let mut sounding: Vec<bool> = vec![false; target.len()];
        let mut cursor = Fraction::ZERO;
        let mut pending: Vec<Item> = Vec::new();
        let last_note = entries
            .iter()
            .rposition(|e| matches!(e, Entry::Note { .. } | Entry::Block { .. }));
        for (n, entry) in entries.into_iter().enumerate() {
            match entry {
                Entry::Marker(m)
                    if matches!(
                        m,
                        crate::model::Marker::Breath | crate::model::Marker::Caesura
                    ) && cursor > Fraction::ZERO =>
                {
                    let i = starts.iter().rposition(|&s| s < cursor).unwrap_or(0);
                    bars[i].push(Item::Marker(m));
                }
                Entry::Marker(m) => pending.push(Item::Marker(m)),
                Entry::Grace(g) => pending.push(g),
                Entry::Block { on, length, item } => {
                    self.gap(target, starts, &mut bars, cursor, on, staff, voice);
                    let i = bar_of(starts, on);
                    let bar_end = starts[i] + self.score.bars()[target[i]].length();
                    if on + length > bar_end {
                        self.refuse(
                            target[i],
                            staff,
                            voice,
                            format!("a tuplet scaled by {} would cross a barline", self.by),
                        );
                    }
                    bars[i].append(&mut pending);
                    bars[i].push(item);
                    sounding[i] = true;
                    cursor = on + length;
                }
                Entry::Note { on, length, id } => {
                    self.gap(target, starts, &mut bars, cursor, on, staff, voice);
                    let e = self.score.event(id);
                    let mut event = e.clone();
                    event.marks = marks(&e.marks, self.by);
                    let mut connector = e.connector;
                    let off = on + length;
                    if Some(n) == last_note && off < end && connector.is_some() {
                        connector = None;
                        self.notes.push(format!(
                            "bar {}, {}: the tie or glissando out of {} dropped, rests now after it",
                            self.score.bars()[target[bar_of(starts, on)]].number,
                            label(self.score, staff, voice),
                            name(&e.kind)
                        ));
                    }
                    let mut x = on;
                    let mut first = true;
                    while x < off {
                        let i = bar_of(starts, x);
                        let bar = &self.score.bars()[target[i]];
                        let to = off.min(starts[i] + bar.length());
                        let ctx = BarContext::of(bar, target[i] == 0);
                        let values = match spell(&ctx, x - starts[i], to - x, kind_of(&e.kind)) {
                            Ok(v) => v,
                            Err(why) => {
                                self.refuse(
                                    target[i],
                                    staff,
                                    voice,
                                    format!(
                                        "{} scaled by {} cannot be written ({why})",
                                        name(&e.kind),
                                        self.by
                                    ),
                                );
                                break;
                            }
                        };
                        if first {
                            bars[i].append(&mut pending);
                        }
                        let count = values.len();
                        let at = Location {
                            bar: target[i],
                            staff,
                            voice,
                        };
                        for (j, d) in values.into_iter().enumerate() {
                            let last = to == off && j + 1 == count;
                            bars[i].push(piece(&event, &[id], connector, d, first, last, at));
                            first = false;
                        }
                        sounding[i] = true;
                        x = to;
                    }
                    cursor = off;
                }
            }
        }
        let i = bar_of(starts, cursor.min(end)).min(target.len() - 1);
        bars[i].append(&mut pending);
        self.gap(target, starts, &mut bars, cursor, end, staff, voice);
        for (i, mut items) in bars.into_iter().enumerate() {
            if !sounding[i]
                && items
                    .iter()
                    .all(|it| matches!(it, Item::New { event, .. } if matches!(event.kind, EventKind::Rest(_))))
            {
                items = vec![Item::New {
                    event: blank(
                        EventKind::BarRest,
                        Location {
                            bar: target[i],
                            staff,
                            voice,
                        },
                    ),
                    starts: Vec::new(),
                    ends: Vec::new(),
                }];
            }
            self.out.insert((target[i], staff, voice), items);
        }
    }

    /// Rests from `from` to `to`, spelled bar by bar.
    #[allow(clippy::too_many_arguments)]
    fn gap(
        &mut self,
        target: &[usize],
        starts: &[Fraction],
        bars: &mut [Vec<Item>],
        from: Fraction,
        to: Fraction,
        staff: StaffId,
        voice: u8,
    ) {
        let mut x = from;
        while x < to {
            let i = bar_of(starts, x);
            let bar = &self.score.bars()[target[i]];
            let upto = to.min(starts[i] + bar.length());
            let ctx = BarContext::of(bar, target[i] == 0);
            let at = Location {
                bar: target[i],
                staff,
                voice,
            };
            match spell(&ctx, x - starts[i], upto - x, SpellKind::Rest) {
                Ok(values) => {
                    for d in values {
                        bars[i].push(Item::New {
                            event: blank(EventKind::Rest(d), at),
                            starts: Vec::new(),
                            ends: Vec::new(),
                        });
                    }
                }
                Err(why) => self.refuse(
                    target[i],
                    staff,
                    voice,
                    format!("a rest cannot be written ({why})"),
                ),
            }
            x = upto;
        }
    }
}

fn scaled_event(e: &Event, id: EventId, d: Duration, by: Fraction) -> Item {
    let mut event = e.clone();
    event.kind = with_duration(&e.kind, d);
    event.marks = marks(&e.marks, by);
    Item::New {
        event,
        starts: vec![id],
        ends: vec![id],
    }
}

/// The index of the bar a position falls in.
fn bar_of(starts: &[Fraction], at: Fraction) -> usize {
    starts.iter().rposition(|&s| s <= at).unwrap_or(0)
}

/// A position on a range as a bar and an offset in it; the range's end is
/// the end of its last bar.
fn locate(score: &Score, target: &[usize], starts: &[Fraction], at: Fraction) -> (usize, Fraction) {
    let i = bar_of(starts, at);
    let length = score.bars()[target[i]].length();
    (target[i], (at - starts[i]).min(length))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn factor(s: &str) -> Factor {
        s.parse().unwrap()
    }

    fn meter(s: &str) -> Meter {
        s.parse().unwrap()
    }

    #[test]
    fn factors_read_as_fractions_or_decimals() {
        assert_eq!(factor("1/2"), factor("0.5"));
        assert_eq!(factor("3/2"), factor("1.5"));
        assert_eq!(factor("3/16"), factor("0.1875"));
        assert_eq!(factor("3").fraction(), Fraction::from_integer(3));
        assert_eq!(factor("8").fraction(), Fraction::from_integer(8));
        for bad in ["5/4", "0.3", "16", "1/16", "0", "-2", "x", "3/32"] {
            let e = bad.parse::<Factor>().unwrap_err();
            assert!(e.contains("3/16, 3/8"), "{bad}: {e}");
        }
    }

    #[test]
    fn meters_scale_by_the_rule() {
        let cases = [
            ("2/2", "1/2", "2/4"),
            ("4/4", "2", "4/2"),
            ("4/2", "2", "4/1"),
            ("4/1", "2", "8/1"),
            ("2/4", "3/2", "6/8"),
            ("3/4", "3/2", "9/8"),
            ("4/4", "3/2", "12/8"),
            ("2/2", "3/2", "6/4"),
            ("6/8", "3/2", "9/8"),
            ("9/8", "3/2", "27/16"),
            ("2/2", "3/4", "6/8"),
            ("4/4", "3", "12/4"),
            ("4/4", "1/8", "4/32"),
        ];
        for (from, by, to) in cases {
            assert_eq!(
                scaled_meter(meter(from), factor(by)),
                Some(meter(to)),
                "{from} × {by}"
            );
        }
        assert_eq!(
            scaled_meter(meter("4/128"), factor("1/2")),
            Some(meter("2/128"))
        );
        assert_eq!(scaled_meter(meter("3/128"), factor("1/2")), None);
    }
}
