//! Builds a [`Score`] in document order, keeping every ID valid.

use std::fmt;

use super::{
    Anchor, Bar, BarForm, ChordItem, Clef, Connector, Dynamic, Event, EventId, EventKind, Fraction,
    GraceGroup, Group, GroupLevel, Header, Instrument, Interval, Key, Location, Lyric, Mark,
    Marker, Meter, Movement, Place, Placement, Score, Sound, Span, SpanKind, SpanLine, Staff,
    StaffId, TempoItem, Text, Tremolo, Tuplet, Voice, VoiceItem, drum_set_sound,
};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BuildError {
    DuplicateInstrument(String),
    /// A multi-staff instrument whose staves are unnamed or share a name.
    InvalidStaves(String),
    UnknownStaff(StaffId),
    VoiceOutOfRange(u8),
    NoBar,
    NoVoice,
    /// A bar, voice or build while a tuplet or grace group is open.
    GroupOpen,
    /// An end with no matching start.
    NoGroup,
    EmptyGroup,
    InvalidTuplet {
        actual: u32,
        normal: u32,
    },
    /// A grace group may hold only notes and chords, and no tuplets.
    NotGrace,
    /// A tremolo group holds two notes or chords of one written length, and
    /// nothing else that takes time.
    NotTremolo,
    /// `R` inside a tuplet or grace group.
    BarRestInGroup,
    UnknownEvent(EventId),
    UnknownBar(usize),
    UnknownSpan,
    SpanAlreadyClosed,
    /// A side given to a span other than a slur or hairpin.
    PlacedSpan,
    /// `tied_in` on a rest, or on an event that is not its voice's first.
    NotFirstEvent,
    /// [`Anchor::Before`] used as an end.
    BeforeAsEnd,
    UnknownInstrument(String),
    /// A syllable on a rest or spacer.
    LyricOnSilence,
    VerseOutOfRange(u8),
    /// A group of fewer than two instruments.
    GroupTooSmall,
    /// A group whose instruments are not neighbours in score order.
    GroupNotNeighbours,
    /// Two groups, or two subgroups, sharing an instrument.
    GroupsOverlap,
    /// A subgroup not inside a group.
    SubgroupOutsideGroup,
    /// A sound added to a staff that is not percussion.
    NotPercussion(StaffId),
    /// A sound added at a place of the drum set, which is fixed.
    FixedPlace(Place),
    /// A place given a sound twice.
    PlaceTwice(Place),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::DuplicateInstrument(i) => write!(f, "instrument {i:?} is declared twice"),
            BuildError::InvalidStaves(i) => {
                write!(f, "the staves of {i:?} need a name each, all different")
            }
            BuildError::UnknownStaff(s) => write!(f, "no staff number {}", s.index()),
            BuildError::VoiceOutOfRange(v) => write!(f, "voice {v} is not v1 to v9"),
            BuildError::NoBar => f.write_str("content before the first bar"),
            BuildError::NoVoice => f.write_str("an event outside a voice"),
            BuildError::GroupOpen => f.write_str("a tuplet or grace group is still open"),
            BuildError::NoGroup => f.write_str("a group closed that was never opened"),
            BuildError::EmptyGroup => f.write_str("an empty tuplet or grace group"),
            BuildError::InvalidTuplet { actual, normal } => {
                write!(f, "{actual}:{normal} is not a tuplet ratio")
            }
            BuildError::NotGrace => {
                f.write_str("a grace group holds only notes and chords, and no tuplets")
            }
            BuildError::NotTremolo => {
                f.write_str("a tremolo group holds two notes or chords of the same written length")
            }
            BuildError::BarRestInGroup => f.write_str("R inside a tuplet or grace group"),
            BuildError::UnknownEvent(e) => write!(f, "no event number {}", e.index()),
            BuildError::UnknownBar(b) => write!(f, "no bar at index {b}"),
            BuildError::UnknownSpan => f.write_str("no such span"),
            BuildError::SpanAlreadyClosed => f.write_str("the span is already closed"),
            BuildError::PlacedSpan => f.write_str("only a slur or hairpin takes a side"),
            BuildError::NotFirstEvent => {
                f.write_str("only a voice's first note or chord can be tied from before")
            }
            BuildError::BeforeAsEnd => f.write_str("a span cannot end before the document"),
            BuildError::UnknownInstrument(i) => write!(f, "no instrument {i:?}"),
            BuildError::LyricOnSilence => f.write_str("only notes and chords take a syllable"),
            BuildError::VerseOutOfRange(v) => write!(f, "verse {v} is outside 1 to 9"),
            BuildError::GroupTooSmall => f.write_str("a group joins at least two instruments"),
            BuildError::GroupNotNeighbours => {
                f.write_str("a group joins neighbouring instruments, in score order")
            }
            BuildError::GroupsOverlap => {
                f.write_str("groups at one level cannot share an instrument")
            }
            BuildError::SubgroupOutsideGroup => f.write_str("a subgroup must lie inside a group"),
            BuildError::NotPercussion(s) => {
                write!(f, "staff number {} is not a percussion staff", s.index())
            }
            BuildError::FixedPlace(p) => {
                write!(f, "{p} is a place of the drum set, whose sound is fixed")
            }
            BuildError::PlaceTwice(p) => write!(f, "{p} is given a sound twice"),
        }
    }
}

