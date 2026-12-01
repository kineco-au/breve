//! Compressed MusicXML (`.mxl`): a zip whose `META-INF/container.xml` names
//! the score file (story 022).

use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::{Import, ReadError};
use crate::layout::Layout;
use crate::model::Score;

pub const MEDIA_TYPE: &str = "application/vnd.recordare.musicxml";
const ROOT_TYPE: &str = "application/vnd.recordare.musicxml+xml";
const SCORE: &str = "score.musicxml";

/// Whether `bytes` start as a zip file does.
pub fn is_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

/// Reads an `.mxl`: the container's first MusicXML root file, or failing a
/// container, the one `.musicxml` or `.xml` at the top of the zip.
pub fn read(bytes: &[u8]) -> Result<Import, ReadError> {
    let mut zip =
        ZipArchive::new(Cursor::new(bytes)).map_err(|e| ReadError::NotZip(e.to_string()))?;
    let path = root(&mut zip)?;
    let mut raw = Vec::new();
    zip.by_name(&path)
        .map_err(|_| ReadError::NoRootFile)?
        .read_to_end(&mut raw)
        .map_err(|e| ReadError::NotZip(e.to_string()))?;
    let text = String::from_utf8(raw).map_err(|_| ReadError::RootNotText)?;
    super::read(text.trim_start_matches('\u{feff}'))
}

fn root(zip: &mut ZipArchive<Cursor<&[u8]>>) -> Result<String, ReadError> {
    let container = zip
        .by_name("META-INF/container.xml")
        .ok()
        .and_then(|mut f| {
            let mut s = String::new();
            f.read_to_string(&mut s).ok().map(|_| s)
        });
    if let Some(text) = container {
        let doc = roxmltree::Document::parse(text.trim_start_matches('\u{feff}'))
            .map_err(|e| ReadError::Xml(e.to_string()))?;
        return doc
            .descendants()
            .filter(|n| n.has_tag_name("rootfile"))
            .find(|n| n.attribute("media-type").is_none_or(|t| t == ROOT_TYPE))
            .and_then(|n| n.attribute("full-path"))
            .map(str::to_owned)
            .ok_or(ReadError::NoRootFile);
    }
    let top: Vec<String> = zip
        .file_names()
        .filter_map(Result::ok)
        .map(|n| n.into_owned())
        .filter(|n| !n.contains('/') && (n.ends_with(".musicxml") || n.ends_with(".xml")))
        .collect();
    match top.as_slice() {
        [one] => Ok(one.clone()),
        _ => Err(ReadError::NoRootFile),
    }
}

/// A score as `.mxl`, with `layout`'s breaks.
pub fn write_laid_out(score: &Score, layout: &Layout) -> Vec<u8> {
    let xml = super::write_laid_out(score, layout);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let files = [
        ("mimetype", stored, MEDIA_TYPE.to_owned()),
        ("META-INF/container.xml", deflated, container()),
        (SCORE, deflated, xml),
    ];
    for (name, options, content) in files {
        zip.start_file(name, options).expect("zip in memory");
        zip.write_all(content.as_bytes()).expect("zip in memory");
    }
    zip.finish().expect("zip in memory").into_inner()
}

fn container() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container>\n  <rootfiles>\n    \
         <rootfile full-path=\"{SCORE}\" media-type=\"{ROOT_TYPE}\"/>\n  </rootfiles>\n</container>\n"
    )
}
