//! Parsed LilyPond music timed and placed: `\relative` and `\transpose`
//! worked out, contexts made into parts, staves and voices, and the result
//! cut into bars as the notated timeline the MusicXML reader also fills.

use crate::percussion::HitIn;
use std::collections::HashMap;

use crate::model::{
    Accidental, Clef, Fraction, GroupLevel, Interval, Mark, Marker, Pitch, Placement, Step, Value,
};
use crate::timeline::{DirIn, DirType, MeasureIn, NoteIn, PartIn, Timeline};

use super::ast::{
    ChordNote, Cmd, Dur, Event, EventKind, Hairpin, LyPitch, Music, Post, Syllable, Value as V,
};
use super::parse::collect_syllables;

/// A voice: its part and its name within the part.
type VoiceId = (usize, String);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Rel {
    Relative(LyPitch),
    Fixed(i32),
    Absolute,
}

#[derive(Clone, Default)]
struct Ctx {
    staff: Option<usize>,
    voice: Option<String>,
    /// Inside `\new PianoStaff`: the part its staves share, once made.
    piano: Option<usize>,
    grace: Option<bool>,
    /// Open tuplets, outermost first: actual and normal notes.
    tuplets: Vec<(u32, u32)>,
    scale: Option<Fraction>,
    transposes: Vec<(LyPitch, LyPitch)>,
    group_depth: usize,
    /// Inside `\new Dynamics`: dynamics for the staff above.
    dynamics: bool,
    /// `\keepWithTag` (true) and `\removeWithTag` in force.
    tag_filters: Vec<(bool, Vec<String>)>,
    /// `tupletSpannerDuration`: a tuplet bracket each this long.
    tuplet_span: Option<Fraction>,
}

struct Staff {
    part: usize,
    /// From 1 within its part.
    number: usize,
    name: Option<String>,
    clef_set: bool,
    /// A `DrumStaff`, `RhythmicStaff` or one with a percussion clef, and
    /// its lines where known.
    percussion: bool,
    lines: Option<u8>,
}

#[derive(Default)]
struct PartB {
    name: String,
    abbreviation: Option<String>,
    staves: usize,
    transpose: Option<Interval>,
    has_notes: bool,
    /// Made by a `PianoStaff` or `GrandStaff`.
    piano: bool,
}

/// A note emitted at a moment from the start of the piece.
#[derive(Clone)]
struct Ev {
    note: NoteIn,
    part: usize,
    /// Melisma: a note that takes no syllable of lyrics.
    melisma: bool,
}

struct Dv {
    dir: DirIn,
    part: usize,
}

enum Form {
    RepeatStart,
    RepeatEnd(u32),
    EndingStart(Vec<u32>),
    EndingEnd,
}

struct LyricsB {
    voice: Option<String>,
    /// For `\addlyrics`, the voice itself.
    voice_id: Option<VoiceId>,
    syllables: Vec<Syllable>,
    /// Timed lyrics (no `\lyricsto`): where they start.
    timed_from: Option<Fraction>,
}

pub(crate) struct Eval {
    /// `\relative` with no pitch is relative to `f` from 2.18, `c'` before.
    new_relative: bool,
    rel: Vec<Rel>,
    parts: Vec<PartB>,
    staves: Vec<Staff>,
    /// Staves made ahead for a piano staff's music, by name.
    reserved: Vec<(String, usize)>,
    /// Named voices: their staff and key, in the order made.
    voices: Vec<(String, usize, String)>,
    voice_count: usize,
    evs: Vec<Ev>,
    dvs: Vec<Dv>,
    clefs: Vec<(Fraction, usize, Clef, usize)>,
    times: Vec<(Fraction, u32, u32)>,
    keys: Vec<(Fraction, i32, String)>,
    partials: Vec<(Fraction, Fraction)>,
    tempos: Vec<(Fraction, Cmd)>,
    /// `measurePosition` set below zero: where, and the time to the barline.
    resets: Vec<(Fraction, Fraction)>,
    /// Marks lettered with I, as `format-mark-alphabet` letters them.
    mark_alphabet: bool,
    bars: Vec<(Fraction, String)>,
    form: Vec<(Fraction, Form)>,
    cadenza: Vec<(Fraction, Fraction)>,
    cadenza_from: Option<Fraction>,
    lyrics: Vec<LyricsB>,
    groups: Vec<(GroupLevel, usize, usize)>,
    order: usize,
    /// The directions of `\mark \default` (`None`) and `\mark #n`,
    /// lettered once all are known.
    default_marks: Vec<(usize, Option<u32>)>,
    /// Open hairpins and glissandos, by voice.
    wedges: HashMap<VoiceId, bool>,
    gliss: HashMap<VoiceId, usize>,
    slurs: HashMap<VoiceId, usize>,
    melisma: HashMap<VoiceId, bool>,
    last: HashMap<VoiceId, usize>,
    last_any: Option<usize>,
    /// Movements: where each score starts, and its title.
    movements: Vec<(Fraction, Option<String>)>,
    pub(crate) timeline: Timeline,
}

const C1: LyPitch = LyPitch {
    step: 0,
    alter: 0,
    octave: 1,
    quarter: false,
};

impl Eval {
    pub(crate) fn new(new_relative: bool) -> Eval {
        Eval {
            new_relative,
            rel: Vec::new(),
            parts: Vec::new(),
            staves: Vec::new(),
            voices: Vec::new(),
            reserved: Vec::new(),
            voice_count: 0,
            evs: Vec::new(),
            dvs: Vec::new(),
            clefs: Vec::new(),
            times: Vec::new(),
            keys: Vec::new(),
            partials: Vec::new(),
            tempos: Vec::new(),
            resets: Vec::new(),
            mark_alphabet: false,
            bars: Vec::new(),
            form: Vec::new(),
            cadenza: Vec::new(),
            cadenza_from: None,
            lyrics: Vec::new(),
            groups: Vec::new(),
            order: 0,
            default_marks: Vec::new(),
            wedges: HashMap::new(),
            gliss: HashMap::new(),
            slurs: HashMap::new(),
            melisma: HashMap::new(),
            last: HashMap::new(),
            last_any: None,
            movements: Vec::new(),
            timeline: Timeline::default(),
        }
    }

    fn skip(&mut self, what: impl AsRef<str>) {
        self.timeline.skip(what.as_ref(), None, None);
    }

    fn next_order(&mut self) -> usize {
        self.order += 1;
        self.order
    }

    /// Reads one score's music from `start`, and returns where it ends.
    pub(crate) fn score(
        &mut self,
        music: &Music,
        start: Fraction,
        title: Option<String>,
    ) -> Fraction {
        self.movements.push((start, title));
        let mut ctx = Ctx::default();
        let end = self.walk(music, &mut ctx, start);
        let last_end = self
            .evs
            .iter()
            .map(|e| e.note.pos + e.note.length)
            .max()
            .unwrap_or(start);
        end.max(last_end)
    }

    // ---- contexts ----

    fn new_part(&mut self, name: String) -> usize {
        self.parts.push(PartB {
            name,
            ..PartB::default()
        });
        self.parts.len() - 1
    }

    fn new_staff(&mut self, ctx: &mut Ctx, name: Option<String>) -> usize {
        let part = match ctx.piano {
            Some(p) => p,
            None => self.new_part(String::new()),
        };
        self.parts[part].staves += 1;
        self.staves.push(Staff {
            part,
            number: self.parts[part].staves,
            name,
            clef_set: false,
            percussion: false,
            lines: None,
        });
        self.staves.len() - 1
    }

    /// The staff and voice an event goes in, made if there are none yet.
    fn place(&mut self, ctx: &mut Ctx) -> (usize, VoiceId) {
        let staff = match ctx.staff {
            Some(s) => s,
            None => {
                let s = self.new_staff(ctx, None);
                ctx.staff = Some(s);
                s
            }
        };
        let part = self.staves[staff].part;
        let voice = match &ctx.voice {
            Some(v) => v.clone(),
            None => {
                let v = self.fresh_voice();
                ctx.voice = Some(v.clone());
                v
            }
        };
        (staff, (part, voice))
    }

    fn fresh_voice(&mut self) -> String {
        self.voice_count += 1;
        format!("v{}", self.voice_count)
    }

    // ---- walking ----

