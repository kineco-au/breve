//! MusicXML `score-partwise` (or `score-timewise`) read into the score model.
//! What Breve cannot hold is listed in [`Import::skipped`].

use std::fmt;

use roxmltree::{Document, Node};

use crate::model::{
    Accidental, Alteration, Barline, ChordItem, ChordSymbol, Clef, Fraction, GroupLevel, Head,
    Interval, Mark, Marker, Pitch, Place, Placement, Quality, Root, Sound, SpanKind, Step, Value,
};
use crate::percussion::HitIn;
use crate::timeline::*;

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
    let mut reader = Timeline::default();
    for n in root.descendants() {
        // An unpitched note's display step is where it is drawn, which is read.
        let unpitched = n.parent().is_some_and(|u| u.has_tag_name("unpitched"));
        if DEEP_LAYOUT.contains(&n.tag_name().name()) && !unpitched {
            reader.skip_layout(n.tag_name().name());
        }
    }
    reader.header(root);
    reader.parts(root, timewise);
    if reader.parts.iter().all(|p| p.measures.is_empty()) {
        return Err(ReadError::Empty);
    }
    reader.finish().map_err(ReadError::Invalid)
}

// ---- stage 1: the file, as read ----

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

impl Timeline {
    fn dropped(&mut self, name: &str) {
        if LAYOUT.contains(&name) {
            self.skip_layout(name);
        } else if !FILE.contains(&name) {
            self.skip(name, None, None);
        }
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
                    let sounds = instrument_sounds(c);
                    self.parts.push(PartIn {
                        id,
                        name,
                        abbreviation,
                        program,
                        staves: 1,
                        sounds,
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
                    let note = self.note(p, c, *divisions, pos, last_start);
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
                    if sign == "percussion" {
                        // Breve's percussion is a staff's from its start.
                        if pos.is_zero() && self.parts[p].measures.is_empty() {
                            self.percussion.insert((p, staff));
                        } else {
                            self.skip("percussion clef after the start", None, None);
                        }
                        continue;
                    }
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
                "staff-details" => {
                    let staff = c
                        .attribute("number")
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(1);
                    match number_of::<u8>(c, "staff-lines") {
                        Some(lines) if self.percussion.contains(&(p, staff)) => {
                            self.staff_lines.insert((p, staff), lines);
                        }
                        _ => self.skip("staff-details", None, None),
                    }
                }
                "measure-style" => self.unread(c, &[]),
                other => self.dropped(other),
            }
        }
    }

    fn note(
        &mut self,
        p: usize,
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
                | "rest" | "type" | "dot" | "time-modification" | "tie" | "notations" | "lyric"
                | "instrument" => {}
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
                "notehead" if child(n, "unpitched").is_some() => {}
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
        } else if let Some(u) = child(n, "unpitched") {
            out.hit = Some(self.unpitched(p, n, u));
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
                "technical" if out.hit.is_some() => {
                    for a in c.children().filter(Node::is_element) {
                        match a.tag_name().name() {
                            "open" => {
                                if let Some(h) = &mut out.hit {
                                    h.open = true;
                                }
                            }
                            other => self.skip(other, None, None),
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

/// Each `score-instrument`'s sound, by its id: from its `midi-unpitched`,
/// else its name.
fn instrument_sounds(part: Node) -> Vec<(String, Sound)> {
    part.children()
        .filter(|c| c.has_tag_name("score-instrument"))
        .filter_map(|i| {
            let id = i.attribute("id")?;
            let gm = part
                .children()
                .filter(|m| m.has_tag_name("midi-instrument") && m.attribute("id") == Some(id))
                .find_map(|m| number_of::<u8>(m, "midi-unpitched"))
                .and_then(|k| Sound::from_gm(k.checked_sub(1)?));
            let sound = gm.or_else(|| {
                text_of(i, "instrument-name").and_then(|n| crate::percussion::sound_named(&n))
            })?;
            Some((id.to_owned(), sound))
        })
        .collect()
}

impl Timeline {
    /// An `unpitched` note: its place and notehead as drawn, and its sound
    /// from its `instrument`, or the part's only one.
    fn unpitched(&mut self, p: usize, n: Node, u: Node) -> HitIn {
        let step = text_of(u, "display-step")
            .and_then(|s| s.chars().next())
            .and_then(Step::from_letter);
        let octave = number_of::<u8>(u, "display-octave");
        let notehead = child(n, "notehead");
        let head = match notehead.and_then(|h| h.text()).map(str::trim) {
            Some("x" | "cross" | "circle-x") => Some(Head::X),
            Some("diamond") => Some(Head::Diamond),
            Some("triangle" | "inverted triangle") => Some(Head::Triangle),
            Some("normal") | None => None,
            Some(shape) => {
                self.skip(&format!("notehead {shape}"), None, None);
                None
            }
        };
        let part = &self.parts[p];
        let sound = match child(n, "instrument").and_then(|i| i.attribute("id")) {
            Some(id) => part.sounds.iter().find(|(i, _)| i == id).map(|(_, s)| *s),
            None if part.sounds.len() == 1 => Some(part.sounds[0].1),
            None => None,
        };
        HitIn {
            sound,
            place: match (step, octave) {
                (Some(s), Some(o)) => Some(Place::new(s, o, head)),
                _ => None,
            },
            ghost: notehead.and_then(|h| h.attribute("parentheses")) == Some("yes"),
            open: false,
        }
    }
}
