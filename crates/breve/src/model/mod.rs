//! The score model every format reads into and writes from (`docs/model.md`).

use std::fmt;

/// A closed vocabulary: an enum, its words in table order, `Display` and `FromStr`.
macro_rules! vocabulary {
    ($(#[$meta:meta])* $name:ident, $what:literal { $($variant:ident => $word:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            /// Every word, in the order of the spec's table.
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// Every word as written, in the same order.
            pub const NAMES: &'static [&'static str] = &[$($word),+];

            pub fn name(self) -> &'static str {
                match self {
                    $($name::$variant => $word),+
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.name())
            }
        }

        impl std::str::FromStr for $name {
            type Err = $crate::model::TokenError;

            fn from_str(s: &str) -> Result<$name, $crate::model::TokenError> {
                $name::ALL
                    .iter()
                    .copied()
                    .find(|v| v.name() == s)
                    .ok_or_else(|| $crate::model::TokenError::new($what, s))
            }
        }
    };
}

mod beat;
mod builder;
mod duration;
mod event;
pub(crate) mod extension;
mod form;
mod fraction;
mod interval;
mod percussion;
mod pitch;
mod score;
mod signature;
mod span;
mod timing;
mod voice;

pub use beat::{Alteration, ChordItem, ChordSymbol, Quality, Root, TempoItem};
pub use builder::{BuildError, EventSpec, ScoreBuilder, SpanRef};
pub use duration::{Duration, Value};
pub use event::{
    Connector, Dynamic, Event, EventId, EventKind, Location, Lyric, Mark, Placement, Text,
};
pub use extension::{ExtArg, ExtValue, Extension, is_ext_name, is_ext_word};
pub use form::{BarForm, Barline, Exit, FormError, Jump, JumpLabel, JumpTarget};
pub(crate) use form::{score_jumps, score_repeats};
pub use fraction::Fraction;
pub use interval::{Interval, IntervalQuality};
pub use percussion::{DRUM_SET, Head, Hit, Place, Sound, drum_set_place, drum_set_sound};
pub use pitch::{Accidental, Pitch, Step};
pub use score::{
    Bar, BarRange, Group, GroupLevel, Header, Instrument, Movement, Score, Staff, StaffId,
};
pub use signature::{Clef, Key, Meter};
pub use span::{Anchor, BeatScope, Span, SpanKind, SpanLine};
pub use timing::{EventTiming, Timing};
pub use voice::{GraceGroup, Marker, Technique, Tremolo, Tuplet, Voice, VoiceItem};

/// A token that is not a valid word of its kind.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TokenError {
    pub expected: &'static str,
    pub found: String,
}

impl TokenError {
    pub fn new(expected: &'static str, found: &str) -> TokenError {
        TokenError {
            expected,
            found: found.to_owned(),
        }
    }
}

impl fmt::Display for TokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid {} {:?}", self.expected, self.found)
    }
}

impl std::error::Error for TokenError {}
