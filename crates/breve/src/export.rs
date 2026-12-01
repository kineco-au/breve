//! Writing a score in a format: the other half of [`crate::import`], shared
//! by the command line and programs built on the library.

use crate::layout::Layout;
use crate::model::Score;
use crate::{PrintError, print};

/// A score format the library writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Breve,
    MusicXml,
    /// Compressed MusicXML.
    Mxl,
    Midi,
    Mei,
}

impl Format {
    pub const ALL: [Format; 5] = [
        Format::Breve,
        Format::MusicXml,
        Format::Mxl,
        Format::Midi,
        Format::Mei,
    ];

    /// By name, as `--to` takes it: `breve`, `musicxml`, `mxl`, `midi`, `mei`.
    pub fn from_name(name: &str) -> Option<Format> {
        Format::ALL
            .into_iter()
            .find(|f| f.name() == name.to_ascii_lowercase())
    }

    /// By a file's extension: `.breve`; `.musicxml`, `.xml`; `.mxl`; `.mid`,
    /// `.midi`; `.mei`.
    pub fn from_extension(ext: &str) -> Option<Format> {
        match ext.to_ascii_lowercase().as_str() {
            "mei" => Some(Format::Mei),
            other => crate::import::Format::from_extension(other).map(Format::from),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Format::Breve => "breve",
            Format::MusicXml => "musicxml",
            Format::Mxl => "mxl",
            Format::Midi => "midi",
            Format::Mei => "mei",
        }
    }

    /// The extension a file of it is given.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Breve => "breve",
            Format::MusicXml => "musicxml",
            Format::Mxl => "mxl",
            Format::Midi => "mid",
            Format::Mei => "mei",
        }
    }

    /// The reader for it, if the library reads it.
    pub fn reader(self) -> Option<crate::import::Format> {
        match self {
            Format::Breve => Some(crate::import::Format::Breve),
            Format::MusicXml => Some(crate::import::Format::MusicXml),
            Format::Mxl => Some(crate::import::Format::Mxl),
            Format::Midi => Some(crate::import::Format::Midi),
            Format::Mei => None,
        }
    }
}

impl From<crate::import::Format> for Format {
    fn from(f: crate::import::Format) -> Format {
        match f {
            crate::import::Format::Breve => Format::Breve,
            crate::import::Format::MusicXml => Format::MusicXml,
            crate::import::Format::Mxl => Format::Mxl,
            crate::import::Format::Midi => Format::Midi,
        }
    }
}

/// A score, or fragment, in `format`, with `layout`'s breaks where the format
/// holds them (MusicXML, `.mxl` and MEI).
pub fn write(score: &Score, layout: &Layout, format: Format) -> Result<Vec<u8>, PrintError> {
    Ok(match format {
        Format::Breve => print(score)?.into_bytes(),
        Format::MusicXml => crate::musicxml::write_laid_out(score, layout).into_bytes(),
        Format::Mxl => crate::musicxml::mxl::write_laid_out(score, layout),
        Format::Midi => crate::midi::write(score, &crate::midi::MidiOptions::default()),
        Format::Mei => {
            crate::mei::write_laid_out(score, &crate::mei::MeiOptions::default(), layout)
                .into_bytes()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_extensions() {
        for f in Format::ALL {
            assert_eq!(Format::from_name(f.name()), Some(f));
            assert_eq!(Format::from_extension(f.extension()), Some(f));
        }
        assert_eq!(Format::from_extension("XML"), Some(Format::MusicXml));
        assert_eq!(Format::from_extension("pdf"), None);
        assert_eq!(Format::Mei.reader(), None);
    }
}
