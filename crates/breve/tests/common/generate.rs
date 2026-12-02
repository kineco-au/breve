//! Valid scores generated from proptest plans (story 013), shared by the
//! round-trip and MEI tests.
//!
//! Proptest generates a plan; `realize` turns it into a valid score, built
//! through `ScoreBuilder` in the order the parser reads the printed text, so
//! event IDs and the span list compare equal after a round trip.

use std::collections::HashMap;

use breve::model::*;
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;

const PITCHES: [&str; 7] = ["C4", "D4", "E4", "F#4", "G4", "Bb4", "C5"];
const METERS: [&str; 4] = ["4/4", "3/4", "6/8", "2/2"];
const SYMBOLS: [&str; 5] = ["C", "Dm7", "G7b9/B", "F#m", "Bbsus4"];
const TEXTS: [&str; 3] = ["dolce", "say \"hi\"", "50% off"];
const NOTE_SPANS: [SpanKind; 7] = [
    SpanKind::Slur,
    SpanKind::Cresc,
    SpanKind::Dim,
    SpanKind::Trill,
    SpanKind::Ottava8va,
    SpanKind::Ottava8vb,
    SpanKind::Pedal,
];

#[derive(Clone, Debug)]
struct EventPlan {
    kind: u8,
    pitch: u8,
    value: u8,
    dotted: bool,
    marks: u8,
    connector: u8,
    dynamic: Option<u8>,
    text: Option<(u8, u8)>,
    open: Option<(u8, u8)>,
    group: u8,
}

#[derive(Clone, Debug)]
struct BeatSpanPlan {
    kind: u8,
    offset: u8,
    bars: u8,
    end_offset: u8,
    to: Option<u8>,
}

#[derive(Clone, Debug)]
struct VoicePlan {
    events: Vec<EventPlan>,
    dynamics: Vec<(u8, u8)>,
    hairpin: Option<BeatSpanPlan>,
}

#[derive(Clone, Debug)]
struct BarPlan {
    meter: Option<u8>,
    key: Option<u8>,
    tempo: Vec<(u8, u8)>,
    rit: Option<BeatSpanPlan>,
    chords: Vec<(u8, u8)>,
    voices: Vec<VoicePlan>,
    second_voices: Vec<bool>,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub header: bool,
    instruments: Vec<bool>,
    pickup: bool,
    bars: Vec<BarPlan>,
    tied_in: Vec<bool>,
    continued: Vec<Option<(u8, u8)>>,
    continued_beat: Option<(u8, u8)>,
    /// Nothing left open at the end: no tie, glide or span runs off the last
    /// bar, as a movement followed by another needs.
    pub closed: bool,
}

fn event_plan() -> impl Strategy<Value = EventPlan> {
    (
        0u8..20,
        0u8..7,
        0u8..5,
        any::<bool>(),
        any::<u8>(),
        0u8..10,
        prop::option::weighted(0.2, 0u8..15),
        prop::option::weighted(0.15, (0u8..3, 0u8..3)),
        prop::option::weighted(0.25, (0u8..7, 0u8..5)),
        0u8..12,
    )
        .prop_map(
            |(kind, pitch, value, dotted, marks, connector, dynamic, text, open, group)| {
                EventPlan {
                    kind,
                    pitch,
                    value,
                    dotted,
                    marks,
                    connector,
                    dynamic,
                    text,
                    open,
                    group,
                }
            },
        )
}

fn beat_span() -> impl Strategy<Value = BeatSpanPlan> {
    (
        0u8..2,
        0u8..16,
        0u8..3,
        0u8..16,
        prop::option::of(40u8..120),
    )
        .prop_map(|(kind, offset, bars, end_offset, to)| BeatSpanPlan {
            kind,
            offset,
            bars,
            end_offset,
            to,
        })
}

fn voice_plan() -> impl Strategy<Value = VoicePlan> {
    (
        prop::collection::vec(event_plan(), 1..8),
        prop::collection::vec((0u8..16, 0u8..15), 0..3),
        prop::option::weighted(0.3, beat_span()),
    )
        .prop_map(|(events, dynamics, hairpin)| VoicePlan {
            events,
            dynamics,
            hairpin,
        })
}

