//! The second pass: syntax lines into a [`Score`], in document order.

use std::collections::HashMap;

use super::syntax::{
    DurSyntax, DynItem, EventSyntax, EventSyntaxKind, Group, Item, ItemKind, Label, Line, NoteKey,
    ParsedLine, TempoEntry, span_key,
};
use super::{ErrorKind, ParseError};
use crate::model::{
    Anchor, BarForm, BeatScope, BuildError, ChordItem, Clef, Connector, Duration, Dynamic, EventId,
    EventKind, EventSpec, Fraction, Header, Hit, Key, Lyric, Mark, Marker, Meter, Place, Placement,
    Score, ScoreBuilder, Sound, SpanKind, SpanLine, SpanRef, StaffId, Technique, Text,
};
use crate::spell::{BarContext, SpellKind, spell};
use crate::validate::{BeatLine, Problem, Site};

/// The score, built as far as the errors allowed, and where its parts came from.
pub(crate) struct Built {
    pub score: Option<Score>,
    pub errors: Vec<ParseError>,
    pub source: Source,
}

pub(crate) fn build(lines: &[ParsedLine]) -> Built {
    let mut b = Build::default();
    b.header(lines);
    let header_ok = b.errors.is_empty();
    if header_ok {
        b.bars(lines);
    }
    b.unstarted_spans();
    let last = lines.last().map_or(1, |l| l.line);
    let score = if header_ok {
        b.builder
            .build()
            .map_err(|e| b.errors.push(error(last, 1, ErrorKind::Build(e))))
            .ok()
    } else {
        None
    };
    Built {
        score,
        errors: b.errors,
        source: b.source,
    }
}

/// Line and column of each part of the model, to place validation problems.
#[derive(Default)]
pub(crate) struct Source {
    bars: Vec<usize>,
    voices: HashMap<(usize, StaffId, u8), (usize, usize)>,
    events: Vec<(usize, usize)>,
    beats: HashMap<(usize, BeatLine, Fraction), (usize, usize)>,
    spans: HashMap<(usize, bool), (usize, usize)>,
}

impl Source {
    pub(crate) fn locate(&self, score: &Score, problem: Problem) -> ParseError {
        let bar_line = |bar: usize| (self.bars.get(bar).copied().unwrap_or(1), 1);
        let (line, col) = match problem.site {
            Site::Bar(bar) => Some(bar_line(bar)),
            Site::Voice { bar, staff, voice } => self.voices.get(&(bar, staff, voice)).copied(),
            Site::Event(id) => self.events.get(id.index()).copied(),
            Site::Beat { bar, line, offset } => self.beats.get(&(bar, line, offset)).copied(),
            Site::Span { index, end } => self.spans.get(&(index, end)).copied(),
        }
        .unwrap_or_else(|| bar_line(problem.bar(score)));
        error(line, col, ErrorKind::Invalid(Box::new(problem)))
    }
}

