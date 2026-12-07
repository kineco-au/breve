//! Keys, meters and clefs (sections 4 and 5).

use std::fmt;
use std::str::FromStr;

use super::{Accidental, Fraction, Step, TokenError, Value};

/// A major or minor key: `D`, `Bb`, `F#m`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Key {
    tonic: Step,
    accidental: Option<Accidental>,
    minor: bool,
}

impl Key {
    /// The keys with up to seven sharps or flats, majors then minors.
    pub const COMMON: &'static [&'static str] = &[
        "C", "G", "D", "A", "E", "B", "F#", "C#", "F", "Bb", "Eb", "Ab", "Db", "Gb", "Cb", "Am",
        "Em", "Bm", "F#m", "C#m", "G#m", "D#m", "A#m", "Dm", "Gm", "Cm", "Fm", "Bbm", "Ebm", "Abm",
    ];

    /// `None` unless the accidental is absent, a sharp or a flat.
    pub fn new(tonic: Step, accidental: Option<Accidental>, minor: bool) -> Option<Key> {
        matches!(
            accidental,
            None | Some(Accidental::Sharp | Accidental::Flat)
        )
        .then_some(Key {
            tonic,
            accidental,
            minor,
        })
    }

    pub fn tonic(self) -> Step {
        self.tonic
    }

    pub fn accidental(self) -> Option<Accidental> {
        self.accidental
    }

    pub fn is_minor(self) -> bool {
        self.minor
    }

    /// Position on the circle of fifths: sharps positive, flats negative.
    pub fn fifths(self) -> i32 {
        let natural = match self.tonic {
            Step::F => -1,
            Step::C => 0,
            Step::G => 1,
            Step::D => 2,
            Step::A => 3,
            Step::E => 4,
            Step::B => 5,
        };
        let alter = match self.accidental {
            Some(Accidental::Sharp) => 7,
            Some(Accidental::Flat) => -7,
            _ => 0,
        };
        natural + alter - if self.minor { 3 } else { 0 }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.tonic.letter())?;
        if let Some(acc) = self.accidental {
            f.write_str(acc.symbol())?;
        }
        if self.minor {
            f.write_str("m")?;
        }
        Ok(())
    }
}

impl FromStr for Key {
    type Err = TokenError;

    fn from_str(s: &str) -> Result<Key, TokenError> {
        let err = || TokenError::new("key", s);
        let mut chars = s.chars();
        let tonic = chars.next().and_then(Step::from_letter).ok_or_else(err)?;
        let rest = chars.as_str();
        let (accidental, rest) = match rest.as_bytes().first() {
            Some(b'#') => (Some(Accidental::Sharp), &rest[1..]),
            Some(b'b') => (Some(Accidental::Flat), &rest[1..]),
            _ => (None, rest),
        };
        let minor = match rest {
            "" => false,
            "m" => true,
            _ => return Err(err()),
        };
        Key::new(tonic, accidental, minor).ok_or_else(err)
    }
}

/// A time signature: `count` beats of `unit`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Meter {
    count: u32,
    unit: Value,
}

impl Meter {
    /// `None` for a count of zero.
    pub fn new(count: u32, unit: Value) -> Option<Meter> {
        (count > 0).then_some(Meter { count, unit })
    }

    pub fn count(self) -> u32 {
        self.count
    }

    pub fn unit(self) -> Value {
        self.unit
    }

    /// Length of a full bar in whole notes.
    pub fn bar_length(self) -> Fraction {
        Fraction::new(self.count.into(), self.unit.denominator().into())
    }

    /// Length of one beat in whole notes: one unit of the denominator (section 15).
    pub fn beat_length(self) -> Fraction {
        self.unit.length()
    }
}

impl fmt::Display for Meter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.count, self.unit.denominator())
    }
}

impl FromStr for Meter {
    type Err = TokenError;

    fn from_str(s: &str) -> Result<Meter, TokenError> {
        let err = || TokenError::new("meter", s);
        let (count, unit) = s.split_once('/').ok_or_else(err)?;
        let number = |p: &str| {
            if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) {
                p.parse::<u32>().ok()
            } else {
                None
            }
        };
        let count = number(count).ok_or_else(err)?;
        let unit = number(unit)
            .and_then(Value::from_denominator)
            .ok_or_else(err)?;
        Meter::new(count, unit).ok_or_else(err)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Clef {
    Treble,
    Bass,
    Alto,
    Tenor,
    /// Five-line percussion: the drum set (section 7).
    Perc,
    /// One-line percussion.
    Perc1,
}

impl Clef {
    pub const ALL: [Clef; 6] = [
        Clef::Treble,
        Clef::Bass,
        Clef::Alto,
        Clef::Tenor,
        Clef::Perc,
        Clef::Perc1,
    ];
    pub const NAMES: &'static [&'static str] =
        &["treble", "bass", "alto", "tenor", "perc", "perc1"];

    pub fn is_percussion(self) -> bool {
        matches!(self, Clef::Perc | Clef::Perc1)
    }

    /// Staff lines drawn.
    pub fn lines(self) -> u8 {
        if self == Clef::Perc1 { 1 } else { 5 }
    }

    pub fn name(self) -> &'static str {
        match self {
            Clef::Treble => "treble",
            Clef::Bass => "bass",
            Clef::Alto => "alto",
            Clef::Tenor => "tenor",
            Clef::Perc => "perc",
            Clef::Perc1 => "perc1",
        }
    }
}

impl fmt::Display for Clef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Clef {
    type Err = TokenError;

    fn from_str(s: &str) -> Result<Clef, TokenError> {
        Clef::ALL
            .into_iter()
            .find(|c| c.name() == s)
            .ok_or_else(|| TokenError::new("clef", s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        for s in ["C", "D", "Bb", "F#", "Bm", "F#m", "Ebm"] {
            assert_eq!(s.parse::<Key>().unwrap().to_string(), s);
        }
        assert!("Bbm".parse::<Key>().unwrap().is_minor());
        for k in Key::COMMON {
            assert_eq!(k.parse::<Key>().unwrap().to_string(), *k);
        }
        for bad in ["", "H", "Cx", "Cbb", "Cmaj", "c", "Dn"] {
            assert!(bad.parse::<Key>().is_err(), "{bad}");
        }
    }

    #[test]
    fn meters() {
        let m: Meter = "6/8".parse().unwrap();
        assert_eq!(m.bar_length(), Fraction::new(3, 4));
        assert_eq!(m.beat_length(), Fraction::new(1, 8));
        assert_eq!("3/4".parse::<Meter>().unwrap().to_string(), "3/4");
        for bad in ["", "4", "0/4", "4/3", "4/", "/4", "a/4", "4/4/4"] {
            assert!(bad.parse::<Meter>().is_err(), "{bad}");
        }
    }

    #[test]
    fn clefs() {
        for clef in Clef::ALL {
            assert_eq!(clef.name().parse::<Clef>(), Ok(clef));
        }
        assert_eq!(Clef::NAMES, Clef::ALL.map(Clef::name));
        assert!("Treble".parse::<Clef>().is_err());
    }
}