fn bar_plan() -> impl Strategy<Value = BarPlan> {
    (
        prop::option::weighted(0.3, 0u8..4),
        prop::option::weighted(0.3, 0u8..30),
        prop::collection::vec((0u8..16, 0u8..8), 0..3),
        prop::option::weighted(0.3, beat_span()),
        prop::collection::vec((0u8..16, 0u8..6), 0..3),
        prop::collection::vec(voice_plan(), 5),
        prop::collection::vec(prop::bool::weighted(0.2), 5),
    )
        .prop_map(
            |(meter, key, tempo, rit, chords, voices, second_voices)| BarPlan {
                meter,
                key,
                tempo,
                rit,
                chords,
                voices,
                second_voices,
            },
        )
}

pub fn plan() -> impl Strategy<Value = Plan> {
    (
        any::<bool>(),
        prop::collection::vec(any::<bool>(), 1..=3),
        prop::bool::weighted(0.2),
        prop::collection::vec(bar_plan(), 1..=4),
        prop::collection::vec(prop::bool::weighted(0.3), 6),
        prop::collection::vec(prop::option::weighted(0.3, (0u8..7, 0u8..6)), 6),
        prop::option::weighted(0.3, (0u8..4, 0u8..6)),
    )
        .prop_map(
            |(header, instruments, pickup, bars, tied_in, continued, continued_beat)| Plan {
                header,
                instruments,
                pickup,
                bars,
                tied_in,
                continued,
                continued_beat,
                closed: false,
            },
        )
}

/// An event of the realized score, before it is built.
#[derive(Clone)]
struct Ev {
    kind: EventKind,
    marks: Vec<Mark>,
    connector: Option<Connector>,
    dynamic: Option<Dynamic>,
    texts: Vec<Text>,
    tied_in: bool,
    /// `...f`: on a fragment voice's first event.
    reminder: Option<Dynamic>,
    grace: bool,
    /// Span ids opened before this event; continued ones are opened first.
    opens: Vec<(usize, SpanKind, bool)>,
    closes: Vec<usize>,
}

enum Item {
    Ev(usize),
    Tuplet(Vec<usize>),
    Grace(Vec<usize>),
}

/// A voice's `dyn:` line, or the `tempo:` line for `None`.
type Target = Option<(StaffId, u8)>;

/// A bar index and an offset in it.
type Position = (usize, Fraction);

/// A beat-line span: its line, kind, start (`None` if continued) and end.
struct BeatSpan {
    target: Target,
    kind: SpanKind,
    start: Option<Position>,
    end: Option<Position>,
}

fn duration(value: u8, dotted: bool, room: Fraction) -> Option<Duration> {
    let values = [
        Value::Whole,
        Value::Half,
        Value::Quarter,
        Value::Eighth,
        Value::Sixteenth,
    ];
    for v in &values[value as usize..] {
        for dots in [u8::from(dotted && *v != Value::Sixteenth), 0] {
            let d = Duration::new(*v, dots).unwrap();
            if d.length() <= room {
                return Some(d);
            }
        }
    }
    None
}

fn pitch(i: u8) -> Pitch {
    PITCHES[i as usize % PITCHES.len()].parse().unwrap()
}

fn event_kind(e: &EventPlan, d: Duration) -> EventKind {
    match e.kind % 10 {
        0..=4 => EventKind::Note {
            pitch: pitch(e.pitch),
            duration: d,
        },
        5 | 6 => EventKind::Chord {
            pitches: vec![pitch(e.pitch), pitch(e.pitch + 2), pitch(e.pitch + 4)]
                .into_iter()
                .fold(Vec::new(), |mut v, p| {
                    if !v.contains(&p) {
                        v.push(p);
                    }
                    v
                }),
            duration: d,
        },
        7 | 8 => EventKind::Rest(d),
        _ => EventKind::Spacer(d),
    }
}

fn ev(kind: EventKind, e: &EventPlan, grace: bool) -> Ev {
    let marks = if grace || matches!(kind, EventKind::Spacer(_)) {
        Vec::new()
    } else {
        Mark::ALL
            .iter()
            .enumerate()
            .filter(|(i, _)| e.marks & (1 << (i % 8)) != 0 && i % 3 == 0)
            .map(|(_, m)| *m)
            // Tremolos have rules of their own: `tests/tremolo.rs`.
            .filter(|m| m.tremolo().is_none())
            .collect()
    };
    let connector = match (grace, kind.is_sounding(), e.connector) {
        (false, true, 0..=2) => Some(Connector::Tie),
        (false, true, 3) => Some(Connector::Gliss),
        (false, true, 4) => Some(Connector::Port),
        _ => None,
    };
    Ev {
        kind,
        marks,
        connector,
        dynamic: if grace {
            None
        } else {
            e.dynamic
                .map(|d| Dynamic::ALL[d as usize % Dynamic::ALL.len()])
        },
        texts: match (grace, e.text) {
            (false, Some((t, p))) => vec![match p {
                0 => Text::new(TEXTS[t as usize % 3]),
                1 => Text::placed(TEXTS[t as usize % 3], Placement::Above),
                _ => Text::placed(TEXTS[t as usize % 3], Placement::Below),
            }],
            _ => Vec::new(),
        },
        tied_in: false,
        reminder: None,
        grace,
        opens: Vec::new(),
        closes: Vec::new(),
    }
}

