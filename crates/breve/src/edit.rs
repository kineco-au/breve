//! Writing bars into a score: replace, insert and delete, with
//! Breve as the content. The rules are in `docs/edit.md`.
//!
//! An edit rebuilds the score through [`ScoreBuilder`], copying every bar,
//! voice, event and span that stays and taking the rest from the content, then
//! validates the whole.

use std::collections::{HashMap, HashSet};

use crate::model::{
    Anchor, BarRange, BeatScope, Clef, Connector, EventId, EventSpec, Marker, Score, ScoreBuilder,
    Span, SpanKind, SpanLine, StaffId, Technique, TempoItem, VoiceItem,
};
use crate::validate::validate;

/// What an edit writes to: a whole staff (`Pf.R`), or one voice (`Pf.R v2`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Staff(StaffId),
    Voice(StaffId, u8),
}

/// Why an edit was refused: in the content where it can say, else in the score.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EditError {
    /// Line and column in the content, from 1.
    pub line: Option<usize>,
    pub column: Option<usize>,
    /// The bar's number in the score as written.
    pub bar: Option<u32>,
    pub token: String,
    pub message: String,
}

impl EditError {
    pub(crate) fn new(message: impl Into<String>) -> EditError {
        EditError {
            line: None,
            column: None,
            bar: None,
            token: String::new(),
            message: message.into(),
        }
    }

    pub(crate) fn at_bar(bar: u32, message: impl Into<String>) -> EditError {
        EditError {
            bar: Some(bar),
            ..EditError::new(message)
        }
    }
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let (Some(l), Some(c)) = (self.line, self.column) {
            write!(f, "{l}:{c}: ")?;
        }
        if let Some(b) = self.bar {
            write!(f, "bar {b}: ")?;
        }
        f.write_str(&self.message)
    }
}

type Errors = Vec<EditError>;

pub use crate::copy::{Destination, Passage, copy, move_bars};

/// An edit's result: the new score, and for each of its bars the index of the
/// bar it came from in the score edited, or `None` for a bar inserted.
#[derive(Clone, Debug)]
pub struct Edited {
    pub score: Score,
    pub origin: Vec<Option<usize>>,
}

