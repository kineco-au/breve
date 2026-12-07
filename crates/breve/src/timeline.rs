//! The notated timeline a reader fills (parts of measures: notes, directions,
//! keys, meters, clefs, repeats), and the stage that makes a score of it.
//! The MusicXML and LilyPond readers both fill it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::RangeInclusive;

use crate::model::{
    Anchor, BarForm, Barline, BeatScope, ChordItem, Clef, Connector, Duration, Dynamic, EventId,
    EventKind, EventSpec, Exit, Fraction, GroupLevel, Header, Hit, Interval, Jump, JumpLabel,
    JumpTarget, Key, Lyric, Mark, Marker, Meter, Pitch, Place, Placement, Score, ScoreBuilder,
    Sound, Span, SpanKind, SpanLine, StaffId, Step, Technique, TempoItem, Text, Tremolo, Value,
};
use crate::percussion::{HitIn, Kit};
use crate::spell::{BarContext, SpellKind, spell};
use crate::validate::{ProblemKind, validate};

use crate::import::{Import, Kind, Skipped};

#[derive(Clone, Default, Debug)]
pub(crate) struct NoteIn {
    /// Its place among the measure's elements.
    pub(crate) order: usize,
    pub(crate) tie_stop: bool,
    /// A fermata marked `tempo-…`: the tempo line's `!ferm` (story 023).
    pub(crate) tempo_fermata: bool,
    /// Slurs and trill lines marked `cont-…`: continued from before a fragment.
    pub(crate) continued: Vec<SpanKind>,
    /// Slurs whose stop is marked `cont-…`: going on past a fragment's end.
    pub(crate) onward: Vec<&'static str>,
    pub(crate) pos: Fraction,
    pub(crate) length: Fraction,
    pub(crate) staff: usize,
    pub(crate) voice: String,
    pub(crate) chord: bool,
    pub(crate) grace: Option<bool>,
    pub(crate) pitch: Option<Pitch>,
    /// A percussion note as read, and as drawn once its staff's sounds are
    /// placed (story 120).
    pub(crate) hit: Option<HitIn>,
    pub(crate) drawn: Option<Hit>,
    pub(crate) measure_rest: bool,
    /// A rest not printed: a spacer.
    pub(crate) hidden: bool,
    pub(crate) value: Option<Value>,
    pub(crate) dots: u8,
    pub(crate) time_mod: Option<(u32, u32)>,
    pub(crate) tie_start: bool,
    pub(crate) tuplet_starts: Vec<(u8, Option<(u32, u32)>)>,
    pub(crate) tuplet_stops: usize,
    /// Slur starts and stops, with a start's `placement`.
    pub(crate) slurs: Vec<(bool, u8, Option<Placement>)>,
    /// `<stem>` up (`true`) or down, which sets a slur's usual side.
    pub(crate) stem_up: Option<bool>,
    pub(crate) marks: Vec<Mark>,
    pub(crate) gliss: Option<bool>,
    pub(crate) slide: Option<bool>,
    pub(crate) wavy: Vec<(bool, u8)>,
    pub(crate) after: Vec<Marker>,
    pub(crate) lyrics: Vec<(String, bool, String, bool)>,
    /// `<tremolo>`: its type and count of marks.
    pub(crate) tremolo: Option<(String, u32)>,
}