    fn walk(&mut self, m: &Music, ctx: &mut Ctx, t: Fraction) -> Fraction {
        match m {
            Music::Seq(items) => {
                let mut t = t;
                for i in items {
                    t = self.walk(i, ctx, t);
                }
                t
            }
            Music::Sim { parts, split } => self.simultaneous(parts, *split, ctx, t),
            Music::Event(e) => self.event(e, ctx, t),
            Music::Relative { start, body } => {
                let start = start.unwrap_or(if self.new_relative {
                    LyPitch::new(3, 0, 0)
                } else {
                    C1
                });
                self.rel.push(Rel::Relative(start));
                let end = self.walk(body, ctx, t);
                self.rel.pop();
                end
            }
            Music::Fixed { start, body } => {
                self.rel.push(Rel::Fixed(start.octave));
                let end = self.walk(body, ctx, t);
                self.rel.pop();
                end
            }
            Music::Transpose { from, to, body } => {
                let mut inner = ctx.clone();
                inner.transposes.push((*from, *to));
                self.rel.push(Rel::Absolute);
                let end = self.walk(body, &mut inner, t);
                self.rel.pop();
                ctx.staff = inner.staff;
                ctx.voice = inner.voice;
                end
            }
            Music::Context {
                kind,
                name,
                new,
                with,
                body,
            } => self.context(kind, name.as_deref(), *new, with, body, ctx, t),
            Music::Repeat {
                kind,
                count,
                body,
                alternatives,
                ..
            } => self.repeat(kind, *count, body, alternatives, ctx, t),
            Music::Tuplet {
                actual,
                normal,
                group,
                body,
            } => self.tuplet(*actual, *normal, *group, body, ctx, t),
            Music::Scale { factor, body } => {
                let mut inner = ctx.clone();
                inner.scale = Some(inner.scale.unwrap_or(Fraction::ONE) * *factor);
                let end = self.walk(body, &mut inner, t);
                ctx.staff = inner.staff;
                ctx.voice = inner.voice;
                end
            }
            Music::Grace { slashed, body } => {
                let mut inner = ctx.clone();
                inner.grace = Some(*slashed);
                self.walk(body, &mut inner, t);
                ctx.staff = inner.staff;
                ctx.voice = inner.voice;
                t
            }
            Music::AfterGrace { main, grace } => {
                let end = self.walk(main, ctx, t);
                let mut inner = ctx.clone();
                inner.grace = Some(false);
                self.walk(grace, &mut inner, end);
                end
            }
            Music::Lyrics(syllables) => {
                self.lyrics.push(LyricsB {
                    voice: None,
                    voice_id: ctx
                        .voice
                        .clone()
                        .zip(ctx.staff)
                        .map(|(v, s)| (self.staves[s].part, v)),
                    syllables: syllables.clone(),
                    timed_from: Some(t),
                });
                t
            }
            Music::LyricsTo { voice, lyrics } => {
                let mut syllables = Vec::new();
                collect_syllables(lyrics, &mut syllables);
                self.lyrics.push(LyricsB {
                    voice: Some(voice.clone()),
                    voice_id: None,
                    syllables,
                    timed_from: None,
                });
                t
            }
            Music::AddLyrics { music, verses } => {
                let first = self.evs.len();
                let end = self.walk(music, ctx, t);
                let voice = self.evs[first..]
                    .iter()
                    .find(|e| e.note.grace.is_none())
                    .map(|e| (e.part, e.note.voice.clone()));
                for v in verses {
                    let mut syllables = Vec::new();
                    collect_syllables(v, &mut syllables);
                    self.lyrics.push(LyricsB {
                        voice: None,
                        voice_id: voice.clone(),
                        syllables,
                        timed_from: None,
                    });
                }
                end
            }
            Music::PartCombine(a, b) => {
                let mut one = ctx.clone();
                one.voice = Some(self.fresh_voice());
                let mut two = ctx.clone();
                two.voice = Some(self.fresh_voice());
                if one.staff.is_none() {
                    let (s, _) = self.place(&mut one);
                    two.staff = Some(s);
                    ctx.staff = Some(s);
                }
                let e1 = self.walk(a, &mut one, t);
                let e2 = self.walk(b, &mut two, t);
                e1.max(e2)
            }
            // `\tag #'a \tag #'b x`: x tagged both.
            Music::Tagged { tags, body } => {
                let mut all = tags.clone();
                let mut body = body.as_ref();
                while let Music::Tagged { tags, body: inner } = body {
                    all.extend(tags.iter().cloned());
                    body = inner;
                }
                let dropped = ctx
                    .tag_filters
                    .iter()
                    .any(|(keep, filter)| all.iter().any(|t| filter.contains(t)) != *keep);
                if dropped { t } else { self.walk(body, ctx, t) }
            }
            Music::TagFilter { keep, tags, body } => {
                ctx.tag_filters.push((*keep, tags.clone()));
                let end = self.walk(body, ctx, t);
                ctx.tag_filters.pop();
                end
            }
            Music::Cmd(c, _) => {
                self.command(c, ctx, t);
                t
            }
            Music::Skipped { what, layout, .. } => {
                if *layout {
                    self.timeline.skip_layout(what);
                } else {
                    self.skip(what);
                }
                t
            }
        }
    }

    fn simultaneous(
        &mut self,
        parts: &[Music],
        split: bool,
        ctx: &mut Ctx,
        t: Fraction,
    ) -> Fraction {
        let mut end = t;
        let in_voice = ctx.voice.is_some();
        // Parts with notes after the first take voices of their own, named
        // by staff and place as LilyPond's are, the same each time; parts
        // with none (`\global`, a line of dynamics) share the voice in force.
        let mut noteful = 0;
        for (i, p) in parts.iter().enumerate() {
            let mut inner = ctx.clone();
            let own = opens_context(p);
            let k = noteful;
            if !own && has_notes(p) {
                noteful += 1;
            }
            if !own && i > 0 && inner.staff.is_none() && !leads_with_drum_staff(p) {
                // Music side by side with no staff: one staff for them all.
                let (s, _) = self.place(ctx);
                inner.staff = Some(s);
                inner.voice.clone_from(&ctx.voice);
            }
            if !own && has_notes(p) && (k > 0 || (split && !in_voice)) {
                inner.voice = inner.staff.map(|s| format!("s{s}.{}", k + 1));
            }
            let e = self.walk(p, &mut inner, t);
            if i == 0 && !own {
                ctx.staff = inner.staff;
                if !split || in_voice {
                    ctx.voice = inner.voice.clone();
                }
            }
            end = end.max(e);
        }
        end
    }

    #[allow(clippy::too_many_arguments)]
    fn context(
        &mut self,
        kind: &str,
        name: Option<&str>,
        new: bool,
        with: &[(String, V)],
        body: &Music,
        ctx: &mut Ctx,
        t: Fraction,
    ) -> Fraction {
        let mut inner = ctx.clone();
        match kind {
            "Staff"
            | "RhythmicStaff"
            | "DrumStaff"
            | "VaticanaStaff"
            | "MensuralStaff"
            | "PetrucciStaff"
            | "KievanStaff"
            | "GregorianTranscriptionStaff"
            | "StaffUp"
            | "StaffDown" => {
                let existing = (!new)
                    .then(|| {
                        name.and_then(|n| {
                            self.staves
                                .iter()
                                .position(|s| s.name.as_deref() == Some(n))
                        })
                    })
                    .flatten();
                // A staff made ahead for `\change Staff`, or a new one.
                let reserved = new
                    .then(|| {
                        let n = name?;
                        let i = self.reserved.iter().position(|(r, _)| r == n)?;
                        Some(self.reserved.remove(i).1)
                    })
                    .flatten();
                let staff = match existing.or(reserved) {
                    Some(s) => s,
                    None => self.new_staff(&mut inner, name.map(str::to_owned)),
                };
                inner.staff = Some(staff);
                inner.voice = None;
                match kind {
                    "DrumStaff" => self.staves[staff].percussion = true,
                    "RhythmicStaff" => {
                        self.staves[staff].percussion = true;
                        self.staves[staff].lines = Some(1);
                    }
                    _ => {}
                }
                let part = self.staves[staff].part;
                self.apply_with(part, with);
                let end = self.walk(body, &mut inner, t);
                // `\new DrumStaff s4 \music`: what follows goes on in it.
                if matches!(kind, "DrumStaff" | "RhythmicStaff") && ctx.staff.is_none() {
                    ctx.staff = inner.staff;
                    ctx.voice = inner.voice;
                }
                end
            }
            "Voice" | "CueVoice" | "DrumVoice" => {
                // `\context Voice = "one"` finds its voice in this staff.
                if let Some(n) = name
                    && !new
                    && let Some((_, staff, v)) = self
                        .voices
                        .iter()
                        .find(|(vn, s, _)| {
                            vn == n && (inner.staff.is_none() || inner.staff == Some(*s))
                        })
                        .cloned()
                {
                    inner.staff = Some(staff);
                    inner.voice = Some(v);
                    return self.walk(body, &mut inner, t);
                }
                if inner.staff.is_none() {
                    let s = self.new_staff(&mut inner, None);
                    inner.staff = Some(s);
                }
                let v = self.fresh_voice();
                if let (Some(n), Some(s)) = (name, inner.staff) {
                    self.voices.push((n.to_owned(), s, v.clone()));
                }
                inner.voice = Some(v);
                self.walk(body, &mut inner, t)
            }
            "NullVoice" => {
                self.skip("NullVoice");
                t
            }
            "PianoStaff" | "GrandStaff" if named_staves(body) < 2 => {
                let part = self.new_part(String::new());
                self.parts[part].piano = true;
                inner.piano = Some(part);
                inner.staff = None;
                inner.voice = None;
                self.apply_with(part, with);
                // Its named staves made first, so that music can change to
                // a staff written after it.
                let mut names = Vec::new();
                staff_names(body, &mut names);
                for n in names {
                    if !self.reserved.iter().any(|(r, _)| *r == n) {
                        let s = self.new_staff(&mut inner, Some(n.clone()));
                        self.reserved.push((n, s));
                    }
                }
                let end = self.walk(body, &mut inner, t);
                if self.parts[part].staves == 0 {
                    self.parts[part].staves = 1;
                }
                end
            }
            // A piano or grand staff of instruments each named is a group.
            "StaffGroup" | "ChoirStaff" | "InnerStaffGroup" | "InnerChoirStaff" | "GrandStaff"
            | "PianoStaff" => {
                let first = self.parts.len();
                inner.group_depth += 1;
                inner.piano = None;
                inner.staff = None;
                inner.voice = None;
                let end = self.walk(body, &mut inner, t);
                let last = self.parts.len();
                if last > first + 1 {
                    let level = if ctx.group_depth == 0 {
                        GroupLevel::Group
                    } else {
                        GroupLevel::Subgroup
                    };
                    if ctx.group_depth <= 1 {
                        self.groups.push((level, first, last));
                    } else {
                        self.skip("staff group nested in a subgroup");
                    }
                }
                end
            }
            "Score" | "Bottom" | "Global" | "Timing" => self.walk(body, &mut inner, t),
            "Lyrics" => {
                let before = self.lyrics.len();
                self.walk(body, &mut inner, t);
                let associated = with
                    .iter()
                    .find_map(|(k, v)| (k == "associatedVoice").then(|| v.text()).flatten());
                for l in &mut self.lyrics[before..] {
                    if l.voice.is_none()
                        && let Some(a) = &associated
                    {
                        l.voice = Some(a.clone());
                        l.timed_from = None;
                    }
                }
                t
            }
            "Dynamics" => {
                inner.dynamics = true;
                inner.voice = None;
                // Dynamics between a piano's staves belong to the staff above.
                inner.staff = self.staves.len().checked_sub(1);
                self.walk(body, &mut inner, t)
            }
            "Devnull" => t,
            other => {
                self.skip(format!("\\new {other}"));
                t
            }
        }
    }

