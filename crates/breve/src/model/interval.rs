//! Intervals, for transposing instruments (section 4, `sounds=`).

use std::fmt;
use std::str::FromStr;

use super::{Accidental, Key, Pitch, Step, TokenError};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum IntervalQuality {
    Perfect,
    Major,
    Minor,
    Augmented,
    Diminished,
}

impl IntervalQuality {
    fn letter(self) -> char {
        match self {
            IntervalQuality::Perfect => 'P',
            IntervalQuality::Major => 'M',
            IntervalQuality::Minor => 'm',
            IntervalQuality::Augmented => 'A',
            IntervalQuality::Diminished => 'd',
        }
    }
}

/// A signed interval: `-M2` sounds a major second below what is written.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Interval {
    up: bool,
    quality: IntervalQuality,
    /// 1 for a unison, 8 for an octave, 9 for a ninth.
    number: u8,
}

/// Unisons, fourths, fifths and their compounds take perfect qualities.
fn is_perfect_kind(number: u8) -> bool {
    matches!((number - 1) % 7, 0 | 3 | 4)
}

impl Interval {
    /// `None` for a number outside 1–22 (three octaves) or a quality the
    /// number cannot take (`M5`, `P3`).
    pub fn new(up: bool, quality: IntervalQuality, number: u8) -> Option<Interval> {
        if !(1..=22).contains(&number) {
            return None;
        }
        let fits = match quality {
            IntervalQuality::Perfect => is_perfect_kind(number),
            IntervalQuality::Major | IntervalQuality::Minor => !is_perfect_kind(number),
            IntervalQuality::Augmented | IntervalQuality::Diminished => true,
        };
        fits.then_some(Interval {
            up,
            quality,
            number,
        })
    }

    /// The interval of `steps` letters and `semitones` (MusicXML's `diatonic`
    /// and `chromatic`, octaves included); `None` if no quality fits.
    pub fn from_steps(steps: i32, semitones: i32) -> Option<Interval> {
        let up = steps > 0 || (steps == 0 && semitones >= 0);
        let (steps, semitones) = if up {
            (steps, semitones)
        } else {
            (-steps, -semitones)
        };
        let number = u8::try_from(steps + 1).ok()?;
        let simple = steps % 7;
        let base = [0, 2, 4, 5, 7, 9, 11][simple as usize] + 12 * (steps / 7);
        let perfect = is_perfect_kind(number);
        let quality = match (semitones - base, perfect) {
            (0, true) => IntervalQuality::Perfect,
            (0, false) => IntervalQuality::Major,
            (-1, false) => IntervalQuality::Minor,
            (1, _) => IntervalQuality::Augmented,
            (-1, true) | (-2, false) => IntervalQuality::Diminished,
            _ => return None,
        };
        Interval::new(up, quality, number)
    }

    pub fn is_up(self) -> bool {
        self.up
    }

    /// The same interval in the other direction.
    pub fn inverted(self) -> Interval {
        Interval {
            up: !self.up,
            ..self
        }
    }

    /// Letter steps, signed: `-M2` is −1.
    pub fn steps(self) -> i32 {
        let steps = i32::from(self.number) - 1;
        if self.up { steps } else { -steps }
    }

    /// Semitones, signed: `-M2` is −2, `-M9` −14.
    pub fn semitones(self) -> i32 {
        let simple = (i32::from(self.number) - 1) % 7;
        let octaves = (i32::from(self.number) - 1) / 7;
        let base = [0, 2, 4, 5, 7, 9, 11][simple as usize] + 12 * octaves;
        let adjust = match (self.quality, is_perfect_kind(self.number)) {
            (IntervalQuality::Perfect | IntervalQuality::Major, _) => 0,
            (IntervalQuality::Minor, _) => -1,
            (IntervalQuality::Augmented, _) => 1,
            (IntervalQuality::Diminished, true) => -1,
            (IntervalQuality::Diminished, false) => -2,
        };
        let size = base + adjust;
        if self.up { size } else { -size }
    }
}

impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.up { '+' } else { '-' };
        write!(f, "{sign}{}{}", self.quality.letter(), self.number)
    }
}

impl FromStr for Interval {
    type Err = TokenError;

    /// `-M2`, `+P8`: a sign, a quality and a number.
    fn from_str(s: &str) -> Result<Interval, TokenError> {
        let err = || TokenError::new("interval", s);
        let mut chars = s.chars();
        let up = match chars.next() {
            Some('+') => true,
            Some('-') => false,
            _ => return Err(err()),
        };
        let quality = match chars.next() {
            Some('P') => IntervalQuality::Perfect,
            Some('M') => IntervalQuality::Major,
            Some('m') => IntervalQuality::Minor,
            Some('A') => IntervalQuality::Augmented,
            Some('d') => IntervalQuality::Diminished,
            _ => return Err(err()),
        };
        let number: u8 = chars.as_str().parse().map_err(|_| err())?;
        Interval::new(up, quality, number).ok_or_else(err)
    }
}

const STEPS: [Step; 7] = [
    Step::C,
    Step::D,
    Step::E,
    Step::F,
    Step::G,
    Step::A,
    Step::B,
];

impl Pitch {
    /// Moves the letter by the interval's steps and makes up its semitones
    /// with an accidental, so the spelling follows the interval. `None` if
    /// that needs more than a double sharp or flat, or leaves octaves 0–9.
    pub fn transpose(self, by: Interval) -> Option<Pitch> {
        self.shift(by.steps(), by.semitones())
    }