impl std::error::Error for BuildError {}

/// An event to add, with what attaches to it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EventSpec {
    kind: EventKind,
    marks: Vec<Mark>,
    connector: Option<Connector>,
    dynamic: Option<Dynamic>,
    texts: Vec<Text>,
    tied_in: bool,
    reminder: Option<Dynamic>,
}

impl EventSpec {
    pub fn new(kind: EventKind) -> EventSpec {
        EventSpec {
            kind,
            marks: Vec::new(),
            connector: None,
            dynamic: None,
            texts: Vec::new(),
            tied_in: false,
            reminder: None,
        }
    }

    /// The dynamic in force from before a fragment (`...f`).
    pub fn reminder(mut self, dynamic: Dynamic) -> EventSpec {
        self.reminder = Some(dynamic);
        self
    }

    /// Tied from a note before the document.
    pub fn tied_in(mut self) -> EventSpec {
        self.tied_in = true;
        self
    }

    pub fn mark(mut self, mark: Mark) -> EventSpec {
        insert_mark(&mut self.marks, mark);
        self
    }

    pub fn connector(mut self, connector: Connector) -> EventSpec {
        self.connector = Some(connector);
        self
    }

    pub fn dynamic(mut self, dynamic: Dynamic) -> EventSpec {
        self.dynamic = Some(dynamic);
        self
    }

    pub fn text(mut self, text: Text) -> EventSpec {
        self.texts.push(text);
        self
    }
}

/// Inserts after every item whose key is not greater, so equal keys keep the
/// order they were added in.
fn insert_ordered<T, K: Ord>(items: &mut Vec<T>, item: T, key: impl Fn(&T) -> K) {
    let k = key(&item);
    let at = items.partition_point(|i| key(i) <= k);
    items.insert(at, item);
}

fn insert_mark(marks: &mut Vec<Mark>, mark: Mark) {
    if let Err(i) = marks.binary_search(&mark) {
        marks.insert(i, mark);
    }
}

/// A span opened with [`ScoreBuilder::open_span`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SpanRef(usize);

impl SpanRef {
    /// The span's index in [`Score::spans`].
    pub fn index(self) -> usize {
        self.0
    }
}

enum Open {
    Tuplet {
        actual: u32,
        normal: u32,
        items: Vec<VoiceItem>,
        tremolo: Option<Tremolo>,
    },
    Grace(Vec<EventId>, bool),
}

#[derive(Default)]
pub struct ScoreBuilder {
    header: Option<Header>,
    instruments: Vec<Instrument>,
    staves: Vec<Staff>,
    bars: Vec<Bar>,
    events: Vec<Event>,
    spans: Vec<Span>,
    score_groups: Vec<Group>,
    voice: Option<usize>,
    groups: Vec<Open>,
    /// `(number, title, first bar index)` of each declared movement.
    movements: Vec<(u32, Option<String>, usize)>,
}

impl ScoreBuilder {
    pub fn new() -> ScoreBuilder {
        ScoreBuilder::default()
    }

    /// Starts a movement: the bars added after this belong to it.
    pub fn movement(&mut self, number: u32, title: Option<&str>) -> Result<(), BuildError> {
        self.no_open_group()?;
        self.movements
            .push((number, title.map(str::to_owned), self.bars.len()));
        self.voice = None;
        Ok(())
    }

    pub fn header(&mut self, header: Header) -> &mut ScoreBuilder {
        self.header = Some(header);
        self
    }

    /// Adds an instrument and its staves in score order. A single staff has no
    /// part name; each staff of a multi-staff instrument has its own.
    pub fn instrument(
        &mut self,
        short: &str,
        name: Option<&str>,
        staves: &[(Option<&str>, Option<Clef>)],
    ) -> Result<Vec<StaffId>, BuildError> {
        if self.instruments.iter().any(|i| i.short == short) {
            return Err(BuildError::DuplicateInstrument(short.to_owned()));
        }
        let parts: Vec<Option<&str>> = staves.iter().map(|(p, _)| *p).collect();
        let valid = match parts.as_slice() {
            [] => false,
            [_] => true,
            many => {
                many.iter().all(Option::is_some)
                    && many.iter().enumerate().all(|(i, p)| !many[..i].contains(p))
            }
        };
        if !valid {
            return Err(BuildError::InvalidStaves(short.to_owned()));
        }
        let instrument = self.instruments.len();
        let ids: Vec<StaffId> = staves
            .iter()
            .map(|(part, clef)| {
                self.staves.push(Staff {
                    instrument,
                    part: part.map(str::to_owned),
                    clef: *clef,
                    added: Vec::new(),
                });
                StaffId(self.staves.len() as u32 - 1)
            })
            .collect();
        self.instruments.push(Instrument {
            short: short.to_owned(),
            name: name.map(str::to_owned),
            staves: ids.clone(),
            sounds: None,
            abbr: None,
        });
        Ok(ids)
    }