/// One voice's items for one bar, filling `length` exactly.
fn fill(plan: &VoicePlan, length: Fraction, seq: &mut Vec<Ev>) -> Vec<Item> {
    let mut items = Vec::new();
    let mut room = length;
    if plan.events[0].kind == 19 {
        seq.push(ev(EventKind::BarRest, &plan.events[0], false));
        return vec![Item::Ev(seq.len() - 1)];
    }
    for e in plan.events.iter().cycle().take(16) {
        if room.is_zero() {
            break;
        }
        let tuplet_value = [Value::Eighth, Value::Sixteenth][usize::from(e.value % 2)];
        let tuplet_d = Duration::new(tuplet_value, 0).unwrap();
        match e.group {
            0 if tuplet_d.length() * Fraction::from_integer(2) <= room => {
                let mut ids = Vec::new();
                for k in 0..3u8 {
                    let mut p = e.clone();
                    p.pitch += k;
                    seq.push(ev(event_kind(&p, tuplet_d), &p, false));
                    ids.push(seq.len() - 1);
                }
                items.push(Item::Tuplet(ids));
                room = room - tuplet_d.length() * Fraction::from_integer(2);
                continue;
            }
            1 => {
                let grace_d = Duration::new(Value::Sixteenth, 0).unwrap();
                let mut ids = Vec::new();
                for k in 0..=(e.value % 2) {
                    let mut p = e.clone();
                    p.kind %= 5;
                    p.pitch += k;
                    seq.push(ev(event_kind(&p, grace_d), &p, true));
                    ids.push(seq.len() - 1);
                }
                items.push(Item::Grace(ids));
            }
            _ => {}
        }
        let d = duration(e.value, e.dotted, room).expect("room is a multiple of a sixteenth");
        seq.push(ev(event_kind(e, d), e, false));
        items.push(Item::Ev(seq.len() - 1));
        room = room - d.length();
    }
    while !room.is_zero() {
        let d = duration(0, false, room).unwrap();
        seq.push(ev(EventKind::Rest(d), &EventPlan::rest(), false));
        items.push(Item::Ev(seq.len() - 1));
        room = room - d.length();
    }
    items
}

impl EventPlan {
    fn rest() -> EventPlan {
        EventPlan {
            kind: 7,
            pitch: 0,
            value: 0,
            dotted: false,
            marks: 0,
            connector: 9,
            dynamic: None,
            text: None,
            open: None,
            group: 9,
        }
    }
}

/// Whether a generated grace group is slashed: half of them are.
fn grace_slashed(ids: &[usize]) -> bool {
    ids[0] % 2 == 1
}

fn pitches_of(kind: &EventKind) -> &[Pitch] {
    match kind {
        EventKind::Note { pitch, .. } => std::slice::from_ref(pitch),
        EventKind::Chord { pitches, .. } => pitches,
        _ => &[],
    }
}

/// Keeps a connector only where `SPEC.md` section 16 allows it.
fn fix_connectors(seq: &mut [Ev]) {
    for i in 0..seq.len() {
        let next = seq.get(i + 1).map(|n| n.kind.clone());
        let keep = match (seq[i].connector, &next) {
            (None, _) | (Some(_), None) => true,
            (Some(Connector::Tie), Some(n)) => pitches_of(&seq[i].kind)
                .iter()
                .any(|p| pitches_of(n).contains(p)),
            (Some(_), Some(n)) => n.is_sounding(),
        };
        if !keep {
            seq[i].connector = None;
        }
    }
}

pub struct Realized {
    pub score: Score,
}

