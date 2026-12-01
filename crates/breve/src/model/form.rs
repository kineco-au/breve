//! Repeats, endings, jumps and barlines on bar lines (section 5), and the
//! order of play they give.

use std::collections::HashSet;
use std::fmt;
use std::ops::{Range, RangeInclusive};

use super::{Bar, Score};

vocabulary!(
    /// A bar's closing barline, other than a repeat.
    Barline, "barline" {
        Double => "double",
        Dashed => "dashed",
        Final => "final",
    }
);

vocabulary!(
    /// A place a jump goes to, printed as its sign.
    JumpLabel, "label" {
        Segno => "segno",
        Coda => "coda",
    }
);

vocabulary!(
    /// Where play leaves after a jump: "To Coda", or "Fine".
    Exit, "exit" {
        Coda => "coda",
        Fine => "fine",
    }
);

vocabulary!(
    /// Where a jump goes: D.C. or D.S.
    JumpTarget, "jump target" {
        Start => "start",
        Segno => "segno",
    }
);

/// `goto=segno then=coda retake=yes` at the end of a bar.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Jump {
    pub target: JumpTarget,
    pub then: Option<Exit>,
    /// Repeats in the section jumped to are played again ("con rip.").
    pub retake: bool,
}

/// What a bar line says about the form, beyond key and meter.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct BarForm {
    pub repeat_start: bool,
    /// Plays of the repeat ending here: 2 for `repeat=end`, N for `repeats=N`.
    pub repeat_end: Option<u32>,
    /// The passes this bar is an ending for; empty if it is not one.
    pub passes: Vec<RangeInclusive<u32>>,
    pub barline: Option<Barline>,
    pub label: Option<JumpLabel>,
    pub exit: Option<Exit>,
    pub jump: Option<Jump>,
    pub rehearsal: Option<String>,
}

/// A repeated section: its body, then its endings if it has any.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Repeat {
    pub start: usize,
    /// Bars played on every pass.
    pub body: Range<usize>,
    /// Each ending's bars and passes, in order.
    pub endings: Vec<(Range<usize>, Vec<u32>)>,
    pub plays: u32,
}

impl Repeat {
    fn end(&self) -> usize {
        self.endings.last().map_or(self.body.end, |(r, _)| r.end)
    }
}

/// A form that cannot be played, at a bar index.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FormError {
    /// `repeat=start` inside a repeat not yet ended.
    NestedRepeat,
    /// `repeat=start` with no end.
    UnendedRepeat,
    /// Endings that do not cover passes 1 to N once each, end each but the
    /// last with a repeat, or stand apart from a repeat.
    Endings,
    /// `repeats=` on a repeat with endings.
    RepeatsWithEndings,
    /// A second `label=` of the same kind.
    DuplicateLabel(JumpLabel),
    /// A jump to a segno that is not before it.
    MissingLabel(JumpLabel),
    /// `then=` with no such exit between the jump's target and the jump.
    MissingExit(Exit),
    /// A repeat barline and `barline=` on one bar end.
    BarlineOnRepeatEnd,
}

impl fmt::Display for FormError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormError::NestedRepeat => {
                f.write_str("repeats do not nest: end the open repeat first, or use a jump")
            }
            FormError::UnendedRepeat => f.write_str("a repeat=start with no end"),
            FormError::Endings => f.write_str(
                "endings follow a repeat, cover passes 1 to N once each, and all but the last end the repeat",
            ),
            FormError::RepeatsWithEndings => {
                f.write_str("repeats= cannot count a repeat with endings: their passes do")
            }
            FormError::DuplicateLabel(l) => write!(f, "a second label={l}"),
            FormError::MissingLabel(l) => write!(f, "no label={l} before the jump"),
            FormError::MissingExit(Exit::Coda) => f.write_str(
                "then=coda needs exit=coda between the jump's target and the jump, and label=coda after it",
            ),
            FormError::MissingExit(e) => {
                write!(f, "then={e} needs exit={e} between the jump's target and the jump")
            }
            FormError::BarlineOnRepeatEnd => {
                f.write_str("a bar ending a repeat has the repeat barline, not barline=")
            }
        }
    }
}

