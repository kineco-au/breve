//! LilyPond music as parsed: its own constructs, before variables' music is
//! timed, `\relative` resolved or contexts made.

use crate::model::{Fraction, Placement, Sound};

use super::scan::At;

/// A pitch as written: step from C (0) to B (6), alteration in semitones,
/// and octave as LilyPond counts it (`c` is 0, the octave below middle C).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct LyPitch {
    pub(crate) step: i32,
    pub(crate) alter: i32,
    pub(crate) octave: i32,
    /// A quarter-tone alteration, read as the nearest semitone.
    pub(crate) quarter: bool,
}

impl LyPitch {
    pub(crate) fn new(step: i32, alter: i32, octave: i32) -> LyPitch {
        LyPitch {
            step,
            alter,
            octave,
            quarter: false,
        }
    }

    /// Steps from LilyPond's `c`.
    pub(crate) fn steps(self) -> i32 {
        self.step + 7 * self.octave
    }

    pub(crate) fn semitones(self) -> i32 {
        [0, 2, 4, 5, 7, 9, 11][self.step as usize] + self.alter + 12 * self.octave
    }

    /// This pitch moved by the interval from `from` to `to`, spelt as
    /// LilyPond's `\transpose` spells it.
    pub(crate) fn transposed(self, from: LyPitch, to: LyPitch) -> LyPitch {
        let steps = self.steps() + to.steps() - from.steps();
        let semis = self.semitones() + to.semitones() - from.semitones();
        let step = steps.rem_euclid(7);
        let octave = steps.div_euclid(7);
        let natural = [0, 2, 4, 5, 7, 9, 11][step as usize] + 12 * octave;
        LyPitch {
            step,
            alter: semis - natural,
            octave,
            quarter: self.quarter,
        }
    }
}

/// A duration as written: `log` 0 for a whole note, -1 a breve, 2 a
/// quarter; dots; and a `*n/m` factor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Dur {
    pub(crate) log: i32,
    pub(crate) dots: u8,
    pub(crate) factor: Fraction,
}

impl Dur {
    pub(crate) const QUARTER: Dur = Dur {
        log: 2,
        dots: 0,
        factor: Fraction::ONE,
    };

    /// The written value's length, dots included, without the factor.
    pub(crate) fn written(self) -> Fraction {
        let base = if self.log >= 0 {
            Fraction::new(1, 1 << self.log.min(30))
        } else {
            Fraction::from_integer(1 << (-self.log).min(30))
        };
        let mut out = base;
        let mut add = base;
        for _ in 0..self.dots {
            add = add / Fraction::from_integer(2);
            out = out + add;
        }
        out
    }

