//! Breve to a type 1 Standard MIDI File (story 030). The amounts each
//! marking plays with are in `docs/midi.md`.

use std::collections::{BTreeSet, HashMap};

use midly::num::{u4, u7, u15, u24, u28};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing as SmfTiming, TrackEvent};
use midly::{Track, TrackEventKind};

use super::perform::{Performance, PerformedNote, PerformedStaff, Played};
use super::sounds::{MUTED_TRUMPET, PIZZICATO, TRUMPET};
use super::{MidiOptions, program_for};
use crate::model::{
    Anchor, BeatScope, Connector, Dynamic, EventId, EventKind, Fraction, GraceGroup, Key, Lyric,
    Mark, Marker, Pitch, Score, SpanKind, SpanLine, StaffId, Step, Technique, TempoItem, Timing,
    Tremolo, VoiceItem,
};

pub(super) const PPQ: i64 = 480;
const WHOLE: i64 = PPQ * 4;
const CAESURA: i64 = PPQ;
const ORNAMENT: i64 = WHOLE / 32;
const DEFAULT_TEMPO: f64 = 120.0;
/// A mordent note: 20 a second, whatever the tempo.
const ORNAMENT_MS: f64 = 50.0;
/// A trill speeds up through its first beat from this many notes to the beat,
/// as a player's does...
const TRILL_START_PER_BEAT: i64 = 3;
/// ...to this many, held from its second beat on, the main note on the beat.
const TRILL_PER_BEAT: i64 = 8;
/// The velocity a trill's upper note gives up: a finger hammered onto the
/// string sounds a little lighter than the stopped note.
const TRILL_UPPER_LIGHTER: u8 = 6;
/// A glissando's run: at most this many notes between the two, each this long.
const RUN_NOTES: i32 = 5;
const RUN_MS: f64 = 70.0;
/// One note of an unmeasured tremolo, about fifteen a second.
const TREMOLO_MS: f64 = 65.0;

pub(super) fn ticks(f: Fraction) -> i64 {
    let (n, d) = (f.numer() * WHOLE, f.denom());
    (2 * n + d).div_euclid(2 * d)
}

/// The velocity a dynamic sets; `fp` and the accents are handled apart.
pub(super) fn velocity(d: Dynamic) -> u8 {
    match d {
        Dynamic::Pppp => 16,
        Dynamic::Ppp => 24,
        Dynamic::Pp => 36,
        Dynamic::P => 48,
        Dynamic::Mp => 64,
        Dynamic::Mf => 80,
        Dynamic::F | Dynamic::Fp => 96,
        Dynamic::Ff | Dynamic::Sf | Dynamic::Sfz | Dynamic::Fz | Dynamic::Rfz => 112,
        Dynamic::Fff => 120,
        Dynamic::Ffff => 127,
    }
}

pub(super) const LEVELS: [u8; 10] = [16, 24, 36, 48, 64, 80, 96, 112, 120, 127];
const DEFAULT_VELOCITY: u8 = 80;

fn is_accent(d: Dynamic) -> bool {
    matches!(d, Dynamic::Sf | Dynamic::Sfz | Dynamic::Fz | Dynamic::Rfz)
}

/// Writes `score` as a type 1 file at 480 ticks per quarter.
pub fn write(score: &Score, options: &MidiOptions) -> Vec<u8> {
    let w = Writer::new(score, options);
    let texts = w.texts();
    let mut tracks: Vec<Track> = Vec::new();
    let mut conductor = w.conductor();
    tracks.push(encode(&mut conductor, &texts));
    for staff in 0..score.staves().len() {
        let mut events = w.staff(StaffId::from_index(staff));
        tracks.push(encode(&mut events, &texts));
    }
    let smf = Smf {
        header: Header::new(Format::Parallel, SmfTiming::Metrical(u15::new(PPQ as u16))),
        tracks,
    };
    let mut out = Vec::new();
    smf.write_std(&mut out).expect("writing to memory");
    out
}

/// What [`write`] plays: each staff's notes, programs and pedal, and the tempo
/// map, for a renderer that chooses sounds by more than General MIDI.
pub fn perform(score: &Score, options: &MidiOptions) -> Performance {
    let w = Writer::new(score, options);
    let staves = (0..score.staves().len())
        .map(|s| {
            let staff = StaffId::from_index(s);
            let instrument = w.instrument_of(staff);
            let i = &score.instruments()[instrument];
            // Programs are written on an instrument's first staff only.
            let first = i.staves.first().copied().unwrap_or(staff);
            let mut programs: Vec<(i64, u8)> = w
                .staff(first)
                .into_iter()
                .filter_map(|(t, e)| match e {
                    Out::Program { program, .. } => Some((t, program)),
                    _ => None,
                })
                .collect();
            let mut pedal: Vec<(i64, bool)> = w
                .staff(staff)
                .into_iter()
                .filter_map(|(t, e)| match e {
                    Out::PedalDown { .. } => Some((t, true)),
                    Out::PedalUp { .. } => Some((t, false)),
                    _ => None,
                })
                .collect();
            programs.sort_by_key(|p| p.0);
            pedal.sort_by_key(|p| p.0);
            PerformedStaff {
                instrument,
                short: i.short.clone(),
                name: i.name.clone(),
                percussion: w.drums[instrument],
                programs,
                pedal,
                notes: w.staff_notes(staff),
            }
        })
        .collect();
    Performance {
        ppq: PPQ,
        tempo: w.tempo.clone(),
        end: w.end(),
        staves,
    }
}

/// What one absolute-time event in a track is, before encoding.
#[derive(Clone, Debug)]
enum Out {
    NoteOff {
        ch: u8,
        key: u8,
    },
    PedalUp {
        ch: u8,
    },
    Program {
        ch: u8,
        program: u8,
    },
    PedalDown {
        ch: u8,
    },
    NoteOn {
        ch: u8,
        key: u8,
        vel: u8,
    },
    Tempo(f64),
    TimeSignature {
        num: u8,
        den_pow: u8,
    },
    KeySignature {
        fifths: i8,
        minor: bool,
    },
    /// An index into the writer's texts.
    TrackName(usize),
    Marker(usize),
    Lyric(usize),
}

impl Out {
    /// At one tick: offs, then controls, then ons.
    fn rank(&self) -> u8 {
        match self {
            Out::TrackName(_) => 0,
            Out::TimeSignature { .. } | Out::KeySignature { .. } | Out::Tempo(_) => 1,
            Out::Marker(_) => 2,
            Out::NoteOff { .. } => 3,
            Out::PedalUp { .. } => 5,
            Out::Program { .. } => 6,
            Out::PedalDown { .. } => 7,
            Out::Lyric(_) => 8,
            Out::NoteOn { .. } => 9,
        }
    }
}

