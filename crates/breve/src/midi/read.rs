//! A Standard MIDI File read as Breve (story 031): quantised, split into
//! staves, voices and chords, and spelled. The rules are in `docs/midi.md`.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt;

use midly::{MetaMessage, MidiMessage, Smf, Timing as SmfTiming, TrackEventKind};

use super::program_extension;
use super::sounds::{GM_NAMES, PIANO, PIZZICATO, is_voice, program_in};
use super::write::{LEVELS, key_alter};
use crate::import::{Import, Skipped};
use crate::model::{
    Accidental, Anchor, Clef, Connector, Duration, Dynamic, EventId, EventKind, EventSpec,
    Fraction, Header, Hit, Key, Lyric, Marker, Meter, Pitch, ScoreBuilder, Sound, Span, SpanKind,
    StaffId, Step, Technique, TempoItem, Value,
};
use crate::percussion::{HitIn, Kit};
use crate::spell::{BarContext, SpellKind, spell};
use crate::validate::validate;

/// How notes are quantised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadOptions {
    /// The plain grid notes snap to: 1/16 by default, 1/32 for finer rhythms.
    pub grid: Fraction,
    /// Whether a beat may be read as a `3:2` triplet when it fits better.
    pub triplets: bool,
}

impl Default for ReadOptions {
    fn default() -> ReadOptions {
        ReadOptions {
            grid: Fraction::new(1, 16),
            triplets: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    NotMidi(String),
    /// A type 2 file: independent sequences, not one score.
    Sequential,
    /// No notes.
    Empty,
    /// A grid that is not a value from 1/1 to 1/128.
    Grid(Fraction),
    /// What was read breaks a rule Breve checks; each message is one rule.
    Invalid(Vec<String>),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::NotMidi(e) => write!(f, "not a Standard MIDI File: {e}"),
            ReadError::Sequential => f.write_str("a type 2 MIDI file holds separate sequences"),
            ReadError::Empty => f.write_str("the file has no notes Breve can write"),
            ReadError::Grid(g) => write!(f, "the grid {g} is not a value from 1/1 to 1/128"),
            ReadError::Invalid(why) => write!(f, "the score read is not valid: {}", why.join("; ")),
        }
    }
}

impl std::error::Error for ReadError {}

fn invalid(e: impl ToString) -> ReadError {
    ReadError::Invalid(vec![e.to_string()])
}

/// Reads a type 0 or type 1 file.
pub fn read(bytes: &[u8], options: &ReadOptions) -> Result<Import, ReadError> {
    let g = options.grid;
    if g.numer() != 1 || !(1..=128).contains(&g.denom()) || !(g.denom() as u64).is_power_of_two() {
        return Err(ReadError::Grid(g));
    }
    let smf = Smf::parse(bytes).map_err(|e| ReadError::NotMidi(e.to_string()))?;
    let mut reader = Reader::load(&smf, *options)?;
    reader.lay_out_bars();
    reader.build()
}

#[derive(Clone, Debug)]
struct RawNote {
    on: Fraction,
    off: Fraction,
    key: u8,
    vel: u8,
}

#[derive(Debug, Default)]
struct Source {
    name: Option<String>,
    channel: u8,
    notes: Vec<RawNote>,
    programs: Vec<(Fraction, u8)>,
    pedal: Vec<(Fraction, bool)>,
    lyrics: Vec<(Fraction, String)>,
}

#[derive(Clone, Debug)]
struct BarOut {
    start: Fraction,
    meter: Meter,
    len: Option<Fraction>,
    number: u32,
    key: Key,
    /// A time signature starts here.
    signed: bool,
}

impl BarOut {
    fn length(&self) -> Fraction {
        self.len.unwrap_or_else(|| self.meter.bar_length())
    }

    fn end(&self) -> Fraction {
        self.start + self.length()
    }
}

/// A note or chord after quantising.
#[derive(Clone, Debug)]
struct Chord {
    on: Fraction,
    off: Fraction,
    keys: Vec<u8>,
    vel: u8,
}

struct StaffIn {
    part: Option<String>,
    clef: Clef,
    raw: Vec<RawNote>,
}

struct InstrumentIn {
    /// Channel 10's drums, placed.
    drums: Option<Kit>,
    short: String,
    name: String,
    program: u8,
    /// The first of its sources, which reports what is dropped.
    source: usize,
    /// Every track or channel it was read from.
    sources: Vec<usize>,
    staves: Vec<StaffIn>,
}

/// A staff as it will be written.
struct Plan {
    drums: Option<Kit>,
    staff: StaffId,
    instrument: usize,
    /// Per bar, which beats are triplets.
    triplets: Vec<Vec<bool>>,
    chords: Vec<Chord>,
    /// Chord indexes, per voice, in order.
    voices: Vec<Vec<usize>>,
}

/// A stretch of a voice in a bar: a chord, or a rest.
#[derive(Clone, Debug)]
struct Piece {
    start: Fraction,
    end: Fraction,
    chord: Option<usize>,
    tie_in: bool,
    tie_out: bool,
}

/// An event written, for pedals and lyrics: `(id, plan, voice, bar, onset)`.
type Placed = (EventId, usize, usize, usize, Fraction);

struct Reader {
    options: ReadOptions,
    sources: Vec<Source>,
    title: Option<String>,
    tempos: Vec<(Fraction, f64)>,
    meters: Vec<(Fraction, u8, u8)>,
    keys: Vec<(Fraction, i8, bool)>,
    bars: Vec<BarOut>,
    /// What was dropped: `(element, position, source)`.
    pending: Vec<(String, Option<Fraction>, Option<usize>)>,
    end: Fraction,
}

fn floor(f: Fraction) -> i64 {
    f.numer().div_euclid(f.denom())
}

fn int(n: i64) -> Fraction {
    Fraction::from_integer(n)
}

fn round_to(x: Fraction, origin: Fraction, grid: Fraction) -> Fraction {
    origin + grid * int(floor((x - origin) / grid + Fraction::new(1, 2)))
}

fn compound(m: Meter) -> bool {
    m.count() > 3 && m.count().is_multiple_of(3)
}

/// The beat a triplet may fill: the unit of a simple meter.
fn simple_beat(m: Meter) -> Option<Fraction> {
    (!compound(m)).then(|| m.unit().length())
}

fn beat_of(m: Meter) -> Fraction {
    if compound(m) {
        m.unit().length() * int(3)
    } else {
        m.unit().length()
    }
}

/// The key with `fifths` sharps (or flats, negative), major or minor.
fn key_of(fifths: i32, minor: bool) -> Key {
    const MAJOR: [&str; 15] = [
        "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
    ];
    const MINOR: [&str; 15] = [
        "Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "C#m", "G#m", "D#m",
        "A#m",
    ];
    let i = (fifths.clamp(-7, 7) + 7) as usize;
    (if minor { MINOR[i] } else { MAJOR[i] })
        .parse()
        .expect("a key from the table")
}

fn clef_for(raw: &[RawNote]) -> Clef {
    let mut keys: Vec<u8> = raw.iter().map(|n| n.key).collect();
    keys.sort();
    match keys.get(keys.len() / 2) {
        Some(&k) if k < 60 => Clef::Bass,
        _ => Clef::Treble,
    }
}

