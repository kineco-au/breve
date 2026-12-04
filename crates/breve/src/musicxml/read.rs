//! MusicXML `score-partwise` (or `score-timewise`) read into the score model.
//! What Breve cannot hold is listed in [`Import::skipped`].

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::ops::RangeInclusive;

use roxmltree::{Document, Node};

use crate::model::{
    Accidental, Alteration, Anchor, BarForm, Barline, BeatScope, ChordItem, ChordSymbol, Clef,
    Connector, Duration, Dynamic, EventId, EventKind, EventSpec, Exit, Fraction, GroupLevel,
    Header, Interval, Jump, JumpLabel, JumpTarget, Key, Lyric, Mark, Marker, Meter, Pitch,
    Placement, Quality, Root, Score, ScoreBuilder, Span, SpanKind, SpanLine, StaffId, Step,
    Technique, TempoItem, Text, Tremolo, Value,
};
use crate::spell::{BarContext, SpellKind, spell};
use crate::validate::{ProblemKind, validate};

pub use crate::import::{Import, Kind, Skipped};

/// Placement, spacing and display only: counted in a report, not listed.
pub const LAYOUT: &[&str] = &[
    "defaults",
    "credit",
    "print",
    "stem",
    "beam",
    "part-name-display",
    "part-abbreviation-display",
    "group-name-display",
    "group-abbreviation-display",
    "part-symbol",
    "group-symbol",
    "group-barline",
    "system-layout",
    "staff-layout",
    "page-layout",
    "measure-layout",
    "measure-numbering",
    "multiple-rest",
    "cancel",
    "display-step",
    "display-octave",
    "normal-type",
    "normal-dot",
    "tuplet-type",
    "tuplet-dot",
];

/// Display-only elements deep inside ones the reader reads, counted by a walk.
const DEEP_LAYOUT: &[&str] = &[
    "cancel",
    "display-step",
    "display-octave",
    "normal-type",
    "normal-dot",
    "tuplet-type",
    "tuplet-dot",
];

/// About the file or its playback set-up, not the music: neither kept nor
/// reported.
pub const FILE: &[&str] = &[
    "encoding",
    "source",
    "miscellaneous",
    "score-instrument",
    "midi-device",
    "midi-instrument",
    "player",
];

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReadError {
    /// Not well-formed XML.
    Xml(String),
    /// XML whose root is not `score-partwise` or `score-timewise`.
    NotMusicXml(String),
    /// No part with any measure.
    Empty,
    /// What was read breaks a rule Breve checks; each message is one rule.
    Invalid(Vec<String>),
    /// An `.mxl` that is not a zip.
    NotZip(String),
    /// An `.mxl` with no MusicXML root file.
    NoRootFile,
    /// An `.mxl` whose root file is not UTF-8.
    RootNotText,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Xml(e) => write!(f, "not well-formed XML: {e}"),
            ReadError::NotMusicXml(root) => {
                write!(f, "a MusicXML score starts with score-partwise, not {root}")
            }
            ReadError::Empty => f.write_str("the file has no part with a measure"),
            ReadError::Invalid(why) => write!(f, "the score read is not valid: {}", why.join("; ")),
            ReadError::NotZip(e) => write!(f, "not a compressed MusicXML file: {e}"),
            ReadError::NoRootFile => f.write_str("the .mxl holds no MusicXML score"),
            ReadError::RootNotText => f.write_str("the .mxl's score is not UTF-8"),
        }
    }
}

impl std::error::Error for ReadError {}

/// Reads a MusicXML document. Transposing parts are read to concert pitch.
pub fn read(text: &str) -> Result<Import, ReadError> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    };
    let doc =
        Document::parse_with_options(text, options).map_err(|e| ReadError::Xml(e.to_string()))?;
    let root = doc.root_element();
    let timewise = match root.tag_name().name() {
        "score-partwise" => false,
        "score-timewise" => true,
        other => return Err(ReadError::NotMusicXml(other.to_owned())),
    };
    let mut reader = Reader::default();
    for n in root.descendants() {
        if DEEP_LAYOUT.contains(&n.tag_name().name()) {
            reader.skip_layout(n.tag_name().name());
        }
    }
    reader.header(root);
    reader.parts(root, timewise);
    if reader.parts.iter().all(|p| p.measures.is_empty()) {
        return Err(ReadError::Empty);
    }
    reader.layout();
    let built = reader.build(true);
    match built {
        Ok(score) => {
            let problems = validate(&score);
            if problems.is_empty() {
                return Ok(Import {
                    score,
                    layout: reader.breaks(),
                    skipped: reader.skipped,
                });
            }
            if problems
                .iter()
                .all(|p| matches!(p.kind, ProblemKind::Form(_)))
            {
                reader.skip(
                    "the repeats and jumps, which do not make a playable form",
                    None,
                    None,
                );
                let score = reader
                    .build(false)
                    .map_err(|e| ReadError::Invalid(vec![e]))?;
                let again = validate(&score);
                if again.is_empty() {
                    return Ok(Import {
                        score,
                        layout: reader.breaks(),
                        skipped: reader.skipped,
                    });
                }
                return Err(invalid(&score, &again));
            }
            Err(invalid(&score, &problems))
        }
        Err(e) => Err(ReadError::Invalid(vec![e])),
    }
}

fn invalid(score: &Score, problems: &[crate::validate::Problem]) -> ReadError {
    ReadError::Invalid(
        problems
            .iter()
            .map(|p| format!("bar {}: {}", score.bars()[p.bar(score)].number, p.kind))
            .collect(),
    )
}

// ---- stage 1: the file, as read ----

#[derive(Clone, Default, Debug)]
struct NoteIn {
    /// Its place among the measure's elements.
    order: usize,
    tie_stop: bool,
    /// A fermata marked `tempo-…`: the tempo line's `!ferm` (story 023).
    tempo_fermata: bool,
    /// Slurs and trill lines marked `cont-…`: continued from before a fragment.
    continued: Vec<SpanKind>,
    /// Slurs whose stop is marked `cont-…`: going on past a fragment's end.
    onward: Vec<&'static str>,
    pos: Fraction,
    length: Fraction,
    staff: usize,
    voice: String,
    chord: bool,
    grace: Option<bool>,
    pitch: Option<Pitch>,
    measure_rest: bool,
    /// A rest not printed: a spacer.
    hidden: bool,
    value: Option<Value>,
    dots: u8,
    time_mod: Option<(u32, u32)>,
    tie_start: bool,
    tuplet_starts: Vec<(u8, Option<(u32, u32)>)>,
    tuplet_stops: usize,
    /// Slur starts and stops, with a start's `placement`.
    slurs: Vec<(bool, u8, Option<Placement>)>,
    /// `<stem>` up (`true`) or down, which sets a slur's usual side.
    stem_up: Option<bool>,
    marks: Vec<Mark>,
    gliss: Option<bool>,
    slide: Option<bool>,
    wavy: Vec<(bool, u8)>,
    after: Vec<Marker>,
    lyrics: Vec<(String, bool, String, bool)>,
    /// `<tremolo>`: its type and count of marks.
    tremolo: Option<(String, u32)>,
}