    /// Makes an instrument transposing: it sounds at `by` from what is written.
    pub fn sounds(&mut self, short: &str, by: Interval) -> Result<(), BuildError> {
        let instrument = self
            .instruments
            .iter_mut()
            .find(|i| i.short == short)
            .ok_or_else(|| BuildError::UnknownInstrument(short.to_owned()))?;
        instrument.sounds = Some(by);
        Ok(())
    }

    /// Adds a sound at a place of a percussion staff (`perc Dr B5x=splash`).
    pub fn add_sound(
        &mut self,
        staff: StaffId,
        place: Place,
        sound: Sound,
    ) -> Result<(), BuildError> {
        let clef = super::score::percussion_clef(&self.staves, &self.bars, staff)
            .ok_or(BuildError::NotPercussion(staff))?;
        if clef == Clef::Perc && drum_set_sound(place).is_some() {
            return Err(BuildError::FixedPlace(place));
        }
        let added = &mut self.staves[staff.index()].added;
        if added.iter().any(|(p, _)| *p == place) {
            return Err(BuildError::PlaceTwice(place));
        }
        added.push((place, sound));
        added.sort_by_key(|(p, _)| p.sort_key());
        Ok(())
    }

    /// A staff's clef if it is percussion (section 7).
    pub fn percussion_clef(&self, staff: StaffId) -> Option<Clef> {
        super::score::percussion_clef(&self.staves, &self.bars, staff)
    }

    /// The sound at a place of a percussion staff, fixed or added.
    pub fn sound(&self, staff: StaffId, place: Place) -> Option<Sound> {
        let clef = self.percussion_clef(staff)?;
        let fixed = (clef == Clef::Perc)
            .then(|| drum_set_sound(place))
            .flatten();
        fixed.or_else(|| {
            self.staves[staff.index()]
                .added
                .iter()
                .find(|(p, _)| *p == place)
                .map(|(_, s)| *s)
        })
    }

    /// The places of a percussion staff that have a sound, lowest first.
    pub fn sounding_places(&self, staff: StaffId) -> Vec<Place> {
        let mut places: Vec<Place> = match self.percussion_clef(staff) {
            Some(Clef::Perc) => super::DRUM_SET.iter().map(|(p, _)| *p).collect(),
            _ => Vec::new(),
        };
        if let Some(s) = self.staves.get(staff.index()) {
            places.extend(s.added.iter().map(|(p, _)| *p));
        }
        places.sort_by_key(|p| p.sort_key());
        places
    }

    /// The name printed on systems after the first.
    pub fn abbr(&mut self, short: &str, abbr: &str) -> Result<(), BuildError> {
        let instrument = self
            .instruments
            .iter_mut()
            .find(|i| i.short == short)
            .ok_or_else(|| BuildError::UnknownInstrument(short.to_owned()))?;
        instrument.abbr = Some(abbr.to_owned());
        Ok(())
    }

    /// Resolves a label: `Vn`, `Pf.R`.
    pub fn staff(&self, label: &str) -> Option<StaffId> {
        let (short, part) = match label.split_once('.') {
            Some((s, p)) => (s, Some(p)),
            None => (label, None),
        };
        let instrument = self.instruments.iter().position(|i| i.short == short)?;
        self.instruments[instrument]
            .staves
            .iter()
            .copied()
            .find(|id| self.staves[id.index()].part.as_deref() == part)
    }