/// A Breve name from an instrument's name: capital first, letters and digits.
fn short_name(name: &str, index: usize, taken: &[String]) -> String {
    let mut short: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
    short.truncate(12);
    match short.chars().next() {
        Some(c) if c.is_ascii_uppercase() => {}
        Some(c) if c.is_ascii_lowercase() => {
            short = c.to_ascii_uppercase().to_string() + &short[1..];
        }
        _ => short = format!("P{}", index + 1),
    }
    let base = short.clone();
    let mut n = 2;
    while taken.contains(&short) {
        short = format!("{base}{n}");
        n += 1;
    }
    short
}

/// A track's name, unless it only marks the track: a conductor track's
/// (`control track`, `Track 0`), a number word (`one`, `twelve`), a hand
/// (`rh`, `up`), or a LilyPond staff's identifier, which ends in `:`
/// (`harpsichordUp:`). Without one, an instrument takes its program's name.
fn named(raw: &str) -> Option<String> {
    let name = raw.trim();
    if name.is_empty() || name.contains(':') {
        return None;
    }
    let plain = name.to_lowercase();
    const PLACEHOLDERS: [&str; 22] = [
        "control track",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "up",
        "down",
        "upper",
        "lower",
        "rh",
        "lh",
        "right",
        "left",
        "untitled",
    ];
    let is_track = plain
        .strip_prefix("track")
        .is_some_and(|n| n.trim().chars().all(|c| c.is_ascii_digit()));
    (!PLACEHOLDERS.contains(&plain.as_str()) && !is_track).then(|| name.to_owned())
}

/// A short name for a General MIDI program: its last word, without the
/// parenthesised part (`Piano`, `Bass`, `Strings`).
fn gm_short(program: u8) -> String {
    let name = GM_NAMES[usize::from(program) - 1];
    let name = name.split(" (").next().unwrap_or(name);
    name.split(' ')
        .rev()
        .find(|w| w.starts_with(|c: char| c.is_ascii_alphabetic()))
        .unwrap_or(name)
        .to_owned()
}

/// The dynamic whose velocity in story 030's table is nearest.
fn dynamic_of(vel: u8) -> Dynamic {
    const DYNAMICS: [Dynamic; 10] = [
        Dynamic::Pppp,
        Dynamic::Ppp,
        Dynamic::Pp,
        Dynamic::P,
        Dynamic::Mp,
        Dynamic::Mf,
        Dynamic::F,
        Dynamic::Ff,
        Dynamic::Fff,
        Dynamic::Ffff,
    ];
    let i = (0..LEVELS.len())
        .min_by_key(|&i| (i32::from(LEVELS[i]) - i32::from(vel)).abs())
        .unwrap();
    DYNAMICS[i]
}