fn encode<'a>(events: &mut [(i64, Out)], texts: &'a [String]) -> Track<'a> {
    events.sort_by_key(|(t, e)| (*t, e.rank()));
    let mut track = Vec::with_capacity(events.len() + 1);
    let mut last = 0;
    for (tick, e) in events.iter() {
        let tick = (*tick).max(last);
        let delta = u28::new((tick - last) as u32);
        last = tick;
        let midi = |ch: u8, message| TrackEventKind::Midi {
            channel: u4::new(ch),
            message,
        };
        let kind = match e {
            Out::NoteOn { ch, key, vel } => midi(
                *ch,
                MidiMessage::NoteOn {
                    key: u7::new(*key),
                    vel: u7::new(*vel),
                },
            ),
            Out::NoteOff { ch, key } => midi(
                *ch,
                MidiMessage::NoteOff {
                    key: u7::new(*key),
                    vel: u7::new(64),
                },
            ),
            Out::PedalDown { ch } | Out::PedalUp { ch } => midi(
                *ch,
                MidiMessage::Controller {
                    controller: u7::new(64),
                    value: u7::new(if matches!(e, Out::PedalDown { .. }) {
                        127
                    } else {
                        0
                    }),
                },
            ),
            Out::Program { ch, program } => midi(
                *ch,
                MidiMessage::ProgramChange {
                    program: u7::new(program - 1),
                },
            ),
            Out::Tempo(bpm) => TrackEventKind::Meta(MetaMessage::Tempo(u24::new(
                (60_000_000.0 / bpm).round() as u32,
            ))),
            Out::TimeSignature { num, den_pow } => {
                TrackEventKind::Meta(MetaMessage::TimeSignature(*num, *den_pow, 24, 8))
            }
            Out::KeySignature { fifths, minor } => {
                TrackEventKind::Meta(MetaMessage::KeySignature(*fifths, *minor))
            }
            Out::TrackName(i) => TrackEventKind::Meta(MetaMessage::TrackName(texts[*i].as_bytes())),
            Out::Marker(i) => TrackEventKind::Meta(MetaMessage::Marker(texts[*i].as_bytes())),
            Out::Lyric(i) => TrackEventKind::Meta(MetaMessage::Lyric(texts[*i].as_bytes())),
        };
        track.push(TrackEvent { delta, kind });
    }
    track.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });
    track
}

/// One time a bar is played.
struct Occurrence {
    bar: usize,
    start: i64,
}

/// A note relative to its event's onset.
#[derive(Clone, Debug)]
struct Sound {
    key: u8,
    start: i64,
    end: i64,
    vel: u8,
    tie_in: bool,
    tie_out: bool,
    /// `~gliss`: the semitones to the next note, run up or down to at the end.
    glide: Option<i32>,
    played: Played,
    lighter_than: Option<u8>,
}

/// A placed note in a track.
#[derive(Clone, Debug)]
struct Placed {
    key: u8,
    start: i64,
    end: i64,
    vel: u8,
    tie_in: bool,
    tie_out: bool,
    glide: Option<i32>,
    played: Played,
    lighter_than: Option<u8>,
}

/// A voice's line through the score: `(staff, voice)`.
type VoiceKey = (StaffId, u8);

/// Items of one voice in one bar, flattened through tuplets.
enum Item<'a> {
    Event(EventId),
    Grace(&'a GraceGroup),
    Marker(Marker),
}

fn flatten<'a>(items: &'a [VoiceItem], out: &mut Vec<Item<'a>>) {
    for item in items {
        match item {
            VoiceItem::Event(id) => out.push(Item::Event(*id)),
            VoiceItem::Tuplet(t) => flatten(&t.items, out),
            VoiceItem::Grace(g) => out.push(Item::Grace(g)),
            VoiceItem::Marker(m) => out.push(Item::Marker(*m)),
        }
    }
}

/// What the score says, precomputed in written order.
struct Writer<'a> {
    score: &'a Score,
    timing: Timing,
    occurrences: Vec<Occurrence>,
    /// Caesura offsets in ticks, per bar.
    caesuras: Vec<BTreeSet<i64>>,
    programs: Vec<u8>,
    channels: Vec<u8>,
    /// Percussion instruments, played on channel 10 with no program.
    drums: Vec<bool>,
    /// Each event's notes, relative to its onset.
    sounds: HashMap<EventId, Vec<Sound>>,
    /// Program changes in a bar: `(offset ticks, instrument, program)`.
    changes: Vec<Vec<(i64, usize, u8)>>,
    /// Each instrument's program in force at the start of each bar.
    bar_programs: Vec<Vec<u8>>,
    tempo: Vec<(i64, f64)>,
}