    /// Joins instruments, named by short name, in a group or subgroup. Groups
    /// are added before the subgroups inside them.
    pub fn group(&mut self, level: GroupLevel, shorts: &[&str]) -> Result<(), BuildError> {
        let indexes = shorts
            .iter()
            .map(|s| {
                self.instruments
                    .iter()
                    .position(|i| i.short == *s)
                    .ok_or_else(|| BuildError::UnknownInstrument((*s).to_owned()))
            })
            .collect::<Result<Vec<usize>, _>>()?;
        if indexes.len() < 2 {
            return Err(BuildError::GroupTooSmall);
        }
        if indexes.windows(2).any(|w| w[1] != w[0] + 1) {
            return Err(BuildError::GroupNotNeighbours);
        }
        let range = indexes[0]..indexes[indexes.len() - 1] + 1;
        let overlaps =
            |g: &Group| g.instruments.start < range.end && range.start < g.instruments.end;
        if self
            .score_groups
            .iter()
            .any(|g| g.level == level && overlaps(g))
        {
            return Err(BuildError::GroupsOverlap);
        }
        if level == GroupLevel::Subgroup
            && !self.score_groups.iter().any(|g| {
                g.level == GroupLevel::Group
                    && g.instruments.start <= range.start
                    && range.end <= g.instruments.end
            })
        {
            return Err(BuildError::SubgroupOutsideGroup);
        }
        let at = self
            .score_groups
            .partition_point(|g| (g.level, g.instruments.start) < (level, range.start));
        self.score_groups.insert(
            at,
            Group {
                level,
                instruments: range,
            },
        );
        Ok(())
    }

    /// Gives a note or chord its syllable in a verse (1 to 9).
    pub fn lyric(&mut self, event: EventId, verse: u8, lyric: Lyric) -> Result<(), BuildError> {
        let e = self
            .events
            .get_mut(event.index())
            .ok_or(BuildError::UnknownEvent(event))?;
        if !e.kind.is_sounding() {
            return Err(BuildError::LyricOnSilence);
        }
        if !(1..=9).contains(&verse) {
            return Err(BuildError::VerseOutOfRange(verse));
        }
        match e.lyrics.iter_mut().find(|(v, _)| *v == verse) {
            Some((_, l)) => *l = lyric,
            None => {
                e.lyrics.push((verse, lyric));
                e.lyrics.sort_by_key(|(v, _)| *v);
            }
        }
        Ok(())
    }

    /// The events of a bar's voice that take a syllable (section 6); `None`
    /// if the voice has no line in the bar.
    pub fn syllable_events(&self, bar: usize, staff: StaffId, voice: u8) -> Option<Vec<EventId>> {
        super::voice::syllable_events(&self.bars, &self.events, bar, staff, voice)
    }

    /// Which instrument a staff belongs to.
    pub fn instrument_of(&self, staff: StaffId) -> Option<usize> {
        self.staves.get(staff.index()).map(|s| s.instrument)
    }

    /// A staff's clef from the header; `None` when it has none.
    pub fn staff_clef(&self, staff: StaffId) -> Option<Clef> {
        self.staves.get(staff.index()).and_then(|s| s.clef)
    }

    /// Every staff's label, in score order.
    pub fn staff_labels(&self) -> Vec<String> {
        self.instruments
            .iter()
            .flat_map(|i| {
                i.staves
                    .iter()
                    .map(|id| match &self.staves[id.index()].part {
                        Some(part) => format!("{}.{part}", i.short),
                        None => i.short.clone(),
                    })
            })
            .collect()
    }

    /// Starts a bar, with the key and meter in force. Returns its index.
    pub fn bar(
        &mut self,
        number: u32,
        key: Key,
        meter: Meter,
        len: Option<Fraction>,
    ) -> Result<usize, BuildError> {
        self.no_open_group()?;
        self.bars.push(Bar {
            number,
            key,
            meter,
            len,
            tempo: Vec::new(),
            chords: Vec::new(),
            voices: Vec::new(),
            form: BarForm::default(),
        });
        self.voice = None;
        Ok(self.bars.len() - 1)
    }

    /// Sets the current bar's repeats, endings, jumps, barline and rehearsal
    /// mark; whether they make a playable form is checked by validation.
    pub fn form(&mut self, form: BarForm) -> Result<(), BuildError> {
        self.bars.last_mut().ok_or(BuildError::NoBar)?.form = form;
        Ok(())
    }

    pub fn current_bar(&self) -> Option<&Bar> {
        self.bars.last()
    }

    /// The staff and number of the current voice.
    pub fn current_voice(&self) -> Option<(StaffId, u8)> {
        let voice = &self.bars.last()?.voices[self.voice?];
        Some((voice.staff, voice.number))
    }

    /// Adds to the current bar's `tempo:` line, kept in canonical order: by
    /// offset, then `tempo=`, text, `a-tempo`, `!ferm` (section 21).
    pub fn tempo(&mut self, offset: Fraction, item: TempoItem) -> Result<(), BuildError> {
        let rank = |i: &TempoItem| match i {
            TempoItem::Reminder(_) => 0,
            TempoItem::Tempo(_) => 1,
            TempoItem::Text(_) => 2,
            TempoItem::ATempo => 3,
            TempoItem::Fermata => 4,
        };
        let tempo = &mut self.bars.last_mut().ok_or(BuildError::NoBar)?.tempo;
        insert_ordered(tempo, (offset, item), |(o, i)| (*o, rank(i)));
        Ok(())
    }

