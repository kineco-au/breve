//! Unpitched percussion: places on the staff, their sounds, and hits (section 7).

use std::fmt;
use std::str::FromStr;

use super::{Step, TokenError};

vocabulary!(
    /// A notehead other than the normal one.
    Head, "notehead" {
        X => "x",
        Diamond => "d",
        Triangle => "t",
    }
);

/// A line or space of a percussion staff, named as in the treble clef, with
/// its notehead: `G5x`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Place {
    pub step: Step,
    pub octave: u8,
    pub head: Option<Head>,
}

impl Place {
    pub fn new(step: Step, octave: u8, head: Option<Head>) -> Place {
        Place { step, octave, head }
    }

    /// Diatonic steps from C0.
    pub fn diatonic(self) -> i32 {
        self.octave as i32 * 7 + self.step.index()
    }

    /// Staff steps above the bottom line of a five-line staff (`E4`), or
    /// above the line of a one-line staff (`B4`).
    pub fn loc(self, lines: u8) -> i32 {
        let base = if lines == 1 { 4 * 7 + 6 } else { 4 * 7 + 2 };
        self.diatonic() - base
    }

    /// The place `loc` staff steps above the bottom line (or the one line).
    pub fn at_loc(loc: i32, lines: u8, head: Option<Head>) -> Option<Place> {
        let base = if lines == 1 { 4 * 7 + 6 } else { 4 * 7 + 2 };
        let d = base + loc;
        if !(0..70).contains(&d) {
            return None;
        }
        Some(Place::new(Step::ALL[(d % 7) as usize], (d / 7) as u8, head))
    }

    /// Lowest first, a normal notehead before the others at one height.
    pub fn sort_key(self) -> (i32, usize) {
        (self.diatonic(), self.head.map_or(0, |h| h as usize + 1))
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.step.letter(), self.octave)?;
        if let Some(h) = self.head {
            f.write_str(h.name())?;
        }
        Ok(())
    }
}

impl FromStr for Place {
    type Err = TokenError;

    /// `G5x`, the letter in either case.
    fn from_str(s: &str) -> Result<Place, TokenError> {
        let err = || TokenError::new("place", s);
        let mut chars = s.chars();
        let step = chars
            .next()
            .and_then(|c| Step::from_letter(c.to_ascii_uppercase()))
            .ok_or_else(err)?;
        let octave = chars.next().and_then(|c| c.to_digit(10)).ok_or_else(err)? as u8;
        let rest = chars.as_str();
        let head = if rest.is_empty() {
            None
        } else {
            Some(rest.parse::<Head>().map_err(|_| err())?)
        };
        Ok(Place::new(step, octave, head))
    }
}

vocabulary!(
    /// A sound of General MIDI's percussion map, in its order (notes 35 to 81).
    Sound, "sound" {
        AcousticBassDrum => "acoustic-bass-drum",
        BassDrum => "bass-drum",
        SideStick => "side-stick",
        Snare => "snare",
        HandClap => "hand-clap",
        ElectricSnare => "electric-snare",
        LowFloorTom => "low-floor-tom",
        ClosedHiHat => "closed-hi-hat",
        HighFloorTom => "high-floor-tom",
        PedalHiHat => "pedal-hi-hat",
        LowTom => "low-tom",
        OpenHiHat => "open-hi-hat",
        LowMidTom => "low-mid-tom",
        HighMidTom => "high-mid-tom",
        Crash => "crash",
        HighTom => "high-tom",
        Ride => "ride",
        China => "china",
        RideBell => "ride-bell",
        Tambourine => "tambourine",
        Splash => "splash",
        Cowbell => "cowbell",
        Crash2 => "crash-2",
        Vibraslap => "vibraslap",
        Ride2 => "ride-2",
        HighBongo => "high-bongo",
        LowBongo => "low-bongo",
        MuteHighConga => "mute-high-conga",
        OpenHighConga => "open-high-conga",
        LowConga => "low-conga",
        HighTimbale => "high-timbale",
        LowTimbale => "low-timbale",
        HighAgogo => "high-agogo",
        LowAgogo => "low-agogo",
        Cabasa => "cabasa",
        Maracas => "maracas",
        ShortWhistle => "short-whistle",
        LongWhistle => "long-whistle",
        ShortGuiro => "short-guiro",
        LongGuiro => "long-guiro",
        Claves => "claves",
        HighWoodBlock => "high-wood-block",
        LowWoodBlock => "low-wood-block",
        MuteCuica => "mute-cuica",
        OpenCuica => "open-cuica",
        MuteTriangle => "mute-triangle",
        OpenTriangle => "open-triangle",
    }
);