impl<'a> Writer<'a> {
    fn new(score: &'a Score, options: &MidiOptions) -> Writer<'a> {
        let timing = score.timing();
        let programs: Vec<u8> = (0..score.instruments().len())
            .map(|i| program_for(score, options, i))
            .collect();
        let drums: Vec<bool> = score
            .instruments()
            .iter()
            .map(|i| i.staves.iter().all(|s| score.percussion_clef(*s).is_some()))
            .collect();
        let mut w = Writer {
            score,
            timing,
            occurrences: Vec::new(),
            caesuras: vec![BTreeSet::new(); score.bars().len()],
            channels: channels(&programs, &drums),
            drums,
            programs,
            sounds: HashMap::new(),
            changes: vec![Vec::new(); score.bars().len()],
            bar_programs: Vec::new(),
            tempo: Vec::new(),
        };
        w.find_caesuras();
        w.lay_out();
        w.techniques();
        w.tempo = w.tempo_map();
        w.notes();
        w
    }

    fn bar_items(&self, bar: usize) -> Vec<(VoiceKey, Vec<Item<'a>>)> {
        self.score.bars()[bar]
            .voices
            .iter()
            .map(|v| {
                let mut items = Vec::new();
                flatten(&v.items, &mut items);
                ((v.staff, v.number), items)
            })
            .collect()
    }

    fn onset(&self, id: EventId) -> i64 {
        ticks(self.timing.event(id).onset)
    }

    fn length(&self, id: EventId) -> i64 {
        ticks(self.timing.event(id).length)
    }

    fn find_caesuras(&mut self) {
        for bar in 0..self.score.bars().len() {
            for (_, items) in self.bar_items(bar) {
                let mut last = None;
                for item in &items {
                    match item {
                        Item::Event(id) => last = Some(*id),
                        Item::Marker(Marker::Caesura) => {
                            if let Some(id) = last {
                                let at = self.onset(id) + self.length(id);
                                self.caesuras[bar].insert(at);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn lay_out(&mut self) {
        let mut start = 0;
        for bar in self.score.play_order() {
            self.occurrences.push(Occurrence { bar, start });
            start +=
                ticks(self.score.bars()[bar].length()) + CAESURA * self.caesuras[bar].len() as i64;
        }
    }

    fn end(&self) -> i64 {
        self.occurrences.last().map_or(0, |o| {
            o.start
                + ticks(self.score.bars()[o.bar].length())
                + CAESURA * self.caesuras[o.bar].len() as i64
        })
    }

    /// An offset in a bar as played; `end` puts a note's end before a caesura at it.
    fn place(&self, occ: &Occurrence, offset: i64, end: bool) -> i64 {
        let pauses = self.caesuras[occ.bar]
            .iter()
            .filter(|&&c| if end { c < offset } else { c <= offset })
            .count() as i64;
        occ.start + offset + CAESURA * pauses
    }

    fn instrument_of(&self, staff: StaffId) -> usize {
        self.score.staves()[staff.index()].instrument
    }

    /// `<pizz>`, `<arco>` and `<mute=…>`, in written order.
    fn techniques(&mut self) {
        let mut current = self.programs.clone();
        for bar in 0..self.score.bars().len() {
            self.bar_programs.push(current.clone());
            for ((staff, _), items) in self.bar_items(bar) {
                let instrument = self.instrument_of(staff);
                let base = self.programs[instrument];
                let mut pending = None;
                for item in &items {
                    match item {
                        Item::Marker(Marker::Technique(Technique::Pizz)) => {
                            pending = Some(PIZZICATO)
                        }
                        Item::Marker(Marker::Technique(Technique::Arco)) => pending = Some(base),
                        Item::Marker(Marker::Mute(on)) if base == TRUMPET => {
                            pending = Some(if *on { MUTED_TRUMPET } else { TRUMPET })
                        }
                        Item::Event(id) => {
                            if let Some(p) = pending.take()
                                && current[instrument] != p
                            {
                                current[instrument] = p;
                                let at = self.onset(*id);
                                self.changes[bar].push((at, instrument, p));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn anchor_tick(&self, a: Anchor) -> (usize, i64) {
        match a {
            Anchor::Event(id) => (self.score.event(id).at.bar, self.onset(id)),
            Anchor::Beat { bar, offset, .. } => (bar, ticks(offset)),
            Anchor::Before(_) => (0, 0),
        }
    }

    /// Where a span ends: after the event it closes on, or at its beat.
    fn end_tick(&self, a: Anchor) -> (usize, i64) {
        match a {
            Anchor::Event(id) => (
                self.score.event(id).at.bar,
                self.onset(id) + self.length(id),
            ),
            a => self.anchor_tick(a),
        }
    }

    fn tempo_map(&self) -> Vec<(i64, f64)> {
        #[derive(Clone, Copy)]
        enum T {
            RitEnd(usize),
            Set(f64),
            ATempo,
            Fermata(i64),
            RitStart(usize),
        }
        let bars = self.score.bars();
        let mut by_bar: Vec<Vec<(i64, T)>> = vec![Vec::new(); bars.len()];
        for (i, span) in self.score.spans().iter().enumerate() {
            if !matches!(span.kind, SpanKind::Rit { .. } | SpanKind::Accel { .. }) {
                continue;
            }
            let (b, t) = self.anchor_tick(span.start);
            by_bar[b].push((t, T::RitStart(i)));
            if let Some(end) = span.end {
                let (b, t) = self.anchor_tick(end);
                by_bar[b].push((t, T::RitEnd(i)));
            }
        }
        for (b, bar) in bars.iter().enumerate() {
            for (offset, item) in &bar.tempo {
                let t = ticks(*offset);
                match item {
                    TempoItem::Tempo(bpm) | TempoItem::Reminder(bpm) => {
                        by_bar[b].push((t, T::Set(f64::from(*bpm))))
                    }
                    TempoItem::ATempo => by_bar[b].push((t, T::ATempo)),
                    TempoItem::Fermata => {
                        let held = bar
                            .voices
                            .iter()
                            .flat_map(|v| v.events())
                            .filter(|id| self.onset(*id) == t)
                            .map(|id| self.length(id))
                            .max()
                            .unwrap_or_else(|| ticks(bar.meter.beat_length()));
                        by_bar[b].push((t, T::Fermata(held)));
                    }
                    TempoItem::Text(_) => {}
                }
            }
            for v in &bar.voices {
                for id in v.events() {
                    if self.score.event(id).marks.contains(&Mark::Ferm) {
                        by_bar[b].push((self.onset(id), T::Fermata(self.length(id))));
                    }
                }
            }
            let order = |t: &T| match t {
                T::RitEnd(_) => 0,
                T::Set(_) | T::ATempo | T::Fermata(_) => 1,
                T::RitStart(_) => 2,
            };
            by_bar[b].sort_by_key(|(t, item)| (*t, order(item)));
        }
        let mut timeline = Vec::new();
        for occ in &self.occurrences {
            for (t, item) in &by_bar[occ.bar] {
                timeline.push((self.place(occ, *t, false), *item));
            }
        }
        let mut curve = vec![(0, DEFAULT_TEMPO)];
        let (mut base, mut cur) = (DEFAULT_TEMPO, DEFAULT_TEMPO);
        let mut ramp_end: Option<(i64, f64)> = None;
        let mut fermatas: Vec<(i64, i64)> = Vec::new();
        for (n, &(tick, item)) in timeline.iter().enumerate() {
            if let Some((_, to)) = ramp_end.filter(|(end, _)| tick >= *end) {
                cur = to;
                ramp_end = None;
            }
            match item {
                T::Set(bpm) => {
                    base = bpm;
                    cur = bpm;
                    curve.push((tick, cur));
                }
                T::ATempo => {
                    cur = base;
                    curve.push((tick, cur));
                }
                T::Fermata(held) => {
                    if !fermatas.iter().any(|f| f.0 == tick) {
                        fermatas.push((tick, tick + held));
                    }
                }
                T::RitStart(i) => {
                    let end = timeline[n + 1..]
                        .iter()
                        .find(|(_, t)| matches!(t, T::RitEnd(j) if *j == i))
                        .map_or_else(|| self.end(), |(t, _)| *t);
                    let to = match self.score.spans()[i].kind {
                        SpanKind::Rit { to } => to.map_or(cur * 0.75, f64::from),
                        SpanKind::Accel { to } => to.map_or(cur * 1.25, f64::from),
                        _ => unreachable!(),
                    };
                    ramp_into(&mut curve, tick, end, cur, to);
                    ramp_end = Some((end, to));
                }
                T::RitEnd(_) => {}
            }
        }
        curve.sort_by_key(|(t, _)| *t);
        let at = |curve: &[(i64, f64)], tick: i64| {
            curve
                .iter()
                .take_while(|(t, _)| *t <= tick)
                .last()
                .map_or(DEFAULT_TEMPO, |(_, b)| *b)
        };
        for (start, end) in fermatas {
            let (held, after) = (at(&curve, start) / 2.0, at(&curve, end));
            let restated = curve.iter().any(|(t, _)| *t == end);
            curve.retain(|(t, _)| *t < start || *t >= end);
            curve.push((start, held));
            if !restated {
                curve.push((end, after));
            }
            curve.sort_by_key(|(t, _)| *t);
        }
        let mut out: Vec<(i64, f64)> = Vec::new();
        for (t, bpm) in curve {
            match out.last_mut() {
                Some(last) if last.0 == t => last.1 = bpm,
                Some(last) if (last.1 - bpm).abs() < 1e-9 => {}
                _ => out.push((t, bpm)),
            }
        }
        out
    }

    fn tempo_at(&self, tick: i64) -> f64 {
        self.tempo
            .iter()
            .take_while(|(t, _)| *t <= tick)
            .last()
            .map_or(DEFAULT_TEMPO, |(_, b)| *b)
    }

    fn notes(&mut self) {
        let mut voices: HashMap<VoiceKey, Vec<(usize, Vec<Item<'a>>)>> = HashMap::new();
        for bar in 0..self.score.bars().len() {
            for (key, items) in self.bar_items(bar) {
                voices.entry(key).or_default().push((bar, items));
            }
        }
        let (pairs, seconds) = alternations(self.score);
        for (key, bars) in voices {
            let dynamics = VoiceDynamics::new(self, key);
            let base = self.programs[self.instrument_of(key.0)];
            let mut plucked = false;
            let mut muted = false;
            let mut previous_tie = false;
            let mut gliss_from: Option<(EventId, u8)> = None;
            for (bar, items) in &bars {
                let bar = *bar;
                let tempo = self
                    .occurrences
                    .iter()
                    .find(|o| o.bar == bar)
                    .map_or(DEFAULT_TEMPO, |o| self.tempo_at(o.start));
                let arp = ticks_for_ms(tempo, 30.0);
                let ornament = ticks_for_ms(tempo, ORNAMENT_MS).max(1);
                let beat = ticks(self.score.bars()[bar].meter.unit().length());
                let mut grace: Option<&GraceGroup> = None;
                for (n, item) in items.iter().enumerate() {
                    let id = match item {
                        Item::Grace(g) => {
                            grace = Some(g);
                            continue;
                        }
                        Item::Marker(Marker::Technique(t)) => {
                            plucked = *t == Technique::Pizz;
                            continue;
                        }
                        Item::Marker(Marker::Mute(on)) => {
                            muted = *on;
                            continue;
                        }
                        Item::Marker(_) => continue,
                        Item::Event(id) => *id,
                    };
                    if seconds.contains(&id) {
                        continue;
                    }
                    let event = self.score.event(id);
                    let breath = matches!(items.get(n + 1), Some(Item::Marker(Marker::Breath)));
                    let tie_in = event.tied_in || previous_tie;
                    previous_tie = event.connector == Some(Connector::Tie);
                    let from = gliss_from.take();
                    let mut ghosts = Vec::new();
                    let pitches = match &event.kind {
                        EventKind::Note { pitch, .. } => vec![*pitch],
                        EventKind::Chord { pitches, .. } => pitches.clone(),
                        EventKind::Hit { hits, .. } => {
                            let mut out = Vec::new();
                            for h in hits {
                                if let Some(p) = self.hit_pitch(key.0, h) {
                                    if h.ghost {
                                        ghosts.push(midi_key(p));
                                    }
                                    out.push(p);
                                }
                            }
                            out
                        }
                        _ => {
                            grace = None;
                            continue;
                        }
                    };
                    if let (Some((prev, key)), [p]) = (from, &pitches[..]) {
                        let by = i32::from(midi_key(*p)) - i32::from(key);
                        if let Some(last) = self.sounds.get_mut(&prev).and_then(|s| s.last_mut())
                            && by != 0
                        {
                            last.glide = Some(by);
                        }
                    }
                    if event.connector == Some(Connector::Gliss)
                        && let [p] = &pitches[..]
                    {
                        gliss_from = Some((id, midi_key(*p)));
                    }
                    let pos = self.timing.event(id).score_onset;
                    let vel = dynamics.at(pos, event.dynamic, &event.marks);
                    let key_sig = self.score.bars()[bar].key;
                    let pair = pairs.get(&id);
                    let length = self.length(id) + pair.map_or(0, |(b, _)| self.length(*b));
                    let tremolo = pair.map(|(_, t)| *t).or_else(|| event.tremolo()).map(|t| {
                        let step = match (t, event.kind.duration()) {
                            (Tremolo::Measured(v), Some(d)) => {
                                ticks(v.length()) * length / ticks(d.length()).max(1)
                            }
                            _ => ticks_for_ms(tempo, TREMOLO_MS),
                        };
                        (length / step.max(1)).max(2)
                    });
                    let alternate = pair.and_then(|(b, _)| match &self.score.event(*b).kind {
                        EventKind::Note { pitch, .. } => Some(vec![*pitch]),
                        EventKind::Chord { pitches, .. } => Some(pitches.clone()),
                        _ => None,
                    });
                    let spec = NoteSpec {
                        pitches,
                        length,
                        tremolo,
                        alternate,
                        dotted: event.kind.duration().is_some_and(|d| d.dots() > 0),
                        vel,
                        gate: dynamics.gate(
                            pos,
                            &event.marks,
                            event.connector,
                            sustains(base) && !plucked,
                        ),
                        breath,
                        trill: event.marks.contains(&Mark::Tr) || dynamics.trill(pos),
                        turn: event.marks.contains(&Mark::Turn),
                        mordent: event.marks.contains(&Mark::Mord),
                        arp: if event.marks.contains(&Mark::Arp) {
                            arp
                        } else {
                            0
                        },
                        ornament,
                        beat,
                        tie_in,
                        tie_out: previous_tie,
                        key: key_sig,
                        played: if plucked {
                            Played::Pizzicato
                        } else if muted {
                            Played::Muted
                        } else if event
                            .marks
                            .iter()
                            .any(|m| matches!(m, Mark::Stacc | Mark::Stacciss | Mark::Marc))
                        {
                            Played::Short
                        } else {
                            Played::Sustain
                        },
                    };
                    let mut sounds = Vec::new();
                    let lead = grace
                        .take()
                        .map_or(0, |g| self.graces(g, &spec, &mut sounds));
                    spec.main(lead, &mut sounds);
                    for s in sounds.iter_mut().filter(|s| ghosts.contains(&s.key)) {
                        s.vel = (s.vel / 2).max(1);
                    }
                    self.sounds.insert(id, sounds);
                }
            }
        }
    }

    /// The pitch whose MIDI key is a hit's General MIDI sound, the open
    /// hi-hat for `!open`.
    fn hit_pitch(&self, staff: StaffId, hit: &crate::model::Hit) -> Option<Pitch> {
        let sound = self.score.sound(staff, hit.place)?;
        let sound = if hit.open && sound == crate::model::Sound::ClosedHiHat {
            crate::model::Sound::OpenHiHat
        } else {
            sound
        };
        Some(key_pitch(sound.gm()))
    }

    /// The grace notes before a note, from its onset; returns the time they take.
    fn graces(&self, g: &GraceGroup, main: &NoteSpec, out: &mut Vec<Sound>) -> i64 {
        let n = g.events.len() as i64;
        if n == 0 {
            return 0;
        }
        let total = if g.slashed {
            ORNAMENT * n
        } else {
            let dotted = main.dotted;
            main.length / if dotted { 3 } else { 2 }
        }
        .min(main.length / 2);
        let each = total / n;
        for (i, id) in g.events.iter().enumerate() {
            let pitches = match &self.score.event(*id).kind {
                EventKind::Note { pitch, .. } => vec![*pitch],
                EventKind::Chord { pitches, .. } => pitches.clone(),
                _ => continue,
            };
            let start = each * i as i64;
            for p in pitches {
                out.push(Sound {
                    key: midi_key(p),
                    start,
                    end: start + each,
                    vel: main.vel,
                    tie_in: false,
                    tie_out: false,
                    glide: None,
                    played: main.played,
                    lighter_than: None,
                });
            }
        }
        each * n
    }

    fn texts(&self) -> Vec<String> {
        let mut texts = Vec::new();
        texts.push(
            self.score
                .header()
                .and_then(|h| h.title.clone())
                .unwrap_or_default(),
        );
        for staff in 0..self.score.staves().len() {
            let s = &self.score.staves()[staff];
            let i = &self.score.instruments()[s.instrument];
            let name = i.name.clone().unwrap_or_else(|| i.short.clone());
            texts.push(match &s.part {
                Some(part) if i.staves.len() > 1 => format!("{name} {part}"),
                _ => name,
            });
        }
        for bar in self.score.bars() {
            if let Some(r) = &bar.form.rehearsal {
                texts.push(r.clone());
            }
            if let Some(l) = bar.form.label {
                texts.push(l.name().to_owned());
            }
        }
        for e in self.score.events() {
            for (verse, lyric) in &e.lyrics {
                if let (1, Lyric::Syllable { text, joined }) = (verse, lyric) {
                    texts.push(if *joined {
                        format!("{text}-")
                    } else {
                        text.clone()
                    });
                }
            }
        }
        for m in self.score.movements() {
            if let Some(t) = &m.title {
                texts.push(t.clone());
            }
        }
        texts
    }

    /// Text indexes, in the order [`texts`](Self::texts) made them.
    fn text_index(&self) -> TextIndex {
        let staves = self.score.staves().len();
        let mut next = 1 + staves;
        let mut marks = Vec::new();
        for bar in self.score.bars() {
            let r = bar.form.rehearsal.as_ref().map(|_| {
                next += 1;
                next - 1
            });
            let l = bar.form.label.map(|_| {
                next += 1;
                next - 1
            });
            marks.push((r, l));
        }
        let mut lyrics = HashMap::new();
        for (i, e) in self.score.events().iter().enumerate() {
            for (verse, lyric) in &e.lyrics {
                if let (1, Lyric::Syllable { .. }) = (verse, lyric) {
                    lyrics.insert(i, next);
                    next += 1;
                }
            }
        }
        let mut movements = HashMap::new();
        for m in self.score.movements() {
            if m.title.is_some() {
                movements.insert(m.bars.start, next);
                next += 1;
            }
        }
        TextIndex {
            marks,
            lyrics,
            movements,
        }
    }

    fn conductor(&self) -> Vec<(i64, Out)> {
        let mut out = Vec::new();
        if self.score.header().is_some_and(|h| h.title.is_some()) {
            out.push((0, Out::TrackName(0)));
        }
        let index = self.text_index();
        let mut previous: Option<usize> = None;
        for occ in &self.occurrences {
            let bars = self.score.bars();
            let bar = &bars[occ.bar];
            let prev = previous
                .filter(|_| !self.score.starts_movement(occ.bar))
                .map(|p| &bars[p]);
            if let Some(&title) = index.movements.get(&occ.bar) {
                out.push((occ.start, Out::Marker(title)));
            }
            if prev.is_none_or(|p| p.length() != bar.length() || p.meter != bar.meter) {
                let (num, den_pow) = time_signature(bar.length(), bar.meter.unit().length());
                out.push((occ.start, Out::TimeSignature { num, den_pow }));
            }
            if prev.is_none_or(|p| p.key != bar.key) {
                out.push((
                    occ.start,
                    Out::KeySignature {
                        fifths: bar.key.fifths().clamp(-7, 7) as i8,
                        minor: bar.key.is_minor(),
                    },
                ));
            }
            let (r, l) = index.marks[occ.bar];
            for i in [r, l].into_iter().flatten() {
                out.push((occ.start, Out::Marker(i)));
            }
            previous = Some(occ.bar);
        }
        for (t, bpm) in &self.tempo {
            out.push((*t, Out::Tempo(*bpm)));
        }
        out
    }

    fn staff(&self, staff: StaffId) -> Vec<(i64, Out)> {
        let instrument = self.instrument_of(staff);
        let ch = self.channels[instrument];
        let first_staff = self.score.instruments()[instrument].staves[0] == staff;
        let index = self.text_index();
        let mut out = vec![(0, Out::TrackName(1 + staff.index()))];
        if !self.drums[instrument] {
            out.push((
                0,
                Out::Program {
                    ch,
                    program: self.programs[instrument],
                },
            ));
        }
        let mut program = self.programs[instrument];
        let pedals: Vec<_> = self
            .score
            .spans()
            .iter()
            .filter(|s| s.kind == SpanKind::Pedal && self.span_staff(s.start) == Some(staff))
            .collect();
        for occ in &self.occurrences {
            let bar = &self.score.bars()[occ.bar];
            if first_staff && !self.drums[instrument] {
                let wanted = self.bar_programs[occ.bar][instrument];
                if wanted != program {
                    program = wanted;
                    out.push((occ.start, Out::Program { ch, program }));
                }
                for &(t, i, p) in &self.changes[occ.bar] {
                    if i == instrument {
                        program = p;
                        out.push((self.place(occ, t, false), Out::Program { ch, program }));
                    }
                }
            }
            for v in bar.voices.iter().filter(|v| v.staff == staff) {
                for id in v.events() {
                    if let Some(&text) = index.lyrics.get(&id.index()) {
                        out.push((self.place(occ, self.onset(id), false), Out::Lyric(text)));
                    }
                }
            }
            for span in &pedals {
                let (b, t) = self.anchor_tick(span.start);
                if b == occ.bar && !matches!(span.start, Anchor::Before(_)) {
                    out.push((self.place(occ, t, false), Out::PedalDown { ch }));
                }
                if let Some(end) = span.end {
                    let (b, t) = self.end_tick(end);
                    if b == occ.bar {
                        out.push((self.place(occ, t, false), Out::PedalUp { ch }));
                    }
                }
            }
        }
        for span in &pedals {
            if matches!(span.start, Anchor::Before(_)) {
                out.push((0, Out::PedalDown { ch }));
            }
            if span.end.is_none() {
                out.push((self.end(), Out::PedalUp { ch }));
            }
        }
        for n in self.staff_notes(staff) {
            out.push((
                n.start,
                Out::NoteOn {
                    ch,
                    key: n.key,
                    vel: n.velocity,
                },
            ));
            out.push((n.end, Out::NoteOff { ch, key: n.key }));
        }
        out
    }

    /// A staff's notes as they sound: ties joined, a glissando's run before
    /// the note it ends, in the order the track writes them.
    fn staff_notes(&self, staff: StaffId) -> Vec<PerformedNote> {
        let mut out = Vec::new();
        for n in self.placed(staff) {
            let end = n.end.max(n.start + 1);
            let mut sounding_end = end;
            if let Some(by) = n.glide {
                let count = (by.abs() - 1).clamp(0, RUN_NOTES);
                let steps: Vec<i32> = (1..=count)
                    .map(|k| (f64::from(k * by) / f64::from(count + 1)).round() as i32)
                    .collect();
                let count = steps.len() as i64;
                let each = ticks_for_ms(self.tempo_at(n.start), RUN_MS)
                    .min((end - n.start) / 2 / count.max(1))
                    .max(1);
                if count > 0 {
                    let from = end - each * count;
                    sounding_end = from;
                    for (k, step) in steps.iter().enumerate() {
                        let at = from + each * k as i64;
                        out.push(PerformedNote {
                            key: (i32::from(n.key) + step).clamp(0, 127) as u8,
                            start: at,
                            end: at + each,
                            velocity: n.vel,
                            played: n.played,
                            lighter_than: None,
                        });
                    }
                }
            }
            out.push(PerformedNote {
                key: n.key,
                start: n.start,
                end: sounding_end.max(n.start + 1),
                velocity: n.vel,
                played: n.played,
                lighter_than: n.lighter_than,
            });
        }
        out
    }

    /// A staff's notes as played, ties joined.
    fn placed(&self, staff: StaffId) -> Vec<Placed> {
        let mut notes = Vec::new();
        for occ in &self.occurrences {
            let bar = &self.score.bars()[occ.bar];
            for v in bar.voices.iter().filter(|v| v.staff == staff) {
                for id in v.events() {
                    let Some(sounds) = self.sounds.get(&id) else {
                        continue;
                    };
                    let onset = self.onset(id);
                    for s in sounds {
                        notes.push(Placed {
                            key: s.key,
                            start: self.place(occ, onset + s.start, false),
                            end: self.place(occ, onset + s.end, true),
                            vel: s.vel,
                            tie_in: s.tie_in,
                            tie_out: s.tie_out,
                            glide: s.glide,
                            played: s.played,
                            lighter_than: s.lighter_than,
                        });
                    }
                }
            }
        }
        merge_ties(notes)
    }

    fn span_staff(&self, a: Anchor) -> Option<StaffId> {
        match a {
            Anchor::Event(id) => Some(self.score.event(id).at.staff),
            Anchor::Beat {
                scope: BeatScope::Voice { staff, .. },
                ..
            } => Some(staff),
            Anchor::Before(SpanLine::Notes { staff, .. } | SpanLine::Dyn { staff, .. }) => {
                Some(staff)
            }
            _ => None,
        }
    }
}

struct TextIndex {
    /// Per bar: the rehearsal mark's and the label's text.
    marks: Vec<(Option<usize>, Option<usize>)>,
    /// A movement's first bar to its title.
    movements: HashMap<usize, usize>,
    /// Event index to its verse-1 syllable.
    lyrics: HashMap<usize, usize>,
}

fn ramp_into(out: &mut Vec<(i64, f64)>, start: i64, end: i64, from: f64, to: f64) {
    if end <= start {
        out.push((end, to));
        return;
    }
    let mut t = start + PPQ;
    while t < end {
        let at = (t - start) as f64 / (end - start) as f64;
        out.push((t, from + (to - from) * at));
        t += PPQ;
    }
    out.push((end, to));
}

/// Bowed strings, ensembles, voices, brass, reeds and pipes: General MIDI
/// 41–80, but for pizzicato strings, harp and timpani.
fn sustains(program: u8) -> bool {
    (41..=80).contains(&program) && !matches!(program, 46..=48)
}

/// A trill's notes over `sounding` ticks, as `(start, end)`: speeding up
/// through the first beat (of `beat` ticks) from about
/// [`TRILL_START_PER_BEAT`] to [`TRILL_PER_BEAT`], then held at
/// [`TRILL_PER_BEAT`]. The first beat holds an even number of notes that fill
/// it, so the main note returns on the next beat, and their lengths ease into
/// the held speed: in proportion, by less at each note. The last note takes
/// what is left.
fn trill_notes(sounding: i64, beat: i64) -> Vec<(i64, i64)> {
    let fast = (beat / TRILL_PER_BEAT).max(1) as f64;
    let slow = (beat / TRILL_START_PER_BEAT).max(1) as f64;
    let ramp = beat.min(sounding);
    // Note k of n is fast × (first / fast)^((1 − k/n)²).
    let shape = |n: i64, first: f64| -> Vec<f64> {
        (0..n)
            .map(|k| {
                let left = 1.0 - k as f64 / n as f64;
                fast * (first / fast).powf(left * left)
            })
            .collect()
    };
    // The first length that makes n notes fill the ramp, if one does.
    let first_for = |n: i64| -> Option<f64> {
        if n as f64 * fast > ramp as f64 {
            return None;
        }
        let (mut lo, mut hi) = (fast, ramp as f64);
        for _ in 0..60 {
            let mid = (lo + hi) / 2.0;
            if shape(n, mid).iter().sum::<f64>() > ramp as f64 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Some(lo)
    };
    let (n, first) = (1..=(ramp / 2).max(1))
        .map(|k| 2 * k)
        .filter_map(|n| first_for(n).map(|f| (n, f)))
        .min_by(|a, b| (a.1 - slow).abs().total_cmp(&(b.1 - slow).abs()))
        .unwrap_or((2, ramp as f64 / 2.0));
    let lengths = shape(n, first);
    let scale = ramp as f64 / lengths.iter().sum::<f64>();
    let mut out = Vec::new();
    let mut at = 0.0_f64;
    for len in lengths {
        let start = at.round() as i64;
        at += len * scale;
        out.push((start, at.round() as i64));
    }
    if let Some(last) = out.last_mut() {
        last.1 = ramp;
    }
    let fast = fast as i64;
    let mut start = ramp;
    while start < sounding {
        let end = if sounding - start < 2 * fast {
            sounding
        } else {
            start + fast
        };
        out.push((start, end));
        start = end;
    }
    if let Some(last) = out.last_mut() {
        last.1 = sounding;
    }
    out
}

fn ticks_for_ms(bpm: f64, ms: f64) -> i64 {
    (ms / 1000.0 * bpm / 60.0 * PPQ as f64).round() as i64
}

/// A length as a time signature: in units of the meter's unit if it divides,
/// else in the smallest power-of-two unit that does.
fn time_signature(length: Fraction, unit: Fraction) -> (u8, u8) {
    let in_units = length / unit;
    let (num, den) = if in_units.denom() == 1 {
        (in_units.numer(), unit.denom())
    } else {
        (length.numer(), length.denom())
    };
    (num.clamp(1, 255) as u8, den.max(1).trailing_zeros() as u8)
}

/// A pitch at MIDI key `key`, spelled with sharps.
fn key_pitch(key: u8) -> Pitch {
    const STEPS: [(Step, bool); 12] = [
        (Step::C, false),
        (Step::C, true),
        (Step::D, false),
        (Step::D, true),
        (Step::E, false),
        (Step::F, false),
        (Step::F, true),
        (Step::G, false),
        (Step::G, true),
        (Step::A, false),
        (Step::A, true),
        (Step::B, false),
    ];
    let (step, sharp) = STEPS[usize::from(key % 12)];
    let accidental = sharp.then_some(crate::model::Accidental::Sharp);
    Pitch::new(step, accidental, key / 12 - 1).expect("a MIDI key's octave is one digit")
}

fn midi_key(p: Pitch) -> u8 {
    p.semitone().clamp(0, 127) as u8
}

/// The note a step above or below `p`, in the key.
fn neighbour(p: Pitch, key: Key, up: bool) -> u8 {
    let (step, octave) = match (p.step(), up) {
        (Step::B, true) => (Step::C, p.octave() + 1),
        (Step::C, false) if p.octave() > 0 => (Step::B, p.octave() - 1),
        (s, true) => (Step::ALL[s.index() as usize + 1], p.octave()),
        (s, false) => (
            Step::ALL[(s.index() as usize).saturating_sub(1)],
            p.octave(),
        ),
    };
    let natural = Pitch::new(step, None, octave).unwrap_or(p).semitone();
    (natural + key_alter(key, step)).clamp(0, 127) as u8
}

pub(super) fn key_alter(key: Key, step: Step) -> i32 {
    const SHARPS: [Step; 7] = [
        Step::F,
        Step::C,
        Step::G,
        Step::D,
        Step::A,
        Step::E,
        Step::B,
    ];
    let fifths = key.fifths();
    let pos = SHARPS.iter().position(|&s| s == step).unwrap() as i32;
    if fifths > 0 {
        (fifths - pos + 6).div_euclid(7)
    } else if fifths < 0 {
        -((-fifths - (6 - pos) + 6).div_euclid(7))
    } else {
        0
    }
}

/// Each instrument's channel: percussion on 10 (`9`), the others on the
/// rest in turn, sharing one with the same program past fifteen.
fn channels(programs: &[u8], drums: &[bool]) -> Vec<u8> {
    let free: Vec<u8> = (0..16).filter(|&c| c != 9).collect();
    let mut out: Vec<u8> = Vec::new();
    let mut n = 0;
    for (i, p) in programs.iter().enumerate() {
        if drums.get(i).copied().unwrap_or(false) {
            out.push(9);
            continue;
        }
        let ch = if n < free.len() {
            free[n]
        } else {
            (0..i)
                .find(|&j| programs[j] == *p && out[j] != 9)
                .map_or(free[n % free.len()], |j| out[j])
        };
        n += 1;
        out.push(ch);
    }
    out
}

/// Joins a tied note to the next of the same key that starts where it ends.
fn merge_ties(mut notes: Vec<Placed>) -> Vec<Placed> {
    notes.sort_by_key(|n| (n.key, n.start));
    let mut out: Vec<Placed> = Vec::with_capacity(notes.len());
    for n in notes {
        if let Some(last) = out.last_mut()
            && last.key == n.key
            && last.tie_out
            && n.tie_in
            && last.end == n.start
        {
            last.end = n.end;
            last.tie_out = n.tie_out;
            continue;
        }
        out.push(n);
    }
    out
}

/// What one note or chord plays, before it is placed.
struct NoteSpec {
    pitches: Vec<Pitch>,
    length: i64,
    /// Repeated this many times (`!trem16`), or alternated with `alternate`.
    tremolo: Option<i64>,
    alternate: Option<Vec<Pitch>>,
    dotted: bool,
    vel: u8,
    gate: f64,
    breath: bool,
    trill: bool,
    turn: bool,
    mordent: bool,
    arp: i64,
    /// One trill or mordent note, in ticks.
    ornament: i64,
    /// The meter's beat, in ticks, which a trill keeps time with.
    beat: i64,
    tie_in: bool,
    tie_out: bool,
    key: Key,
    played: Played,
}

impl NoteSpec {
    /// The note itself, starting `lead` ticks late for its grace notes.
    fn main(&self, lead: i64, out: &mut Vec<Sound>) {
        let length = self.length - lead;
        let mut sounding = if self.tie_out {
            length
        } else {
            (length as f64 * self.gate).round() as i64
        };
        if self.breath {
            sounding = sounding.min(length - (length / 4).min(WHOLE / 8));
        }
        let sounding = sounding.max(1);
        let tie_in = self.tie_in && lead == 0;
        let push = |out: &mut Vec<Sound>, key: u8, start: i64, end: i64, tie: (bool, bool)| {
            out.push(Sound {
                key,
                start: lead + start,
                end: lead + end,
                vel: self.vel,
                tie_in: tie.0,
                tie_out: tie.1,
                glide: None,
                played: self.played,
                lighter_than: None,
            })
        };
        if let Some(count) = self.tremolo {
            for k in 0..count {
                let start = length * k / count;
                let next = length * (k + 1) / count;
                let end = start + ((next - start) * 9 / 10).max(1);
                let pitches = match &self.alternate {
                    Some(other) if k % 2 == 1 => other,
                    _ => &self.pitches,
                };
                for p in pitches {
                    push(out, midi_key(*p), start, end, (false, false));
                }
            }
            return;
        }
        let o = self.ornament;
        if let [p] = self.pitches[..] {
            let main = midi_key(p);
            if self.trill && sounding >= 2 * (self.beat / TRILL_PER_BEAT).max(1) {
                let upper = neighbour(p, self.key, true);
                for (i, (start, end)) in trill_notes(sounding, self.beat).into_iter().enumerate() {
                    let key = if i % 2 == 0 { main } else { upper };
                    push(out, key, start, end, (tie_in && i == 0, false));
                    if key == upper
                        && let Some(note) = out.last_mut()
                    {
                        note.vel = note.vel.saturating_sub(TRILL_UPPER_LIGHTER).max(1);
                        note.lighter_than = Some(self.vel).filter(|v| *v > note.vel);
                    }
                }
                return;
            }
            if self.turn && sounding >= 4 {
                let q = sounding / 4;
                let keys = [
                    neighbour(p, self.key, true),
                    main,
                    neighbour(p, self.key, false),
                    main,
                ];
                for (i, key) in keys.into_iter().enumerate() {
                    let i = i as i64;
                    let end = if i == 3 { sounding } else { (i + 1) * q };
                    push(out, key, i * q, end, (false, i == 3 && self.tie_out));
                }
                return;
            }
            if self.mordent && sounding > 2 * o {
                push(out, main, 0, o, (tie_in, false));
                push(out, neighbour(p, self.key, false), o, 2 * o, (false, false));
                push(out, main, 2 * o, sounding, (false, self.tie_out));
                return;
            }
        }
        let mut pitches = self.pitches.clone();
        pitches.sort_by_key(|p| p.semitone());
        for (i, p) in pitches.into_iter().enumerate() {
            let start = (self.arp * i as i64).min(sounding - 1);
            push(
                out,
                midi_key(p),
                start,
                sounding,
                (tie_in && start == 0, self.tie_out),
            );
        }
    }
}

/// One voice's dynamics, hairpins, slurs and trill lines, by score position.
struct VoiceDynamics {
    /// `(position, dynamic)`, from notes and the `dyn:` line, in order.
    points: Vec<(Fraction, Dynamic)>,
    hairpins: Vec<(Fraction, Fraction, bool)>,
    slurs: Vec<(Fraction, Fraction)>,
    trills: Vec<(Fraction, Fraction)>,
}

impl VoiceDynamics {
    fn new(w: &Writer, (staff, voice): VoiceKey) -> VoiceDynamics {
        let score = w.score;
        let mut points = Vec::new();
        for (b, bar) in score.bars().iter().enumerate() {
            for v in bar
                .voices
                .iter()
                .filter(|v| v.staff == staff && v.number == voice)
            {
                for id in v.events() {
                    let event = score.event(id);
                    if let Some(d) = event.dynamic.or(event.reminder) {
                        points.push((w.timing.event(id).score_onset, d));
                    }
                }
                for (offset, d) in &v.dynamics {
                    points.push((w.timing.bar_onset(b) + *offset, *d));
                }
            }
        }
        points.sort_by_key(|(p, _)| *p);
        let end_of_score = w
            .score
            .bars()
            .len()
            .checked_sub(1)
            .map_or(Fraction::ZERO, |last| {
                w.timing.bar_onset(last) + score.bars()[last].length()
            });
        let pos = |a: Anchor| match a {
            Anchor::Event(id) => w.timing.event(id).score_onset,
            Anchor::Beat { bar, offset, .. } => w.timing.bar_onset(bar) + offset,
            Anchor::Before(_) => Fraction::ZERO,
        };
        let mine = |a: Anchor| match a {
            Anchor::Event(id) => {
                let at = score.event(id).at;
                at.staff == staff && at.voice == voice
            }
            Anchor::Beat {
                scope: BeatScope::Voice { staff: s, voice: v },
                ..
            } => s == staff && v == voice,
            Anchor::Before(
                SpanLine::Notes { staff: s, voice: v } | SpanLine::Dyn { staff: s, voice: v },
            ) => s == staff && v == voice,
            _ => false,
        };
        let (mut hairpins, mut slurs, mut trills) = (Vec::new(), Vec::new(), Vec::new());
        for span in score.spans() {
            if !mine(span.start) {
                continue;
            }
            let range = (pos(span.start), span.end.map_or(end_of_score, pos));
            let through = match span.end {
                Some(Anchor::Event(id)) => pos(Anchor::Event(id)) + w.timing.event(id).length,
                _ => range.1,
            };
            match span.kind {
                SpanKind::Cresc => hairpins.push((range.0, through, true)),
                SpanKind::Dim => hairpins.push((range.0, through, false)),
                SpanKind::Slur => slurs.push(range),
                SpanKind::Trill => trills.push(range),
                _ => {}
            }
        }
        VoiceDynamics {
            points,
            hairpins,
            slurs,
            trills,
        }
    }

    /// The level in force just before `pos`, and the point at `pos` if any.
    fn level(&self, pos: Fraction) -> (u8, Option<Dynamic>) {
        let mut level = DEFAULT_VELOCITY;
        let mut at = None;
        for &(p, d) in &self.points {
            if p > pos {
                break;
            }
            if p == pos {
                at = Some(d);
                continue;
            }
            level = match d {
                Dynamic::Fp => velocity(Dynamic::P),
                d if is_accent(d) => level,
                d => velocity(d),
            };
        }
        (level, at)
    }

    fn plain(&self, pos: Fraction, own: Option<Dynamic>) -> u8 {
        let (level, at) = self.level(pos);
        match own.or(at) {
            Some(d) => velocity(d),
            None => level,
        }
    }

    fn at(&self, pos: Fraction, own: Option<Dynamic>, marks: &[Mark]) -> u8 {
        let mut vel = f64::from(self.plain(pos, own));
        if own.or(self.level(pos).1).is_none()
            && let Some(&(s, e, up)) = self.hairpins.iter().find(|(s, e, _)| *s < pos && pos < *e)
        {
            let from = f64::from(self.plain(s, None));
            let to = self
                .points
                .iter()
                .find(|(p, _)| *p >= e)
                .map(|(_, d)| f64::from(velocity(*d)))
                .unwrap_or_else(|| f64::from(step(self.plain(s, None), up)));
            let at = ((pos - s) / (e - s)).to_f64();
            vel = from + (to - from) * at;
        }
        if marks.contains(&Mark::Acc) {
            vel += 16.0;
        }
        if marks.contains(&Mark::Marc) {
            vel += 24.0;
        }
        vel.round().clamp(1.0, 127.0) as u8
    }

    /// How much of its written length a note sounds; `sustained` for an
    /// instrument whose notes join by default (bowed, blown, sung).
    fn gate(
        &self,
        pos: Fraction,
        marks: &[Mark],
        connector: Option<Connector>,
        sustained: bool,
    ) -> f64 {
        let legato = self.slurs.iter().any(|(s, e)| *s <= pos && pos < *e);
        let mut gate: f64 = if legato || sustained || marks.contains(&Mark::Ten) {
            1.0
        } else {
            0.9
        };
        for (mark, g) in [
            (Mark::Stacc, 0.5),
            (Mark::Stacciss, 0.25),
            (Mark::Marc, 0.75),
        ] {
            if marks.contains(&mark) {
                gate = gate.min(g);
            }
        }
        if matches!(connector, Some(Connector::Port | Connector::Gliss)) {
            gate = 1.0;
        }
        gate
    }

    fn trill(&self, pos: Fraction) -> bool {
        self.trills.iter().any(|(s, e)| *s <= pos && pos <= *e)
    }
}

/// The next level up or down from `vel`.
fn step(vel: u8, up: bool) -> u8 {
    if up {
        LEVELS.iter().copied().find(|&l| l > vel).unwrap_or(127)
    } else {
        LEVELS
            .iter()
            .rev()
            .copied()
            .find(|&l| l < vel)
            .unwrap_or(LEVELS[0])
    }
}

/// Each tremolo group's first event, with its second and speed, and the
/// set of second events, which sound within the first's.
fn alternations(
    score: &Score,
) -> (
    HashMap<EventId, (EventId, Tremolo)>,
    std::collections::HashSet<EventId>,
) {
    fn walk(
        items: &[VoiceItem],
        pairs: &mut HashMap<EventId, (EventId, Tremolo)>,
        seconds: &mut std::collections::HashSet<EventId>,
    ) {
        for item in items {
            if let VoiceItem::Tuplet(t) = item {
                let ids: Vec<EventId> = t
                    .items
                    .iter()
                    .filter_map(|i| match i {
                        VoiceItem::Event(id) => Some(*id),
                        _ => None,
                    })
                    .collect();
                match (t.tremolo, &ids[..]) {
                    (Some(tremolo), [a, b]) => {
                        pairs.insert(*a, (*b, tremolo));
                        seconds.insert(*b);
                    }
                    _ => walk(&t.items, pairs, seconds),
                }
            }
        }
    }
    let mut pairs = HashMap::new();
    let mut seconds = std::collections::HashSet::new();
    for bar in score.bars() {
        for voice in &bar.voices {
            walk(&voice.items, &mut pairs, &mut seconds);
        }
    }
    (pairs, seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_signatures_alter_steps() {
        let key = |s: &str| s.parse::<Key>().unwrap();
        assert_eq!(key_alter(key("D"), Step::F), 1);
        assert_eq!(key_alter(key("D"), Step::C), 1);
        assert_eq!(key_alter(key("D"), Step::G), 0);
        assert_eq!(key_alter(key("Bb"), Step::B), -1);
        assert_eq!(key_alter(key("Bb"), Step::E), -1);
        assert_eq!(key_alter(key("Bb"), Step::A), 0);
        assert_eq!(key_alter(key("C"), Step::F), 0);
    }

    #[test]
    fn lengths_become_time_signatures() {
        let f = Fraction::new;
        assert_eq!(time_signature(f(1, 1), f(1, 4)), (4, 2));
        assert_eq!(time_signature(f(1, 4), f(1, 4)), (1, 2));
        assert_eq!(time_signature(f(3, 8), f(1, 4)), (3, 3));
        assert_eq!(time_signature(f(6, 8), f(1, 8)), (6, 3));
    }

    #[test]
    fn instruments_past_fifteen_share_channels() {
        let mut programs = vec![1; 15];
        programs.push(1);
        programs.push(41);
        let ch = channels(&programs, &[]);
        assert!(!ch.contains(&9));
        assert_eq!(ch[15], ch[0]);
        let ch = channels(&[1, 1, 41], &[false, true, false]);
        assert_eq!(ch, vec![0, 9, 1]);
    }
}
