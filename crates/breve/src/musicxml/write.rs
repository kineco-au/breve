//! The score model as MusicXML 4.0 `score-partwise`.

use std::collections::{HashMap, HashSet};

use crate::mei::accidentals::Accidentals;
use crate::mei::{SylAttrs, staff_key, syllables, transposed, written_shift};
use crate::model::{
    Accidental, Alteration, Anchor, BarForm, Barline, BeatScope, ChordItem, ChordSymbol, Clef,
    Connector, Duration, Dynamic, EventId, EventKind, Exit, Fraction, GroupLevel, Head, Hit,
    Interval, JumpLabel, JumpTarget, Lyric, Mark, Marker, Pitch, Placement, Quality, Root, Score,
    Sound, SpanKind, SpanLine, StaffId, Technique, TempoItem, Text, Timing, Tremolo, Value, Voice,
    VoiceItem, score_repeats,
};
use crate::xml::{self, El};

const DOCTYPE: &str = r#"score-partwise PUBLIC "-//Recordare//DTD MusicXML 4.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd""#;

/// The score, or fragment, as a MusicXML 4.0 partwise document. Transposing
/// instruments are written at written pitch, with `transpose`.
pub fn write(score: &Score) -> String {
    write_laid_out(score, &crate::layout::Layout::default())
}

/// As [`write`], with `layout`'s breaks as `print new-system` and
/// `new-page`.
pub fn write_laid_out(score: &Score, layout: &crate::layout::Layout) -> String {
    let shift = written_shift(score);
    let doc = if shift.is_empty() {
        let mut w = Writer::new(score, shift);
        w.layout = layout.clone();
        w.document()
    } else {
        let written = transposed(score, &shift);
        let mut w = Writer::new(&written, shift);
        w.layout = layout.clone();
        w.document()
    };
    xml::document_with_doctype(&doc, Some(DOCTYPE))
}

/// A direction at a position in a bar: offset, rank among those at the same
/// offset, and the element.
type Placed = (Fraction, u8, El);

/// Where a direction or span end goes.
#[derive(Clone, Copy)]
enum Point {
    Before(EventId),
    After(EventId),
    /// A position in a bar, on a staff.
    At {
        bar: usize,
        offset: Fraction,
        staff: StaffId,
    },
}

struct Writer<'a> {
    score: &'a Score,
    layout: crate::layout::Layout,
    shift: HashMap<StaffId, Interval>,
    timing: Timing,
    /// Divisions per quarter note, for the whole score.
    divisions: i64,
    voices: HashMap<(StaffId, u8), Vec<EventId>>,
    next: HashMap<EventId, EventId>,
    previous: HashMap<EventId, EventId>,
    accidentals: Accidentals,
    syllables: HashMap<(EventId, u8), SylAttrs>,
    /// Directions before and after an event, in its voice's stream.
    before: HashMap<EventId, Vec<El>>,
    after: HashMap<EventId, Vec<El>>,
    /// Notations and ornaments added to an event's first note.
    notations: HashMap<EventId, Vec<El>>,
    ornaments: HashMap<EventId, Vec<El>>,
    articulations: HashMap<EventId, Vec<&'static str>>,
    fermatas: HashSet<EventId>,
    /// Events opening a trill line continued from before a fragment.
    continued_trills: HashSet<EventId>,
    /// Trill lines going on past the fragment, by their last event.
    onward_trills: HashSet<EventId>,
    /// The next number for an `id` marking what MusicXML has no line for:
    /// `tempo-N` fermatas and `dyn-N` directions (story 023).
    next_id: std::cell::Cell<u32>,
    /// Directions at a position, by part and bar: (offset, rank, element).
    placed: HashMap<(usize, usize), Vec<Placed>>,
    /// Staves of a fragment whose clef was never stated: the clef is written
    /// as inferred, and listed in `breve-inferred-clefs` (story 023).
    unstated: std::collections::HashSet<StaffId>,
    /// Each staff's opening clef, and the bar whose first marker it came from.
    opening: HashMap<StaffId, (Clef, Option<usize>)>,
    /// The tuplet notations of an event: starts and stops.
    tuplets: HashMap<EventId, Vec<El>>,
}

