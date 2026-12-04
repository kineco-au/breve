//! Copying and moving bars and parts, as a batch of edits (`docs/edit.md`).

use std::collections::HashMap;

use crate::edit::{EditError, Edited, Part, Step, bars_of, batch, parts};
use crate::model::{
    Anchor, BarRange, BeatScope, Clef, EventId, Fraction, Interval, Marker, Score, Span, SpanLine,
    StaffId, TempoItem, VoiceItem,
};
use crate::print::{InForce, clefs_in_force, in_force, movement_start, print_excerpt};

type Errors = Vec<EditError>;

/// What to copy: a range of bars, every staff or only `parts`, written to
/// `to` (as many, in order; empty: the same parts), and the interval it is
/// transposed by on the way.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Passage {
    pub bars: BarRange,
    pub parts: Vec<String>,
    pub to: Vec<String>,
    pub transpose: Option<Interval>,
}

/// Where a copy goes: inserted after a bar (`0`: before the first), or
/// written over the bars from one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Destination {
    After { movement: u32, after: u32 },
    At { movement: u32, bar: u32 },
}

/// A copy of `what` from `source` (another score; `None`: this one) at
/// `dest`.
pub fn copy(
    score: &Score,
    source: Option<&Score>,
    what: &Passage,
    dest: &Destination,
) -> Result<Edited, Errors> {
    Copying::new(score, source.unwrap_or(score), what, *dest, false)?.run()
}

/// [`copy`] within the score, then the source removed: its bars deleted,
/// or with parts, their bars left resting (`R`).
pub fn move_bars(score: &Score, what: &Passage, dest: &Destination) -> Result<Edited, Errors> {
    Copying::new(score, score, what, *dest, true)?.run()
}

struct Copying<'a> {
    score: &'a Score,
    source: &'a Score,
    what: &'a Passage,
    dest: Destination,
    remove: bool,
    /// The source's bar indexes.
    from: Vec<usize>,
    /// Source parts and the score's parts they go to.
    pairs: Vec<(Part, Part)>,
    /// Where the copy's first bar goes: an index of the score, before which
    /// it is inserted, or the first bar it writes over.
    at: usize,
    /// For `At`, the bars written over.
    targets: Vec<usize>,
}

