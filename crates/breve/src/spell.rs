//! Lengths spelled as written values (story 014, `SPEC.md` section 17).
//!
//! The rule is in `docs/spelling.md`: take the longest value that fits and
//! crosses a level's boundary only if it starts on one (in a compound meter, a
//! value crossing a beat also lasts whole beats), then tie and repeat.

use std::fmt;

use crate::model::{Bar, Duration, Fraction, Meter, Value};

/// What a length is spelled against: the meter, `len=`, and whether the bar
/// is a pickup, whose music sits at the end of a full bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BarContext {
    meter: Meter,
    len: Option<Fraction>,
    pickup: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpellKind {
    /// Tied values; dotted where the rule allows.
    Note,
    /// Separate values, dotted only in compound meters.
    Rest,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpellError {
    /// A length of zero or less.
    Empty,
    /// A denominator that is not a power of two needs a tuplet.
    NeedsTuplet,
    /// Shorter than a 128th, or not a whole number of them.
    TooShort,
    /// An onset off the grid of 128ths, as after an unfinished tuplet.
    OffGrid,
    /// The length runs past the end of the bar by this much.
    PastBarEnd { by: Fraction },
}

impl fmt::Display for SpellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpellError::Empty => f.write_str("a length must be more than zero"),
            SpellError::NeedsTuplet => {
                f.write_str("a length whose denominator is not a power of two needs a tuplet")
            }
            SpellError::TooShort => f.write_str("a length must be a whole number of 128ths"),
            SpellError::OffGrid => f.write_str("the length starts off the beat grid"),
            SpellError::PastBarEnd { by } => write!(f, "the length runs past the bar by {by}"),
        }
    }
}

impl std::error::Error for SpellError {}

impl BarContext {
    pub fn new(meter: Meter, len: Option<Fraction>, pickup: bool) -> BarContext {
        BarContext { meter, len, pickup }
    }

    /// A bar of a score; `first` if it is the first bar, where a short `len=` is a pickup.
    pub fn of(bar: &Bar, first: bool) -> BarContext {
        let pickup = first && bar.len.is_some_and(|l| l < bar.meter.bar_length());
        BarContext::new(bar.meter, bar.len, pickup)
    }

    fn length(&self) -> Fraction {
        self.len.unwrap_or_else(|| self.meter.bar_length())
    }

    /// Where the bar's music starts in metric time.
    pub(crate) fn shift(&self) -> Fraction {
        if self.pickup {
            self.meter.bar_length() - self.length()
        } else {
            Fraction::ZERO
        }
    }

    fn compound(&self) -> bool {
        let count = self.meter.count();
        count > 3 && count.is_multiple_of(3)
    }

    pub(crate) fn beat(&self) -> Fraction {
        let unit = self.meter.unit().length();
        if self.compound() {
            unit * Fraction::from_integer(3)
        } else {
            unit
        }
    }

    /// The level between bar and beat: half a bar of 4 or 12 counts.
    pub(crate) fn group(&self) -> Option<Fraction> {
        let unit = self.meter.unit().length();
        match self.meter.count() {
            4 => Some(unit * Fraction::from_integer(2)),
            12 => Some(unit * Fraction::from_integer(6)),
            _ => None,
        }
    }

    /// The level periods, coarsest first: bar, group, beat, and halves below.
    fn levels(&self) -> Vec<Fraction> {
        let unit = self.meter.unit().length();
        let beat = self.beat();
        let group = self.group();
        let mut levels = vec![self.meter.bar_length()];
        levels.extend(group);
        levels.push(beat);
        let mut below = if self.compound() {
            unit
        } else {
            beat / Fraction::from_integer(2)
        };
        while below >= Fraction::new(1, 128) {
            levels.push(below);
            below = below / Fraction::from_integer(2);
        }
        levels
    }
}

fn is_power_of_two(n: i64) -> bool {
    n > 0 && n & (n - 1) == 0
}

/// True if `t` is a whole multiple of `period`.
fn on(t: Fraction, period: Fraction) -> bool {
    (t / period).denom() == 1
}

/// True if a multiple of `period` lies strictly inside `(start, end)`.
fn crosses(start: Fraction, end: Fraction, period: Fraction) -> bool {
    let next = (start / period)
        .numer()
        .div_euclid((start / period).denom())
        + 1;
    Fraction::from_integer(next) * period < end
}