#[derive(Clone, Debug)]
pub(crate) enum DirType {
    Dynamics(Vec<String>),
    Words(String),
    Wedge(String, u8),
    Octave(String, u32, u8),
    Pedal(String, u8),
    Dashes(String, u8),
    /// A SMuFL glyph by name; a fermata is the tempo line's.
    Symbol(String),
    /// In parentheses (a reminder), beat unit, dots, per minute.
    Metronome(bool, Option<Value>, u8, Option<u32>),
    Rehearsal(String),
    Segno,
    Coda,
    Other(String),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct DirIn {
    pub(crate) pos: Fraction,
    pub(crate) staff: usize,
    pub(crate) voice: Option<String>,
    pub(crate) placement: Option<Placement>,
    pub(crate) types: Vec<DirType>,
    pub(crate) sound: HashMap<String, String>,
    /// Bold, large words: a movement's title when its first measure has them.
    pub(crate) title: Option<String>,
    /// Marked `dyn-…`: from a `dyn:` line, so kept on one (story 023).
    pub(crate) dyn_line: bool,
    /// Marked `cont-…`: the span it opens continues from before a fragment.
    pub(crate) continued: bool,
    /// Marked `tempo-`: on the tempo line.
    pub(crate) tempo_line: bool,
    /// Its place among the measure's elements.
    pub(crate) order: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct MeasureIn {
    pub(crate) number: String,
    pub(crate) implicit: bool,
    pub(crate) end: Fraction,
    pub(crate) key: Option<(i32, String)>,
    pub(crate) time: Option<(u32, u32)>,
    /// Position, staff, clef, and the order in the measure.
    pub(crate) clefs: Vec<(Fraction, usize, Clef, usize)>,
    pub(crate) notes: Vec<NoteIn>,
    pub(crate) directions: Vec<DirIn>,
    pub(crate) harmonies: Vec<(Fraction, ChordItem)>,
    pub(crate) repeat_start: bool,
    pub(crate) repeat_end: Option<u32>,
    pub(crate) barline: Option<Barline>,
    pub(crate) ending_start: Option<Vec<u32>>,
    pub(crate) ending_end: bool,
    /// `<print new-system="yes">` or `new-page="yes"`.
    pub(crate) brk: Option<crate::layout::Break>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PartIn {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) abbreviation: Option<String>,
    /// `<midi-program>`, 1 to 128.
    pub(crate) program: Option<u8>,
    pub(crate) staves: usize,
    pub(crate) transpose: Option<Interval>,
    pub(crate) measures: Vec<MeasureIn>,
    /// Percussion sounds by the source's instrument id.
    pub(crate) sounds: Vec<(String, Sound)>,
}

// ---- stage 2: laid out per bar and voice ----

#[derive(Clone, Debug)]
pub(crate) enum Item {
    Event(usize),
    Tuplet(u32, u32, Vec<Item>),
    Grace(bool, Vec<usize>),
    Marker(Marker),
}

#[derive(Clone, Debug)]
pub(crate) struct Planned {
    pub(crate) kind: EventKind,
    pub(crate) marks: Vec<Mark>,
    pub(crate) connector: Option<Connector>,
    pub(crate) dynamic: Option<Dynamic>,
    /// `...f`: the dynamic in force from before a fragment (story 023).
    pub(crate) reminder: Option<Dynamic>,
    pub(crate) texts: Vec<Text>,
    pub(crate) lyrics: Vec<(u8, Lyric)>,
    /// Bar index, onset in the bar, sounding length, and the part-voice.
    pub(crate) bar: usize,
    pub(crate) onset: Fraction,
    pub(crate) length: Fraction,
    pub(crate) voice: (usize, usize),
    pub(crate) grace: bool,
    /// The first of two notes alternating: `<tremolo type="start">`.
    pub(crate) fingered: Option<Tremolo>,
    /// `~`: tied from before a fragment (story 023).
    pub(crate) tied_in: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct BarOut {
    pub(crate) number: u32,
    /// The movement this bar starts, and its title.
    pub(crate) movement: Option<(u32, Option<String>)>,
    pub(crate) key: Option<Key>,
    pub(crate) meter: Option<Meter>,
    pub(crate) len: Option<Fraction>,
    pub(crate) form: BarForm,
    pub(crate) tempo: Vec<(Fraction, TempoItem)>,
    pub(crate) chords: Vec<(Fraction, ChordItem)>,
    /// Items of each part-voice.
    pub(crate) voices: BTreeMap<(usize, usize), Vec<Item>>,
    pub(crate) dynamics: Vec<((usize, usize), Fraction, Dynamic)>,
}

/// A span to add once the events exist: start and end as planned events or
/// beat positions on a line.
#[derive(Clone, Debug)]
pub(crate) enum End {
    Event(usize),
    Beat(usize, Fraction, Option<(usize, usize)>),
}

#[derive(Default)]
pub(crate) struct Timeline {
    pub(crate) title: Option<String>,
    pub(crate) composer: Option<String>,
    pub(crate) parts: Vec<PartIn>,
    pub(crate) groups: Vec<(GroupLevel, usize, usize)>,
    pub(crate) skipped: Vec<Skipped>,
    /// Each part's voices: (MusicXML voice) → (staff from 1, Breve voice).
    pub(crate) voice_map: Vec<HashMap<String, (usize, u8)>>,
    pub(crate) shorts: Vec<String>,
    pub(crate) bars: Vec<BarOut>,
    pub(crate) planned: Vec<Planned>,
    pub(crate) spans: Vec<(SpanKind, End, End)>,
    /// The initial clef of each part's staves.
    pub(crate) clefs: Vec<Vec<Option<Clef>>>,
    pub(crate) note_refs: Vec<NoteRef>,
    /// The part and measure being read, and where each skip was read.
    pub(crate) reading: Option<(usize, usize)>,
    pub(crate) at: Vec<Option<(usize, usize)>>,
    /// Each part's lyric numbers or names, in order: verse 1, 2, …
    pub(crate) verses: HashMap<usize, Vec<String>>,
    /// Staff names by part label, from a `breve-staves` field (story 023).
    pub(crate) staff_names: HashMap<String, Vec<String>>,
    /// Written by Breve, which marks every bar rest `measure="yes"`.
    pub(crate) by_breve: bool,
    /// Concert keys by bar index, from a `breve-keys` field.
    pub(crate) concert_keys: HashMap<usize, Key>,
    /// Spacers the file wrote, as invisible rests: unlike the gaps filled
    /// between notes, they carry dynamics and spans.
    pub(crate) written_spacers: HashSet<usize>,
    /// `ext` lines from `breve-ext` fields.
    pub(crate) extensions: Vec<crate::model::Extension>,
    /// Steps to respell a transposing part's concert pitches by, where its
    /// written key had to be spelled enharmonically (story 023).
    pub(crate) respell: Vec<i32>,
    /// A rit. or accel. line goes on past the fragment's end.
    pub(crate) tempo_onward: bool,
    /// Slurs and trill lines going on past a fragment, by their last event:
    /// its voice may end before the last bar.
    pub(crate) onward_events: HashSet<(usize, &'static str)>,
    /// Spans closed by a direction marked `cont-`, by index in `spans`.
    pub(crate) onward_spans: HashSet<usize>,
    /// Open slurs' sides as written, with their first note's stem and staff.
    pub(crate) slur_sides: HashMap<(usize, u8), (Placement, Option<bool>, usize)>,
    /// The sides kept, by index in `spans`: those unlike the usual one.
    pub(crate) span_sides: HashMap<usize, Placement>,
    /// Open hairpins written above, the side kept (below is the usual).
    pub(crate) wedges_above: HashSet<(usize, u8)>,
    /// Spans continued from before a fragment, by where they start: voice,
    /// bar, position, kind, and whether on a `dyn:` line (whose hairpin may
    /// start where the voice's own does).
    pub(crate) continued: Vec<ContinuedAt>,
    /// Open hairpins from a `dyn:` line, by part and number.
    pub(crate) dyn_wedges: std::collections::HashSet<(usize, u8)>,
    /// Staff labels whose clef a fragment never stated, from
    /// `breve-inferred-clefs`.
    pub(crate) inferred_clefs: Vec<String>,
    /// The title came from `movement-title`: movement 1's, if there are
    /// movements, not the score's.
    pub(crate) title_from_movement: bool,
    /// Percussion staves by part and staff (from 1), and staves' numbers
    /// of lines where the source gives them.
    pub(crate) percussion: HashSet<(usize, usize)>,
    pub(crate) staff_lines: HashMap<(usize, usize), u8>,
    /// How each percussion staff's sounds are drawn.
    pub(crate) kits: HashMap<(usize, usize), Kit>,
}

impl Timeline {
    pub(crate) fn skip(&mut self, element: &str, bar: Option<u32>, staff: Option<String>) {
        self.drop_as(Kind::Music, element, bar, staff);
    }

    /// Notes a layout element not kept: counted, not listed.
    pub(crate) fn skip_layout(&mut self, element: &str) {
        self.drop_as(Kind::Layout, element, None, None);
    }

    pub(crate) fn drop_as(
        &mut self,
        kind: Kind,
        element: &str,
        bar: Option<u32>,
        staff: Option<String>,
    ) {
        let unplaced = bar.is_none() && staff.is_none();
        self.skipped.push(Skipped {
            element: element.to_owned(),
            bar,
            staff,
            kind,
        });
        self.at.push(if unplaced { self.reading } else { None });
    }

    /// Gives what was skipped while reading the file its bar and part, now
    /// that bar numbers and names are known.
    pub(crate) fn place_skipped(&mut self) {
        for (s, at) in self.skipped.iter_mut().zip(&self.at) {
            if let Some((p, m)) = at {
                s.bar = self.bars.get(*m).map(|b| b.number);
                s.staff = self.shorts.get(*p).cloned();
            }
        }
    }

    /// The header's `ext` lines: MIDI programs from each part's
    /// `<midi-program>`, unless a `breve-ext` field says them, then the rest.
    pub(crate) fn header_extensions(&self) -> Vec<crate::model::Extension> {
        use crate::model::{ExtArg, Extension};
        let mut out = Vec::new();
        let said = self
            .extensions
            .iter()
            .any(|e| e.namespace == "midi" && e.key == "program");
        let pairs: Vec<ExtArg> = self
            .parts
            .iter()
            .zip(&self.shorts)
            .filter_map(|(p, short)| p.program.map(|n| ExtArg::pair(short, &n.to_string())))
            .collect();
        if !said && !pairs.is_empty() {
            out.push(Extension::new("midi", "program", pairs));
        }
        out.extend(self.extensions.iter().cloned());
        out
    }

    /// The breaks before bars, by bar index: any part's measure may give one.
    pub(crate) fn breaks(&self) -> crate::layout::Layout {
        let mut out = crate::layout::Layout::default();
        for part in &self.parts {
            for (i, m) in part.measures.iter().enumerate() {
                if let Some(b) = m.brk
                    && i > 0
                {
                    let e = out.breaks.entry(i).or_insert(b);
                    if b == crate::layout::Break::Page {
                        *e = b;
                    }
                }
            }
        }
        out
    }

    /// Tells each percussion staff's sounds and places them: its clef, its
    /// notes' places, the sounds it adds. A note with no sound is a rest.
    pub(crate) fn place_percussion(&mut self) {
        let mut staves: Vec<(usize, usize)> = self.percussion.iter().copied().collect();
        for (p, part) in self.parts.iter().enumerate() {
            for m in &part.measures {
                for n in m.notes.iter().filter(|n| n.hit.is_some()) {
                    if !staves.contains(&(p, n.staff)) {
                        staves.push((p, n.staff));
                    }
                }
            }
        }
        staves.sort_unstable();
        for (p, s) in staves {
            let lines = self.staff_lines.get(&(p, s)).copied().unwrap_or(5);
            let named = crate::percussion::sound_named(&self.parts[p].name);
            let marked = self.percussion.contains(&(p, s));
            let pitched = self.parts[p]
                .measures
                .iter()
                .flat_map(|m| &m.notes)
                .any(|n| n.staff == s && n.pitch.is_some());
            if !marked && pitched {
                let mut dropped = 0;
                for m in &mut self.parts[p].measures {
                    for n in m.notes.iter_mut().filter(|n| n.staff == s) {
                        dropped += usize::from(n.hit.take().is_some());
                    }
                }
                for _ in 0..dropped {
                    self.skip(
                        "unpitched note on a pitched staff, read as a rest",
                        None,
                        Some(self.staff_label(p, s)),
                    );
                }
                continue;
            }
            let mut hits = Vec::new();
            for m in &mut self.parts[p].measures {
                for n in m.notes.iter_mut().filter(|n| n.staff == s) {
                    if marked && let Some(pitch) = n.pitch.take() {
                        n.hit = Some(HitIn {
                            place: Some(Place::new(pitch.step(), pitch.octave(), None)),
                            ..HitIn::default()
                        });
                    }
                    if let Some(h) = &mut n.hit {
                        if h.sound.is_none() {
                            h.sound = named;
                        }
                        crate::percussion::resolve(h, lines);
                        hits.push(*h);
                    }
                }
            }
            let kit = crate::percussion::kit(&hits);
            let mut silent = 0;
            for m in &mut self.parts[p].measures {
                for n in m.notes.iter_mut().filter(|n| n.staff == s) {
                    if let Some(h) = n.hit.take() {
                        n.drawn = kit.as_ref().and_then(|k| k.hit(&h));
                        if n.drawn.is_none() {
                            silent += 1;
                        }
                    }
                }
                m.clefs.retain(|(_, staff, _, _)| *staff != s);
            }
            for _ in 0..silent {
                self.skip(
                    "unpitched note with no sound Breve knows, read as a rest",
                    None,
                    Some(self.staff_label(p, s)),
                );
            }
            let Some(kit) = kit else { continue };
            if let Some(m) = self.parts[p].measures.first_mut() {
                m.clefs.push((Fraction::ZERO, s, kit.clef, 0));
            }
            for sound in &kit.moved {
                self.skip_layout(&format!("percussion place of {sound}"));
            }
            if self
                .staff_lines
                .get(&(p, s))
                .is_some_and(|l| *l != kit.clef.lines())
            {
                self.skip_layout("percussion staff lines");
            }
            self.kits.insert((p, s), kit);
        }
    }

    pub(crate) fn layout(&mut self) {
        self.place_percussion();
        let parts = self.parts.clone();
        self.voice_map = vec![HashMap::new(); parts.len()];
        let mut used: Vec<HashMap<usize, u8>> = vec![HashMap::new(); parts.len()];
        for (p, part) in parts.iter().enumerate() {
            for m in &part.measures {
                for n in &m.notes {
                    if self.voice_map[p].contains_key(&n.voice) {
                        continue;
                    }
                    let count = used[p].entry(n.staff).or_insert(0);
                    if *count < 9 {
                        *count += 1;
                        self.voice_map[p].insert(n.voice.clone(), (n.staff, *count));
                    }
                }
            }
        }
        self.shorts = short_names(&parts);
        self.clefs = parts
            .iter()
            .map(|part| {
                (1..=part.staves)
                    .map(|s| {
                        part.measures.first().and_then(|m| {
                            m.clefs
                                .iter()
                                .find(|(pos, staff, _, _)| *staff == s && pos.is_zero())
                                .map(|(_, _, c, _)| *c)
                        })
                    })
                    .collect()
            })
            .collect();
        for staves in &mut self.clefs {
            if staves.iter().any(Option::is_some) {
                for c in staves.iter_mut() {
                    c.get_or_insert(Clef::Treble);
                }
            }
        }
        let mut count = parts.iter().map(|p| p.measures.len()).max().unwrap_or(0);
        // One measure with nothing in it and no meter is a score with no bars.
        if count == 1
            && parts.iter().all(|p| {
                p.measures.iter().all(|m| {
                    m.notes.is_empty()
                        && m.time.is_none()
                        && m.directions.is_empty()
                        && m.harmonies.is_empty()
                })
            })
        {
            count = 0;
        }
        self.reading = None;
        self.bar_heads(&parts, count);
        self.place_skipped();
        let mut clef_now: Vec<Vec<Option<Clef>>> = self.clefs.clone();
        let mut technique: HashMap<(usize, usize), (Option<Technique>, Option<bool>)> =
            HashMap::new();
        let mut open_spans: HashMap<(usize, &'static str, u8), (End, SpanKind)> = HashMap::new();
        let mut written_keys: Vec<Option<Key>> = vec![None; parts.len()];
        self.respell = vec![0; parts.len()];
        for b in 0..count {
            for (p, part) in parts.iter().enumerate() {
                let Some(m) = part.measures.get(b) else {
                    continue;
                };
                if let Some((fifths, mode)) = &m.key {
                    written_keys[p] = key_of(*fifths, mode);
                }
                self.respell[p] = match (part.transpose, written_keys[p], self.bars[b].key) {
                    (Some(t), Some(w), Some(k)) => enharmonic_steps(w.transpose(t), k),
                    _ => 0,
                };
                self.voices_of(p, b, m, part, &mut clef_now[p], &mut technique);
                self.directions_of(p, b, m, &mut open_spans);
                self.notations_spans(p, b, m, &mut open_spans);
            }
        }
        // Sorted, so that a report reads the same on every run.
        let mut never_closed: Vec<_> = open_spans.into_keys().collect();
        never_closed.sort_unstable();
        for (p, _, _) in never_closed {
            let staff = Some(self.shorts.get(p).cloned().unwrap_or_default());
            self.skip("span that is never closed", None, staff);
        }
        self.check_connectors();
    }

    pub(crate) fn bar_heads(&mut self, parts: &[PartIn], count: usize) {
        // The concert key comes plainest from a part that does not
        // transpose; where all do, a respelt key is in `breve-keys`.
        let first = parts
            .iter()
            .find(|p| p.transpose.is_none())
            .unwrap_or(&parts[0]);
        let mut key: Option<Key> = None;
        let mut meter: Option<Meter> = None;
        let mut numbers = Vec::new();
        for b in 0..count {
            let m = first.measures.get(b);
            let mut out = BarOut::default();
            if let Some((fifths, mode)) = m.and_then(|m| m.key.clone()) {
                let written = key_of(fifths, &mode).unwrap_or_else(|| {
                    self.skip(&format!("{mode} mode"), None, None);
                    key_of(fifths, "major")
                        .unwrap_or_else(|| Key::new(Step::C, None, false).expect("C"))
                });
                key = Some(match first.transpose {
                    Some(i) => written.transpose(i),
                    None => written,
                });
            }
            if let Some(k) = self.concert_keys.get(&b) {
                key = Some(*k);
            }
            if let Some((beats, unit)) = parts
                .iter()
                .find_map(|p| p.measures.get(b).and_then(|m| m.time))
            {
                match Value::from_denominator(unit).and_then(|v| Meter::new(beats, v)) {
                    Some(new) => meter = Some(new),
                    None => self.skip(&format!("time {beats}/{unit}"), None, None),
                }
            }
            let meter_now = meter.unwrap_or_else(|| Meter::new(4, Value::Quarter).expect("4/4"));
            let end = parts
                .iter()
                .filter_map(|p| p.measures.get(b))
                .map(|m| m.end)
                .max()
                .unwrap_or(Fraction::ZERO);
            let length = if end.is_zero() {
                meter_now.bar_length()
            } else {
                end
            };
            out.key = Some(key.unwrap_or_else(|| Key::new(Step::C, None, false).expect("C")));
            out.meter = Some(meter_now);
            out.len = (length != meter_now.bar_length()).then_some(length);
            numbers.push(
                m.map(|m| (m.number.clone(), m.implicit))
                    .unwrap_or_default(),
            );
            if let Some(m) = m {
                out.form.repeat_start = m.repeat_start;
                out.form.repeat_end = m.repeat_end;
                out.form.barline = m.barline.filter(|_| m.repeat_end.is_none());
            }
            // Parts often repeat the score's chord symbols: each position's
            // come from the first part with any there, all of them.
            for m in parts.iter().filter_map(|p| p.measures.get(b)) {
                let taken: Vec<Fraction> = out.chords.iter().map(|(o, _)| *o).collect();
                for (pos, item) in &m.harmonies {
                    if *pos < length && !taken.contains(pos) {
                        out.chords.push((*pos, item.clone()));
                    }
                }
            }
            out.chords.sort_by_key(|(o, _)| *o);
            self.bars.push(out);
        }
        // `M.N` throughout: movements, each from its first `M.N` (story 023).
        let moved: Option<Vec<(u32, u32)>> = numbers
            .iter()
            .map(|(n, _)| {
                let (m, b) = n.split_once('.')?;
                Some((m.parse().ok()?, b.parse().ok()?))
            })
            .collect();
        if let Some(moved) = moved.filter(|m| !m.is_empty()) {
            let mut last = None;
            for (i, (mv, n)) in moved.iter().enumerate() {
                if last != Some(*mv) {
                    let title = first
                        .measures
                        .get(i)
                        .and_then(|m| m.directions.iter().find_map(|d| d.title.clone()));
                    self.bars[i].movement = Some((*mv, title));
                    last = Some(*mv);
                }
                self.bars[i].number = *n;
            }
            for i in 1..self.bars.len() {
                if self.bars[i].movement.is_some()
                    && self.bars[i - 1].form.barline == Some(Barline::Final)
                {
                    self.bars[i - 1].form.barline = None;
                }
            }
            if self.title_from_movement {
                self.title = None;
            }
            self.endings(first);
            return;
        }
        let parsed: Option<Vec<u32>> = numbers.iter().map(|(n, _)| n.parse().ok()).collect();
        let valid = parsed.as_ref().is_some_and(|ns| {
            ns.windows(2).all(|w| w[1] > w[0]) && ns.iter().skip(1).all(|n| *n > 0)
        });
        let numbers: Vec<u32> = match parsed.filter(|_| valid) {
            Some(ns) => ns,
            None => {
                let short = self.bars.first().is_some_and(|b| {
                    b.len
                        .is_some_and(|l| l < b.meter.expect("set").bar_length())
                });
                let start = if numbers.first().is_some_and(|(_, i)| *i) && short {
                    0
                } else {
                    1
                };
                (0..count as u32).map(|i| i + start).collect()
            }
        };
        for (b, n) in numbers.into_iter().enumerate() {
            self.bars[b].number = n;
        }
        self.endings(first);
    }

    pub(crate) fn endings(&mut self, first: &PartIn) {
        let mut open: Option<(usize, Vec<u32>)> = None;
        for (b, m) in first.measures.iter().enumerate() {
            if let Some(numbers) = &m.ending_start {
                open = Some((b, numbers.clone()));
            }
            if let Some((start, numbers)) = &open
                && (m.ending_end
                    || first
                        .measures
                        .get(b + 1)
                        .is_some_and(|n| n.ending_start.is_some()))
            {
                let passes = ranges(numbers);
                for bar in &mut self.bars[*start..=b] {
                    bar.form.passes = passes.clone();
                }
                open = None;
            }
        }
    }

    pub(crate) fn bar_label(&self, b: usize) -> Option<u32> {
        self.bars.get(b).map(|x| x.number)
    }

    pub(crate) fn staff_label(&self, p: usize, staff: usize) -> String {
        let short = self.shorts.get(p).cloned().unwrap_or_default();
        if let Some(names) = self
            .staff_names
            .get(&short)
            .filter(|n| n.len() == self.parts[p].staves)
        {
            return format!("{short}.{}", names[staff - 1]);
        }
        match self.parts[p].staves {
            1 => short,
            2 => format!("{short}.{}", if staff == 1 { "R" } else { "L" }),
            _ => format!("{short}.S{staff}"),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn voices_of(
        &mut self,
        p: usize,
        b: usize,
        m: &MeasureIn,
        part: &PartIn,
        clef_now: &mut [Option<Clef>],
        technique: &mut HashMap<(usize, usize), InForce>,
    ) {
        // The score's staves are every part's in order: this part's first
        // follows the earlier parts'.
        let first_staff: usize = self.parts[..p].iter().map(|x| x.staves.max(1)).sum();
        let bar_len = self.bars[b]
            .len
            .unwrap_or_else(|| self.bars[b].meter.expect("set").bar_length());
        let context = BarContext::new(
            self.bars[b].meter.expect("set"),
            self.bars[b].len,
            b == 0
                && self.bars[b]
                    .len
                    .is_some_and(|l| l < self.bars[b].meter.expect("set").bar_length()),
        );
        let mut by_voice: BTreeMap<(usize, u8), Vec<&NoteIn>> = BTreeMap::new();
        for n in &m.notes {
            match self.voice_map[p].get(&n.voice) {
                Some(v) => by_voice.entry(*v).or_default().push(n),
                None => self.skip("a tenth voice on a staff", self.bar_label(b), None),
            }
        }
        let mut clef_changes: Vec<(Fraction, usize, Clef, usize)> = m
            .clefs
            .iter()
            .filter(|(pos, ..)| b > 0 || !pos.is_zero())
            .copied()
            .collect();
        clef_changes.sort_by_key(|(pos, s, _, o)| (*pos, *s, *o));
        // Words that change technique, by staff and position, and the voice
        // they name.
        let mut changes: Vec<TechniqueChange> = Vec::new();
        for d in &m.directions {
            for t in &d.types {
                if let DirType::Words(w) = t {
                    let marker = match w.to_lowercase().trim_end_matches('.') {
                        "pizz" => Some(Marker::Technique(Technique::Pizz)),
                        "arco" => Some(Marker::Technique(Technique::Arco)),
                        "con sord" => Some(Marker::Mute(true)),
                        "senza sord" => Some(Marker::Mute(false)),
                        _ => None,
                    };
                    if let Some(mk) = marker {
                        let named = d.voice.as_ref().and_then(|n| self.voice_map[p].get(n));
                        changes.push((d.staff, d.pos, mk, d.order, named.copied()));
                    }
                }
            }
        }
        for ((home, number), notes) in by_voice {
            let v = (p, home * 16 + usize::from(number));
            let key = (p, v.1);
            let _ = part;
            let mut items: Vec<Vec<Item>> = vec![Vec::new()];
            let mut tuplets: Vec<OpenTuplet> = Vec::new();
            let mut cursor = Fraction::ZERO;
            let mut draw = home;
            let mut grace: Option<(bool, Vec<usize>)> = None;
            let mut last: Option<usize> = None;
            let mut pending: Vec<Marker> = Vec::new();
            let mut i = 0;
            while i < notes.len() {
                let n = notes[i];
                let mut chord_pitches: Vec<Pitch> = n.pitch.into_iter().collect();
                let mut chord_hits: Vec<Hit> = n.drawn.into_iter().collect();
                let mut j = i + 1;
                while j < notes.len() && notes[j].chord {
                    if let Some(pp) = notes[j].pitch
                        && !chord_pitches.contains(&pp)
                    {
                        chord_pitches.push(pp);
                    }
                    if let Some(h) = notes[j].drawn
                        && !chord_hits.iter().any(|c| c.place == h.place)
                    {
                        chord_hits.push(h);
                    }
                    j += 1;
                }
                let group: Vec<&NoteIn> = notes[i..j].to_vec();
                i = j;
                if n.grace.is_none() && n.pos < cursor {
                    self.skip(
                        "note overlapping the one before in its voice",
                        self.bar_label(b),
                        Some(self.staff_label(p, home)),
                    );
                    continue;
                }
                if n.grace.is_none() && n.pos > cursor && tuplets.is_empty() {
                    self.spacers(&mut items, &context, cursor, n.pos - cursor, v, b);
                    cursor = n.pos;
                }
                // Changes before this event: clefs (voice 1), techniques.
                if n.grace.is_none() || grace.is_none() {
                    if number == 1 {
                        // At one moment, the file's order says whether a clef
                        // comes before grace notes or between them and their note.
                        while let Some(pos) = clef_changes.iter().position(|(cp, s, _, o)| {
                            *s == home
                                && (*cp < n.pos
                                    || (*cp == n.pos && (n.grace.is_none() || *o < n.order)))
                        }) {
                            let (_, _, c, _) = clef_changes.remove(pos);
                            if clef_now[home - 1] != Some(c) {
                                clef_now[home - 1] = Some(c);
                                pending.push(Marker::Clef(c));
                            }
                        }
                    }
                    // Among grace notes and their main note, all at one
                    // moment, the file's order says which a change precedes.
                    while let Some(pos) = changes.iter().position(|(s, cp, _, o, named)| {
                        *s == home
                            && named.is_none_or(|w| w == (home, number))
                            && (*cp < n.pos
                                || (*cp == n.pos && (n.grace.is_none() || *o < n.order)))
                    }) {
                        let (_, _, mk, _, _) = changes.remove(pos);
                        let state = technique.entry(key).or_default();
                        let new = match mk {
                            Marker::Technique(t) => state.0.replace(t) != Some(t),
                            Marker::Mute(on) => state.1.replace(on) != Some(on),
                            _ => false,
                        };
                        if new {
                            pending.push(mk);
                        }
                    }
                }
                let staff = if n.staff == home || n.staff == 0 {
                    home
                } else {
                    n.staff
                };
                if staff != draw {
                    draw = staff;
                    pending.push(Marker::Staff(StaffId::from_index(first_staff + staff - 1)));
                }
                // Tuplets opening here.
                if n.grace.is_none() {
                    let starts: Vec<(u8, Option<(u32, u32)>)> = n.tuplet_starts.clone();
                    if !starts.is_empty() {
                        let mut outer = tuplets
                            .iter()
                            .fold((1u32, 1u32), |acc, t| (acc.0 * t.0, acc.1 * t.1));
                        for (k, (_, ratio)) in starts.iter().enumerate() {
                            let (a, nn) = match ratio {
                                Some(r) => *r,
                                None if k + 1 == starts.len() => {
                                    let (ta, tn) = n.time_mod.unwrap_or((3, 2));
                                    if outer == (1, 1) {
                                        (ta, tn)
                                    } else {
                                        reduce(ta * outer.1, tn * outer.0)
                                    }
                                }
                                None => n.time_mod.unwrap_or((3, 2)),
                            };
                            tuplets.push((a, nn, None));
                            outer = (outer.0 * a, outer.1 * nn);
                            items.push(Vec::new());
                        }
                    } else if tuplets.is_empty()
                        && let Some((a, nn)) = n.time_mod
                    {
                        let unit = n.value.map_or(Fraction::ZERO, Value::length);
                        let target = unit * Fraction::new(i64::from(nn), 1);
                        tuplets.push((a, nn, Some((target, Fraction::ZERO))));
                        items.push(Vec::new());
                    }
                }
                // Markers met after grace notes go between them and their
                // main note.
                let after_grace: Vec<Marker> = if grace.is_some() && n.grace.is_none() {
                    std::mem::take(&mut pending)
                } else {
                    for mk in pending.drain(..) {
                        items.last_mut().expect("a level").push(Item::Marker(mk));
                    }
                    Vec::new()
                };
                // The event itself.
                let factor = tuplets.iter().fold(Fraction::ONE, |acc, t| {
                    acc * Fraction::new(i64::from(t.1), i64::from(t.0))
                });
                let pieces: Vec<Duration> = match n.value.and_then(|vv| Duration::new(vv, n.dots)) {
                    Some(d) => vec![d],
                    None if n.grace.is_some() => vec![Duration::plain(Value::Eighth)],
                    None => match exact_duration(n.length / factor) {
                        Some(d) => vec![d],
                        None if tuplets.is_empty() => {
                            let kind = if n.pitch.is_some() || n.drawn.is_some() {
                                SpellKind::Note
                            } else {
                                SpellKind::Rest
                            };
                            spell(&context, n.pos, n.length, kind).unwrap_or_default()
                        }
                        None => Vec::new(),
                    },
                };
                let Some(&written) = pieces.first() else {
                    self.skip(
                        "note length Breve cannot write",
                        self.bar_label(b),
                        Some(self.staff_label(p, home)),
                    );
                    continue;
                };
                let onset = n.pos;
                let length = if n.grace.is_some() {
                    Fraction::ZERO
                } else {
                    written.length() * factor
                };
                let kind = if !chord_hits.is_empty() {
                    EventKind::Hit {
                        hits: chord_hits.clone(),
                        duration: written,
                    }
                } else if chord_pitches.len() > 1 {
                    EventKind::Chord {
                        pitches: chord_pitches.clone(),
                        duration: written,
                    }
                } else if let Some(pp) = n.pitch {
                    EventKind::Note {
                        pitch: pp,
                        duration: written,
                    }
                } else if n.hidden && n.grace.is_none() {
                    EventKind::Spacer(written)
                } else if n.grace.is_none()
                    && tuplets.is_empty()
                    && (n.measure_rest
                        || (notes.len() == 1 && n.length == bar_len && !self.by_breve))
                    && items.len() == 1
                    && items[0].iter().all(|it| matches!(it, Item::Marker(_)))
                    && cursor.is_zero()
                {
                    EventKind::BarRest
                } else {
                    EventKind::Rest(written)
                };
                let kind = match part.transpose {
                    Some(t) => respelled(concert(kind, t), self.respell[p]),
                    None => kind,
                };
                let mut marks: Vec<Mark> =
                    group.iter().flat_map(|g| g.marks.iter().copied()).collect();
                for k in group.iter().flat_map(|g| g.continued.iter()) {
                    self.continued
                        .push((Some(v), b, n.pos, std::mem::discriminant(k), false));
                }
                // The event about to be planned ends a slur or trill line
                // going on past the fragment.
                for tag in group.iter().flat_map(|g| g.onward.iter()) {
                    self.onward_events.insert((self.planned.len(), *tag));
                }
                if group.iter().any(|g| g.tempo_fermata)
                    && !self.bars[b]
                        .tempo
                        .iter()
                        .any(|(o, i)| *o == n.pos && *i == TempoItem::Fermata)
                {
                    self.bars[b].tempo.push((n.pos, TempoItem::Fermata));
                }
                let tremolo = group.iter().find_map(|g| g.tremolo.clone());
                if let Some(t) = repeated(tremolo.as_ref(), n.value)
                    && kind.is_sounding()
                    && n.grace.is_none()
                    && fits(t, pieces[0])
                {
                    marks.push(Mark::for_tremolo(t));
                }
                marks.sort();
                marks.dedup();
                let sounding = kind.is_sounding();
                let connector =
                    if (pieces.len() > 1 && sounding) || group.iter().any(|g| g.tie_start) {
                        Some(Connector::Tie)
                    } else if n.gliss == Some(true) {
                        Some(Connector::Gliss)
                    } else if n.slide == Some(true) {
                        Some(Connector::Port)
                    } else {
                        None
                    };
                let connector = if n.grace.is_some() && connector.is_some() {
                    self.skip(
                        "tie or glissando on a grace note",
                        self.bar_label(b),
                        Some(self.staff_label(p, home)),
                    );
                    None
                } else {
                    connector
                };
                let pid = self.planned.len();
                if matches!(kind, EventKind::Spacer(_)) {
                    self.written_spacers.insert(pid);
                }
                let mut lyrics = Vec::new();
                for (k, joined, text, extend) in &n.lyrics {
                    let verse = self.verse(p, k);
                    if let Some(verse) = verse {
                        if text.is_empty() {
                            lyrics.push((verse, Lyric::Hold));
                        } else {
                            lyrics.push((
                                verse,
                                Lyric::Syllable {
                                    text: text.clone(),
                                    joined: *joined,
                                },
                            ));
                        }
                        let _ = extend;
                    }
                }
                // A tie ending on a voice's first note comes from before: in
                // Breve's own files, for a voice starting in any bar.
                let tied_in = (b == 0 || self.by_breve)
                    && kind.is_sounding()
                    && group.iter().any(|g| g.tie_stop)
                    && !self.planned.iter().any(|e| e.voice == v);
                self.planned.push(Planned {
                    tied_in,
                    kind,
                    marks,
                    connector,
                    dynamic: None,
                    reminder: None,
                    texts: Vec::new(),
                    lyrics,
                    bar: b,
                    onset,
                    length,
                    voice: v,
                    grace: n.grace.is_some(),
                    fingered: match &tremolo {
                        Some((ty, marks)) if ty == "start" => Some(beamed(*marks)),
                        _ => None,
                    },
                });
                self.note_refs.push(NoteRef {
                    part: p,
                    notes: group.iter().map(|g| (*g).clone()).collect(),
                    pid,
                });
                if let Some(slashed) = n.grace {
                    match &mut grace {
                        Some((_, ids)) => ids.push(pid),
                        None => grace = Some((slashed, vec![pid])),
                    }
                    continue;
                }
                if let Some((slashed, ids)) = grace.take() {
                    items
                        .last_mut()
                        .expect("a level")
                        .push(Item::Grace(slashed, ids));
                }
                for mk in after_grace {
                    items.last_mut().expect("a level").push(Item::Marker(mk));
                }
                items.last_mut().expect("a level").push(Item::Event(pid));
                last = Some(pid);
                cursor = cursor.max(onset) + length;
                for (k, d) in pieces.iter().enumerate().skip(1) {
                    let kind = with_duration(&self.planned[pid].kind, *d);
                    let connector = if k + 1 < pieces.len() {
                        sounding.then_some(Connector::Tie)
                    } else {
                        let tied = group.iter().any(|g| g.tie_start);
                        tied.then_some(Connector::Tie)
                    };
                    let extra = self.planned.len();
                    self.planned.push(Planned {
                        tied_in: false,
                        kind,
                        marks: Vec::new(),
                        connector,
                        dynamic: None,
                        reminder: None,
                        texts: Vec::new(),
                        lyrics: Vec::new(),
                        bar: b,
                        onset: cursor,
                        length: d.length(),
                        voice: v,
                        grace: false,
                        fingered: None,
                    });
                    cursor = cursor + d.length();
                    items.last_mut().expect("a level").push(Item::Event(extra));
                }
                for mk in &n.after {
                    items.last_mut().expect("a level").push(Item::Marker(*mk));
                }
                // Tuplets closing here.
                let mut closes = n.tuplet_stops;
                if let Some((a, nn, Some((target, sum)))) = tuplets.last_mut() {
                    *sum = *sum + written.length();
                    let full = *target * Fraction::new(i64::from(*a), 1)
                        / Fraction::new(i64::from(*nn), 1);
                    let next_has = notes.get(i).is_some_and(|x| x.time_mod.is_some());
                    if *sum >= full || !next_has {
                        closes = closes.max(1);
                    }
                }
                for _ in 0..closes.min(tuplets.len()) {
                    let (a, nn, _) = tuplets.pop().expect("open");
                    let inner = items.pop().expect("a level");
                    items
                        .last_mut()
                        .expect("a level")
                        .push(Item::Tuplet(a, nn, inner));
                }
            }
            if let Some((_, ids)) = grace.take() {
                let _ = ids;
                self.skip(
                    "grace notes at the end of a measure",
                    self.bar_label(b),
                    Some(self.staff_label(p, home)),
                );
            }
            while let Some((a, nn, _)) = tuplets.pop() {
                let inner = items.pop().expect("a level");
                items
                    .last_mut()
                    .expect("a level")
                    .push(Item::Tuplet(a, nn, inner));
            }
            let mut top = items.pop().expect("the voice");
            let _ = last;
            let total = self.items_length(&top, bar_len);
            if total < bar_len {
                let mut wrap = vec![top];
                self.spacers(&mut wrap, &context, total, bar_len - total, v, b);
                top = wrap.pop().expect("one level");
            }
            if self.items_length(&top, bar_len) != bar_len {
                self.skip(
                    "a voice's bar Breve cannot spell, read as a whole-bar rest",
                    self.bar_label(b),
                    Some(self.staff_label(p, home)),
                );
                let pid = self.planned.len();
                self.planned.push(Planned {
                    tied_in: false,
                    kind: EventKind::BarRest,
                    marks: Vec::new(),
                    connector: None,
                    dynamic: None,
                    reminder: None,
                    texts: Vec::new(),
                    lyrics: Vec::new(),
                    bar: b,
                    onset: Fraction::ZERO,
                    length: bar_len,
                    voice: v,
                    grace: false,
                    fingered: None,
                });
                top = vec![Item::Event(pid)];
            }
            self.bars[b].voices.insert(v, top);
        }
    }

    /// How long a voice's items last: grace notes take no time.
    pub(crate) fn items_length(&self, items: &[Item], bar_len: Fraction) -> Fraction {
        let mut total = Fraction::ZERO;
        for it in items {
            match it {
                Item::Event(e) => {
                    total = total
                        + match self.planned[*e].kind {
                            EventKind::BarRest => bar_len,
                            _ => self.planned[*e].length,
                        };
                }
                Item::Tuplet(_, _, inner) => total = total + self.items_length(inner, bar_len),
                Item::Grace(..) | Item::Marker(_) => {}
            }
        }
        total
    }

    pub(crate) fn spacers(
        &mut self,
        items: &mut [Vec<Item>],
        context: &BarContext,
        at: Fraction,
        length: Fraction,
        v: (usize, usize),
        b: usize,
    ) {
        match spell(context, at, length, SpellKind::Rest) {
            Ok(values) => {
                let mut onset = at;
                for d in values {
                    let pid = self.planned.len();
                    self.planned.push(Planned {
                        tied_in: false,
                        kind: EventKind::Spacer(d),
                        marks: Vec::new(),
                        connector: None,
                        dynamic: None,
                        reminder: None,
                        texts: Vec::new(),
                        lyrics: Vec::new(),
                        bar: b,
                        onset,
                        length: d.length(),
                        voice: v,
                        grace: false,
                        fingered: None,
                    });
                    onset = onset + d.length();
                    items.last_mut().expect("a level").push(Item::Event(pid));
                }
            }
            Err(_) => self.skip("gap Breve cannot spell", self.bar_label(b), None),
        }
    }

    /// The Breve verse of a lyric's number or name, 1 to 9.
    pub(crate) fn verse(&mut self, p: usize, key: &str) -> Option<u8> {
        let list = self.verses.entry(p).or_default();
        let index = match list.iter().position(|k| k == key) {
            Some(i) => i,
            None => {
                list.push(key.to_owned());
                list.len() - 1
            }
        };
        u8::try_from(index + 1).ok().filter(|v| *v <= 9)
    }

    /// The planned event of a part-voice at a position: one starting there.
    pub(crate) fn event_at(&self, v: (usize, usize), b: usize, pos: Fraction) -> Option<usize> {
        self.planned.iter().enumerate().position(|(i, e)| {
            e.voice == v && e.bar == b && e.onset == pos && !e.grace && self.markable(i)
        })
    }

    /// Whether a planned event can carry a mark: anything but a filled gap.
    pub(crate) fn markable(&self, i: usize) -> bool {
        !matches!(self.planned[i].kind, EventKind::Spacer(_)) || self.written_spacers.contains(&i)
    }

    /// The last planned event of a part-voice starting before `pos` in bar `b`
    /// (or earlier bars when there is none).
    pub(crate) fn event_before(&self, v: (usize, usize), b: usize, pos: Fraction) -> Option<usize> {
        self.planned
            .iter()
            .enumerate()
            .filter(|(i, e)| e.voice == v && !e.grace && self.markable(*i))
            .filter(|(_, e)| e.bar < b || (e.bar == b && e.onset < pos))
            .map(|(i, _)| i)
            .next_back()
    }

    /// The first voice of a staff in a bar, or the one a direction names.
    pub(crate) fn voice_for(
        &self,
        p: usize,
        b: usize,
        staff: usize,
        voice: Option<&String>,
    ) -> Option<(usize, usize)> {
        if let Some(name) = voice
            && let Some((home, number)) = self.voice_map[p].get(name)
        {
            return Some((p, home * 16 + usize::from(*number)));
        }
        self.bars[b]
            .voices
            .keys()
            .filter(|(pp, k)| *pp == p && k / 16 == staff)
            .min()
            .copied()
    }

    pub(crate) fn directions_of(
        &mut self,
        p: usize,
        b: usize,
        m: &MeasureIn,
        open: &mut HashMap<(usize, &'static str, u8), (End, SpanKind)>,
    ) {
        let bar_len = self.bars[b]
            .len
            .unwrap_or_else(|| self.bars[b].meter.expect("set").bar_length());
        // The spans a stop marked `cont-` closes go on past the fragment,
        // whatever bar their voice ends in.
        let mut marked: Option<usize> = None;
        for d in &m.directions {
            if let Some(from) = marked.take() {
                self.onward_spans.extend(from..self.spans.len());
            }
            if d.continued {
                marked = Some(self.spans.len());
                if d.types
                    .iter()
                    .any(|t| matches!(t, DirType::Dashes(ty, _) if ty == "stop"))
                {
                    self.tempo_onward = true;
                }
                // Dashes with "accel." words are an accelerando's line.
                let accel = d.types.iter().any(
                    |t| matches!(t, DirType::Words(w) if w.to_lowercase().starts_with("accel")),
                );
                for t in &d.types {
                    let kind = match t {
                        DirType::Dashes(ty, _) if ty == "start" && accel => {
                            Some(SpanKind::Accel { to: None })
                        }
                        DirType::Wedge(ty, _) if ty == "crescendo" => Some(SpanKind::Cresc),
                        DirType::Wedge(ty, _) if ty == "diminuendo" => Some(SpanKind::Dim),
                        DirType::Dashes(ty, _) if ty == "start" => Some(SpanKind::Rit { to: None }),
                        DirType::Pedal(ty, _) if ty == "start" => Some(SpanKind::Pedal),
                        DirType::Octave(ty, _, _) if ty == "down" => Some(SpanKind::Ottava8va),
                        DirType::Octave(ty, _, _) if ty == "up" => Some(SpanKind::Ottava8vb),
                        _ => None,
                    };
                    if let Some(k) = kind {
                        // A tempo line's belongs to no voice.
                        let voice = match k {
                            SpanKind::Rit { .. } | SpanKind::Accel { .. } => None,
                            _ => {
                                let staff = d.staff.clamp(1, self.parts[p].staves);
                                self.voice_for(p, b, staff, d.voice.as_ref())
                            }
                        };
                        let dyn_line = d.dyn_line && matches!(k, SpanKind::Cresc | SpanKind::Dim);
                        self.continued.push((
                            voice,
                            b,
                            d.pos.min(bar_len),
                            std::mem::discriminant(&k),
                            dyn_line,
                        ));
                    }
                }
                let dashes = d
                    .types
                    .iter()
                    .any(|t| matches!(t, DirType::Dashes(ty, _) if ty == "start"));
                if accel && !dashes {
                    self.continued.push((
                        None,
                        b,
                        d.pos.min(bar_len),
                        std::mem::discriminant(&SpanKind::Accel { to: None }),
                        false,
                    ));
                }
            }
            if d.title.is_some()
                && self.bars[b]
                    .movement
                    .as_ref()
                    .is_some_and(|(_, t)| *t == d.title)
            {
                continue;
            }
            let staff = d.staff.clamp(1, self.parts[p].staves);
            let label = Some(self.staff_label(p, staff));
            let pos = d.pos.min(bar_len);
            let voice = self.voice_for(p, b, staff, d.voice.as_ref());
            let all_words: Vec<String> = d
                .types
                .iter()
                .filter_map(|t| match t {
                    DirType::Words(w) if !w.is_empty() => Some(w.clone()),
                    _ => None,
                })
                .collect();
            let words_text = all_words.join(" ");
            let lower = words_text.to_lowercase();
            let mut words_used = false;
            // The form, from sound attributes and signs.
            let s = &d.sound;
            if s.contains_key("fine") {
                self.bars[b].form.exit = Some(Exit::Fine);
                words_used = true;
            }
            if s.contains_key("tocoda") {
                self.bars[b].form.exit = Some(Exit::Coda);
                words_used = true;
            }
            let target = if s.contains_key("dalsegno") {
                Some(JumpTarget::Segno)
            } else if s.contains_key("dacapo") {
                Some(JumpTarget::Start)
            } else {
                None
            };
            if let Some(target) = target {
                let then = if lower.contains("al coda") {
                    Some(Exit::Coda)
                } else if lower.contains("al fine") {
                    Some(Exit::Fine)
                } else {
                    None
                };
                self.bars[b].form.jump = Some(Jump {
                    target,
                    then,
                    retake: lower.contains("con rip"),
                });
                words_used = true;
            }
            let tempo_direction = d.types.iter().any(|t| matches!(t, DirType::Metronome(..)));
            for t in &d.types {
                match t {
                    DirType::Rehearsal(r) => {
                        if !r.is_empty() && r.chars().all(|c| c.is_ascii_alphanumeric()) {
                            self.bars[b].form.rehearsal.get_or_insert_with(|| r.clone());
                        } else {
                            self.skip(
                                "rehearsal mark that is not letters and digits",
                                self.bar_label(b),
                                label.clone(),
                            );
                        }
                    }
                    DirType::Segno => {
                        if !s.contains_key("dalsegno") {
                            self.bars[b].form.label = Some(JumpLabel::Segno);
                        }
                    }
                    DirType::Coda => {
                        if !s.contains_key("tocoda") {
                            self.bars[b].form.label = Some(JumpLabel::Coda);
                        }
                    }
                    DirType::Metronome(reminder, unit, dots, per_minute) => {
                        let bpm = unit
                            .and_then(|u| Duration::new(u, *dots))
                            .zip(*per_minute)
                            .map(|(dur, n)| {
                                let q = dur.length() / Value::Quarter.length()
                                    * Fraction::new(i64::from(n), 1);
                                (q.numer() as f64 / q.denom() as f64).round() as u32
                            });
                        match bpm.filter(|_| pos < bar_len) {
                            // A reminder only opens a fragment: the first beat, and
                            // only one Breve marked, since editors parenthesise freely.
                            Some(n)
                                if n > 0 && *reminder && d.continued && b == 0 && pos.is_zero() =>
                            {
                                self.bars[b].tempo.push((pos, TempoItem::Reminder(n)))
                            }
                            Some(n) if n > 0 => self.bars[b].tempo.push((pos, TempoItem::Tempo(n))),
                            _ => self.skip("metronome", self.bar_label(b), label.clone()),
                        }
                    }
                    DirType::Dynamics(names) => {
                        for name in names {
                            match name.parse::<Dynamic>() {
                                Ok(dy) if d.dyn_line && pos < bar_len && voice.is_some() => {
                                    self.bars[b].dynamics.push((voice.expect("some"), pos, dy));
                                }
                                Ok(dy) => self.dynamic(voice, b, pos, dy, bar_len, &label),
                                Err(_) => self.skip(
                                    &format!("{name} (dynamic)"),
                                    self.bar_label(b),
                                    label.clone(),
                                ),
                            }
                        }
                    }
                    DirType::Wedge(ty, n) => match ty.as_str() {
                        "crescendo" | "diminuendo" => {
                            let kind = if ty == "crescendo" {
                                SpanKind::Cresc
                            } else {
                                SpanKind::Dim
                            };
                            match voice {
                                Some(v) => {
                                    open.insert(
                                        (p, "wedge", *n),
                                        (End::Beat(b, pos, Some(v)), kind),
                                    );
                                    if d.placement == Some(Placement::Above) {
                                        self.wedges_above.insert((p, *n));
                                    } else {
                                        self.wedges_above.remove(&(p, *n));
                                    }
                                    if d.dyn_line {
                                        self.dyn_wedges.insert((p, *n));
                                    } else {
                                        self.dyn_wedges.remove(&(p, *n));
                                    }
                                }
                                None => self.skip("wedge", self.bar_label(b), label.clone()),
                            }
                        }
                        "stop" => {
                            if let Some((start, kind)) = open.remove(&(p, "wedge", *n)) {
                                let read = self.spans.len();
                                let above = self.wedges_above.remove(&(p, *n));
                                if self.dyn_wedges.remove(&(p, *n))
                                    && let End::Beat(sb, spos, Some(v)) = start
                                    && let Some(end) = self.beat_end(b, pos).or(Some((b, pos)))
                                {
                                    self.spans.push((
                                        kind,
                                        End::Beat(sb, spos, Some(v)),
                                        End::Beat(end.0, end.1, Some(v)),
                                    ));
                                } else {
                                    self.close(kind, start, b, pos, voice, &label);
                                }
                                if above && self.spans.len() > read {
                                    self.span_sides.insert(read, Placement::Above);
                                }
                            }
                        }
                        _ => {}
                    },
                    DirType::Octave(ty, size, n) => {
                        if *size != 8 {
                            self.skip(
                                "octave shift other than 8",
                                self.bar_label(b),
                                label.clone(),
                            );
                            continue;
                        }
                        match ty.as_str() {
                            "down" | "up" => {
                                let kind = if ty == "down" {
                                    SpanKind::Ottava8va
                                } else {
                                    SpanKind::Ottava8vb
                                };
                                if let Some(v) = voice {
                                    open.insert(
                                        (p, "octave", *n),
                                        (End::Beat(b, pos, Some(v)), kind),
                                    );
                                }
                            }
                            "stop" => {
                                if let Some((start, kind)) = open.remove(&(p, "octave", *n)) {
                                    self.close(kind, start, b, pos, voice, &label);
                                }
                            }
                            _ => {}
                        }
                    }
                    DirType::Pedal(ty, n) => match ty.as_str() {
                        "start" => {
                            if let Some(v) = voice {
                                open.insert(
                                    (p, "pedal", *n),
                                    (End::Beat(b, pos, Some(v)), SpanKind::Pedal),
                                );
                            }
                        }
                        "stop" => {
                            if let Some((start, kind)) = open.remove(&(p, "pedal", *n)) {
                                self.close(kind, start, b, pos, voice, &label);
                            }
                        }
                        _ => self.skip(&format!("pedal {ty}"), self.bar_label(b), label.clone()),
                    },
                    DirType::Dashes(ty, n) => match ty.as_str() {
                        "start" => {
                            let kind = if lower.starts_with("accel") {
                                Some(SpanKind::Accel { to: None })
                            } else if lower.starts_with("rit") || lower.starts_with("rall") {
                                Some(SpanKind::Rit { to: None })
                            } else {
                                None
                            };
                            if let Some(kind) = kind.filter(|_| p == 0) {
                                open.insert((p, "dashes", *n), (End::Beat(b, pos, None), kind));
                                words_used = true;
                            }
                        }
                        "stop" => {
                            if let Some((start, kind)) = open.remove(&(p, "dashes", *n)) {
                                let to = s
                                    .get("tempo")
                                    .and_then(|t| t.parse::<f64>().ok())
                                    .map(|t| t.round() as u32);
                                let kind = match kind {
                                    SpanKind::Rit { .. } => SpanKind::Rit { to },
                                    SpanKind::Accel { .. } => SpanKind::Accel { to },
                                    k => k,
                                };
                                self.close(kind, start, b, pos, None, &label);
                            }
                        }
                        _ => {}
                    },
                    DirType::Words(_) => {}
                    DirType::Symbol(glyph) if glyph.starts_with("fermata") && pos < bar_len => {
                        if !self.bars[b]
                            .tempo
                            .iter()
                            .any(|(o, i)| *o == pos && *i == TempoItem::Fermata)
                        {
                            self.bars[b].tempo.push((pos, TempoItem::Fermata));
                        }
                    }
                    DirType::Symbol(glyph) => {
                        self.skip(&format!("symbol {glyph}"), self.bar_label(b), label.clone())
                    }
                    DirType::Other(name) => self.skip(name, self.bar_label(b), label.clone()),
                }
            }
            if words_text.is_empty() || words_used {
                continue;
            }
            // `(f)` at the first beat: a fragment's dynamic reminder.
            if let Some(d) = words_text
                .strip_prefix('(')
                .and_then(|w| w.strip_suffix(')'))
                .and_then(|w| w.parse::<Dynamic>().ok())
                && b == 0
                && pos.is_zero()
                && let Some(e) = voice.and_then(|v| self.event_at(v, b, pos))
                && self.planned[e].reminder.is_none()
            {
                self.planned[e].reminder = Some(d);
                continue;
            }
            // The words written beside `times=`, which carries the count.
            if let Some(n) = lower
                .strip_prefix("play ")
                .and_then(|r| r.strip_suffix(" times"))
                .and_then(|n| n.parse::<u32>().ok())
                && self.repeat_counted(b, n)
            {
                continue;
            }
            let technique = matches!(
                lower.trim_end_matches('.'),
                "pizz" | "arco" | "con sord" | "senza sord"
            );
            if technique {
                continue;
            }
            if lower == "a tempo" && pos < bar_len {
                self.bars[b].tempo.push((pos, TempoItem::ATempo));
                continue;
            }
            if (tempo_direction || d.tempo_line) && pos < bar_len {
                // A tempo is written above; only below is a placement.
                let text = Text {
                    text: words_text.clone(),
                    placement: d.placement.filter(|p| *p == Placement::Below),
                };
                self.bars[b].tempo.push((pos, TempoItem::Text(text)));
                continue;
            }
            match voice.and_then(|v| self.event_at(v, b, pos)) {
                Some(e) => self.planned[e].texts.push(Text {
                    text: words_text.clone(),
                    placement: d.placement,
                }),
                None => self.skip(
                    &format!("words \"{words_text}\" between notes"),
                    self.bar_label(b),
                    label.clone(),
                ),
            }
        }
        if let Some(from) = marked {
            self.onward_spans.extend(from..self.spans.len());
        }
        self.bars[b]
            .tempo
            .sort_by_key(|(o, item)| (*o, crate::print::tempo_rank(item)));
    }

    /// Whether a repeat ending at or after bar `b` is played `n` times.
    pub(crate) fn repeat_counted(&self, b: usize, n: u32) -> bool {
        self.bars[b..]
            .iter()
            .find_map(|bar| bar.form.repeat_end)
            .is_some_and(|times| times == n)
    }

    pub(crate) fn dynamic(
        &mut self,
        voice: Option<(usize, usize)>,
        b: usize,
        pos: Fraction,
        d: Dynamic,
        bar_len: Fraction,
        label: &Option<String>,
    ) {
        let Some(v) = voice else {
            self.skip(
                "dynamic on a staff with no notes",
                self.bar_label(b),
                label.clone(),
            );
            return;
        };
        match self.event_at(v, b, pos) {
            Some(e) if self.planned[e].dynamic.is_none() => self.planned[e].dynamic = Some(d),
            _ if pos < bar_len => self.bars[b].dynamics.push((v, pos, d)),
            _ => self.skip(
                "dynamic at the end of a measure",
                self.bar_label(b),
                label.clone(),
            ),
        }
    }

    /// Ends a span opened at `start`: on the same voice's events when it can,
    /// otherwise at beat positions (hairpins on the `dyn:` line, rit. and
    /// accel. on the `tempo:` line).
    pub(crate) fn close(
        &mut self,
        kind: SpanKind,
        start: End,
        b: usize,
        pos: Fraction,
        voice: Option<(usize, usize)>,
        label: &Option<String>,
    ) {
        let End::Beat(sb, spos, sv) = start else {
            return;
        };
        let on_tempo = matches!(kind, SpanKind::Rit { .. } | SpanKind::Accel { .. });
        if !on_tempo {
            let v = sv.or(voice);
            if let Some(v) = v {
                let first = self.event_at(v, sb, spos).or_else(|| {
                    self.planned.iter().enumerate().position(|(i, e)| {
                        e.voice == v
                            && !e.grace
                            && self.markable(i)
                            && (e.bar > sb || (e.bar == sb && e.onset >= spos))
                    })
                });
                let last = self.event_before(v, b, pos);
                if let (Some(a), Some(z)) = (first, last)
                    && a <= z
                    && self.planned[a].voice == self.planned[z].voice
                {
                    self.spans.push((kind, End::Event(a), End::Event(z)));
                    return;
                }
                if matches!(kind, SpanKind::Cresc | SpanKind::Dim) {
                    let end = self.beat_end(b, pos).filter(|e| *e > (sb, spos));
                    if let Some((eb, epos)) = end {
                        self.spans.push((
                            kind,
                            End::Beat(sb, spos, Some(v)),
                            End::Beat(eb, epos, Some(v)),
                        ));
                        return;
                    }
                }
            }
            self.skip(span_name(kind), self.bar_label(b), label.clone());
            return;
        }
        // A line going on past a fragment's end stops at its last bar's end,
        // which is no beat.
        let onward = b + 1 == self.bars.len() && self.tempo_onward;
        match self.beat_end(b, pos) {
            Some((eb, epos)) if (eb, epos) > (sb, spos) => {
                self.spans
                    .push((kind, End::Beat(sb, spos, None), End::Beat(eb, epos, None)));
            }
            None if onward && (b, pos) > (sb, spos) => {
                self.spans
                    .push((kind, End::Beat(sb, spos, None), End::Beat(b, pos, None)));
            }
            _ => self.skip(span_name(kind), self.bar_label(b), label.clone()),
        }
    }

    /// The same item twice at one beat is invalid Breve: the second is
    /// dropped and said so.
    pub(crate) fn drop_repeats(&mut self) {
        fn first_only<T: PartialEq + Clone>(items: &mut Vec<T>) -> usize {
            let before = items.len();
            let mut kept: Vec<T> = Vec::new();
            for item in items.drain(..) {
                if !kept.contains(&item) {
                    kept.push(item);
                }
            }
            *items = kept;
            before - items.len()
        }
        for b in 0..self.bars.len() {
            let bar = &mut self.bars[b];
            let repeats = first_only(&mut bar.tempo)
                + first_only(&mut bar.chords)
                + first_only(&mut bar.dynamics);
            for _ in 0..repeats {
                self.skip("repeated item at one beat", self.bar_label(b), None);
            }
        }
    }

    /// A position as a beat inside a bar: the end of a bar is the next bar's start.
    pub(crate) fn beat_end(&self, b: usize, pos: Fraction) -> Option<(usize, Fraction)> {
        let len = self.bars[b]
            .len
            .unwrap_or_else(|| self.bars[b].meter.expect("set").bar_length());
        if pos < len {
            Some((b, pos))
        } else if b + 1 < self.bars.len() {
            Some((b + 1, Fraction::ZERO))
        } else {
            None
        }
    }

    /// Slurs and trill lines, from the notes' notations.
    pub(crate) fn notations_spans(
        &mut self,
        p: usize,
        b: usize,
        _m: &MeasureIn,
        open: &mut HashMap<(usize, &'static str, u8), (End, SpanKind)>,
    ) {
        let refs: Vec<NoteRef> = self
            .note_refs
            .iter()
            .filter(|r| r.part == p && self.planned[r.pid].bar == b)
            .cloned()
            .collect();
        for r in refs {
            for n in &r.notes {
                for &(start, number, place) in &n.slurs {
                    if start && let Some(place) = place {
                        self.slur_sides
                            .insert((p, number), (place, n.stem_up, n.staff));
                    }
                    let read = self.spans.len();
                    self.event_span(p, r.pid, start, "slur", number, SpanKind::Slur, open);
                    if !start {
                        if self.spans.len() > read {
                            self.slur_side(p, number, n.staff);
                        } else {
                            self.slur_sides.remove(&(p, number));
                        }
                    }
                }
                for (start, number) in &n.wavy {
                    self.event_span(p, r.pid, *start, "wavy", *number, SpanKind::Trill, open);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn event_span(
        &mut self,
        p: usize,
        pid: usize,
        start: bool,
        what: &'static str,
        number: u8,
        kind: SpanKind,
        open: &mut HashMap<(usize, &'static str, u8), (End, SpanKind)>,
    ) {
        let key = (p, what, number);
        if start {
            if open.contains_key(&key) {
                return;
            }
            open.insert(key, (End::Event(pid), kind));
            return;
        }
        let Some((End::Event(a), kind)) = open.remove(&key) else {
            return;
        };
        let label = Some(self.staff_label(p, self.planned[pid].voice.1 / 16));
        if a == pid && kind == SpanKind::Trill && !self.by_breve {
            let marks = &mut self.planned[pid].marks;
            if !marks.contains(&Mark::Tr) {
                marks.push(Mark::Tr);
                marks.sort();
            }
            return;
        }
        if (a == pid && kind != SpanKind::Slur && kind != SpanKind::Trill)
            || self.planned[a].voice != self.planned[pid].voice
            || (!self.by_breve && (self.planned[a].grace || self.planned[pid].grace))
        {
            // Said where it starts, which is where it is drawn.
            self.skip(
                &format!("{} across voices or on grace notes", span_name(kind)),
                self.bar_label(self.planned[a].bar),
                label,
            );
            return;
        }
        self.spans.push((kind, End::Event(a), End::Event(pid)));
    }

    /// Keeps a slur's side where it is not the one it is drawn on unmarked:
    /// away from the stems, or across staves toward its voice's own staff.
    pub(crate) fn slur_side(&mut self, p: usize, number: u8, to: usize) {
        let Some((place, stem_up, from)) = self.slur_sides.remove(&(p, number)) else {
            return;
        };
        let Some(&(SpanKind::Slur, End::Event(a), _)) = self.spans.last() else {
            return;
        };
        let home = self.planned[a].voice.1 / 16;
        let usual = if from != to {
            Some(if home > from.min(to) {
                Placement::Below
            } else {
                Placement::Above
            })
        } else {
            stem_up.map(|up| {
                if up {
                    Placement::Below
                } else {
                    Placement::Above
                }
            })
        };
        if usual != Some(place) {
            self.span_sides.insert(self.spans.len() - 1, place);
        }
    }

    /// Ties and connectors need a note after them in the voice.
    pub(crate) fn check_connectors(&mut self) {
        let mut by_voice: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        let order: Vec<usize> = self.voice_order();
        for pid in order {
            by_voice
                .entry(self.planned[pid].voice)
                .or_default()
                .push(pid);
        }
        let mut dropped = Vec::new();
        let mut partial = Vec::new();
        for ids in by_voice.values() {
            for (k, &pid) in ids.iter().enumerate() {
                let Some(c) = self.planned[pid].connector else {
                    continue;
                };
                let next = ids.get(k + 1).map(|n| &self.planned[*n]);
                let ok = match next {
                    Some(n) if n.kind.is_sounding() => {
                        c != Connector::Tie
                            || tie_keys(&self.planned[pid].kind)
                                .iter()
                                .any(|p| tie_keys(&n.kind).contains(p))
                    }
                    None => true,
                    _ => false,
                };
                if !ok {
                    dropped.push(pid);
                } else if c == Connector::Tie
                    && let Some(n) = next
                {
                    // Breve ties a chord as a whole: every note that goes on.
                    // A file tying only some of them, or one note to nothing,
                    // says more than that, and is said so.
                    let going_on = tie_keys(&self.planned[pid].kind)
                        .iter()
                        .filter(|p| tie_keys(&n.kind).contains(p))
                        .count();
                    let tied = self
                        .note_refs
                        .iter()
                        .find(|r| r.pid == pid)
                        .map_or(0, |r| r.notes.iter().filter(|x| x.tie_start).count());
                    if tied != going_on {
                        partial.push(pid);
                    }
                }
            }
        }
        // Voices were walked in a map's order: sorted, a report reads the same
        // on every run.
        partial.sort_unstable();
        dropped.sort_unstable();
        for pid in partial {
            let b = self.bar_label(self.planned[pid].bar);
            self.skip("tie on only some of a chord's notes", b, None);
        }
        for pid in dropped {
            self.planned[pid].connector = None;
            let b = self.bar_label(self.planned[pid].bar);
            self.skip("tie or glissando to no matching note", b, None);
        }
    }

    /// Planned events in each voice's order: bars, then the items as laid out.
    pub(crate) fn voice_order(&self) -> Vec<usize> {
        fn walk(items: &[Item], out: &mut Vec<usize>) {
            for it in items {
                match it {
                    Item::Event(e) => out.push(*e),
                    Item::Grace(_, ids) => out.extend(ids),
                    Item::Tuplet(_, _, inner) => walk(inner, out),
                    Item::Marker(_) => {}
                }
            }
        }
        let mut out = Vec::new();
        for bar in &self.bars {
            for items in bar.voices.values() {
                walk(items, &mut out);
            }
        }
        out
    }

    // ---- stage 3 ----

    pub(crate) fn build(&mut self, with_form: bool) -> Result<Score, String> {
        self.drop_repeats();
        let mut b = ScoreBuilder::new();
        b.header(Header {
            version: crate::language_version().to_owned(),
            title: self.title.clone(),
            composer: self.composer.clone(),
            extensions: self.header_extensions(),
        });
        let mut staves: Vec<Vec<StaffId>> = Vec::new();
        for (p, part) in self.parts.iter().enumerate() {
            let given = self
                .staff_names
                .get(&self.shorts[p])
                .filter(|n| n.len() == part.staves);
            let names: Vec<(Option<String>, Option<Clef>)> = (1..=part.staves)
                .map(|s| {
                    let name = match part.staves {
                        _ if given.is_some() => given.map(|g| g[s - 1].clone()),
                        1 => None,
                        2 => Some(if s == 1 {
                            "R".to_owned()
                        } else {
                            "L".to_owned()
                        }),
                        _ => Some(format!("S{s}")),
                    };
                    let unstated = self.inferred_clefs.contains(&self.staff_label(p, s));
                    let clef = self.clefs[p].get(s - 1).copied().flatten();
                    (name, clef.filter(|_| !unstated))
                })
                .collect();
            let refs: Vec<(Option<&str>, Option<Clef>)> =
                names.iter().map(|(n, c)| (n.as_deref(), *c)).collect();
            let name = if part.name.is_empty() {
                self.shorts[p].clone()
            } else {
                part.name.clone()
            };
            let ids = b
                .instrument(&self.shorts[p], Some(&name), &refs)
                .map_err(|e| e.to_string())?;
            for (s, id) in ids.iter().enumerate() {
                if let Some(kit) = self.kits.get(&(p, s + 1)) {
                    for (place, sound) in &kit.added {
                        b.add_sound(*id, *place, *sound)
                            .map_err(|e| e.to_string())?;
                    }
                }
            }
            if let Some(t) = part.transpose {
                b.sounds(&self.shorts[p], t).map_err(|e| e.to_string())?;
            }
            if let Some(abbr) = part
                .abbreviation
                .as_deref()
                .map(one_line)
                .filter(|a| *a != self.shorts[p])
            {
                b.abbr(&self.shorts[p], &abbr).map_err(|e| e.to_string())?;
            }
            staves.push(ids);
        }
        let groups = self.groups.clone();
        let mut sorted = groups;
        sorted.sort_by_key(|(level, start, _)| (*level, *start));
        for (level, start, end) in sorted {
            let shorts: Vec<&str> = self.shorts[start..end.min(self.shorts.len())]
                .iter()
                .map(String::as_str)
                .collect();
            if b.group(level, &shorts).is_err() {
                self.skip("part-group Breve cannot draw", None, None);
            }
        }
        let staff_of = |v: (usize, usize)| staves[v.0][v.1 / 16 - 1];
        let mut ids: HashMap<usize, EventId> = HashMap::new();
        let bars = self.bars.clone();
        for (i, bar) in bars.iter().enumerate() {
            if let Some((number, title)) = &bar.movement {
                b.movement(*number, title.as_deref())
                    .map_err(|e| e.to_string())?;
            }
            b.bar(
                bar.number,
                bar.key.expect("set"),
                bar.meter.expect("set"),
                bar.len,
            )
            .map_err(|e| e.to_string())?;
            if with_form {
                b.form(bar.form.clone()).map_err(|e| e.to_string())?;
            }
            for (o, t) in &bar.tempo {
                b.tempo(*o, t.clone()).map_err(|e| e.to_string())?;
            }
            for (o, c) in &bar.chords {
                b.chord(*o, c.clone()).map_err(|e| e.to_string())?;
            }
            for (v, items) in &bar.voices {
                b.voice(staff_of(*v), (v.1 % 16) as u8)
                    .map_err(|e| e.to_string())?;
                self.items(&mut b, items, &mut ids, staff_of(*v))?;
            }
            for (v, o, d) in &bar.dynamics {
                b.voice_dynamic(staff_of(*v), (v.1 % 16) as u8, *o, *d)
                    .map_err(|e| e.to_string())?;
            }
            let _ = i;
        }
        let mut onward_spans = std::mem::take(&mut self.onward_spans);
        for (i, (kind, _, end)) in self.spans.iter().enumerate() {
            if let End::Event(pid) = end
                && self.onward_events.remove(&(*pid, span_tag(kind)))
            {
                onward_spans.insert(i);
            }
        }
        for (i, (kind, start, end)) in self.spans.clone().into_iter().enumerate() {
            let anchor = |e: &End| match e {
                End::Event(pid) => ids.get(pid).map(|id| Anchor::Event(*id)),
                End::Beat(bar, offset, voice) => Some(Anchor::Beat {
                    bar: *bar,
                    offset: *offset,
                    scope: match voice {
                        Some(v) => BeatScope::Voice {
                            staff: staff_of(*v),
                            voice: (v.1 % 16) as u8,
                        },
                        None => BeatScope::Score,
                    },
                }),
            };
            // A span at a voice's first event, or the very start, marked
            // `cont-` continues from before.
            let line = match &start {
                End::Event(pid) => {
                    let e = &self.planned[*pid];
                    let first = !self
                        .planned
                        .iter()
                        .any(|o| o.voice == e.voice && (o.bar, o.onset) < (e.bar, e.onset));
                    first.then(|| {
                        (
                            e.voice.0,
                            SpanLine::Notes {
                                staff: staff_of(e.voice),
                                voice: (e.voice.1 % 16) as u8,
                            },
                        )
                    })
                }
                End::Beat(0, offset, voice) if offset.is_zero() => Some(match voice {
                    Some(v) => (
                        v.0,
                        SpanLine::Dyn {
                            staff: staff_of(*v),
                            voice: (v.1 % 16) as u8,
                        },
                    ),
                    None => (0, SpanLine::Tempo),
                }),
                End::Beat(..) => None,
            };
            // Matched by where it starts: its voice, bar and position.
            let at = match &start {
                End::Event(pid) => {
                    let e = &self.planned[*pid];
                    (Some(e.voice), e.bar, e.onset)
                }
                End::Beat(bar, pos, v) => (*v, *bar, *pos),
            };
            let before = line.filter(|_| {
                let dyn_line = matches!(kind, SpanKind::Cresc | SpanKind::Dim)
                    && matches!(start, End::Beat(_, _, Some(_)));
                let key = (at.0, at.1, at.2, std::mem::discriminant(&kind), dyn_line);
                match self.continued.iter().position(|c| *c == key) {
                    Some(i) => {
                        self.continued.remove(i);
                        true
                    }
                    None => false,
                }
            });
            let first = match before {
                Some((_, l)) => Some(Anchor::Before(l)),
                None => anchor(&start),
            };
            let onward = onward_spans.contains(&i);
            let last_anchor = if onward { None } else { anchor(&end) };
            if let Some(s) = first
                && (onward || last_anchor.is_some())
            {
                b.span(Span {
                    kind,
                    place: self.span_sides.get(&i).copied(),
                    start: s,
                    end: last_anchor,
                })
                .map_err(|e| e.to_string())?;
            }
        }
        // Lyrics: each sung note's syllables, holds filling the rest of a bar's verse.
        let planned = self.planned.clone();
        let mut sung: HashMap<(usize, (usize, usize)), Vec<u8>> = HashMap::new();
        for (pid, e) in planned.iter().enumerate() {
            for (verse, _) in &e.lyrics {
                sung.entry((e.bar, e.voice)).or_default().push(*verse);
            }
            let _ = pid;
        }
        let mut lost = 0;
        for ((bar, v), mut verses) in sung {
            verses.sort();
            verses.dedup();
            let Some(slots) = b.syllable_events(bar, staff_of(v), (v.1 % 16) as u8) else {
                continue;
            };
            let by_id: HashMap<EventId, usize> = ids.iter().map(|(pid, id)| (*id, *pid)).collect();
            for verse in verses {
                let mut any = false;
                for id in &slots {
                    let pid = by_id[id];
                    let lyric = planned[pid]
                        .lyrics
                        .iter()
                        .find(|(vv, _)| *vv == verse)
                        .map(|(_, l)| l.clone());
                    if lyric.is_some() {
                        any = true;
                    }
                    b.lyric(*id, verse, lyric.unwrap_or(Lyric::Hold))
                        .map_err(|e| e.to_string())?;
                }
                let on_slots = slots
                    .iter()
                    .filter(|id| planned[by_id[id]].lyrics.iter().any(|(vv, _)| *vv == verse))
                    .count();
                let all = planned
                    .iter()
                    .filter(|e| {
                        e.bar == bar && e.voice == v && e.lyrics.iter().any(|(vv, _)| *vv == verse)
                    })
                    .count();
                lost += all - on_slots;
                let _ = any;
            }
        }
        for _ in 0..lost {
            self.skip("syllable on a grace note or a note tied into", None, None);
        }
        b.build().map_err(|e| e.to_string())
    }

    /// The speed of two notes alternating, if `inner` is a tremolo pair:
    /// two notes or chords of one written length, the first marked as its
    /// start.
    pub(crate) fn alternating(&self, inner: &[Item]) -> Option<Tremolo> {
        let pids: Vec<usize> = inner
            .iter()
            .filter_map(|i| match i {
                Item::Event(pid) => Some(Some(*pid)),
                Item::Marker(_) => None,
                _ => Some(None),
            })
            .collect::<Option<_>>()?;
        let [a, b] = pids[..] else {
            return None;
        };
        let (x, y) = (&self.planned[a], &self.planned[b]);
        let pair = x.kind.is_sounding()
            && y.kind.is_sounding()
            && x.kind.duration() == y.kind.duration()
            && !x
                .marks
                .iter()
                .chain(&y.marks)
                .any(|m| m.tremolo().is_some());
        x.fingered.filter(|_| pair)
    }

    pub(crate) fn items(
        &self,
        b: &mut ScoreBuilder,
        items: &[Item],
        ids: &mut HashMap<usize, EventId>,
        _staff: StaffId,
    ) -> Result<(), String> {
        for it in items {
            match it {
                Item::Event(pid) => {
                    let e = &self.planned[*pid];
                    let mut spec = EventSpec::new(e.kind.clone());
                    for m in &e.marks {
                        spec = spec.mark(*m);
                    }
                    if let Some(c) = e.connector {
                        spec = spec.connector(c);
                    }
                    if let Some(d) = e.dynamic {
                        spec = spec.dynamic(d);
                    }
                    if let Some(d) = e.reminder {
                        spec = spec.reminder(d);
                    }
                    if e.tied_in {
                        spec = spec.tied_in();
                    }
                    for t in &e.texts {
                        spec = spec.text(t.clone());
                    }
                    let id = b.event(spec).map_err(|e| e.to_string())?;
                    ids.insert(*pid, id);
                }
                // A group whose notes were all dropped (and reported) is
                // left out, not written empty.
                Item::Tuplet(_, _, inner) if !has_event(inner) => {
                    self.items(b, inner, ids, _staff)?;
                }
                Item::Tuplet(2, 1, inner) if self.alternating(inner).is_some() => {
                    let t = self.alternating(inner).expect("checked");
                    b.start_tremolo(t).map_err(|e| e.to_string())?;
                    self.items(b, inner, ids, _staff)?;
                    b.end_tuplet().map_err(|e| e.to_string())?;
                }
                Item::Tuplet(a, n, inner) => {
                    b.start_tuplet(*a, *n).map_err(|e| e.to_string())?;
                    self.items(b, inner, ids, _staff)?;
                    b.end_tuplet().map_err(|e| e.to_string())?;
                }
                Item::Grace(_, pids) if pids.is_empty() => {}
                Item::Grace(slashed, pids) => {
                    b.start_grace(*slashed).map_err(|e| e.to_string())?;
                    for pid in pids {
                        let e = &self.planned[*pid];
                        let mut spec = EventSpec::new(e.kind.clone());
                        if e.tied_in {
                            spec = spec.tied_in();
                        }
                        let id = b.event(spec).map_err(|e| e.to_string())?;
                        ids.insert(*pid, id);
                    }
                    b.end_grace().map_err(|e| e.to_string())?;
                }
                Item::Marker(m) => b.marker(*m).map_err(|e| e.to_string())?,
            }
        }
        Ok(())
    }
}

/// A repeated-note tremolo from `<tremolo>`: `single` strokes add to the
/// note's own flags; past thirty-seconds it is taken as unmeasured.
pub(crate) fn repeated(tremolo: Option<&(String, u32)>, value: Option<Value>) -> Option<Tremolo> {
    let (ty, marks) = tremolo?;
    match ty.as_str() {
        "unmeasured" => Some(Tremolo::Unmeasured),
        "single" if *marks > 0 => {
            let own = value.map_or(4, |v| v.denominator().max(4));
            let den = own.checked_shl(*marks).unwrap_or(u32::MAX);
            Some(
                Value::from_denominator(den)
                    .map(Tremolo::Measured)
                    .filter(|t| matches!(t, Tremolo::Measured(v) if Tremolo::VALUES.contains(v)))
                    .unwrap_or(Tremolo::Unmeasured),
            )
        }
        _ => None,
    }
}

/// Alternating notes' speed from the beams between them.
pub(crate) fn beamed(marks: u32) -> Tremolo {
    match marks {
        1 => Tremolo::Measured(Value::Eighth),
        2 => Tremolo::Measured(Value::Sixteenth),
        3 => Tremolo::Measured(Value::ThirtySecond),
        _ => Tremolo::Unmeasured,
    }
}

/// Whether a measured tremolo fits the note it repeats, as section 14 asks.
pub(crate) fn fits(tremolo: Tremolo, written: Duration) -> bool {
    match tremolo {
        Tremolo::Unmeasured => true,
        Tremolo::Measured(v) => {
            let n = written.length() / v.length();
            n.denom() == 1 && n.numer() >= 2
        }
    }
}

/// Whether items hold a note, chord or rest, at any depth.
pub(crate) fn has_event(items: &[Item]) -> bool {
    items.iter().any(|i| match i {
        Item::Event(_) => true,
        Item::Tuplet(_, _, inner) => has_event(inner),
        Item::Grace(_, pids) => !pids.is_empty(),
        Item::Marker(_) => false,
    })
}

/// A voice's technique and mute in force.
pub(crate) type InForce = (Option<Technique>, Option<bool>);

/// An open tuplet: its ratio, and for one inferred from `time-modification`
/// alone, the written length that fills it and the length so far.
pub(crate) type OpenTuplet = (u32, u32, Option<(Fraction, Fraction)>);

/// The notes of one planned event, kept to find their slurs and trill lines.
#[derive(Clone, Debug)]
pub(crate) struct NoteRef {
    pub(crate) part: usize,
    pub(crate) notes: Vec<NoteIn>,
    pub(crate) pid: usize,
}

/// Where a span continued from before starts: voice, bar, position, kind,
/// and whether on a `dyn:` line.
pub(crate) type ContinuedAt = (
    Option<(usize, usize)>,
    usize,
    Fraction,
    std::mem::Discriminant<SpanKind>,
    bool,
);

/// A technique change: staff, position, marker, order in the measure, and
/// the voice it names.
pub(crate) type TechniqueChange = (usize, Fraction, Marker, usize, Option<(usize, u8)>);

/// The MusicXML element a span is drawn with.
pub(crate) fn span_tag(kind: &SpanKind) -> &'static str {
    match kind {
        SpanKind::Slur => "slur",
        SpanKind::Trill => "wavy",
        SpanKind::Cresc | SpanKind::Dim => "wedge",
        SpanKind::Rit { .. } | SpanKind::Accel { .. } => "dashes",
        SpanKind::Pedal => "pedal",
        SpanKind::Ottava8va | SpanKind::Ottava8vb => "octave",
    }
}

pub(crate) fn span_name(kind: SpanKind) -> &'static str {
    match kind {
        SpanKind::Slur => "slur",
        SpanKind::Cresc | SpanKind::Dim => "wedge",
        SpanKind::Trill => "trill line",
        SpanKind::Ottava8va | SpanKind::Ottava8vb => "octave-shift",
        SpanKind::Pedal => "pedal",
        SpanKind::Rit { .. } | SpanKind::Accel { .. } => "rit. or accel. line",
    }
}

/// What a tie matches an event's notes by: pitches as spelled, or places.
fn tie_keys(kind: &EventKind) -> Vec<String> {
    match kind {
        EventKind::Hit { hits, .. } => hits.iter().map(|h| h.place.to_string()).collect(),
        _ => pitches(kind).iter().map(ToString::to_string).collect(),
    }
}

pub(crate) fn pitches(kind: &EventKind) -> &[Pitch] {
    match kind {
        EventKind::Note { pitch, .. } => std::slice::from_ref(pitch),
        EventKind::Chord { pitches, .. } => pitches,
        _ => &[],
    }
}

/// Written pitch to concert pitch, for a part that sounds at `sounds`.
/// The letter steps from `from` to `to`, when they are the same key spelt
/// two ways (C# and Db major); otherwise none.
pub(crate) fn enharmonic_steps(from: Key, to: Key) -> i32 {
    let pc = |k: Key| {
        Pitch::new(k.tonic(), k.accidental(), 4).map_or(0, |p| p.semitone().rem_euclid(12))
    };
    if from == to || from.is_minor() != to.is_minor() || pc(from) != pc(to) {
        return 0;
    }
    let d = (to.tonic().index() - from.tonic().index()).rem_euclid(7);
    if d > 3 { d - 7 } else { d }
}

/// A transposed part's pitches spelt `steps` letters on, at the same pitch.
pub(crate) fn respelled(kind: EventKind, steps: i32) -> EventKind {
    if steps == 0 {
        return kind;
    }
    let moved = |p: Pitch| p.shift(steps, 0).unwrap_or(p);
    match kind {
        EventKind::Note { pitch, duration } => EventKind::Note {
            pitch: moved(pitch),
            duration,
        },
        EventKind::Chord { pitches, duration } => EventKind::Chord {
            pitches: pitches.into_iter().map(moved).collect(),
            duration,
        },
        other => other,
    }
}

pub(crate) fn concert(kind: EventKind, sounds: Interval) -> EventKind {
    let moved = |p: Pitch| {
        p.transpose(sounds)
            .or_else(|| p.shift(sounds.steps() + 1, sounds.semitones()))
            .or_else(|| p.shift(sounds.steps() - 1, sounds.semitones()))
            .unwrap_or(p)
    };
    match kind {
        EventKind::Note { pitch, duration } => EventKind::Note {
            pitch: moved(pitch),
            duration,
        },
        EventKind::Chord { pitches, duration } => EventKind::Chord {
            pitches: pitches.into_iter().map(moved).collect(),
            duration,
        },
        other => other,
    }
}

pub(crate) fn with_duration(kind: &EventKind, duration: Duration) -> EventKind {
    match kind {
        EventKind::Note { pitch, .. } => EventKind::Note {
            pitch: *pitch,
            duration,
        },
        EventKind::Chord { pitches, .. } => EventKind::Chord {
            pitches: pitches.clone(),
            duration,
        },
        EventKind::Hit { hits, .. } => EventKind::Hit {
            hits: hits.clone(),
            duration,
        },
        _ => EventKind::Rest(duration),
    }
}

pub(crate) fn reduce(a: u32, b: u32) -> (u32, u32) {
    pub(crate) fn gcd(a: u32, b: u32) -> u32 {
        if b == 0 { a.max(1) } else { gcd(b, a % b) }
    }
    let g = gcd(a, b);
    (a / g, b / g)
}

/// One written value, dotted or not, of exactly this length.
pub(crate) fn exact_duration(length: Fraction) -> Option<Duration> {
    Value::ALL
        .iter()
        .flat_map(|v| (0..=2).filter_map(move |dots| Duration::new(*v, dots)))
        .find(|d| d.length() == length)
}

/// The key of a signature and mode; `None` for a mode other than major or minor.
pub(crate) fn key_of(fifths: i32, mode: &str) -> Option<Key> {
    const MAJOR: [&str; 15] = [
        "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
    ];
    const MINOR: [&str; 15] = [
        "Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "C#m", "G#m", "D#m",
        "A#m",
    ];
    let i = usize::try_from(fifths.clamp(-7, 7) + 7).ok()?;
    let name = match mode {
        "major" | "" => MAJOR[i],
        "minor" => MINOR[i],
        _ => return None,
    };
    name.parse().ok()
}

/// `1, 2, 3, 5` as `1-3`, `5`.
pub(crate) fn ranges(numbers: &[u32]) -> Vec<RangeInclusive<u32>> {
    let mut sorted = numbers.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out: Vec<RangeInclusive<u32>> = Vec::new();
    for n in sorted {
        match out.last_mut() {
            Some(r) if *r.end() + 1 == n => *r = *r.start()..=n,
            _ => out.push(n..=n),
        }
    }
    out
}

/// Breve names for the parts: the part's `id` when it is a Breve name and
/// not a generic `P1`, else from the abbreviation or the name, made a name
/// (capital first, letters and digits) and kept unique.
pub(crate) fn short_names(parts: &[PartIn]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        if is_label(&p.id) && !out.contains(&p.id) {
            out.push(p.id.clone());
            continue;
        }
        let source = p.abbreviation.clone().unwrap_or_else(|| p.name.clone());
        let mut name: String = source.chars().filter(char::is_ascii_alphanumeric).collect();
        if name.len() > 12 {
            name.truncate(12);
        }
        match name.chars().next() {
            Some(c) if c.is_ascii_uppercase() => {}
            Some(c) if c.is_ascii_lowercase() => {
                name = c.to_ascii_uppercase().to_string() + &name[1..];
            }
            _ => name = format!("P{}", i + 1),
        }
        let base = name.clone();
        let mut n = 2;
        while out.contains(&name) {
            name = format!("{base}{n}");
            n += 1;
        }
        out.push(name);
    }
    out
}

/// A Breve name, `[A-Z][A-Za-z0-9_]*`, other than a generic `P1`, `P2`.
pub(crate) fn is_label(id: &str) -> bool {
    let mut chars = id.chars();
    let generic =
        id.len() > 1 && id.starts_with('P') && id[1..].chars().all(|c| c.is_ascii_digit());
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !generic
}
/// Text on one line, its runs of white space as single spaces.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Timeline {
    /// Makes the score: laid out, built and validated. Where only its repeats
    /// and jumps fail, it is built again without them, and that is reported.
    pub(crate) fn finish(mut self) -> Result<Import, Vec<String>> {
        self.layout();
        let score = self.build(true).map_err(|e| vec![e])?;
        let problems = validate(&score);
        if problems.is_empty() {
            return Ok(self.into_import(score));
        }
        if !problems
            .iter()
            .all(|p| matches!(p.kind, ProblemKind::Form(_)))
        {
            return Err(invalid(&score, &problems));
        }
        self.skip(
            "the repeats and jumps, which do not make a playable form",
            None,
            None,
        );
        let score = self.build(false).map_err(|e| vec![e])?;
        let again = validate(&score);
        if again.is_empty() {
            Ok(self.into_import(score))
        } else {
            Err(invalid(&score, &again))
        }
    }

    fn into_import(self, score: Score) -> Import {
        Import {
            score,
            layout: self.breaks(),
            skipped: self.skipped,
        }
    }
}

fn invalid(score: &Score, problems: &[crate::validate::Problem]) -> Vec<String> {
    problems
        .iter()
        .map(|p| format!("bar {}: {}", score.bars()[p.bar(score)].number, p.kind))
        .collect()
}
