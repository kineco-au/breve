//! Compressed MusicXML (story 022): `.mxl` written and read back, the
//! container checked, and the odd zips real programs make.

use std::io::{Cursor, Read, Write};
use std::path::PathBuf;

use breve::import::{Format, ImportError, read};
use breve::musicxml::{self, ReadError, mxl};
use zip::write::SimpleFileOptions;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const SCORE: &str = "breve 0.4\ntitle \"Zipped\"\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=G meter=3/4\nVn: G4/4 A4 B4\n\nbar 2\nVn: D5/2.\n";

fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn xml() -> String {
    musicxml::write(&breve::parse(SCORE).unwrap())
}

fn container(path: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><container><rootfiles>\
         <rootfile full-path=\"cover.pdf\" media-type=\"application/pdf\"/>\
         <rootfile full-path=\"{path}\"/></rootfiles></container>"
    )
}

#[test]
fn an_mxl_reads_back_to_the_score_and_its_breaks() {
    let text = std::fs::read_to_string(
        root().join("tests/fixtures/musicxml/suite/01a-Pitches-Pitches.xml"),
    )
    .unwrap();
    let first = musicxml::read(&text).unwrap();
    let bytes = mxl::write_laid_out(&first.score, &first.layout);
    let again = read(&bytes, Format::Mxl).unwrap();
    assert_eq!(
        breve::print(&again.score).unwrap(),
        breve::print(&first.score).unwrap()
    );
    assert_eq!(again.layout, first.layout);
}

#[test]
fn the_mimetype_comes_first_stored_with_no_extra_field() {
    let bytes = mxl::write_laid_out(&breve::parse(SCORE).unwrap(), &Default::default());
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize;
    assert_eq!(u16_at(8), 0, "stored, not compressed");
    let (name, extra) = (u16_at(26), u16_at(28));
    assert_eq!(extra, 0);
    assert_eq!(&bytes[30..30 + name], b"mimetype");
    let content = &bytes[30 + name..30 + name + mxl::MEDIA_TYPE.len()];
    assert_eq!(content, mxl::MEDIA_TYPE.as_bytes());

    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut c = String::new();
    zip.by_name("META-INF/container.xml")
        .unwrap()
        .read_to_string(&mut c)
        .unwrap();
    assert!(c.contains("full-path=\"score.musicxml\""));
    assert!(c.contains("media-type=\"application/vnd.recordare.musicxml+xml\""));
}

#[test]
fn a_zip_with_no_container_reads_its_one_score() {
    let bytes = zipped(&[("song.musicxml", &xml()), ("notes/readme.xml", "<x/>")]);
    assert!(read(&bytes, Format::Mxl).is_ok());
    let two = zipped(&[("a.xml", &xml()), ("b.xml", &xml())]);
    assert!(matches!(
        read(&two, Format::Mxl),
        Err(ImportError::MusicXml(ReadError::NoRootFile))
    ));
}

#[test]
fn the_container_can_name_a_nested_score() {
    let bytes = zipped(&[
        ("META-INF/container.xml", &container("parts/full/score.xml")),
        ("parts/full/score.xml", &xml()),
    ]);
    let import = read(&bytes, Format::Mxl).unwrap();
    assert_eq!(
        import.score.header().unwrap().title.as_deref(),
        Some("Zipped")
    );
}

#[test]
fn a_zip_without_musicxml_or_not_a_zip_is_refused() {
    let readme = zipped(&[("readme.txt", "hello")]);
    assert!(matches!(
        read(&readme, Format::Mxl),
        Err(ImportError::MusicXml(ReadError::NoRootFile))
    ));
    assert!(matches!(
        read(b"<score-partwise/>", Format::Mxl),
        Err(ImportError::MusicXml(ReadError::NotZip(_)))
    ));
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("s.xml", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(&[0x3c, 0xff, 0xfe]).unwrap();
    let latin1 = zip.finish().unwrap().into_inner();
    assert!(matches!(
        read(&latin1, Format::Mxl),
        Err(ImportError::MusicXml(ReadError::RootNotText))
    ));
}

#[test]
fn zipped_bytes_given_as_musicxml_read_as_mxl() {
    let bytes = mxl::write_laid_out(&breve::parse(SCORE).unwrap(), &Default::default());
    let import = read(&bytes, Format::MusicXml).unwrap();
    let canonical = breve::print(&breve::parse(SCORE).unwrap()).unwrap();
    assert_eq!(breve::print(&import.score).unwrap(), canonical);
}

#[test]
fn a_library_mxl_reads_as_its_unzipped_score() {
    let bytes = std::fs::read(root().join("library/sources/schubert-forelle.mxl")).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let name = zip
        .file_names()
        .filter_map(Result::ok)
        .find(|n| n.ends_with(".xml") && !n.starts_with("META-INF"))
        .unwrap()
        .into_owned();
    let mut text = String::new();
    zip.by_name(&name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    let unzipped = musicxml::read(&text).unwrap();
    let zipped = read(&bytes, Format::Mxl).unwrap();
    assert_eq!(
        breve::print(&zipped.score).unwrap(),
        breve::print(&unzipped.score).unwrap()
    );
    assert_eq!(zipped.skipped, unzipped.skipped);
}
