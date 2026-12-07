//! The score model as canonical Breve (story 013, `SPEC.md` section 21).

mod beat;
mod notes;
mod spans;

use std::collections::HashSet;
use std::fmt;
use std::ops::{Range, RangeInclusive};

use crate::model::{
    Anchor, BarForm, Clef, Connector, EventId, ExtArg, ExtValue, Extension, GroupLevel, Lyric,
    Marker, Score, StaffId, TempoItem, Voice, VoiceItem, is_ext_name, is_ext_word,
};
use spans::Spans;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PrintError {
    /// No bar has a number in the range.
    NoBars(RangeInclusive<u32>),
    /// The score has no movement with this number.
    NoMovement(u32),
    /// A header instrument the grammar cannot write.
    Unprintable {
        instrument: String,
        reason: &'static str,
    },
    /// A full score with a span opened before it or an event tied into it.
    ContinuedInFullScore,
    /// A grace note with a mark, connector, span end or marking of its own,
    /// which the grammar cannot attach to it.
    GraceMarking(EventId),
    /// A verse whose syllables do not fall one to each note that takes one.
    Lyrics { bar: u32, verse: u8 },
    /// An `ext` line whose namespace, key or a word is outside the grammar.
    Extension(String),
}

impl fmt::Display for PrintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PrintError::NoBars(r) => write!(f, "no bar numbered {} to {}", r.start(), r.end()),
            PrintError::NoMovement(n) => write!(f, "no movement {n}"),
            PrintError::Unprintable { instrument, reason } => {
                write!(f, "instrument {instrument:?} cannot be written: {reason}")
            }
            PrintError::ContinuedInFullScore => {
                f.write_str("a full score cannot continue a span or tie from before it")
            }
            PrintError::Extension(line) => write!(f, "{line:?} is not a valid ext line"),
            PrintError::Lyrics { bar, verse } => write!(
                f,
                "bar {bar}: verse {verse} does not have one syllable for each note that takes one"
            ),
            PrintError::GraceMarking(id) => {
                write!(
                    f,
                    "grace note {} carries a marking Breve cannot attach",
                    id.index()
                )
            }
        }
    }
}

impl std::error::Error for PrintError {}

/// The whole score: its header if it has one, then every bar.
pub fn print(score: &Score) -> Result<String, PrintError> {
    let fragment = score.is_fragment();
    let continued = score
        .spans()
        .iter()
        .any(|s| matches!(s.start, Anchor::Before(_)))
        || score.events().iter().any(|e| e.tied_in);
    if !fragment && continued {
        return Err(PrintError::ContinuedInFullScore);
    }
    Printer::new(score, 0..score.bars().len(), fragment).run()
}

/// The score's header alone, as [`print`] writes it: empty for a fragment.
pub fn print_header(score: &Score) -> Result<String, PrintError> {
    if score.header().is_none() {
        return Ok(String::new());
    }
    let text = print(score)?;
    let head: Vec<&str> = text
        .lines()
        .take_while(|l| !l.starts_with("bar ") && !l.starts_with("movement "))
        .collect();
    Ok(head.join("\n").trim_end().to_owned() + "\n")
}

/// The bars numbered in the range, of the first movement, as a
/// self-contained fragment.
pub fn print_bars(score: &Score, bars: RangeInclusive<u32>) -> Result<String, PrintError> {
    let first = score.movements().first().map_or(1, |m| m.number);
    print_range(score, first, bars)
}

/// The bars numbered in the range, of movement `movement`, as a
/// self-contained fragment that starts with its `movement` line when the
/// score declares movements.
pub fn print_range(
    score: &Score,
    movement: u32,
    bars: RangeInclusive<u32>,
) -> Result<String, PrintError> {
    let within = if score.movements().is_empty() {
        (movement == 1).then(|| 0..score.bars().len())
    } else {
        score
            .movements()
            .iter()
            .find(|m| m.number == movement)
            .map(|m| m.bars.clone())
    };
    let within = within.ok_or(PrintError::NoMovement(movement))?;
    let inside: Vec<usize> = within
        .filter(|&i| bars.contains(&score.bars()[i].number))
        .collect();
    let (Some(&first), Some(&last)) = (inside.first(), inside.last()) else {
        return Err(PrintError::NoBars(bars));
    };
    Printer::new(score, first..last + 1, true).run()
}