/// Resolves part labels (`Vn`, `Pf.R`, `Pf.R v2`) against a score.
pub fn parts(score: &Score, labels: &[&str]) -> Result<Vec<Part>, Errors> {
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for label in labels {
        let (staff, voice) = match label.split_once(" v") {
            Some((s, v)) => (s.trim(), v.trim().parse::<u8>().ok()),
            None => (label.trim(), None),
        };
        match (score.staff(staff), voice) {
            (Some(s), None) => out.push(Part::Staff(s)),
            (Some(s), Some(v)) if (1..=9).contains(&v) => out.push(Part::Voice(s, v)),
            _ => errors.push(EditError::new(format!(
                "no staff or voice {label:?}; the staves are {}",
                labels_of(score).join(", ")
            ))),
        }
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

fn labels_of(score: &Score) -> Vec<String> {
    (0..score.staves().len())
        .map(|i| score.staff_label(StaffId::from_index(i)))
        .collect()
}

/// The indexes of a range's bars, in order.
pub(crate) fn bars_of(score: &Score, range: &BarRange) -> Result<Vec<usize>, Errors> {
    let movement = score
        .movement_ranges()
        .into_iter()
        .enumerate()
        .find(|(k, _)| match score.movements().get(*k) {
            Some(m) => m.number == range.movement,
            None => range.movement == 1,
        })
        .map(|(_, r)| r)
        .ok_or_else(|| vec![EditError::new(format!("no movement {}", range.movement))])?;
    let found: Vec<usize> = movement
        .filter(|&i| range.bars.contains(&score.bars()[i].number))
        .collect();
    if found.is_empty() {
        return Err(vec![EditError::new(format!(
            "no bar numbered {} to {}",
            range.bars.start(),
            range.bars.end()
        ))]);
    }
    Ok(found)
}

/// The content, read as a fragment; its errors keep their lines and columns.
fn fragment(content: &str) -> Result<Score, Errors> {
    let frag = crate::parse(content).map_err(|errors| {
        errors
            .into_iter()
            .map(|e| EditError {
                line: Some(e.line),
                column: Some(e.column),
                bar: e.bar,
                token: e.token.clone(),
                message: e.kind.to_string(),
            })
            .collect::<Vec<_>>()
    })?;
    if frag.header().is_some() {
        return Err(vec![EditError::new(
            "the content is bars of the score, without a header",
        )]);
    }
    Ok(frag)
}

/// Replaces `range`'s bars of `parts` (every staff when empty) with `content`.
pub fn replace(
    score: &Score,
    range: &BarRange,
    parts: &[Part],
    content: &str,
) -> Result<Edited, Errors> {
    let targets = bars_of(score, range)?;
    let mut frag = fragment(content)?;
    let numbers: Vec<u32> = targets.iter().map(|&i| score.bars()[i].number).collect();
    let given: Vec<u32> = frag.bars().iter().map(|b| b.number).collect();
    if given.len() != numbers.len() {
        return Err(vec![EditError::new(format!(
            "the content has {} bars; the target has {}",
            given.len(),
            numbers.len()
        ))]);
    }
    if numbers != given {
        frag = fragment(&numbered(content, &numbers))?;
    }
    let whole = parts.is_empty();
    let staves = staff_map(score, &frag)?;
    let mut errors = Vec::new();
    for bar in frag.bars() {
        for voice in &bar.voices {
            let s = staves[&voice.staff];
            if !whole && !parts.iter().any(|p| covers(*p, s, voice.number)) {
                errors.push(EditError::at_bar(
                    bar.number,
                    format!(
                        "the content has {} v{}, outside the target",
                        score.staff_label(s),
                        voice.number
                    ),
                ));
            }
        }
    }
    if !whole {
        for (k, &i) in targets.iter().enumerate() {
            let (a, b) = (&score.bars()[i], &frag.bars()[k]);
            if a.key != b.key || a.meter != b.meter || a.len != b.len {
                errors.push(EditError::at_bar(
                    a.number,
                    "writing some staves keeps the bar's key, meter and length",
                ));
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut out = Vec::new();
    for i in 0..score.bars().len() {
        let frag_bar = targets.iter().position(|&t| t == i);
        out.push(OutBar {
            orig: Some(i),
            frag: frag_bar,
            number: score.bars()[i].number,
            movement: score.movement_of(i).map(|m| m.number),
        });
    }
    let first = targets[0];
    Rebuild::new(
        score,
        Some(&frag),
        staves,
        out,
        Scope {
            whole,
            parts: parts.to_vec(),
        },
        (first, targets[targets.len() - 1] + 1),
    )
    .run()
}

/// Replaces the score's header (title, composer, instruments, groups,
/// extensions) with `content`, keeping every bar. A header that does not
/// read, or that leaves out or renames an instrument the bars use, is
/// refused with the errors the whole score then has.
pub fn header(score: &Score, content: &str) -> Result<Edited, Errors> {
    if content
        .lines()
        .any(|l| l.starts_with("bar ") || l.starts_with("movement "))
    {
        return Err(vec![EditError::new(
            "a header has no bars or movements; write bars with replace",
        )]);
    }
    let text = crate::print(score).map_err(|e| vec![EditError::new(e.to_string())])?;
    let start = text
        .lines()
        .scan(0usize, |at, l| {
            let here = *at;
            *at += l.len() + 1;
            Some((here, l))
        })
        .find(|(_, l)| l.starts_with("bar ") || l.starts_with("movement "))
        .map_or(text.len(), |(at, _)| at);
    let whole = format!("{}\n\n{}", content.trim_end(), &text[start..]);
    let edited = crate::parse(&whole).map_err(|errors| {
        errors
            .into_iter()
            .map(|e| EditError {
                line: Some(e.line),
                column: Some(e.column),
                bar: e.bar,
                token: e.token.clone(),
                message: e.kind.to_string(),
            })
            .collect::<Vec<_>>()
    })?;
    if edited.header().is_none() {
        return Err(vec![EditError::new(
            "a header starts with its breve line, as a score does",
        )]);
    }
    let origin = (0..edited.bars().len()).map(Some).collect();
    Ok(Edited {
        score: edited,
        origin,
    })
}

/// Inserts `content`'s bars after bar `after` of its movement (`0`: before
/// the first), renumbering the bars after them.
pub fn insert(score: &Score, movement: u32, after: u32, content: &str) -> Result<Edited, Errors> {
    let range = BarRange {
        movement,
        bars: after..=after,
    };
    let position =
        if after == 0
            && !score.bars().iter().enumerate().any(|(i, b)| {
                b.number == 0 && score.movement_of(i).map_or(1, |m| m.number) == movement
            })
        {
            score
                .movements()
                .iter()
                .find(|m| m.number == movement)
                .map_or(0, |m| m.bars.start)
        } else {
            bars_of(score, &range)?[0] + 1
        };
    let mut frag = fragment(content)?;
    let count = frag.bars().len();
    let before = position
        .checked_sub(1)
        .filter(|&p| score.movement_of(p).map_or(1, |m| m.number) == movement)
        .map_or(0, |p| score.bars()[p].number);
    let expected: Vec<u32> = (1..=count as u32).map(|k| before + k).collect();
    let given: Vec<u32> = frag.bars().iter().map(|b| b.number).collect();
    if expected != given {
        frag = fragment(&numbered(content, &expected))?;
    }
    let staves = staff_map(score, &frag)?;
    let in_movement = |i: usize| score.movement_of(i).map_or(1, |m| m.number) == movement;
    let mut out = Vec::new();
    for i in 0..score.bars().len() {
        if i == position {
            for (k, b) in frag.bars().iter().enumerate() {
                out.push(OutBar {
                    orig: None,
                    frag: Some(k),
                    number: b.number,
                    movement: score.movement_of(i).map(|m| m.number),
                });
            }
        }
        let shift = if i >= position && in_movement(i) {
            count as u32
        } else {
            0
        };
        out.push(OutBar {
            orig: Some(i),
            frag: None,
            number: score.bars()[i].number + shift,
            movement: score.movement_of(i).map(|m| m.number),
        });
    }
    if position == score.bars().len() {
        for (k, b) in frag.bars().iter().enumerate() {
            out.push(OutBar {
                orig: None,
                frag: Some(k),
                number: b.number,
                movement: score
                    .movement_of(position.saturating_sub(1))
                    .map(|m| m.number),
            });
        }
    }
    let at = out
        .iter()
        .position(|b| b.orig.is_none())
        .unwrap_or(out.len());
    Rebuild::new(
        score,
        Some(&frag),
        staves,
        out,
        Scope {
            whole: true,
            parts: Vec::new(),
        },
        (at, at + count),
    )
    .run()
}

/// One edit of a [`batch`], naming bars as they were before the batch.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// [`replace`]: `parts` are labels (`Vn`, `Pf.R v2`), every staff when empty.
    Replace {
        range: BarRange,
        parts: Vec<String>,
        content: String,
    },
    /// [`insert`] after bar `after` of `movement` (`0`: before the first).
    Insert {
        movement: u32,
        after: u32,
        content: String,
    },
    /// [`delete`].
    Delete { range: BarRange },
    /// [`header`].
    Header { content: String },
}

/// Why a batch was refused: the step that was (from 0) and its errors.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BatchError {
    pub step: usize,
    pub errors: Vec<EditError>,
}

/// Applies `steps` in order as one edit, all or none. Each step names bars,
/// and numbers its content's bars, as they were before the first: both are
/// carried through the earlier steps by where each bar came from. A bar an
/// earlier step removed, or inserted, cannot be named.
pub fn batch(score: &Score, steps: &[Step]) -> Result<Edited, BatchError> {
    let mut current = score.clone();
    let mut origin: Vec<Option<usize>> = (0..score.bars().len()).map(Some).collect();
    for (step, edit) in steps.iter().enumerate() {
        let fail = |errors: Errors| BatchError { step, errors };
        let edited = match edit {
            Step::Header { content } => header(&current, content),
            Step::Delete { range } => {
                let now = carried(score, &current, &origin, range).map_err(fail)?;
                delete(&current, &now)
            }
            Step::Replace {
                range,
                parts: labels,
                content,
            } => {
                let now = carried(score, &current, &origin, range).map_err(fail)?;
                let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
                let parts = parts(&current, &labels).map_err(fail)?;
                let shift = i64::from(*now.bars.start()) - i64::from(*range.bars.start());
                replace(&current, &now, &parts, &renumbered(content, shift))
            }
            Step::Insert {
                movement,
                after,
                content,
            } => {
                let now = if *after == 0 {
                    0
                } else {
                    let at = BarRange {
                        movement: *movement,
                        bars: *after..=*after,
                    };
                    *carried(score, &current, &origin, &at)
                        .map_err(fail)?
                        .bars
                        .start()
                };
                let shift = i64::from(now) - i64::from(*after);
                insert(&current, *movement, now, &renumbered(content, shift))
            }
        }
        .map_err(fail)?;
        origin = edited
            .origin
            .iter()
            .map(|o| o.and_then(|i| origin[i]))
            .collect();
        current = edited.score;
    }
    Ok(Edited {
        score: current,
        origin,
    })
}

/// Content whose `bar` lines are numbered `shift` on.
fn renumbered(content: &str, shift: i64) -> String {
    if shift == 0 {
        return content.to_owned();
    }
    let mut out = String::new();
    for line in content.lines() {
        let moved = line.strip_prefix("bar ").and_then(|rest| {
            let digits = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            let n: i64 = rest[..digits].parse().ok()?;
            Some(format!("bar {}{}", n + shift, &rest[digits..]))
        });
        out.push_str(moved.as_deref().unwrap_or(line));
        out.push('\n');
    }
    out
}

/// Content whose `bar` lines are numbered `numbers`, in order.
pub(crate) fn numbered(content: &str, numbers: &[u32]) -> String {
    let mut out = String::new();
    let mut k = 0;
    for line in content.lines() {
        let moved = line.strip_prefix("bar ").and_then(|rest| {
            let digits = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            rest[..digits].parse::<u32>().ok()?;
            let n = numbers.get(k)?;
            k += 1;
            Some(format!("bar {n}{}", &rest[digits..]))
        });
        out.push_str(moved.as_deref().unwrap_or(line));
        out.push('\n');
    }
    out
}

/// A range of `original`'s bars as it now is in `current`, through `origin`
/// (each current bar's index in `original`).
fn carried(
    original: &Score,
    current: &Score,
    origin: &[Option<usize>],
    range: &BarRange,
) -> Result<BarRange, Errors> {
    let mut now = Vec::new();
    for i in bars_of(original, range)? {
        match origin.iter().position(|o| *o == Some(i)) {
            Some(j) => now.push(j),
            None => {
                let number = original.bars()[i].number;
                return Err(vec![EditError::at_bar(
                    number,
                    format!("bar {number} was removed by an earlier step"),
                )]);
            }
        }
    }
    let (first, last) = (now[0], now[now.len() - 1]);
    Ok(BarRange {
        movement: current.movement_of(first).map_or(1, |m| m.number),
        bars: current.bars()[first].number..=current.bars()[last].number,
    })
}

/// Deletes `range`'s bars, renumbering the bars after them.
pub fn delete(score: &Score, range: &BarRange) -> Result<Edited, Errors> {
    let gone = bars_of(score, range)?;
    let count = gone.len() as u32;
    let last = gone[gone.len() - 1];
    let movement = score.movement_of(gone[0]).map(|m| m.number);
    if score
        .movement_ranges()
        .iter()
        .any(|r| r.clone().all(|i| gone.contains(&i)))
    {
        return Err(vec![EditError::new(
            "a movement keeps at least one bar; delete its movement instead",
        )]);
    }
    let mut out = Vec::new();
    for i in 0..score.bars().len() {
        if gone.contains(&i) {
            continue;
        }
        let shift = if i > last && score.movement_of(i).map(|m| m.number) == movement {
            count
        } else {
            0
        };
        out.push(OutBar {
            orig: Some(i),
            frag: None,
            number: score.bars()[i].number - shift,
            movement: score.movement_of(i).map(|m| m.number),
        });
    }
    let at = gone[0];
    Rebuild::new(
        score,
        None,
        HashMap::new(),
        out,
        Scope {
            whole: true,
            parts: Vec::new(),
        },
        (at, at),
    )
    .with_deleted(gone)
    .run()
}

fn covers(part: Part, staff: StaffId, voice: u8) -> bool {
    match part {
        Part::Staff(s) => s == staff,
        Part::Voice(s, v) => s == staff && v == voice,
    }
}

/// The content's staves as the score's, by label.
fn staff_map(score: &Score, frag: &Score) -> Result<HashMap<StaffId, StaffId>, Errors> {
    let mut out = HashMap::new();
    let mut errors = Vec::new();
    for i in 0..frag.staves().len() {
        let id = StaffId::from_index(i);
        let label = frag.staff_label(id);
        match score.staff(&label) {
            Some(s) => {
                out.insert(id, s);
            }
            None => errors.push(EditError::new(format!(
                "no staff {label}; the staves are {}",
                labels_of(score).join(", ")
            ))),
        }
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

/// A bar of the result: from the score, the content, or both.
struct OutBar {
    orig: Option<usize>,
    /// The content's bar, for its replaced voices (or the whole bar).
    frag: Option<usize>,
    number: u32,
    movement: Option<u32>,
}

/// What a replace writes in each bar it touches.
struct Scope {
    whole: bool,
    parts: Vec<Part>,
}

/// A span's line, to match a span crossing an edge with the content's.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Line {
    Notes(StaffId, u8),
    Dyn(StaffId, u8),
    Tempo,
}

fn same_kind(a: SpanKind, b: SpanKind) -> bool {
    a.rank() == b.rank()
}

struct Rebuild<'a> {
    score: &'a Score,
    frag: Option<&'a Score>,
    staves: HashMap<StaffId, StaffId>,
    out: Vec<OutBar>,
    scope: Scope,
    /// Output bar indexes where the written bars start and end.
    edge: (usize, usize),
    deleted: Vec<usize>,
    b: ScoreBuilder,
    orig_ids: HashMap<EventId, EventId>,
    frag_ids: HashMap<EventId, EventId>,
    /// Each new event's voice and output bar, in order.
    placed: Vec<(EventId, StaffId, u8, usize, bool)>,
}

impl<'a> Rebuild<'a> {
    fn new(
        score: &'a Score,
        frag: Option<&'a Score>,
        staves: HashMap<StaffId, StaffId>,
        out: Vec<OutBar>,
        scope: Scope,
        edge: (usize, usize),
    ) -> Rebuild<'a> {
        Rebuild {
            score,
            frag,
            staves,
            out,
            scope,
            edge,
            deleted: Vec::new(),
            b: ScoreBuilder::new(),
            orig_ids: HashMap::new(),
            frag_ids: HashMap::new(),
            placed: Vec::new(),
        }
    }

    fn with_deleted(mut self, gone: Vec<usize>) -> Rebuild<'a> {
        self.deleted = gone;
        self
    }

    /// Whether a voice of an output bar comes from the content.
    fn takes_content(&self, bar: &OutBar, staff: StaffId, voice: u8) -> bool {
        bar.frag.is_some()
            && (bar.orig.is_none()
                || self.scope.whole
                || self.scope.parts.iter().any(|p| covers(*p, staff, voice)))
    }

    /// Whether an original voice-bar is gone: replaced or deleted.
    fn replaced(&self, orig_bar: usize, staff: StaffId, voice: u8) -> bool {
        if self.deleted.contains(&orig_bar) {
            return true;
        }
        self.out.iter().any(|o| {
            o.orig == Some(orig_bar) && o.frag.is_some() && self.takes_content(o, staff, voice)
        })
    }

    fn run(mut self) -> Result<Edited, Errors> {
        let mut errors = Vec::new();
        let drop_ties = self.ties(&mut errors);
        self.copy_head();
        let mut clefs: HashMap<StaffId, Option<Clef>> = (0..self.score.staves().len())
            .map(|i| (StaffId::from_index(i), self.score.staves()[i].clef))
            .collect();
        let mut techniques: HashMap<(StaffId, u8), (Technique, bool)> = HashMap::new();
        let mut movement = None;
        let out = std::mem::take(&mut self.out);
        for (index, bar) in out.iter().enumerate() {
            if bar.movement != movement {
                movement = bar.movement;
                if let Some(m) = self
                    .score
                    .movements()
                    .iter()
                    .find(|m| Some(m.number) == bar.movement)
                {
                    self.b
                        .movement(m.number, m.title.as_deref())
                        .map_err(|e| vec![EditError::new(e.to_string())])?;
                }
            }
            let whole_frag = bar.frag.is_some() && (bar.orig.is_none() || self.scope.whole);
            let source = match (whole_frag, bar.orig, bar.frag) {
                (true, _, Some(k)) => &self.frag.expect("content").bars()[k],
                (_, Some(i), _) => &self.score.bars()[i],
                _ => unreachable!(),
            };
            self.b
                .bar(bar.number, source.key, source.meter, source.len)
                .map_err(|e| vec![EditError::new(e.to_string())])?;
            let mut form = source.form.clone();
            if !whole_frag {
                form = self.score.bars()[bar.orig.expect("kept")].form.clone();
            }
            self.b
                .form(form)
                .map_err(|e| vec![EditError::new(e.to_string())])?;
            for (offset, item) in &source.tempo {
                if !matches!(item, TempoItem::Reminder(_)) {
                    self.b.tempo(*offset, item.clone()).ok();
                }
            }
            for (offset, item) in &source.chords {
                self.b.chord(*offset, item.clone()).ok();
            }
            let mut keys: Vec<(StaffId, u8, bool)> = Vec::new();
            if let Some(i) = bar.orig {
                for v in &self.score.bars()[i].voices {
                    if !(bar.frag.is_some() && self.takes_content(bar, v.staff, v.number)) {
                        keys.push((v.staff, v.number, false));
                    }
                }
            }
            if let Some(k) = bar.frag {
                for v in &self.frag.expect("content").bars()[k].voices {
                    let s = self.staves[&v.staff];
                    if self.takes_content(bar, s, v.number) {
                        keys.push((v.staff, v.number, true));
                    }
                }
            }
            keys.sort_by_key(|(s, v, f)| {
                let staff = if *f { self.staves[s] } else { *s };
                (staff, *v)
            });
            for (staff, number, frag) in keys {
                let source_score = if frag {
                    self.frag.expect("content")
                } else {
                    self.score
                };
                let source_bar = if frag {
                    &source_score.bars()[bar.frag.expect("frag")]
                } else {
                    &source_score.bars()[bar.orig.expect("orig")]
                };
                let voice = source_bar.voice(staff, number).expect("listed");
                let home = if frag { self.staves[&staff] } else { staff };
                self.b
                    .voice(home, number)
                    .map_err(|e| vec![EditError::new(e.to_string())])?;
                let mut state = Copy {
                    frag,
                    index,
                    home,
                    number,
                    drop_ties: &drop_ties,
                    clefs: &mut clefs,
                    techniques: &mut techniques,
                };
                self.items(&voice.items, &mut state)?;
                for (offset, d) in &voice.dynamics {
                    self.b.voice_dynamic(home, number, *offset, *d).ok();
                }
            }
        }
        self.out = out;
        self.lyrics();
        self.spans(&mut errors);
        if !errors.is_empty() {
            return Err(errors);
        }
        let mut score = self
            .b
            .build()
            .map_err(|e| vec![EditError::new(e.to_string())])?;
        // A tie cut at an edge leaves a note that now takes a syllable.
        for bar in 0..score.bars().len() {
            let voices: Vec<(StaffId, u8)> = score.bars()[bar]
                .voices
                .iter()
                .map(|v| (v.staff, v.number))
                .collect();
            for (staff, voice) in voices {
                crate::quantise::fit_lyrics(&mut score, bar, staff, voice);
            }
        }
        let problems = validate(&score);
        if problems.is_empty() {
            let origin = self.out.iter().map(|o| o.orig).collect();
            return Ok(Edited { score, origin });
        }
        Err(problems
            .iter()
            .map(|p| {
                let bar = score.bars()[p.bar(&score)].number;
                EditError::at_bar(bar, p.kind.to_string())
            })
            .collect())
    }

    fn copy_head(&mut self) {
        let score = self.score;
        if let Some(h) = score.header() {
            self.b.header(h.clone());
        }
        for i in score.instruments() {
            let staves: Vec<(Option<&str>, Option<Clef>)> = i
                .staves
                .iter()
                .map(|s| {
                    let staff = &score.staves()[s.index()];
                    (staff.part.as_deref(), staff.clef)
                })
                .collect();
            if let Ok(ids) = self.b.instrument(&i.short, i.name.as_deref(), &staves) {
                for (id, s) in ids.into_iter().zip(&i.staves) {
                    for (place, sound) in &score.staves()[s.index()].added {
                        self.b.add_sound(id, *place, *sound).ok();
                    }
                }
            }
            if let Some(by) = i.sounds {
                self.b.sounds(&i.short, by).ok();
            }
            if let Some(a) = &i.abbr {
                self.b.abbr(&i.short, a).ok();
            }
        }
        for g in score.groups() {
            let shorts: Vec<&str> = score.instruments()[g.instruments.clone()]
                .iter()
                .map(|i| i.short.as_str())
                .collect();
            self.b.group(g.level, &shorts).ok();
        }
    }

    fn items(&mut self, items: &[VoiceItem], state: &mut Copy) -> Result<(), Errors> {
        let fail = |e: crate::model::BuildError| vec![EditError::new(e.to_string())];
        for item in items {
            match item {
                VoiceItem::Event(id) => self.event(*id, state)?,
                VoiceItem::Tuplet(t) => {
                    match t.tremolo {
                        Some(tremolo) => self.b.start_tremolo(tremolo).map_err(fail)?,
                        None => self.b.start_tuplet(t.actual, t.normal).map_err(fail)?,
                    }
                    self.items(&t.items, state)?;
                    self.b.end_tuplet().map_err(fail)?;
                }
                VoiceItem::Grace(g) => {
                    self.b.start_grace(g.slashed).map_err(fail)?;
                    for id in &g.events {
                        self.event(*id, state)?;
                    }
                    self.b.end_grace().map_err(fail)?;
                }
                VoiceItem::Marker(m) => {
                    let marker = match m {
                        Marker::Staff(s) if state.frag => Marker::Staff(self.staves[s]),
                        other => *other,
                    };
                    // A change that repeats what is in force (a content's
                    // opening clef or `<pizz>`) is dropped.
                    let repeats = match marker {
                        Marker::Clef(c) => {
                            let in_force = state.clefs.entry(state.home).or_insert(None);
                            let same = *in_force == Some(c);
                            *in_force = Some(c);
                            same
                        }
                        Marker::Technique(t) => {
                            let e = state
                                .techniques
                                .entry((state.home, state.number))
                                .or_insert((Technique::Arco, false));
                            let same = e.0 == t;
                            e.0 = t;
                            same
                        }
                        Marker::Mute(on) => {
                            let e = state
                                .techniques
                                .entry((state.home, state.number))
                                .or_insert((Technique::Arco, false));
                            let same = e.1 == on;
                            e.1 = on;
                            same
                        }
                        _ => false,
                    };
                    if !repeats {
                        self.b.marker(marker).map_err(fail)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn event(&mut self, id: EventId, state: &Copy) -> Result<(), Errors> {
        let source = if state.frag {
            self.frag.expect("content")
        } else {
            self.score
        };
        let e = source.event(id);
        let mut spec = EventSpec::new(e.kind.clone());
        for m in &e.marks {
            spec = spec.mark(*m);
        }
        let dropped = !state.frag && state.drop_ties.contains(&id);
        if let Some(c) = e.connector.filter(|_| !dropped) {
            spec = spec.connector(c);
        }
        if let Some(d) = e.dynamic {
            spec = spec.dynamic(d);
        }
        for t in &e.texts {
            spec = spec.text(t.clone());
        }
        let new = self
            .b
            .event(spec)
            .map_err(|err| vec![EditError::new(err.to_string())])?;
        if state.frag {
            self.frag_ids.insert(id, new);
        } else {
            self.orig_ids.insert(id, new);
        }
        self.placed
            .push((new, state.home, state.number, state.index, state.frag));
        Ok(())
    }

    fn lyrics(&mut self) {
        for (ids, source) in [
            (&self.orig_ids, self.score),
            (&self.frag_ids, self.frag.unwrap_or(self.score)),
        ] {
            for (old, new) in ids {
                for (verse, lyric) in &source.event(*old).lyrics {
                    self.b.lyric(*new, *verse, lyric.clone()).ok();
                }
            }
        }
    }

    /// Ties to drop: an original tie into a voice-bar now gone, unless the
    /// content's first event there is tied in. A content tied in where no
    /// tie crosses is an error.
    fn ties(&self, errors: &mut Errors) -> HashSet<EventId> {
        let mut drop = HashSet::new();
        let mut sequences: HashMap<(StaffId, u8), Vec<EventId>> = HashMap::new();
        for bar in self.score.bars() {
            for v in &bar.voices {
                sequences
                    .entry((v.staff, v.number))
                    .or_default()
                    .extend(v.events());
            }
        }
        let first_frag: HashMap<(StaffId, u8), EventId> = match self.frag {
            Some(f) => {
                let mut out = HashMap::new();
                for bar in f.bars() {
                    for v in &bar.voices {
                        if let Some(first) = v.events().first() {
                            out.entry((self.staves[&v.staff], v.number))
                                .or_insert(*first);
                        }
                    }
                }
                out
            }
            None => HashMap::new(),
        };
        let (start, _) = self.edge;
        for (key, events) in &sequences {
            let tied_in = first_frag
                .get(key)
                .is_some_and(|f| self.frag.expect("content").event(*f).tied_in);
            let content_sounds = first_frag
                .get(key)
                .is_some_and(|f| self.frag.expect("content").event(*f).kind.is_sounding());
            for (i, id) in events.iter().enumerate() {
                let a = self.score.event(*id);
                let Some(connector) = a.connector else {
                    continue;
                };
                if self.replaced(a.at.bar, key.0, key.1) {
                    continue;
                }
                // A tie on the last note of a voice runs off the end; the bar
                // written after it decides as for any other.
                let crosses = match events.get(i + 1).map(|b| self.score.event(*b)) {
                    Some(b) => {
                        self.replaced(b.at.bar, key.0, key.1)
                            || self.inserted_between(a.at.bar, b.at.bar)
                    }
                    None => self
                        .out_index(a.at.bar)
                        .and_then(|x| self.out.get(x + 1))
                        .is_some_and(|o| {
                            o.frag.is_some_and(|k| self.content_has(k, key.0, key.1))
                                && self.takes_content(o, key.0, key.1)
                        }),
                };
                // A tie stays if the content ties in; a glide if the content
                // goes on with a note.
                let kept = match connector {
                    Connector::Tie => tied_in,
                    _ => content_sounds,
                };
                if crosses && !kept {
                    drop.insert(*id);
                }
            }
            if tied_in {
                let before = events.iter().rev().find(|id| {
                    let e = self.score.event(**id);
                    !self.replaced(e.at.bar, key.0, key.1)
                        && self.out_index(e.at.bar).is_some_and(|o| o < start)
                });
                if !before.is_some_and(|id| self.score.event(*id).connector == Some(Connector::Tie))
                {
                    let bar = self.out.get(start).map(|o| o.number);
                    errors.push(EditError {
                        bar,
                        ..EditError::new(format!(
                            "{} v{} is tied in, but no tie crosses into it",
                            self.score.staff_label(key.0),
                            key.1
                        ))
                    });
                }
            }
        }
        drop
    }

    /// Whether a span over the written bars reaches the content: its voice
    /// has events there, or it is on the `tempo:` line. A slur over bars in
    /// which its voice is silent is not touched by writing them.
    fn content_reaches(&self, line: Option<Line>) -> bool {
        match line {
            Some(Line::Notes(s, v) | Line::Dyn(s, v)) => {
                let bars = self.frag.map_or(0, |f| f.bars().len());
                (0..bars).any(|k| self.content_has(k, s, v))
            }
            Some(Line::Tempo) => self.frag.is_some(),
            None => false,
        }
    }

    /// Whether the content's bar `k` has events in this voice of the score.
    fn content_has(&self, k: usize, staff: StaffId, voice: u8) -> bool {
        self.frag.is_some_and(|f| {
            f.bars()[k].voices.iter().any(|v| {
                self.staves.get(&v.staff) == Some(&staff)
                    && v.number == voice
                    && !v.items.is_empty()
            })
        })
    }

    /// Whether bars were inserted between two original bars.
    fn inserted_between(&self, a: usize, b: usize) -> bool {
        match (self.out_index(a), self.out_index(b)) {
            (Some(x), Some(y)) if y > x + 1 => self.out[x + 1..y].iter().any(|o| o.orig.is_none()),
            _ => false,
        }
    }

    fn out_index(&self, orig: usize) -> Option<usize> {
        self.out.iter().position(|o| o.orig == Some(orig))
    }

    fn orig_line(&self, a: Anchor) -> Option<Line> {
        Some(match a {
            Anchor::Event(id) => {
                let at = self.score.event(id).at;
                Line::Notes(at.staff, at.voice)
            }
            Anchor::Beat {
                scope: BeatScope::Voice { staff, voice },
                ..
            } => Line::Dyn(staff, voice),
            Anchor::Beat { .. } => Line::Tempo,
            Anchor::Before(_) => return None,
        })
    }

    fn frag_line(&self, a: Anchor) -> Option<Line> {
        let frag = self.frag?;
        Some(match a {
            Anchor::Event(id) => {
                let at = frag.event(id).at;
                Line::Notes(self.staves[&at.staff], at.voice)
            }
            Anchor::Beat {
                scope: BeatScope::Voice { staff, voice },
                ..
            } => Line::Dyn(self.staves[&staff], voice),
            Anchor::Beat { .. } => Line::Tempo,
            Anchor::Before(SpanLine::Notes { staff, voice }) => {
                Line::Notes(self.staves[&staff], voice)
            }
            Anchor::Before(SpanLine::Dyn { staff, voice }) => Line::Dyn(self.staves[&staff], voice),
            Anchor::Before(SpanLine::Tempo) => Line::Tempo,
        })
    }

    /// Whether an original anchor is in what is written over or deleted.
    fn gone(&self, a: Anchor) -> bool {
        match a {
            Anchor::Event(id) => {
                let at = self.score.event(id).at;
                self.replaced(at.bar, at.staff, at.voice)
            }
            Anchor::Beat {
                bar,
                scope: BeatScope::Voice { staff, voice },
                ..
            } => self.replaced(bar, staff, voice),
            Anchor::Beat { bar, .. } => {
                self.deleted.contains(&bar)
                    || (self.scope.whole
                        && self
                            .out
                            .iter()
                            .any(|o| o.orig == Some(bar) && o.frag.is_some()))
            }
            Anchor::Before(_) => false,
        }
    }

    fn map_orig(&self, a: Anchor) -> Option<Anchor> {
        match a {
            Anchor::Event(id) => self.orig_ids.get(&id).map(|n| Anchor::Event(*n)),
            Anchor::Beat { bar, offset, scope } => self.out_index(bar).map(|b| Anchor::Beat {
                bar: b,
                offset,
                scope,
            }),
            Anchor::Before(_) => None,
        }
    }

    fn map_frag(&self, a: Anchor) -> Option<Anchor> {
        match a {
            Anchor::Event(id) => self.frag_ids.get(&id).map(|n| Anchor::Event(*n)),
            Anchor::Beat { bar, offset, scope } => {
                let b = self.out.iter().position(|o| o.frag == Some(bar))?;
                let scope = match scope {
                    BeatScope::Voice { staff, voice } => BeatScope::Voice {
                        staff: self.staves[&staff],
                        voice,
                    },
                    s => s,
                };
                Some(Anchor::Beat {
                    bar: b,
                    offset,
                    scope,
                })
            }
            Anchor::Before(_) => None,
        }
    }

    /// The last kept event of a line before the written bars, or the first
    /// after them: where a span crossing an edge ends or starts.
    fn edge_event(&self, line: Line, before: bool) -> Option<Anchor> {
        let (start, end) = self.edge;
        let (staff, voice) = match line {
            Line::Notes(s, v) => (s, v),
            Line::Dyn(..) | Line::Tempo => {
                let at = if before { start.checked_sub(1)? } else { end };
                let bar = self.source_bar(at)?;
                let offset = if before {
                    bar.length() - bar.meter.beat_length().min(bar.length())
                } else {
                    crate::model::Fraction::ZERO
                };
                let scope = match line {
                    Line::Dyn(staff, voice) => BeatScope::Voice { staff, voice },
                    _ => BeatScope::Score,
                };
                return Some(Anchor::Beat {
                    bar: at,
                    offset,
                    scope,
                });
            }
        };
        let mut mine = self
            .placed
            .iter()
            .filter(|(_, s, v, _, frag)| *s == staff && *v == voice && !frag);
        if before {
            mine.rfind(|p| p.3 < start).map(|p| Anchor::Event(p.0))
        } else {
            mine.find(|p| p.3 >= end).map(|p| Anchor::Event(p.0))
        }
    }

    /// The bar an output bar takes its key, meter and length from.
    fn source_bar(&self, at: usize) -> Option<&'a crate::model::Bar> {
        let o = self.out.get(at)?;
        match (o.orig, o.frag) {
            (Some(i), Some(_)) if !self.scope.whole => Some(&self.score.bars()[i]),
            (_, Some(k)) => self.frag.map(|f| &f.bars()[k]),
            (Some(i), None) => Some(&self.score.bars()[i]),
            (None, None) => None,
        }
    }

    fn spans(&mut self, errors: &mut Errors) {
        let frag_spans: Vec<Span> = self.frag.map(|f| f.spans().to_vec()).unwrap_or_default();
        let mut used = vec![false; frag_spans.len()];
        let mut out: Vec<Span> = Vec::new();
        for span in self.score.spans().to_vec() {
            let (start_gone, end_gone) = (
                self.gone(span.start),
                span.end.is_some_and(|e| self.gone(e)),
            );
            let line = self.orig_line(span.start);
            // The content's span of the same kind on the same line that
            // continues in (`...`), or is left open at its end.
            let find = |used: &[bool], continued: bool| {
                frag_spans.iter().enumerate().position(|(k, f)| {
                    !used[k]
                        && same_kind(f.kind, span.kind)
                        && self.frag_line(f.start) == line
                        && if continued {
                            matches!(f.start, Anchor::Before(_))
                        } else {
                            f.end.is_none()
                        }
                })
            };
            match (start_gone, end_gone) {
                (false, false) => {
                    // A span with no end runs on past the last bar.
                    let crosses = match span.end {
                        Some(e) => {
                            self.orig_line(e).is_some()
                                && self.crosses_written(span.start, e)
                                && self.content_reaches(line)
                        }
                        None => {
                            self.edge.1 > self.edge.0
                                && self.out_bar(span.start).is_some_and(|x| x < self.edge.0)
                                && self.content_reaches(line)
                        }
                    };
                    if crosses {
                        // Over the written bars: the content continues it
                        // through, closes it, or leaves it out (ended at the
                        // edge); a span it leaves open joins the tail.
                        let cont = find(&used, true);
                        let written = self.frag.is_some() && self.line_written(line);
                        match cont {
                            Some(k) if frag_spans[k].end.is_none() => {
                                used[k] = true;
                                self.keep(&span, &mut out);
                            }
                            None if !written => self.keep(&span, &mut out),
                            _ => {
                                let head_end = match cont {
                                    Some(k) => {
                                        used[k] = true;
                                        frag_spans[k].end.and_then(|e| self.map_frag(e))
                                    }
                                    None => line.and_then(|l| self.edge_event(l, true)),
                                };
                                if let (Some(s), Some(e)) = (self.map_orig(span.start), head_end) {
                                    out.push(Span {
                                        kind: span.kind,
                                        place: span.place,
                                        start: s,
                                        end: Some(e),
                                    });
                                }
                                if let Some(o) = find(&used, false) {
                                    used[o] = true;
                                    if let Some(s) = self.map_frag(frag_spans[o].start) {
                                        out.push(Span {
                                            kind: span.kind,
                                            place: frag_spans[o].place,
                                            start: s,
                                            end: span.end.and_then(|e| self.map_orig(e)),
                                        });
                                    }
                                }
                            }
                        }
                    } else {
                        self.keep(&span, &mut out);
                    }
                }
                (false, true) => {
                    let start = self.map_orig(span.start);
                    match find(&used, true) {
                        Some(k) => {
                            used[k] = true;
                            let end = frag_spans[k].end.and_then(|e| self.map_frag(e));
                            if let Some(s) = start {
                                out.push(Span {
                                    kind: span.kind,
                                    place: span.place,
                                    start: s,
                                    end,
                                });
                            }
                        }
                        None => {
                            let end = line.and_then(|l| self.edge_event(l, true));
                            if let (Some(s), Some(e)) = (start, end) {
                                out.push(Span {
                                    kind: span.kind,
                                    place: span.place,
                                    start: s,
                                    end: Some(e),
                                });
                            }
                        }
                    }
                }
                (true, false) => {
                    let end = span.end.and_then(|e| self.map_orig(e));
                    match find(&used, false) {
                        Some(k) => {
                            used[k] = true;
                            if let Some(s) = self.map_frag(frag_spans[k].start) {
                                out.push(Span {
                                    kind: span.kind,
                                    place: frag_spans[k].place,
                                    start: s,
                                    end,
                                });
                            }
                        }
                        None => {
                            let start = line.and_then(|l| self.edge_event(l, false));
                            if let Some(s) = start {
                                out.push(Span {
                                    kind: span.kind,
                                    place: span.place,
                                    start: s,
                                    end,
                                });
                            }
                        }
                    }
                }
                (true, true) => {}
            }
        }
        for (k, f) in frag_spans.iter().enumerate() {
            // The content's lines the operation does not write, such as the
            // `tempo:` line of a read of some staves, are context only.
            if used[k] || !self.line_written(self.frag_line(f.start)) {
                continue;
            }
            let name = f.kind.name().unwrap_or("slur");
            if matches!(f.start, Anchor::Before(_)) {
                errors.push(EditError::new(format!(
                    "...{name}( continues a {name} that does not cross into the bars written"
                )));
                continue;
            }
            let Some(start) = self.map_frag(f.start) else {
                continue;
            };
            match f.end {
                Some(e) => {
                    if let Some(end) = self.map_frag(e) {
                        out.push(Span {
                            kind: f.kind,
                            place: f.place,
                            start,
                            end: Some(end),
                        });
                    }
                }
                None => errors.push(EditError::new(format!(
                    "a {name} is left open, but none closes after the bars written"
                ))),
            }
        }
        // A beat span cut to an edge at or before its start has nothing left.
        let empty = |s: &Span| match (s.start, s.end) {
            (
                Anchor::Beat { bar, offset, .. },
                Some(Anchor::Beat {
                    bar: b, offset: o, ..
                }),
            ) => (b, o) <= (bar, offset),
            _ => false,
        };
        for span in out.into_iter().filter(|s| !empty(s)) {
            if let Err(e) = self.b.span(span) {
                errors.push(EditError::new(e.to_string()));
            }
        }
    }

    fn keep(&self, span: &Span, out: &mut Vec<Span>) {
        if let Some(start) = self.map_orig(span.start) {
            let end = span.end.and_then(|e| self.map_orig(e));
            if span.end.is_none() || end.is_some() {
                out.push(Span {
                    kind: span.kind,
                    place: span.place,
                    start,
                    end,
                });
            }
        }
    }

    /// The output bar of an original anchor.
    fn out_bar(&self, a: Anchor) -> Option<usize> {
        match a {
            Anchor::Event(id) => self.out_index(self.score.event(id).at.bar),
            Anchor::Beat { bar, .. } => self.out_index(bar),
            Anchor::Before(_) => None,
        }
    }

    /// Whether a span from `a` to `b` lies over the written bars.
    fn crosses_written(&self, a: Anchor, b: Anchor) -> bool {
        let (start, end) = self.edge;
        match (self.out_bar(a), self.out_bar(b)) {
            (Some(x), Some(y)) => x < start && y >= end && end > start,
            _ => false,
        }
    }

    /// Whether the content writes this line.
    fn line_written(&self, line: Option<Line>) -> bool {
        match line {
            Some(Line::Notes(s, v) | Line::Dyn(s, v)) => {
                self.scope.whole || self.scope.parts.iter().any(|p| covers(*p, s, v))
            }
            Some(Line::Tempo) => self.scope.whole,
            None => false,
        }
    }
}

/// Where a voice's items are being copied, and what is in force.
struct Copy<'s> {
    frag: bool,
    index: usize,
    home: StaffId,
    number: u8,
    drop_ties: &'s HashSet<EventId>,
    clefs: &'s mut HashMap<StaffId, Option<Clef>>,
    techniques: &'s mut HashMap<(StaffId, u8), (Technique, bool)>,
}