impl<'a> Writer<'a> {
    fn new(score: &'a Score, shift: HashMap<StaffId, Interval>) -> Writer<'a> {
        let timing = score.timing();
        let mut voices: HashMap<(StaffId, u8), Vec<EventId>> = HashMap::new();
        for bar in score.bars() {
            for voice in &bar.voices {
                voices
                    .entry((voice.staff, voice.number))
                    .or_default()
                    .extend(voice.events());
            }
        }
        let next: HashMap<EventId, EventId> = voices
            .values()
            .flat_map(|ids| ids.windows(2).map(|w| (w[0], w[1])))
            .collect();
        let previous = next.iter().map(|(a, b)| (*b, *a)).collect();
        let key = |bar: usize, staff: StaffId| staff_key(score, &shift, bar, staff);
        let accidentals = Accidentals::new(score, &timing, &next, &key);
        let syllables = syllables(score, &voices);
        let mut w = Writer {
            layout: crate::layout::Layout::default(),
            score,
            divisions: divisions(score, &timing),
            timing,
            voices,
            next,
            previous,
            accidentals,
            syllables,
            shift,
            before: HashMap::new(),
            after: HashMap::new(),
            notations: HashMap::new(),
            ornaments: HashMap::new(),
            articulations: HashMap::new(),
            fermatas: HashSet::new(),
            continued_trills: HashSet::new(),
            onward_trills: HashSet::new(),
            next_id: std::cell::Cell::new(1),
            placed: HashMap::new(),
            opening: HashMap::new(),
            unstated: Default::default(),
            tuplets: HashMap::new(),
        };
        w.openings();
        w.markers();
        // A fragment of only `tempo:` lines still writes them, in its one
        // empty part (story 023).
        w.spans();
        w.event_markings();
        w.beat_lines();
        w.form();
        w
    }

    /// A staff's part; with no staves, the one empty part.
    fn part_of(&self, staff: StaffId) -> usize {
        self.score
            .staves()
            .get(staff.index())
            .map_or(0, |s| s.instrument)
    }

    /// A staff's number within its part, from 1.
    fn staff_n(&self, staff: StaffId) -> usize {
        self.score
            .instruments()
            .get(self.part_of(staff))
            .and_then(|part| part.staves.iter().position(|s| *s == staff))
            .unwrap_or(0)
            + 1
    }

    fn many_staves(&self, staff: StaffId) -> bool {
        self.score.instruments()[self.part_of(staff)].staves.len() > 1
    }

    fn dur(&self, f: Fraction) -> i64 {
        let d = f * Fraction::from_integer(4 * self.divisions);
        debug_assert_eq!(d.denom(), 1, "divisions cover every length");
        d.numer()
    }

    // ---- pre-passes ----

    fn openings(&mut self) {
        for (s, staff) in self.score.staves().iter().enumerate() {
            let id = StaffId::from_index(s);
            let first = self.score.bars().iter().enumerate().find_map(|(i, b)| {
                b.voice(id, 1)
                    .filter(|v| !v.items.is_empty())
                    .map(|v| (i, v))
            });
            let marker = first.and_then(|(i, v)| match v.items.first() {
                Some(VoiceItem::Marker(Marker::Clef(c))) => Some((i, *c)),
                _ => None,
            });
            let opening = match (staff.clef, marker) {
                (Some(c), Some((i, m))) if c == m => (c, Some(i)),
                (Some(c), _) => (c, None),
                (None, Some((i, m))) => (m, Some(i)),
                (None, None) => {
                    self.unstated.insert(id);
                    (self.inferred_clef(id), None)
                }
            };
            self.opening.insert(id, opening);
        }
    }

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

    /// Techniques and mutes go before the next event; breaths and caesuras on
    /// the event before; tuplet starts and stops on their first and last.
    fn markers(&mut self) {
        let score = self.score;
        for bar in score.bars() {
            for voice in &bar.voices {
                let staff = self.staff_n(voice.staff);
                let mut pending: Vec<El> = Vec::new();
                let mut last: Option<EventId> = None;
                self.walk_markers(&voice.items, staff, &mut pending, &mut last, 0);
            }
        }
    }

    /// Directions waiting for an event, put before it in its voice.
    fn attach(&mut self, id: EventId, pending: &mut Vec<El>) {
        let els: Vec<El> = pending.drain(..).map(|el| self.voiced(id, el)).collect();
        self.before.entry(id).or_default().extend(els);
    }

    fn walk_markers(
        &mut self,
        items: &[VoiceItem],
        staff: usize,
        pending: &mut Vec<El>,
        last: &mut Option<EventId>,
        depth: usize,
    ) {
        for item in items {
            match item {
                VoiceItem::Event(id) => {
                    self.attach(*id, pending);
                    *last = Some(*id);
                }
                VoiceItem::Grace(g) => {
                    for id in &g.events {
                        self.attach(*id, pending);
                        *last = Some(*id);
                    }
                }
                VoiceItem::Tuplet(t) => {
                    let ids: Vec<EventId> = Voice {
                        staff: StaffId::from_index(0),
                        number: 1,
                        items: t.items.clone(),
                        dynamics: Vec::new(),
                    }
                    .events();
                    let level = depth + 1;
                    if let Some(tremolo) = t.tremolo {
                        if let (Some(first), Some(end)) = (ids.first(), ids.last()) {
                            let marks = tremolo_marks(tremolo, None).to_string();
                            for (id, kind) in [(*first, "start"), (*end, "stop")] {
                                self.ornaments
                                    .entry(id)
                                    .or_default()
                                    .push(El::new("tremolo").attr("type", kind).text(&marks));
                            }
                        }
                    } else if let (Some(first), Some(end)) = (ids.first(), ids.last()) {
                        let mut start = El::new("tuplet")
                            .attr("type", "start")
                            .attr("number", level)
                            .attr("bracket", "yes");
                        // Nested tuplets say each level's own ratio, which the
                        // notes' combined `time-modification` cannot.
                        let nested =
                            depth > 0 || t.items.iter().any(|i| matches!(i, VoiceItem::Tuplet(_)));
                        if nested {
                            let number = |n: u32| El::new("tuplet-number").text(&n.to_string());
                            start.push(El::new("tuplet-actual").child(number(t.actual)));
                            start.push(El::new("tuplet-normal").child(number(t.normal)));
                        }
                        self.tuplets.entry(*first).or_default().push(start);
                        self.tuplets
                            .entry(*end)
                            .or_default()
                            .push(El::new("tuplet").attr("type", "stop").attr("number", level));
                    }
                    self.walk_markers(&t.items, staff, pending, last, depth + 1);
                }
                VoiceItem::Marker(m) => match m {
                    Marker::Technique(t) => {
                        let (text, pizz) = match t {
                            Technique::Pizz => ("pizz.", "yes"),
                            Technique::Arco => ("arco", "no"),
                        };
                        pending.push(direction(
                            vec![words(text)],
                            Some("above"),
                            staff,
                            Some(El::new("sound").attr("pizzicato", pizz)),
                        ));
                    }
                    Marker::Mute(on) => {
                        let text = if *on { "con sord." } else { "senza sord." };
                        pending.push(direction(vec![words(text)], Some("above"), staff, None));
                    }
                    Marker::Breath | Marker::Caesura => {
                        if let Some(id) = last {
                            let name = if *m == Marker::Breath {
                                "breath-mark"
                            } else {
                                "caesura"
                            };
                            self.articulations.entry(*id).or_default().push(name);
                        }
                    }
                    Marker::Clef(_) | Marker::Staff(_) => {}
                },
            }
        }
    }

    fn first_of(&self, staff: StaffId, voice: u8) -> Option<EventId> {
        self.voices.get(&(staff, voice))?.first().copied()
    }

    fn last_of(&self, staff: StaffId, voice: u8) -> Option<EventId> {
        self.voices.get(&(staff, voice))?.last().copied()
    }

    /// A fresh `id` with `prefix`, unique in the document.
    fn mark_id(&self, prefix: &str) -> String {
        let n = self.next_id.get();
        self.next_id.set(n + 1);
        format!("{prefix}-{n}")
    }

    fn top_staff(&self) -> StaffId {
        StaffId::from_index(0)
    }

    fn start_point(&self, a: Anchor) -> Option<Point> {
        Some(match a {
            Anchor::Event(id) => Point::Before(id),
            Anchor::Beat { bar, offset, scope } => Point::At {
                bar,
                offset,
                staff: match scope {
                    BeatScope::Score => self.top_staff(),
                    BeatScope::Voice { staff, .. } => staff,
                },
            },
            Anchor::Before(SpanLine::Notes { staff, voice }) => {
                Point::Before(self.first_of(staff, voice)?)
            }
            Anchor::Before(SpanLine::Dyn { staff, .. }) => Point::At {
                bar: 0,
                offset: Fraction::ZERO,
                staff,
            },
            Anchor::Before(SpanLine::Tempo) => Point::At {
                bar: 0,
                offset: Fraction::ZERO,
                staff: self.top_staff(),
            },
        })
    }

    /// Where a span ends: its end, or the end of its line when it has none.
    fn end_point(&self, start: Anchor, end: Option<Anchor>) -> Option<Point> {
        match end {
            Some(Anchor::Event(id)) => Some(Point::After(id)),
            Some(a) => self.start_point(a),
            None => {
                let (staff, voice) = match start {
                    Anchor::Event(id) => {
                        let at = self.score.event(id).at;
                        (Some(at.staff), at.voice)
                    }
                    Anchor::Before(SpanLine::Notes { staff, voice }) => (Some(staff), voice),
                    _ => (None, 0),
                };
                match staff {
                    Some(s) => Some(Point::After(self.last_of(s, voice)?)),
                    None => {
                        let bar = self.score.bars().len().checked_sub(1)?;
                        let staff = match start {
                            Anchor::Beat {
                                scope: BeatScope::Voice { staff, .. },
                                ..
                            }
                            | Anchor::Before(SpanLine::Dyn { staff, .. }) => staff,
                            _ => self.top_staff(),
                        };
                        Some(Point::At {
                            bar,
                            offset: self.score.bars()[bar].length(),
                            staff,
                        })
                    }
                }
            }
        }
    }

    fn point_time(&self, p: Point) -> Fraction {
        match p {
            Point::Before(id) => self.timing.event(id).score_onset,
            Point::After(id) => {
                let t = self.timing.event(id);
                t.score_onset + t.length
            }
            Point::At { bar, offset, .. } => self.timing.bar_onset(bar) + offset,
        }
    }

    /// Where a point is written in its measure: a voice, or (`0`) the
    /// staff's directions placed by beat after its voices.
    fn stream(&self, p: Point) -> (StaffId, u8) {
        match p {
            Point::Before(id) | Point::After(id) => {
                let at = self.score.event(id).at;
                (at.staff, at.voice)
            }
            Point::At { staff, .. } => (staff, 0),
        }
    }

    fn point_bar(&self, p: Point) -> usize {
        match p {
            Point::Before(id) | Point::After(id) => self.score.event(id).at.bar,
            Point::At { bar, .. } => bar,
        }
    }

    fn bar_start(&self, p: Point) -> Fraction {
        self.timing.bar_onset(self.point_bar(p))
    }

    fn bar_end(&self, p: Point) -> Fraction {
        let bar = self.point_bar(p);
        self.timing.bar_onset(bar) + self.score.bars()[bar].length()
    }

    fn point_staff(&self, p: Point) -> StaffId {
        match p {
            Point::Before(id) | Point::After(id) => self.score.event(id).at.staff,
            Point::At { staff, .. } => staff,
        }
    }

    fn put(&mut self, p: Point, rank: u8, el: El) {
        match p {
            Point::Before(id) => {
                let el = self.voiced(id, el);
                self.before.entry(id).or_default().push(el);
            }
            Point::After(id) => {
                let el = self.voiced(id, el);
                self.after.entry(id).or_default().push(el);
            }
            Point::At { bar, offset, staff } => {
                let part = self.part_of(staff);
                self.placed
                    .entry((part, bar))
                    .or_default()
                    .push((offset, rank, el));
            }
        }
    }

    /// A direction at an event names the event's voice, unless it is the
    /// staff's first, which readers take a direction to be in.
    fn voiced(&self, id: EventId, mut el: El) -> El {
        let at = self.score.event(id).at;
        if el.is("direction") && at.voice != 1 {
            let name = voice_name(self.staff_n(at.staff), at.voice);
            el.insert_before("staff", El::new("voice").text(&name));
        }
        el
    }

    fn spans(&mut self) {
        let score = self.score;
        let mut resolved: Vec<(SpanKind, Point, Point, bool, bool, Option<Placement>)> = score
            .spans()
            .iter()
            .filter_map(|s| {
                Some((
                    s.kind,
                    self.start_point(s.start)?,
                    self.end_point(s.start, s.end)?,
                    matches!(s.start, Anchor::Before(_)),
                    s.end.is_none(),
                    s.place,
                ))
            })
            .collect();
        resolved.sort_by_key(|(_, s, e, ..)| (self.point_time(*s), self.point_time(*e)));
        // A measure is written staff by staff and voice by voice, not in time
        // order, so a number is reused in a measure only along one stream
        // (a voice, or a staff's beat-placed directions), where file order
        // is time order. Numbers are per element.
        let mut held: Vec<Holder> = Vec::new();
        for (kind, start, end, continued, onward, place) in resolved {
            let span = Holder {
                part: self.part_of(self.point_staff(start)),
                element: number_pool(kind),
                stream: self.stream(start),
                from: self.bar_start(start),
                until: self.bar_end(end),
                start: self.point_time(start),
                end: self.point_time(end),
                number: 0,
            };
            let clashes = |h: &Holder| {
                h.part == span.part
                    && h.element == span.element
                    && h.until > span.from
                    && !(h.stream == span.stream && h.end <= span.start)
            };
            let number = (1..=16u8)
                .find(|n| !held.iter().any(|h| h.number == *n && clashes(h)))
                .unwrap_or(1);
            held.push(Holder { number, ..span });
            self.span(kind, start, end, number, (continued, onward), place);
        }
    }

    /// A span's opening and closing elements. A span continued from before
    /// a fragment marks its opening `cont-…`, and one going on past its end
    /// its closing (story 023).
    fn span(
        &mut self,
        kind: SpanKind,
        start: Point,
        end: Point,
        number: u8,
        (continued, onward): (bool, bool),
        place: Option<Placement>,
    ) {
        let staff = self.staff_n(self.point_staff(start));
        match (kind, start, end) {
            (SpanKind::Slur, Point::Before(a), Point::After(b)) => {
                let mut open = El::new("slur")
                    .attr("type", "start")
                    .attr("number", number)
                    .attr_opt("placement", place.map(placement_word));
                if continued {
                    open.set("id", self.mark_id("cont-span"));
                }
                self.notations.entry(a).or_default().push(open);
                let mut close = El::new("slur").attr("type", "stop").attr("number", number);
                if onward {
                    close.set("id", self.mark_id("cont-span"));
                }
                self.notations.entry(b).or_default().push(close);
            }
            (SpanKind::Trill, Point::Before(a), Point::After(b)) => {
                // The line's own sign, beside any `!tr` the note has.
                if !continued {
                    self.ornaments
                        .entry(a)
                        .or_default()
                        .push(El::new("trill-mark"));
                }
                if continued {
                    self.continued_trills.insert(a);
                }
                if onward {
                    self.onward_trills.insert(b);
                }
                self.ornaments.entry(a).or_default().push(
                    El::new("wavy-line")
                        .attr("type", "start")
                        .attr("number", number),
                );
                self.ornaments.entry(b).or_default().push(
                    El::new("wavy-line")
                        .attr("type", "stop")
                        .attr("number", number),
                );
            }
            (SpanKind::Slur, ..) => {}
            _ => {
                let (open, close, placement): (Vec<El>, Vec<El>, &str) = match kind {
                    SpanKind::Cresc | SpanKind::Dim => {
                        let t = if kind == SpanKind::Cresc {
                            "crescendo"
                        } else {
                            "diminuendo"
                        };
                        (
                            vec![El::new("wedge").attr("type", t).attr("number", number)],
                            vec![El::new("wedge").attr("type", "stop").attr("number", number)],
                            place.map_or("below", placement_word),
                        )
                    }
                    SpanKind::Ottava8va | SpanKind::Ottava8vb => {
                        let t = if kind == SpanKind::Ottava8va {
                            "down"
                        } else {
                            "up"
                        };
                        let shift = |t: &str| {
                            El::new("octave-shift")
                                .attr("type", t)
                                .attr("number", number)
                                .attr("size", 8)
                        };
                        (
                            vec![shift(t)],
                            vec![shift("stop")],
                            if t == "down" { "above" } else { "below" },
                        )
                    }
                    SpanKind::Pedal => (
                        vec![
                            El::new("pedal")
                                .attr("type", "start")
                                .attr("number", number)
                                .attr("line", "yes"),
                        ],
                        vec![
                            El::new("pedal")
                                .attr("type", "stop")
                                .attr("number", number)
                                .attr("line", "yes"),
                        ],
                        "below",
                    ),
                    SpanKind::Trill | SpanKind::Rit { .. } | SpanKind::Accel { .. } => {
                        let text = match kind {
                            SpanKind::Trill => "tr",
                            SpanKind::Rit { .. } => "rit.",
                            _ => "accel.",
                        };
                        let dashes =
                            |t: &str| El::new("dashes").attr("type", t).attr("number", number);
                        (
                            vec![words(text), dashes("start")],
                            vec![dashes("stop")],
                            "above",
                        )
                    }
                    SpanKind::Slur => unreachable!(),
                };
                let to = match kind {
                    SpanKind::Rit { to } | SpanKind::Accel { to } => to,
                    _ => None,
                };
                let mut opening = direction(open, Some(placement), staff, None);
                let sound = to.map(|t| El::new("sound").attr("tempo", t));
                let mut closing = direction(close, Some(placement), staff, sound);
                // A hairpin on a `dyn:` line, and a span continued from before
                // a fragment, say so by `id`.
                let dyn_line = matches!(kind, SpanKind::Cresc | SpanKind::Dim)
                    && matches!(start, Point::At { .. });
                match (continued, dyn_line) {
                    (true, true) => opening.set("id", self.mark_id("cont-dyn")),
                    (true, false) => opening.set("id", self.mark_id("cont-span")),
                    (false, true) => opening.set("id", self.mark_id("dyn")),
                    (false, false) => {}
                }
                match (onward, dyn_line) {
                    (true, true) => closing.set("id", self.mark_id("cont-dyn")),
                    (true, false) => closing.set("id", self.mark_id("cont-span")),
                    (false, true) => closing.set("id", self.mark_id("dyn")),
                    (false, false) => {}
                }
                self.put(start, 2, opening);
                self.put(end, 1, closing);
            }
        }
    }

    /// A dynamic and texts written before an event, after its span opens.
    fn event_markings(&mut self) {
        let score = self.score;
        for (i, event) in score.events().iter().enumerate() {
            let id = EventId(i as u32);
            let staff = self.staff_n(event.at.staff);
            let mut els = Vec::new();
            if let Some(d) = event.dynamic {
                els.push(direction(vec![dynamics(d)], Some("below"), staff, None));
            }
            // A reminder is not a dynamic: words, so readers do not take it for one.
            if let Some(d) = event.reminder {
                let words = El::new("words")
                    .attr("font-style", "italic")
                    .attr("font-weight", "bold")
                    .text(&format!("({})", d.name()));
                els.push(direction(vec![words], Some("below"), staff, None));
            }
            for t in &event.texts {
                els.push(text_direction(t, staff, None));
            }
            let els: Vec<El> = els.into_iter().map(|el| self.voiced(id, el)).collect();
            self.before.entry(id).or_default().extend(els);
        }
    }

    /// `tempo:`, `chords:` and `dyn:` lines, at their positions.
    fn beat_lines(&mut self) {
        let score = self.score;
        let top = self.top_staff();
        let mut base: Option<u32> = None;
        for (b, bar) in score.bars().iter().enumerate() {
            for (offset, item) in &bar.tempo {
                let at = Point::At {
                    bar: b,
                    offset: *offset,
                    staff: top,
                };
                // Text above at a tempo's beat shares its direction, so it
                // comes back on the tempo line (story 023); text below has
                // its own, the direction's placement being one.
                let shares = |t: &Text| t.placement != Some(Placement::Below);
                let with_tempo = |o: &Fraction| {
                    bar.tempo.iter().any(|(at, i)| {
                        at == o && matches!(i, TempoItem::Tempo(_) | TempoItem::Reminder(_))
                    })
                };
                // Only the beat's first text, and only when it can share: a
                // reader joins a direction's words as one text, and reads
                // the texts after it in order, so any other merge would
                // reorder them.
                let shared: Option<&Text> = bar
                    .tempo
                    .iter()
                    .filter(|(at, _)| at == offset)
                    .find_map(|(_, i)| match i {
                        TempoItem::Text(t) => Some(t),
                        _ => None,
                    })
                    .filter(|t| shares(t));
                let texts: Vec<El> = shared.map(|t| words(&t.text)).into_iter().collect();
                match item {
                    TempoItem::Tempo(n) | TempoItem::Reminder(n) => {
                        base = Some(*n);
                        let mut metronome = El::new("metronome");
                        if matches!(item, TempoItem::Reminder(_)) {
                            metronome.set("parentheses", "yes");
                        }
                        let metronome = metronome
                            .child(El::new("beat-unit").text("quarter"))
                            .child(El::new("per-minute").text(&n.to_string()));
                        let sound = El::new("sound").attr("tempo", n);
                        let mut types = texts;
                        types.push(metronome);
                        let mut el = direction(types, Some("above"), 1, Some(sound));
                        if matches!(item, TempoItem::Reminder(_)) {
                            el.set("id", "cont-tempo");
                        }
                        self.put(at, 3, el);
                    }
                    TempoItem::Text(t)
                        if with_tempo(offset) && shared.is_some_and(|s| std::ptr::eq(s, t)) => {}
                    TempoItem::Text(t) => {
                        // Marked, since words above the top staff are
                        // otherwise its first note's.
                        let mut el = text_direction(t, 1, Some("above"));
                        el.set("id", self.mark_id("tempo"));
                        self.put(at, 4, el);
                    }
                    TempoItem::ATempo => {
                        let sound = base.map(|n| El::new("sound").attr("tempo", n));
                        self.put(
                            at,
                            4,
                            direction(vec![words("a tempo")], Some("above"), 1, sound),
                        );
                    }
                    TempoItem::Fermata => {
                        let mut any = false;
                        for (i, e) in score.events().iter().enumerate() {
                            let id = EventId(i as u32);
                            if e.at.bar == b && self.timing.event(id).onset == *offset {
                                self.fermatas.insert(id);
                                any = true;
                            }
                        }
                        // No note starts there: the sign alone, as a symbol.
                        if !any {
                            let symbol = El::new("symbol").text("fermataAbove");
                            let mut el = direction(vec![symbol], Some("above"), 1, None);
                            el.set("id", self.mark_id("tempo"));
                            self.put(at, 4, el);
                        }
                    }
                }
            }
            for (offset, item) in &bar.chords {
                let at = Point::At {
                    bar: b,
                    offset: *offset,
                    staff: top,
                };
                self.put(at, 5, harmony(item));
            }
            for voice in &bar.voices {
                let staff = self.staff_n(voice.staff);
                for (offset, d) in &voice.dynamics {
                    let at = Point::At {
                        bar: b,
                        offset: *offset,
                        staff: voice.staff,
                    };
                    let mut el = direction(vec![dynamics(*d)], Some("below"), staff, None);
                    el.set("id", self.mark_id("dyn"));
                    self.put(at, 6, el);
                }
            }
        }
    }

    /// Rehearsal marks, labels, exits, jumps and play counts, in the top part.
    fn form(&mut self) {
        let score = self.score;
        let top = self.top_staff();
        for (b, bar) in score.bars().iter().enumerate() {
            let f = &bar.form;
            let start = Point::At {
                bar: b,
                offset: Fraction::ZERO,
                staff: top,
            };
            let last = bar
                .voices
                .iter()
                .min_by_key(|v| (v.staff, v.number))
                .and_then(|v| v.events().last().copied())
                .map_or(Fraction::ZERO, |id| self.timing.event(id).onset);
            let end = Point::At {
                bar: b,
                offset: last,
                staff: top,
            };
            if let Some(r) = &f.rehearsal {
                let el = El::new("rehearsal").attr("enclosure", "square").text(r);
                self.put(start, 0, direction(vec![el], Some("above"), 1, None));
            }
            match f.label {
                Some(JumpLabel::Segno) => {
                    let sound = El::new("sound").attr("segno", "segno");
                    self.put(
                        start,
                        1,
                        direction(vec![El::new("segno")], Some("above"), 1, Some(sound)),
                    );
                }
                Some(JumpLabel::Coda) => {
                    let sound = El::new("sound").attr("coda", "coda");
                    self.put(
                        start,
                        1,
                        direction(vec![El::new("coda")], Some("above"), 1, Some(sound)),
                    );
                }
                None => {}
            }
            if let Some(exit) = f.exit {
                let (text, sound) = match exit {
                    Exit::Coda => ("To Coda", El::new("sound").attr("tocoda", "coda")),
                    Exit::Fine => ("Fine", El::new("sound").attr("fine", "yes")),
                };
                self.put(
                    end,
                    7,
                    direction(vec![words(text)], Some("above"), 1, Some(sound)),
                );
            }
            if let Some(jump) = f.jump {
                let (mut text, sound) = match jump.target {
                    JumpTarget::Start => {
                        ("D.C.".to_owned(), El::new("sound").attr("dacapo", "yes"))
                    }
                    JumpTarget::Segno => (
                        "D.S.".to_owned(),
                        El::new("sound").attr("dalsegno", "segno"),
                    ),
                };
                match jump.then {
                    Some(Exit::Coda) => text.push_str(" al Coda"),
                    Some(Exit::Fine) => text.push_str(" al Fine"),
                    None => {}
                }
                if jump.retake {
                    text.push_str(" (con rip.)");
                }
                self.put(
                    end,
                    8,
                    direction(vec![words(&text)], Some("above"), 1, Some(sound)),
                );
            }
            if let Some(n) = f.repeat_end.filter(|n| *n > 2) {
                let text = format!("Play {n} times");
                self.put(
                    end,
                    9,
                    direction(vec![words(&text)], Some("above"), 1, None),
                );
            }
        }
    }

    // ---- the document ----

    fn document(&self) -> El {
        let mut root = El::new("score-partwise").attr("version", "4.0");
        if let Some(h) = self.score.header() {
            if let Some(t) = &h.title {
                root.push(El::new("work").child(El::new("work-title").text(t)));
            }
            if let Some(t) = self
                .score
                .movements()
                .first()
                .and_then(|m| m.title.as_ref())
            {
                root.push(El::new("movement-title").text(t));
            }
        }
        root.push(self.identification());
        root.push(self.part_list());
        let parts = self.score.instruments().len().max(1);
        for p in 0..parts {
            let mut part = El::new("part").attr("id", self.part_id(p));
            if self.score.bars().is_empty() {
                part.push(
                    El::new("measure")
                        .attr("number", 1)
                        .child(self.empty_attributes(p)),
                );
            }
            for b in 0..self.score.bars().len() {
                part.push(self.measure(p, b));
            }
            root.push(part);
        }
        root
    }

    /// The composer, and what Breve holds that MusicXML has no element for,
    /// in `miscellaneous-field`s other programs pass over (story 023):
    /// `breve-staves` (`Pf=R,L`) and each `ext` line but MIDI programs.
    /// Signed as Breve's, so a reader knows its conventions hold.
    fn identification(&self) -> El {
        let mut el = El::new("identification");
        let header = self.score.header();
        if let Some(c) = header.and_then(|h| h.composer.as_ref()) {
            el.push(El::new("creator").attr("type", "composer").text(c));
        }
        el.push(El::new("encoding").child(El::new("software").text("Breve")));
        let mut fields = Vec::new();
        let named: Vec<String> = self
            .score
            .instruments()
            .iter()
            .filter_map(|i| {
                let parts: Vec<&str> = i
                    .staves
                    .iter()
                    .filter_map(|s| self.score.staves()[s.index()].part.as_deref())
                    .collect();
                (!parts.is_empty()).then(|| format!("{}={}", i.short, parts.join(",")))
            })
            .collect();
        if !named.is_empty() {
            fields.push(misc("breve-staves", &named.join(" ")));
        }
        let mut unstated: Vec<StaffId> = self.unstated.iter().copied().collect();
        unstated.sort_by_key(|s| s.index());
        if !unstated.is_empty() {
            let labels: Vec<String> = unstated
                .iter()
                .map(|s| self.score.staff_label(*s))
                .collect();
            fields.push(misc("breve-inferred-clefs", &labels.join(" ")));
        }
        let keys = self.concert_keys();
        if !keys.is_empty() {
            fields.push(misc("breve-keys", &keys.join(" ")));
        }
        for ext in header.map(|h| h.extensions.as_slice()).unwrap_or_default() {
            if !self.programs_carry(ext) {
                fields.push(misc("breve-ext", &ext.to_string()));
            }
        }
        if !fields.is_empty() {
            let mut m = El::new("miscellaneous");
            for f in fields {
                m.push(f);
            }
            el.push(m);
        }
        el
    }

    /// Concert keys a reader cannot get back, as `bar=key` by bar index:
    /// where every part transposes and the first one's written key is spelt
    /// the other way (G# major written as Ab), the two concert spellings
    /// are as plain as each other.
    fn concert_keys(&self) -> Vec<String> {
        let instruments = self.score.instruments();
        let all_transpose =
            !instruments.is_empty() && instruments.iter().all(|i| i.sounds.is_some());
        let (Some(first), true) = (instruments.first(), all_transpose) else {
            return Vec::new();
        };
        let (Some(sounds), Some(&staff)) = (first.sounds, first.staves.first()) else {
            return Vec::new();
        };
        let bars = self.score.bars();
        (0..bars.len())
            .filter(|&b| b == 0 || bars[b].key != bars[b - 1].key)
            .filter(|&b| {
                staff_key(self.score, &self.shift, b, staff).transpose(sounds) != bars[b].key
            })
            .map(|b| format!("{b}={}", bars[b].key))
            .collect()
    }

    /// Whether `ext midi program` is said fully by each part's
    /// `<midi-program>`: pairs only, each a part in score order, 1 to 128.
    fn programs_carry(&self, ext: &crate::model::Extension) -> bool {
        if ext.namespace != "midi" || ext.key != "program" {
            return false;
        }
        let pairs: Vec<(&str, &str)> = ext.pairs().collect();
        if pairs.len() != ext.args.len() {
            return false;
        }
        let order: Vec<usize> = pairs
            .iter()
            .filter_map(|(n, _)| self.score.instruments().iter().position(|i| i.short == *n))
            .collect();
        order.len() == pairs.len()
            && order.windows(2).all(|w| w[0] < w[1])
            && pairs
                .iter()
                .all(|(_, v)| v.parse::<u8>().is_ok_and(|p| (1..=128).contains(&p)))
    }

    /// A part's MIDI program, when `ext midi program` is carried that way.
    fn program(&self, p: usize) -> Option<String> {
        let header = self.score.header()?;
        let ext = header
            .extensions
            .iter()
            .find(|e| e.namespace == "midi" && e.key == "program")?;
        if !self.programs_carry(ext) {
            return None;
        }
        let short = &self.score.instruments().get(p)?.short;
        ext.pairs()
            .find(|(n, _)| n == short)
            .map(|(_, v)| v.to_owned())
    }

    /// A part's `id`: the instrument's Breve label, which the reader takes
    /// back (story 023).
    fn part_id(&self, p: usize) -> String {
        self.score
            .instruments()
            .get(p)
            .map_or_else(|| format!("P{}", p + 1), |i| i.short.clone())
    }

    fn part_list(&self) -> El {
        let mut list = El::new("part-list");
        let instruments = self.score.instruments();
        if instruments.is_empty() {
            return list.child(
                El::new("score-part")
                    .attr("id", "P1")
                    .child(El::new("part-name")),
            );
        }
        let number = |level: GroupLevel| match level {
            GroupLevel::Group => 1,
            GroupLevel::Subgroup => 2,
        };
        for (i, inst) in instruments.iter().enumerate() {
            for g in self
                .score
                .groups()
                .iter()
                .filter(|g| g.instruments.start == i)
            {
                let symbol = match g.level {
                    GroupLevel::Group => "bracket",
                    GroupLevel::Subgroup => "square",
                };
                list.push(
                    El::new("part-group")
                        .attr("type", "start")
                        .attr("number", number(g.level))
                        .child(El::new("group-symbol").text(symbol))
                        .child(El::new("group-barline").text("yes")),
                );
            }
            let id = self.part_id(i);
            let mut part = El::new("score-part")
                .attr("id", &id)
                .child(El::new("part-name").text(inst.name.as_deref().unwrap_or(&inst.short)))
                .child(
                    El::new("part-abbreviation").text(inst.abbr.as_deref().unwrap_or(&inst.short)),
                );
            let sounds = self.sounds_of(i);
            for s in &sounds {
                let sound = format!("{id}-I{}", s.gm());
                part.push(
                    El::new("score-instrument")
                        .attr("id", &sound)
                        .child(El::new("instrument-name").text(s.name())),
                );
            }
            for s in &sounds {
                part.push(
                    El::new("midi-instrument")
                        .attr("id", format!("{id}-I{}", s.gm()))
                        .child(El::new("midi-channel").text("10"))
                        .child(El::new("midi-unpitched").text(&(s.gm() + 1).to_string())),
                );
            }
            if let (true, Some(program)) = (sounds.is_empty(), self.program(i)) {
                let sound = format!("{id}-I1");
                part.push(El::new("score-instrument").attr("id", &sound).child(
                    El::new("instrument-name").text(inst.name.as_deref().unwrap_or(&inst.short)),
                ));
                part.push(
                    El::new("midi-instrument")
                        .attr("id", &sound)
                        .child(El::new("midi-program").text(&program)),
                );
            }
            list.push(part);
            for g in self
                .score
                .groups()
                .iter()
                .rev()
                .filter(|g| g.instruments.end == i + 1)
            {
                list.push(
                    El::new("part-group")
                        .attr("type", "stop")
                        .attr("number", number(g.level)),
                );
            }
        }
        list
    }

    /// The sounds an instrument's percussion staves play, in General MIDI order.
    fn sounds_of(&self, instrument: usize) -> Vec<Sound> {
        let score = self.score;
        let mut out: Vec<Sound> = score
            .events()
            .iter()
            .filter(|e| score.staves()[e.at.staff.index()].instrument == instrument)
            .flat_map(|e| match &e.kind {
                EventKind::Hit { hits, .. } => hits
                    .iter()
                    .filter_map(|h| score.sound(e.at.staff, h.place))
                    .collect(),
                _ => Vec::new(),
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    fn measure(&self, part: usize, b: usize) -> El {
        let score = self.score;
        let bar = &score.bars()[b];
        // Measure numbers are unique in a file: in a score with movements
        // they are `1.1`, `2.1`…, shown as the bar's own number, and the
        // reader takes the movements back from them (story 023).
        let mut m = match score.movement_of(b) {
            Some(mv) => El::new("measure")
                .attr("number", format!("{}.{}", mv.number, bar.number))
                .attr("text", bar.number),
            None => El::new("measure").attr("number", bar.number),
        };
        if bar.number == 0 && bar.len.is_some() {
            m.set("implicit", "yes");
        }
        let opens = b > 0 && score.starts_movement(b);
        match (b > 0).then(|| self.layout.breaks.get(&b)).flatten() {
            Some(crate::layout::Break::Page) => {
                m.push(El::new("print").attr("new-page", "yes"));
            }
            Some(crate::layout::Break::System) => {
                m.push(El::new("print").attr("new-system", "yes"));
            }
            None if opens => m.push(El::new("print").attr("new-system", "yes")),
            None => {}
        }
        let staves: Vec<StaffId> = score
            .instruments()
            .get(part)
            .map(|i| i.staves.clone())
            .unwrap_or_default();
        if let Some(attributes) = self.attributes(part, b, &staves) {
            m.push(attributes);
        }
        if let Some(left) = self.left_barline(b) {
            m.push(left);
        }
        if part == 0
            && let Some(title) = score
                .movement_of(b)
                .filter(|mv| mv.bars.start == b)
                .and_then(|mv| mv.title.as_ref())
        {
            m.push(
                El::new("direction").attr("placement", "above").child(
                    El::new("direction-type").child(
                        El::new("words")
                            .attr("font-weight", "bold")
                            .attr("font-size", "large")
                            .text(title),
                    ),
                ),
            );
        }
        let mut position = 0i64;
        let mut first = true;
        for &staff in &staves {
            let mut voices: Vec<&Voice> = bar.voices.iter().filter(|v| v.staff == staff).collect();
            voices.sort_by_key(|v| v.number);
            if voices.is_empty() {
                backup(&mut m, &mut position, 0, first);
                first = false;
                let mut rest = El::new("note")
                    .child(El::new("rest").attr("measure", "yes"))
                    .child(El::new("duration").text(&self.dur(bar.length()).to_string()))
                    .child(El::new("voice").text(&voice_name(self.staff_n(staff), 1)));
                if staves.len() > 1 {
                    rest.push(El::new("staff").text(&self.staff_n(staff).to_string()));
                }
                m.push(rest);
                position = self.dur(bar.length());
                continue;
            }
            for voice in voices {
                backup(&mut m, &mut position, 0, first);
                first = false;
                self.voice(&mut m, b, voice, &mut position);
            }
        }
        if let Some(items) = self.placed.get(&(part, b)) {
            let mut items: Vec<&(Fraction, u8, El)> = items.iter().collect();
            items.sort_by_key(|(o, r, _)| (*o, *r));
            for (offset, _, el) in items {
                let at = self.dur(*offset);
                if at < position {
                    backup(&mut m, &mut position, at, false);
                } else if at > position {
                    m.push(
                        El::new("forward")
                            .child(El::new("duration").text(&(at - position).to_string())),
                    );
                    position = at;
                }
                m.push(el.clone());
            }
        }
        // A part with no staves still fills the bar, so the bar keeps its length.
        let full = self.dur(bar.length());
        if staves.is_empty() && position < full {
            m.push(
                El::new("forward").child(El::new("duration").text(&(full - position).to_string())),
            );
        }
        if let Some(right) = self.right_barline(b) {
            m.push(right);
        }
        m
    }

    /// A score with no bars still says each part's staves, clefs and
    /// transposition, so its header comes back (story 023).
    fn empty_attributes(&self, part: usize) -> El {
        let staves: Vec<StaffId> = self
            .score
            .instruments()
            .get(part)
            .map(|i| i.staves.clone())
            .unwrap_or_default();
        let mut a =
            El::new("attributes").child(El::new("divisions").text(&self.divisions.to_string()));
        if staves.len() > 1 {
            a.push(El::new("staves").text(&staves.len().to_string()));
        }
        for &s in &staves {
            if let Some((clef, _)) = self.opening.get(&s) {
                a.push(clef_el(*clef, staves.len() > 1, self.staff_n(s)));
                a.push_opt(staff_details(*clef, staves.len() > 1, self.staff_n(s)));
            }
        }
        if let Some(sounds) = self.score.instruments().get(part).and_then(|i| i.sounds) {
            a.push(transpose(sounds));
        }
        a
    }

    fn attributes(&self, part: usize, b: usize, staves: &[StaffId]) -> Option<El> {
        let bars = self.score.bars();
        let bar = &bars[b];
        let opens = b > 0 && self.score.starts_movement(b);
        let previous = b.checked_sub(1).filter(|_| !opens).map(|i| &bars[i]);
        let mut a = El::new("attributes");
        let mut any = false;
        if b == 0 {
            a.push(El::new("divisions").text(&self.divisions.to_string()));
            any = true;
        }
        let key_of = |i: usize| match staves.first() {
            Some(s) => staff_key(self.score, &self.shift, i, *s),
            None => bars[i].key,
        };
        if previous.is_none() || key_of(b - 1) != key_of(b) {
            let key = key_of(b);
            a.push(
                El::new("key")
                    .child(El::new("fifths").text(&key.fifths().to_string()))
                    .child(El::new("mode").text(if key.is_minor() { "minor" } else { "major" })),
            );
            any = true;
        }
        if previous.is_none_or(|p| p.meter != bar.meter) {
            a.push(
                El::new("time")
                    .child(El::new("beats").text(&bar.meter.count().to_string()))
                    .child(El::new("beat-type").text(&bar.meter.unit().denominator().to_string())),
            );
            any = true;
        }
        if b == 0 {
            if staves.len() > 1 {
                a.push(El::new("staves").text(&staves.len().to_string()));
                a.push(El::new("part-symbol").text("brace"));
            }
            for &s in staves {
                let (clef, _) = self.opening[&s];
                a.push(clef_el(clef, staves.len() > 1, self.staff_n(s)));
            }
            for &s in staves {
                let (clef, _) = self.opening[&s];
                a.push_opt(staff_details(clef, staves.len() > 1, self.staff_n(s)));
            }
            if let Some(sounds) = self.score.instruments().get(part).and_then(|i| i.sounds) {
                a.push(transpose(sounds));
            }
        } else if opens {
            let clefs = crate::print::clefs_in_force(self.score, b);
            for &s in staves {
                let clef = clefs.get(&s).copied().unwrap_or(self.opening[&s].0);
                a.push(clef_el(clef, staves.len() > 1, self.staff_n(s)));
                any = true;
            }
        }
        any.then_some(a)
    }

    fn voice(&self, m: &mut El, b: usize, voice: &Voice, position: &mut i64) {
        let home = voice.staff;
        let mut draw = home;
        let name = voice_name(self.staff_n(home), voice.number);
        let skip_first_clef = self.opening[&home].1 == Some(b) && voice.number == 1;
        self.items(
            m,
            &voice.items,
            &name,
            home,
            &mut draw,
            (1, 1),
            position,
            skip_first_clef,
            None,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn items(
        &self,
        m: &mut El,
        items: &[VoiceItem],
        voice: &str,
        home: StaffId,
        draw: &mut StaffId,
        ratio: (u32, u32),
        position: &mut i64,
        skip_first_clef: bool,
        grace: Option<bool>,
    ) {
        for (k, item) in items.iter().enumerate() {
            match item {
                VoiceItem::Marker(Marker::Staff(s)) => *draw = *s,
                VoiceItem::Marker(Marker::Clef(c)) => {
                    if !(skip_first_clef && k == 0) {
                        let many = self.many_staves(home);
                        m.push(El::new("attributes").child(clef_el(*c, many, self.staff_n(home))));
                    }
                }
                VoiceItem::Marker(_) => {}
                VoiceItem::Event(id) => self.event(m, *id, voice, *draw, ratio, position, grace),
                VoiceItem::Tuplet(t) => {
                    let inner = (ratio.0 * t.actual, ratio.1 * t.normal);
                    self.items(
                        m, &t.items, voice, home, draw, inner, position, false, grace,
                    );
                }
                VoiceItem::Grace(g) => {
                    for id in &g.events {
                        self.event(m, *id, voice, *draw, ratio, position, Some(g.slashed));
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn event(
        &self,
        m: &mut El,
        id: EventId,
        voice: &str,
        draw: StaffId,
        ratio: (u32, u32),
        position: &mut i64,
        grace: Option<bool>,
    ) {
        let score = self.score;
        let event = score.event(id);
        let staff_n = self.staff_n(draw);
        let many = self.many_staves(draw);
        for d in self.before.get(&id).into_iter().flatten() {
            m.push(d.clone());
        }
        let length = if grace.is_some() {
            0
        } else {
            self.dur(self.timing.event(id).length)
        };
        match &event.kind {
            // An invisible rest, as other programs write a spacer: it keeps
            // its type and tuplet, which `<forward>` cannot.
            EventKind::Spacer(_) => {
                let mut el = self.note(id, 0, None, voice, staff_n, many, ratio, length, grace);
                el.set("print-object", "no");
                m.push(el);
            }
            EventKind::Hit { hits, .. } => {
                for (k, hit) in hits.iter().enumerate() {
                    let mut el = self.note(id, k, None, voice, staff_n, many, ratio, length, grace);
                    self.hit(&mut el, id, *hit);
                    m.push(el);
                }
            }
            kind => {
                let notes: Vec<Option<Pitch>> = match kind {
                    EventKind::Note { pitch, .. } => vec![Some(*pitch)],
                    EventKind::Chord { pitches, .. } => pitches.iter().copied().map(Some).collect(),
                    _ => vec![None],
                };
                for (k, pitch) in notes.iter().enumerate() {
                    m.push(self.note(id, k, *pitch, voice, staff_n, many, ratio, length, grace));
                }
            }
        }
        *position += length;
        for d in self.after.get(&id).into_iter().flatten() {
            m.push(d.clone());
        }
    }

    /// Makes a note written as a rest a percussion hit: `unpitched` in the
    /// rest's place, its instrument, notehead, ties and `<open/>`.
    fn hit(&self, n: &mut El, id: EventId, hit: Hit) {
        let score = self.score;
        let event = score.event(id);
        let staff = event.at.staff;
        let place = hit.place;
        let unpitched = El::new("unpitched")
            .child(El::new("display-step").text(&place.step.letter().to_string()))
            .child(El::new("display-octave").text(&place.octave.to_string()));
        n.replace_child("rest", unpitched);
        let has = |e: EventId| match &score.event(e).kind {
            EventKind::Hit { hits, .. } => hits.iter().any(|h| h.place == place),
            _ => false,
        };
        let tied_from = event.tied_in
            || self.previous.get(&id).is_some_and(|prev| {
                score.event(*prev).connector == Some(Connector::Tie) && has(*prev)
            });
        let tied_to = event.connector == Some(Connector::Tie)
            && self.next.get(&id).is_none_or(|next| has(*next));
        let mut after_duration = Vec::new();
        if tied_from {
            after_duration.push(El::new("tie").attr("type", "stop"));
        }
        if tied_to {
            after_duration.push(El::new("tie").attr("type", "start"));
        }
        if let Some(sound) = score.sound(staff, place) {
            let part = score.staves()[staff.index()].instrument;
            after_duration.push(
                El::new("instrument").attr("id", format!("{}-I{}", self.part_id(part), sound.gm())),
            );
        }
        n.insert_after("duration", after_duration);
        if place.head.is_some() || hit.ghost {
            let shape = match place.head {
                Some(Head::X) => "x",
                Some(Head::Diamond) => "diamond",
                Some(Head::Triangle) => "triangle",
                None => "normal",
            };
            let el = El::new("notehead")
                .attr_opt("parentheses", hit.ghost.then_some("yes"))
                .text(shape);
            n.insert_before_any(&["staff", "beam", "notations", "lyric"], el);
        }
        let mut notations = Vec::new();
        if tied_from {
            notations.push(El::new("tied").attr("type", "stop"));
        }
        if tied_to {
            notations.push(El::new("tied").attr("type", "start"));
        }
        if hit.open {
            notations.push(El::new("technical").child(El::new("open")));
        }
        if !notations.is_empty() {
            n.prepend_to("notations", &["lyric", "play", "listen"], notations);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn note(
        &self,
        id: EventId,
        k: usize,
        pitch: Option<Pitch>,
        voice: &str,
        staff_n: usize,
        many: bool,
        ratio: (u32, u32),
        length: i64,
        grace: Option<bool>,
    ) -> El {
        let score = self.score;
        let event = score.event(id);
        let mut n = El::new("note");
        if let Some(slashed) = grace {
            n.push(El::new("grace").attr_opt("slash", slashed.then_some("yes")));
        }
        if k > 0 {
            n.push(El::new("chord"));
        }
        match pitch {
            Some(p) => {
                let mut el =
                    El::new("pitch").child(El::new("step").text(&p.step().letter().to_string()));
                let alter = p.accidental().map_or(0, |a| a.alter());
                if alter != 0 {
                    el.push(El::new("alter").text(&alter.to_string()));
                }
                n.push(el.child(El::new("octave").text(&p.octave().to_string())));
            }
            None => {
                let rest = El::new("rest");
                n.push(if event.kind == EventKind::BarRest {
                    rest.attr("measure", "yes")
                } else {
                    rest
                });
            }
        }
        if grace.is_none() {
            let length = if event.kind == EventKind::BarRest {
                self.dur(score.bars()[event.at.bar].length())
            } else {
                length
            };
            n.push(El::new("duration").text(&length.to_string()));
        }
        let tied_from = pitch.is_some_and(|p| {
            event.tied_in
                || self.previous.get(&id).is_some_and(|prev| {
                    let e = score.event(*prev);
                    e.connector == Some(Connector::Tie) && sounds_in(&e.kind, p)
                })
        });
        let tied_to = pitch.is_some_and(|p| {
            event.connector == Some(Connector::Tie)
                && self
                    .next
                    .get(&id)
                    .is_none_or(|next| sounds_in(&score.event(*next).kind, p))
        });
        if tied_from {
            n.push(El::new("tie").attr("type", "stop"));
        }
        if tied_to {
            n.push(El::new("tie").attr("type", "start"));
        }
        n.push(El::new("voice").text(voice));
        if let Some(d) = event.kind.duration() {
            n.push(El::new("type").text(type_name(d.value())));
            for _ in 0..d.dots() {
                n.push(El::new("dot"));
            }
        }
        if pitch.is_some() {
            let (shown, _) = self.accidentals.of(id, k);
            if let Some(a) = shown {
                // A forced `n` is a cautionary natural, read back as one.
                let forced = pitch.is_some_and(|p| p.accidental() == Some(Accidental::Natural));
                n.push(
                    El::new("accidental")
                        .attr_opt("cautionary", forced.then_some("yes"))
                        .text(accidental_name(a)),
                );
            }
        }
        if ratio != (1, 1) {
            n.push(
                El::new("time-modification")
                    .child(El::new("actual-notes").text(&ratio.0.to_string()))
                    .child(El::new("normal-notes").text(&ratio.1.to_string())),
            );
        }
        if many {
            n.push(El::new("staff").text(&staff_n.to_string()));
        }
        let mut notations = El::new("notations");
        let mut has = false;
        let mut add = |el: El| {
            notations.push(el);
            has = true;
        };
        if tied_from {
            add(El::new("tied").attr("type", "stop"));
        }
        if tied_to {
            add(El::new("tied").attr("type", "start"));
        }
        if event.marks.contains(&Mark::Arp) {
            add(El::new("arpeggiate"));
        }
        if k == 0 {
            for el in self.notations.get(&id).into_iter().flatten() {
                add(el.clone());
            }
            for el in self.tuplets.get(&id).into_iter().flatten() {
                add(el.clone());
            }
            let from = self
                .previous
                .get(&id)
                .and_then(|p| score.event(*p).connector);
            match from {
                Some(Connector::Gliss) => add(El::new("glissando")
                    .attr("type", "stop")
                    .attr("line-type", "wavy")),
                Some(Connector::Port) => add(El::new("slide").attr("type", "stop")),
                _ => {}
            }
            match event.connector {
                Some(Connector::Gliss) => add(El::new("glissando")
                    .attr("type", "start")
                    .attr("line-type", "wavy")),
                Some(Connector::Port) => add(El::new("slide").attr("type", "start")),
                _ => {}
            }
            let mut ornaments = El::new("ornaments");
            // `wavy-line` takes no `id`: a trill line continued from before,
            // going on past the end, or both marks its `ornaments` instead.
            let prefix = match (
                self.continued_trills.contains(&id),
                self.onward_trills.contains(&id),
            ) {
                (true, false) => Some("cont-span"),
                (false, true) => Some("cont-onward"),
                (true, true) => Some("cont-both"),
                (false, false) => None,
            };
            if let Some(prefix) = prefix {
                ornaments.set("id", self.mark_id(prefix));
            }
            let mut any_ornament = false;
            for mark in &event.marks {
                if let Some(tremolo) = mark.tremolo() {
                    let kind = match tremolo {
                        Tremolo::Measured(_) => "single",
                        Tremolo::Unmeasured => "unmeasured",
                    };
                    let marks = tremolo_marks(tremolo, event.kind.duration());
                    ornaments.push(
                        El::new("tremolo")
                            .attr("type", kind)
                            .text(&marks.to_string()),
                    );
                    any_ornament = true;
                    continue;
                }
                let name = match mark {
                    Mark::Tr => "trill-mark",
                    Mark::Turn => "turn",
                    Mark::Mord => "mordent",
                    _ => continue,
                };
                ornaments.push(El::new(name));
                any_ornament = true;
            }
            for el in self.ornaments.get(&id).into_iter().flatten() {
                ornaments.push(el.clone());
                any_ornament = true;
            }
            if any_ornament {
                add(ornaments);
            }
            let mut artic = El::new("articulations");
            let mut any_artic = false;
            for mark in &event.marks {
                let name = match mark {
                    Mark::Acc => "accent",
                    Mark::Marc => "strong-accent",
                    Mark::Stacc => "staccato",
                    Mark::Ten => "tenuto",
                    Mark::Stacciss => "staccatissimo",
                    _ => continue,
                };
                artic.push(El::new(name));
                any_artic = true;
            }
            for name in self.articulations.get(&id).into_iter().flatten() {
                artic.push(El::new(name));
                any_artic = true;
            }
            if any_artic {
                add(artic);
            }
            if event.marks.contains(&Mark::Ferm) {
                add(El::new("fermata").attr("type", "upright"));
            } else if self.fermatas.contains(&id) {
                // A `!ferm` on the tempo line, on every staff's note.
                add(El::new("fermata")
                    .attr("type", "upright")
                    .attr("id", self.mark_id("tempo")));
            }
        }
        if has {
            n.push(notations);
        }
        if k == 0 {
            for (verse, lyric) in &event.lyrics {
                let Lyric::Syllable { text, .. } = lyric else {
                    // Readers fill holds around a verse's syllables, so a
                    // bar of a verse with none says its holds.
                    let sung = score.events().iter().any(|e| {
                        e.at == event.at
                            && e.lyrics
                                .iter()
                                .any(|(v, l)| v == verse && matches!(l, Lyric::Syllable { .. }))
                    });
                    if !sung {
                        n.push(
                            El::new("lyric")
                                .attr("number", verse)
                                .child(El::new("extend").attr("type", "continue")),
                        );
                    }
                    continue;
                };
                let (wordpos, con) = self
                    .syllables
                    .get(&(id, *verse))
                    .copied()
                    .unwrap_or((None, None));
                let syllabic = match wordpos {
                    Some("i") => "begin",
                    Some("m") => "middle",
                    Some("t") => "end",
                    _ => "single",
                };
                let mut l = El::new("lyric")
                    .attr("number", verse)
                    .child(El::new("syllabic").text(syllabic))
                    .child(El::new("text").text(text));
                if con == Some("u") {
                    l.push(El::new("extend"));
                }
                n.push(l);
            }
        }
        n
    }

    fn left_barline(&self, b: usize) -> Option<El> {
        let form = &self.score.bars()[b].form;
        let ending = self.ending_at(b, true);
        if !form.repeat_start && ending.is_none() {
            return None;
        }
        let mut el = El::new("barline").attr("location", "left");
        if form.repeat_start {
            el.push(El::new("bar-style").text("heavy-light"));
        }
        if let Some(e) = ending {
            el.push(e);
        }
        if form.repeat_start {
            el.push(El::new("repeat").attr("direction", "forward"));
        }
        Some(el)
    }

    fn right_barline(&self, b: usize) -> Option<El> {
        let form: &BarForm = &self.score.bars()[b].form;
        let ending = self.ending_at(b, false);
        let ends_movement = self.score.starts_movement(b + 1) && b + 1 < self.score.bars().len();
        let style = match (form.repeat_end, form.barline) {
            (Some(_), _) => Some("light-heavy"),
            (None, _) if ends_movement => Some("light-heavy"),
            (None, Some(Barline::Double)) => Some("light-light"),
            (None, Some(Barline::Dashed)) => Some("dashed"),
            (None, Some(Barline::Final)) => Some("light-heavy"),
            (None, None) => None,
        };
        if style.is_none() && ending.is_none() {
            return None;
        }
        let mut el = El::new("barline").attr("location", "right");
        if let Some(s) = style {
            el.push(El::new("bar-style").text(s));
        }
        if let Some(e) = ending {
            el.push(e);
        }
        if let Some(n) = form.repeat_end {
            let repeat = El::new("repeat").attr("direction", "backward");
            el.push(if n > 2 {
                repeat.attr("times", n)
            } else {
                repeat
            });
        }
        Some(el)
    }

    /// The `ending` that starts (or stops) at bar `b`.
    fn ending_at(&self, b: usize, start: bool) -> Option<El> {
        let bars = self.score.bars();
        let repeats = score_repeats(self.score).ok()?;
        for r in repeats {
            for (range, passes) in &r.endings {
                let number: Vec<String> = passes.iter().map(u32::to_string).collect();
                let number = number.join(", ");
                if start && range.start == b {
                    let label: Vec<String> = bars[b]
                        .form
                        .passes
                        .iter()
                        .map(|p| {
                            if p.start() == p.end() {
                                format!("{}.", p.start())
                            } else {
                                format!("{}.–{}.", p.start(), p.end())
                            }
                        })
                        .collect();
                    return Some(
                        El::new("ending")
                            .attr("number", number)
                            .attr("type", "start")
                            .text(&label.join(", ")),
                    );
                }
                if !start && range.end == b + 1 {
                    let t = if bars[b].form.repeat_end.is_some() {
                        "stop"
                    } else {
                        "discontinue"
                    };
                    return Some(El::new("ending").attr("number", number).attr("type", t));
                }
            }
        }
        None
    }
}

/// Moves the stream back to `to`, unless this is the first voice.
fn backup(m: &mut El, position: &mut i64, to: i64, first: bool) {
    if !first && *position > to {
        m.push(El::new("backup").child(El::new("duration").text(&(*position - to).to_string())));
    }
    *position = to;
}

/// Staff *s*'s voice *v* as MusicXML numbers it: four voices a staff.
/// A span holding a MusicXML `number` (`Writer::spans`).
#[derive(Clone, Copy)]
struct Holder {
    part: usize,
    element: &'static str,
    stream: (StaffId, u8),
    /// The start of the bar it starts in and the end of the bar it stops in.
    from: Fraction,
    until: Fraction,
    start: Fraction,
    end: Fraction,
    number: u8,
}

/// The element whose numbers a span's kind draws from.
fn number_pool(kind: SpanKind) -> &'static str {
    match kind {
        SpanKind::Slur => "slur",
        SpanKind::Cresc | SpanKind::Dim => "wedge",
        SpanKind::Ottava8va | SpanKind::Ottava8vb => "octave-shift",
        SpanKind::Pedal => "pedal",
        SpanKind::Trill | SpanKind::Rit { .. } | SpanKind::Accel { .. } => "line",
    }
}

/// Whether an event has `p` at its pitch, however spelt: a transposed part's
/// written key can change spelling across a tie (story 023).
fn sounds_in(kind: &EventKind, p: Pitch) -> bool {
    pitches(kind).iter().any(|q| q.semitone() == p.semitone())
}

fn voice_name(staff: usize, voice: u8) -> String {
    if voice <= 4 {
        ((staff - 1) * 4 + usize::from(voice)).to_string()
    } else {
        (100 * staff + usize::from(voice)).to_string()
    }
}

/// The smallest divisions per quarter that make every length and position whole.
fn divisions(score: &Score, timing: &Timing) -> i64 {
    fn gcd(a: i64, b: i64) -> i64 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let mut d: i64 = 1;
    let mut add = |f: Fraction| {
        let q = (f * Fraction::from_integer(4)).denom();
        d = d / gcd(d, q) * q;
    };
    for i in 0..score.events().len() {
        let t = timing.event(EventId(i as u32));
        add(t.length);
        add(t.onset);
    }
    for bar in score.bars() {
        add(bar.length());
        bar.tempo.iter().for_each(|(o, _)| add(*o));
        bar.chords.iter().for_each(|(o, _)| add(*o));
        for v in &bar.voices {
            v.dynamics.iter().for_each(|(o, _)| add(*o));
        }
    }
    for span in score.spans() {
        for a in [Some(span.start), span.end].into_iter().flatten() {
            if let Anchor::Beat { offset, .. } = a {
                add(offset);
            }
        }
    }
    d
}

fn pitches(kind: &EventKind) -> &[Pitch] {
    match kind {
        EventKind::Note { pitch, .. } => std::slice::from_ref(pitch),
        EventKind::Chord { pitches, .. } => pitches,
        _ => &[],
    }
}

fn type_name(v: Value) -> &'static str {
    match v {
        Value::Whole => "whole",
        Value::Half => "half",
        Value::Quarter => "quarter",
        Value::Eighth => "eighth",
        Value::Sixteenth => "16th",
        Value::ThirtySecond => "32nd",
        Value::SixtyFourth => "64th",
        Value::HundredTwentyEighth => "128th",
    }
}

fn accidental_name(mei: &str) -> &'static str {
    match mei {
        "s" => "sharp",
        "f" => "flat",
        "x" | "ss" => "double-sharp",
        "ff" => "flat-flat",
        _ => "natural",
    }
}

fn misc(name: &str, value: &str) -> El {
    El::new("miscellaneous-field")
        .attr("name", name)
        .text(value)
}

/// `staff-details` for a one-line staff.
fn staff_details(clef: Clef, numbered: bool, staff: usize) -> Option<El> {
    (clef.lines() != 5).then(|| {
        let el = El::new("staff-details");
        let el = if numbered {
            el.attr("number", staff)
        } else {
            el
        };
        el.child(El::new("staff-lines").text(&clef.lines().to_string()))
    })
}

fn clef_el(clef: Clef, numbered: bool, staff: usize) -> El {
    let (sign, line) = match clef {
        Clef::Treble => ("G", 2),
        Clef::Bass => ("F", 4),
        Clef::Alto => ("C", 3),
        Clef::Tenor => ("C", 4),
        Clef::Perc | Clef::Perc1 => {
            let el = El::new("clef");
            let el = if numbered {
                el.attr("number", staff)
            } else {
                el
            };
            return el.child(El::new("sign").text("percussion"));
        }
    };
    let el = El::new("clef");
    let el = if numbered {
        el.attr("number", staff)
    } else {
        el
    };
    el.child(El::new("sign").text(sign))
        .child(El::new("line").text(&line.to_string()))
}

/// `transpose` for an instrument that sounds at `sounds` from what is written.
fn transpose(sounds: Interval) -> El {
    let (steps, semis) = (sounds.steps(), sounds.semitones());
    let octaves = steps / 7;
    let mut el = El::new("transpose")
        .child(El::new("diatonic").text(&(steps - 7 * octaves).to_string()))
        .child(El::new("chromatic").text(&(semis - 12 * octaves).to_string()));
    if octaves != 0 {
        el.push(El::new("octave-change").text(&octaves.to_string()));
    }
    el
}

fn words(text: &str) -> El {
    El::new("words").text(text)
}

fn dynamics(d: Dynamic) -> El {
    El::new("dynamics").child(El::new(d.name()))
}

fn direction(types: Vec<El>, placement: Option<&str>, staff: usize, sound: Option<El>) -> El {
    let mut el = El::new("direction").attr_opt("placement", placement);
    for t in types {
        el.push(El::new("direction-type").child(t));
    }
    el.push(El::new("staff").text(&staff.to_string()));
    if let Some(s) = sound {
        el.push(s);
    }
    el
}

fn text_direction(t: &Text, staff: usize, default: Option<&str>) -> El {
    let placement = match t.placement {
        Some(Placement::Above) => Some("above"),
        Some(Placement::Below) => Some("below"),
        None => default,
    };
    direction(vec![words(&t.text)], placement, staff, None)
}

fn root_el(name: &'static str, r: Root) -> El {
    let (step, alter) = match name {
        "root" => ("root-step", "root-alter"),
        _ => ("bass-step", "bass-alter"),
    };
    let mut el = El::new(name).child(El::new(step).text(&r.step.letter().to_string()));
    if let Some(a) = r.accidental {
        el.push(El::new(alter).text(&a.alter().to_string()));
    }
    el
}

fn kind_name(q: Option<Quality>) -> &'static str {
    match q {
        None => "major",
        Some(q) => match q {
            Quality::Minor => "minor",
            Quality::Diminished => "diminished",
            Quality::Augmented => "augmented",
            Quality::Sixth => "major-sixth",
            Quality::MinorSixth => "minor-sixth",
            Quality::Seventh => "dominant",
            Quality::MajorSeventh => "major-seventh",
            Quality::MinorSeventh => "minor-seventh",
            Quality::MinorMajorSeventh => "major-minor",
            Quality::DiminishedSeventh => "diminished-seventh",
            Quality::AugmentedSeventh => "augmented-seventh",
            Quality::HalfDiminished => "half-diminished",
            Quality::Ninth => "dominant-ninth",
            Quality::MajorNinth => "major-ninth",
            Quality::MinorNinth => "minor-ninth",
            Quality::Eleventh => "dominant-11th",
            Quality::MinorEleventh => "minor-11th",
            Quality::Thirteenth => "dominant-13th",
            Quality::MajorThirteenth => "major-13th",
            Quality::MinorThirteenth => "minor-13th",
            Quality::Sus2 => "suspended-second",
            Quality::Sus4 => "suspended-fourth",
            Quality::Power => "power",
        },
    }
}

/// An alteration as a `degree`: its value, alteration and type.
fn degree(a: Alteration) -> (u8, i32, &'static str) {
    match a {
        Alteration::Flat5 => (5, -1, "alter"),
        Alteration::Sharp5 => (5, 1, "alter"),
        Alteration::Flat9 => (9, -1, "add"),
        Alteration::Sharp9 => (9, 1, "add"),
        Alteration::Sharp11 => (11, 1, "add"),
        Alteration::Flat13 => (13, -1, "add"),
        Alteration::Add9 => (9, 0, "add"),
        Alteration::Add11 => (11, 0, "add"),
        Alteration::Add13 => (13, 0, "add"),
        Alteration::Sus2 => (2, 0, "add"),
        Alteration::Sus4 => (4, 0, "add"),
    }
}

fn harmony(item: &ChordItem) -> El {
    match item {
        ChordItem::Symbol(ChordSymbol {
            root,
            quality,
            alterations,
            bass,
        }) => {
            let text = quality.map_or("", |q| q.name());
            let mut el = El::new("harmony")
                .attr("placement", "above")
                .child(root_el("root", *root))
                .child(El::new("kind").attr("text", text).text(kind_name(*quality)));
            if let Some(b) = bass {
                el.push(root_el("bass", *b));
            }
            for a in alterations {
                let (value, alter, kind) = degree(*a);
                el.push(
                    El::new("degree")
                        .child(El::new("degree-value").text(&value.to_string()))
                        .child(El::new("degree-alter").text(&alter.to_string()))
                        .child(El::new("degree-type").attr("text", a.name()).text(kind)),
                );
            }
            el.child(El::new("staff").text("1"))
        }
        ChordItem::Text(t) => El::new("harmony")
            .attr("placement", "above")
            .child(El::new("root").child(El::new("root-step").attr("text", "").text("C")))
            .child(El::new("kind").attr("text", t).text("none"))
            .child(El::new("staff").text("1")),
    }
}

/// MusicXML's count of tremolo marks: the strokes through a repeated note's
/// stem, on top of its own flags, or the beams between alternating notes
/// (`written` is `None`). Three when unmeasured.
pub(crate) fn tremolo_marks(tremolo: Tremolo, written: Option<Duration>) -> u32 {
    let Tremolo::Measured(v) = tremolo else {
        return 3;
    };
    let own = written.map_or(4, |d| d.value().denominator().max(4));
    (v.denominator() / own).max(1).ilog2()
}

fn placement_word(p: Placement) -> &'static str {
    match p {
        Placement::Above => "above",
        Placement::Below => "below",
    }
}
