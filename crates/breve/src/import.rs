//! What an importer returns: the score, and what of the file it could not
//! hold, shaped into a report (story 024).

use crate::model::Score;

#[derive(Debug)]
pub struct Import {
    pub score: Score,
    pub skipped: Vec<Skipped>,
    /// Breaks the file gives, which Breve does not hold.
    pub layout: crate::layout::Layout,
}

/// Something in the file that Breve cannot hold, and where it was.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Skipped {
    /// The format's element or event, or a short description of what was dropped.
    pub element: String,
    /// The Breve bar number.
    pub bar: Option<u32>,
    /// The Breve staff label.
    pub staff: Option<String>,
    pub kind: Kind,
}

/// Whether what was dropped is heard or read, or only placement.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Something that sounds or is read: a wedge with no end, a microtone.
    Music,
    /// Placement and spacing only: `<print>`, `<defaults>`, stems, beams.
    Layout,
}

/// Where one dropped thing was.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Place {
    pub bar: Option<u32>,
    pub staff: Option<String>,
}

/// One kind of music dropped, how often, and where.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Group {
    pub element: String,
    pub count: usize,
    pub places: Vec<Place>,
}

/// What an import dropped: music grouped by element, in the order each was
/// first met, and layout counted only.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Report {
    pub groups: Vec<Group>,
    pub layout: Vec<(String, usize)>,
}

impl Report {
    /// Shapes a skipped list.
    pub fn of(skipped: &[Skipped]) -> Report {
        let mut report = Report::default();
        for s in skipped {
            match s.kind {
                Kind::Music => {
                    let place = Place {
                        bar: s.bar,
                        staff: s.staff.clone(),
                    };
                    match report.groups.iter_mut().find(|g| g.element == s.element) {
                        Some(g) => {
                            g.count += 1;
                            if !g.places.contains(&place) {
                                g.places.push(place);
                            }
                        }
                        None => report.groups.push(Group {
                            element: s.element.clone(),
                            count: 1,
                            places: vec![place],
                        }),
                    }
                }
                Kind::Layout => match report.layout.iter_mut().find(|(e, _)| *e == s.element) {
                    Some((_, n)) => *n += 1,
                    None => report.layout.push((s.element.clone(), 1)),
                },
            }
        }
        report
    }

    /// How many music things were dropped.
    pub fn music(&self) -> usize {
        self.groups.iter().map(|g| g.count).sum()
    }

    /// How many layout elements were not kept.
    pub fn layout_count(&self) -> usize {
        self.layout.iter().map(|(_, n)| n).sum()
    }

    /// A line or two: `3 × wedge (bars 4, 9, 12 on Vn); 41 layout elements
    /// not kept`, or `nothing was dropped`.
    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = self.groups.iter().map(Group::summary).collect();
        match self.layout_count() {
            0 => {}
            1 => parts.push("1 layout element not kept".to_owned()),
            n => parts.push(format!("{n} layout elements not kept")),
        }
        if parts.is_empty() {
            "nothing was dropped".to_owned()
        } else {
            parts.join("; ")
        }
    }
}

impl Group {
    /// `2 × fermata (bars 4, 9 on Vn)`; places beyond five are counted.
    pub fn summary(&self) -> String {
        let bars: Vec<u32> = self.places.iter().filter_map(|p| p.bar).collect();
        let mut staves: Vec<&str> = Vec::new();
        for p in &self.places {
            if let Some(s) = p.staff.as_deref()
                && !staves.contains(&s)
            {
                staves.push(s);
            }
        }
        let mut place = String::new();
        if !bars.is_empty() {
            let mut shown: Vec<String> = bars.iter().take(5).map(u32::to_string).collect();
            if bars.len() > 5 {
                shown.push(format!("{} more", bars.len() - 5));
            }
            let word = if bars.len() == 1 { "bar" } else { "bars" };
            place = format!("{word} {}", shown.join(", "));
        }
        if !staves.is_empty() {
            let on = staves.join(", ");
            place = if place.is_empty() {
                on
            } else {
                format!("{place} on {on}")
            };
        }
        if place.is_empty() {
            format!("{} × {}", self.count, self.element)
        } else {
            format!("{} × {} ({place})", self.count, self.element)
        }
    }
}

impl Import {
    pub fn report(&self) -> Report {
        Report::of(&self.skipped)
    }
}

/// A score format the library reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Breve,
    MusicXml,
    /// Compressed MusicXML.
    Mxl,
    Midi,
    LilyPond,
}

impl Format {
    pub const ALL: [Format; 5] = [
        Format::Breve,
        Format::MusicXml,
        Format::Mxl,
        Format::Midi,
        Format::LilyPond,
    ];

    /// By name, as `--from` takes it: `breve`, `musicxml`, `mxl`, `midi`,
    /// `lilypond`.
    pub fn from_name(name: &str) -> Option<Format> {
        Format::ALL
            .into_iter()
            .find(|f| f.name() == name.to_ascii_lowercase())
    }

    pub fn name(self) -> &'static str {
        match self {
            Format::Breve => "breve",
            Format::MusicXml => "musicxml",
            Format::Mxl => "mxl",
            Format::Midi => "midi",
            Format::LilyPond => "lilypond",
        }
    }

    /// The writer for it, if the library writes it.
    pub fn writer(self) -> Option<crate::export::Format> {
        match self {
            Format::Breve => Some(crate::export::Format::Breve),
            Format::MusicXml => Some(crate::export::Format::MusicXml),
            Format::Mxl => Some(crate::export::Format::Mxl),
            Format::Midi => Some(crate::export::Format::Midi),
            Format::LilyPond => None,
        }
    }

    /// By a file's extension: `.breve`; `.musicxml`, `.xml`; `.mxl`; `.mid`,
    /// `.midi`; `.ly`.
    pub fn from_extension(ext: &str) -> Option<Format> {
        match ext.to_ascii_lowercase().as_str() {
            "breve" => Some(Format::Breve),
            "musicxml" | "xml" => Some(Format::MusicXml),
            "mxl" => Some(Format::Mxl),
            "mid" | "midi" => Some(Format::Midi),
            "ly" => Some(Format::LilyPond),
            _ => None,
        }
    }
}