/// As [`print_range`], with only the lines of `staves`; the `tempo:` and
/// `chords:` lines, which belong to the whole score, are always kept.
pub fn print_staves(
    score: &Score,
    movement: u32,
    bars: RangeInclusive<u32>,
    staves: &[StaffId],
) -> Result<String, PrintError> {
    let text = print_range(score, movement, bars)?;
    let labels: Vec<String> = staves.iter().map(|s| score.staff_label(*s)).collect();
    let keep = |line: &str| {
        let Some((head, _)) = line.split_once(':') else {
            return true;
        };
        let label = head.split_whitespace().next().unwrap_or(head);
        let first = label.chars().next().unwrap_or(' ');
        !first.is_ascii_uppercase() || labels.iter().any(|l| l == label)
    };
    let mut out = String::new();
    for line in text.lines().filter(|l| keep(l)) {
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}

pub(crate) struct Printer<'a> {
    score: &'a Score,
    range: Range<usize>,
    fragment: bool,
    spans: Spans,
    tied_in: HashSet<EventId>,
    /// For a range, each staff's clef in force at its start, to state on the
    /// staff's first voice 1 line; taken when used.
    clefs: std::cell::RefCell<std::collections::HashMap<StaffId, Clef>>,
    /// For a range, what is in force at its start.
    context: Context,
    /// Each voice's technique and mute reminders, for its first line; taken
    /// when used.
    techniques: std::cell::RefCell<std::collections::HashMap<(StaffId, u8), Vec<&'static str>>>,
    /// What is in force is stated as markings, not `...` reminders.
    plain: bool,
    /// For a fragment, the percussion staves whose added sounds are still to
    /// be stated, after the clef of their first voice 1 line.
    sounds: std::cell::RefCell<HashSet<StaffId>>,
}

/// What a range inherits from the bars before it in its movement.
#[derive(Default)]
pub(crate) struct Context {
    /// The dynamic in force, by the first event of each voice that does not
    /// restate one.
    pub dynamics: std::collections::HashMap<EventId, crate::model::Dynamic>,
    /// The tempo in force, unless the range's first bar sets one at `@1`.
    pub tempo: Option<u32>,
}

