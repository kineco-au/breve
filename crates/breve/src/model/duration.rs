//! Written note values (section 8).

use std::fmt;
use std::str::FromStr;

use super::{Fraction, TokenError};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Value {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    HundredTwentyEighth,
}

impl Value {
    pub const ALL: [Value; 8] = [
        Value::Whole,
        Value::Half,
        Value::Quarter,
        Value::Eighth,
        Value::Sixteenth,
        Value::ThirtySecond,
        Value::SixtyFourth,
        Value::HundredTwentyEighth,
    ];

    /// The number written after `/`: 1, 2, 4 … 128.
    pub fn denominator(self) -> u32 {
        1 << (self as u32)
    }

    pub fn from_denominator(d: u32) -> Option<Value> {
        Value::ALL.into_iter().find(|v| v.denominator() == d)
    }

    pub fn length(self) -> Fraction {
        Fraction::new(1, self.denominator().into())
    }
}

/// A written value with up to two dots.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Duration {
    value: Value,
    dots: u8,
}

impl Duration {
    /// `None` for more than two dots.
    pub fn new(value: Value, dots: u8) -> Option<Duration> {
        (dots <= 2).then_some(Duration { value, dots })
    }

    pub fn plain(value: Value) -> Duration {
        Duration { value, dots: 0 }
    }

    pub fn value(self) -> Value {
        self.value
    }

    pub fn dots(self) -> u8 {
        self.dots
    }

    /// Length in whole notes, dots included.
    pub fn length(self) -> Fraction {
        let scale = 1i64 << self.dots;
        self.value.length() * Fraction::new(2 * scale - 1, scale)
    }
}

impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "/{}", self.value.denominator())?;
        for _ in 0..self.dots {
            f.write_str(".")?;
        }
        Ok(())
    }
}

impl FromStr for Duration {
    type Err = TokenError;

    /// Reads `/4`, `/8.`, `/2..`.
    fn from_str(s: &str) -> Result<Duration, TokenError> {
        let err = || TokenError::new("duration", s);
        let body = s.strip_prefix('/').ok_or_else(err)?;
        let digits_end = body
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(body.len());
        let (digits, dots) = body.split_at(digits_end);
        if digits.is_empty() || digits.starts_with('0') || !dots.bytes().all(|b| b == b'.') {
            return Err(err());
        }
        let value = digits
            .parse()
            .ok()
            .and_then(Value::from_denominator)
            .ok_or_else(err)?;
        Duration::new(value, dots.len() as u8).ok_or_else(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths() {
        let d = |s: &str| s.parse::<Duration>().unwrap().length();
        assert_eq!(d("/1"), Fraction::ONE);
        assert_eq!(d("/4"), Fraction::new(1, 4));
        assert_eq!(d("/4."), Fraction::new(3, 8));
        assert_eq!(d("/2.."), Fraction::new(7, 8));
        assert_eq!(d("/128"), Fraction::new(1, 128));
    }

    #[test]
    fn parse_and_display_round_trip() {
        for s in [
            "/1", "/2", "/4", "/8", "/16", "/32", "/64", "/128", "/4.", "/2..",
        ] {
            assert_eq!(s.parse::<Duration>().unwrap().to_string(), s);
        }
    }

    #[test]
    fn rejects_malformed_durations() {
        for bad in ["", "4", "/", "/3", "/256", "/04", "/4...", "/4x", "/.4"] {
            assert!(bad.parse::<Duration>().is_err(), "{bad}");
        }
    }
}