    fn apply_with(&mut self, part: usize, with: &[(String, V)]) {
        for (k, v) in with {
            self.property(part, k, v);
        }
    }

    fn property(&mut self, part: usize, property: &str, value: &V) {
        match property {
            "instrumentName" | "instrument" => {
                if let Some(t) = value.text() {
                    self.parts[part].name = t;
                }
            }
            "shortInstrumentName" | "instr" => {
                if let Some(t) = value.text() {
                    self.parts[part].abbreviation = Some(t);
                }
            }
            _ => {}
        }
    }

    fn repeat(
        &mut self,
        kind: &str,
        count: u32,
        body: &Music,
        alternatives: &[Music],
        ctx: &mut Ctx,
        t: Fraction,
    ) -> Fraction {
        match kind {
            "volta" => {
                self.form.push((t, Form::RepeatStart));
                let mut t = self.walk(body, ctx, t);
                if alternatives.is_empty() {
                    self.form.push((t, Form::RepeatEnd(count.max(2))));
                    return t;
                }
                let n = alternatives.len() as u32;
                let first_covers = count.saturating_sub(n) + 1;
                let mut number = 1;
                for (i, alt) in alternatives.iter().enumerate() {
                    let numbers: Vec<u32> = if i == 0 {
                        (1..=first_covers.max(1)).collect()
                    } else {
                        vec![number]
                    };
                    number = numbers.last().copied().unwrap_or(number) + 1;
                    self.form.push((t, Form::EndingStart(numbers)));
                    t = self.walk(alt, ctx, t);
                    if i + 1 < alternatives.len() {
                        self.form.push((t, Form::RepeatEnd(2)));
                    }
                    self.form.push((t, Form::EndingEnd));
                }
                t
            }
            "tremolo" => self.tremolo(count, body, ctx, t),
            _ => {
                if kind != "unfold" {
                    self.skip(format!("\\repeat {kind}, written out"));
                }
                // Each pass reads the written music again: `\relative`
                // resolves from where it stood there, not from the last pass.
                let n = alternatives.len();
                let passes = (count.max(1) as usize).max(n);
                let before = self.rel.clone();
                let mut after_body = None;
                let mut alt_starts: Vec<Option<Vec<Rel>>> = vec![None; n];
                let mut written_end = None;
                let mut t = t;
                for i in 0..passes {
                    self.rel = before.clone();
                    t = self.walk(body, ctx, t);
                    let body_end = after_body.get_or_insert_with(|| self.rel.clone()).clone();
                    if n > 0 {
                        let a = i.saturating_sub(passes - n);
                        let start = alt_starts[a].get_or_insert_with(|| match a {
                            0 => body_end.clone(),
                            _ => written_end.clone().unwrap_or_else(|| body_end.clone()),
                        });
                        self.rel = start.clone();
                        t = self.walk(&alternatives[a], ctx, t);
                        written_end = Some(self.rel.clone());
                    }
                }
                self.rel = written_end.or(after_body).unwrap_or(before);
                t
            }
        }
    }

    /// `\repeat tremolo`: one note repeated, or two alternating.
    fn tremolo(&mut self, count: u32, body: &Music, ctx: &mut Ctx, t: Fraction) -> Fraction {
        let mut leaves = Vec::new();
        events_of(body, &mut leaves);
        let factor = Fraction::from_integer(i64::from(count));
        match leaves.as_slice() {
            [one] => {
                let mut e = (*one).clone();
                let strokes = (one.dur.log - 2).max(0);
                e.dur = dur_of(one.dur.length() * factor);
                e.post.push(Post::Tremolo(Some(1 << (strokes + 2).min(30))));
                self.event(&e, ctx, t)
            }
            // Two notes alternating, as MusicXML holds them: each written
            // the pair's whole length, in a 2:1 tuplet.
            [a, b] => {
                let first = self.evs.len();
                let mut inner = ctx.clone();
                inner.tuplets.push((2, 1));
                let level = inner.tuplets.len() as u8;
                let mut t2 = t;
                let strokes = (a.dur.log - 2).max(1) as u32;
                let two = Fraction::from_integer(2);
                for e in [a, b] {
                    let mut e = (*e).clone();
                    e.dur = dur_of(e.dur.length() * factor * two);
                    t2 = self.event(&e, &mut inner, t2);
                }
                ctx.staff = inner.staff;
                ctx.voice = inner.voice;
                let mut tops = self.evs[first..]
                    .iter_mut()
                    .filter(|e| !e.note.chord && e.note.grace.is_none())
                    .collect::<Vec<_>>();
                if let [x, y] = &mut tops[..] {
                    x.note.tremolo = Some(("start".into(), strokes));
                    y.note.tremolo = Some(("stop".into(), strokes));
                    x.note.tuplet_starts.push((level, Some((2, 1))));
                    y.note.tuplet_stops += 1;
                }
                t2
            }
            _ => {
                self.skip("\\repeat tremolo of more than two notes, written out");
                let before = self.rel.clone();
                let mut t = t;
                for _ in 0..count {
                    self.rel = before.clone();
                    t = self.walk(body, ctx, t);
                }
                t
            }
        }
    }

    fn tuplet(
        &mut self,
        actual: u32,
        normal: u32,
        group: Option<Fraction>,
        body: &Music,
        ctx: &mut Ctx,
        t: Fraction,
    ) -> Fraction {
        if ctx.grace.is_some() {
            self.skip("tuplet of grace notes, read without its bracket");
            let mut inner = ctx.clone();
            inner.scale = Some(
                inner.scale.unwrap_or(Fraction::ONE)
                    * Fraction::new(i64::from(normal), i64::from(actual)),
            );
            return self.walk(body, &mut inner, t);
        }
        let mut inner = ctx.clone();
        inner.tuplets.push((actual, normal));
        let level = inner.tuplets.len() as u8;
        let first = self.evs.len();
        let end = self.walk(body, &mut inner, t);
        ctx.staff = inner.staff;
        ctx.voice = inner.voice.clone();
        // Brackets: one, or one per `group` of time.
        let tops: Vec<usize> = (first..self.evs.len())
            .filter(|i| !self.evs[*i].note.chord && self.evs[*i].note.grace.is_none())
            .collect();
        if tops.is_empty() {
            return end;
        }
        // With no group given, notes all of one value are bracketed `actual`
        // at a time, as a bracket cannot cross a barline.
        let group = group.or(ctx.tuplet_span).or_else(|| {
            let length = self.evs[tops[0]].note.length;
            let even = tops.iter().all(|&i| self.evs[i].note.length == length);
            (even && tops.len() > actual as usize)
                .then(|| length * Fraction::from_integer(i64::from(actual)))
        });
        let mut runs: Vec<Vec<usize>> = Vec::new();
        let mut current_group = None;
        for i in tops {
            let k = group
                .filter(|g| !g.is_zero())
                .map(|g| {
                    let off = (self.evs[i].note.pos - t) / g;
                    off.numer() / off.denom()
                })
                .unwrap_or(0);
            if current_group != Some(k) {
                runs.push(Vec::new());
                current_group = Some(k);
            }
            runs.last_mut().expect("a run").push(i);
        }
        for run in runs {
            let (Some(&a), Some(&b)) = (run.first(), run.last()) else {
                continue;
            };
            self.evs[a]
                .note
                .tuplet_starts
                .push((level, Some((actual, normal))));
            self.evs[b].note.tuplet_stops += 1;
        }
        end
    }

    // ---- commands ----