/// Lengths as written values, longest first, each plain or single-dotted.
fn plain_values(mut length: Fraction) -> Option<Vec<Duration>> {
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

/// The rules of `docs/midi.md`: the key's spelling, the raised sixth and
/// seventh in minor, then the line's direction, then the key's side.
fn spell_pitch(key: u8, k: Key, previous: Option<u8>) -> Pitch {
    let pc = i32::from(key % 12);
    let natural = |s: Step| [0, 2, 4, 5, 7, 9, 11][s.index() as usize];
    let in_key = |s: Step| natural(s) + key_alter(k, s);
    let pick = |s: Step, alter: i32| (s, alter);
    let found = Step::ALL
        .iter()
        .find(|&&s| in_key(s).rem_euclid(12) == pc)
        .map(|&s| pick(s, key_alter(k, s)))
        .or_else(|| {
            if !k.is_minor() {
                return None;
            }
            let tonic = k.tonic().index() as usize;
            [5, 6].iter().find_map(|&d| {
                let s = Step::ALL[(tonic + d) % 7];
                (((in_key(s) + 1).rem_euclid(12)) == pc).then(|| pick(s, key_alter(k, s) + 1))
            })
        })
        .or_else(|| {
            let rising = previous.map(|p| key > p)?;
            let neighbour = if rising { pc - 1 } else { pc + 1 };
            Step::ALL
                .iter()
                .find(|&&s| in_key(s).rem_euclid(12) == neighbour.rem_euclid(12))
                .map(|&s| pick(s, key_alter(k, s) + if rising { 1 } else { -1 }))
        })
        .unwrap_or_else(|| {
            if let Some(&s) = Step::ALL.iter().find(|&&s| natural(s) == pc) {
                return (s, 0);
            }
            let sharp = k.fifths() >= 0;
            let s = Step::ALL
                .iter()
                .copied()
                .find(|&s| natural(s) == if sharp { pc - 1 } else { pc + 1 })
                .expect("a black key has natural neighbours");
            (s, if sharp { 1 } else { -1 })
        });
    pitch(key, found.0, found.1)
}

fn pitch(key: u8, step: Step, alter: i32) -> Pitch {
    let natural = [0, 2, 4, 5, 7, 9, 11][step.index() as usize];
    let octave = (i32::from(key) - natural - alter).div_euclid(12) - 1;
    let accidental = match alter {
        -2 => Some(Accidental::DoubleFlat),
        -1 => Some(Accidental::Flat),
        1 => Some(Accidental::Sharp),
        2 => Some(Accidental::DoubleSharp),
        _ => None,
    };
    Pitch::new(step, accidental, octave.clamp(0, 9) as u8).expect("octave in range")
}

/// A chord's keys spelled, no two on one letter (rule 5).
fn spell_chord(keys: &[u8], k: Key, previous: Option<u8>) -> Vec<Pitch> {
    let mut out: Vec<Pitch> = Vec::new();
    for &key in keys {
        let mut p = spell_pitch(key, k, previous);
        if out
            .last()
            .is_some_and(|q| q.step() == p.step() && q.octave() == p.octave())
        {
            let alter = p.accidental().map_or(0, Accidental::alter);
            let up = Step::ALL[(p.step().index() as usize + 1) % 7];
            let natural_up = [0, 2, 4, 5, 7, 9, 11][up.index() as usize];
            let pc = i32::from(key % 12);
            let need = (pc - natural_up + 6).rem_euclid(12) - 6;
            if need.abs() <= 2 {
                p = pitch(key, up, need);
            } else {
                p = pitch(key, p.step(), alter);
            }
        }
        out.push(p);
    }
    out
}

fn chords_of(notes: &[(Fraction, Fraction, u8, u8)]) -> Vec<Chord> {
    let mut by: BTreeMap<(Fraction, Fraction), Chord> = BTreeMap::new();
    for &(on, off, key, vel) in notes {
        let c = by.entry((on, off)).or_insert(Chord {
            on,
            off,
            keys: Vec::new(),
            vel: 0,
        });
        if !c.keys.contains(&key) {
            c.keys.push(key);
        }
        c.vel = c.vel.max(vel);
    }
    let mut out: Vec<Chord> = by.into_values().collect();
    for c in &mut out {
        c.keys.sort();
    }
    out.sort_by(|a, b| {
        (a.on, std::cmp::Reverse(a.keys.last()), a.off).cmp(&(
            b.on,
            std::cmp::Reverse(b.keys.last()),
            b.off,
        ))
    });
    out
}

/// Each chord to the lowest voice free at its onset, up to four; returns the
/// positions where a note was cut to fit.
fn voices_of(chords: &mut [Chord]) -> (Vec<Vec<usize>>, Vec<Fraction>) {
    let mut voices: Vec<Vec<usize>> = Vec::new();
    let mut cut = Vec::new();
    for c in 0..chords.len() {
        let on = chords[c].on;
        let free = voices
            .iter()
            .position(|v| v.last().is_none_or(|&l| chords[l].off <= on));
        match free {
            Some(v) => voices[v].push(c),
            None if voices.len() < 4 => voices.push(vec![c]),
            None => {
                let v = (0..voices.len())
                    .min_by_key(|&v| chords[*voices[v].last().unwrap()].off)
                    .unwrap();
                let last = *voices[v].last().unwrap();
                cut.push(on);
                if chords[last].on < on {
                    chords[last].off = on;
                    voices[v].push(c);
                } else {
                    let keys = chords[c].keys.clone();
                    let l = &mut chords[last];
                    l.keys.extend(keys);
                    l.keys.sort();
                    l.keys.dedup();
                }
            }
        }
    }
    (voices, cut)
}

impl Reader {
    fn load(smf: &Smf, options: ReadOptions) -> Result<Reader, ReadError> {
        let per_whole = match smf.header.timing {
            SmfTiming::Metrical(ppq) => 4 * i64::from(ppq.as_int().max(1)),
            SmfTiming::Timecode(fps, sub) => 2 * i64::from(fps.as_int()) * i64::from(sub.max(1)),
        };
        let at = |tick: u64| Fraction::new(tick as i64, per_whole);
        let mut r = Reader {
            options,
            sources: Vec::new(),
            title: None,
            tempos: Vec::new(),
            meters: Vec::new(),
            keys: Vec::new(),
            bars: Vec::new(),
            pending: Vec::new(),
            end: Fraction::ZERO,
        };
        let by_channel = match smf.header.format {
            midly::Format::Sequential => return Err(ReadError::Sequential),
            midly::Format::SingleTrack => true,
            midly::Format::Parallel => false,
        };
        for (t, track) in smf.tracks.iter().enumerate() {
            let mut tick: u64 = 0;
            let mut name: Option<String> = None;
            let mut by_ch: BTreeMap<u8, Source> = BTreeMap::new();
            let mut open: HashMap<(u8, u8), VecDeque<(Fraction, u8)>> = HashMap::new();
            let mut lyrics = Vec::new();
            for e in track {
                tick += u64::from(e.delta.as_int());
                let pos = at(tick);
                r.end = r.end.max(pos);
                let mut skip = |what: &str| r.pending.push((what.to_owned(), Some(pos), None));
                match e.kind {
                    TrackEventKind::Midi { channel, message } => {
                        let ch = channel.as_int();
                        let src = by_ch.entry(ch).or_insert_with(|| Source {
                            channel: ch,
                            ..Source::default()
                        });
                        match message {
                            MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => open
                                .entry((ch, key.as_int()))
                                .or_default()
                                .push_back((pos, vel.as_int())),
                            MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                                if let Some((on, vel)) = open
                                    .get_mut(&(ch, key.as_int()))
                                    .and_then(VecDeque::pop_front)
                                {
                                    src.notes.push(RawNote {
                                        on,
                                        off: pos,
                                        key: key.as_int(),
                                        vel,
                                    });
                                }
                            }
                            MidiMessage::ProgramChange { program } => {
                                src.programs.push((pos, program.as_int() + 1))
                            }
                            MidiMessage::Controller { controller, value } => {
                                match controller.as_int() {
                                    64 => src.pedal.push((pos, value.as_int() >= 64)),
                                    0 | 6 | 7 | 10 | 32 | 38 | 100 | 101 | 121 => {}
                                    c => skip(&format!("controller {c}")),
                                }
                            }
                            MidiMessage::PitchBend { .. } => skip("pitch bend"),
                            MidiMessage::Aftertouch { .. }
                            | MidiMessage::ChannelAftertouch { .. } => skip("aftertouch"),
                        }
                    }
                    TrackEventKind::Meta(m) => match m {
                        MetaMessage::TrackName(b) => name = named(&String::from_utf8_lossy(b)),
                        MetaMessage::Tempo(us) => r
                            .tempos
                            .push((pos, 60_000_000.0 / f64::from(us.as_int().max(1)))),
                        MetaMessage::TimeSignature(n, d, _, _) => r.meters.push((pos, n, d)),
                        MetaMessage::KeySignature(f, minor) => r.keys.push((pos, f, minor)),
                        MetaMessage::Lyric(b) => {
                            lyrics.push((pos, String::from_utf8_lossy(b).trim().to_owned()))
                        }
                        MetaMessage::EndOfTrack
                        | MetaMessage::InstrumentName(_)
                        | MetaMessage::MidiChannel(_)
                        | MetaMessage::MidiPort(_) => {}
                        MetaMessage::Text(_) => skip("text"),
                        MetaMessage::Marker(_) => skip("marker"),
                        MetaMessage::Copyright(_) => skip("copyright"),
                        _ => skip("meta event"),
                    },
                    TrackEventKind::SysEx(_) | TrackEventKind::Escape(_) => skip("sysex"),
                }
            }
            for ((ch, key), left) in open {
                let src = by_ch.get_mut(&ch).expect("opened on its channel");
                for (on, vel) in left {
                    src.notes.push(RawNote {
                        on,
                        off: at(tick),
                        key,
                        vel,
                    });
                }
            }
            let with_notes: Vec<u8> = by_ch
                .iter()
                .filter(|(_, s)| !s.notes.is_empty())
                .map(|(c, _)| *c)
                .collect();
            if t == 0 && (with_notes.is_empty() || by_channel) {
                r.title = name.clone().filter(|n| !n.is_empty());
            }
            if by_channel {
                for (_, mut src) in by_ch {
                    if !src.notes.is_empty() {
                        src.lyrics = std::mem::take(&mut lyrics);
                        r.sources.push(src);
                    }
                }
            } else if let Some(&channel) = with_notes.first() {
                let mut merged = Source {
                    name: name.clone(),
                    channel,
                    lyrics,
                    ..Source::default()
                };
                for (_, src) in by_ch {
                    merged.notes.extend(src.notes);
                    merged.programs.extend(src.programs);
                    merged.pedal.extend(src.pedal);
                }
                merged.programs.sort_by_key(|p| p.0);
                merged.pedal.sort_by_key(|p| p.0);
                r.sources.push(merged);
            }
        }
        // Channel 10's notes outside General MIDI's percussion map.
        for s in r.sources.iter_mut().filter(|s| s.channel == 9) {
            let before = s.notes.len();
            s.notes.retain(|n| Sound::from_gm(n.key).is_some());
            if s.notes.len() < before {
                r.pending
                    .push(("drum note with no General MIDI sound".into(), None, None));
            }
        }
        r.sources.retain(|s| !s.notes.is_empty());
        if r.sources.is_empty() {
            return Err(ReadError::Empty);
        }
        for s in &mut r.sources {
            s.notes.sort_by_key(|a| (a.on, a.key));
            for n in &s.notes {
                r.end = r.end.max(n.off);
            }
        }
        Ok(r)
    }

    fn lay_out_bars(&mut self) {
        let mut meters: Vec<(Fraction, Meter)> = Vec::new();
        for &(pos, n, d) in &self.meters {
            let meter = 1u32
                .checked_shl(u32::from(d))
                .and_then(Value::from_denominator)
                .and_then(|v| Meter::new(u32::from(n), v));
            match meter {
                Some(m) => {
                    meters.retain(|(p, _)| *p != pos);
                    meters.push((pos, m));
                }
                None => self
                    .pending
                    .push(("time signature".into(), Some(pos), None)),
            }
        }
        meters.sort_by_key(|(p, _)| *p);
        if meters.first().is_none_or(|(p, _)| *p > Fraction::ZERO) {
            meters.insert(0, (Fraction::ZERO, Meter::new(4, Value::Quarter).unwrap()));
        }
        let c_major = key_of(0, false);
        let mut pos = Fraction::ZERO;
        let mut bars: Vec<BarOut> = Vec::new();
        while pos < self.end || bars.is_empty() {
            let current = *meters.iter().rev().find(|(p, _)| *p <= pos).unwrap();
            let next = meters.iter().find(|(p, _)| *p > pos).map(|(p, _)| *p);
            let full = current.1.bar_length();
            let len = match next {
                Some(n) if n < pos + full => Some(n - pos),
                _ => None,
            };
            bars.push(BarOut {
                start: pos,
                meter: current.1,
                len,
                number: 0,
                key: c_major,
                signed: current.0 == pos,
            });
            pos = pos + len.unwrap_or(full);
        }
        // A time signature that holds for one bar shorter than the meter
        // around it is a pickup, or a `len=` bar of that meter.
        for i in 0..bars.len() {
            if !(bars[i].signed && bars.get(i + 1).is_some_and(|b| b.signed)) {
                continue;
            }
            let after = bars[i + 1].meter;
            let fits = i == 0 || bars[i - 1].meter == after;
            if fits && bars[i].meter != after && bars[i].length() < after.bar_length() {
                bars[i].len = Some(bars[i].length());
                bars[i].meter = after;
            }
        }
        let pickup = bars.len() > 1 && bars[0].len.is_some_and(|l| l < bars[0].meter.bar_length());
        for (i, b) in bars.iter_mut().enumerate() {
            b.number = i as u32 + u32::from(!pickup);
        }
        let first = match self.keys.iter().find(|(p, _, _)| *p == Fraction::ZERO) {
            Some(&(_, f, m)) => key_of(f.into(), m),
            None if self.keys.is_empty() => self.guess_key(),
            None => c_major,
        };
        let mut keys: Vec<(usize, Key)> = vec![(0, first)];
        for &(pos, f, m) in &self.keys {
            let i = bars.iter().rposition(|b| b.start <= pos).unwrap_or(0);
            keys.retain(|(b, _)| *b != i);
            keys.push((i, key_of(f.into(), m)));
        }
        keys.sort_by_key(|(b, _)| *b);
        for (i, bar) in bars.iter_mut().enumerate() {
            if let Some((_, k)) = keys.iter().rev().find(|(b, _)| *b <= i) {
                bar.key = *k;
            }
        }
        self.bars = bars;
    }

    /// Krumhansl–Schmuckler: the key whose profile best matches how long each
    /// pitch class sounds.
    fn guess_key(&self) -> Key {
        const MAJOR: [f64; 12] = [
            6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
        ];
        const MINOR: [f64; 12] = [
            6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
        ];
        const MAJOR_FIFTHS: [i32; 12] = [0, -5, 2, -3, 4, -1, 6, 1, -4, 3, -2, 5];
        let mut weight = [0.0; 12];
        for s in self.sources.iter().filter(|s| s.channel != 9) {
            for n in &s.notes {
                weight[usize::from(n.key % 12)] += (n.off - n.on).to_f64();
            }
        }
        let corr = |profile: &[f64; 12], tonic: usize| {
            let x: Vec<f64> = (0..12).map(|i| weight[(i + tonic) % 12]).collect();
            let mx = x.iter().sum::<f64>() / 12.0;
            let my = profile.iter().sum::<f64>() / 12.0;
            let (mut num, mut dx, mut dy) = (0.0, 0.0, 0.0);
            for i in 0..12 {
                num += (x[i] - mx) * (profile[i] - my);
                dx += (x[i] - mx).powi(2);
                dy += (profile[i] - my).powi(2);
            }
            if dx == 0.0 {
                0.0
            } else {
                num / (dx * dy).sqrt()
            }
        };
        let mut best = (f64::MIN, 0, false);
        for tonic in 0..12 {
            for (profile, minor) in [(&MAJOR, false), (&MINOR, true)] {
                let c = corr(profile, tonic);
                if c > best.0 + 1e-12 {
                    best = (c, tonic, minor);
                }
            }
        }
        let fifths = MAJOR_FIFTHS[if best.2 { (best.1 + 3) % 12 } else { best.1 }];
        key_of(fifths, best.2)
    }

    fn bar_at(&self, pos: Fraction) -> usize {
        self.bars.iter().rposition(|b| b.start <= pos).unwrap_or(0)
    }

    /// Tracks named `Piano R`, `Piano L` on one channel are one instrument,
    /// as are two keyboard tracks in a row, the higher first, as LilyPond
    /// writes a piano's hands; a piano across middle C is split into `R` and
    /// `L`.
    fn instruments(&self) -> Vec<InstrumentIn> {
        let split = |name: &str| -> Option<(String, String)> {
            let (base, part) = name.rsplit_once(' ')?;
            let mut c = part.chars();
            (c.next()?.is_ascii_uppercase() && c.all(|c| c.is_ascii_alphanumeric()))
                .then(|| (base.to_owned(), part.to_owned()))
        };
        let mut out: Vec<InstrumentIn> = Vec::new();
        let mut shorts: Vec<String> = Vec::new();
        let mut i = 0;
        while i < self.sources.len() {
            let s = &self.sources[i];
            if s.channel == 9 {
                let hits: Vec<HitIn> = s
                    .notes
                    .iter()
                    .map(|n| HitIn {
                        sound: Sound::from_gm(n.key),
                        ..HitIn::default()
                    })
                    .collect();
                let kit = crate::percussion::kit(&hits).expect("drum notes");
                let name = s
                    .name
                    .clone()
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "Drum Set".into());
                let short = short_name(&name, out.len(), &shorts);
                shorts.push(short.clone());
                out.push(InstrumentIn {
                    staves: vec![StaffIn {
                        part: None,
                        clef: kit.clef,
                        raw: s.notes.clone(),
                    }],
                    drums: Some(kit),
                    short,
                    name,
                    program: PIANO,
                    source: i,
                    sources: vec![i],
                });
                i += 1;
                continue;
            }
            let program = s.programs.first().map_or(PIANO, |p| p.1);
            let base = s.name.as_deref().and_then(split);
            let mut group = vec![i];
            let keyboard =
                |src: &Source| (1..=8).contains(&src.programs.first().map_or(PIANO, |p| p.1));
            let median = |src: &Source| {
                let mut keys: Vec<u8> = src.notes.iter().map(|n| n.key).collect();
                keys.sort_unstable();
                keys.get(keys.len() / 2).copied().unwrap_or(60)
            };
            let hands = base.is_none()
                && keyboard(s)
                && self.sources.get(i + 1).is_some_and(|next| {
                    keyboard(next)
                        && next.name.as_deref().and_then(split).is_none()
                        && median(s) >= median(next)
                });
            if hands {
                group.push(i + 1);
            }
            if let Some((base, _)) = &base {
                while let Some(next) = self.sources.get(i + group.len()) {
                    match next.name.as_deref().and_then(split) {
                        Some((b, _)) if &b == base && next.channel == s.channel => {
                            group.push(i + group.len())
                        }
                        _ => break,
                    }
                }
            }
            let (name, staves, short_from) = if group.len() > 1 {
                let staves = group
                    .iter()
                    .enumerate()
                    .map(|(k, &g)| {
                        let raw = self.sources[g].notes.clone();
                        let part = if hands {
                            Some(if k == 0 { "R" } else { "L" }.to_owned())
                        } else {
                            self.sources[g].name.as_deref().and_then(split).map(|p| p.1)
                        };
                        StaffIn {
                            part,
                            clef: clef_for(&raw),
                            raw,
                        }
                    })
                    .collect();
                match base {
                    Some((name, _)) => (name.clone(), staves, name),
                    None => (
                        s.name
                            .clone()
                            .unwrap_or_else(|| GM_NAMES[usize::from(program) - 1].to_owned()),
                        staves,
                        s.name.clone().unwrap_or_else(|| gm_short(program)),
                    ),
                }
            } else {
                let name = s.name.clone().filter(|n| !n.is_empty());
                let short_from = name.clone().unwrap_or_else(|| gm_short(program));
                let name = name.unwrap_or_else(|| GM_NAMES[usize::from(program) - 1].to_owned());
                let raw = s.notes.clone();
                let across = raw.iter().any(|n| n.key < 60) && raw.iter().any(|n| n.key >= 60);
                let staves = if (1..=8).contains(&program) && across {
                    let (r, l): (Vec<_>, Vec<_>) = raw.into_iter().partition(|n| n.key >= 60);
                    vec![
                        StaffIn {
                            part: Some("R".into()),
                            clef: Clef::Treble,
                            raw: r,
                        },
                        StaffIn {
                            part: Some("L".into()),
                            clef: Clef::Bass,
                            raw: l,
                        },
                    ]
                } else {
                    vec![StaffIn {
                        part: None,
                        clef: clef_for(&raw),
                        raw,
                    }]
                };
                (name, staves, short_from)
            };
            let short = short_name(&short_from, out.len(), &shorts);
            shorts.push(short.clone());
            out.push(InstrumentIn {
                drums: None,
                short,
                name,
                program,
                source: i,
                sources: group.clone(),
                staves,
            });
            i += group.len();
        }
        out
    }

    /// The triplet beat a position is in, if any.
    fn triplet_at(&self, triplets: &[Vec<bool>], pos: Fraction) -> Option<(Fraction, Fraction)> {
        let b = self.bar_at(pos);
        let bar = &self.bars[b];
        let beat = simple_beat(bar.meter)?;
        let k = floor((pos - bar.start) / beat);
        let on = triplets
            .get(b)
            .and_then(|t| t.get(usize::try_from(k).ok()?))
            .copied();
        on.unwrap_or(false).then(|| {
            let s = bar.start + beat * int(k);
            (s, s + beat)
        })
    }

    fn snap(&self, triplets: &[Vec<bool>], x: Fraction) -> Fraction {
        let g = self.options.grid;
        let bar = &self.bars[self.bar_at(x)];
        let plain = round_to(x, bar.start, g);
        match self
            .triplet_at(triplets, x)
            .or_else(|| self.triplet_at(triplets, plain))
        {
            Some((s, e)) => round_to(x, s, g * Fraction::new(2, 3)).clamp(s, e),
            None => plain,
        }
    }

    /// Which beats of each bar are triplets, from a staff's onsets: those
    /// whose onsets sit at least twice as close to a third-of-the-grid grid.
    fn triplet_beats(&self, raw: &[RawNote]) -> Vec<Vec<bool>> {
        let g = self.options.grid;
        let tg = g * Fraction::new(2, 3);
        let half = g / int(2);
        self.bars
            .iter()
            .map(|bar| {
                let Some(beat) = simple_beat(bar.meter).filter(|_| self.options.triplets) else {
                    return Vec::new();
                };
                (0..floor(bar.length() / beat))
                    .map(|k| {
                        let s = bar.start + beat * int(k);
                        let onsets: Vec<Fraction> = raw
                            .iter()
                            .map(|n| n.on)
                            .filter(|&o| o >= s - half && o < s + beat - half)
                            .collect();
                        let err = |grid: Fraction| -> f64 {
                            onsets
                                .iter()
                                .map(|&o| {
                                    (o - round_to(o, s, grid).clamp(s, s + beat)).to_f64().abs()
                                })
                                .sum()
                        };
                        let (plain, trip) = (err(g), err(tg));
                        plain > 1e-9 && trip * 2.0 < plain
                    })
                    .collect()
            })
            .collect()
    }

    /// Onsets to the grid; ends to the next onset, beat or barline when they
    /// fall just short of it, else to the grid.
    fn quantise(
        &self,
        raw: &[RawNote],
        triplets: &[Vec<bool>],
    ) -> Vec<(Fraction, Fraction, u8, u8)> {
        let mut notes: Vec<(Fraction, Fraction, u8, u8)> = raw
            .iter()
            .map(|n| (self.snap(triplets, n.on), n.off, n.key, n.vel))
            .collect();
        notes.sort_by_key(|a| (a.0, a.2));
        let mut onsets: Vec<Fraction> = notes.iter().map(|n| n.0).collect();
        onsets.dedup();
        for n in &mut notes {
            let (on, raw_off) = (n.0, n.1);
            let raw_len = (raw_off - on).max(Fraction::ZERO);
            let grid = match self.triplet_at(triplets, on) {
                Some(_) => self.options.grid * Fraction::new(2, 3),
                None => self.options.grid,
            };
            let next_onset = onsets.iter().copied().find(|&o| o > on);
            let bar = &self.bars[self.bar_at(raw_off.max(on))];
            let beat = beat_of(bar.meter);
            let k = -floor((bar.start - raw_off) / beat);
            let beat_after = (bar.start + beat * int(k)).min(bar.end());
            let onset_after = onsets.iter().copied().find(|&o| o > on && o >= raw_off);
            let near = [onset_after, Some(beat_after), Some(bar.end())]
                .into_iter()
                .flatten()
                .filter(|&c| c >= raw_off && c > on)
                .min();
            let slack = (grid / int(2)).max(raw_len / int(4));
            let mut off = match near {
                Some(c) if c - raw_off <= slack => c,
                _ => self.snap(triplets, raw_off),
            };
            if let Some(o) = next_onset
                && off > o
                && off - o <= grid
                && o - on >= grid
            {
                off = o;
            }
            if off <= on {
                off = on + grid;
            }
            n.1 = off;
        }
        notes
    }

    /// Channel 10's hits as chords, hands in voice 1 and feet in voice 2.
    /// A hit lasts to the next in its voice, at most a beat, unless the file
    /// holds it longer (decided 2026-12-08).
    fn drum_voices(
        &self,
        raw: &[RawNote],
        triplets: &[Vec<bool>],
    ) -> (Vec<Chord>, Vec<Vec<usize>>) {
        let foot = |n: &RawNote| Sound::from_gm(n.key).is_some_and(Sound::is_foot);
        let (feet, hands): (Vec<RawNote>, Vec<RawNote>) = raw.iter().cloned().partition(foot);
        let mut chords = Vec::new();
        let mut voices = Vec::new();
        for mut part in [hands, feet] {
            if part.is_empty() {
                continue;
            }
            let onsets: Vec<Fraction> = {
                let mut o: Vec<Fraction> = part.iter().map(|n| self.snap(triplets, n.on)).collect();
                o.sort();
                o.dedup();
                o
            };
            for n in &mut part {
                let on = self.snap(triplets, n.on);
                let beat = beat_of(self.bars[self.bar_at(on)].meter);
                let next = onsets.iter().copied().find(|&o| o > on);
                let held = n.off - n.on;
                let mut off = n.on + if held > beat { held } else { beat };
                if let Some(next) = next {
                    off = off.min(next);
                }
                n.off = off.min(self.end.max(on + beat));
            }
            let mut notes = self.quantise(&part, triplets);
            let mut longest: BTreeMap<Fraction, Fraction> = BTreeMap::new();
            for n in &notes {
                let e = longest.entry(n.0).or_insert(n.1);
                *e = (*e).max(n.1);
            }
            for n in &mut notes {
                n.1 = longest[&n.0];
            }
            let from = chords.len();
            chords.extend(chords_of(&notes));
            voices.push((from..chords.len()).collect());
        }
        (chords, voices)
    }

    fn build(mut self) -> Result<Import, ReadError> {
        let instruments = self.instruments();
        let choir = instruments.iter().any(|i| is_voice(&i.name));
        let programs: Vec<(String, u8)> = instruments
            .iter()
            .filter(|i| i.drums.is_none())
            .filter(|i| i.program != program_in(Some(&i.name), &i.short, choir))
            .map(|i| (i.short.clone(), i.program))
            .collect();
        let mut header = Header::new(crate::language_version());
        header.title = self.title.clone();
        if !programs.is_empty() {
            header.extensions.push(program_extension(&programs));
        }
        let mut b = ScoreBuilder::new();
        b.header(header);
        let mut plans: Vec<Plan> = Vec::new();
        for (i, inst) in instruments.iter().enumerate() {
            let staves: Vec<(Option<&str>, Option<Clef>)> = inst
                .staves
                .iter()
                .map(|s| (s.part.as_deref(), Some(s.clef)))
                .collect();
            let ids = b
                .instrument(&inst.short, Some(&inst.name), &staves)
                .map_err(invalid)?;
            if let Some(kit) = &inst.drums {
                for (place, sound) in &kit.added {
                    b.add_sound(ids[0], *place, *sound).map_err(invalid)?;
                }
                let triplets = self.triplet_beats(&inst.staves[0].raw);
                let (chords, voices) = self.drum_voices(&inst.staves[0].raw, &triplets);
                plans.push(Plan {
                    drums: Some(kit.clone()),
                    staff: ids[0],
                    instrument: i,
                    triplets,
                    chords,
                    voices,
                });
                continue;
            }
            for (s, staff) in inst.staves.iter().enumerate() {
                let triplets = self.triplet_beats(&staff.raw);
                let notes = self.quantise(&staff.raw, &triplets);
                let mut chords = chords_of(&notes);
                let (voices, cut) = voices_of(&mut chords);
                for at in cut {
                    self.pending.push((
                        "note cut to fit four voices".into(),
                        Some(at),
                        Some(inst.source),
                    ));
                }
                plans.push(Plan {
                    drums: None,
                    staff: ids[s],
                    instrument: i,
                    triplets,
                    chords,
                    voices,
                });
            }
        }
        let dynamics = self.dynamics(&plans);
        let mut techniques = self.techniques(&plans, &instruments);
        let mut placed: Vec<Placed> = Vec::new();
        let mut previous: HashMap<(usize, usize), u8> = HashMap::new();
        let mut spelled: HashMap<(usize, usize), Vec<Pitch>> = HashMap::new();
        let mut tempo: Option<f64> = None;
        for (bar_index, bar) in self.bars.clone().iter().enumerate() {
            b.bar(bar.number, bar.key, bar.meter, bar.len)
                .map_err(invalid)?;
            for (offset, bpm) in self.tempos_in(bar_index) {
                if tempo.is_none_or(|c| (bpm - c).abs() >= 2.0) {
                    b.tempo(offset, TempoItem::Tempo(bpm.round() as u32))
                        .map_err(invalid)?;
                    tempo = Some(bpm.round());
                }
            }
            let pickup = bar_index == 0 && bar.len.is_some_and(|l| l < bar.meter.bar_length());
            let context = BarContext::new(bar.meter, bar.len, pickup);
            for (p, plan) in plans.iter().enumerate() {
                for v in 0..plan.voices.len().max(1) {
                    let pieces = self.pieces(plan, v, bar, bar_index);
                    let empty = pieces.iter().all(|x| x.chord.is_none());
                    if v > 0 && empty {
                        continue;
                    }
                    b.voice(plan.staff, (v + 1) as u8).map_err(invalid)?;
                    if empty {
                        b.event(EventSpec::new(EventKind::BarRest))
                            .map_err(invalid)?;
                        continue;
                    }
                    let mut dynamic = dynamics.get(&(p, v, bar_index)).copied();
                    for piece in &pieces {
                        let triplet =
                            self.triplet_at(&plan.triplets, piece.start)
                                .filter(|&(s, e)| {
                                    pieces
                                        .iter()
                                        .any(|x| x.chord.is_some() && x.start < e && x.end > s)
                                });
                        let lengths = match triplet {
                            Some(_) => {
                                plain_values((piece.end - piece.start) * Fraction::new(3, 2))
                            }
                            None => {
                                let kind = if piece.chord.is_some() {
                                    SpellKind::Note
                                } else {
                                    SpellKind::Rest
                                };
                                spell(
                                    &context,
                                    piece.start - bar.start,
                                    piece.end - piece.start,
                                    kind,
                                )
                                .ok()
                                .or_else(|| plain_values(piece.end - piece.start))
                            }
                        };
                        let Some(lengths) = lengths else {
                            self.pending.push((
                                "length Breve cannot spell".into(),
                                Some(piece.start),
                                Some(instruments[plan.instrument].source),
                            ));
                            continue;
                        };
                        if let Some((s, _)) = triplet
                            && piece.start == s
                        {
                            b.start_tuplet(3, 2).map_err(invalid)?;
                        }
                        if v == 0 {
                            while let Some(&(at, m)) = techniques[p].first() {
                                if at > piece.start {
                                    break;
                                }
                                b.marker(m).map_err(invalid)?;
                                techniques[p].remove(0);
                            }
                        }
                        let hits: Option<Vec<Hit>> = plan.drums.as_ref().and_then(|kit| {
                            let c = piece.chord?;
                            let mut hits: Vec<Hit> = Vec::new();
                            for key in &plan.chords[c].keys {
                                let h = kit.hit(&HitIn {
                                    sound: Sound::from_gm(*key),
                                    ..HitIn::default()
                                });
                                if let Some(h) = h
                                    && !hits.iter().any(|x| x.place == h.place)
                                {
                                    hits.push(h);
                                }
                            }
                            Some(hits)
                        });
                        let pitches = piece.chord.filter(|_| hits.is_none()).map(|c| {
                            spelled
                                .entry((p, c))
                                .or_insert_with(|| {
                                    let keys = &plan.chords[c].keys;
                                    let prev = previous.get(&(p, v)).copied();
                                    previous.insert((p, v), *keys.last().unwrap());
                                    spell_chord(keys, bar.key, prev)
                                })
                                .clone()
                        });
                        let mut onset = piece.start;
                        for (j, d) in lengths.iter().enumerate() {
                            // A drum hit is not held by a tie: what is left is rest.
                            let hits = hits.as_ref().filter(|_| j == 0 && !piece.tie_in);
                            let kind = match (&pitches, hits) {
                                (None, None) if plan.drums.is_some() && piece.chord.is_some() => {
                                    EventKind::Rest(*d)
                                }
                                (_, Some(hits)) => EventKind::Hit {
                                    hits: hits.clone(),
                                    duration: *d,
                                },
                                (None, None) => EventKind::Rest(*d),
                                (Some(ps), None) if ps.len() == 1 => EventKind::Note {
                                    pitch: ps[0],
                                    duration: *d,
                                },
                                (Some(ps), None) => EventKind::Chord {
                                    pitches: ps.clone(),
                                    duration: *d,
                                },
                            };
                            let sounding = pitches.is_some() || hits.is_some();
                            let mut spec = EventSpec::new(kind);
                            if sounding {
                                if pitches.is_some() && (j + 1 < lengths.len() || piece.tie_out) {
                                    spec = spec.connector(Connector::Tie);
                                }
                                if j == 0
                                    && !piece.tie_in
                                    && let Some(d) = dynamic.take()
                                {
                                    spec = spec.dynamic(d);
                                }
                            }
                            let id = b.event(spec).map_err(invalid)?;
                            if sounding && j == 0 && !piece.tie_in {
                                placed.push((id, p, v, bar_index, onset));
                            }
                            onset = onset
                                + d.length()
                                    * if triplet.is_some() {
                                        Fraction::new(2, 3)
                                    } else {
                                        Fraction::ONE
                                    };
                        }
                        if let Some((_, e)) = triplet
                            && piece.end == e
                        {
                            b.end_tuplet().map_err(invalid)?;
                        }
                    }
                }
            }
        }
        self.pedals(&mut b, &plans, &instruments, &placed)?;
        self.lyrics(&mut b, &plans, &instruments, &placed)?;
        let score = b.build().map_err(invalid)?;
        let problems = validate(&score);
        if !problems.is_empty() {
            return Err(ReadError::Invalid(
                problems
                    .iter()
                    .map(|p| {
                        let bar = score.bars()[p.bar(&score)].number;
                        format!("bar {bar}: {:?} at {:?}", p.kind, p.site)
                    })
                    .collect(),
            ));
        }
        let mut skipped: Vec<Skipped> = Vec::new();
        for (element, at, source) in &self.pending {
            let s = Skipped {
                element: element.clone(),
                bar: at.map(|a| self.bars[self.bar_at(a)].number),
                staff: source.and_then(|s| {
                    let p = plans
                        .iter()
                        .find(|p| instruments[p.instrument].source == s)?;
                    Some(score.staff_label(p.staff))
                }),
                kind: crate::import::Kind::Music,
            };
            if !skipped.contains(&s) {
                skipped.push(s);
            }
        }
        Ok(Import {
            score,
            skipped,
            layout: Default::default(),
        })
    }

    /// Per voice and bar, the dynamic of the median velocity, where it changes.
    fn dynamics(&self, plans: &[Plan]) -> HashMap<(usize, usize, usize), Dynamic> {
        let mut out = HashMap::new();
        for (p, plan) in plans.iter().enumerate() {
            for (v, voice) in plan.voices.iter().enumerate() {
                let mut last = None;
                for bar in 0..self.bars.len() {
                    let mut vels: Vec<u8> = voice
                        .iter()
                        .map(|&c| &plan.chords[c])
                        .filter(|c| self.bar_at(c.on) == bar)
                        .map(|c| c.vel)
                        .collect();
                    if vels.is_empty() {
                        continue;
                    }
                    vels.sort();
                    let d = dynamic_of(vels[vels.len() / 2]);
                    if last != Some(d) {
                        out.insert((p, v, bar), d);
                        last = Some(d);
                    }
                }
            }
        }
        out
    }

    /// `<pizz>` and `<arco>` from program changes after the first, for each
    /// staff's voice 1; other changes are reported.
    fn techniques(
        &mut self,
        plans: &[Plan],
        instruments: &[InstrumentIn],
    ) -> Vec<Vec<(Fraction, Marker)>> {
        let mut out = vec![Vec::new(); plans.len()];
        for (i, inst) in instruments.iter().enumerate() {
            let mut pizz = false;
            let mut changes = Vec::new();
            for &(pos, program) in self.sources[inst.source].programs.iter().skip(1) {
                let marker = if program == PIZZICATO && !pizz {
                    pizz = true;
                    Marker::Technique(Technique::Pizz)
                } else if program == inst.program && pizz {
                    pizz = false;
                    Marker::Technique(Technique::Arco)
                } else {
                    if program != inst.program {
                        self.pending.push((
                            format!("program change {program}"),
                            Some(pos),
                            Some(inst.source),
                        ));
                    }
                    continue;
                };
                changes.push((self.snap(&[], pos).max(Fraction::ZERO), marker));
            }
            for (p, plan) in plans.iter().enumerate() {
                if plan.instrument == i {
                    out[p] = changes.clone();
                }
            }
        }
        out
    }

    /// The bar's tempo changes at grid offsets, the last at each.
    fn tempos_in(&self, bar: usize) -> Vec<(Fraction, f64)> {
        let b = &self.bars[bar];
        let g = self.options.grid;
        let mut out: Vec<(Fraction, f64)> = Vec::new();
        for &(pos, bpm) in &self.tempos {
            if pos < b.start || pos >= b.end() {
                continue;
            }
            let offset = (round_to(pos, b.start, g) - b.start)
                .min(b.length() - g)
                .max(Fraction::ZERO);
            out.retain(|(o, _)| *o != offset);
            out.push((offset, bpm));
        }
        out.sort_by_key(|(o, _)| *o);
        out
    }

    /// A voice's chords and rests in a bar, split at the edges of triplet beats.
    fn pieces(&self, plan: &Plan, v: usize, bar: &BarOut, bar_index: usize) -> Vec<Piece> {
        let edges: Vec<Fraction> = match simple_beat(bar.meter) {
            Some(beat) => plan.triplets[bar_index]
                .iter()
                .enumerate()
                .filter(|(_, t)| **t)
                .flat_map(|(k, _)| {
                    let s = bar.start + beat * int(k as i64);
                    [s, s + beat]
                })
                .collect(),
            None => Vec::new(),
        };
        let cut =
            |start: Fraction, end: Fraction, chord: Option<usize>, tie_in: bool, tie_out: bool| {
                let mut points: Vec<Fraction> = edges
                    .iter()
                    .copied()
                    .filter(|&e| e > start && e < end)
                    .collect();
                points.dedup();
                let mut out = Vec::new();
                let mut s = start;
                for &e in points.iter().chain(std::iter::once(&end)) {
                    out.push(Piece {
                        start: s,
                        end: e,
                        chord,
                        tie_in: if s == start { tie_in } else { true },
                        tie_out: if e == end { tie_out } else { chord.is_some() },
                    });
                    s = e;
                }
                out
            };
        let mut out = Vec::new();
        let mut cursor = bar.start;
        for &c in plan.voices.get(v).map_or(&[][..], Vec::as_slice) {
            let chord = &plan.chords[c];
            if chord.off <= bar.start || chord.on >= bar.end() {
                continue;
            }
            let start = chord.on.max(bar.start).max(cursor);
            let end = chord.off.min(bar.end());
            if start >= end {
                continue;
            }
            if start > cursor {
                out.extend(cut(cursor, start, None, false, false));
            }
            out.extend(cut(
                start,
                end,
                Some(c),
                chord.on < bar.start,
                chord.off > bar.end(),
            ));
            cursor = end;
        }
        if cursor < bar.end() {
            out.extend(cut(cursor, bar.end(), None, false, false));
        }
        out
    }

    /// Each down–up pair of CC64 as `ped(` on the instrument's lowest staff.
    fn pedals(
        &mut self,
        b: &mut ScoreBuilder,
        plans: &[Plan],
        instruments: &[InstrumentIn],
        placed: &[Placed],
    ) -> Result<(), ReadError> {
        for (i, inst) in instruments.iter().enumerate() {
            let staves: Vec<Vec<(Fraction, EventId)>> = (0..plans.len())
                .rev()
                .filter(|&p| plans[p].instrument == i)
                .map(|p| {
                    let mut events: Vec<(Fraction, EventId)> = placed
                        .iter()
                        .filter(|e| e.1 == p && e.2 == 0)
                        .map(|e| (e.4, e.0))
                        .collect();
                    events.sort();
                    events
                })
                .collect();
            let mut down: Option<Fraction> = None;
            let mut pedal: Vec<(Fraction, bool)> = inst
                .sources
                .iter()
                .flat_map(|&s| self.sources[s].pedal.iter().copied())
                .collect();
            pedal.sort_by_key(|p| p.0);
            for &(pos, pressed) in &pedal {
                let pos = round_to(pos, Fraction::ZERO, self.options.grid);
                match (pressed, down) {
                    (true, None) => down = Some(pos),
                    (false, Some(d)) => {
                        down = None;
                        let found = staves.iter().find_map(|events| {
                            let s = events.iter().find(|(o, _)| *o >= d)?;
                            let e = events.iter().rev().find(|(o, _)| *o < pos)?;
                            (s.0 <= e.0).then_some((s, e))
                        });
                        match found {
                            Some((s, e)) => b
                                .span(Span {
                                    kind: SpanKind::Pedal,
                                    place: None,
                                    start: Anchor::Event(s.1),
                                    end: Some(Anchor::Event(e.1)),
                                })
                                .map_err(invalid)?,
                            _ => self
                                .pending
                                .push(("pedal".into(), Some(d), Some(inst.source))),
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Lyric events at a note's onset as its verse 1 syllable; a trailing `-`
    /// joins it to the next.
    fn lyrics(
        &mut self,
        b: &mut ScoreBuilder,
        plans: &[Plan],
        instruments: &[InstrumentIn],
        placed: &[Placed],
    ) -> Result<(), ReadError> {
        let mut sung: Vec<(usize, StaffId, u8)> = Vec::new();
        let mut given: Vec<EventId> = Vec::new();
        for (i, inst) in instruments.iter().enumerate() {
            let lyrics: Vec<(Fraction, String)> = inst
                .sources
                .iter()
                .flat_map(|&s| self.sources[s].lyrics.clone())
                .collect();
            for (pos, text) in lyrics {
                if text.is_empty() {
                    continue;
                }
                let pos = round_to(pos, Fraction::ZERO, self.options.grid);
                let found = placed
                    .iter()
                    .filter(|e| plans[e.1].instrument == i && e.4 == pos)
                    .min_by_key(|e| (e.2, e.1));
                let Some(&(id, p, v, bar, _)) = found else {
                    self.pending
                        .push(("lyric".into(), Some(pos), Some(inst.source)));
                    continue;
                };
                let (text, joined) = match text.strip_suffix('-') {
                    Some(t) => (t.to_owned(), true),
                    None => (text, false),
                };
                b.lyric(id, 1, Lyric::Syllable { text, joined })
                    .map_err(invalid)?;
                given.push(id);
                let at = (bar, plans[p].staff, (v + 1) as u8);
                if !sung.contains(&at) {
                    sung.push(at);
                }
            }
        }
        for (bar, staff, voice) in sung {
            for id in b.syllable_events(bar, staff, voice).unwrap_or_default() {
                if !given.contains(&id) {
                    b.lyric(id, 1, Lyric::Hold).map_err(invalid)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spelled(key: u8, k: &str, previous: Option<u8>) -> String {
        spell_pitch(key, k.parse().unwrap(), previous).to_string()
    }

    #[test]
    fn pitches_are_spelled_by_the_rules() {
        assert_eq!(spelled(66, "D", None), "F#4");
        assert_eq!(spelled(70, "F", None), "Bb4");
        assert_eq!(
            spelled(68, "Am", None),
            "G#4",
            "the raised seventh in minor"
        );
        assert_eq!(spelled(66, "Am", None), "F#4", "the raised sixth in minor");
        assert_eq!(
            spelled(61, "C", Some(60)),
            "C#4",
            "rising: the sharp of the note below"
        );
        assert_eq!(
            spelled(61, "C", Some(62)),
            "Db4",
            "falling: the flat of the note above"
        );
        assert_eq!(spelled(63, "G", None), "D#4", "sharps in a sharp key");
        assert_eq!(spelled(63, "F", None), "Eb4", "flats in a flat key");
        assert_eq!(spelled(65, "D", None), "F4");
        assert_eq!(spelled(72, "Db", None), "C5");
        assert_eq!(spelled(71, "Gb", None), "Cb5");
        let chord = spell_chord(&[61, 62], "C".parse().unwrap(), None);
        assert_ne!(chord[0].step(), chord[1].step(), "two letters in a chord");
    }

    #[test]
    fn keys_come_from_fifths() {
        assert_eq!(key_of(2, false).to_string(), "D");
        assert_eq!(key_of(-3, true).to_string(), "Cm");
        assert_eq!(key_of(0, true).to_string(), "Am");
    }

    #[test]
    fn velocities_fall_into_bands() {
        assert_eq!(dynamic_of(80), Dynamic::Mf);
        assert_eq!(dynamic_of(100), Dynamic::F);
        assert_eq!(dynamic_of(44), Dynamic::P);
        assert_eq!(dynamic_of(40), Dynamic::Pp);
        assert_eq!(dynamic_of(1), Dynamic::Pppp);
    }

    #[test]
    fn overlapping_lines_become_voices() {
        let f = Fraction::new;
        let c = |on: i64, off: i64, key: u8| (f(on, 4), f(off, 4), key, 80);
        let mut chords = chords_of(&[c(0, 2, 72), c(0, 2, 76), c(0, 1, 60), c(1, 2, 62)]);
        assert_eq!(chords.len(), 3);
        let (voices, cut) = voices_of(&mut chords);
        assert_eq!(voices.len(), 2);
        assert_eq!(chords[voices[0][0]].keys, [72, 76]);
        assert!(cut.is_empty());
        let late = (f(1, 8), f(1, 1), 67, 80);
        let mut many = chords_of(&[c(0, 4, 60), c(0, 3, 62), c(0, 2, 64), c(0, 1, 65), late]);
        let (voices, cut) = voices_of(&mut many);
        assert_eq!(voices.len(), 4);
        assert_eq!(cut.len(), 1);
    }
}