    pub(crate) fn length(self) -> Fraction {
        self.written() * self.factor
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Music {
    Seq(Vec<Music>),
    /// `<< … >>`; `split` when its parts are divided by `\\`.
    Sim {
        parts: Vec<Music>,
        split: bool,
    },
    Event(Event),
    Relative {
        start: Option<LyPitch>,
        body: Box<Music>,
    },
    Fixed {
        start: LyPitch,
        body: Box<Music>,
    },
    Transpose {
        from: LyPitch,
        to: LyPitch,
        body: Box<Music>,
    },
    Context {
        kind: String,
        name: Option<String>,
        new: bool,
        with: Vec<(String, Value)>,
        body: Box<Music>,
    },
    Repeat {
        kind: String,
        count: u32,
        body: Box<Music>,
        alternatives: Vec<Music>,
        at: At,
    },
    Tuplet {
        actual: u32,
        normal: u32,
        /// `\tuplet 3/2 4 { … }`: a new bracket each quarter.
        group: Option<Fraction>,
        body: Box<Music>,
    },
    /// Durations multiplied, without a bracket: `\scaleDurations`.
    Scale {
        factor: Fraction,
        body: Box<Music>,
    },
    Grace {
        slashed: bool,
        body: Box<Music>,
    },
    /// `\afterGrace main { grace }`: the grace notes end the main note.
    AfterGrace {
        main: Box<Music>,
        grace: Box<Music>,
    },
    Lyrics(Vec<Syllable>),
    /// `\lyricsto "voice" { … }`.
    LyricsTo {
        voice: String,
        lyrics: Box<Music>,
    },
    /// Music followed by `\addlyrics { … }`, once per verse.
    AddLyrics {
        music: Box<Music>,
        verses: Vec<Music>,
    },
    PartCombine(Box<Music>, Box<Music>),
    /// `\tag #'midi { … }`.
    Tagged {
        tags: Vec<String>,
        body: Box<Music>,
    },
    /// `\keepWithTag` (`keep`) or `\removeWithTag`.
    TagFilter {
        keep: bool,
        tags: Vec<String>,
        body: Box<Music>,
    },
    Cmd(Cmd, At),
    /// Something read past and reported: a Scheme expression, an unknown
    /// command, a music function.
    Skipped {
        what: String,
        layout: bool,
        at: At,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Event {
    pub(crate) kind: EventKind,
    pub(crate) dur: Dur,
    pub(crate) post: Vec<Post>,
    pub(crate) at: At,
}

/// A chord's note: its pitch, `!`, octave check, and what follows it.
pub(crate) type ChordNote = (LyPitch, bool, Option<i32>, Vec<Post>);

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum EventKind {
    /// A note: its pitch, `!` (a natural or other accidental forced),
    /// `\rest` (a rest placed at this pitch), and an octave check.
    Note {
        pitch: LyPitch,
        forced: bool,
        check: Option<i32>,
    },
    /// A chord: each note with what is written inside `< >` after it.
    Chord(Vec<ChordNote>),
    Rest,
    /// `s` or `\skip`: time with nothing written.
    Skip,
    /// `R`: rests filling whole bars.
    BarRest,
    /// Drum-mode notes: one, or a chord's.
    Drums(Vec<Sound>),
}

/// What follows a note: `~`, `(`, `\p`, `-.`, `^\markup`, `:16`.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Post {
    Tie,
    Slur {
        start: bool,
        phrasing: bool,
        place: Option<Placement>,
    },
    Dynamic(String, Option<Placement>),
    Hairpin(Hairpin, Option<Placement>),
    Mark(String, Option<Placement>),
    Text(String, Option<Placement>),
    /// `:16`, or `:` alone.
    Tremolo(Option<u32>),
    Glissando,
    /// `\startTrillSpan`, `\stopTrillSpan`.
    TrillSpan(bool),
    /// `\sustainOn` and the like: true for down.
    Pedal(bool),
    Breathe,
    /// `\melisma`, `\melismaEnd`.
    Melisma(bool),
    /// Fingering, beams and other marks of placement only.
    Layout(String),
    Skipped(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hairpin {
    Cresc,
    Dim,
    End,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Cmd {
    Key {
        tonic: LyPitch,
        mode: String,
    },
    Time {
        count: u32,
        unit: u32,
    },
    Partial(Dur),
    Clef(String),
    Bar(String),
    Tempo {
        text: Option<String>,
        unit: Option<Dur>,
        bpm: Option<u32>,
    },
    /// `\mark "text"`, or `\mark \default` (`None`).
    Mark(Option<String>),
    /// `\mark #11`: the eleventh mark, counted on from there.
    MarkNumber(u32),
    Transposition(LyPitch),
    ChangeStaff(String),
    /// `\set Context.property = value`; `context` empty when not given.
    Set {
        context: String,
        property: String,
        value: Value,
    },
    Ottava(i32),
    CadenzaOn,
    CadenzaOff,
    /// A voice's music begins: `\voiceOne` (1) to `\voiceFour`, `\oneVoice` (0).
    Voice(u8),
}

/// A value assigned to a variable, a header field or a property.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Value {
    Music(Box<Music>),
    Text(String),
    Number(f64),
    Scheme(String),
    /// A `\with { … }` block's assignments.
    With(Vec<(String, Value)>),
    Function(Function),
    Other,
}

impl Value {
    /// Text a string or markup gives.
    pub(crate) fn text(&self) -> Option<String> {
        match self {
            Value::Text(t) => Some(t.clone()),
            Value::Scheme(s) => {
                let s = s.trim_start_matches(['#', '$']);
                s.strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .map(str::to_owned)
            }
            _ => None,
        }
    }
}

/// A music function a file defines.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Function {
    pub(crate) params: Vec<String>,
    /// Each argument's type predicate, such as `ly:music?`.
    pub(crate) preds: Vec<String>,
    /// Its body when that is LilyPond, `#{ … #}`, without the braces.
    pub(crate) body: Option<String>,
}

/// One syllable of lyrics.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Syllable {
    Word {
        text: String,
        dur: Option<Dur>,
    },
    /// `--`: the syllable before joins the next.
    Hyphen,
    /// `__`: the syllable before is held over the notes after it.
    Extender,
    /// `_`, or `\skip`: a note with no syllable.
    Skip(Option<Dur>),
}