#[derive(Clone, Debug)]
enum DirType {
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
struct DirIn {
    pos: Fraction,
    staff: usize,
    voice: Option<String>,
    placement: Option<Placement>,
    types: Vec<DirType>,
    sound: HashMap<String, String>,
    /// Bold, large words: a movement's title when its first measure has them.
    title: Option<String>,
    /// Marked `dyn-…`: from a `dyn:` line, so kept on one (story 023).
    dyn_line: bool,
    /// Marked `cont-…`: the span it opens continues from before a fragment.
    continued: bool,
    /// Marked `tempo-`: on the tempo line.
    tempo_line: bool,
    /// Its place among the measure's elements.
    order: usize,
}

#[derive(Clone, Debug, Default)]
struct MeasureIn {
    number: String,
    implicit: bool,
    end: Fraction,
    key: Option<(i32, String)>,
    time: Option<(u32, u32)>,
    /// Position, staff, clef, and the order in the measure.
    clefs: Vec<(Fraction, usize, Clef, usize)>,
    notes: Vec<NoteIn>,
    directions: Vec<DirIn>,
    harmonies: Vec<(Fraction, ChordItem)>,
    repeat_start: bool,
    repeat_end: Option<u32>,
    barline: Option<Barline>,
    ending_start: Option<Vec<u32>>,
    ending_end: bool,
    /// `<print new-system="yes">` or `new-page="yes"`.
    brk: Option<crate::layout::Break>,
}

#[derive(Clone, Debug, Default)]
struct PartIn {
    id: String,
    name: String,
    abbreviation: Option<String>,
    /// `<midi-program>`, 1 to 128.
    program: Option<u8>,
    staves: usize,
    transpose: Option<Interval>,
    measures: Vec<MeasureIn>,
}

// ---- stage 2: laid out per bar and voice ----

#[derive(Clone, Debug)]
enum Item {
    Event(usize),
    Tuplet(u32, u32, Vec<Item>),
    Grace(bool, Vec<usize>),
    Marker(Marker),
}

#[derive(Clone, Debug)]
struct Planned {
    kind: EventKind,
    marks: Vec<Mark>,
    connector: Option<Connector>,
    dynamic: Option<Dynamic>,
    /// `...f`: the dynamic in force from before a fragment (story 023).
    reminder: Option<Dynamic>,
    texts: Vec<Text>,
    lyrics: Vec<(u8, Lyric)>,
    /// Bar index, onset in the bar, sounding length, and the part-voice.
    bar: usize,
    onset: Fraction,
    length: Fraction,
    voice: (usize, usize),
    grace: bool,
    /// The first of two notes alternating: `<tremolo type="start">`.
    fingered: Option<Tremolo>,
    /// `~`: tied from before a fragment (story 023).
    tied_in: bool,
}

#[derive(Clone, Debug, Default)]
struct BarOut {
    number: u32,
    /// The movement this bar starts, and its title.
    movement: Option<(u32, Option<String>)>,
    key: Option<Key>,
    meter: Option<Meter>,
    len: Option<Fraction>,
    form: BarForm,
    tempo: Vec<(Fraction, TempoItem)>,
    chords: Vec<(Fraction, ChordItem)>,
    /// Items of each part-voice.
    voices: BTreeMap<(usize, usize), Vec<Item>>,
    dynamics: Vec<((usize, usize), Fraction, Dynamic)>,
}

/// A span to add once the events exist: start and end as planned events or
/// beat positions on a line.
#[derive(Clone, Debug)]
enum End {
    Event(usize),
    Beat(usize, Fraction, Option<(usize, usize)>),
}

#[derive(Default)]
struct Reader {
    title: Option<String>,
    composer: Option<String>,
    parts: Vec<PartIn>,
    groups: Vec<(GroupLevel, usize, usize)>,
    skipped: Vec<Skipped>,
    /// Each part's voices: (MusicXML voice) → (staff from 1, Breve voice).
    voice_map: Vec<HashMap<String, (usize, u8)>>,
    shorts: Vec<String>,
    bars: Vec<BarOut>,
    planned: Vec<Planned>,
    spans: Vec<(SpanKind, End, End)>,
    /// The initial clef of each part's staves.
    clefs: Vec<Vec<Option<Clef>>>,
    note_refs: Vec<NoteRef>,
    /// The part and measure being read, and where each skip was read.
    reading: Option<(usize, usize)>,
    at: Vec<Option<(usize, usize)>>,
    /// Each part's lyric numbers or names, in order: verse 1, 2, …
    verses: HashMap<usize, Vec<String>>,
    /// Staff names by part label, from a `breve-staves` field (story 023).
    staff_names: HashMap<String, Vec<String>>,
    /// Written by Breve, which marks every bar rest `measure="yes"`.
    by_breve: bool,
    /// Concert keys by bar index, from a `breve-keys` field.
    concert_keys: HashMap<usize, Key>,
    /// Spacers the file wrote, as invisible rests: unlike the gaps filled
    /// between notes, they carry dynamics and spans.
    written_spacers: HashSet<usize>,
    /// `ext` lines from `breve-ext` fields.
    extensions: Vec<crate::model::Extension>,
    /// Steps to respell a transposing part's concert pitches by, where its
    /// written key had to be spelled enharmonically (story 023).
    respell: Vec<i32>,
    /// A rit. or accel. line goes on past the fragment's end.
    tempo_onward: bool,
    /// Slurs and trill lines going on past a fragment, by their last event:
    /// its voice may end before the last bar.
    onward_events: HashSet<(usize, &'static str)>,
    /// Spans closed by a direction marked `cont-`, by index in `spans`.
    onward_spans: HashSet<usize>,
    /// Open slurs' sides as written, with their first note's stem and staff.
    slur_sides: HashMap<(usize, u8), (Placement, Option<bool>, usize)>,
    /// The sides kept, by index in `spans`: those unlike the usual one.
    span_sides: HashMap<usize, Placement>,
    /// Open hairpins written above, the side kept (below is the usual).
    wedges_above: HashSet<(usize, u8)>,
    /// Spans continued from before a fragment, by where they start: voice,
    /// bar, position, kind, and whether on a `dyn:` line (whose hairpin may
    /// start where the voice's own does).
    continued: Vec<ContinuedAt>,
    /// Open hairpins from a `dyn:` line, by part and number.
    dyn_wedges: std::collections::HashSet<(usize, u8)>,
    /// Staff labels whose clef a fragment never stated, from
    /// `breve-inferred-clefs`.
    inferred_clefs: Vec<String>,
    /// The title came from `movement-title`: movement 1's, if there are
    /// movements, not the score's.
    title_from_movement: bool,
}

fn child<'a>(n: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    n.children().find(|c| c.has_tag_name(name))
}

fn text_of(n: Node, name: &str) -> Option<String> {
    child(n, name)
        .and_then(|c| c.text())
        .map(|t| t.trim().to_owned())
}

fn number_of<T: std::str::FromStr>(n: Node, name: &str) -> Option<T> {
    text_of(n, name).and_then(|t| t.parse().ok())
}

/// A `placement` attribute: above or below.
fn placement(n: Node) -> Option<Placement> {
    match n.attribute("placement") {
        Some("above") => Some(Placement::Above),
        Some("below") => Some(Placement::Below),
        _ => None,
    }
}

fn level(n: Node) -> u8 {
    n.attribute("number")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
}

impl Reader {
    fn skip(&mut self, element: &str, bar: Option<u32>, staff: Option<String>) {
        self.drop_as(Kind::Music, element, bar, staff);
    }