    fn command(&mut self, c: &Cmd, ctx: &mut Ctx, t: Fraction) {
        match c {
            Cmd::Key { tonic, mode } => {
                let base = [0, 2, 4, -1, 1, 3, 5][tonic.step as usize] + 7 * tonic.alter;
                let (shift, m) = match mode.as_str() {
                    "major" | "ionian" => (0, "major"),
                    "minor" | "aeolian" => (-3, "minor"),
                    "dorian" => (-2, "major"),
                    "phrygian" => (-4, "major"),
                    "lydian" => (1, "major"),
                    "mixolydian" => (-1, "major"),
                    "locrian" => (-5, "major"),
                    _ => (0, "major"),
                };
                if !matches!(mode.as_str(), "major" | "minor" | "ionian" | "aeolian") {
                    self.skip(format!("\\{mode} mode, read as its key signature"));
                }
                let fifths = base + shift;
                if !self.keys.iter().any(|(at, ..)| *at == t) {
                    self.keys.push((t, fifths, m.to_owned()));
                }
            }
            Cmd::Time { count, unit } => {
                if *count == 0 || *unit == 0 || !unit.is_power_of_two() {
                    self.skip("\\time");
                } else if !self.times.iter().any(|(at, ..)| *at == t) {
                    self.times.push((t, *count, *unit));
                }
            }
            Cmd::Partial(d) => {
                let len = d.length();
                if !self.partials.iter().any(|(at, _)| *at == t) {
                    self.partials.push((t, len));
                }
            }
            Cmd::Clef(name) if name == "percussion" => {
                let (staff, _) = self.place(ctx);
                let s = &self.staves[staff];
                let begun = self
                    .evs
                    .iter()
                    .any(|e| e.part == s.part && e.note.staff == s.number);
                if begun {
                    self.skip("percussion clef after the start");
                } else {
                    self.staves[staff].percussion = true;
                }
            }
            Cmd::Clef(name) => {
                let (clef, note) = clef_of(name);
                if let Some(n) = note {
                    self.skip(n);
                }
                if let Some(clef) = clef {
                    let (staff, _) = self.place(ctx);
                    let order = self.next_order();
                    self.staves[staff].clef_set |= t.is_zero();
                    self.clefs.push((t, staff, clef, order));
                }
            }
            Cmd::Bar(b) => {
                if !self.bars.iter().any(|(at, s)| *at == t && s == b) {
                    self.bars.push((t, b.clone()));
                }
            }
            Cmd::Tempo { text, unit, bpm } => {
                // A tempo is the score's: written in each part, it is one.
                if self.tempos.contains(&(t, c.clone())) {
                    return;
                }
                self.tempos.push((t, c.clone()));
                let mut types = Vec::new();
                if let Some(text) = text.as_ref().filter(|t| !t.is_empty()) {
                    types.push(DirType::Words(text.clone()));
                }
                if let (Some(u), Some(b)) = (unit, bpm) {
                    types.push(DirType::Metronome(false, value_of(u.log), u.dots, Some(*b)));
                }
                if !types.is_empty() {
                    self.direction(ctx, t, types, Some(Placement::Above));
                }
            }
            Cmd::Mark(_) | Cmd::MarkNumber(_) => {
                let text = match c {
                    Cmd::Mark(Some(text)) => text.clone(),
                    Cmd::MarkNumber(n) => {
                        self.default_marks.push((self.dvs.len(), Some(*n)));
                        String::new()
                    }
                    _ => {
                        self.default_marks.push((self.dvs.len(), None));
                        String::new()
                    }
                };
                self.direction(
                    ctx,
                    t,
                    vec![DirType::Rehearsal(text)],
                    Some(Placement::Above),
                );
            }
            Cmd::Transposition(p) => {
                let (staff, _) = self.place(ctx);
                let part = self.staves[staff].part;
                let steps = p.steps() - C1.steps();
                let semis = p.semitones() - C1.semitones();
                if self.parts[part].has_notes {
                    self.skip("\\transposition after the first note");
                } else if (steps, semis) == (0, 0) {
                    self.parts[part].transpose = None;
                } else {
                    self.parts[part].transpose = Interval::from_steps(steps, semis);
                }
            }
            Cmd::ChangeStaff(name) => {
                let current = ctx.staff.map(|s| self.staves[s].part);
                match self
                    .staves
                    .iter()
                    .position(|s| s.name.as_deref() == Some(name.as_str()))
                {
                    Some(s) if current.is_none() || current == Some(self.staves[s].part) => {
                        ctx.staff = Some(s);
                    }
                    _ => self.skip(format!("\\change Staff = \"{name}\"")),
                }
            }
            Cmd::Set {
                context,
                property,
                value,
            } => match property.as_str() {
                "instrumentName" | "shortInstrumentName" | "instrument" | "instr" => {
                    let (staff, _) = self.place(ctx);
                    let part = self.staves[staff].part;
                    self.property(part, property, value);
                }
                // The next barline this far on.
                "measurePosition" => {
                    if let V::Scheme(s) = value
                        && let Some(f) = moment(s)
                        && f < Fraction::ZERO
                    {
                        self.resets.push((t, Fraction::ZERO - f));
                    }
                }
                "tupletSpannerDuration" => {
                    ctx.tuplet_span = match value {
                        V::Scheme(s) => moment(s).filter(|f| *f > Fraction::ZERO),
                        _ => None,
                    };
                }
                "markFormatter" => {
                    if let V::Scheme(s) = value {
                        self.mark_alphabet = s.contains("alphabet");
                    }
                }
                "currentBarNumber" => self.skip("bar numbers set by \\set Score.currentBarNumber"),
                _ => {
                    let _ = context;
                    self.timeline.skip_layout(&format!("\\set {property}"));
                }
            },
            Cmd::Ottava(n) => {
                let ty = match n {
                    0 => "stop",
                    n if *n > 0 => "down",
                    _ => "up",
                };
                let size = if n.abs() >= 2 { 15 } else { 8 };
                self.direction(ctx, t, vec![DirType::Octave(ty.into(), size, 1)], None);
            }
            Cmd::CadenzaOn => self.cadenza_from = Some(t),
            Cmd::CadenzaOff => {
                if let Some(from) = self.cadenza_from.take()
                    && t > from
                {
                    self.cadenza.push((from, t));
                }
            }
            Cmd::Voice(_) => {}
        }
    }

    fn direction(
        &mut self,
        ctx: &mut Ctx,
        t: Fraction,
        types: Vec<DirType>,
        place: Option<Placement>,
    ) {
        let (staff, (part, voice)) = self.place(ctx);
        let order = self.next_order();
        let dynamics = ctx.dynamics;
        self.dvs.push(Dv {
            dir: DirIn {
                pos: t,
                staff: self.staves[staff].number,
                voice: (!dynamics).then_some(voice),
                placement: place.or(dynamics.then_some(Placement::Below)),
                types,
                order,
                ..DirIn::default()
            },
            part,
        });
    }

    // ---- events ----

    fn event(&mut self, e: &Event, ctx: &mut Ctx, t: Fraction) -> Fraction {
        let tuplet = ctx.tuplets.iter().fold(Fraction::ONE, |f, (a, n)| {
            f * Fraction::new(i64::from(*n), i64::from(*a))
        });
        let scale = ctx.scale.unwrap_or(Fraction::ONE);
        let length = e.dur.length() * tuplet * scale;
        if e.dur.factor.is_zero() {
            // Post-events with no note: on the voice's last note.
            self.orphan_posts(&e.post, ctx, t);
            return t;
        }
        if ctx.dynamics {
            self.dynamics_posts(&e.post, ctx, t);
            return t + length;
        }
        if matches!(e.kind, EventKind::Skip) {
            // A spacer's dynamics and text are directions at its moment.
            self.orphan_posts(&e.post, ctx, t);
            return t + if ctx.grace.is_some() {
                Fraction::ZERO
            } else {
                length
            };
        }
        let grace = ctx.grace;
        let advance = if grace.is_some() {
            Fraction::ZERO
        } else {
            length
        };
        let (staff, voice) = self.place(ctx);
        let part = voice.0;
        let value = if e.dur.factor == Fraction::ONE && scale == Fraction::ONE {
            value_of(e.dur.log)
        } else {
            None
        };
        let time_mod = {
            let (a, n) = ctx
                .tuplets
                .iter()
                .fold((1u32, 1u32), |(a, n), (x, y)| (a * x, n * y));
            (a != n).then_some((a, n))
        };
        let base = NoteIn {
            pos: t,
            length: if grace.is_some() {
                Fraction::ZERO
            } else {
                length
            },
            staff: self.staves[staff].number,
            voice: voice.1.clone(),
            grace,
            value: if grace.is_some() {
                value.or(Some(Value::Eighth))
            } else {
                value
            },
            dots: if value.is_some() { e.dur.dots } else { 0 },
            time_mod,
            ..NoteIn::default()
        };
        let pitches: Vec<ChordNote> = match &e.kind {
            EventKind::Note {
                pitch,
                forced,
                check,
            } => vec![(*pitch, *forced, *check, Vec::new())],
            EventKind::Chord(notes) => notes.clone(),
            _ => Vec::new(),
        };
        let first = self.evs.len();
        match &e.kind {
            EventKind::Skip => return t + advance,
            EventKind::Rest => {
                self.push(base.clone(), part);
            }
            EventKind::BarRest => {
                let mut n = base.clone();
                n.measure_rest = true;
                n.value = None;
                n.dots = 0;
                self.push(n, part);
            }
            EventKind::Drums(sounds) => {
                for (i, sound) in sounds.iter().enumerate() {
                    let mut n = base.clone();
                    n.chord = i > 0;
                    n.hit = Some(HitIn {
                        sound: Some(*sound),
                        ..HitIn::default()
                    });
                    self.push(n, part);
                }
                self.parts[part].has_notes = true;
            }
            EventKind::Note { .. } | EventKind::Chord(_) => {
                let resolved = self.resolve(&pitches, ctx);
                for (i, (pitch, own)) in resolved.into_iter().enumerate() {
                    let mut n = base.clone();
                    n.chord = i > 0;
                    n.pitch = pitch;
                    let idx = self.push(n, part);
                    self.apply_posts(idx, &own, &voice, t, ctx, true);
                }
                self.parts[part].has_notes = true;
            }
        }
        if first < self.evs.len() {
            let key = voice.clone();
            if let Some(g) = self.gliss.remove(&key) {
                let _ = g;
                for i in first..self.evs.len() {
                    if !self.evs[i].note.chord {
                        self.evs[i].note.gliss = Some(false);
                    }
                }
            }
            self.melisma_of(first, &key);
            self.apply_posts(first, &e.post, &voice, t, ctx, false);
            if grace.is_none() {
                self.last.insert(key, first);
                self.last_any = Some(first);
            }
        }
        t + advance
    }

