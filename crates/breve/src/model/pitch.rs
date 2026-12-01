//! Spelled pitches (section 7).

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use super::TokenError;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Step {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl Step {
    pub fn from_letter(c: char) -> Option<Step> {
        Some(match c {
            'C' => Step::C,
            'D' => Step::D,
            'E' => Step::E,
            'F' => Step::F,
            'G' => Step::G,
            'A' => Step::A,
            'B' => Step::B,
            _ => return None,
        })
    }

    pub fn letter(self) -> char {
        match self {
            Step::C => 'C',
            Step::D => 'D',
            Step::E => 'E',
            Step::F => 'F',
            Step::G => 'G',
            Step::A => 'A',
            Step::B => 'B',
        }
    }

    pub const ALL: [Step; 7] = [
        Step::C,
        Step::D,
        Step::E,
        Step::F,
        Step::G,
        Step::A,
        Step::B,
    ];

    /// Position in the octave, C = 0 to B = 6.
    pub fn index(self) -> i32 {
        self as i32
    }

    fn semitone(self) -> i32 {
        [0, 2, 4, 5, 7, 9, 11][self as usize]
    }
}

/// An accidental as written. `Natural` is a forced `n`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Accidental {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl Accidental {
    pub fn alter(self) -> i32 {
        match self {
            Accidental::DoubleFlat => -2,
            Accidental::Flat => -1,
            Accidental::Natural => 0,
            Accidental::Sharp => 1,
            Accidental::DoubleSharp => 2,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Accidental::DoubleFlat => "bb",
            Accidental::Flat => "b",
            Accidental::Natural => "n",
            Accidental::Sharp => "#",
            Accidental::DoubleSharp => "x",
        }
    }

    /// Reads the longest accidental at the start of `s`, returning the rest.
    pub(crate) fn take(s: &str) -> (Option<Accidental>, &str) {
        for acc in [
            Accidental::DoubleFlat,
            Accidental::Flat,
            Accidental::Natural,
            Accidental::Sharp,
            Accidental::DoubleSharp,
        ] {
            if let Some(rest) = s.strip_prefix(acc.symbol()) {
                return (Some(acc), rest);
            }
        }
        (None, s)
    }
}

/// A pitch spelled in full: letter, accidental as written, octave 0–9.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Pitch {
    step: Step,
    accidental: Option<Accidental>,
    octave: u8,
}

impl Pitch {
    /// `None` if the octave is above 9.
    pub fn new(step: Step, accidental: Option<Accidental>, octave: u8) -> Option<Pitch> {
        (octave <= 9).then_some(Pitch {
            step,
            accidental,
            octave,
        })
    }

    pub fn step(self) -> Step {
        self.step
    }

    pub fn accidental(self) -> Option<Accidental> {
        self.accidental
    }

    pub fn octave(self) -> u8 {
        self.octave
    }

    /// Semitone number with middle C (`C4`) at 60.
    pub fn semitone(self) -> i32 {
        (i32::from(self.octave) + 1) * 12
            + self.step.semitone()
            + self.accidental.map_or(0, Accidental::alter)
    }

    /// Orders by sounding pitch, then by staff position (`B#3` before `C4`).
    pub fn cmp_pitch(self, other: Pitch) -> Ordering {
        self.semitone()
            .cmp(&other.semitone())
            .then(self.diatonic().cmp(&other.diatonic()))
    }

    fn diatonic(self) -> i32 {
        i32::from(self.octave) * 7 + self.step.index()
    }
}

impl fmt::Display for Pitch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.step.letter())?;
        if let Some(acc) = self.accidental {
            f.write_str(acc.symbol())?;
        }
        write!(f, "{}", self.octave)
    }
}

impl FromStr for Pitch {
    type Err = TokenError;

    fn from_str(s: &str) -> Result<Pitch, TokenError> {
        let err = || TokenError::new("pitch", s);
        let mut chars = s.chars();
        let step = chars.next().and_then(Step::from_letter).ok_or_else(err)?;
        let (accidental, rest) = Accidental::take(chars.as_str());
        let mut digits = rest.chars();
        let octave = match (digits.next(), digits.next()) {
            (Some(d), None) if d.is_ascii_digit() => d as u8 - b'0',
            _ => return Err(err()),
        };
        Pitch::new(step, accidental, octave).ok_or_else(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Pitch {
        s.parse().unwrap()
    }

    #[test]
    fn parses_every_form_in_section_7() {
        assert_eq!(p("C4"), Pitch::new(Step::C, None, 4).unwrap());
        assert_eq!(p("F#5").accidental(), Some(Accidental::Sharp));
        assert_eq!(p("Bb3").accidental(), Some(Accidental::Flat));
        assert_eq!(p("Fx5").accidental(), Some(Accidental::DoubleSharp));
        assert_eq!(p("Ebb4").accidental(), Some(Accidental::DoubleFlat));
        assert_eq!(p("Gn4").accidental(), Some(Accidental::Natural));
        assert_eq!(p("Bbb3").accidental(), Some(Accidental::DoubleFlat));
    }

    #[test]
    fn rejects_malformed_pitches() {
        for bad in ["", "C", "c4", "H4", "C10", "C#", "C4#", "Cy4", "#4"] {
            assert!(bad.parse::<Pitch>().is_err(), "{bad}");
        }
    }

    #[test]
    fn displays_as_written() {
        for s in ["C4", "F#5", "Bb3", "Fx5", "Ebb4", "Gn4", "A0", "C9"] {
            assert_eq!(p(s).to_string(), s);
        }
    }

    #[test]
    fn semitones() {
        assert_eq!(p("C4").semitone(), 60);
        assert_eq!(p("A4").semitone(), 69);
        assert_eq!(p("B#3").semitone(), p("C4").semitone());
        assert_eq!(p("Ebb4").semitone(), p("D4").semitone());
        assert_eq!(p("Gn4").semitone(), p("G4").semitone());
    }

    #[test]
    fn orders_by_pitch_then_spelling() {
        assert_eq!(p("C4").cmp_pitch(p("E4")), Ordering::Less);
        assert_eq!(p("B#3").cmp_pitch(p("C4")), Ordering::Less);
        assert_eq!(p("Gb4").cmp_pitch(p("F#4")), Ordering::Greater);
        assert_eq!(p("D4").cmp_pitch(p("D4")), Ordering::Equal);
    }
}