/// The repeats of a score, or the first error with its bar index.
pub(crate) fn repeats(bars: &[Bar]) -> Result<Vec<Repeat>, (usize, FormError)> {
    let mut out = Vec::new();
    let mut open: Option<usize> = None;
    let mut from = 0;
    let mut i = 0;
    while i < bars.len() {
        let form = &bars[i].form;
        if form.repeat_end.is_some() && form.barline.is_some() {
            return Err((i, FormError::BarlineOnRepeatEnd));
        }
        if form.repeat_start {
            if open.is_some() {
                return Err((i, FormError::NestedRepeat));
            }
            open = Some(i);
        }
        if !form.passes.is_empty() {
            let start = open.take().unwrap_or(from);
            let (endings, end) = endings(bars, i)?;
            out.push(Repeat {
                start,
                body: start..i,
                plays: endings
                    .iter()
                    .flat_map(|(_, p)| p.iter().copied())
                    .max()
                    .unwrap_or(1),
                endings,
            });
            from = end;
            i = end;
            continue;
        }
        if let Some(plays) = form.repeat_end {
            let start = open.take().unwrap_or(from);
            out.push(Repeat {
                start,
                body: start..i + 1,
                endings: Vec::new(),
                plays,
            });
            from = i + 1;
        }
        i += 1;
    }
    match open {
        Some(start) => Err((start, FormError::UnendedRepeat)),
        None => Ok(out),
    }
}

/// The endings from bar `first` on, and the bar after the last.
type Endings = Vec<(Range<usize>, Vec<u32>)>;

fn endings(bars: &[Bar], first: usize) -> Result<(Endings, usize), (usize, FormError)> {
    let mut out = Vec::new();
    let mut j = first;
    loop {
        let passes = &bars[j].form.passes;
        let start = j;
        while j < bars.len() && bars[j].form.passes == *passes {
            let form = &bars[j].form;
            if form.repeat_start || (j > start && bars[j - 1].form.repeat_end.is_some()) {
                break;
            }
            j += 1;
            if form.repeat_end.is_some() {
                break;
            }
        }
        if j == start || bars[start..j].iter().any(|b| b.form.repeat_start) {
            return Err((start, FormError::NestedRepeat));
        }
        let numbers: Vec<u32> = passes.iter().flat_map(|r| r.clone()).collect();
        out.push((start..j, numbers));
        let last = &bars[j - 1].form;
        match last.repeat_end {
            Some(2) => {
                if j >= bars.len() || bars[j].form.passes.is_empty() {
                    return Err((j - 1, FormError::Endings));
                }
            }
            Some(_) => return Err((j - 1, FormError::RepeatsWithEndings)),
            None => break,
        }
    }
    let mut all: Vec<u32> = out.iter().flat_map(|(_, p)| p.iter().copied()).collect();
    let max = all.iter().copied().max().unwrap_or(0);
    all.sort_unstable();
    let complete = out.len() >= 2 && all == (1..=max).collect::<Vec<_>>();
    let last_has_max = out.last().is_some_and(|(_, p)| p.contains(&max));
    if !complete || !last_has_max {
        return Err((first, FormError::Endings));
    }
    Ok((out, j))
}

/// Labels, exits and jumps that cannot be followed, with their bar index.
pub(crate) fn check_jumps(bars: &[Bar]) -> Result<(), (usize, FormError)> {
    let find = |label: JumpLabel| bars.iter().position(|b| b.form.label == Some(label));
    for label in JumpLabel::ALL {
        let mut at = bars
            .iter()
            .enumerate()
            .filter(|(_, b)| b.form.label == Some(*label));
        at.next();
        if let Some((i, _)) = at.next() {
            return Err((i, FormError::DuplicateLabel(*label)));
        }
    }
    for (i, bar) in bars.iter().enumerate() {
        let Some(jump) = bar.form.jump else { continue };
        let target = match jump.target {
            JumpTarget::Start => 0,
            JumpTarget::Segno => match find(JumpLabel::Segno) {
                Some(s) if s <= i => s,
                _ => return Err((i, FormError::MissingLabel(JumpLabel::Segno))),
            },
        };
        if let Some(exit) = jump.then {
            let has_exit = bars[target..=i].iter().any(|b| b.form.exit == Some(exit));
            let coda_after = exit != Exit::Coda || find(JumpLabel::Coda).is_some_and(|c| c > i);
            if !has_exit || !coda_after {
                return Err((i, FormError::MissingExit(exit)));
            }
        }
    }
    Ok(())
}