    /// Adds to the current bar's `chords:` line: by offset, symbols before text.
    pub fn chord(&mut self, offset: Fraction, item: ChordItem) -> Result<(), BuildError> {
        let rank = |i: &ChordItem| u8::from(matches!(i, ChordItem::Text(_)));
        let chords = &mut self.bars.last_mut().ok_or(BuildError::NoBar)?.chords;
        insert_ordered(chords, (offset, item), |(o, i)| (*o, rank(i)));
        Ok(())
    }

    /// Makes a voice of the current bar current, adding it if it is new.
    pub fn voice(&mut self, staff: StaffId, number: u8) -> Result<(), BuildError> {
        self.no_open_group()?;
        self.voice = Some(self.find_or_add_voice(staff, number)?);
        Ok(())
    }

    /// Adds to a voice's `dyn:` line, without changing the current voice.
    pub fn voice_dynamic(
        &mut self,
        staff: StaffId,
        number: u8,
        offset: Fraction,
        dynamic: Dynamic,
    ) -> Result<(), BuildError> {
        let index = self.find_or_add_voice(staff, number)?;
        let dynamics = &mut self.bars.last_mut().ok_or(BuildError::NoBar)?.voices[index].dynamics;
        insert_ordered(dynamics, (offset, dynamic), |(o, _)| *o);
        Ok(())
    }

    fn find_or_add_voice(&mut self, staff: StaffId, number: u8) -> Result<usize, BuildError> {
        if staff.index() >= self.staves.len() {
            return Err(BuildError::UnknownStaff(staff));
        }
        if !(1..=9).contains(&number) {
            return Err(BuildError::VoiceOutOfRange(number));
        }
        let bar = self.bars.last_mut().ok_or(BuildError::NoBar)?;
        if let Some(i) = bar
            .voices
            .iter()
            .position(|v| v.staff == staff && v.number == number)
        {
            return Ok(i);
        }
        bar.voices.push(Voice {
            staff,
            number,
            items: Vec::new(),
            dynamics: Vec::new(),
        });
        Ok(bar.voices.len() - 1)
    }

    /// Adds an event to the current voice, tuplet or grace group.
    pub fn event(&mut self, spec: EventSpec) -> Result<EventId, BuildError> {
        let voice_index = self.voice.ok_or(BuildError::NoVoice)?;
        let bar_index = self.bars.len() - 1;
        let voice = &self.bars[bar_index].voices[voice_index];
        let at = Location {
            bar: bar_index,
            staff: voice.staff,
            voice: voice.number,
        };
        match self.groups.last() {
            Some(Open::Grace(..)) if !spec.kind.is_sounding() => return Err(BuildError::NotGrace),
            Some(_) if spec.kind == EventKind::BarRest => return Err(BuildError::BarRestInGroup),
            _ => {}
        }
        if spec.tied_in && (!spec.kind.is_sounding() || self.voice_has_events(at)) {
            return Err(BuildError::NotFirstEvent);
        }
        let mut kind = spec.kind;
        match &mut kind {
            EventKind::Chord { pitches, .. } => pitches.sort_by(|a, b| a.cmp_pitch(*b)),
            EventKind::Hit { hits, .. } => hits.sort_by_key(|h| h.place.sort_key()),
            _ => {}
        }
        let id = EventId(self.events.len() as u32);
        self.events.push(Event {
            kind,
            marks: spec.marks,
            connector: spec.connector,
            dynamic: spec.dynamic,
            texts: spec.texts,
            tied_in: spec.tied_in,
            lyrics: Vec::new(),
            reminder: spec.reminder,
            at,
        });
        match self.groups.last_mut() {
            Some(Open::Grace(ids, _)) => ids.push(id),
            Some(Open::Tuplet { items, .. }) => items.push(VoiceItem::Event(id)),
            None => self.bars[bar_index].voices[voice_index]
                .items
                .push(VoiceItem::Event(id)),
        }
        Ok(id)
    }

    fn voice_has_events(&self, at: Location) -> bool {
        self.events
            .iter()
            .any(|e| e.at.staff == at.staff && e.at.voice == at.voice)
    }

    /// Adds a change (`<…>`) to the current voice or tuplet, before the next event.
    pub fn marker(&mut self, marker: Marker) -> Result<(), BuildError> {
        self.voice.ok_or(BuildError::NoVoice)?;
        if matches!(self.groups.last(), Some(Open::Grace(..))) {
            return Err(BuildError::NotGrace);
        }
        self.push_item(VoiceItem::Marker(marker));
        Ok(())
    }