    fn push(&mut self, mut note: NoteIn, part: usize) -> usize {
        note.order = self.next_order();
        self.evs.push(Ev {
            note,
            part,
            melisma: false,
        });
        self.evs.len() - 1
    }

    /// Notes take no syllable while a slur, tie or `\melisma` holds them.
    fn melisma_of(&mut self, i: usize, key: &VoiceId) {
        let held = self.slurs.get(key).copied().unwrap_or(0) > 0
            || self.melisma.get(key).copied().unwrap_or(false)
            || self
                .last
                .get(key)
                .is_some_and(|&l| self.evs[l].note.tie_start);
        self.evs[i].melisma = held;
    }

    /// Pitches made absolute: `\relative`, `\fixed`, octave checks and
    /// `\transpose` applied; each with what was written inside its chord.
    fn resolve(&mut self, notes: &[ChordNote], ctx: &Ctx) -> Vec<(Option<Pitch>, Vec<Post>)> {
        let mut out = Vec::new();
        let mut chord_first = None;
        for (p, forced, check, own) in notes {
            let mut p = *p;
            match self.rel.last().copied() {
                Some(Rel::Relative(prev)) => {
                    let marks = p.octave;
                    p.octave = 0;
                    let mut best = p;
                    best.octave = prev.octave;
                    let diff = best.steps() - prev.steps();
                    if diff > 3 {
                        best.octave -= 1;
                    } else if diff < -3 {
                        best.octave += 1;
                    }
                    p.octave = best.octave + marks;
                    // `c'=''`: the octave the note must be in.
                    if let Some(c) = check
                        && p.octave != *c
                    {
                        self.skip("octave check failed, corrected");
                        p.octave = *c;
                    }
                    if let Some(Rel::Relative(r)) = self.rel.last_mut() {
                        *r = p;
                    }
                    if chord_first.is_none() {
                        chord_first = Some(p);
                    }
                }
                Some(Rel::Fixed(o)) => p.octave += o,
                _ => {}
            }
            for (from, to) in ctx.transposes.iter().rev() {
                p = p.transposed(*from, *to);
            }
            if p.quarter {
                self.skip("quarter tone, read as the nearest semitone");
            }
            out.push((breve_pitch(p, *forced), own.clone()));
            if breve_pitch(p, *forced).is_none() {
                self.skip("pitch out of range");
            }
        }
        if let (Some(first), Some(Rel::Relative(r))) = (chord_first, self.rel.last_mut()) {
            *r = first;
        }
        out
    }

    fn apply_posts(
        &mut self,
        i: usize,
        posts: &[Post],
        voice: &VoiceId,
        t: Fraction,
        ctx: &mut Ctx,
        own: bool,
    ) {
        for p in posts {
            match p {
                Post::Tie => {
                    if own {
                        self.evs[i].note.tie_start = true;
                    } else {
                        let mut j = i;
                        while j < self.evs.len() && (j == i || self.evs[j].note.chord) {
                            self.evs[j].note.tie_start = true;
                            j += 1;
                        }
                    }
                }
                Post::Slur {
                    start,
                    phrasing,
                    place,
                } => {
                    let number = if *phrasing { 2 } else { 1 };
                    self.evs[i].note.slurs.push((
                        *start,
                        number,
                        if *start { *place } else { None },
                    ));
                    // Slurs hold a melisma; phrasing slurs do not.
                    if !*phrasing {
                        let open = self.slurs.entry(voice.clone()).or_insert(0);
                        if *start {
                            *open += 1;
                        } else {
                            *open = open.saturating_sub(1);
                        }
                    }
                }
                Post::Dynamic(name, place) => {
                    let mut types = Vec::new();
                    if self.wedges.remove(voice).is_some() {
                        types.push(DirType::Wedge("stop".into(), 1));
                    }
                    types.push(DirType::Dynamics(vec![name.clone()]));
                    self.direction(ctx, t, types, *place);
                }
                Post::Hairpin(h, place) => {
                    let mut types = Vec::new();
                    if self.wedges.remove(voice).is_some() {
                        types.push(DirType::Wedge("stop".into(), 1));
                    }
                    match h {
                        Hairpin::Cresc | Hairpin::Dim => {
                            let ty = if *h == Hairpin::Cresc {
                                "crescendo"
                            } else {
                                "diminuendo"
                            };
                            types.push(DirType::Wedge(ty.into(), 1));
                            self.wedges.insert(voice.clone(), true);
                        }
                        Hairpin::End => {}
                    }
                    if !types.is_empty() {
                        self.direction(ctx, t, types, *place);
                    }
                }
                Post::Mark(name, _) => match mark_of(name) {
                    Some(marks) => self.evs[i].note.marks.extend(marks),
                    None => self.skip(format!("\\{name}")),
                },
                Post::Text(text, place) => {
                    if !text.is_empty() {
                        self.direction(
                            ctx,
                            t,
                            vec![DirType::Words(text.clone())],
                            Some(place.unwrap_or(Placement::Above)),
                        );
                    }
                }
                Post::Tremolo(n) => {
                    let log = self.evs[i]
                        .note
                        .value
                        .map_or(2, |v| v.denominator().trailing_zeros() as i32);
                    let target = n.map_or(32, |n| n.max(1)) as i32;
                    let strokes = (target.trailing_zeros() as i32) - 2 - (log - 2).max(0);
                    if strokes > 0 {
                        let mut j = i;
                        while j < self.evs.len() && (j == i || self.evs[j].note.chord) {
                            self.evs[j].note.tremolo = Some(("single".into(), strokes as u32));
                            j += 1;
                        }
                    }
                }
                Post::Glissando => {
                    self.evs[i].note.gliss = Some(true);
                    self.gliss.insert(voice.clone(), i);
                }
                Post::TrillSpan(start) => {
                    self.evs[i].note.wavy.push((*start, 1));
                    if *start && !self.evs[i].note.marks.contains(&Mark::Tr) {
                        self.evs[i].note.marks.push(Mark::Tr);
                    }
                }
                Post::Pedal(down) => {
                    let ty = if *down { "start" } else { "stop" };
                    self.direction(ctx, t, vec![DirType::Pedal(ty.into(), 1)], None);
                }
                Post::Breathe => self.evs[i].note.after.push(Marker::Breath),
                Post::Melisma(on) => {
                    self.melisma.insert(voice.clone(), *on);
                }
                Post::Layout(what) => self.timeline.skip_layout(what),
                Post::Skipped(what) => self.skip(what),
            }
        }
    }

    /// What follows a moment of no length (`s1*0^"dolce"`): dynamics, text
    /// and pedals at that moment, the rest on the voice's last note.
    fn orphan_posts(&mut self, posts: &[Post], ctx: &mut Ctx, t: Fraction) {
        if posts.is_empty() {
            return;
        }
        if ctx.dynamics {
            self.dynamics_posts(posts, ctx, t);
            return;
        }
        let (_, voice) = self.place(ctx);
        let (at_time, on_note): (Vec<Post>, Vec<Post>) = posts.iter().cloned().partition(|p| {
            matches!(
                p,
                Post::Dynamic(..) | Post::Hairpin(..) | Post::Text(..) | Post::Pedal(_)
            )
        });
        // These posts make directions and touch no note: the index is unused.
        self.apply_posts(0, &at_time, &voice, t, ctx, false);
        if let Some(i) = self.last.get(&voice).copied().or(self.last_any) {
            let at = self.evs[i].note.pos;
            let voice = (self.evs[i].part, self.evs[i].note.voice.clone());
            self.apply_posts(i, &on_note, &voice, at, ctx, false);
        }
    }

    /// Dynamics, hairpins and text from a `Dynamics` context or a spacer.
    fn dynamics_posts(&mut self, posts: &[Post], ctx: &mut Ctx, t: Fraction) {
        let key = (usize::MAX, "dynamics".to_owned());
        for p in posts {
            match p {
                Post::Dynamic(name, place) => {
                    let mut types = Vec::new();
                    if self.wedges.remove(&key).is_some() {
                        types.push(DirType::Wedge("stop".into(), 1));
                    }
                    types.push(DirType::Dynamics(vec![name.clone()]));
                    self.direction(ctx, t, types, *place);
                }
                Post::Hairpin(h, place) => {
                    let mut types = Vec::new();
                    if self.wedges.remove(&key).is_some() {
                        types.push(DirType::Wedge("stop".into(), 1));
                    }
                    if *h != Hairpin::End {
                        let ty = if *h == Hairpin::Cresc {
                            "crescendo"
                        } else {
                            "diminuendo"
                        };
                        types.push(DirType::Wedge(ty.into(), 1));
                        self.wedges.insert(key.clone(), true);
                    }
                    if !types.is_empty() {
                        self.direction(ctx, t, types, *place);
                    }
                }
                Post::Text(text, place) => {
                    self.direction(ctx, t, vec![DirType::Words(text.clone())], *place);
                }
                Post::Pedal(down) => {
                    let ty = if *down { "start" } else { "stop" };
                    self.direction(ctx, t, vec![DirType::Pedal(ty.into(), 1)], None);
                }
                Post::Layout(w) => self.timeline.skip_layout(w),
                _ => {}
            }
        }
    }

