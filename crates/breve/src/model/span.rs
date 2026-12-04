//! Markings that cover a stretch of music (sections 14 and 15).

use super::{EventId, Fraction, Placement, StaffId};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SpanKind {
    Slur,
    Cresc,
    Dim,
    /// `tr(`: a trill with an extension line.
    Trill,
    Ottava8va,
    Ottava8vb,
    Pedal,
    /// `rit(`, with the tempo it reaches when `to=` is given.
    Rit {
        to: Option<u32>,
    },
    Accel {
        to: Option<u32>,
    },
}

impl SpanKind {
    /// The name written before `(` and `)`; `None` for a slur.
    pub fn name(self) -> Option<&'static str> {
        Some(match self {
            SpanKind::Slur => return None,
            SpanKind::Cresc => "cresc",
            SpanKind::Dim => "dim",
            SpanKind::Trill => "tr",
            SpanKind::Ottava8va => "8va",
            SpanKind::Ottava8vb => "8vb",
            SpanKind::Pedal => "ped",
            SpanKind::Rit { .. } => "rit",
            SpanKind::Accel { .. } => "accel",
        })
    }
}

/// Which beat-positioned line an anchor is on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BeatScope {
    /// The `tempo:` line.
    Score,
    /// A voice's `dyn:` line.
    Voice { staff: StaffId, voice: u8 },
}

/// The line a span is written on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SpanLine {
    Notes { staff: StaffId, voice: u8 },
    Dyn { staff: StaffId, voice: u8 },
    Tempo,
}

/// Where a span starts or ends: at an event, at a point in a bar, or before
/// the document (a fragment's `...`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Anchor {
    Event(EventId),
    /// `offset` is in whole notes from the start of the bar at index `bar`.
    Beat {
        bar: usize,
        offset: Fraction,
        scope: BeatScope,
    },
    /// Opened before the first bar, on this line. A start only.
    Before(SpanLine),
}

/// A missing end is one beyond the document's bars.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Span {
    pub kind: SpanKind,
    pub start: Anchor,
    pub end: Option<Anchor>,
    /// The side of the staff a slur or hairpin is written on (`^(`,
    /// `_cresc(`); `None` leaves it to the default.
    pub place: Option<Placement>,
}

impl SpanKind {
    /// The order of the span tables in sections 14 and 15.
    pub fn rank(self) -> u8 {
        match self {
            SpanKind::Slur => 0,
            SpanKind::Cresc => 1,
            SpanKind::Dim => 2,
            SpanKind::Trill => 3,
            SpanKind::Ottava8va => 4,
            SpanKind::Ottava8vb => 5,
            SpanKind::Pedal => 6,
            SpanKind::Rit { .. } => 7,
            SpanKind::Accel { .. } => 8,
        }
    }
}