    /// Moves the letter by `steps` and the sound by `semitones`.
    pub(crate) fn shift(self, steps: i32, semitones: i32) -> Option<Pitch> {
        let index = i32::from(self.octave()) * 7 + self.step().index() + steps;
        let (octave, step) = (index.div_euclid(7), STEPS[index.rem_euclid(7) as usize]);
        let octave = u8::try_from(octave).ok()?;
        let natural = Pitch::new(step, None, octave)?;
        let alter = self.semitone() + semitones - natural.semitone();
        let accidental = match alter {
            -2 => Some(Accidental::DoubleFlat),
            -1 => Some(Accidental::Flat),
            0 => None,
            1 => Some(Accidental::Sharp),
            2 => Some(Accidental::DoubleSharp),
            _ => return None,
        };
        Pitch::new(step, accidental, octave)
    }
}

impl Key {
    /// The key a staff transposed by `by` is written in, re-spelled as the
    /// key with the fewest accidentals when the plain spelling has more than
    /// seven (C♯ major up a major second is D♯, written E♭).
    pub fn transpose(self, by: Interval) -> Key {
        self.transposed(by).0
    }

    /// The transposed key, with the letter steps and semitones its notes move
    /// by: the interval's, but with the letter following a re-spelled key.
    pub(crate) fn transposed(self, by: Interval) -> (Key, i32, i32) {
        let tonic = Pitch::new(self.tonic(), self.accidental(), 4).expect("octave 4");
        let (steps, semitones) = (by.steps(), by.semitones());
        let Some(moved) = tonic
            .shift(steps, semitones)
            .or_else(|| tonic.shift(steps + 1, semitones))
            .or_else(|| tonic.shift(steps - 1, semitones))
        else {
            return (self, steps, semitones);
        };
        let direct = Key::new(moved.step(), moved.accidental(), self.is_minor())
            .filter(|k| k.fifths().abs() <= 7);
        let letters =
            |key: Key| (key.tonic().index() - tonic.step().index() - steps + 3).rem_euclid(7) - 3;
        if let Some(key) = direct {
            return (key, steps + letters(key), semitones);
        }
        let key = {
            let class = moved.semitone().rem_euclid(12);
            Key::COMMON
                .iter()
                .filter_map(|k| k.parse::<Key>().ok())
                .filter(|k| k.is_minor() == self.is_minor())
                .filter(|k| {
                    Pitch::new(k.tonic(), k.accidental(), 4)
                        .is_some_and(|p| p.semitone().rem_euclid(12) == class)
                })
                .min_by_key(|k| k.fifths().abs())
                .expect("every pitch class has a common key")
        };
        (key, steps + letters(key), semitones)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i(s: &str) -> Interval {
        s.parse().unwrap()
    }

    fn p(s: &str) -> Pitch {
        s.parse().unwrap()
    }

    #[test]
    fn intervals_read_and_measure() {
        for (s, steps, semis) in [
            ("-M2", -1, -2),
            ("-M9", -8, -14),
            ("-P5", -4, -7),
            ("-M6", -5, -9),
            ("+P8", 7, 12),
            ("-P8", -7, -12),
            ("+m3", 2, 3),
            ("+A4", 3, 6),
            ("-d5", -4, -6),
            ("+P1", 0, 0),
        ] {
            let interval = i(s);
            assert_eq!(
                (interval.steps(), interval.semitones()),
                (steps, semis),
                "{s}"
            );
            assert_eq!(interval.to_string(), s);
        }
        for s in ["-M2", "-M9", "-P5", "+P8", "+m3", "+A4", "-d5", "+P1"] {
            let i = i(s);
            assert_eq!(
                Interval::from_steps(i.steps(), i.semitones()),
                Some(i),
                "{s}"
            );
        }
        for bad in ["M2", "-P2", "-M5", "-m4", "+P0", "-X2", "-M", "", "+P29"] {
            assert!(bad.parse::<Interval>().is_err(), "{bad}");
        }
    }

    #[test]
    fn pitches_keep_their_spelling() {
        let up = |s: &str, by: &str| p(s).transpose(i(by)).unwrap().to_string();
        assert_eq!(up("C5", "+M2"), "D5");
        assert_eq!(up("E5", "+M2"), "F#5");
        assert_eq!(up("Bb4", "+M2"), "C5");
        assert_eq!(up("C4", "-M6"), "Eb3");
        assert_eq!(up("F#4", "+M2"), "G#4");
        assert_eq!(up("B#4", "+M2"), "Cx5");
        assert_eq!(up("C5", "+M9"), "D6");
        assert!(p("Bx4").transpose(i("+A2")).is_none());
    }

    #[test]
    fn keys_move_and_respell() {
        let up = |k: &str, by: &str| k.parse::<Key>().unwrap().transpose(i(by)).to_string();
        assert_eq!(up("C", "+M2"), "D");
        assert_eq!(up("Bb", "+M2"), "C");
        assert_eq!(up("Am", "+M2"), "Bm");
        assert_eq!(up("Eb", "+M6"), "C");
        assert_eq!(up("C#", "+M2"), "Eb");
        assert_eq!(up("E", "+M2"), "F#");
        let (key, steps, semis) = "C#".parse::<Key>().unwrap().transposed(i("+M2"));
        assert_eq!((key.to_string(), steps, semis), ("Eb".into(), 2, 2));
        assert_eq!(p("E#4").shift(steps, semis).unwrap().to_string(), "G4");
    }
}