    /// Reports each element child of `parent` not in `read`: layout is
    /// counted, what is about the file only is passed over, and the rest is
    /// music dropped.
    fn unread(&mut self, parent: Node, read: &[&str]) {
        for c in parent.children().filter(Node::is_element) {
            let name = c.tag_name().name();
            if !read.contains(&name) {
                self.dropped(name);
            }
        }
    }

    fn dropped(&mut self, name: &str) {
        if LAYOUT.contains(&name) {
            self.skip_layout(name);
        } else if !FILE.contains(&name) {
            self.skip(name, None, None);
        }
    }

    /// Notes a layout element not kept: counted, not listed.
    fn skip_layout(&mut self, element: &str) {
        self.drop_as(Kind::Layout, element, None, None);
    }

    fn drop_as(&mut self, kind: Kind, element: &str, bar: Option<u32>, staff: Option<String>) {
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
    fn place_skipped(&mut self) {
        for (s, at) in self.skipped.iter_mut().zip(&self.at) {
            if let Some((p, m)) = at {
                s.bar = self.bars.get(*m).map(|b| b.number);
                s.staff = self.shorts.get(*p).cloned();
            }
        }
    }

    /// The header's `ext` lines: MIDI programs from each part's
    /// `<midi-program>`, unless a `breve-ext` field says them, then the rest.
    fn header_extensions(&self) -> Vec<crate::model::Extension> {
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

    fn header(&mut self, root: Node) {
        self.title = child(root, "work")
            .and_then(|w| text_of(w, "work-title"))
            .filter(|t| !t.is_empty());
        if self.title.is_none() {
            self.title = text_of(root, "movement-title").filter(|t| !t.is_empty());
            self.title_from_movement = self.title.is_some();
        }
        self.composer = child(root, "identification").and_then(|i| {
            i.children()
                .filter(|c| c.has_tag_name("creator"))
                .find(|c| c.attribute("type") == Some("composer"))
                .and_then(|c| c.text())
                .map(one_line)
                .filter(|t| !t.is_empty())
        });
        self.unread(
            root,
            &[
                "work",
                "movement-title",
                "identification",
                "part-list",
                "part",
                "measure",
            ],
        );
        if let Some(w) = child(root, "work") {
            self.unread(w, &["work-title"]);
        }
        if let Some(i) = child(root, "identification") {
            for c in i.children().filter(Node::is_element) {
                match c.tag_name().name() {
                    "creator" if c.attribute("type") == Some("composer") => {}
                    "encoding" => {
                        self.by_breve = c.descendants().any(|s| {
                            s.has_tag_name("software") && s.text().map(str::trim) == Some("Breve")
                        });
                    }
                    "creator" => {
                        let ty = c.attribute("type").unwrap_or("creator");
                        self.skip(&format!("creator ({ty})"), None, None);
                    }
                    "miscellaneous" => {
                        for f in c
                            .children()
                            .filter(|f| f.has_tag_name("miscellaneous-field"))
                        {
                            let value = f.text().unwrap_or_default().trim();
                            match f.attribute("name") {
                                Some("breve-staves") => {
                                    for item in value.split_whitespace() {
                                        if let Some((short, names)) = item.split_once('=') {
                                            self.staff_names.insert(
                                                short.to_owned(),
                                                names.split(',').map(str::to_owned).collect(),
                                            );
                                        }
                                    }
                                }
                                Some("breve-keys") => {
                                    for item in value.split_whitespace() {
                                        let parsed = item.split_once('=').and_then(|(b, k)| {
                                            Some((b.parse().ok()?, k.parse().ok()?))
                                        });
                                        match parsed {
                                            Some((b, k)) => {
                                                self.concert_keys.insert(b, k);
                                            }
                                            None => self.skip("breve-keys entry", None, None),
                                        }
                                    }
                                }
                                Some("breve-inferred-clefs") => {
                                    self.inferred_clefs =
                                        value.split_whitespace().map(str::to_owned).collect();
                                }
                                Some("breve-ext") => match crate::parse::line::ext_line(value) {
                                    Some(e) => self.extensions.push(e),
                                    None => {
                                        self.skip("breve-ext that is not an ext line", None, None)
                                    }
                                },
                                _ => {}
                            }
                        }
                    }
                    name => self.dropped(name),
                }
            }
        }
    }

    fn parts(&mut self, root: Node, timewise: bool) {
        let Some(list) = child(root, "part-list") else {
            return;
        };
        let mut open: Vec<(String, usize)> = Vec::new();
        let mut index = 0;
        let mut groups: Vec<(usize, usize, usize)> = Vec::new();
        for c in list.children().filter(Node::is_element) {
            match c.tag_name().name() {
                "score-part" => {
                    let id = c.attribute("id").unwrap_or_default().to_owned();
                    let name = one_line(&text_of(c, "part-name").unwrap_or_default());
                    let abbreviation = text_of(c, "part-abbreviation").filter(|a| !a.is_empty());
                    self.unread(
                        c,
                        &["part-name", "part-abbreviation", "group", "midi-instrument"],
                    );
                    let program = c
                        .children()
                        .filter(|m| m.has_tag_name("midi-instrument"))
                        .find_map(|m| number_of::<u8>(m, "midi-program"))
                        .filter(|p| (1..=128).contains(p));
                    self.parts.push(PartIn {
                        id,
                        name,
                        abbreviation,
                        program,
                        staves: 1,
                        ..PartIn::default()
                    });
                    index += 1;
                }
                "part-group" => {
                    if c.attribute("type") == Some("start") {
                        self.unread(c, &[]);
                    }
                    let number = c.attribute("number").unwrap_or("1").to_owned();
                    match c.attribute("type") {
                        Some("start") => open.push((number, index)),
                        Some("stop") => {
                            if let Some(i) = open.iter().rposition(|(n, _)| *n == number) {
                                let (_, start) = open.remove(i);
                                groups.push((start, index, open.len()));
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        for (start, end, depth) in groups {
            let level = match depth {
                0 => GroupLevel::Group,
                1 => GroupLevel::Subgroup,
                _ => {
                    self.skip("part-group nested in a subgroup", None, None);
                    continue;
                }
            };
            self.groups.push((level, start, end));
        }
        let ids: Vec<String> = self.parts.iter().map(|p| p.id.clone()).collect();
        for (p, id) in ids.iter().enumerate() {
            let measures: Vec<Node> = if timewise {
                root.children()
                    .filter(|m| m.has_tag_name("measure"))
                    .filter_map(|m| {
                        m.children()
                            .find(|c| c.has_tag_name("part") && c.attribute("id") == Some(id))
                            .map(|part| (m, part))
                    })
                    .map(|(_, part)| part)
                    .collect()
            } else {
                root.children()
                    .find(|c| c.has_tag_name("part") && c.attribute("id") == Some(id))
                    .map(|part| {
                        part.children()
                            .filter(|m| m.has_tag_name("measure"))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let numbers: Vec<(String, bool)> = if timewise {
                root.children()
                    .filter(|m| m.has_tag_name("measure"))
                    .map(|m| {
                        (
                            m.attribute("number").unwrap_or_default().to_owned(),
                            m.attribute("implicit") == Some("yes"),
                        )
                    })
                    .collect()
            } else {
                measures
                    .iter()
                    .map(|m| {
                        (
                            m.attribute("number").unwrap_or_default().to_owned(),
                            m.attribute("implicit") == Some("yes"),
                        )
                    })
                    .collect()
            };
            let mut divisions = 1i64;
            for (i, m) in measures.iter().enumerate() {
                let (number, implicit) = numbers.get(i).cloned().unwrap_or_default();
                self.reading = Some((p, i));
                let measure = self.measure(p, *m, &mut divisions, number, implicit);
                self.parts[p].measures.push(measure);
            }
        }
    }

    fn measure(
        &mut self,
        p: usize,
        m: Node,
        divisions: &mut i64,
        number: String,
        implicit: bool,
    ) -> MeasureIn {
        let mut out = MeasureIn {
            number,
            implicit,
            ..MeasureIn::default()
        };
        let mut pos = Fraction::ZERO;
        let mut last_start = Fraction::ZERO;
        let whole = |d: i64, divisions: i64| Fraction::new(d, 4 * divisions.max(1));
        for (order, c) in m.children().filter(Node::is_element).enumerate() {
            match c.tag_name().name() {
                "attributes" => {
                    let before = out.clefs.len();
                    self.attributes(p, c, &mut out, divisions, pos);
                    for clef in &mut out.clefs[before..] {
                        clef.3 = order;
                    }
                }
                "note" => {
                    let note = self.note(c, *divisions, pos, last_start);
                    if let Some(mut note) = note {
                        note.order = order;
                        if !note.chord {
                            last_start = note.pos;
                        }
                        if !note.chord && note.grace.is_none() {
                            pos = note.pos + note.length;
                        }
                        note.staff = note.staff.clamp(1, self.parts[p].staves.max(1));
                        out.end = out.end.max(note.pos + note.length);
                        out.notes.push(note);
                    }
                }
                "backup" => {
                    let d = number_of::<i64>(c, "duration").unwrap_or(0);
                    pos = (pos - whole(d, *divisions)).max(Fraction::ZERO);
                }
                "forward" => {
                    let d = number_of::<i64>(c, "duration").unwrap_or(0);
                    pos = pos + whole(d, *divisions);
                    out.end = out.end.max(pos);
                }
                "direction" => {
                    let offset = child(c, "offset")
                        .and_then(|o| o.text())
                        .and_then(|t| t.trim().parse::<i64>().ok())
                        .map_or(Fraction::ZERO, |d| whole(d, *divisions));
                    let at = (pos + offset).max(Fraction::ZERO);
                    let mut d = self.direction(c, at);
                    d.order = order;
                    out.directions.push(d);
                }
                "harmony" => {
                    if child(c, "frame").is_some() {
                        self.skip("frame (chord diagram)", None, None);
                    }
                    if let Some(item) = harmony(c) {
                        out.harmonies.push((pos, item));
                    } else {
                        self.skip("harmony of an unknown kind", None, None);
                    }
                }
                "barline" => self.barline(c, &mut out),
                "print" => {
                    let yes = |name: &str| c.attribute(name) == Some("yes");
                    out.brk = if yes("new-page") {
                        Some(crate::layout::Break::Page)
                    } else if yes("new-system") {
                        Some(crate::layout::Break::System)
                    } else {
                        out.brk
                    };
                    for n in c.children().filter(Node::is_element) {
                        self.skip_layout(n.tag_name().name());
                    }
                }
                "sound" => self.skip("sound", None, None),
                other => self.skip(other, None, None),
            }
        }
        out
    }

    fn attributes(
        &mut self,
        p: usize,
        a: Node,
        out: &mut MeasureIn,
        divisions: &mut i64,
        pos: Fraction,
    ) {
        for c in a.children().filter(Node::is_element) {
            match c.tag_name().name() {
                "divisions" => {
                    if let Some(d) = c.text().and_then(|t| t.trim().parse::<i64>().ok()) {
                        *divisions = d.max(1);
                    }
                }
                "staves" => {
                    if let Some(n) = c.text().and_then(|t| t.trim().parse::<usize>().ok()) {
                        self.parts[p].staves = n.clamp(1, 9);
                    }
                }
                "key" => match number_of::<i32>(c, "fifths") {
                    Some(f) => {
                        let mode = text_of(c, "mode").unwrap_or_else(|| "major".into());
                        if pos > Fraction::ZERO {
                            self.skip("key change inside a measure", None, None);
                        } else {
                            out.key = Some((f, mode));
                        }
                    }
                    None => self.skip("key without fifths", None, None),
                },
                "time" => {
                    if child(c, "interchangeable").is_some() {
                        self.skip("interchangeable (dual time signature)", None, None);
                    }
                    let beats = text_of(c, "beats");
                    let unit = number_of::<u32>(c, "beat-type");
                    match (beats, unit) {
                        (Some(b), Some(u)) => {
                            let count: Option<u32> =
                                b.split('+').map(|x| x.trim().parse::<u32>().ok()).sum();
                            if b.contains('+')
                                || c.children().filter(|x| x.has_tag_name("beats")).count() > 1
                            {
                                self.skip("composite time signature", None, None);
                            }
                            match count {
                                Some(n) if n > 0 => out.time = Some((n, u)),
                                _ => self.skip("time", None, None),
                            }
                        }
                        _ => self.skip("time without beats", None, None),
                    }
                }
                "clef" => {
                    let staff = c
                        .attribute("number")
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(1);
                    let sign = text_of(c, "sign").unwrap_or_default();
                    let line = number_of::<u8>(c, "line");
                    let clef = match (sign.as_str(), line) {
                        ("G", None | Some(2)) => Some(Clef::Treble),
                        ("F", None | Some(4)) => Some(Clef::Bass),
                        ("C", Some(3)) | ("C", None) => Some(Clef::Alto),
                        ("C", Some(4)) => Some(Clef::Tenor),
                        _ => None,
                    };
                    if child(c, "clef-octave-change").is_some() {
                        self.skip("clef-octave-change", None, None);
                    }
                    match clef {
                        Some(k) => out.clefs.push((pos, staff, k, 0)),
                        None => self.skip(&format!("{sign} clef"), None, None),
                    }
                }
                "transpose" => {
                    let steps = number_of::<i32>(c, "diatonic").unwrap_or(0);
                    let semis = number_of::<i32>(c, "chromatic").unwrap_or(0);
                    let octaves = number_of::<i32>(c, "octave-change").unwrap_or(0);
                    let interval = Interval::from_steps(steps + 7 * octaves, semis + 12 * octaves);
                    let part = &mut self.parts[p];
                    match interval {
                        Some(i) if part.transpose.is_none() && part.measures.is_empty() => {
                            if (steps, semis, octaves) != (0, 0, 0) {
                                part.transpose = Some(i);
                            }
                        }
                        _ => self.skip("transpose after the first measure", None, None),
                    }
                }
                "measure-style" => self.unread(c, &[]),
                other => self.dropped(other),
            }
        }
    }

    fn note(
        &mut self,
        n: Node,
        divisions: i64,
        pos: Fraction,
        last_start: Fraction,
    ) -> Option<NoteIn> {
        if child(n, "cue").is_some() {
            self.skip("cue note", None, None);
            return None;
        }
        let mut forced_natural = false;
        for c in n.children().filter(Node::is_element) {
            match c.tag_name().name() {
                "chord" | "grace" | "duration" | "staff" | "voice" | "pitch" | "unpitched"
                | "rest" | "type" | "dot" | "time-modification" | "tie" | "notations" | "lyric" => {
                }
                // Breve spells accidentals from the pitch. A cautionary natural
                // is a forced `n`; other reminders are lost.
                "accidental" => {
                    let yes = |a: &str| c.attribute(a) == Some("yes");
                    if yes("cautionary") && c.text().map(str::trim) == Some("natural") {
                        forced_natural = true;
                    } else if yes("cautionary") || yes("editorial") || yes("parentheses") {
                        self.skip("cautionary accidental", None, None);
                    }
                }
                "notehead" => match c.text().map(str::trim) {
                    Some("normal") | None => {}
                    Some(shape) => self.skip(&format!("notehead {shape}"), None, None),
                },
                name => self.dropped(name),
            }
        }
        let chord = child(n, "chord").is_some();
        let grace = child(n, "grace").map(|g| g.attribute("slash") == Some("yes"));
        let duration = number_of::<i64>(n, "duration").unwrap_or(0);
        let mut out = NoteIn {
            pos: if chord { last_start } else { pos },
            length: if grace.is_some() {
                Fraction::ZERO
            } else {
                Fraction::new(duration, 4 * divisions.max(1))
            },
            staff: number_of(n, "staff").unwrap_or(1),
            voice: text_of(n, "voice").unwrap_or_else(|| "1".into()),
            chord,
            grace,
            stem_up: match text_of(n, "stem").as_deref() {
                Some("up") => Some(true),
                Some("down") => Some(false),
                _ => None,
            },
            ..NoteIn::default()
        };
        if let Some(p) = child(n, "pitch") {
            let step = text_of(p, "step")
                .and_then(|s| s.chars().next())
                .and_then(Step::from_letter);
            let alter = text_of(p, "alter")
                .and_then(|a| a.parse::<f64>().ok())
                .unwrap_or(0.0);
            if alter.fract() != 0.0 {
                self.skip("microtone", None, None);
            }
            let accidental = match alter.round() as i32 {
                -2 => Some(Accidental::DoubleFlat),
                -1 => Some(Accidental::Flat),
                1 => Some(Accidental::Sharp),
                2 => Some(Accidental::DoubleSharp),
                0 if forced_natural => Some(Accidental::Natural),
                _ => None,
            };
            let octave = number_of::<u8>(p, "octave");
            out.pitch = match (step, octave) {
                (Some(s), Some(o)) => Pitch::new(s, accidental, o),
                _ => None,
            };
        } else if child(n, "unpitched").is_some() {
            self.skip("unpitched note, read as a rest", None, None);
        } else if let Some(r) = child(n, "rest") {
            out.measure_rest = r.attribute("measure") == Some("yes");
            out.hidden = n.attribute("print-object") == Some("no");
        }
        out.value = text_of(n, "type").and_then(|t| value_of(&t));
        if child(n, "type").is_some() && out.value.is_none() {
            self.skip("note type longer than a whole note", None, None);
        }
        out.dots = n.children().filter(|c| c.has_tag_name("dot")).count() as u8;
        if let Some(t) = child(n, "time-modification") {
            let actual = number_of(t, "actual-notes").unwrap_or(1);
            let normal = number_of(t, "normal-notes").unwrap_or(1);
            if actual != normal {
                out.time_mod = Some((actual, normal));
            }
        }
        out.tie_start = n
            .children()
            .any(|c| c.has_tag_name("tie") && c.attribute("type") == Some("start"));
        out.tie_stop = n
            .children()
            .any(|c| c.has_tag_name("tie") && c.attribute("type") == Some("stop"));
        for notations in n.children().filter(|c| c.has_tag_name("notations")) {
            self.notations(notations, &mut out);
        }
        for l in n.children().filter(|c| c.has_tag_name("lyric")) {
            let key = l
                .attribute("number")
                .or(l.attribute("name"))
                .unwrap_or("1")
                .to_owned();
            let syllabic = text_of(l, "syllabic").unwrap_or_else(|| "single".into());
            let texts: Vec<String> = l
                .children()
                .filter(|c| c.has_tag_name("text"))
                .filter_map(|c| c.text().map(one_line))
                .collect();
            if texts.len() > 1 {
                self.skip("lyric elision", None, None);
            }
            let extend = child(l, "extend").is_some_and(|e| e.attribute("type") != Some("stop"));
            if let Some(text) = texts.into_iter().next().filter(|t| !t.is_empty()) {
                let joined = matches!(syllabic.as_str(), "begin" | "middle");
                out.lyrics.push((key, joined, text, extend));
            } else if extend {
                out.lyrics.push((key, false, String::new(), true));
            }
        }
        Some(out)
    }

    fn notations(&mut self, n: Node, out: &mut NoteIn) {
        for c in n.children().filter(Node::is_element) {
            let ty = c.attribute("type").unwrap_or_default();
            match c.tag_name().name() {
                "tied" => {
                    if ty == "start" {
                        out.tie_start = true;
                    }
                }
                "slur" => match ty {
                    "stop" if c.attribute("id").is_some_and(|i| i.starts_with("cont-")) => {
                        out.onward.push("slur");
                        out.slurs.push((false, level(c), None))
                    }
                    "start" => {
                        if c.attribute("id").is_some_and(|i| i.starts_with("cont-")) {
                            out.continued.push(SpanKind::Slur);
                        }
                        out.slurs.push((true, level(c), placement(c)))
                    }
                    "stop" => out.slurs.push((false, level(c), None)),
                    _ => {}
                },
                "tuplet" => match ty {
                    "start" => {
                        let ratio = child(c, "tuplet-actual")
                            .and_then(|a| number_of::<u32>(a, "tuplet-number"))
                            .zip(
                                child(c, "tuplet-normal")
                                    .and_then(|a| number_of::<u32>(a, "tuplet-number")),
                            );
                        out.tuplet_starts.push((level(c), ratio));
                    }
                    "stop" => out.tuplet_stops += 1,
                    _ => {}
                },
                "glissando" => out.gliss = Some(ty == "start"),
                "slide" => out.slide = Some(ty == "start"),
                "fermata" if c.attribute("id").is_some_and(|i| i.starts_with("tempo-")) => {
                    out.tempo_fermata = true;
                }
                "fermata" => out.marks.push(Mark::Ferm),
                "arpeggiate" => out.marks.push(Mark::Arp),
                "articulations" => {
                    for a in c.children().filter(Node::is_element) {
                        match a.tag_name().name() {
                            "staccato" => out.marks.push(Mark::Stacc),
                            "staccatissimo" => out.marks.push(Mark::Stacciss),
                            "tenuto" => out.marks.push(Mark::Ten),
                            "accent" => out.marks.push(Mark::Acc),
                            "strong-accent" => out.marks.push(Mark::Marc),
                            "breath-mark" => out.after.push(Marker::Breath),
                            "caesura" => out.after.push(Marker::Caesura),
                            other => self.skip(other, None, None),
                        }
                    }
                }
                "ornaments" => {
                    let wavy = c.children().any(|o| o.has_tag_name("wavy-line"));
                    let id = c.attribute("id").unwrap_or_default();
                    // Breve writes a line's sign and a `!tr` each as a
                    // `trill-mark`, so one more than the lines opened here is
                    // the note's own; elsewhere a line's note has only the one.
                    let opens = c.children().any(|o| {
                        o.has_tag_name("wavy-line") && o.attribute("type") == Some("start")
                    }) && !(id.starts_with("cont-span") || id.starts_with("cont-both"));
                    let signs = c
                        .children()
                        .filter(|o| o.has_tag_name("trill-mark"))
                        .count();
                    if self.by_breve && signs > usize::from(opens) {
                        out.marks.push(Mark::Tr);
                    }
                    for o in c.children().filter(Node::is_element) {
                        match o.tag_name().name() {
                            "trill-mark" if !wavy && !self.by_breve => out.marks.push(Mark::Tr),
                            "trill-mark" => {}
                            "turn" => out.marks.push(Mark::Turn),
                            "mordent" => out.marks.push(Mark::Mord),
                            "tremolo" => {
                                let marks = o.text().and_then(|t| t.trim().parse().ok());
                                out.tremolo = Some((
                                    o.attribute("type").unwrap_or("single").to_owned(),
                                    marks.unwrap_or(3),
                                ));
                            }
                            "wavy-line" => match o.attribute("type") {
                                Some("start") => {
                                    if id.starts_with("cont-") && !id.starts_with("cont-onward") {
                                        out.continued.push(SpanKind::Trill);
                                    }
                                    out.wavy.push((true, level(o)))
                                }
                                Some("stop") => {
                                    if id.starts_with("cont-onward") || id.starts_with("cont-both")
                                    {
                                        out.onward.push("wavy");
                                    }
                                    out.wavy.push((false, level(o)))
                                }
                                _ => {}
                            },
                            other => self.skip(other, None, None),
                        }
                    }
                    // A trill line starting and stopping on one note is that
                    // note's trill, unless Breve wrote it.
                    let levels: Vec<u8> = if self.by_breve {
                        Vec::new()
                    } else {
                        out.wavy.iter().filter(|w| w.0).map(|w| w.1).collect()
                    };
                    for n in levels {
                        if let Some(stop) = out.wavy.iter().position(|w| *w == (false, n)) {
                            out.wavy.remove(stop);
                            out.wavy.retain(|w| *w != (true, n));
                            if !out.marks.contains(&Mark::Tr) {
                                out.marks.push(Mark::Tr);
                            }
                        }
                    }
                }
                other => self.skip(other, None, None),
            }
        }
    }

    fn direction(&mut self, d: Node, pos: Fraction) -> DirIn {
        let mut out = DirIn {
            pos,
            staff: number_of(d, "staff").unwrap_or(1),
            voice: text_of(d, "voice"),
            placement: match d.attribute("placement") {
                Some("above") => Some(Placement::Above),
                Some("below") => Some(Placement::Below),
                _ => None,
            },
            ..DirIn::default()
        };
        for t in d.children().filter(|c| c.has_tag_name("direction-type")) {
            for c in t.children().filter(Node::is_element) {
                let ty = c.attribute("type").unwrap_or_default().to_owned();
                out.types.push(match c.tag_name().name() {
                    "dynamics" => DirType::Dynamics(
                        c.children()
                            .filter(Node::is_element)
                            .map(|x| x.tag_name().name().to_owned())
                            .collect(),
                    ),
                    "words" => DirType::Words(one_line(c.text().unwrap_or_default())),
                    "wedge" => DirType::Wedge(ty, level(c)),
                    "octave-shift" => DirType::Octave(
                        ty,
                        c.attribute("size")
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(8),
                        level(c),
                    ),
                    "pedal" => DirType::Pedal(ty, level(c)),
                    "dashes" => DirType::Dashes(ty, level(c)),
                    "metronome" => DirType::Metronome(
                        c.attribute("parentheses") == Some("yes"),
                        text_of(c, "beat-unit").and_then(|u| value_of(&u)),
                        c.children()
                            .filter(|x| x.has_tag_name("beat-unit-dot"))
                            .count() as u8,
                        number_of::<f64>(c, "per-minute").map(|x| x.round() as u32),
                    ),
                    "rehearsal" => DirType::Rehearsal(one_line(c.text().unwrap_or_default())),
                    "symbol" => DirType::Symbol(c.text().unwrap_or_default().trim().to_owned()),
                    "segno" => DirType::Segno,
                    "coda" => DirType::Coda,
                    other => DirType::Other(other.to_owned()),
                });
            }
        }
        if let Some(s) = child(d, "sound") {
            for a in s.attributes() {
                out.sound.insert(a.name().to_owned(), a.value().to_owned());
            }
        }
        let id = d.attribute("id").unwrap_or_default();
        out.dyn_line = id.starts_with("dyn-") || id.starts_with("cont-dyn-");
        out.continued = id.starts_with("cont-");
        out.tempo_line = id.starts_with("tempo-");
        let titled = d
            .descendants()
            .filter(|w| w.has_tag_name("words"))
            .all(|w| {
                w.attribute("font-weight") == Some("bold")
                    && w.attribute("font-size") == Some("large")
            });
        if titled && let [DirType::Words(w)] = out.types.as_slice() {
            out.title = Some(w.clone());
        }
        out
    }

    fn barline(&mut self, b: Node, out: &mut MeasureIn) {
        let right = b.attribute("location").unwrap_or("right") == "right";
        if b.attribute("location") == Some("middle") {
            self.skip("barline in the middle of a measure", None, None);
            return;
        }
        let style = text_of(b, "bar-style");
        if let Some(r) = child(b, "repeat") {
            match r.attribute("direction") {
                Some("forward") => out.repeat_start = true,
                Some("backward") => {
                    out.repeat_end = Some(
                        r.attribute("times")
                            .and_then(|t| t.parse::<u32>().ok())
                            .filter(|t| *t >= 2)
                            .unwrap_or(2),
                    );
                }
                _ => {}
            }
        } else if right {
            out.barline = match style.as_deref() {
                Some("light-light") => Some(Barline::Double),
                Some("dashed") => Some(Barline::Dashed),
                Some("light-heavy") => Some(Barline::Final),
                Some("regular") | None => None,
                Some(other) => {
                    self.skip(&format!("{other} barline"), None, None);
                    None
                }
            };
        }
        if let Some(e) = child(b, "ending") {
            match e.attribute("type") {
                Some("start") => {
                    let numbers: Vec<u32> = e
                        .attribute("number")
                        .unwrap_or("1")
                        .split([',', ' '])
                        .filter_map(|x| x.trim().parse().ok())
                        .collect();
                    out.ending_start = Some(numbers);
                }
                Some("stop" | "discontinue") => out.ending_end = true,
                _ => {}
            }
        }
        if child(b, "fermata").is_some()
            || child(b, "segno").is_some()
            || child(b, "coda").is_some()
        {
            self.skip("sign on a barline", None, None);
        }
    }

    // ---- stage 2 ----

    /// The breaks before bars, by bar index: any part's measure may give one.
    fn breaks(&self) -> crate::layout::Layout {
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

    fn layout(&mut self) {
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

    fn bar_heads(&mut self, parts: &[PartIn], count: usize) {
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

    fn endings(&mut self, first: &PartIn) {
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

    fn bar_label(&self, b: usize) -> Option<u32> {
        self.bars.get(b).map(|x| x.number)
    }

    fn staff_label(&self, p: usize, staff: usize) -> String {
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
    fn voices_of(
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
                let mut j = i + 1;
                while j < notes.len() && notes[j].chord {
                    if let Some(pp) = notes[j].pitch
                        && !chord_pitches.contains(&pp)
                    {
                        chord_pitches.push(pp);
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
                            let kind = if n.pitch.is_some() {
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
                let kind = if chord_pitches.len() > 1 {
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
    fn items_length(&self, items: &[Item], bar_len: Fraction) -> Fraction {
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

    fn spacers(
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
    fn verse(&mut self, p: usize, key: &str) -> Option<u8> {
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
    fn event_at(&self, v: (usize, usize), b: usize, pos: Fraction) -> Option<usize> {
        self.planned.iter().enumerate().position(|(i, e)| {
            e.voice == v && e.bar == b && e.onset == pos && !e.grace && self.markable(i)
        })
    }

    /// Whether a planned event can carry a mark: anything but a filled gap.
    fn markable(&self, i: usize) -> bool {
        !matches!(self.planned[i].kind, EventKind::Spacer(_)) || self.written_spacers.contains(&i)
    }

    /// The last planned event of a part-voice starting before `pos` in bar `b`
    /// (or earlier bars when there is none).
    fn event_before(&self, v: (usize, usize), b: usize, pos: Fraction) -> Option<usize> {
        self.planned
            .iter()
            .enumerate()
            .filter(|(i, e)| e.voice == v && !e.grace && self.markable(*i))
            .filter(|(_, e)| e.bar < b || (e.bar == b && e.onset < pos))
            .map(|(i, _)| i)
            .next_back()
    }

    /// The first voice of a staff in a bar, or the one a direction names.
    fn voice_for(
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

    fn directions_of(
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
    fn repeat_counted(&self, b: usize, n: u32) -> bool {
        self.bars[b..]
            .iter()
            .find_map(|bar| bar.form.repeat_end)
            .is_some_and(|times| times == n)
    }

    fn dynamic(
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
    fn close(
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
    fn drop_repeats(&mut self) {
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
    fn beat_end(&self, b: usize, pos: Fraction) -> Option<(usize, Fraction)> {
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
    fn notations_spans(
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
    fn event_span(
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
    fn slur_side(&mut self, p: usize, number: u8, to: usize) {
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
    fn check_connectors(&mut self) {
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
                            || pitches(&self.planned[pid].kind)
                                .iter()
                                .any(|p| pitches(&n.kind).contains(p))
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
                    let going_on = pitches(&self.planned[pid].kind)
                        .iter()
                        .filter(|p| pitches(&n.kind).contains(p))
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
    fn voice_order(&self) -> Vec<usize> {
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

    fn build(&mut self, with_form: bool) -> Result<Score, String> {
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
    fn alternating(&self, inner: &[Item]) -> Option<Tremolo> {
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

    fn items(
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
fn repeated(tremolo: Option<&(String, u32)>, value: Option<Value>) -> Option<Tremolo> {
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
fn beamed(marks: u32) -> Tremolo {
    match marks {
        1 => Tremolo::Measured(Value::Eighth),
        2 => Tremolo::Measured(Value::Sixteenth),
        3 => Tremolo::Measured(Value::ThirtySecond),
        _ => Tremolo::Unmeasured,
    }
}

/// Whether a measured tremolo fits the note it repeats, as section 14 asks.
fn fits(tremolo: Tremolo, written: Duration) -> bool {
    match tremolo {
        Tremolo::Unmeasured => true,
        Tremolo::Measured(v) => {
            let n = written.length() / v.length();
            n.denom() == 1 && n.numer() >= 2
        }
    }
}

/// Whether items hold a note, chord or rest, at any depth.
fn has_event(items: &[Item]) -> bool {
    items.iter().any(|i| match i {
        Item::Event(_) => true,
        Item::Tuplet(_, _, inner) => has_event(inner),
        Item::Grace(_, pids) => !pids.is_empty(),
        Item::Marker(_) => false,
    })
}

/// A voice's technique and mute in force.
type InForce = (Option<Technique>, Option<bool>);

/// An open tuplet: its ratio, and for one inferred from `time-modification`
/// alone, the written length that fills it and the length so far.
type OpenTuplet = (u32, u32, Option<(Fraction, Fraction)>);

/// The notes of one planned event, kept to find their slurs and trill lines.
#[derive(Clone, Debug)]
struct NoteRef {
    part: usize,
    notes: Vec<NoteIn>,
    pid: usize,
}

/// Text on one line, its runs of white space as single spaces.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where a span continued from before starts: voice, bar, position, kind,
/// and whether on a `dyn:` line.
type ContinuedAt = (
    Option<(usize, usize)>,
    usize,
    Fraction,
    std::mem::Discriminant<SpanKind>,
    bool,
);

/// A technique change: staff, position, marker, order in the measure, and
/// the voice it names.
type TechniqueChange = (usize, Fraction, Marker, usize, Option<(usize, u8)>);

/// The MusicXML element a span is drawn with.
fn span_tag(kind: &SpanKind) -> &'static str {
    match kind {
        SpanKind::Slur => "slur",
        SpanKind::Trill => "wavy",
        SpanKind::Cresc | SpanKind::Dim => "wedge",
        SpanKind::Rit { .. } | SpanKind::Accel { .. } => "dashes",
        SpanKind::Pedal => "pedal",
        SpanKind::Ottava8va | SpanKind::Ottava8vb => "octave",
    }
}

fn span_name(kind: SpanKind) -> &'static str {
    match kind {
        SpanKind::Slur => "slur",
        SpanKind::Cresc | SpanKind::Dim => "wedge",
        SpanKind::Trill => "trill line",
        SpanKind::Ottava8va | SpanKind::Ottava8vb => "octave-shift",
        SpanKind::Pedal => "pedal",
        SpanKind::Rit { .. } | SpanKind::Accel { .. } => "rit. or accel. line",
    }
}

fn pitches(kind: &EventKind) -> &[Pitch] {
    match kind {
        EventKind::Note { pitch, .. } => std::slice::from_ref(pitch),
        EventKind::Chord { pitches, .. } => pitches,
        _ => &[],
    }
}

/// Written pitch to concert pitch, for a part that sounds at `sounds`.
/// The letter steps from `from` to `to`, when they are the same key spelt
/// two ways (C# and Db major); otherwise none.
fn enharmonic_steps(from: Key, to: Key) -> i32 {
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
fn respelled(kind: EventKind, steps: i32) -> EventKind {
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

fn concert(kind: EventKind, sounds: Interval) -> EventKind {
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

fn with_duration(kind: &EventKind, duration: Duration) -> EventKind {
    match kind {
        EventKind::Note { pitch, .. } => EventKind::Note {
            pitch: *pitch,
            duration,
        },
        EventKind::Chord { pitches, .. } => EventKind::Chord {
            pitches: pitches.clone(),
            duration,
        },
        _ => EventKind::Rest(duration),
    }
}

fn reduce(a: u32, b: u32) -> (u32, u32) {
    fn gcd(a: u32, b: u32) -> u32 {
        if b == 0 { a.max(1) } else { gcd(b, a % b) }
    }
    let g = gcd(a, b);
    (a / g, b / g)
}

/// One written value, dotted or not, of exactly this length.
fn exact_duration(length: Fraction) -> Option<Duration> {
    Value::ALL
        .iter()
        .flat_map(|v| (0..=2).filter_map(move |dots| Duration::new(*v, dots)))
        .find(|d| d.length() == length)
}

fn value_of(name: &str) -> Option<Value> {
    Some(match name {
        "whole" => Value::Whole,
        "half" => Value::Half,
        "quarter" => Value::Quarter,
        "eighth" => Value::Eighth,
        "16th" => Value::Sixteenth,
        "32nd" => Value::ThirtySecond,
        "64th" => Value::SixtyFourth,
        "128th" => Value::HundredTwentyEighth,
        _ => return None,
    })
}

/// The key of a signature and mode; `None` for a mode other than major or minor.
fn key_of(fifths: i32, mode: &str) -> Option<Key> {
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
fn ranges(numbers: &[u32]) -> Vec<RangeInclusive<u32>> {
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
fn short_names(parts: &[PartIn]) -> Vec<String> {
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
fn is_label(id: &str) -> bool {
    let mut chars = id.chars();
    let generic =
        id.len() > 1 && id.starts_with('P') && id[1..].chars().all(|c| c.is_ascii_digit());
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !generic
}

fn root_of(n: Node, step: &str, alter: &str) -> Option<Root> {
    let s = text_of(n, step)?
        .chars()
        .next()
        .and_then(Step::from_letter)?;
    let accidental = match text_of(n, alter)
        .and_then(|a| a.parse::<f64>().ok())
        .map(|a| a.round() as i32)
    {
        Some(1) => Some(Accidental::Sharp),
        Some(-1) => Some(Accidental::Flat),
        Some(0) | None => None,
        _ => return None,
    };
    Some(Root {
        step: s,
        accidental,
    })
}

fn harmony(h: Node) -> Option<ChordItem> {
    let kind_node = child(h, "kind")?;
    let kind = kind_node.text().unwrap_or_default().trim();
    if kind == "none" {
        let text = kind_node
            .attribute("text")
            .filter(|t| !t.is_empty())
            .unwrap_or("N.C.");
        return Some(ChordItem::Text(text.to_owned()));
    }
    let root = root_of(child(h, "root")?, "root-step", "root-alter")?;
    let quality = match kind {
        "major" => None,
        "minor" => Some(Quality::Minor),
        "diminished" => Some(Quality::Diminished),
        "augmented" => Some(Quality::Augmented),
        "major-sixth" => Some(Quality::Sixth),
        "minor-sixth" => Some(Quality::MinorSixth),
        "dominant" => Some(Quality::Seventh),
        "major-seventh" => Some(Quality::MajorSeventh),
        "minor-seventh" => Some(Quality::MinorSeventh),
        "major-minor" => Some(Quality::MinorMajorSeventh),
        "diminished-seventh" => Some(Quality::DiminishedSeventh),
        "augmented-seventh" => Some(Quality::AugmentedSeventh),
        "half-diminished" => Some(Quality::HalfDiminished),
        "dominant-ninth" => Some(Quality::Ninth),
        "major-ninth" => Some(Quality::MajorNinth),
        "minor-ninth" => Some(Quality::MinorNinth),
        "dominant-11th" => Some(Quality::Eleventh),
        "minor-11th" => Some(Quality::MinorEleventh),
        "dominant-13th" => Some(Quality::Thirteenth),
        "major-13th" => Some(Quality::MajorThirteenth),
        "minor-13th" => Some(Quality::MinorThirteenth),
        "suspended-second" => Some(Quality::Sus2),
        "suspended-fourth" => Some(Quality::Sus4),
        "power" => Some(Quality::Power),
        _ => return None,
    };
    let bass = child(h, "bass").and_then(|b| root_of(b, "bass-step", "bass-alter"));
    let mut alterations = Vec::new();
    for d in h.children().filter(|c| c.has_tag_name("degree")) {
        if text_of(d, "degree-type").as_deref() == Some("subtract") {
            return None;
        }
        let value = number_of::<u8>(d, "degree-value")?;
        let alter = number_of::<i32>(d, "degree-alter").unwrap_or(0);
        let a = match (value, alter) {
            (5, -1) => Alteration::Flat5,
            (5, 1) => Alteration::Sharp5,
            (9, -1) => Alteration::Flat9,
            (9, 1) => Alteration::Sharp9,
            (11, 1) => Alteration::Sharp11,
            (13, -1) => Alteration::Flat13,
            (9, 0) => Alteration::Add9,
            (11, 0) => Alteration::Add11,
            (13, 0) => Alteration::Add13,
            (2, 0) => Alteration::Sus2,
            (4, 0) => Alteration::Sus4,
            _ => return None,
        };
        alterations.push(a);
    }
    Some(ChordItem::Symbol(ChordSymbol {
        root,
        quality,
        alterations,
        bass,
    }))
}