pub fn realize(plan: &Plan) -> Realized {
    let mut b = ScoreBuilder::new();
    let fragment = !plan.header;
    if plan.header {
        b.header(Header {
            version: breve::language_version().into(),
            title: Some("Generated \"test\"".into()),
            composer: None,
            extensions: if plan.instruments[0] {
                vec![breve::midi::program_extension(&[("Fl".to_owned(), 74)])]
            } else {
                Vec::new()
            },
        });
    }
    let shorts = ["Fl", "Pf", "Vc"];
    let mut staves: Vec<StaffId> = Vec::new();
    for (i, &two) in plan.instruments.iter().enumerate() {
        let clefs = if fragment {
            [None, None]
        } else {
            [Some(Clef::Treble), Some(Clef::Bass)]
        };
        let name = (!fragment).then_some(shorts[i]);
        let ids = if two {
            b.instrument(
                shorts[i],
                name,
                &[(Some("R"), clefs[0]), (Some("L"), clefs[1])],
            )
        } else {
            b.instrument(shorts[i], name, &[(None, clefs[0])])
        }
        .unwrap();
        staves.extend(ids);
    }
    if !fragment {
        b.abbr("Fl", "Fl.").unwrap();
        b.sounds("Fl", "+P8".parse().unwrap()).unwrap();
        if plan.instruments.len() == 3 {
            b.sounds("Vc", "-M9".parse().unwrap()).unwrap();
        }
    }
    if !fragment && plan.instruments.len() >= 2 {
        let shorts: Vec<&str> = shorts[..plan.instruments.len()].to_vec();
        b.group(GroupLevel::Group, &shorts).unwrap();
        if shorts.len() == 3 {
            b.group(GroupLevel::Subgroup, &shorts[1..]).unwrap();
        }
    }

    let mut lengths = Vec::new();
    let mut meters = Vec::new();
    let mut meter: Meter = METERS[0].parse().unwrap();
    for (i, bar) in plan.bars.iter().enumerate() {
        if let Some(m) = bar.meter {
            meter = METERS[m as usize].parse().unwrap();
        }
        let len = (i == 0 && plan.pickup).then(|| meter.beat_length());
        meters.push((meter, len));
        lengths.push(len.unwrap_or_else(|| meter.bar_length()));
    }

    let voices: Vec<(StaffId, u8)> = staves.iter().flat_map(|&s| [(s, 1), (s, 2)]).collect();
    let mut seqs: HashMap<(StaffId, u8), Vec<Ev>> = HashMap::new();
    let mut items: HashMap<(usize, StaffId, u8), Vec<Item>> = HashMap::new();
    for (bi, bar) in plan.bars.iter().enumerate() {
        for (si, &staff) in staves.iter().enumerate() {
            for number in [1u8, 2] {
                if number == 2 && !bar.second_voices[si % 5] {
                    continue;
                }
                let vp = &bar.voices[(si + usize::from(number) * 2) % 5];
                let seq = seqs.entry((staff, number)).or_default();
                let its = fill(vp, lengths[bi], seq);
                items.insert((bi, staff, number), its);
            }
        }
    }

    let mut span_kinds: Vec<SpanKind> = Vec::new();
    for (vi, &(staff, number)) in voices.iter().enumerate() {
        let Some(seq) = seqs.get_mut(&(staff, number)) else {
            continue;
        };
        fix_connectors(seq);
        if plan.closed
            && let Some(last) = seq.last_mut()
        {
            last.connector = None;
        }
        if fragment && plan.tied_in[vi % 6] && seq[0].kind.is_sounding() {
            seq[0].tied_in = true;
        }
        let starts_in_first_bar = items
            .get(&(0, staff, number))
            .is_some_and(|its| !its.is_empty());
        if fragment
            && starts_in_first_bar
            && plan.tied_in[(vi + 1) % 6]
            && !seq[0].grace
            && seq[0].dynamic.is_none()
        {
            seq[0].reminder = Some(Dynamic::ALL[vi % Dynamic::ALL.len()]);
        }
        let main: Vec<usize> = (0..seq.len()).filter(|&i| !seq[i].grace).collect();
        let mut free_from: HashMap<u8, usize> = HashMap::new();
        if let (true, Some((k, len))) = (fragment, plan.continued[vi % 6]) {
            let kind = NOTE_SPANS[k as usize];
            let id = span_kinds.len();
            span_kinds.push(kind);
            seq[0].opens.push((id, kind, true));
            match main.get(len as usize) {
                Some(&end) => {
                    seq[end].closes.push(id);
                    free_from.insert(kind.rank(), end + 1);
                }
                None => {
                    free_from.insert(kind.rank(), usize::MAX);
                }
            }
        }
        let plans: Vec<Option<(u8, u8)>> = plan_opens(plan, staff, number);
        for (m, &start) in main.iter().enumerate() {
            let Some(Some((k, len))) = plans.get(m) else {
                continue;
            };
            let kind = NOTE_SPANS[*k as usize];
            if free_from.get(&kind.rank()).is_some_and(|&f| start < f) {
                continue;
            }
            if plan.closed && main.get(m + *len as usize).is_none() {
                continue;
            }
            let id = span_kinds.len();
            span_kinds.push(kind);
            seq[start].opens.push((id, kind, false));
            match main.get(m + *len as usize) {
                Some(&end) => {
                    seq[end].closes.push(id);
                    free_from.insert(kind.rank(), end + 1);
                }
                None => {
                    free_from.insert(kind.rank(), usize::MAX);
                }
            }
        }
    }

    let grid = |bar: usize, k: u8| {
        let slots = (lengths[bar] * Fraction::from_integer(8)).numer();
        Fraction::new(i64::from(k) % slots, 8)
    };
    let beat_spans = beat_spans(plan, fragment, &staves, &grid);

    let mut refs: HashMap<usize, SpanRef> = HashMap::new();
    let mut technique_in_force: HashMap<(StaffId, u8), Technique> = HashMap::new();
    let mut clef_in_force: HashMap<StaffId, Option<Clef>> =
        staves.iter().map(|&s| (s, b.staff_clef(s))).collect();
    let mut beat_refs: HashMap<usize, SpanRef> = HashMap::new();
    let first = if plan.pickup { 0 } else { 1 };
    for (bi, bar) in plan.bars.iter().enumerate() {
        let key: Key = Key::COMMON[bar.key.unwrap_or(0) as usize % 30]
            .parse()
            .unwrap();
        let key = if bi == 0 || bar.key.is_some() {
            key
        } else {
            b.current_bar().unwrap().key
        };
        let (meter, len) = meters[bi];
        b.bar(first + bi as u32, key, meter, len).unwrap();
        if !fragment {
            b.form(bar_form(bi, plan.bars.len())).unwrap();
        }

        let tempo_items: Vec<(Fraction, TempoItem)> = bar
            .tempo
            .iter()
            .map(|&(o, i)| {
                let item = match i {
                    0..=2 => TempoItem::Tempo(60 + u32::from(i) * 12),
                    3 | 4 => TempoItem::Text(Text::new(TEXTS[i as usize % 3])),
                    5 => TempoItem::Text(Text::placed("rall.", Placement::Below)),
                    6 => TempoItem::ATempo,
                    _ => TempoItem::Fermata,
                };
                (grid(bi, o), item)
            })
            .fold(Vec::new(), |mut kept, item| {
                // The same item twice at one beat is invalid.
                if !kept.contains(&item) {
                    kept.push(item);
                }
                kept
            });
        let sets_tempo_at_once = tempo_items
            .iter()
            .any(|(o, i)| *o == Fraction::ZERO && matches!(i, TempoItem::Tempo(_)));
        if fragment && bi == 0 && plan.continued_beat.is_some() && !sets_tempo_at_once {
            b.tempo(Fraction::ZERO, TempoItem::Reminder(72)).unwrap();
        }
        for (offset, item) in &tempo_items {
            b.tempo(*offset, item.clone()).unwrap();
        }
        beat_line(&mut b, &beat_spans, &mut beat_refs, bi, None);
        let mut chords_placed = Vec::new();
        for &(o, s) in &bar.chords {
            let item = match s {
                5 => ChordItem::Text("N.C.".into()),
                s => ChordItem::Symbol(SYMBOLS[s as usize].parse().unwrap()),
            };
            let at = (grid(bi, o), item);
            if !chords_placed.contains(&at) {
                b.chord(at.0, at.1.clone()).unwrap();
                chords_placed.push(at);
            }
        }
        for &staff in &staves {
            for number in [1u8, 2] {
                let Some(its) = items.get(&(bi, staff, number)) else {
                    continue;
                };
                b.voice(staff, number).unwrap();
                let seq = &seqs[&(staff, number)];
                for item in its {
                    if number == 1
                        && let Item::Ev(i) = item
                        && i % 7 == 3
                    {
                        let current = clef_in_force.get(&staff).copied().flatten();
                        let next = [Clef::Tenor, Clef::Alto, Clef::Treble, Clef::Bass]
                            .into_iter()
                            .find(|c| Some(*c) != current)
                            .unwrap();
                        b.marker(Marker::Clef(next)).unwrap();
                        clef_in_force.insert(staff, Some(next));
                    }
                    if let Item::Ev(i) = item
                        && i % 11 == 5
                    {
                        let key = (staff, number);
                        let next = match technique_in_force.get(&key) {
                            Some(Technique::Pizz) => Technique::Arco,
                            _ => Technique::Pizz,
                        };
                        b.marker(Marker::Technique(next)).unwrap();
                        technique_in_force.insert(key, next);
                    }
                    match item {
                        Item::Ev(i) => {
                            build_event(&mut b, &seq[*i], &mut refs);
                            if i % 13 == 6 {
                                b.marker(Marker::Breath).unwrap();
                            }
                        }
                        Item::Tuplet(ids) => {
                            b.start_tuplet(3, 2).unwrap();
                            for i in ids {
                                build_event(&mut b, &seq[*i], &mut refs);
                            }
                            b.end_tuplet().unwrap();
                        }
                        Item::Grace(ids) => {
                            b.start_grace(grace_slashed(ids)).unwrap();
                            for i in ids {
                                build_event(&mut b, &seq[*i], &mut refs);
                            }
                            b.end_grace().unwrap();
                        }
                    }
                }
                let si = staves.iter().position(|s| *s == staff).unwrap();
                if (bi + si + usize::from(number)) % 2 == 1 {
                    add_lyrics(&mut b, bi, staff, number);
                }
                if number == 1 {
                    let vp = &bar.voices[(si + 2) % 5];
                    let mut placed = Vec::new();
                    for &(o, d) in &vp.dynamics {
                        let at = (grid(bi, o), Dynamic::ALL[d as usize % Dynamic::ALL.len()]);
                        if placed.contains(&at) {
                            continue;
                        }
                        placed.push(at);
                        b.voice_dynamic(staff, 1, at.0, at.1).unwrap();
                    }
                    beat_line(&mut b, &beat_spans, &mut beat_refs, bi, Some((staff, 1)));
                }
            }
        }
    }
    Realized {
        score: b.build().unwrap(),
    }
}