/// Why a file did not read.
#[derive(Debug)]
pub enum ImportError {
    Breve(Vec<crate::ParseError>),
    MusicXml(crate::musicxml::ReadError),
    Midi(crate::midi::ReadError),
    LilyPond(crate::lilypond::ReadError),
    /// Text formats must be UTF-8.
    NotText,
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Breve(errors) => {
                let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
                f.write_str(&shown.join("\n"))
            }
            ImportError::MusicXml(e) => write!(f, "{e}"),
            ImportError::Midi(e) => write!(f, "{e}"),
            ImportError::LilyPond(e) => write!(f, "{e}"),
            ImportError::NotText => f.write_str("the file is not UTF-8 text"),
        }
    }
}

impl std::error::Error for ImportError {}

/// A file's bytes read as a score; Breve reads with nothing skipped. Zipped
/// bytes given as MusicXML are read as `.mxl`.
pub fn read(bytes: &[u8], format: Format) -> Result<Import, ImportError> {
    read_with(bytes, format, &|_| None)
}

/// As [`read`], with the files a LilyPond file includes read by name through
/// `includes`.
pub fn read_with(
    bytes: &[u8],
    format: Format,
    includes: &dyn Fn(&str) -> Option<String>,
) -> Result<Import, ImportError> {
    let text = || std::str::from_utf8(bytes).map_err(|_| ImportError::NotText);
    match format {
        Format::Breve => crate::parse(text()?)
            .map(|score| Import {
                score,
                skipped: Vec::new(),
                layout: Default::default(),
            })
            .map_err(ImportError::Breve),
        Format::MusicXml if crate::musicxml::mxl::is_zip(bytes) => read(bytes, Format::Mxl),
        Format::LilyPond => {
            crate::lilypond::read_with(text()?, includes).map_err(ImportError::LilyPond)
        }
        Format::MusicXml => crate::musicxml::read(text()?).map_err(ImportError::MusicXml),
        Format::Mxl => crate::musicxml::mxl::read(bytes).map_err(ImportError::MusicXml),
        Format::Midi => crate::midi::read(bytes, &crate::midi::ReadOptions::default())
            .map_err(ImportError::Midi),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_come_from_extensions_and_read() {
        assert_eq!(Format::from_extension("XML"), Some(Format::MusicXml));
        assert_eq!(Format::from_extension("midi"), Some(Format::Midi));
        assert_eq!(Format::from_extension("MXL"), Some(Format::Mxl));
        assert_eq!(Format::from_extension("pdf"), None);
        let ok = read(b"bar 1 key=C meter=4/4\nVn: C5/1\n", Format::Breve).unwrap();
        assert_eq!(ok.report().summary(), "nothing was dropped");
        assert!(ok.skipped.is_empty());
        assert!(matches!(
            read(b"Vn: !", Format::Breve),
            Err(ImportError::Breve(_))
        ));
        assert!(matches!(
            read(&[0xff, 0xfe], Format::MusicXml),
            Err(ImportError::NotText)
        ));
        assert!(matches!(
            read(b"junk", Format::Midi),
            Err(ImportError::Midi(_))
        ));
    }
}

#[cfg(test)]
mod report_tests {
    use super::*;

    fn s(element: &str, bar: Option<u32>, staff: Option<&str>, kind: Kind) -> Skipped {
        Skipped {
            element: element.into(),
            bar,
            staff: staff.map(Into::into),
            kind,
        }
    }

    #[test]
    fn music_is_grouped_in_order_and_layout_counted() {
        let r = Report::of(&[
            s("wedge", Some(4), Some("Vn"), Kind::Music),
            s("print", None, None, Kind::Layout),
            s("microtone", Some(7), Some("Fl"), Kind::Music),
            s("wedge", Some(9), Some("Vn"), Kind::Music),
            s("wedge", Some(9), Some("Vn"), Kind::Music),
            s("stem", None, None, Kind::Layout),
            s("print", None, None, Kind::Layout),
        ]);
        assert_eq!(
            r.groups
                .iter()
                .map(|g| (g.element.as_str(), g.count, g.places.len()))
                .collect::<Vec<_>>(),
            [("wedge", 3, 2), ("microtone", 1, 1)]
        );
        assert_eq!(r.layout, [("print".to_owned(), 2), ("stem".to_owned(), 1)]);
        assert_eq!((r.music(), r.layout_count()), (4, 3));
        assert_eq!(
            r.summary(),
            "3 × wedge (bars 4, 9 on Vn); 1 × microtone (bar 7 on Fl); 3 layout elements not kept"
        );
    }

    #[test]
    fn summaries_for_none_layout_only_and_many_places() {
        assert_eq!(Report::default().summary(), "nothing was dropped");
        let layout = Report::of(&[s("print", None, None, Kind::Layout)]);
        assert_eq!(layout.summary(), "1 layout element not kept");
        let many: Vec<Skipped> = (1..=7)
            .map(|b| s("cue note", Some(b), None, Kind::Music))
            .collect();
        assert_eq!(
            Report::of(&many).summary(),
            "7 × cue note (bars 1, 2, 3, 4, 5, 2 more)"
        );
        let unplaced = Report::of(&[s("credit", None, None, Kind::Music)]);
        assert_eq!(unplaced.summary(), "1 × credit");
    }
}