    // ---- finishing ----

    /// Lyrics given to their voices' notes.
    fn place_lyrics(&mut self) {
        let mut verses: HashMap<VoiceId, u32> = HashMap::new();
        let lyrics = std::mem::take(&mut self.lyrics);
        for l in lyrics {
            let voice = match (&l.voice_id, &l.voice) {
                (Some(v), _) => Some(v.clone()),
                (None, Some(name)) => self
                    .voices
                    .iter()
                    .find(|(n, ..)| n == name)
                    .map(|(_, s, v)| (self.staves[*s].part, v.clone())),
                _ => None,
            };
            let Some(voice) = voice else {
                match &l.voice {
                    Some(name) => {
                        self.skip(format!("lyrics for voice \"{name}\", which is not found"))
                    }
                    None => {
                        if l.syllables
                            .iter()
                            .any(|s| matches!(s, Syllable::Word { .. }))
                        {
                            self.skip("lyrics with no voice to follow");
                        }
                    }
                }
                continue;
            };
            let verse = verses.entry(voice.clone()).or_insert(0);
            *verse += 1;
            let key = verse.to_string();
            let mut notes: Vec<usize> = (0..self.evs.len())
                .filter(|&i| {
                    let e = &self.evs[i];
                    e.part == voice.0
                        && e.note.voice == voice.1
                        && !e.note.chord
                        && e.note.grace.is_none()
                        && e.note.pitch.is_some()
                })
                .collect();
            notes.sort_by_key(|&i| (self.evs[i].note.pos, self.evs[i].note.order));
            if let Some(from) = l.timed_from {
                self.timed_lyrics(&l.syllables, &notes, from, &key);
                continue;
            }
            let free: Vec<usize> = notes
                .into_iter()
                .filter(|&i| !self.evs[i].melisma)
                .collect();
            let mut free = free.into_iter();
            let mut last: Option<usize> = None;
            for s in &l.syllables {
                match s {
                    Syllable::Word { text, .. } => match free.next() {
                        Some(i) => {
                            self.evs[i].note.lyrics.push((
                                key.clone(),
                                false,
                                text.replace('~', " "),
                                false,
                            ));
                            last = Some(i);
                        }
                        None => {
                            self.timeline
                                .skip("syllable with no note left to sing it", None, None);
                            break;
                        }
                    },
                    Syllable::Skip(_) => {
                        free.next();
                    }
                    Syllable::Hyphen => {
                        if let Some(i) = last
                            && let Some(l) = self.evs[i].note.lyrics.last_mut()
                        {
                            l.1 = true;
                        }
                    }
                    Syllable::Extender => {
                        if let Some(i) = last
                            && let Some(l) = self.evs[i].note.lyrics.last_mut()
                        {
                            l.3 = true;
                        }
                    }
                }
            }
        }
    }

    fn timed_lyrics(&mut self, syllables: &[Syllable], notes: &[usize], from: Fraction, key: &str) {
        let mut t = from;
        let mut dur = Fraction::new(1, 4);
        let mut last: Option<usize> = None;
        for s in syllables {
            match s {
                Syllable::Word { text, dur: d } => {
                    if let Some(d) = d {
                        dur = d.length();
                    }
                    if let Some(&i) = notes.iter().find(|&&i| self.evs[i].note.pos == t) {
                        self.evs[i]
                            .note
                            .lyrics
                            .push((key.to_owned(), false, text.clone(), false));
                        last = Some(i);
                    }
                    t = t + dur;
                }
                Syllable::Skip(d) => {
                    if let Some(d) = d {
                        dur = d.length();
                    }
                    t = t + dur;
                }
                Syllable::Hyphen => {
                    if let Some(i) = last
                        && let Some(l) = self.evs[i].note.lyrics.last_mut()
                    {
                        l.1 = true;
                    }
                }
                Syllable::Extender => {
                    if let Some(i) = last
                        && let Some(l) = self.evs[i].note.lyrics.last_mut()
                    {
                        l.3 = true;
                    }
                }
            }
        }
    }

    /// Ties stopped on the notes they reach.
    fn tie_stops(&mut self) {
        let mut by_voice: HashMap<VoiceId, Vec<usize>> = HashMap::new();
        for (i, e) in self.evs.iter().enumerate() {
            if e.note.grace.is_none() && e.note.pitch.is_some() {
                by_voice
                    .entry((e.part, e.note.voice.clone()))
                    .or_default()
                    .push(i);
            }
        }
        for (_, idx) in by_voice {
            for &i in &idx {
                if !self.evs[i].note.tie_start {
                    continue;
                }
                let end = self.evs[i].note.pos + self.evs[i].note.length;
                let pitch = self.evs[i].note.pitch.map(Pitch::semitone);
                let to = idx.iter().copied().find(|&j| {
                    self.evs[j].note.pos == end
                        && self.evs[j].note.pitch.map(Pitch::semitone) == pitch
                });
                match to {
                    Some(j) => self.evs[j].note.tie_stop = true,
                    None => {
                        self.evs[i].note.tie_start = false;
                        self.skip("tie to no note of the same pitch");
                    }
                }
            }
        }
    }

