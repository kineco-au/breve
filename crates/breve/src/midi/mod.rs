//! Standard MIDI Files: Breve written as type 1 SMF (story 030) and read back
//! (story 031). How each marking plays is in `docs/midi.md`.

mod perform;
mod read;
mod sounds;
mod write;

use std::collections::BTreeMap;

pub use crate::import::{Import, Skipped};
pub use perform::{Performance, PerformedNote, PerformedStaff, Played};
pub use read::{ReadError, ReadOptions, read};
pub use sounds::{GM_NAMES, default_program};
pub use write::{perform, write};

use crate::model::{BuildError, ExtArg, ExtValue, Extension, Score};
use crate::parse::ErrorKind;

/// What [`write`] takes from its caller.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MidiOptions {
    /// Instrument short name to General MIDI program, 1–128, for instruments
    /// the score's `ext midi program` line does not name.
    pub programs: BTreeMap<String, u8>,
}

/// The `ext midi program` entries of a full score.
pub fn score_programs(score: &Score) -> BTreeMap<String, u8> {
    let Some(ext) = score.header().and_then(|h| h.extension("midi", "program")) else {
        return BTreeMap::new();
    };
    ext.pairs()
        .filter_map(|(name, value)| Some((name.to_owned(), value.parse().ok()?)))
        .collect()
}

/// The program an instrument plays: the score's `ext midi program`, then
/// `options`, then [`default_program`] of its name.
pub fn program_for(score: &Score, options: &MidiOptions, instrument: usize) -> u8 {
    let i = &score.instruments()[instrument];
    if let Some(&p) = score_programs(score).get(&i.short) {
        return p;
    }
    if let Some(&p) = options.programs.get(&i.short) {
        return p;
    }
    let choir = score.instruments().iter().any(|other| {
        other.short != i.short && sounds::is_voice(other.name.as_deref().unwrap_or(&other.short))
    });
    sounds::program_in(i.name.as_deref(), &i.short, choir)
}

/// The `ext midi program` line for these programs, by instrument short name.
pub fn program_extension(programs: &[(String, u8)]) -> Extension {
    Extension::new(
        "midi",
        "program",
        programs
            .iter()
            .map(|(name, p)| ExtArg::pair(name, &p.to_string()))
            .collect(),
    )
}

/// Checks an `ext` line in the `midi` namespace; other namespaces pass. On
/// failure, the index of the value at fault, if any.
pub(crate) fn check_extension(
    ext: &Extension,
    instruments: &[String],
) -> Result<(), (Option<usize>, ErrorKind)> {
    if ext.namespace != "midi" {
        return Ok(());
    }
    if ext.key != "program" {
        return Err((
            None,
            ErrorKind::unknown("midi setting", &ext.key, &["program"]),
        ));
    }
    let mut seen = Vec::new();
    for (i, arg) in ext.args.iter().enumerate() {
        let ExtArg::Pair {
            name,
            value: ExtValue::Word(value),
        } = arg
        else {
            return Err((
                Some(i),
                ErrorKind::Expected {
                    expected: "an instrument and its program, such as Vn=41",
                    found: arg.to_string(),
                },
            ));
        };
        if !instruments.contains(name) {
            return Err((
                Some(i),
                ErrorKind::Build(BuildError::UnknownInstrument(name.clone())),
            ));
        }
        if seen.contains(&name) {
            return Err((Some(i), ErrorKind::ExtensionRepeated(name.clone())));
        }
        seen.push(name);
        if !value.parse::<u8>().is_ok_and(|p| (1..=128).contains(&p)) {
            return Err((
                Some(i),
                ErrorKind::Expected {
                    expected: "a General MIDI program from 1 to 128",
                    found: value.clone(),
                },
            ));
        }
    }
    Ok(())
}