    pub fn start_tuplet(&mut self, actual: u32, normal: u32) -> Result<(), BuildError> {
        self.voice.ok_or(BuildError::NoVoice)?;
        if actual == 0 || normal == 0 {
            return Err(BuildError::InvalidTuplet { actual, normal });
        }
        if matches!(self.groups.last(), Some(Open::Grace(..))) {
            return Err(BuildError::NotGrace);
        }
        self.groups.push(Open::Tuplet {
            actual,
            normal,
            items: Vec::new(),
            tremolo: None,
        });
        Ok(())
    }

    /// Opens a group of two notes or chords alternating (`trem16{…}`), closed
    /// with [`end_tuplet`](Self::end_tuplet).
    pub fn start_tremolo(&mut self, tremolo: Tremolo) -> Result<(), BuildError> {
        self.start_tuplet(2, 1)?;
        if let Some(Open::Tuplet { tremolo: t, .. }) = self.groups.last_mut() {
            *t = Some(tremolo);
        }
        Ok(())
    }

    pub fn end_tuplet(&mut self) -> Result<(), BuildError> {
        match self.groups.pop() {
            Some(Open::Tuplet {
                actual,
                normal,
                items,
                tremolo,
            }) => {
                if items.is_empty() {
                    return Err(BuildError::EmptyGroup);
                }
                if tremolo.is_some() && !self.alternates(&items) {
                    return Err(BuildError::NotTremolo);
                }
                self.push_item(VoiceItem::Tuplet(Tuplet {
                    actual,
                    normal,
                    items,
                    tremolo,
                }));
                Ok(())
            }
            Some(other) => {
                self.groups.push(other);
                Err(BuildError::NoGroup)
            }
            None => Err(BuildError::NoGroup),
        }
    }

    /// Opens a grace group; `slashed` for an acciaccatura (`{/…}`).
    pub fn start_grace(&mut self, slashed: bool) -> Result<(), BuildError> {
        self.voice.ok_or(BuildError::NoVoice)?;
        if matches!(self.groups.last(), Some(Open::Grace(..))) {
            return Err(BuildError::NotGrace);
        }
        self.groups.push(Open::Grace(Vec::new(), slashed));
        Ok(())
    }

    pub fn end_grace(&mut self) -> Result<(), BuildError> {
        match self.groups.pop() {
            Some(Open::Grace(events, slashed)) => {
                if events.is_empty() {
                    return Err(BuildError::EmptyGroup);
                }
                self.push_item(VoiceItem::Grace(GraceGroup { events, slashed }));
                Ok(())
            }
            Some(other) => {
                self.groups.push(other);
                Err(BuildError::NoGroup)
            }
            None => Err(BuildError::NoGroup),
        }
    }

    /// Two notes or chords of one written length, with only changes beside
    /// them.
    fn alternates(&self, items: &[VoiceItem]) -> bool {
        let mut lengths = Vec::new();
        for item in items {
            match item {
                VoiceItem::Event(id) => {
                    let e = &self.events[id.index()];
                    if !e.kind.is_sounding() || e.tremolo().is_some() {
                        return false;
                    }
                    lengths.push(e.kind.duration());
                }
                VoiceItem::Marker(_) => {}
                VoiceItem::Tuplet(_) | VoiceItem::Grace(_) => return false,
            }
        }
        lengths.len() == 2 && lengths[0] == lengths[1]
    }

    fn push_item(&mut self, item: VoiceItem) {
        match self.groups.last_mut() {
            Some(Open::Tuplet { items, .. }) => items.push(item),
            Some(Open::Grace(..)) => unreachable!("a grace group holds only events"),
            None => {
                let voice = self.voice.expect("a group is only started in a voice");
                self.bars
                    .last_mut()
                    .expect("a voice is only set in a bar")
                    .voices[voice]
                    .items
                    .push(item);
            }
        }
    }

    pub fn mark(&mut self, id: EventId, mark: Mark) -> Result<(), BuildError> {
        insert_mark(&mut self.event_mut(id)?.marks, mark);
        Ok(())
    }

    pub fn connector(&mut self, id: EventId, connector: Connector) -> Result<(), BuildError> {
        self.event_mut(id)?.connector = Some(connector);
        Ok(())
    }

    fn event_mut(&mut self, id: EventId) -> Result<&mut Event, BuildError> {
        self.events
            .get_mut(id.index())
            .ok_or(BuildError::UnknownEvent(id))
    }

    pub fn open_span(&mut self, kind: SpanKind, start: Anchor) -> Result<SpanRef, BuildError> {
        self.check_anchor(start)?;
        self.spans.push(Span {
            kind,
            start,
            end: None,
            place: None,
        });
        Ok(SpanRef(self.spans.len() - 1))
    }