/// Spells `length` from `onset` (both in whole notes from the bar's start).
pub fn spell(
    bar: &BarContext,
    onset: Fraction,
    length: Fraction,
    kind: SpellKind,
) -> Result<Vec<Duration>, SpellError> {
    if length <= Fraction::ZERO {
        return Err(SpellError::Empty);
    }
    if !is_power_of_two(length.denom()) {
        return Err(SpellError::NeedsTuplet);
    }
    if length.denom() > 128 {
        return Err(SpellError::TooShort);
    }
    if !is_power_of_two(onset.denom()) || onset.denom() > 128 || onset < Fraction::ZERO {
        return Err(SpellError::OffGrid);
    }
    let end = onset + length;
    if end > bar.length() {
        return Err(SpellError::PastBarEnd {
            by: end - bar.length(),
        });
    }
    let levels = bar.levels();
    let beat = bar.beat();
    let dots = match kind {
        SpellKind::Note => 1,
        SpellKind::Rest if bar.compound() => 1,
        SpellKind::Rest => 0,
    };
    let mut candidates: Vec<Duration> = Value::ALL
        .iter()
        .flat_map(|&v| (0..=dots).filter_map(move |d| Duration::new(v, d)))
        .filter(|d| d.length().denom() <= 128)
        .collect();
    candidates.sort_by_key(|d| std::cmp::Reverse(d.length()));
    let mut out = Vec::new();
    let mut t = onset + bar.shift();
    let mut room = length;
    while !room.is_zero() {
        let d = candidates
            .iter()
            .copied()
            .find(|d| {
                let l = d.length();
                l <= room
                    && levels.iter().all(|&p| on(t, p) || !crosses(t, t + l, p))
                    && (!bar.compound() || !crosses(t, t + l, beat) || on(l, beat))
            })
            .expect("a 128th always fits on the grid");
        out.push(d);
        t = t + d.length();
        room = room - d.length();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: i64, d: i64) -> Fraction {
        Fraction::new(n, d)
    }

    fn ctx(meter: &str) -> BarContext {
        BarContext::new(meter.parse().unwrap(), None, false)
    }

    fn shown(ds: &[Duration]) -> String {
        ds.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn levels_per_meter() {
        assert_eq!(ctx("4/4").levels()[..3], [f(1, 1), f(1, 2), f(1, 4)]);
        assert_eq!(ctx("3/4").levels()[..3], [f(3, 4), f(1, 4), f(1, 8)]);
        assert_eq!(ctx("6/8").levels()[..3], [f(3, 4), f(3, 8), f(1, 8)]);
        assert_eq!(
            ctx("12/8").levels()[..4],
            [f(3, 2), f(3, 4), f(3, 8), f(1, 8)]
        );
        assert_eq!(*ctx("4/4").levels().last().unwrap(), f(1, 128));
    }

    #[test]
    fn crossing() {
        assert!(crosses(f(1, 4), f(3, 4), f(1, 2)));
        assert!(!crosses(f(1, 4), f(1, 2), f(1, 2)));
        assert!(!crosses(f(0, 1), f(1, 1), f(1, 1)));
    }

    #[test]
    fn section_17() {
        let d = spell(&ctx("4/4"), f(1, 4), f(5, 8), SpellKind::Note).unwrap();
        assert_eq!(shown(&d), "/4 /4.");
    }

    #[test]
    fn errors() {
        let c = ctx("4/4");
        assert_eq!(
            spell(&c, f(0, 1), f(1, 3), SpellKind::Note),
            Err(SpellError::NeedsTuplet)
        );
        assert_eq!(
            spell(&c, f(0, 1), f(0, 1), SpellKind::Note),
            Err(SpellError::Empty)
        );
        assert_eq!(
            spell(&c, f(1, 3), f(1, 4), SpellKind::Note),
            Err(SpellError::OffGrid)
        );
        assert_eq!(
            spell(&c, f(0, 1), f(1, 256), SpellKind::Note),
            Err(SpellError::TooShort)
        );
        assert_eq!(
            spell(&c, f(3, 4), f(1, 2), SpellKind::Note),
            Err(SpellError::PastBarEnd { by: f(1, 4) })
        );
    }
}