#[derive(Default)]
struct VoiceState {
    last: Option<EventId>,
    /// Opened on a note line, waiting for the event they start at.
    pending: Vec<(SpanKind, Option<Placement>, usize, usize)>,
    open: Vec<(&'static str, SpanRef)>,
}

#[derive(Default)]
struct Build {
    builder: ScoreBuilder,
    errors: Vec<ParseError>,
    key: Option<Key>,
    meter: Option<Meter>,
    bar: Option<usize>,
    lines_in_bar: Vec<String>,
    voices: HashMap<(StaffId, u8), VoiceState>,
    dyn_open: HashMap<(StaffId, u8), Vec<(&'static str, SpanRef)>>,
    tempo_open: Vec<(&'static str, SpanRef)>,
    source: Source,
    /// A full score, with a header: `...` and a leading `~` are errors.
    full: bool,
    /// Each staff's clef in force, as changes are read; a change repeating it is dropped.
    clefs: HashMap<StaffId, Option<Clef>>,
    /// Each voice's technique and mute in force, likewise.
    techniques: HashMap<(StaffId, u8), Technique>,
    mutes: HashMap<(StaffId, u8), bool>,
    /// The bar index each movement starts at, and the last movement's number.
    movement_starts: Vec<usize>,
    movement: Option<u32>,
    /// A `movement` line read, its first bar not yet.
    awaiting_bar: bool,
}

/// A sticky duration: a written value, or a length spelled at each event.
#[derive(Clone, Copy)]
enum Sticky {
    Written(Duration),
    Length(Fraction),
}

/// Where in a line an error is, for the duration of one line.
struct LineCtx {
    line: usize,
    staff: StaffId,
    voice: u8,
    sticky: Option<Sticky>,
    /// Where the next event starts in its bar, and the tuplet factor in force.
    onset: Fraction,
    factor: Fraction,
    dynamic: Option<(Dynamic, usize)>,
    /// `...f`, for the voice's first event.
    reminder: Option<Dynamic>,
    texts: Vec<(Text, usize)>,
    /// The column of a leading `~`, waiting for its event.
    tie_in: Option<usize>,
    /// The column of a technique or mute change, waiting for its event.
    pending_change: Option<usize>,
    /// Whether the line has had an event, for `<breath>` and `<caesura>`.
    had_event: bool,
    /// The staff the voice's events are drawn on now (`<staff=…>`).
    staff_now: StaffId,
    /// Tuplets (`true`) and grace groups open in the builder, to close on an error.
    open_groups: Vec<bool>,
}

fn error(line: usize, column: usize, kind: ErrorKind) -> ParseError {
    ParseError::new(line, column, kind)
}

fn is_header(line: &Line) -> bool {
    matches!(
        line,
        Line::Version(_)
            | Line::Title(_)
            | Line::Composer(_)
            | Line::Instrument { .. }
            | Line::Perc { .. }
            | Line::Group { .. }
            | Line::Ext { .. }
    )
}

impl Build {
    fn fail(&mut self, line: usize, column: usize, kind: ErrorKind) {
        self.errors.push(error(line, column, kind));
    }

    /// Header lines before the first bar; instruments from them, or inferred.
    fn header(&mut self, lines: &[ParsedLine]) {
        let first_bar = lines
            .iter()
            .position(|l| matches!(l.content, Line::Bar { .. } | Line::Movement { .. }))
            .unwrap_or(lines.len());
        let mut header: Option<Header> = None;
        let mut groups = Vec::new();
        let mut shorts = Vec::new();
        let mut exts = Vec::new();
        let mut percs = Vec::new();
        for l in &lines[..first_bar] {
            match &l.content {
                Line::Version(v) => {
                    header = Some(Header {
                        version: v.clone(),
                        title: None,
                        composer: None,
                        extensions: Vec::new(),
                    })
                }
                content if is_header(content) => {
                    let Some(h) = header.as_mut() else {
                        self.fail(l.line, 1, ErrorKind::HeaderWithoutVersion);
                        continue;
                    };
                    match content {
                        Line::Title(t) => h.title = Some(t.clone()),
                        Line::Composer(c) => h.composer = Some(c.clone()),
                        Line::Instrument {
                            short,
                            name,
                            abbr,
                            staves,
                            sounds,
                        } => {
                            shorts.push(short.clone());
                            let Some(name) = name else {
                                self.fail(l.line, 1, ErrorKind::MissingName(short.clone()));
                                continue;
                            };
                            let staves: Vec<_> =
                                staves.iter().map(|(p, c)| (p.as_deref(), *c)).collect();
                            let built = self
                                .builder
                                .instrument(short, Some(name), &staves)
                                .and_then(|_| match sounds {
                                    Some(by) => self.builder.sounds(short, *by),
                                    None => Ok(()),
                                })
                                .and_then(|_| match abbr {
                                    Some(a) => self.builder.abbr(short, a),
                                    None => Ok(()),
                                });
                            if let Err(e) = built {
                                self.fail(l.line, 1, ErrorKind::Build(e));
                            }
                        }
                        Line::Group { level, names } => groups.push((l.line, *level, names)),
                        Line::Perc { staff, sounds } => percs.push((l.line, staff, sounds)),
                        Line::Ext { ext, cols } => {
                            if h.extension(&ext.namespace, &ext.key).is_some() {
                                self.fail(
                                    l.line,
                                    1,
                                    ErrorKind::ExtensionRepeated(format!(
                                        "ext {} {}",
                                        ext.namespace, ext.key
                                    )),
                                );
                            } else {
                                h.extensions.push(ext.clone());
                                exts.push((l.line, ext, cols));
                            }
                        }
                        _ => unreachable!(),
                    }
                }
                _ => self.fail(l.line, 1, ErrorKind::ContentBeforeBar),
            }
        }
        for (line, ext, cols) in exts {
            if let Err((arg, kind)) = crate::midi::check_extension(ext, &shorts) {
                let col = arg.and_then(|i| cols.get(i).copied()).unwrap_or(1);
                self.fail(line, col, kind);
            }
        }
        let mut perc_staves = Vec::new();
        for (line, label, sounds) in percs {
            let Some(staff) = self.builder.staff(label) else {
                self.fail(
                    line,
                    6,
                    ErrorKind::UnknownStaff {
                        label: label.clone(),
                        declared: self.builder.staff_labels(),
                    },
                );
                continue;
            };
            if perc_staves.contains(&staff) {
                self.fail(line, 1, ErrorKind::DuplicateLine(format!("perc {label}")));
                continue;
            }
            perc_staves.push(staff);
            for (place, sound, col) in sounds {
                if let Err(e) = self.builder.add_sound(staff, *place, *sound) {
                    self.fail(line, *col, ErrorKind::Build(e));
                }
            }
        }
        groups.sort_by_key(|(_, level, _)| *level);
        for (line, level, names) in groups {
            let shorts: Vec<&str> = names.iter().map(|(n, _)| n.as_str()).collect();
            if let Err(e) = self.builder.group(level, &shorts) {
                let col = match &e {
                    BuildError::UnknownInstrument(n) => {
                        names.iter().find(|(m, _)| m == n).map_or(1, |(_, c)| *c)
                    }
                    _ => names[0].1,
                };
                self.fail(line, col, ErrorKind::Build(e));
            }
        }
        for l in &lines[first_bar..] {
            if is_header(&l.content) {
                self.fail(l.line, 1, ErrorKind::HeaderAfterBar);
            }
        }
        match header {
            Some(h) => {
                self.builder.header(h);
                self.full = true;
            }
            None => self.infer_instruments(lines),
        }
    }

    /// A fragment's instruments, in order of first appearance.
    fn infer_instruments(&mut self, lines: &[ParsedLine]) {
        let mut found: Vec<(String, Vec<Option<String>>, usize, usize)> = Vec::new();
        for l in lines {
            let label = match &l.content {
                Line::Notes { label, .. } | Line::Dyn { label, .. } => label,
                _ => continue,
            };
            let (short, part) = match label.staff.split_once('.') {
                Some((s, p)) => (s.to_owned(), Some(p.to_owned())),
                None => (label.staff.clone(), None),
            };
            match found.iter_mut().find(|(s, ..)| *s == short) {
                Some((_, parts, ..)) => {
                    if parts.iter().any(Option::is_some) != part.is_some() {
                        self.fail(l.line, label.col, ErrorKind::MixedStaves(short));
                    } else if !parts.contains(&part) {
                        parts.push(part);
                    }
                }
                None => found.push((short, vec![part], l.line, label.col)),
            }
        }
        for (short, parts, line, col) in found {
            let staves: Vec<_> = parts.iter().map(|p| (p.as_deref(), None)).collect();
            if let Err(e) = self.builder.instrument(&short, None, &staves) {
                self.fail(line, col, ErrorKind::Build(e));
            }
        }
    }

    fn bars(&mut self, lines: &[ParsedLine]) {
        for l in lines {
            let result = match &l.content {
                Line::Bar {
                    number,
                    key,
                    meter,
                    len,
                    form,
                } => {
                    self.awaiting_bar = false;
                    if let Err(e) = self.bar(l.line, *number, *key, *meter, *len, form) {
                        self.errors.push(e);
                        return;
                    }
                    Ok(())
                }
                Line::Movement { number, title } => {
                    self.movement(l.line, *number, title.as_deref())
                }
                _ if self.awaiting_bar => Err(error(l.line, 1, ErrorKind::ContentBeforeBar)),
                _ if self.bar.is_none() => Ok(()),
                Line::Notes { label, items } => self.notes(l.line, label, items),
                Line::Dyn { label, groups } => self.dyn_line(l.line, label, groups),
                Line::Lyrics {
                    label,
                    verse,
                    syllables,
                } => self.lyrics(l.line, label, *verse, syllables),
                Line::Tempo(groups) => self.tempo(l.line, groups),
                Line::Chords(groups) => self.chords(l.line, groups),
                _ => Ok(()),
            };
            if let Err(e) = result {
                self.errors.push(e);
            }
        }
    }

    /// A `movement` line: numbered in order in a full score, once in a
    /// fragment. Key and meter must be stated again on its first bar.
    fn movement(
        &mut self,
        line: usize,
        number: u32,
        title: Option<&str>,
    ) -> Result<(), ParseError> {
        match self.movement {
            Some(_) if !self.full => {
                return Err(error(line, 1, ErrorKind::MovementInFragment));
            }
            previous if self.full => {
                let expected = previous.map_or(1, |p| p + 1);
                if number != expected {
                    return Err(error(
                        line,
                        10,
                        ErrorKind::MovementOrder {
                            expected,
                            found: number,
                        },
                    ));
                }
            }
            _ => {}
        }
        self.builder
            .movement(number, title)
            .map_err(|e| error(line, 1, ErrorKind::Build(e)))?;
        self.movement = Some(number);
        self.movement_starts.push(self.source.bars.len());
        self.awaiting_bar = true;
        self.bar = None;
        self.key = None;
        self.meter = None;
        Ok(())
    }

    fn bar(
        &mut self,
        line: usize,
        number: u32,
        key: Option<Key>,
        meter: Option<Meter>,
        len: Option<Fraction>,
        form: &BarForm,
    ) -> Result<(), ParseError> {
        let key = key
            .or(self.key)
            .ok_or(error(line, 1, ErrorKind::MissingKey))?;
        let meter = meter
            .or(self.meter)
            .ok_or(error(line, 1, ErrorKind::MissingMeter))?;
        self.key = Some(key);
        self.meter = Some(meter);
        let index = self
            .builder
            .bar(number, key, meter, len)
            .and_then(|index| self.builder.form(form.clone()).map(|_| index))
            .map_err(|e| error(line, 1, ErrorKind::Build(e)))?;
        self.bar = Some(index);
        self.source.bars.push(line);
        self.lines_in_bar.clear();
        Ok(())
    }

    /// Gives a verse's syllables to the voice's notes in order.
    fn lyrics(
        &mut self,
        line: usize,
        label: &Label,
        verse: u8,
        syllables: &[(Lyric, usize)],
    ) -> Result<(), ParseError> {
        self.once(
            line,
            label.col,
            format!("{} v{} lyrics {verse}", label.staff, label.voice),
        )?;
        let staff = self.staff(line, label)?;
        let bar = self.bar.expect("inside a bar");
        let events = self
            .builder
            .syllable_events(bar, staff, label.voice)
            .ok_or_else(|| error(line, label.col, ErrorKind::LyricsWithoutNotes))?;
        if events.len() != syllables.len() {
            let col = syllables.get(events.len()).map_or(label.col, |(_, c)| *c);
            return Err(error(
                line,
                col,
                ErrorKind::LyricCount {
                    verse,
                    syllables: syllables.len(),
                    notes: events.len(),
                },
            ));
        }
        for (id, (lyric, col)) in events.iter().zip(syllables) {
            self.builder
                .lyric(*id, verse, lyric.clone())
                .map_err(|e| error(line, *col, ErrorKind::Build(e)))?;
        }
        Ok(())
    }

    fn once(&mut self, line: usize, col: usize, name: String) -> Result<(), ParseError> {
        if self.lines_in_bar.contains(&name) {
            return Err(error(line, col, ErrorKind::DuplicateLine(name)));
        }
        self.lines_in_bar.push(name);
        Ok(())
    }

    fn staff(&self, line: usize, label: &Label) -> Result<StaffId, ParseError> {
        self.builder.staff(&label.staff).ok_or_else(|| {
            error(
                line,
                label.col,
                ErrorKind::UnknownStaff {
                    label: label.staff.clone(),
                    declared: self.builder.staff_labels(),
                },
            )
        })
    }

    /// `(beat − 1) × beat length`, in whole notes.
    fn offset(&self, beat: Fraction) -> Fraction {
        let meter = self.meter.expect("offsets are only taken inside a bar");
        (beat - Fraction::ONE) * meter.beat_length()
    }

    fn notes(&mut self, line: usize, label: &Label, items: &[Item]) -> Result<(), ParseError> {
        self.once(line, label.col, format!("{} v{}", label.staff, label.voice))?;
        let staff = self.staff(line, label)?;
        self.builder
            .voice(staff, label.voice)
            .map_err(|e| error(line, label.col, ErrorKind::Build(e)))?;
        let bar = self.bar.expect("inside a bar");
        self.source
            .voices
            .insert((bar, staff, label.voice), (line, label.col));
        let mut ctx = LineCtx {
            line,
            staff,
            voice: label.voice,
            sticky: None,
            onset: Fraction::ZERO,
            factor: Fraction::ONE,
            dynamic: None,
            reminder: None,
            texts: Vec::new(),
            tie_in: None,
            pending_change: None,
            had_event: false,
            staff_now: staff,
            open_groups: Vec::new(),
        };
        let result = self.items(&mut ctx, items).and_then(|()| {
            let stranded = ctx
                .dynamic
                .map(|(_, col)| col)
                .or(ctx.texts.first().map(|(_, col)| *col))
                .or(ctx.tie_in)
                .or(ctx.pending_change);
            match stranded {
                Some(col) => Err(error(line, col, ErrorKind::NothingToStart)),
                None => Ok(()),
            }
        });
        if result.is_err() {
            for is_tuplet in ctx.open_groups.into_iter().rev() {
                let _ = if is_tuplet {
                    self.builder.end_tuplet()
                } else {
                    self.builder.end_grace()
                };
            }
        }
        result
    }

    fn items(&mut self, ctx: &mut LineCtx, items: &[Item]) -> Result<(), ParseError> {
        for item in items {
            let (line, col) = (ctx.line, item.col);
            let at = move |e: BuildError| error(line, col, ErrorKind::Build(e));
            match &item.kind {
                ItemKind::Event(e) => {
                    self.event(ctx, e)?;
                }
                ItemKind::Dynamic(d) => {
                    if ctx.dynamic.is_some() {
                        return Err(error(
                            ctx.line,
                            item.col,
                            ErrorKind::Expected {
                                expected: "an event between two dynamics",
                                found: d.name().to_owned(),
                            },
                        ));
                    }
                    ctx.dynamic = Some((*d, item.col));
                }
                ItemKind::Text(t) => ctx.texts.push((t.clone(), item.col)),
                ItemKind::Open(kind, place) => self
                    .voices
                    .entry((ctx.staff, ctx.voice))
                    .or_default()
                    .pending
                    .push((*kind, *place, ctx.line, item.col)),
                ItemKind::Reminder(d) => {
                    self.continuation(line, col)?;
                    let state = self.voices.entry((ctx.staff, ctx.voice)).or_default();
                    if state.last.is_some() || ctx.reminder.is_some() {
                        return Err(error(line, col, ErrorKind::ContinuedNotFirst));
                    }
                    ctx.reminder = Some(*d);
                }
                ItemKind::Continued(kind, place) => {
                    self.continuation(line, col)?;
                    let state = self.voices.entry((ctx.staff, ctx.voice)).or_default();
                    if state.last.is_some() {
                        return Err(error(line, col, ErrorKind::ContinuedNotFirst));
                    }
                    let anchor = Anchor::Before(SpanLine::Notes {
                        staff: ctx.staff,
                        voice: ctx.voice,
                    });
                    let span = self.builder.open_span(*kind, anchor).map_err(at)?;
                    if let Some(place) = place {
                        self.builder.place_span(span, *place).map_err(at)?;
                    }
                    self.source.spans.insert((span.index(), false), (line, col));
                    self.voices
                        .entry((ctx.staff, ctx.voice))
                        .or_default()
                        .open
                        .push((span_key(*kind), span));
                }
                ItemKind::Marker(Marker::Clef(clef)) => {
                    if ctx.voice != 1 {
                        return Err(error(ctx.line, col, ErrorKind::ClefNotInVoice1));
                    }
                    let header = self.builder.staff_clef(ctx.staff);
                    let in_force = self.clefs.entry(ctx.staff).or_insert(header);
                    if *in_force != Some(*clef) {
                        *in_force = Some(*clef);
                        self.builder.marker(Marker::Clef(*clef)).map_err(at)?;
                    }
                }
                ItemKind::Marker(m @ Marker::Technique(t)) => {
                    ctx.pending_change = Some(col);
                    let key = (ctx.staff, ctx.voice);
                    if self.techniques.insert(key, *t) != Some(*t) {
                        self.builder.marker(*m).map_err(at)?;
                    }
                }
                ItemKind::Marker(m @ Marker::Mute(on)) => {
                    ctx.pending_change = Some(col);
                    let key = (ctx.staff, ctx.voice);
                    if self.mutes.insert(key, *on) != Some(*on) {
                        self.builder.marker(*m).map_err(at)?;
                    }
                }
                ItemKind::Marker(m @ (Marker::Breath | Marker::Caesura)) => {
                    if !ctx.had_event {
                        return Err(error(ctx.line, col, ErrorKind::NothingBefore));
                    }
                    self.builder.marker(*m).map_err(at)?;
                }
                ItemKind::Marker(Marker::Staff(_)) => unreachable!("parsed as a staff change"),
                ItemKind::StaffChange(label) => {
                    let target = self.builder.staff(label).ok_or_else(|| {
                        error(
                            ctx.line,
                            col,
                            ErrorKind::UnknownStaff {
                                label: label.clone(),
                                declared: self.builder.staff_labels(),
                            },
                        )
                    })?;
                    if self.builder.instrument_of(target) != self.builder.instrument_of(ctx.staff) {
                        return Err(error(
                            ctx.line,
                            col,
                            ErrorKind::StaffOfAnotherInstrument(label.clone()),
                        ));
                    }
                    if target != ctx.staff_now {
                        ctx.staff_now = target;
                        self.builder.marker(Marker::Staff(target)).map_err(at)?;
                    }
                }
                ItemKind::Sound(place, sound) => {
                    let first = !ctx.had_event
                        && ctx.voice == 1
                        && self
                            .voices
                            .get(&(ctx.staff, 1))
                            .is_none_or(|s| s.last.is_none());
                    if self.full || !first {
                        return Err(error(line, col, ErrorKind::SoundNotAtStart));
                    }
                    if self.builder.sound(ctx.staff, *place) != Some(*sound) {
                        self.builder
                            .add_sound(ctx.staff, *place, *sound)
                            .map_err(at)?;
                    }
                }
                ItemKind::TieIn => {
                    self.continuation(line, col)?;
                    ctx.tie_in = Some(col);
                }
                ItemKind::Close(kind) => {
                    let key = span_key(*kind);
                    let state = self.voices.entry((ctx.staff, ctx.voice)).or_default();
                    let found = state.open.iter().rposition(|(k, _)| *k == key);
                    let (Some(i), Some(last)) = (found, state.last) else {
                        return Err(error(ctx.line, item.col, ErrorKind::SpanNotOpen(key)));
                    };
                    let (_, span) = state.open.remove(i);
                    self.builder
                        .close_span(span, Anchor::Event(last))
                        .map_err(at)?;
                    self.source.spans.insert((span.index(), true), (line, col));
                }
                ItemKind::Tuplet {
                    actual,
                    normal,
                    items,
                    tremolo,
                } => {
                    match tremolo {
                        Some(t) => self.builder.start_tremolo(*t).map_err(at)?,
                        None => self.builder.start_tuplet(*actual, *normal).map_err(at)?,
                    }
                    ctx.open_groups.push(true);
                    let factor = Fraction::new((*normal).into(), (*actual).into());
                    ctx.factor = ctx.factor * factor;
                    self.items(ctx, items)?;
                    ctx.factor = ctx.factor / factor;
                    ctx.open_groups.pop();
                    self.builder.end_tuplet().map_err(at)?;
                }
                ItemKind::Grace { events, slashed } => {
                    self.builder.start_grace(*slashed).map_err(at)?;
                    ctx.open_groups.push(false);
                    let line_sticky = ctx.sticky.take();
                    for e in events {
                        self.event(ctx, e)?;
                    }
                    ctx.sticky = line_sticky;
                    ctx.open_groups.pop();
                    self.builder.end_grace().map_err(at)?;
                }
            }
        }
        Ok(())
    }

    /// Adds an event, or the tied pieces a length is spelled into (section 17).
    fn event(&mut self, ctx: &mut LineCtx, e: &EventSyntax) -> Result<(), ParseError> {
        let written = match &e.kind {
            EventSyntaxKind::Note(_, d)
            | EventSyntaxKind::Chord(_, d)
            | EventSyntaxKind::Rest(d) => *d,
            EventSyntaxKind::Spacer(d) => d.map(DurSyntax::Written),
            EventSyntaxKind::BarRest => None,
        };
        let spell_kind = match e.kind {
            EventSyntaxKind::Note(..) | EventSyntaxKind::Chord(..) => SpellKind::Note,
            _ => SpellKind::Rest,
        };
        let durations: Vec<Option<Duration>> = if matches!(e.kind, EventSyntaxKind::BarRest) {
            vec![None]
        } else {
            let (sticky, col) = match written {
                Some(DurSyntax::Written(d)) => (Sticky::Written(d), e.col),
                Some(DurSyntax::Length(l, col)) => (Sticky::Length(l), col),
                None => (
                    ctx.sticky
                        .ok_or(error(ctx.line, e.col, ErrorKind::MissingDuration))?,
                    e.col,
                ),
            };
            ctx.sticky = Some(sticky);
            match sticky {
                Sticky::Written(d) => vec![Some(d)],
                Sticky::Length(length) => {
                    if !ctx.open_groups.is_empty() {
                        return Err(error(ctx.line, col, ErrorKind::ShorthandInGroup));
                    }
                    let index = self.bar.expect("inside a bar");
                    let bar = self.builder.current_bar().expect("inside a bar");
                    let first = index == 0 || self.movement_starts.contains(&index);
                    let context = BarContext::of(bar, first);
                    spell(&context, ctx.onset, length, spell_kind)
                        .map_err(|err| error(ctx.line, col, ErrorKind::Spell(err)))?
                        .into_iter()
                        .map(Some)
                        .collect()
                }
            }
        };
        let hits = match &e.kind {
            EventSyntaxKind::Note(k, _) => self.hits(ctx, std::slice::from_ref(k))?,
            EventSyntaxKind::Chord(ks, _) => self.hits(ctx, ks)?,
            _ => None,
        };
        let last = durations.len() - 1;
        for (i, duration) in durations.into_iter().enumerate() {
            let kind = match (&e.kind, duration) {
                (EventSyntaxKind::Note(..) | EventSyntaxKind::Chord(..), Some(d))
                    if hits.is_some() =>
                {
                    EventKind::Hit {
                        hits: hits.clone().unwrap_or_default(),
                        duration: d,
                    }
                }
                (EventSyntaxKind::Note(key, _), Some(d)) => EventKind::Note {
                    pitch: key.pitch,
                    duration: d,
                },
                (EventSyntaxKind::Chord(keys, _), Some(d)) => EventKind::Chord {
                    pitches: keys.iter().map(|k| k.pitch).collect(),
                    duration: d,
                },
                (EventSyntaxKind::Rest(_), Some(d)) => EventKind::Rest(d),
                (EventSyntaxKind::Spacer(_), Some(d)) => EventKind::Spacer(d),
                _ => EventKind::BarRest,
            };
            let length = match duration {
                Some(d) => d.length() * ctx.factor,
                None => self.builder.current_bar().expect("inside a bar").length(),
            };
            let sounding = kind.is_sounding();
            let mut spec = EventSpec::new(kind);
            for &mark in &e.marks {
                if (mark == Mark::Ferm) == (i == last) || last == 0 {
                    spec = spec.mark(mark);
                }
            }
            if i < last && sounding {
                spec = spec.connector(Connector::Tie);
            } else if let (true, Some(c)) = (i == last, e.connector) {
                spec = spec.connector(c);
            }
            if i == 0 {
                spec = self.starts(ctx, spec)?;
            }
            let at = |err: BuildError| error(ctx.line, e.col, ErrorKind::Build(err));
            let id = self.builder.event(spec).map_err(at)?;
            ctx.had_event = true;
            ctx.pending_change = None;
            self.source.events.push((ctx.line, e.col));
            if !ctx.open_groups.contains(&false) {
                ctx.onset = ctx.onset + length;
            }
            let state = self.voices.entry((ctx.staff, ctx.voice)).or_default();
            state.last = Some(id);
            for (kind, place, line, col) in std::mem::take(&mut state.pending) {
                let at = |err| error(line, col, ErrorKind::Build(err));
                let span = self
                    .builder
                    .open_span(kind, Anchor::Event(id))
                    .map_err(at)?;
                if let Some(place) = place {
                    self.builder.place_span(span, place).map_err(at)?;
                }
                self.source.spans.insert((span.index(), false), (line, col));
                self.voices
                    .entry((ctx.staff, ctx.voice))
                    .or_default()
                    .open
                    .push((span_key(kind), span));
            }
        }
        Ok(())
    }

    /// On a percussion staff, a note's keys as hits, each checked for its
    /// sound; elsewhere `None`, refusing what only percussion has.
    fn hits(&self, ctx: &LineCtx, keys: &[NoteKey]) -> Result<Option<Vec<Hit>>, ParseError> {
        let staff = ctx.staff_now;
        if self.builder.percussion_clef(staff).is_none() {
            if let Some(k) = keys.iter().find(|k| k.is_percussion()) {
                let what = match k.head {
                    Some(h) => format!("{}{}{h}", k.pitch.step().letter(), k.pitch.octave()),
                    None if k.open => "!open".to_owned(),
                    None => "!ghost".to_owned(),
                };
                return Err(error(ctx.line, k.col, ErrorKind::PercussionOnly(what)));
            }
            return Ok(None);
        }
        let mut hits = Vec::new();
        for k in keys {
            let p = k.pitch;
            if let Some(acc) = p.accidental() {
                let head = if acc == crate::model::Accidental::DoubleSharp {
                    "x".to_owned()
                } else {
                    k.head.map(|h| h.name().to_owned()).unwrap_or_default()
                };
                return Err(error(
                    ctx.line,
                    k.col,
                    ErrorKind::PercussionAccidental {
                        found: p.to_string(),
                        write: format!("{}{}{head}", p.step().letter(), p.octave()),
                    },
                ));
            }
            let place = Place::new(p.step(), p.octave(), k.head);
            let Some(sound) = self.builder.sound(staff, place) else {
                return Err(error(
                    ctx.line,
                    k.col,
                    ErrorKind::NoSound {
                        place: place.to_string(),
                        valid: self
                            .builder
                            .sounding_places(staff)
                            .iter()
                            .map(Place::to_string)
                            .collect(),
                    },
                ));
            };
            if k.open && sound != Sound::ClosedHiHat {
                return Err(error(
                    ctx.line,
                    k.col,
                    ErrorKind::OpenOffHiHat(place.to_string()),
                ));
            }
            hits.push(Hit {
                place,
                open: k.open,
                ghost: k.ghost,
            });
        }
        Ok(Some(hits))
    }

    /// What starts at an event: the dynamic, texts and leading `~` before it.
    fn starts(&self, ctx: &mut LineCtx, mut spec: EventSpec) -> Result<EventSpec, ParseError> {
        if let Some((d, _)) = ctx.dynamic.take() {
            spec = spec.dynamic(d);
        }
        if let Some(d) = ctx.reminder.take() {
            spec = spec.reminder(d);
        }
        for (t, _) in ctx.texts.drain(..) {
            spec = spec.text(t);
        }
        if let Some(col) = ctx.tie_in.take() {
            if self
                .voices
                .get(&(ctx.staff, ctx.voice))
                .and_then(|v| v.last)
                .is_some()
            {
                return Err(error(ctx.line, col, ErrorKind::ContinuedNotFirst));
            }
            spec = spec.tied_in();
        }
        Ok(spec)
    }

    fn dyn_line(
        &mut self,
        line: usize,
        label: &Label,
        groups: &[Group<DynItem>],
    ) -> Result<(), ParseError> {
        self.once(
            line,
            label.col,
            format!("{} v{} dyn", label.staff, label.voice),
        )?;
        let staff = self.staff(line, label)?;
        let bar = self.bar.expect("inside a bar");
        let scope = BeatScope::Voice {
            staff,
            voice: label.voice,
        };
        for group in groups {
            let offset = self.offset(group.beat);
            let beat_line = BeatLine::Dyn {
                staff,
                voice: label.voice,
            };
            self.source
                .beats
                .entry((bar, beat_line, offset))
                .or_insert((line, group.col));
            for (item, col) in &group.items {
                let at = |e: BuildError| error(line, *col, ErrorKind::Build(e));
                let anchor = Anchor::Beat { bar, offset, scope };
                match item {
                    DynItem::Dynamic(d) => self
                        .builder
                        .voice_dynamic(staff, label.voice, offset, *d)
                        .map_err(at)?,
                    DynItem::Open(kind, place) => {
                        let span = self.builder.open_span(*kind, anchor).map_err(at)?;
                        if let Some(place) = place {
                            self.builder.place_span(span, *place).map_err(at)?;
                        }
                        self.source
                            .spans
                            .insert((span.index(), false), (line, *col));
                        self.dyn_open
                            .entry((staff, label.voice))
                            .or_default()
                            .push((span_key(*kind), span));
                    }
                    DynItem::Continued(kind, place) => {
                        self.continued_beat(line, *col, offset)?;
                        let before = Anchor::Before(SpanLine::Dyn {
                            staff,
                            voice: label.voice,
                        });
                        let span = self.builder.open_span(*kind, before).map_err(at)?;
                        if let Some(place) = place {
                            self.builder.place_span(span, *place).map_err(at)?;
                        }
                        self.source
                            .spans
                            .insert((span.index(), false), (line, *col));
                        self.dyn_open
                            .entry((staff, label.voice))
                            .or_default()
                            .push((span_key(*kind), span));
                    }
                    DynItem::Close(kind) => {
                        let open = self.dyn_open.entry((staff, label.voice)).or_default();
                        let span = close(&mut self.builder, open, *kind, anchor, line, *col)?;
                        self.source.spans.insert((span, true), (line, *col));
                    }
                }
            }
        }
        Ok(())
    }

    fn tempo(&mut self, line: usize, groups: &[Group<TempoEntry>]) -> Result<(), ParseError> {
        self.once(line, 1, "tempo".into())?;
        let bar = self.bar.expect("inside a bar");
        for group in groups {
            let offset = self.offset(group.beat);
            self.source
                .beats
                .entry((bar, BeatLine::Tempo, offset))
                .or_insert((line, group.col));
            for (entry, col) in &group.items {
                let at = |e: BuildError| error(line, *col, ErrorKind::Build(e));
                let anchor = Anchor::Beat {
                    bar,
                    offset,
                    scope: BeatScope::Score,
                };
                match entry {
                    TempoEntry::Reminder(bpm) => {
                        self.continued_beat(line, *col, offset)?;
                        self.builder
                            .tempo(offset, crate::model::TempoItem::Reminder(*bpm))
                            .map_err(at)?
                    }
                    TempoEntry::Item(item) => {
                        self.builder.tempo(offset, item.clone()).map_err(at)?
                    }
                    TempoEntry::Open(kind) => {
                        let span = self.builder.open_span(*kind, anchor).map_err(at)?;
                        self.source
                            .spans
                            .insert((span.index(), false), (line, *col));
                        self.tempo_open.push((span_key(*kind), span));
                    }
                    TempoEntry::Continued(kind) => {
                        self.continued_beat(line, *col, offset)?;
                        let before = Anchor::Before(SpanLine::Tempo);
                        let span = self.builder.open_span(*kind, before).map_err(at)?;
                        self.source
                            .spans
                            .insert((span.index(), false), (line, *col));
                        self.tempo_open.push((span_key(*kind), span));
                    }
                    TempoEntry::Close(kind) => {
                        let span = close(
                            &mut self.builder,
                            &mut self.tempo_open,
                            *kind,
                            anchor,
                            line,
                            *col,
                        )?;
                        self.source.spans.insert((span, true), (line, *col));
                    }
                }
            }
        }
        Ok(())
    }

    fn chords(&mut self, line: usize, groups: &[Group<ChordItem>]) -> Result<(), ParseError> {
        self.once(line, 1, "chords".into())?;
        let bar = self.bar.expect("inside a bar");
        for group in groups {
            let offset = self.offset(group.beat);
            self.source
                .beats
                .entry((bar, BeatLine::Chords, offset))
                .or_insert((line, group.col));
            for (item, col) in &group.items {
                self.builder
                    .chord(offset, item.clone())
                    .map_err(|e| error(line, *col, ErrorKind::Build(e)))?;
            }
        }
        Ok(())
    }

    /// `...` and a leading `~` mark what a fragment cuts at its start.
    fn continuation(&self, line: usize, col: usize) -> Result<(), ParseError> {
        if self.full {
            Err(error(line, col, ErrorKind::ContinuedInFullScore))
        } else {
            Ok(())
        }
    }

    /// On a beat line, only at `@1` of the first bar.
    fn continued_beat(&self, line: usize, col: usize, offset: Fraction) -> Result<(), ParseError> {
        self.continuation(line, col)?;
        if self.bar == Some(0) && offset.is_zero() {
            Ok(())
        } else {
            Err(error(line, col, ErrorKind::ContinuedNotFirst))
        }
    }

    /// Spans opened on a note line that no event ever followed.
    fn unstarted_spans(&mut self) {
        let mut pending: Vec<_> = self
            .voices
            .values()
            .flat_map(|v| v.pending.iter().copied())
            .collect();
        pending.sort_by_key(|&(_, _, line, col)| (line, col));
        for (kind, _, line, col) in pending {
            self.fail(line, col, ErrorKind::SpanNeverStarted(span_key(kind)));
        }
    }
}

/// Closes the most recent open span of the same name at a beat; returns its index.
fn close(
    builder: &mut ScoreBuilder,
    open: &mut Vec<(&'static str, SpanRef)>,
    kind: SpanKind,
    anchor: Anchor,
    line: usize,
    col: usize,
) -> Result<usize, ParseError> {
    let key = span_key(kind);
    let i = open.iter().rposition(|(k, _)| *k == key).ok_or(error(
        line,
        col,
        ErrorKind::SpanNotOpen(key),
    ))?;
    let (_, span) = open.remove(i);
    builder
        .close_span(span, anchor)
        .map_err(|e| error(line, col, ErrorKind::Build(e)))?;
    Ok(span.index())
}