    /// Puts an open span on one side of the staff: slurs and hairpins only.
    pub fn place_span(&mut self, span: SpanRef, place: Placement) -> Result<(), BuildError> {
        let span = self.spans.get_mut(span.0).ok_or(BuildError::UnknownSpan)?;
        if !matches!(span.kind, SpanKind::Slur | SpanKind::Cresc | SpanKind::Dim) {
            return Err(BuildError::PlacedSpan);
        }
        span.place = Some(place);
        Ok(())
    }

    pub fn close_span(&mut self, span: SpanRef, end: Anchor) -> Result<(), BuildError> {
        self.check_anchor(end)?;
        if matches!(end, Anchor::Before(_)) {
            return Err(BuildError::BeforeAsEnd);
        }
        let span = self.spans.get_mut(span.0).ok_or(BuildError::UnknownSpan)?;
        if span.end.is_some() {
            return Err(BuildError::SpanAlreadyClosed);
        }
        span.end = Some(end);
        Ok(())
    }

    /// Adds a whole span, its end possibly beyond the document.
    pub fn span(&mut self, span: Span) -> Result<(), BuildError> {
        for anchor in std::iter::once(span.start).chain(span.end) {
            self.check_anchor(anchor)?;
        }
        if matches!(span.end, Some(Anchor::Before(_))) {
            return Err(BuildError::BeforeAsEnd);
        }
        self.spans.push(span);
        Ok(())
    }

    fn check_anchor(&self, anchor: Anchor) -> Result<(), BuildError> {
        match anchor {
            Anchor::Event(id) if id.index() >= self.events.len() => {
                Err(BuildError::UnknownEvent(id))
            }
            Anchor::Beat { bar, .. } if bar >= self.bars.len() => Err(BuildError::UnknownBar(bar)),
            Anchor::Before(SpanLine::Notes { staff, .. } | SpanLine::Dyn { staff, .. })
                if staff.index() >= self.staves.len() =>
            {
                Err(BuildError::UnknownStaff(staff))
            }
            _ => Ok(()),
        }
    }

    fn no_open_group(&self) -> Result<(), BuildError> {
        if self.groups.is_empty() {
            Ok(())
        } else {
            Err(BuildError::GroupOpen)
        }
    }