    /// The bars: their starts, ends, and whether each is a pickup or the
    /// rest of a bar a repeat or ending divided.
    fn grid(&mut self, end: Fraction) -> Vec<(Fraction, Fraction, bool)> {
        self.times.sort_by_key(|t| t.0);
        let times = self.times.clone();
        let meter_at = |at: Fraction| -> Fraction {
            times
                .iter()
                .rev()
                .find(|(m, ..)| *m <= at)
                .map_or(Fraction::ONE, |(_, c, u)| {
                    Fraction::new(i64::from(*c), i64::from(*u))
                })
        };
        let fresh: Vec<Fraction> = self
            .times
            .iter()
            .map(|(m, ..)| *m)
            .chain(self.movements.iter().map(|(m, _)| *m))
            .collect();
        let mut cuts: Vec<Fraction> = self
            .form
            .iter()
            .map(|(m, _)| *m)
            .chain(
                self.bars
                    .iter()
                    .filter(|(m, _)| self.cadenza.iter().any(|(a, b)| a < m && m < b))
                    .map(|(m, _)| *m),
            )
            .chain(fresh.iter().copied())
            .collect();
        cuts.sort();
        cuts.dedup();
        // Cadenzas written in several parts are one.
        self.cadenza.sort();
        let mut merged: Vec<(Fraction, Fraction)> = Vec::new();
        for (a, b) in std::mem::take(&mut self.cadenza) {
            match merged.last_mut() {
                Some(last) if a <= last.1 => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        self.cadenza = merged;
        let mut out = Vec::new();
        let mut start = Fraction::ZERO;
        let mut carry: Option<Fraction> = None;
        while start < end && out.len() < 100_000 {
            let pickup = self
                .partials
                .iter()
                .find(|(m, _)| *m == start)
                .map(|(_, l)| *l);
            let (mut stop, implicit) = match (carry.take(), pickup) {
                (_, Some(p)) => (start + p, true),
                (Some(c), None) if !fresh.contains(&start) => (c, true),
                _ => (start + meter_at(start), false),
            };
            if let Some((at, left)) = self
                .resets
                .iter()
                .find(|(at, _)| *at >= start && *at < stop)
            {
                stop = *at + *left;
            }
            for (a, b) in &self.cadenza {
                if *a >= start && *a < stop {
                    stop = stop + (*b - *a);
                }
            }
            if let Some(c) = cuts.iter().find(|c| **c > start && **c < stop) {
                carry = Some(stop);
                stop = *c;
            }
            // The last bar ends with the music: short, if it began with a
            // pickup.
            let stop = stop.min(end);
            out.push((start, stop, implicit));
            start = stop;
        }
        out
    }

    /// The timeline: each part's measures with its notes and directions.
    pub(crate) fn finish(
        mut self,
        end: Fraction,
        title: Option<String>,
        composer: Option<String>,
        instruments: &[String],
    ) -> Timeline {
        self.tie_stops();
        self.place_lyrics();
        for (voice, _) in std::mem::take(&mut self.wedges) {
            if voice.0 != usize::MAX {
                self.skip("hairpin that is never ended");
            }
        }
        let grid = self.grid(end);
        let movements = self.movements.len() > 1;
        let mut numbers = Vec::new();
        let mut movement = 0;
        let mut n = 0;
        for (start, stop, implicit) in &grid {
            if let Some(m) = self.movements.iter().position(|(at, _)| at == start)
                && m + 1 > movement
            {
                movement = m + 1;
                n = 0;
            }
            if !(*implicit && n == 0) {
                n += 1;
            }
            let _ = stop;
            numbers.push(if movements {
                format!("{movement}.{n}")
            } else {
                n.to_string()
            });
        }
        // Parts no staff names: by the instruments the file lists, if one
        // each, or a piano staff as the piano.
        let unnamed: Vec<usize> = (0..self.parts.len())
            .filter(|&i| self.parts[i].name.is_empty())
            .collect();
        if unnamed.len() == instruments.len() || (self.parts.len() == 1 && !instruments.is_empty())
        {
            for (&i, name) in unnamed.iter().zip(instruments) {
                self.parts[i].name = name.clone();
            }
        } else {
            for &i in &unnamed {
                if self.parts[i].piano {
                    self.parts[i].name = "Piano".into();
                }
            }
        }
        let mut parts: Vec<PartIn> = self
            .parts
            .iter()
            .enumerate()
            .map(|(i, p)| PartIn {
                id: format!("P{}", i + 1),
                name: p.name.clone(),
                abbreviation: p.abbreviation.clone(),
                program: None,
                staves: p.staves.max(1),
                transpose: p.transpose,
                measures: Vec::new(),
                sounds: Vec::new(),
            })
            .collect();
        // Staves with no clef at the start are treble, as LilyPond takes them.
        for (s, staff) in self.staves.iter().enumerate() {
            if !staff.clef_set {
                self.clefs.push((Fraction::ZERO, s, Clef::Treble, 0));
            }
        }
        self.keys.sort_by_key(|k| k.0);
        let bars = std::mem::take(&mut self.bars);
        let form = std::mem::take(&mut self.form);
        for (b, (start, stop, implicit)) in grid.iter().enumerate() {
            for (p, part) in parts.iter_mut().enumerate() {
                let mut m = MeasureIn {
                    number: numbers[b].clone(),
                    implicit: *implicit,
                    end: *stop - *start,
                    ..MeasureIn::default()
                };
                if b == 0 {
                    m.key = Some(
                        self.keys
                            .iter()
                            .find(|k| k.0.is_zero())
                            .map_or((0, "major".into()), |k| (k.1, k.2.clone())),
                    );
                    m.time = Some(
                        self.times
                            .iter()
                            .find(|t| t.0.is_zero())
                            .map_or((4, 4), |t| (t.1, t.2)),
                    );
                } else {
                    if let Some(k) = self.keys.iter().find(|k| k.0 == *start) {
                        m.key = Some((k.1, k.2.clone()));
                    }
                    if let Some(t) = self.times.iter().find(|t| t.0 == *start) {
                        m.time = Some((t.1, t.2));
                    }
                }
                for (at, s, clef, order) in &self.clefs {
                    let staff = &self.staves[*s];
                    if staff.part == p
                        && *at >= *start
                        && (*at < *stop || (b + 1 == grid.len() && *at == *stop))
                    {
                        m.clefs.push((*at - *start, staff.number, *clef, *order));
                    }
                }
                for (at, kind) in &form {
                    match kind {
                        Form::RepeatStart if at == start => m.repeat_start = true,
                        Form::RepeatEnd(n) if at == stop => m.repeat_end = Some(*n),
                        Form::EndingStart(ns) if at == start => m.ending_start = Some(ns.clone()),
                        Form::EndingEnd if at == stop => m.ending_end = true,
                        _ => {}
                    }
                }
                for (at, bar) in &bars {
                    if at == stop {
                        apply_bar(&mut m, bar);
                    } else if at == start && b == 0 && starts_repeat(bar) {
                        m.repeat_start = true;
                    }
                }
                part.measures.push(m);
            }
        }
        // Repeat signs from `\bar` that start the next bar, and ones within
        // bars, reported once.
        for (at, bar) in &bars {
            let on_line = grid.iter().any(|(s, e, _)| s == at || e == at);
            if !on_line && !matches!(bar.as_str(), "" | "|") {
                self.timeline.skip(
                    &format!("\\bar \"{bar}\" in the middle of a bar"),
                    None,
                    None,
                );
            }
            if let Some(i) = grid.iter().position(|(_, e, _)| e == at)
                && i + 1 < grid.len()
                && starts_repeat(bar)
            {
                for part in &mut parts {
                    part.measures[i + 1].repeat_start = true;
                }
            }
        }
        for (k, (at, ..)) in self.keys.iter().enumerate() {
            if !grid.iter().any(|(s, ..)| s == at) && k > 0 {
                self.timeline.skip("key change inside a bar", None, None);
            }
        }
        self.directions_on_onsets();
        // Notes into their bars, split where they cross a barline.
        let evs = std::mem::take(&mut self.evs);
        for e in evs {
            self.place_note(e, &grid, &mut parts);
        }
        self.letter_marks();
        for d in std::mem::take(&mut self.dvs) {
            let b = bar_of(&grid, d.dir.pos);
            let mut dir = d.dir;
            dir.pos = dir.pos - grid[b].0;
            parts[d.part].measures[b].directions.push(dir);
        }
        for (i, (at, title)) in self.movements.iter().enumerate() {
            if !movements {
                break;
            }
            if let (Some(t), Some(b)) = (title, grid.iter().position(|(s, ..)| s == at))
                && let Some(p) = parts.first_mut()
            {
                p.measures[b].directions.push(DirIn {
                    title: Some(t.clone()),
                    types: vec![DirType::Words(t.clone())],
                    order: 0,
                    ..DirIn::default()
                });
                let _ = i;
            }
        }
        let mut tl = std::mem::take(&mut self.timeline);
        for s in self.staves.iter().filter(|s| s.percussion) {
            tl.percussion.insert((s.part, s.number));
            if let Some(lines) = s.lines {
                tl.staff_lines.insert((s.part, s.number), lines);
            }
        }
        tl.parts = parts;
        tl.groups = self.groups;
        tl.title = title;
        tl.composer = composer;
        tl
    }

    /// A direction where its voice starts no note goes to a voice of the
    /// same staff that starts one there.
    fn directions_on_onsets(&mut self) {
        let onsets: std::collections::HashSet<(usize, usize, String, Fraction)> = self
            .evs
            .iter()
            .filter(|e| e.note.grace.is_none() && !e.note.chord)
            .map(|e| (e.part, e.note.staff, e.note.voice.clone(), e.note.pos))
            .collect();
        for d in &mut self.dvs {
            let Some(v) = &d.dir.voice else { continue };
            let key = (d.part, d.dir.staff, v.clone(), d.dir.pos);
            if onsets.contains(&key) {
                continue;
            }
            if let Some((.., other, _)) = onsets
                .iter()
                .filter(|(p, s, _, at)| *p == d.part && *s == d.dir.staff && *at == d.dir.pos)
                .min_by(|a, b| a.2.cmp(&b.2))
            {
                d.dir.voice = Some(other.clone());
            }
        }
    }

    /// `\mark \default`: A, B, … in time order, skipping I as LilyPond
    /// does, and on from a `\mark #n`; marks at the same moment in several
    /// parts are one mark.
    fn letter_marks(&mut self) {
        let mut at: Vec<(Fraction, Option<u32>)> = self
            .default_marks
            .iter()
            .map(|&(i, n)| (self.dvs[i].dir.pos, n))
            .collect();
        at.sort_by_key(|(t, n)| (*t, n.is_none()));
        let mut numbers: Vec<(Fraction, u32)> = Vec::new();
        for (t, n) in at {
            if numbers.last().is_some_and(|(last, _)| *last == t) {
                continue;
            }
            let next = numbers.last().map_or(1, |(_, k)| k + 1);
            numbers.push((t, n.unwrap_or(next)));
        }
        let alphabet = self.mark_alphabet;
        let letters: Vec<char> = ('A'..='Z').filter(|c| alphabet || *c != 'I').collect();
        for &(i, _) in &self.default_marks {
            let pos = self.dvs[i].dir.pos;
            let n = numbers
                .iter()
                .find(|(t, _)| *t == pos)
                .map_or(1, |(_, k)| *k) as usize;
            let letter = letters[(n.max(1) - 1) % letters.len()].to_string();
            for ty in &mut self.dvs[i].dir.types {
                if let DirType::Rehearsal(text) = ty {
                    *text = letter.clone();
                }
            }
        }
    }

    fn place_note(&mut self, e: Ev, grid: &[(Fraction, Fraction, bool)], parts: &mut [PartIn]) {
        let n = e.note;
        let b = bar_of(grid, n.pos);
        let (start, stop, _) = grid[b];
        if n.measure_rest {
            // `R1*4`: a bar rest in each bar it fills.
            let mut at = n.pos;
            let end = n.pos + n.length;
            let mut b = b;
            while at < end && b < grid.len() {
                let (s, stop, _) = grid[b];
                let mut r = n.clone();
                r.pos = at - s;
                r.length = end.min(stop) - at;
                r.measure_rest = at == s && end >= stop;
                parts[e.part].measures[b].notes.push(r);
                at = stop;
                b += 1;
            }
            return;
        }
        if n.pos + n.length <= stop || n.length.is_zero() {
            let mut n = n;
            n.pos = n.pos - start;
            parts[e.part].measures[b].notes.push(n);
            return;
        }
        if n.time_mod.is_some() {
            self.timeline.skip("tuplet across a barline", None, None);
        }
        // Split at each barline it crosses, tied.
        let mut at = n.pos;
        let end = n.pos + n.length;
        let mut b = b;
        let mut first = true;
        while at < end && b < grid.len() {
            let (s, e2, _) = grid[b];
            let piece_end = end.min(e2);
            let mut p = n.clone();
            p.pos = at - s;
            p.length = piece_end - at;
            p.value = None;
            p.dots = 0;
            let last = piece_end >= end || b + 1 == grid.len();
            if !first {
                p.slurs.retain(|s| !s.0);
                p.marks.clear();
                p.tuplet_starts.clear();
                p.lyrics.clear();
                p.after.clear();
                if p.pitch.is_some() {
                    p.tie_stop = true;
                }
            }
            if !last {
                p.slurs.retain(|s| s.0);
                p.tuplet_stops = 0;
                p.gliss = p.gliss.filter(|g| !g);
                if p.pitch.is_some() {
                    p.tie_start = true;
                }
            }
            parts[e.part].measures[b].notes.push(p);
            first = false;
            at = piece_end;
            b += 1;
        }
    }
}

/// Music that starts with `\new DrumStaff` or `RhythmicStaff`, which what
/// follows goes on in.
fn leads_with_drum_staff(m: &Music) -> bool {
    match m {
        Music::Context { kind, .. } => matches!(kind.as_str(), "DrumStaff" | "RhythmicStaff"),
        Music::Seq(items) => items
            .iter()
            .find(|i| !matches!(i, Music::Cmd(..) | Music::Skipped { .. }))
            .is_some_and(leads_with_drum_staff),
        _ => false,
    }
}

/// Whether music sets up a context of its own, so that it takes no voice
/// from the music beside it.
fn opens_context(m: &Music) -> bool {
    match m {
        Music::Context { .. } | Music::Lyrics(_) | Music::LyricsTo { .. } => true,
        Music::Seq(items) => {
            let mut found = false;
            for i in items {
                match i {
                    Music::Cmd(..) | Music::Skipped { .. } => {}
                    i if opens_context(i) => found = true,
                    _ => return false,
                }
            }
            found
        }
        Music::Relative { body, .. }
        | Music::Fixed { body, .. }
        | Music::Transpose { body, .. }
        | Music::Tagged { body, .. }
        | Music::TagFilter { body, .. } => opens_context(body),
        _ => false,
    }
}

/// Whether `m` has notes or rests of its own, not in a context it makes.
fn has_notes(m: &Music) -> bool {
    match m {
        Music::Event(e) => !matches!(e.kind, EventKind::Skip),
        Music::Seq(items) | Music::Sim { parts: items, .. } => items.iter().any(has_notes),
        Music::Relative { body, .. }
        | Music::Fixed { body, .. }
        | Music::Transpose { body, .. }
        | Music::Tagged { body, .. }
        | Music::TagFilter { body, .. }
        | Music::Tuplet { body, .. }
        | Music::Scale { body, .. }
        | Music::Grace { body, .. }
        | Music::Repeat { body, .. } => has_notes(body),
        Music::AfterGrace { main, .. } => has_notes(main),
        Music::AddLyrics { music, .. } => has_notes(music),
        Music::PartCombine(..) => true,
        _ => false,
    }
}

/// How many staves in `m` name their instrument.
fn named_staves(m: &Music) -> usize {
    match m {
        Music::Context {
            kind, with, body, ..
        } if kind.ends_with("Staff") && !matches!(kind.as_str(), "PianoStaff" | "GrandStaff") => {
            let named = with.iter().any(|(k, _)| is_name(k)) || sets_name(body);
            usize::from(named)
        }
        Music::Context { body, .. }
        | Music::Relative { body, .. }
        | Music::Fixed { body, .. }
        | Music::Transpose { body, .. }
        | Music::Tagged { body, .. }
        | Music::TagFilter { body, .. } => named_staves(body),
        Music::Seq(items) | Music::Sim { parts: items, .. } => items.iter().map(named_staves).sum(),
        _ => 0,
    }
}

/// The names of the staves `m` makes, in order.
fn staff_names(m: &Music, out: &mut Vec<String>) {
    match m {
        Music::Context {
            kind,
            name: Some(n),
            new: true,
            ..
        } if kind == "Staff" => out.push(n.clone()),
        Music::Seq(items) | Music::Sim { parts: items, .. } => {
            items.iter().for_each(|i| staff_names(i, out));
        }
        Music::Tagged { body, .. } | Music::TagFilter { body, .. } => staff_names(body, out),
        _ => {}
    }
}

fn is_name(property: &str) -> bool {
    matches!(property, "instrumentName" | "instrument")
}

fn sets_name(m: &Music) -> bool {
    match m {
        Music::Cmd(Cmd::Set { property, .. }, _) => is_name(property),
        Music::Seq(items) | Music::Sim { parts: items, .. } => items.iter().any(sets_name),
        Music::Context { kind, body, .. } if !kind.ends_with("Staff") => sets_name(body),
        Music::Relative { body, .. }
        | Music::Fixed { body, .. }
        | Music::Transpose { body, .. }
        | Music::Tagged { body, .. }
        | Music::TagFilter { body, .. } => sets_name(body),
        _ => false,
    }
}

fn bar_of(grid: &[(Fraction, Fraction, bool)], at: Fraction) -> usize {
    grid.iter()
        .position(|(s, e, _)| *s <= at && at < *e)
        .unwrap_or(grid.len().saturating_sub(1))
}

fn starts_repeat(bar: &str) -> bool {
    matches!(
        bar,
        ".|:" | "|:" | "[|:" | ":..:" | ":|:" | ":|.|:" | ":|.:" | ":..:-||" | ".|:-||"
    )
}

fn apply_bar(m: &mut MeasureIn, bar: &str) {
    match bar {
        "|." | "|.|" => m.barline = Some(crate::model::Barline::Final),
        "||" | ".|" | "..|" => m.barline = Some(crate::model::Barline::Double),
        "!" | ";" | "dashed" | "dotted" => m.barline = Some(crate::model::Barline::Dashed),
        ":|." | ":|" | ":|]" | ":..:" | ":|:" | ":|.|:" | ":|.:" => {
            m.repeat_end = Some(m.repeat_end.unwrap_or(2));
        }
        _ => {}
    }
}

fn events_of<'a>(m: &'a Music, out: &mut Vec<&'a Event>) {
    match m {
        Music::Event(e) if !e.dur.factor.is_zero() => out.push(e),
        Music::Seq(v) => v.iter().for_each(|x| events_of(x, out)),
        Music::Relative { body, .. } | Music::Transpose { body, .. } => events_of(body, out),
        _ => {}
    }
}

/// The written duration of a length, or a whole note scaled to it.
fn dur_of(length: Fraction) -> Dur {
    for log in -3..=7 {
        for dots in 0..=3u8 {
            let d = Dur {
                log,
                dots,
                factor: Fraction::ONE,
            };
            if d.written() == length {
                return d;
            }
        }
    }
    Dur {
        log: 0,
        dots: 0,
        factor: length,
    }
}

fn value_of(log: i32) -> Option<Value> {
    u32::try_from(log)
        .ok()
        .filter(|l| *l <= 7)
        .and_then(|l| Value::from_denominator(1 << l))
}

/// A pitch as Breve holds it; `c` is C3.
fn breve_pitch(p: LyPitch, forced: bool) -> Option<Pitch> {
    let step = [
        Step::C,
        Step::D,
        Step::E,
        Step::F,
        Step::G,
        Step::A,
        Step::B,
    ][p.step as usize];
    let accidental = match p.alter {
        -2 => Some(Accidental::DoubleFlat),
        -1 => Some(Accidental::Flat),
        0 if forced => Some(Accidental::Natural),
        0 => None,
        1 => Some(Accidental::Sharp),
        2 => Some(Accidental::DoubleSharp),
        _ => return None,
    };
    let octave = u8::try_from(p.octave + 3).ok()?;
    Pitch::new(step, accidental, octave)
}

fn clef_of(name: &str) -> (Option<Clef>, Option<String>) {
    let (base, octave) = match name.find(['_', '^']) {
        Some(i) => (&name[..i], true),
        None => (name, false),
    };
    let clef = match base {
        "treble" | "violin" | "G" | "G2" | "GG" | "tenorG" => Some(Clef::Treble),
        "bass" | "F" | "F4" => Some(Clef::Bass),
        "alto" | "C" | "C3" | "viola" => Some(Clef::Alto),
        "tenor" | "C4" => Some(Clef::Tenor),
        _ => None,
    };
    let note = match (clef, octave || matches!(base, "GG" | "tenorG")) {
        (None, _) => Some(format!("{name} clef")),
        (Some(_), true) => Some(format!("{name} clef, read without its octave")),
        _ => None,
    };
    (clef, note)
}

/// Breve's marks for a LilyPond articulation, or `None` if it has none.
fn mark_of(name: &str) -> Option<Vec<Mark>> {
    Some(match name {
        "staccato" => vec![Mark::Stacc],
        "staccatissimo" => vec![Mark::Stacciss],
        "tenuto" => vec![Mark::Ten],
        "accent" => vec![Mark::Acc],
        "marcato" => vec![Mark::Marc],
        "portato" => vec![Mark::Ten, Mark::Stacc],
        "fermata" | "shortfermata" | "longfermata" | "verylongfermata" | "fermataMarkup" => {
            vec![Mark::Ferm]
        }
        "trill" => vec![Mark::Tr],
        "turn" => vec![Mark::Turn],
        "mordent" => vec![Mark::Mord],
        "arpeggio" => vec![Mark::Arp],
        _ => return None,
    })
}

/// A moment written `(ly:make-moment -1 4)` or `(ly:make-moment -1/4)`.
fn moment(s: &str) -> Option<Fraction> {
    let inner = s.split("ly:make-moment").nth(1)?;
    let nums: Vec<i64> = inner
        .split(|c: char| !(c.is_ascii_digit() || c == '-'))
        .filter_map(|x| x.parse().ok())
        .collect();
    match nums.as_slice() {
        [n, d, ..] if *d != 0 => Some(Fraction::new(*n, *d)),
        _ => None,
    }
}