/// The note-line span plans of one voice, one per main event, across bars.
/// A form for bar `bi` of `n` that uses every feature somewhere: endings and
/// a jump in four bars, counted and one-bar repeats in fewer.
fn bar_form(bi: usize, n: usize) -> BarForm {
    let mut form = BarForm::default();
    match (n, bi) {
        (4, 0) => {
            form.rehearsal = Some("A".into());
            form.label = Some(JumpLabel::Segno);
            form.repeat_start = true;
        }
        (4, 1) => {
            form.repeat_end = Some(2);
            form.passes = std::iter::once(1..=1).collect();
        }
        (4, 2) => {
            form.passes = std::iter::once(2..=2).collect();
            form.exit = Some(Exit::Fine);
        }
        (4, 3) => {
            form.jump = Some(Jump {
                target: JumpTarget::Segno,
                then: Some(Exit::Fine),
                retake: true,
            });
            form.barline = Some(Barline::Final);
        }
        (3, 0) => {
            form.rehearsal = Some("1".into());
            form.repeat_start = true;
            form.repeat_end = Some(2);
        }
        (3, 1) => form.barline = Some(Barline::Dashed),
        (3, 2) => form.repeat_end = Some(3),
        (2, 0) => form.barline = Some(Barline::Double),
        (2, 1) => {
            form.repeat_start = true;
            form.repeat_end = Some(4);
        }
        _ => form.barline = Some(Barline::Final),
    }
    form
}