    pub fn build(self) -> Result<Score, BuildError> {
        self.no_open_group()?;
        let count = self.bars.len();
        Ok(Score {
            header: self.header,
            instruments: self.instruments,
            staves: self.staves,
            bars: self.bars,
            events: self.events,
            spans: self.spans,
            groups: self.score_groups,
            movements: {
                let ends: Vec<usize> = self
                    .movements
                    .iter()
                    .skip(1)
                    .map(|m| m.2)
                    .chain(std::iter::once(count))
                    .collect();
                self.movements
                    .into_iter()
                    .zip(ends)
                    .map(|((number, title, start), end)| Movement {
                        number,
                        title,
                        bars: start..end,
                    })
                    .collect()
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Duration;

    fn note(pitch: &str, duration: &str) -> EventSpec {
        EventSpec::new(EventKind::Note {
            pitch: pitch.parse().unwrap(),
            duration: duration.parse::<Duration>().unwrap(),
        })
    }

    fn started() -> (ScoreBuilder, StaffId) {
        let mut b = ScoreBuilder::new();
        let vn = b
            .instrument("Vn", Some("Violin"), &[(None, Some(Clef::Treble))])
            .unwrap()[0];
        b.bar(1, "C".parse().unwrap(), "4/4".parse().unwrap(), None)
            .unwrap();
        b.voice(vn, 1).unwrap();
        (b, vn)
    }

    #[test]
    fn resolves_staff_labels() {
        let mut b = ScoreBuilder::new();
        b.instrument("Vn", None, &[(None, None)]).unwrap();
        let pf = b
            .instrument("Pf", None, &[(Some("R"), None), (Some("L"), None)])
            .unwrap();
        assert_eq!(b.staff("Pf.L"), Some(pf[1]));
        assert_eq!(b.staff("Vn"), Some(StaffId(0)));
        assert_eq!(b.staff("Pf"), None);
        assert_eq!(b.staff("Vc"), None);
        let score = b.build().unwrap();
        assert_eq!(score.staff("Pf.R"), Some(pf[0]));
        assert_eq!(score.staff_label(pf[1]), "Pf.L");
    }

    #[test]
    fn rejects_bad_instruments() {
        let mut b = ScoreBuilder::new();
        b.instrument("Vn", None, &[(None, None)]).unwrap();
        assert!(matches!(
            b.instrument("Vn", None, &[(None, None)]),
            Err(BuildError::DuplicateInstrument(_))
        ));
        assert!(matches!(
            b.instrument("Pf", None, &[(Some("R"), None), (None, None)]),
            Err(BuildError::InvalidStaves(_))
        ));
        assert!(matches!(
            b.instrument("Hp", None, &[(Some("R"), None), (Some("R"), None)]),
            Err(BuildError::InvalidStaves(_))
        ));
    }

    #[test]
    fn needs_a_bar_and_a_voice() {
        let mut b = ScoreBuilder::new();
        let vn = b.instrument("Vn", None, &[(None, None)]).unwrap()[0];
        assert_eq!(b.voice(vn, 1), Err(BuildError::NoBar));
        assert_eq!(b.event(note("C4", "/4")), Err(BuildError::NoVoice));
        b.bar(1, "C".parse().unwrap(), "4/4".parse().unwrap(), None)
            .unwrap();
        assert_eq!(b.voice(vn, 0), Err(BuildError::VoiceOutOfRange(0)));
        assert_eq!(b.voice(vn, 10), Err(BuildError::VoiceOutOfRange(10)));
        assert_eq!(
            b.voice(StaffId(7), 1),
            Err(BuildError::UnknownStaff(StaffId(7)))
        );
    }

    #[test]
    fn marks_are_a_set_in_table_order() {
        let (mut b, _) = started();
        let id = b
            .event(
                note("C5", "/4")
                    .mark(Mark::Acc)
                    .mark(Mark::Stacc)
                    .mark(Mark::Acc),
            )
            .unwrap();
        b.mark(id, Mark::Stacc).unwrap();
        let score = b.build().unwrap();
        assert_eq!(score.event(id).marks, vec![Mark::Stacc, Mark::Acc]);
    }

    #[test]
    fn groups_nest_and_must_close() {
        let (mut b, _) = started();
        b.start_tuplet(3, 2).unwrap();
        b.start_grace(false).unwrap();
        assert_eq!(b.start_tuplet(3, 2), Err(BuildError::NotGrace));
        assert_eq!(
            b.event(EventSpec::new(EventKind::Rest("/8".parse().unwrap()))),
            Err(BuildError::NotGrace)
        );
        b.event(note("C5", "/16")).unwrap();
        assert_eq!(b.end_tuplet(), Err(BuildError::NoGroup));
        b.end_grace().unwrap();
        assert_eq!(
            b.event(EventSpec::new(EventKind::BarRest)),
            Err(BuildError::BarRestInGroup)
        );
        b.event(note("D5", "/8")).unwrap();
        assert_eq!(
            b.bar(2, "C".parse().unwrap(), "4/4".parse().unwrap(), None),
            Err(BuildError::GroupOpen)
        );
        b.end_tuplet().unwrap();
        assert_eq!(b.end_grace(), Err(BuildError::NoGroup));
        let score = b.build().unwrap();
        match &score.bars()[0].voices[0].items[..] {
            [VoiceItem::Tuplet(t)] => {
                assert!(matches!(
                    t.items[..],
                    [VoiceItem::Grace(_), VoiceItem::Event(_)]
                ))
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn empty_groups_are_rejected() {
        let (mut b, _) = started();
        b.start_tuplet(3, 2).unwrap();
        assert_eq!(b.end_tuplet(), Err(BuildError::EmptyGroup));
        b.start_grace(false).unwrap();
        assert_eq!(b.end_grace(), Err(BuildError::EmptyGroup));
        assert_eq!(
            b.start_tuplet(0, 2),
            Err(BuildError::InvalidTuplet {
                actual: 0,
                normal: 2
            })
        );
    }

    #[test]
    fn spans_check_their_anchors() {
        let (mut b, vn) = started();
        let a = b.event(note("C5", "/2")).unwrap();
        let span = b.open_span(SpanKind::Slur, Anchor::Event(a)).unwrap();
        assert_eq!(
            b.close_span(span, Anchor::Event(EventId(9))),
            Err(BuildError::UnknownEvent(EventId(9)))
        );
        let c = b.event(note("D5", "/2")).unwrap();
        b.close_span(span, Anchor::Event(c)).unwrap();
        assert_eq!(
            b.close_span(span, Anchor::Event(c)),
            Err(BuildError::SpanAlreadyClosed)
        );
        let beat = Anchor::Beat {
            bar: 3,
            offset: Fraction::ZERO,
            scope: crate::model::BeatScope::Voice {
                staff: vn,
                voice: 1,
            },
        };
        assert_eq!(
            b.open_span(SpanKind::Cresc, beat),
            Err(BuildError::UnknownBar(3))
        );
    }

    #[test]
    fn voice_dynamics_do_not_change_the_current_voice() {
        let (mut b, vn) = started();
        b.voice_dynamic(vn, 2, Fraction::ZERO, Dynamic::P).unwrap();
        let id = b.event(note("C5", "/1")).unwrap();
        let score = b.build().unwrap();
        assert_eq!(score.event(id).at.voice, 1);
        assert_eq!(score.bars()[0].voice(vn, 2).unwrap().dynamics.len(), 1);
    }
}