impl Sound {
    /// Its General MIDI note number.
    pub fn gm(self) -> u8 {
        35 + self as u8
    }

    pub fn from_gm(key: u8) -> Option<Sound> {
        Sound::ALL.get(key.checked_sub(35)? as usize).copied()
    }

    /// Played with the feet on a drum set: voice 2 by convention.
    pub fn is_foot(self) -> bool {
        matches!(
            self,
            Sound::AcousticBassDrum | Sound::BassDrum | Sound::PedalHiHat
        )
    }

    /// Left to ring rather than damped at once.
    pub fn rings(self) -> bool {
        matches!(
            self,
            Sound::Crash
                | Sound::Crash2
                | Sound::China
                | Sound::Splash
                | Sound::Ride
                | Sound::Ride2
                | Sound::RideBell
                | Sound::OpenHiHat
                | Sound::OpenTriangle
                | Sound::Vibraslap
                | Sound::LongWhistle
                | Sound::LongGuiro
        )
    }
}

const fn place(step: Step, octave: u8, head: Option<Head>) -> Place {
    Place { step, octave, head }
}

/// The drum set: the places of a `perc` staff with fixed sounds (section 7).
pub const DRUM_SET: [(Place, Sound); 13] = [
    (place(Step::D, 4, Some(Head::X)), Sound::PedalHiHat),
    (place(Step::F, 4, None), Sound::BassDrum),
    (place(Step::G, 4, None), Sound::LowFloorTom),
    (place(Step::A, 4, None), Sound::HighFloorTom),
    (place(Step::B, 4, None), Sound::LowMidTom),
    (place(Step::C, 5, None), Sound::Snare),
    (place(Step::C, 5, Some(Head::X)), Sound::SideStick),
    (place(Step::D, 5, None), Sound::HighMidTom),
    (place(Step::E, 5, None), Sound::HighTom),
    (place(Step::F, 5, Some(Head::X)), Sound::Ride),
    (place(Step::F, 5, Some(Head::Diamond)), Sound::RideBell),
    (place(Step::G, 5, Some(Head::X)), Sound::ClosedHiHat),
    (place(Step::A, 5, Some(Head::X)), Sound::Crash),
];

/// The fixed sound at a place of a `perc` staff.
pub fn drum_set_sound(place: Place) -> Option<Sound> {
    DRUM_SET.iter().find(|(p, _)| *p == place).map(|(_, s)| *s)
}

/// The fixed place of a sound on a `perc` staff.
pub fn drum_set_place(sound: Sound) -> Option<Place> {
    DRUM_SET.iter().find(|(_, s)| *s == sound).map(|(p, _)| *p)
}

/// One note of a hit: its place, and whether it is an open hi-hat or a ghost note.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Hit {
    pub place: Place,
    /// `!open`: the closed hi-hat played open.
    pub open: bool,
    /// `!ghost`: played softly, drawn in brackets.
    pub ghost: bool,
}

impl Hit {
    pub fn new(place: Place) -> Hit {
        Hit {
            place,
            open: false,
            ghost: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_read_and_show() {
        let p: Place = "g5x".parse().unwrap();
        assert_eq!(p, Place::new(Step::G, 5, Some(Head::X)));
        assert_eq!(p.to_string(), "G5x");
        assert_eq!("F4".parse::<Place>().unwrap().head, None);
        for bad in ["", "H4", "G", "Gx5", "G5q", "G5xx"] {
            assert!(bad.parse::<Place>().is_err(), "{bad}");
        }
    }

    #[test]
    fn locs_count_from_the_bottom_line() {
        assert_eq!("E4".parse::<Place>().unwrap().loc(5), 0);
        assert_eq!("G5x".parse::<Place>().unwrap().loc(5), 9);
        assert_eq!("B4".parse::<Place>().unwrap().loc(1), 0);
        let p = Place::at_loc(9, 5, Some(Head::X)).unwrap();
        assert_eq!(p.to_string(), "G5x");
    }

    #[test]
    fn sounds_are_general_midi() {
        assert_eq!(Sound::ALL.len(), 47);
        assert_eq!(Sound::BassDrum.gm(), 36);
        assert_eq!(Sound::OpenTriangle.gm(), 81);
        assert_eq!(Sound::from_gm(42), Some(Sound::ClosedHiHat));
        assert_eq!(Sound::from_gm(82), None);
        assert_eq!(
            drum_set_sound("C5x".parse().unwrap()),
            Some(Sound::SideStick)
        );
        assert_eq!(drum_set_place(Sound::Crash).unwrap().to_string(), "A5x");
    }
}