impl<'a> Printer<'a> {
    fn new(score: &'a Score, range: Range<usize>, fragment: bool) -> Printer<'a> {
        let spans = Spans::index(score, &range);
        let tied_in = tied_in(score, &range);
        let clefs = std::cell::RefCell::new(if fragment {
            clefs_in_force(score, range.start)
        } else {
            Default::default()
        });
        let (context, techniques) = if fragment {
            context(score, &range)
        } else {
            Default::default()
        };
        Printer {
            score,
            range,
            fragment,
            spans,
            tied_in,
            clefs,
            context,
            techniques: std::cell::RefCell::new(techniques),
            plain: false,
            sounds: std::cell::RefCell::new(if fragment {
                (0..score.staves().len())
                    .map(StaffId::from_index)
                    .filter(|s| !score.staves()[s.index()].added.is_empty())
                    .collect()
            } else {
                HashSet::new()
            }),
        }
    }

    fn run(&self) -> Result<String, PrintError> {
        let mut lines: Vec<String> = Vec::new();
        if !self.fragment {
            self.header(&mut lines)?;
        }
        for index in self.range.clone() {
            let opens = self.score.starts_movement(index) || index == self.range.start;
            if let Some(m) = self.score.movement_of(index).filter(|_| opens) {
                if !lines.is_empty() {
                    lines.push(String::new());
                }
                lines.push(match &m.title {
                    Some(t) => format!("movement {} {}", m.number, quote(t)),
                    None => format!("movement {}", m.number),
                });
            }
            if !lines.is_empty() {
                lines.push(String::new());
            }
            self.bar(index, &mut lines)?;
        }
        let mut out = lines.join("\n");
        out.push('\n');
        Ok(out)
    }

    fn header(&self, lines: &mut Vec<String>) -> Result<(), PrintError> {
        let header = self.score.header().expect("a full score has a header");
        // The text printed is this version's, whatever version was read.
        lines.push(format!("breve {}", crate::language_version()));
        if let Some(t) = &header.title {
            lines.push(format!("title {}", quote(t)));
        }
        if let Some(c) = &header.composer {
            lines.push(format!("composer {}", quote(c)));
        }
        lines.push(String::new());
        for instrument in self.score.instruments() {
            let unprintable = |reason| PrintError::Unprintable {
                instrument: instrument.short.clone(),
                reason,
            };
            let name = instrument
                .name
                .as_ref()
                .ok_or_else(|| unprintable("it has no full name"))?;
            let mut line = format!("instrument {} name={}", instrument.short, quote(name));
            if let Some(abbr) = &instrument.abbr {
                line.push_str(&format!(" abbr={}", quote(abbr)));
            }
            let staves: Vec<_> = instrument
                .staves
                .iter()
                .map(|id| &self.score.staves()[id.index()])
                .collect();
            match staves.as_slice() {
                [one] => {
                    if let Some(clef) = one.clef {
                        line.push_str(&format!(" clef={clef}"));
                    }
                }
                many => {
                    let parts: Option<Vec<&str>> = many.iter().map(|s| s.part.as_deref()).collect();
                    let parts = parts.ok_or_else(|| unprintable("a staff has no name"))?;
                    line.push_str(&format!(" staves={}", parts.join(",")));
                    let clefs: Vec<Option<_>> = many.iter().map(|s| s.clef).collect();
                    if clefs.iter().all(Option::is_some) {
                        let names: Vec<String> =
                            clefs.iter().flatten().map(ToString::to_string).collect();
                        line.push_str(&format!(" clef={}", names.join(",")));
                    } else if clefs.iter().any(Option::is_some) {
                        return Err(unprintable("some of its staves have a clef and some not"));
                    }
                }
            }
            if let Some(by) = instrument.sounds {
                line.push_str(&format!(" sounds={by}"));
            }
            lines.push(line);
        }
        for (i, staff) in self.score.staves().iter().enumerate() {
            if staff.added.is_empty() {
                continue;
            }
            let sounds: Vec<String> = staff
                .added
                .iter()
                .map(|(p, s)| format!("{p}={s}"))
                .collect();
            lines.push(format!(
                "perc {} {}",
                self.score.staff_label(StaffId::from_index(i)),
                sounds.join(" ")
            ));
        }
        for g in self.score.groups() {
            let names: Vec<&str> = self.score.instruments()[g.instruments.clone()]
                .iter()
                .map(|i| i.short.as_str())
                .collect();
            let word = match g.level {
                GroupLevel::Group => "group",
                GroupLevel::Subgroup => "subgroup",
            };
            lines.push(format!("{word} {}", names.join(" ")));
        }
        for ext in &header.extensions {
            if !printable(ext) {
                return Err(PrintError::Extension(ext.to_string()));
            }
            lines.push(ext.to_string());
        }
        if self.score.instruments().is_empty() && header.extensions.is_empty() {
            lines.pop();
        }
        Ok(())
    }

    fn bar(&self, index: usize, lines: &mut Vec<String>) -> Result<(), PrintError> {
        let bars = self.score.bars();
        let bar = &bars[index];
        let previous = (index > self.range.start && !self.score.starts_movement(index))
            .then(|| &bars[index - 1]);
        let mut line = format!("bar {}", bar.number);
        if previous.is_none_or(|p| p.key != bar.key) {
            line.push_str(&format!(" key={}", bar.key));
        }
        if previous.is_none_or(|p| p.meter != bar.meter) {
            line.push_str(&format!(" meter={}", bar.meter));
        }
        if let Some(len) = bar.len {
            line.push_str(&format!(" len={len}"));
        }
        line.push_str(&form_attrs(&bar.form));
        lines.push(line);
        if let Some(tempo) = self.tempo_line(index) {
            lines.push(format!("tempo: {tempo}"));
        }
        if let Some(chords) = self.chords_line(index) {
            lines.push(format!("chords: {chords}"));
        }
        let mut voices: Vec<(StaffId, u8)> =
            bar.voices.iter().map(|v| (v.staff, v.number)).collect();
        voices.extend(self.spans.dyn_voices(index));
        voices.sort();
        voices.dedup();
        for &(staff, number) in &voices {
            let shared = voices.iter().filter(|(s, _)| *s == staff).count() > 1;
            let mut label = self.score.staff_label(staff);
            if shared || number != 1 {
                label.push_str(&format!(" v{number}"));
            }
            if let Some(voice) = bar.voice(staff, number)
                && !voice.items.is_empty()
            {
                let mut line = self.note_line(&voice.items)?;
                if let Some(reminders) = self.techniques.borrow_mut().remove(&(staff, number)) {
                    let restated = matches!(
                        voice
                            .items
                            .iter()
                            .find(|i| !matches!(i, VoiceItem::Marker(Marker::Clef(_)))),
                        Some(VoiceItem::Marker(Marker::Technique(_) | Marker::Mute(_)))
                    );
                    if !restated && !reminders.is_empty() {
                        line = format!("{} {line}", reminders.join(" "));
                    }
                }
                let starts_with_clef = matches!(
                    voice.items.first(),
                    Some(VoiceItem::Marker(Marker::Clef(_)))
                );
                if number == 1
                    && let Some(clef) = self.clefs.borrow_mut().remove(&staff)
                    && !starts_with_clef
                {
                    line = format!("<clef={clef}> {line}");
                }
                if number == 1 && self.sounds.borrow_mut().remove(&staff) {
                    let sounds: Vec<String> = self.score.staves()[staff.index()]
                        .added
                        .iter()
                        .map(|(p, s)| format!("<{p}={s}>"))
                        .collect();
                    let (first, rest) = line.split_once(' ').unwrap_or((&line, ""));
                    line = if first.starts_with("<clef=") {
                        format!("{first} {} {rest}", sounds.join(" "))
                    } else {
                        format!("{} {line}", sounds.join(" "))
                    }
                    .trim_end()
                    .to_owned();
                }
                lines.push(format!("{label}: {line}"));
                for (verse, syllables) in self.lyrics(index, voice)? {
                    let head = if verse == 1 {
                        format!("{label} lyrics")
                    } else {
                        format!("{label} lyrics {verse}")
                    };
                    lines.push(format!("{head}: {syllables}"));
                }
            }
            if let Some(dyns) = self.dyn_line(index, staff, number) {
                lines.push(format!("{label} dyn: {dyns}"));
            }
        }
        Ok(())
    }
}

impl Printer<'_> {
    /// A voice's verses in a bar, each as its line's content.
    fn lyrics(&self, index: usize, voice: &Voice) -> Result<Vec<(u8, String)>, PrintError> {
        let events = self.score.events();
        let mut verses: Vec<u8> = voice
            .events()
            .iter()
            .flat_map(|id| events[id.index()].lyrics.iter().map(|(v, _)| *v))
            .collect();
        verses.sort();
        verses.dedup();
        if verses.is_empty() {
            return Ok(Vec::new());
        }
        let slots = self
            .score
            .syllable_events(index, voice.staff, voice.number)
            .unwrap_or_default();
        let bar = self.score.bars()[index].number;
        let mut out = Vec::new();
        for verse in verses {
            let unmatched = PrintError::Lyrics { bar, verse };
            let in_verse = |id: &EventId| {
                events[id.index()]
                    .lyrics
                    .iter()
                    .find(|(v, _)| *v == verse)
                    .map(|(_, l)| l)
            };
            if voice
                .events()
                .iter()
                .any(|id| in_verse(id).is_some() && !slots.contains(id))
            {
                return Err(unmatched);
            }
            let words: Option<Vec<String>> = slots
                .iter()
                .map(|id| in_verse(id).map(lyric_token))
                .collect();
            out.push((verse, words.ok_or(unmatched)?.join(" ")));
        }
        Ok(out)
    }
}