/// One verse, and a second in every third bar, with each kind of syllable.
fn add_lyrics(b: &mut ScoreBuilder, bar: usize, staff: StaffId, voice: u8) {
    let slots = b.syllable_events(bar, staff, voice).unwrap();
    for verse in 1..=(1 + u8::from(bar.is_multiple_of(3))) {
        for (k, &id) in slots.iter().enumerate() {
            let syl = |text: &str, joined| Lyric::Syllable {
                text: text.into(),
                joined,
            };
            let lyric = match (k + usize::from(verse)) % 5 {
                0 => syl("la", true),
                1 => syl("lu", false),
                2 => Lyric::Hold,
                3 => syl("New York", false),
                _ => syl("a-", false),
            };
            b.lyric(id, verse, lyric).unwrap();
        }
    }
}

fn plan_opens(plan: &Plan, staff: StaffId, number: u8) -> Vec<Option<(u8, u8)>> {
    let si = staff.index();
    plan.bars
        .iter()
        .flat_map(|bar| {
            let vp = &bar.voices[(si + usize::from(number) * 2) % 5];
            vp.events.iter().cycle().take(16).map(|e| e.open)
        })
        .collect()
}

fn beat_spans(
    plan: &Plan,
    fragment: bool,
    staves: &[StaffId],
    grid: &dyn Fn(usize, u8) -> Fraction,
) -> Vec<BeatSpan> {
    let mut out = Vec::new();
    let last = plan.bars.len() - 1;
    let mut free: HashMap<(Target, u8), Position> = HashMap::new();
    let mut add = |target: Option<(StaffId, u8)>,
                   kind: SpanKind,
                   start: Option<(usize, Fraction)>,
                   end: Option<(usize, Fraction)>,
                   out: &mut Vec<BeatSpan>| {
        let slot = (target, kind.rank());
        let from = start.unwrap_or((0, Fraction::ZERO));
        if let Some(&busy) = free.get(&slot)
            && from <= busy
        {
            return;
        }
        if let Some(e) = end
            && e <= from
        {
            return;
        }
        if end.is_none() && plan.closed {
            return;
        }
        free.insert(slot, end.unwrap_or((usize::MAX, Fraction::ZERO)));
        out.push(BeatSpan {
            target,
            kind,
            start,
            end,
        });
    };
    if let (true, Some((k, bars))) = (fragment, plan.continued_beat) {
        let end_bar = bars as usize;
        let end = (end_bar <= last).then(|| (end_bar, grid(end_bar, k * 3 + 1)));
        let (target, kind) = match k {
            0 => (None, SpanKind::Rit { to: None }),
            1 => (None, SpanKind::Accel { to: Some(90) }),
            2 => (Some((staves[0], 1)), SpanKind::Cresc),
            _ => (Some((staves[0], 1)), SpanKind::Dim),
        };
        add(target, kind, None, end, &mut out);
    }
    for (bi, bar) in plan.bars.iter().enumerate() {
        if let Some(r) = &bar.rit {
            let kind = if r.kind == 0 {
                SpanKind::Rit {
                    to: r.to.map(u32::from),
                }
            } else {
                SpanKind::Accel {
                    to: r.to.map(u32::from),
                }
            };
            let end_bar = bi + r.bars as usize;
            let end = (end_bar <= last).then(|| (end_bar, grid(end_bar, r.end_offset)));
            add(None, kind, Some((bi, grid(bi, r.offset))), end, &mut out);
        }
        for (si, &staff) in staves.iter().enumerate() {
            let vp = &bar.voices[(si + 2) % 5];
            if let Some(h) = &vp.hairpin {
                let kind = if h.kind == 0 {
                    SpanKind::Cresc
                } else {
                    SpanKind::Dim
                };
                let end_bar = bi + h.bars as usize;
                let end = (end_bar <= last).then(|| (end_bar, grid(end_bar, h.end_offset)));
                add(
                    Some((staff, 1)),
                    kind,
                    Some((bi, grid(bi, h.offset))),
                    end,
                    &mut out,
                );
            }
        }
    }
    out
}

