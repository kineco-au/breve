//! The library of scores (`library/`) as the test set for real music: every piece
//! reads, validates, prints unchanged and writes every format.

use std::fs;
use std::path::PathBuf;

fn library() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../library");
    let mut out: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "breve"))
        .map(|p| {
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            (name, fs::read_to_string(&p).unwrap())
        })
        .collect();
    out.sort();
    assert!(out.len() >= 15, "the library is there: {}", out.len());
    out
}

#[test]
fn every_piece_reads_validates_and_prints_unchanged() {
    for (name, text) in library() {
        let score = breve::parse(&text).unwrap_or_else(|e| panic!("{name}: {}", e[0]));
        assert!(
            breve::validate(&score).is_empty(),
            "{name}: {:?}",
            breve::validate(&score)
        );
        let header = score
            .header()
            .unwrap_or_else(|| panic!("{name}: a full score"));
        assert!(
            header.title.is_some() && header.composer.is_some(),
            "{name}: titled"
        );
        let printed = breve::print(&score).unwrap();
        assert_eq!(printed, text, "{name}: the committed file is canonical");
    }
}

#[test]
fn every_piece_writes_every_format() {
    for (name, text) in library() {
        let score = breve::parse(&text).unwrap();
        let midi = breve::midi::write(&score, &breve::midi::MidiOptions::default());
        assert!(midi.len() > 100, "{name}: MIDI");
        let performance = breve::midi::perform(&score, &breve::midi::MidiOptions::default());
        assert!(
            performance.staves.iter().any(|s| !s.notes.is_empty()),
            "{name}: notes to play"
        );
        assert!(
            breve::musicxml::write(&score).contains("<score-partwise"),
            "{name}: MusicXML"
        );
        assert!(breve::mei::write(&score).contains("<mei "), "{name}: MEI");
    }
}