impl<'a> Copying<'a> {
    fn new(
        score: &'a Score,
        source: &'a Score,
        what: &'a Passage,
        dest: Destination,
        remove: bool,
    ) -> Result<Copying<'a>, Errors> {
        let from = bars_of(source, &what.bars)?;
        let labels: Vec<&str> = what.parts.iter().map(String::as_str).collect();
        let src = parts(source, &labels)?;
        let to_labels: Vec<&str> = if what.to.is_empty() {
            labels.clone()
        } else {
            what.to.iter().map(String::as_str).collect()
        };
        if to_labels.len() != src.len() {
            return Err(vec![EditError::new(format!(
                "{} parts are copied to {}; name as many",
                src.len(),
                to_labels.len()
            ))]);
        }
        let to = parts(score, &to_labels)?;
        let mut errors = Vec::new();
        let pairs: Vec<(Part, Part)> = src.into_iter().zip(to).collect();
        for (k, (a, b)) in pairs.iter().enumerate() {
            if matches!(a, Part::Staff(_)) != matches!(b, Part::Staff(_)) {
                errors.push(EditError::new(format!(
                    "{} and {} are not both staves or both voices",
                    labels[k], to_labels[k]
                )));
            }
        }
        if pairs.is_empty() && !std::ptr::eq(score, source) {
            for i in 0..source.staves().len() {
                let label = source.staff_label(StaffId::from_index(i));
                if score.staff(&label).is_none() {
                    errors.push(EditError::new(format!("the score has no staff {label:?}")));
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let (at, targets) = match dest {
            Destination::After { movement, after } => {
                if !pairs.is_empty() {
                    return Err(vec![EditError::new(
                        "some parts' bars cannot be inserted; copy them over bars instead",
                    )]);
                }
                (position(score, movement, after)?, Vec::new())
            }
            Destination::At { movement, bar } => {
                let first = bars_of(
                    score,
                    &BarRange {
                        movement,
                        bars: bar..=bar,
                    },
                )?[0];
                let end = score
                    .movement_ranges()
                    .into_iter()
                    .find(|r| r.contains(&first))
                    .map_or(score.bars().len(), |r| r.end);
                if first + from.len() > end {
                    return Err(vec![EditError::at_bar(
                        bar,
                        format!(
                            "the copy is {} bars; from bar {bar} its movement has {}",
                            from.len(),
                            end - first
                        ),
                    )]);
                }
                (first, (first..first + from.len()).collect())
            }
        };
        let copying = Copying {
            score,
            source,
            what,
            dest,
            remove,
            from,
            pairs,
            at,
            targets,
        };
        copying.check()?;
        Ok(copying)
    }

    fn check(&self) -> Result<(), Errors> {
        let mut errors = Vec::new();
        if !self.pairs.is_empty() {
            for (k, &t) in self.targets.iter().enumerate() {
                let (a, b) = (&self.source.bars()[self.from[k]], &self.score.bars()[t]);
                let message = if a.meter != b.meter {
                    format!(
                        "bar {} is in {}; bar {}, copied to it, is in {}",
                        b.number, b.meter, a.number, a.meter
                    )
                } else if a.length() != b.length() {
                    format!(
                        "bar {} and bar {}, copied to it, differ in length",
                        b.number, a.number
                    )
                } else {
                    continue;
                };
                errors.push(EditError::at_bar(b.number, message));
            }
        }
        if self.remove {
            let (first, last) = (self.from[0], self.from[self.from.len() - 1]);
            let overlaps = match self.dest {
                Destination::After { .. } => first < self.at && self.at <= last,
                Destination::At { .. } => {
                    self.targets.iter().any(|t| self.from.contains(t))
                        && (self.pairs.is_empty()
                            || self
                                .pairs
                                .iter()
                                .any(|(a, _)| self.pairs.iter().any(|(_, b)| shares(*a, *b))))
                }
            };
            if overlaps {
                errors.push(EditError::at_bar(
                    self.source.bars()[first].number,
                    "a move cannot overlap the bars it moves",
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn run(&self) -> Result<Edited, Errors> {
        let content = self.content()?;
        let to: Vec<String> = if self.what.to.is_empty() {
            self.what.parts.clone()
        } else {
            self.what.to.clone()
        };
        let mut steps = vec![match self.dest {
            Destination::After { movement, after } => Step::Insert {
                movement,
                after,
                content,
            },
            Destination::At { movement, .. } => Step::Replace {
                range: BarRange {
                    movement,
                    bars: self.score.bars()[self.targets[0]].number
                        ..=self.score.bars()[self.targets[self.targets.len() - 1]].number,
                },
                parts: to,
                content,
            },
        }];
        if self.remove {
            steps.push(if self.pairs.is_empty() {
                Step::Delete {
                    range: self.what.bars.clone(),
                }
            } else {
                Step::Replace {
                    range: self.what.bars.clone(),
                    parts: self.what.parts.clone(),
                    content: self.rests()?,
                }
            });
        }
        let mut edited = batch(self.score, &steps).map_err(|e| e.errors)?;
        restore(self.score, &mut edited, |origin, line| {
            self.written(origin, line)
        });
        self.start(&mut edited);
        drop_repeated_clefs(&mut edited.score);
        let problems = crate::validate(&edited.score);
        if !problems.is_empty() {
            let score = &edited.score;
            return Err(problems
                .iter()
                .map(|p| EditError::at_bar(score.bars()[p.bar(score)].number, p.kind.to_string()))
                .collect());
        }
        Ok(edited)
    }

    /// Whether the copy wrote a bar of the result, given where it came from
    /// (`None`: inserted), on a staff's voice, a staff, or (`None`) the
    /// score's own lines.
    fn written(&self, origin: Option<usize>, line: Option<(StaffId, Option<u8>)>) -> bool {
        let Some(i) = origin else { return true };
        let wrote = |parts: Vec<Part>| match line {
            None => false,
            Some((staff, voice)) => parts.into_iter().any(|p| match (p, voice) {
                (Part::Staff(s), _) => s == staff,
                (Part::Voice(s, v), Some(w)) => s == staff && v == w,
                (Part::Voice(s, _), None) => s == staff,
            }),
        };
        let target = self.targets.contains(&i);
        let vacated = self.remove && self.from.contains(&i);
        if self.pairs.is_empty() {
            return target || vacated;
        }
        (target && wrote(self.pairs.iter().map(|(_, b)| *b).collect()))
            || (vacated && wrote(self.pairs.iter().map(|(a, _)| *a).collect()))
    }

    /// States at the copy's first bar what was in force at the source's,
    /// where the rest of the batch changed what is in force before it.
    fn start(&self, edited: &mut Edited) {
        let j = match self.targets.first() {
            Some(t) => edited.origin.iter().position(|o| *o == Some(*t)),
            None => edited.origin.iter().position(Option::is_none),
        };
        let Some(j) = j else { return };
        let first = self.from[0];
        let was = in_force(self.source, movement_start(self.source, first)..first);
        let mut wanted = Wanted {
            tempo: if self.pairs.is_empty() {
                was.tempo
            } else {
                None
            },
            ..Wanted::default()
        };
        if self.pairs.is_empty() {
            for (staff, clef) in leading_clefs(self.source, first) {
                if let Some(to) = self.score.staff(&self.source.staff_label(staff)) {
                    wanted.clefs.push((to, clef));
                }
            }
        }
        for (key, level) in was.levels {
            if let Some(to) = self.mapped(key) {
                wanted.levels.push((to, level));
            }
        }
        ensure(&mut edited.score, j, wanted);
    }

    /// The source's bars as content for the destination.
    fn content(&self) -> Result<String, Errors> {
        let (first, last) = (self.from[0], self.from[self.from.len() - 1]);
        let mut cut = cut(self.source, first, last);
        if let Some(by) = self.what.transpose {
            let within = crate::transpose::Selection {
                bars: Some(self.what.bars.clone()),
                parts: self.pairs.iter().map(|(a, _)| *a).collect(),
            };
            cut = crate::transpose::transpose(&cut, by, &within).map_err(|errors| {
                errors
                    .into_iter()
                    .map(|e| EditError {
                        bar: e.bar,
                        ..EditError::new(e.to_string())
                    })
                    .collect::<Vec<_>>()
            })?;
        }
        if !self.pairs.is_empty() {
            for (k, &t) in self.targets.iter().enumerate() {
                let to = &self.score.bars()[t];
                let bar = &mut cut.bars[self.from[k]];
                bar.key = to.key;
                bar.len = to.len;
                for voice in &mut bar.voices {
                    if self
                        .pairs
                        .iter()
                        .any(|(p, _)| covers(*p, voice.staff, voice.number))
                    {
                        voice
                            .items
                            .retain(|i| !matches!(i, VoiceItem::Marker(Marker::Clef(_))));
                    }
                }
            }
        }
        let (state, clefs) = self.stated();
        let text = print_excerpt(&cut, first..last + 1, state, clefs)
            .map_err(|e| vec![EditError::new(e.to_string())])?;
        let mut out = String::new();
        for line in text.lines() {
            if line.starts_with("movement ") {
                continue;
            }
            if self.pairs.is_empty() || line.starts_with("bar ") {
                out.push_str(line);
                out.push('\n');
            } else if let Some(line) = self.relabelled(line) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        let out = crate::edit::numbered(&out, &self.numbers());
        Ok(out)
    }

    /// The numbers the copy's bars take, as the score is before the copy.
    fn numbers(&self) -> Vec<u32> {
        if !self.targets.is_empty() {
            return self
                .targets
                .iter()
                .map(|&t| self.score.bars()[t].number)
                .collect();
        }
        let before = self
            .at
            .checked_sub(1)
            .filter(|&p| self.same_movement(p))
            .map_or(0, |p| self.score.bars()[p].number);
        (1..=self.from.len() as u32).map(|k| before + k).collect()
    }

    /// Whether bar `p` is in the movement the copy goes to.
    fn same_movement(&self, p: usize) -> bool {
        let movement = match self.dest {
            Destination::After { movement, .. } | Destination::At { movement, .. } => movement,
        };
        self.score.movement_of(p).map_or(1, |m| m.number) == movement
    }

    /// What the copy states at its start: the source's tempo, dynamics and
    /// clefs in force where they differ from the destination's.
    fn stated(&self) -> (InForce, HashMap<StaffId, Clef>) {
        let first = self.from[0];
        let mut state = in_force(self.source, movement_start(self.source, first)..first);
        let dest_start = if self.at < self.score.bars().len() && self.same_movement(self.at) {
            movement_start(self.score, self.at)
        } else {
            self.at
                .checked_sub(1)
                .map_or(0, |p| movement_start(self.score, p))
        };
        let there = in_force(self.score, dest_start..self.at);
        if !self.pairs.is_empty() || state.tempo == there.tempo {
            state.tempo = None;
        }
        state.levels.retain(|key, level| match self.mapped(*key) {
            Some(to) => there.levels.get(&to) != Some(level),
            None => false,
        });
        let mut clefs = HashMap::new();
        if self.pairs.is_empty() {
            let theirs = clefs_in_force(self.score, self.at);
            for (staff, clef) in clefs_in_force(self.source, first) {
                let to = self.score.staff(&self.source.staff_label(staff));
                if to.and_then(|t| theirs.get(&t)) != Some(&clef) {
                    clefs.insert(staff, clef);
                }
            }
        }
        (state, clefs)
    }

    /// The score's voice a source voice is copied to.
    fn mapped(&self, (staff, voice): (StaffId, u8)) -> Option<(StaffId, u8)> {
        if self.pairs.is_empty() {
            return self
                .score
                .staff(&self.source.staff_label(staff))
                .map(|s| (s, voice));
        }
        self.pairs.iter().find_map(|(a, b)| match (a, b) {
            (Part::Staff(s), Part::Staff(t)) if *s == staff => Some((*t, voice)),
            (Part::Voice(s, v), Part::Voice(t, w)) if *s == staff && *v == voice => Some((*t, *w)),
            _ => None,
        })
    }

    /// A line of the source's parts, labelled for the parts it goes to; a
    /// line of another part, or of the score, is `None`.
    fn relabelled(&self, line: &str) -> Option<String> {
        let (head, body) = line.split_once(':')?;
        let mut words = head.split_whitespace();
        let staff = self.source.staff(words.next()?)?;
        let rest: Vec<&str> = words.collect();
        let (voice, explicit, suffix) = match rest.first().and_then(|w| w.strip_prefix('v')) {
            Some(n) if n.parse::<u8>().is_ok() => (n.parse::<u8>().ok()?, true, &rest[1..]),
            _ => (1, false, &rest[..]),
        };
        let (_, to) = self.pairs.iter().find(|(p, _)| covers(*p, staff, voice))?;
        let label = match to {
            Part::Staff(t) => {
                let mut l = self.score.staff_label(*t);
                if explicit {
                    l.push_str(&format!(" v{voice}"));
                }
                l
            }
            Part::Voice(t, w) => format!("{} v{w}", self.score.staff_label(*t)),
        };
        let suffix: String = suffix.iter().map(|w| format!(" {w}")).collect();
        Some(format!("{label}{suffix}:{body}"))
    }

    /// Whole-bar rests for the source parts' bars, as content.
    fn rests(&self) -> Result<String, Errors> {
        let text = crate::print_range(
            self.source,
            self.what.bars.movement,
            self.what.bars.bars.clone(),
        )
        .map_err(|e| vec![EditError::new(e.to_string())])?;
        let mut out = String::new();
        for line in text.lines().filter(|l| l.starts_with("bar ")) {
            out.push_str(line);
            out.push('\n');
            for (p, _) in &self.pairs {
                let label = match p {
                    Part::Staff(s) => self.source.staff_label(*s),
                    Part::Voice(s, v) => format!("{} v{v}", self.source.staff_label(*s)),
                };
                out.push_str(&format!("{label}: R\n"));
            }
            out.push('\n');
        }
        Ok(out)
    }
}

/// The index a copy inserted after bar `after` of `movement` goes before.
fn position(score: &Score, movement: u32, after: u32) -> Result<usize, Errors> {
    if after == 0 {
        if score.movements().is_empty() {
            return if movement == 1 {
                Ok(0)
            } else {
                Err(vec![EditError::new(format!("no movement {movement}"))])
            };
        }
        return score
            .movements()
            .iter()
            .find(|m| m.number == movement)
            .map(|m| m.bars.start)
            .ok_or_else(|| vec![EditError::new(format!("no movement {movement}"))]);
    }
    let range = BarRange {
        movement,
        bars: after..=after,
    };
    Ok(bars_of(score, &range)?[0] + 1)
}

fn covers(part: Part, staff: StaffId, voice: u8) -> bool {
    match part {
        Part::Staff(s) => s == staff,
        Part::Voice(s, v) => s == staff && v == voice,
    }
}

fn shares(a: Part, b: Part) -> bool {
    match (a, b) {
        (Part::Staff(s), Part::Staff(t)) => s == t,
        (Part::Staff(s), Part::Voice(t, _)) | (Part::Voice(t, _), Part::Staff(s)) => s == t,
        (Part::Voice(s, v), Part::Voice(t, w)) => s == t && v == w,
    }
}

/// `score` with bars `first..=last` made to stand alone: spans crossing
/// their edges cut to them, ties and glides across them dropped, and
/// reminders made markings.
fn cut(score: &Score, first: usize, last: usize) -> Score {
    let mut out = score.clone();
    let inside = |b: usize| first <= b && b <= last;
    let mut before: HashMap<(StaffId, u8), EventId> = HashMap::new();
    let mut ends: HashMap<(StaffId, u8), EventId> = HashMap::new();
    let mut starts: HashMap<(StaffId, u8), EventId> = HashMap::new();
    for (b, bar) in score.bars().iter().enumerate().take(last + 1) {
        for voice in &bar.voices {
            let key = (voice.staff, voice.number);
            for id in voice.main_events() {
                if b < first {
                    before.insert(key, id);
                } else {
                    starts.entry(key).or_insert(id);
                    ends.insert(key, id);
                }
            }
        }
    }
    for id in before.values().chain(ends.values()) {
        out.events[id.index()].connector = None;
    }
    for id in starts.values() {
        out.events[id.index()].tied_in = false;
    }
    for &(staff, voice) in starts.keys() {
        crate::quantise::fit_lyrics(&mut out, first, staff, voice);
    }
    for b in first..=last {
        for (_, item) in &mut out.bars[b].tempo {
            if let TempoItem::Reminder(n) = item {
                *item = TempoItem::Tempo(*n);
            }
        }
        for voice in score.bars()[b].voices.iter() {
            for id in voice.events() {
                let e = &mut out.events[id.index()];
                if let Some(d) = e.reminder.take() {
                    e.dynamic.get_or_insert(d);
                }
            }
        }
    }
    let bar_of = |a: &Anchor| -> Option<usize> {
        match a {
            Anchor::Event(id) => Some(score.event(*id).at.bar),
            Anchor::Beat { bar, .. } => Some(*bar),
            Anchor::Before(_) => None,
        }
    };
    let line_of = |a: &Anchor| -> SpanLine {
        match a {
            Anchor::Event(id) => {
                let at = score.event(*id).at;
                SpanLine::Notes {
                    staff: at.staff,
                    voice: at.voice,
                }
            }
            Anchor::Beat { scope, .. } => match scope {
                BeatScope::Score => SpanLine::Tempo,
                BeatScope::Voice { staff, voice } => SpanLine::Dyn {
                    staff: *staff,
                    voice: *voice,
                },
            },
            Anchor::Before(line) => *line,
        }
    };
    let opening = |line: SpanLine| -> Option<Anchor> {
        match line {
            SpanLine::Notes { staff, voice } => {
                starts.get(&(staff, voice)).map(|&i| Anchor::Event(i))
            }
            SpanLine::Tempo => Some(Anchor::Beat {
                bar: first,
                offset: Fraction::ZERO,
                scope: BeatScope::Score,
            }),
            SpanLine::Dyn { staff, voice } => Some(Anchor::Beat {
                bar: first,
                offset: Fraction::ZERO,
                scope: BeatScope::Voice { staff, voice },
            }),
        }
    };
    let closing = |line: SpanLine| -> Option<Anchor> {
        let bar = &score.bars()[last];
        let offset = bar.length() - bar.meter.beat_length().min(bar.length());
        match line {
            SpanLine::Notes { staff, voice } => {
                ends.get(&(staff, voice)).map(|&i| Anchor::Event(i))
            }
            SpanLine::Tempo => Some(Anchor::Beat {
                bar: last,
                offset,
                scope: BeatScope::Score,
            }),
            SpanLine::Dyn { staff, voice } => Some(Anchor::Beat {
                bar: last,
                offset,
                scope: BeatScope::Voice { staff, voice },
            }),
        }
    };
    out.spans = score
        .spans
        .iter()
        .filter_map(|s| {
            let start_bar = bar_of(&s.start);
            let end_bar = s.end.as_ref().and_then(bar_of);
            let starts_before = start_bar.is_none_or(|b| b < first);
            let ends_after = end_bar.is_none_or(|b| b > last);
            let outside = start_bar.is_some_and(|b| b > last)
                || (s.end.is_some() && end_bar.is_some_and(|b| b < first));
            if outside || (start_bar.is_some_and(inside) && end_bar.is_some_and(inside)) {
                return Some(s.clone());
            }
            let line = line_of(&s.start);
            let start = if starts_before {
                opening(line)?
            } else {
                s.start
            };
            let end = if ends_after { closing(line)? } else { s.end? };
            let order = |a: &Anchor| match a {
                Anchor::Event(id) => (score.event(*id).at.bar, Fraction::ZERO, id.index()),
                Anchor::Beat { bar, offset, .. } => (*bar, *offset, 0),
                Anchor::Before(_) => (0, Fraction::ZERO, 0),
            };
            if start == end || order(&start) > order(&end) {
                return None;
            }
            Some(Span {
                kind: s.kind,
                place: s.place,
                start,
                end: Some(end),
            })
        })
        .collect();
    out
}

/// What a bar should have in force at its start: a tempo, clefs and
/// dynamics.
#[derive(Default)]
struct Wanted {
    tempo: Option<u32>,
    clefs: Vec<(StaffId, Clef)>,
    levels: Vec<((StaffId, u8), crate::model::Dynamic)>,
}

/// States again, where a line runs on from a bar the copy wrote or across
/// a gap it left, the tempo, clef and dynamic in force there before.
fn restore(
    score: &Score,
    edited: &mut Edited,
    written: impl Fn(Option<usize>, Option<(StaffId, Option<u8>)>) -> bool,
) {
    let origin = edited.origin.clone();
    let resumes = |j: usize, line: Option<(StaffId, Option<u8>)>| -> Option<usize> {
        let i = origin[j]?;
        if written(Some(i), line) {
            return None;
        }
        let follows = j > 0 && !written(origin[j - 1], line) && origin[j - 1] == i.checked_sub(1);
        (!follows).then_some(i)
    };
    for j in 0..edited.score.bars().len() {
        let mut wanted = Wanted::default();
        if let Some(i) = resumes(j, None) {
            wanted.tempo = in_force(score, movement_start(score, i)..i).tempo;
        }
        for voice in &edited.score.bars()[j].voices {
            if voice.number == 1
                && let Some(i) = resumes(j, Some((voice.staff, None)))
                && let Some(&clef) = leading_clefs(score, i).get(&voice.staff)
            {
                wanted.clefs.push((voice.staff, clef));
            }
            let key = (voice.staff, voice.number);
            if let Some(i) = resumes(j, Some((voice.staff, Some(voice.number))))
                && let Some(&level) = in_force(score, movement_start(score, i)..i)
                    .levels
                    .get(&key)
            {
                wanted.levels.push((key, level));
            }
        }
        ensure(&mut edited.score, j, wanted);
    }
}

/// States at the start of bar `j` what `wanted` has where it is not in
/// force there already, and the bar does not state it itself.
fn ensure(out: &mut Score, j: usize, wanted: Wanted) {
    let now = in_force(out, movement_start(out, j)..j);
    let clefs_now = leading_clefs(out, j);
    let own = out.bars[j].tempo.iter().any(|(o, item)| {
        o.is_zero() && matches!(item, TempoItem::Tempo(_) | TempoItem::Reminder(_))
    });
    if let Some(n) = wanted.tempo
        && now.tempo != Some(n)
        && !own
    {
        out.bars[j]
            .tempo
            .insert(0, (Fraction::ZERO, TempoItem::Tempo(n)));
    }
    for (staff, clef) in wanted.clefs {
        if clefs_now.get(&staff) == Some(&clef) {
            continue;
        }
        if let Some(voice) = out.bars[j]
            .voices
            .iter_mut()
            .find(|v| v.staff == staff && v.number == 1)
        {
            if let Some(VoiceItem::Marker(Marker::Clef(c))) = voice.items.first_mut() {
                *c = clef;
            } else {
                voice.items.insert(0, VoiceItem::Marker(Marker::Clef(clef)));
            }
        }
    }
    let timing = out.timing();
    for (key, level) in wanted.levels {
        if now.levels.get(&key) == Some(&level) {
            continue;
        }
        let Some(voice) = out.bars[j]
            .voices
            .iter()
            .find(|v| (v.staff, v.number) == key)
        else {
            continue;
        };
        let Some(&first) = voice.main_events().first() else {
            continue;
        };
        let onset = timing.event(first).onset;
        if !voice.dynamics.iter().any(|(o, _)| *o == onset) {
            out.events[first.index()].dynamic.get_or_insert(level);
        }
    }
}

/// Takes out each clef change to the clef already in force, as reading
/// the score would.
fn drop_repeated_clefs(score: &mut Score) {
    fn walk(items: &mut Vec<VoiceItem>, clef: &mut Option<Clef>) {
        items.retain_mut(|item| match item {
            VoiceItem::Marker(Marker::Clef(c)) => {
                let repeated = *clef == Some(*c);
                *clef = Some(*c);
                !repeated
            }
            VoiceItem::Tuplet(t) => {
                walk(&mut t.items, clef);
                true
            }
            _ => true,
        });
    }
    let mut clefs: HashMap<StaffId, Option<Clef>> = HashMap::new();
    for b in 0..score.bars.len() {
        for v in 0..score.bars[b].voices.len() {
            let staff = score.bars[b].voices[v].staff;
            if score.bars[b].voices[v].number != 1 {
                continue;
            }
            let header = score.staves()[staff.index()].clef;
            let clef = clefs.entry(staff).or_insert(header);
            walk(&mut score.bars[b].voices[v].items, clef);
        }
    }
}

/// Each staff's clef in force at the start of bar `index`, after any clef
/// its first voice opens with.
fn leading_clefs(score: &Score, index: usize) -> HashMap<StaffId, Clef> {
    let mut out = clefs_in_force(score, index);
    if let Some(bar) = score.bars().get(index) {
        for voice in bar.voices.iter().filter(|v| v.number == 1) {
            if let Some(VoiceItem::Marker(Marker::Clef(c))) = voice.items.first() {
                out.insert(voice.staff, *c);
            }
        }
    }
    out
}