/// The span tokens of one beat line in one bar, in the parser's order.
fn beat_line(
    b: &mut ScoreBuilder,
    spans: &[BeatSpan],
    refs: &mut HashMap<usize, SpanRef>,
    bar: usize,
    target: Option<(StaffId, u8)>,
) {
    let scope = match target {
        None => BeatScope::Score,
        Some((staff, voice)) => BeatScope::Voice { staff, voice },
    };
    let mut offsets: Vec<Fraction> = spans
        .iter()
        .filter(|s| s.target == target)
        .flat_map(|s| {
            let start = match s.start {
                Some((b, o)) if b == bar => Some(o),
                None if bar == 0 => Some(Fraction::ZERO),
                _ => None,
            };
            start
                .into_iter()
                .chain(s.end.filter(|e| e.0 == bar).map(|e| e.1))
        })
        .collect();
    offsets.sort();
    offsets.dedup();
    for offset in offsets {
        for (i, s) in spans.iter().enumerate() {
            if s.target == target && s.end == Some((bar, offset)) {
                b.close_span(refs[&i], Anchor::Beat { bar, offset, scope })
                    .unwrap();
            }
        }
        let mut opens: Vec<(usize, bool)> = spans
            .iter()
            .enumerate()
            .filter(|(_, s)| s.target == target)
            .filter_map(|(i, s)| match s.start {
                Some(start) if start == (bar, offset) => Some((i, false)),
                None if bar == 0 && offset.is_zero() => Some((i, true)),
                _ => None,
            })
            .collect();
        opens.sort_by_key(|&(i, continued)| (!continued, spans[i].kind.rank()));
        for (i, continued) in opens {
            let anchor = match (continued, target) {
                (true, None) => Anchor::Before(SpanLine::Tempo),
                (true, Some((staff, voice))) => Anchor::Before(SpanLine::Dyn { staff, voice }),
                (false, _) => Anchor::Beat { bar, offset, scope },
            };
            refs.insert(i, b.open_span(spans[i].kind, anchor).unwrap());
        }
    }
}