/// A bar's form attributes in canonical order, each with a leading space.
fn form_attrs(form: &BarForm) -> String {
    let mut out = String::new();
    let mut add = |name: &str, value: &dyn std::fmt::Display| {
        out.push_str(&format!(" {name}={value}"));
    };
    if let Some(r) = &form.rehearsal {
        add("rehearsal", r);
    }
    if let Some(l) = form.label {
        add("label", &l);
    }
    match (form.repeat_start, form.repeat_end) {
        (true, Some(2)) => add("repeat", &"start-end"),
        (true, _) => add("repeat", &"start"),
        (false, Some(2)) => add("repeat", &"end"),
        _ => {}
    }
    if !form.passes.is_empty() {
        let parts: Vec<String> = form
            .passes
            .iter()
            .map(|r| {
                if r.start() == r.end() {
                    r.start().to_string()
                } else {
                    format!("{}-{}", r.start(), r.end())
                }
            })
            .collect();
        add("passes", &parts.join(","));
    }
    if let Some(n) = form.repeat_end.filter(|n| *n != 2) {
        add("repeats", &n);
    }
    if let Some(e) = form.exit {
        add("exit", &e);
    }
    if let Some(j) = form.jump {
        add("goto", &j.target);
        if let Some(t) = j.then {
            add("then", &t);
        }
        if j.retake {
            add("retake", &"yes");
        }
    }
    if let Some(b) = form.barline {
        add("barline", &b);
    }
    out
}