/// Bar indexes in the order they sound. A form that does not check plays
/// straight through.
pub(crate) fn play_order(score: &Score) -> Vec<usize> {
    let mut out = Vec::new();
    for range in score.movement_ranges() {
        let bars = &score.bars()[range.clone()];
        let order = match (repeats(bars), check_jumps(bars)) {
            (Ok(repeats), Ok(())) => Player {
                bars,
                repeats,
                out: Vec::new(),
                taken: HashSet::new(),
                after: None,
            }
            .play(),
            _ => (0..bars.len()).collect(),
        };
        out.extend(order.into_iter().map(|i| i + range.start));
    }
    out
}

/// Every movement's repeats, by bar index in the score.
pub(crate) fn score_repeats(score: &Score) -> Result<Vec<Repeat>, (usize, FormError)> {
    let mut out = Vec::new();
    for range in score.movement_ranges() {
        let at = range.start;
        let shift = |r: &Range<usize>| r.start + at..r.end + at;
        for r in repeats(&score.bars()[range]).map_err(|(i, e)| (i + at, e))? {
            out.push(Repeat {
                start: r.start + at,
                body: shift(&r.body),
                endings: r
                    .endings
                    .iter()
                    .map(|(e, passes)| (shift(e), passes.clone()))
                    .collect(),
                plays: r.plays,
            });
        }
    }
    Ok(out)
}

/// Every movement's jumps checked within it.
pub(crate) fn score_jumps(score: &Score) -> Result<(), (usize, FormError)> {
    for range in score.movement_ranges() {
        let at = range.start;
        check_jumps(&score.bars()[range]).map_err(|(i, e)| (i + at, e))?;
    }
    Ok(())
}

enum Next {
    On,
    Goto(usize),
    Stop,
}

struct Player<'a> {
    bars: &'a [Bar],
    repeats: Vec<Repeat>,
    out: Vec<usize>,
    taken: HashSet<usize>,
    /// The jump being followed: where it leaves, and whether it retakes repeats.
    after: Option<(Option<Exit>, bool)>,
}

impl Player<'_> {
    fn play(mut self) -> Vec<usize> {
        let mut i = 0;
        while i < self.bars.len() {
            let repeat = self
                .repeats
                .iter()
                .find(|r| r.start <= i && i < r.end())
                .cloned();
            let next = match repeat {
                Some(r) => {
                    let skip = matches!(self.after, Some((_, false)));
                    let passes: Vec<u32> = if skip || i > r.start {
                        vec![r.plays]
                    } else {
                        (1..=r.plays).collect()
                    };
                    match self.repeat(&r, i, &passes) {
                        Next::On => {
                            i = r.end();
                            continue;
                        }
                        other => other,
                    }
                }
                None => self.bar(i, true),
            };
            match next {
                Next::On => i += 1,
                Next::Goto(to) => i = to,
                Next::Stop => break,
            }
        }
        self.out
    }

    /// Plays a repeat's passes, each through its ending; the first starts at
    /// bar `from`, where play entered the repeat.
    fn repeat(&mut self, r: &Repeat, from: usize, passes: &[u32]) -> Next {
        for (k, &pass) in passes.iter().enumerate() {
            let start = if k == 0 { from } else { r.start };
            let ending = r
                .endings
                .iter()
                .find(|(_, p)| p.contains(&pass))
                .map_or(0..0, |(range, _)| range.clone());
            let bars = (start..r.body.end).chain(start.max(ending.start)..ending.end);
            for i in bars {
                match self.bar(i, k + 1 == passes.len()) {
                    Next::On => {}
                    other => return other,
                }
            }
        }
        Next::On
    }

    /// Plays one bar; `last_pass` lets its jump be taken.
    fn bar(&mut self, i: usize, last_pass: bool) -> Next {
        self.out.push(i);
        let form = &self.bars[i].form;
        if let Some((Some(exit), _)) = self.after
            && form.exit == Some(exit)
        {
            return match exit {
                Exit::Fine => Next::Stop,
                Exit::Coda => {
                    let coda = self
                        .bars
                        .iter()
                        .position(|b| b.form.label == Some(JumpLabel::Coda))
                        .expect("checked");
                    self.after = None;
                    Next::Goto(coda)
                }
            };
        }
        if let Some(jump) = form.jump
            && last_pass
            && self.taken.insert(i)
        {
            self.after = Some((jump.then, jump.retake));
            let to = match jump.target {
                JumpTarget::Start => 0,
                JumpTarget::Segno => self
                    .bars
                    .iter()
                    .position(|b| b.form.label == Some(JumpLabel::Segno))
                    .expect("checked"),
            };
            return Next::Goto(to);
        }
        Next::On
    }
}