/// Builds one event as the parser would: continued opens before it, then the
/// event, then its other opens (slurs last), then its closes.
fn build_event(b: &mut ScoreBuilder, e: &Ev, refs: &mut HashMap<usize, SpanRef>) {
    let ordered = |continued: bool| {
        let mut opens: Vec<(usize, SpanKind)> = e
            .opens
            .iter()
            .filter(|o| o.2 == continued)
            .map(|o| (o.0, o.1))
            .collect();
        opens.sort_by_key(|&(_, k)| (k == SpanKind::Slur, k.rank()));
        opens
    };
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
    for t in &e.texts {
        spec = spec.text(t.clone());
    }
    if e.tied_in {
        spec = spec.tied_in();
    }
    if let Some(d) = e.reminder {
        spec = spec.reminder(d);
    }
    let continued = ordered(true);
    let mut voice_line = None;
    for (id, kind) in continued {
        let line = *voice_line.get_or_insert_with(|| current_line(b));
        refs.insert(id, b.open_span(kind, Anchor::Before(line)).unwrap());
    }
    let event = b.event(spec).unwrap();
    for (id, kind) in ordered(false) {
        refs.insert(id, b.open_span(kind, Anchor::Event(event)).unwrap());
    }
    for id in &e.closes {
        b.close_span(refs[id], Anchor::Event(event)).unwrap();
    }
}

/// The note line of the builder's current voice.
fn current_line(b: &ScoreBuilder) -> SpanLine {
    let probe = b.current_voice().expect("an event is built in a voice");
    SpanLine::Notes {
        staff: probe.0,
        voice: probe.1,
    }
}

/// `n` scores from a fixed seed, for tests that are too slow to run per case.
pub fn sample(n: usize) -> Vec<Score> {
    let mut runner = TestRunner::deterministic();
    (0..n)
        .map(|_| realize(&plan().new_tree(&mut runner).unwrap().current()).score)
        .collect()
}

/// Two generated scores with the same instruments as the movements of one:
/// each is valid alone, so nothing crosses the movement boundary.
pub fn two_movements(first: &Plan, second: &Plan) -> String {
    let mut a = first.clone();
    let mut b = second.clone();
    a.header = true;
    a.closed = true;
    b.header = true;
    b.instruments = a.instruments.clone();
    let ta = breve::print(&realize(&a).score).unwrap();
    let tb = breve::print(&realize(&b).score).unwrap();
    let split = |t: &str| {
        let i = t.find("\nbar ").expect("a score has bars") + 1;
        (t[..i].to_owned(), t[i..].to_owned())
    };
    let (head, bars_a) = split(&ta);
    let (_, bars_b) = split(&tb);
    format!("{head}movement 1 \"Allegro\"\n\n{bars_a}\nmovement 2\n\n{bars_b}")
}

pub fn two_plans() -> impl Strategy<Value = (Plan, Plan)> {
    (plan(), plan())
}

/// `n` two-movement scores from a fixed seed.
pub fn sample_movements(n: usize) -> Vec<Score> {
    let mut runner = TestRunner::deterministic();
    (0..n)
        .map(|_| {
            let (a, b) = two_plans().new_tree(&mut runner).unwrap().current();
            breve::parse(&two_movements(&a, &b)).unwrap()
        })
        .collect()
}
