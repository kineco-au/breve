//! MusicXML 4.0: Breve written as `score-partwise` (story 020) and read back
//! (story 021), and compressed as `.mxl` (story 022). How each construct maps is in `docs/musicxml.md`.

pub mod mxl;
pub mod read;
mod write;

pub use read::{Import, ReadError, Skipped, read};
pub use write::{write, write_laid_out};
