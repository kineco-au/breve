//! The syntax tree of one line, with columns kept for errors.

use crate::model::{
    BarForm, ChordItem, Clef, Connector, Duration, Dynamic, Extension, Fraction, GroupLevel,
    Interval, Key, Lyric, Mark, Marker, Meter, Pitch, Placement, SpanKind, TempoItem, Text,
    Tremolo,
};

#[derive(Debug)]
pub(crate) struct ParsedLine {
    pub line: usize,
    pub content: Line,
}

#[derive(Debug)]
pub(crate) enum Line {
    Version(String),
    Title(String),
    Composer(String),
    Instrument {
        short: String,
        name: Option<String>,
        abbr: Option<String>,
        staves: Vec<(Option<String>, Option<Clef>)>,
        sounds: Option<Interval>,
    },
    /// `group Fl Ob`, `subgroup Vn1 Vn2`: the names with their columns.
    Group {
        level: GroupLevel,
        names: Vec<(String, usize)>,
    },
    /// An `ext` line, with the column of each value.
    Ext {
        ext: Extension,
        cols: Vec<usize>,
    },
    /// `movement 2 "Andante"`.
    Movement {
        number: u32,
        title: Option<String>,
    },
    Bar {
        number: u32,
        key: Option<Key>,
        meter: Option<Meter>,
        len: Option<Fraction>,
        form: BarForm,
    },
    Notes {
        label: Label,
        items: Vec<Item>,
    },
    Dyn {
        label: Label,
        groups: Vec<Group<DynItem>>,
    },
    /// `Sop lyrics 2: Twin- kle _`: syllables with their columns.
    Lyrics {
        label: Label,
        verse: u8,
        syllables: Vec<(Lyric, usize)>,
    },
    Tempo(Vec<Group<TempoEntry>>),
    Chords(Vec<Group<ChordItem>>),
}

#[derive(Debug)]
pub(crate) struct Label {
    pub staff: String,
    pub voice: u8,
    pub col: usize,
}

/// Items after one `@` position. `beat` counts from 1, as written.
#[derive(Debug)]
pub(crate) struct Group<T> {
    pub beat: Fraction,
    /// The column of its `@`.
    pub col: usize,
    pub items: Vec<(T, usize)>,
}

#[derive(Debug)]
pub(crate) enum TempoEntry {
    Item(TempoItem),
    Open(SpanKind),
    /// `...rit(`: opened before the fragment.
    Continued(SpanKind),
    Close(SpanKind),
    /// `...tempo=72`: the tempo in force from before the fragment.
    Reminder(u32),
}

#[derive(Debug)]
pub(crate) enum DynItem {
    Dynamic(Dynamic),
    Open(SpanKind, Option<Placement>),
    Continued(SpanKind, Option<Placement>),
    Close(SpanKind),
}

/// A note-line item and its column.
#[derive(Debug)]
pub(crate) struct Item {
    pub col: usize,
    pub kind: ItemKind,
}

#[derive(Debug)]
pub(crate) enum ItemKind {
    Event(EventSyntax),
    Dynamic(Dynamic),
    Text(Text),
    /// `(`, `cresc(`, with the side when written `^(` or `_cresc(`.
    Open(SpanKind, Option<Placement>),
    /// `...cresc(`: opened before the fragment.
    Continued(SpanKind, Option<Placement>),
    Close(SpanKind),
    /// `...f`: the dynamic in force from before the fragment.
    Reminder(Dynamic),
    /// A `~` with no event before it: the next event is tied from before the fragment.
    TieIn,
    Tuplet {
        actual: u32,
        normal: u32,
        items: Vec<Item>,
        /// `trem16{…}`: two notes or chords alternating, as 2:1.
        tremolo: Option<Tremolo>,
    },
    Grace {
        events: Vec<EventSyntax>,
        slashed: bool,
    },
    /// `<clef=tenor>`, `<pizz>`, `<breath>` and the other changes.
    Marker(Marker),
    /// `<staff=Pf.L>`, its staff not yet resolved.
    StaffChange(String),
}

#[derive(Debug)]
pub(crate) struct EventSyntax {
    pub col: usize,
    pub kind: EventSyntaxKind,
    pub marks: Vec<Mark>,
    pub connector: Option<Connector>,
}

/// A written duration, or a length to spell (section 17) and its column.
#[derive(Clone, Copy, Debug)]
pub(crate) enum DurSyntax {
    Written(Duration),
    Length(Fraction, usize),
}

/// An event before sticky durations are resolved.
#[derive(Debug)]
pub(crate) enum EventSyntaxKind {
    Note(Pitch, Option<DurSyntax>),
    Chord(Vec<Pitch>, Option<DurSyntax>),
    Rest(Option<DurSyntax>),
    Spacer(Option<Duration>),
    BarRest,
}

/// The key spans are matched by: their name, `slur` for a slur.
pub(crate) fn span_key(kind: SpanKind) -> &'static str {
    kind.name().unwrap_or("slur")
}