/// A syllable as written: quoted when it could not be read back bare.
fn lyric_token(lyric: &Lyric) -> String {
    match lyric {
        Lyric::Hold => "_".into(),
        Lyric::Syllable { text, joined } => {
            let bare = !text.is_empty()
                && text != "_"
                && !text.ends_with('-')
                && !text.contains(|c: char| c.is_whitespace() || matches!(c, '"' | '%' | '\\'));
            let mut out = if bare { text.clone() } else { quote(text) };
            if *joined {
                out.push('-');
            }
            out
        }
    }
}

/// The events tied from before the range: marked `tied_in`, or the first of
/// their voice in the range after a tied event before it.
fn tied_in(score: &Score, range: &Range<usize>) -> HashSet<EventId> {
    let mut last_before: std::collections::HashMap<(StaffId, u8), EventId> =
        std::collections::HashMap::new();
    let mut out = HashSet::new();
    let mut seen = HashSet::new();
    for (index, bar) in score.bars().iter().enumerate() {
        for voice in &bar.voices {
            let key = (voice.staff, voice.number);
            for id in voice.events() {
                if index < range.start {
                    last_before.insert(key, id);
                } else if range.contains(&index) && seen.insert(key) {
                    let tied = last_before
                        .get(&key)
                        .is_some_and(|&p| score.event(p).connector == Some(Connector::Tie));
                    if tied || score.event(id).tied_in {
                        out.insert(id);
                    }
                }
            }
        }
    }
    out
}

/// Each staff's clef in force at the start of the bar at `index`: its
/// header's, changed by the clef changes before it.
pub(crate) fn clefs_in_force(
    score: &Score,
    index: usize,
) -> std::collections::HashMap<StaffId, Clef> {
    let mut out = std::collections::HashMap::new();
    for (i, staff) in score.staves().iter().enumerate() {
        if let Some(clef) = staff.clef {
            out.insert(StaffId::from_index(i), clef);
        }
    }
    for bar in &score.bars()[..index] {
        for voice in bar.voices.iter().filter(|v| v.number == 1) {
            fn walk(
                items: &[VoiceItem],
                staff: StaffId,
                out: &mut std::collections::HashMap<StaffId, Clef>,
            ) {
                for item in items {
                    match item {
                        VoiceItem::Marker(Marker::Clef(c)) => {
                            out.insert(staff, *c);
                        }
                        VoiceItem::Tuplet(t) => walk(&t.items, staff, out),
                        _ => {}
                    }
                }
            }
            walk(&voice.items, voice.staff, &mut out);
        }
    }
    out
}

/// Quoted text with `\"` and `\\` escaped.
pub(crate) fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

pub(crate) fn tempo_rank(item: &TempoItem) -> u8 {
    match item {
        TempoItem::Reminder(_) | TempoItem::Tempo(_) => 0,
        TempoItem::Text(_) => 1,
        TempoItem::ATempo => 2,
        TempoItem::Fermata => 3,
    }
}

fn printable(ext: &Extension) -> bool {
    let word = |w: &ExtValue| match w {
        ExtValue::Word(w) => is_ext_word(w),
        ExtValue::Text(_) => true,
    };
    is_ext_name(&ext.namespace)
        && is_ext_name(&ext.key)
        && ext.args.iter().all(|a| match a {
            ExtArg::Word(w) => is_ext_word(w),
            ExtArg::Text(_) => true,
            ExtArg::Pair { name, value } => is_ext_word(name) && word(value),
        })
}

/// What is in force after some bars of a movement: the tempo, each voice's
/// dynamic, and whether it is pizzicato or muted.
#[derive(Clone, Default, Debug)]
pub(crate) struct InForce {
    pub tempo: Option<u32>,
    pub levels: std::collections::HashMap<(StaffId, u8), crate::model::Dynamic>,
    pub pizz: std::collections::HashMap<(StaffId, u8), bool>,
    pub muted: std::collections::HashMap<(StaffId, u8), bool>,
}

