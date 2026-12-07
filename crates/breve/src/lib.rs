//! Parser, model and converters for the Breve music notation.

mod beam;
mod copy;
pub mod edit;
pub mod export;
pub mod import;
pub mod layout;
pub mod lilypond;
pub mod mei;
pub mod midi;
pub mod model;
pub mod musicxml;
pub mod parse;
mod part;
mod percussion;
pub mod print;
pub mod quantise;
mod rebuild;
pub mod scale;
pub mod spell;
mod timeline;
pub mod transpose;
mod upgrade;
pub mod validate;
mod xml;

pub use parse::{ErrorKind, ParseError, parse};
pub use part::{PartError, part};
pub use print::{PrintError, print, print_bars, print_header, print_range, print_staves};
pub use spell::{BarContext, SpellError, SpellKind, spell};
pub use upgrade::upgrade;
pub use validate::{Problem, ProblemKind, validate};

/// The version of the Breve language this library implements.
pub fn language_version() -> &'static str {
    "0.4"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn implements_spec_version() {
        assert_eq!(language_version(), "0.4");
    }
}
