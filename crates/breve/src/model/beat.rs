//! Items on `tempo:` and `chords:` lines (section 15).

use std::fmt;
use std::str::FromStr;

use super::{Accidental, Step, Text, TokenError};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TempoItem {
    /// `tempo=72`: quarter notes per minute.
    Tempo(u32),
    Text(Text),
    ATempo,
    /// `!ferm`: a fermata on every staff.
    Fermata,
    /// `...tempo=72`: the tempo in force from before a fragment, a reminder.
    Reminder(u32),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ChordItem {
    Symbol(ChordSymbol),
    /// Quoted text, printed and never played: `"N.C."`.
    Text(String),
}

vocabulary!(
    /// A chord quality; a symbol with none is major.
    Quality, "chord quality" {
        Minor => "m",
        Diminished => "dim",
        Augmented => "aug",
        Sixth => "6",
        MinorSixth => "m6",
        Seventh => "7",
        MajorSeventh => "maj7",
        MinorSeventh => "m7",
        MinorMajorSeventh => "mMaj7",
        DiminishedSeventh => "dim7",
        AugmentedSeventh => "aug7",
        HalfDiminished => "m7b5",
        Ninth => "9",
        MajorNinth => "maj9",
        MinorNinth => "m9",
        Eleventh => "11",
        MinorEleventh => "m11",
        Thirteenth => "13",
        MajorThirteenth => "maj13",
        MinorThirteenth => "m13",
        Sus2 => "sus2",
        Sus4 => "sus4",
        Power => "5",
    }
);

vocabulary!(
    /// An alteration after a chord's quality.
    Alteration, "chord alteration" {
        Flat5 => "b5",
        Sharp5 => "#5",
        Flat9 => "b9",
        Sharp9 => "#9",
        Sharp11 => "#11",
        Flat13 => "b13",
        Add9 => "add9",
        Add11 => "add11",
        Add13 => "add13",
        Sus2 => "sus2",
        Sus4 => "sus4",
    }
);

/// A chord root or bass: a letter with an optional sharp or flat.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Root {
    pub step: Step,
    pub accidental: Option<Accidental>,
}

impl Root {
    fn take(s: &str) -> Option<(Root, &str)> {
        let mut chars = s.chars();
        let step = chars
            .next()
            .map(|c| c.to_ascii_uppercase())
            .and_then(Step::from_letter)?;
        let rest = chars.as_str();
        Some(match rest.as_bytes().first() {
            Some(b'#') => (Root::with(step, Accidental::Sharp), &rest[1..]),
            Some(b'b') => (Root::with(step, Accidental::Flat), &rest[1..]),
            _ => (
                Root {
                    step,
                    accidental: None,
                },
                rest,
            ),
        })
    }

    fn with(step: Step, accidental: Accidental) -> Root {
        Root {
            step,
            accidental: Some(accidental),
        }
    }
}

impl fmt::Display for Root {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.step.letter())?;
        if let Some(acc) = self.accidental {
            f.write_str(acc.symbol())?;
        }
        Ok(())
    }
}

/// `G7b9/B`: root, quality, alterations, bass.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ChordSymbol {
    pub root: Root,
    pub quality: Option<Quality>,
    pub alterations: Vec<Alteration>,
    pub bass: Option<Root>,
}

/// The longest word in `words` that starts `s`.
fn longest<T: Copy>(s: &str, words: &[T], name: impl Fn(T) -> &'static str) -> Option<(T, usize)> {
    words
        .iter()
        .copied()
        .filter(|w| s.starts_with(name(*w)))
        .map(|w| (w, name(w).len()))
        .max_by_key(|&(_, len)| len)
}

impl fmt::Display for ChordSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.root)?;
        if let Some(q) = self.quality {
            f.write_str(q.name())?;
        }
        for a in &self.alterations {
            f.write_str(a.name())?;
        }
        if let Some(bass) = self.bass {
            write!(f, "/{bass}")?;
        }
        Ok(())
    }
}

impl FromStr for ChordSymbol {
    type Err = TokenError;

    /// Reads by longest match: `m7b5` is one quality, `Bb5` a B-flat power chord.
    fn from_str(s: &str) -> Result<ChordSymbol, TokenError> {
        let err = || TokenError::new("chord symbol", s);
        let (root, mut rest) = Root::take(s).ok_or_else(err)?;
        let quality = longest(rest, Quality::ALL, Quality::name).map(|(q, n)| {
            rest = &rest[n..];
            q
        });
        let mut alterations = Vec::new();
        while let Some((a, n)) = longest(rest, Alteration::ALL, Alteration::name) {
            alterations.push(a);
            rest = &rest[n..];
        }
        let bass = match rest {
            "" => None,
            _ => {
                let (bass, after) = rest
                    .strip_prefix('/')
                    .and_then(Root::take)
                    .ok_or_else(err)?;
                if !after.is_empty() {
                    return Err(err());
                }
                Some(bass)
            }
        };
        Ok(ChordSymbol {
            root,
            quality,
            alterations,
            bass,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> ChordSymbol {
        s.parse().unwrap()
    }

    #[test]
    fn reads_the_spec_examples() {
        assert_eq!(c("D").quality, None);
        assert_eq!(c("A7").quality, Some(Quality::Seventh));
        let gb = c("G/B");
        assert_eq!(gb.bass.unwrap().step, Step::B);
        assert_eq!(c("D/F#").bass.unwrap().accidental, Some(Accidental::Sharp));
        let g = c("G7b9/B");
        assert_eq!(g.quality, Some(Quality::Seventh));
        assert_eq!(g.alterations, vec![Alteration::Flat9]);
    }

    #[test]
    fn longest_match() {
        assert_eq!(c("Cm7b5").quality, Some(Quality::HalfDiminished));
        assert!(c("Cm7b5").alterations.is_empty());
        assert_eq!(c("Bb5").root.accidental, Some(Accidental::Flat));
        assert_eq!(c("Bb5").quality, Some(Quality::Power));
        assert_eq!(c("CmMaj7").quality, Some(Quality::MinorMajorSeventh));
        assert_eq!(c("Cmaj13").quality, Some(Quality::MajorThirteenth));
        assert_eq!(c("C7sus4").alterations, vec![Alteration::Sus4]);
        assert_eq!(c("Cadd9").quality, None);
        assert_eq!(c("Cadd9").alterations, vec![Alteration::Add9]);
    }

    #[test]
    fn display_round_trips() {
        for s in ["D", "Bbm7", "G7b9/B", "Csus4", "F#m7b5/C", "Eb", "C7#9#11"] {
            assert_eq!(c(s).to_string(), s);
        }
    }

    #[test]
    fn rejects_unknown_symbols() {
        for bad in ["", "H7", "Dmin7", "C/", "C/H", "C69", "C7/Bb/F", "h"] {
            assert!(bad.parse::<ChordSymbol>().is_err(), "{bad}");
        }
    }

    #[test]
    fn roots_and_basses_read_in_either_case() {
        for (written, printed) in [
            ("g/b", "G/B"),
            ("bb7", "Bb7"),
            ("am", "Am"),
            ("f#m7b5/c", "F#m7b5/C"),
            ("c", "C"),
        ] {
            assert_eq!(c(written).to_string(), printed, "{written}");
        }
    }
}