/// What `bars`, the start of a movement, leave in force.
pub(crate) fn in_force(score: &Score, bars: Range<usize>) -> InForce {
    use crate::model::{Dynamic, Technique};
    let mut out = InForce::default();
    let timing = score.timing();
    for bar in &score.bars()[bars] {
        for (_, item) in &bar.tempo {
            if let TempoItem::Tempo(n) | TempoItem::Reminder(n) = item {
                out.tempo = Some(*n);
            }
        }
        for voice in &bar.voices {
            let key = (voice.staff, voice.number);
            let mut points: Vec<(crate::model::Fraction, Dynamic)> = voice
                .events()
                .iter()
                .filter_map(|id| {
                    let e = score.event(*id);
                    e.dynamic
                        .or(e.reminder)
                        .map(|d| (timing.event(*id).onset, d))
                })
                .chain(voice.dynamics.iter().copied())
                .collect();
            points.sort_by_key(|(o, _)| *o);
            for (_, d) in points {
                match d {
                    Dynamic::Fp => {
                        out.levels.insert(key, Dynamic::P);
                    }
                    Dynamic::Sf | Dynamic::Sfz | Dynamic::Fz | Dynamic::Rfz => {}
                    d => {
                        out.levels.insert(key, d);
                    }
                }
            }
            let mut markers = Vec::new();
            markers_of(&voice.items, &mut markers);
            for m in markers {
                match m {
                    Marker::Technique(t) => {
                        out.pizz.insert(key, t == Technique::Pizz);
                    }
                    Marker::Mute(on) => {
                        out.muted.insert(key, on);
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// The index of the first bar of the movement holding bar `index`.
pub(crate) fn movement_start(score: &Score, index: usize) -> usize {
    score.movement_of(index).map_or(0, |m| m.bars.start)
}

/// The dynamic, tempo and techniques in force where `range` starts, from the
/// bars before it in its movement, as reminders.
#[allow(clippy::type_complexity)]
fn context(
    score: &Score,
    range: &Range<usize>,
) -> (
    Context,
    std::collections::HashMap<(StaffId, u8), Vec<&'static str>>,
) {
    let first = movement_start(score, range.start);
    if range.start <= first || range.is_empty() {
        return Default::default();
    }
    reminders(score, range, in_force(score, first..range.start))
}

/// `state` as reminders at the start of `range`.
#[allow(clippy::type_complexity)]
fn reminders(
    score: &Score,
    range: &Range<usize>,
    state: InForce,
) -> (
    Context,
    std::collections::HashMap<(StaffId, u8), Vec<&'static str>>,
) {
    let mut out = Context {
        tempo: state.tempo,
        ..Context::default()
    };
    let mut techniques = std::collections::HashMap::new();
    if range.is_empty() {
        return (out, techniques);
    }
    let timing = score.timing();
    let start = &score.bars()[range.start];
    if start
        .tempo
        .iter()
        .any(|(o, i)| o.is_zero() && matches!(i, TempoItem::Tempo(_) | TempoItem::Reminder(_)))
    {
        out.tempo = None;
    }
    let mut seen = std::collections::HashSet::new();
    for bar in &score.bars()[range.clone()] {
        for voice in &bar.voices {
            let key = (voice.staff, voice.number);
            if !seen.insert(key) {
                continue;
            }
            let mut reminders = Vec::new();
            if state.pizz.get(&key) == Some(&true) {
                reminders.push("<pizz>");
            }
            if state.muted.get(&key) == Some(&true) {
                reminders.push("<mute=on>");
            }
            techniques.insert(key, reminders);
            let Some(&level) = state.levels.get(&key) else {
                continue;
            };
            // The voice's very first event, whatever it is: a reminder comes
            // before it (section 14).
            let Some(first_event) = voice.events().first().copied() else {
                continue;
            };
            let at = timing.event(first_event).onset;
            let restated = score.event(first_event).dynamic.is_some()
                || voice.dynamics.iter().any(|(o, _)| *o == at);
            if !restated {
                out.dynamics.insert(first_event, level);
            }
        }
    }
    (out, techniques)
}

/// Bars `range` as content to write elsewhere: `state` and `clefs` are
/// stated at its start as markings, not reminders.
pub(crate) fn print_excerpt(
    score: &Score,
    range: Range<usize>,
    state: InForce,
    clefs: std::collections::HashMap<StaffId, Clef>,
) -> Result<String, PrintError> {
    let mut printer = Printer::new(score, range.clone(), true);
    let (context, techniques) = reminders(score, &range, state);
    printer.context = context;
    printer.techniques = std::cell::RefCell::new(techniques);
    printer.clefs = std::cell::RefCell::new(clefs);
    printer.sounds = Default::default();
    printer.plain = true;
    printer.run()
}

fn markers_of(items: &[VoiceItem], out: &mut Vec<Marker>) {
    for item in items {
        match item {
            VoiceItem::Marker(m) => out.push(*m),
            VoiceItem::Tuplet(t) => markers_of(&t.items, out),
            _ => {}
        }
    }
}
