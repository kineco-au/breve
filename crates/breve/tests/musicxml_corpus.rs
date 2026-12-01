//! Story 023: MusicXML → Breve → MusicXML on real scores, the library's
//! OpenScore files. The two files are compared on what Breve holds: each
//! note's pitch, onset, length and tie, its articulations, and the dynamics.
//! A bar where the first read dropped music is not compared.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};
use std::path::PathBuf;

use breve::import::{Format, Kind, read};
use breve::model::Fraction;
use breve::musicxml;
use roxmltree::{Document, Node};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The MusicXML inside an `.mxl`.
fn unzipped(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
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
    text
}

/// A note as compared: onset, pitch, length, tied on, articulations.
type Note = (Fraction, String, Fraction, bool, String);

/// What one part holds that Breve keeps, by bar index.
#[derive(Default, PartialEq, Debug)]
struct Part {
    /// (onset, pitch, length, tied on, articulations), grace notes at length 0.
    notes: BTreeMap<usize, BTreeSet<Note>>,
    /// (onset, dynamic).
    dynamics: BTreeMap<usize, BTreeSet<(Fraction, String)>>,
}

const MARKS: &[&str] = &[
    "staccato",
    "staccatissimo",
    "tenuto",
    "accent",
    "strong-accent",
    "fermata",
    "arpeggiate",
    "trill-mark",
    "turn",
    "mordent",
];

fn child<'a>(n: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    n.children().find(|c| c.has_tag_name(name))
}

fn number(n: Node, name: &str) -> i64 {
    child(n, name)
        .and_then(|c| c.text())
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0)
}

/// Each part's notes and dynamics, in part order.
fn extract(text: &str) -> Vec<Part> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let doc = Document::parse_with_options(text, options).unwrap();
    let mut out = Vec::new();
    for part in doc
        .root_element()
        .children()
        .filter(|c| c.has_tag_name("part"))
    {
        let mut p = Part::default();
        let mut divisions = 1;
        for (b, m) in part
            .children()
            .filter(|c| c.has_tag_name("measure"))
            .enumerate()
        {
            let mut pos = 0i64;
            let mut last = 0i64;
            for c in m.children().filter(Node::is_element) {
                match c.tag_name().name() {
                    "attributes" => {
                        if let Some(d) = child(c, "divisions") {
                            divisions = d.text().and_then(|t| t.trim().parse().ok()).unwrap_or(1);
                        }
                    }
                    "backup" => pos -= number(c, "duration"),
                    "forward" => pos += number(c, "duration"),
                    "direction" => {
                        let at = pos + number(c, "offset");
                        for d in c.descendants().filter(|d| d.has_tag_name("dynamics")) {
                            for mark in d.children().filter(Node::is_element) {
                                p.dynamics.entry(b).or_default().insert((
                                    Fraction::new(at, 4 * divisions),
                                    mark.tag_name().name().to_owned(),
                                ));
                            }
                        }
                    }
                    "note" => {
                        let grace = child(c, "grace").is_some();
                        let chord = child(c, "chord").is_some();
                        let length = if grace { 0 } else { number(c, "duration") };
                        let onset = if chord { last } else { pos };
                        if let Some(pitch) = child(c, "pitch") {
                            let name = format!(
                                "{}{}{}",
                                child(pitch, "step").and_then(|s| s.text()).unwrap_or(""),
                                number(pitch, "alter"),
                                number(pitch, "octave")
                            );
                            let tied = c.children().any(|t| {
                                t.has_tag_name("tie") && t.attribute("type") == Some("start")
                            });
                            let mut marks: Vec<&str> = c
                                .descendants()
                                .map(|d| d.tag_name().name())
                                .filter(|n| MARKS.contains(n))
                                .collect();
                            marks.sort_unstable();
                            marks.dedup();
                            p.notes.entry(b).or_default().insert((
                                Fraction::new(onset, 4 * divisions),
                                name,
                                Fraction::new(length, 4 * divisions),
                                tied,
                                marks.join(" "),
                            ));
                        }
                        if !chord {
                            last = pos;
                            pos += length;
                        }
                    }
                    _ => {}
                }
            }
        }
        out.push(p);
    }
    out
}

#[test]
fn library_scores_keep_their_notes_through_breve() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(root().join("library/sources"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "mxl"))
        .collect();
    files.sort();
    assert_eq!(files.len(), 11, "the library's OpenScore files");
    let mut wrong = Vec::new();
    for path in files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(&path).unwrap();
        let first = read(&bytes, Format::Mxl).unwrap();
        let dropped: BTreeSet<usize> = first
            .skipped
            .iter()
            .filter(|s| s.kind == Kind::Music)
            .filter_map(|s| {
                let n = s.bar?;
                first.score.bars().iter().position(|b| b.number == n)
            })
            .collect();
        let written = musicxml::write_laid_out(&first.score, &first.layout);
        let (before, after) = (extract(&unzipped(&bytes)), extract(&written));
        assert_eq!(before.len(), after.len(), "{name}: parts");
        let mut differing = 0;
        let mut example = None;
        for (p, (a, z)) in before.iter().zip(&after).enumerate() {
            let bars = a
                .notes
                .keys()
                .chain(z.notes.keys())
                .chain(a.dynamics.keys());
            for b in bars.collect::<BTreeSet<_>>() {
                if dropped.contains(b) {
                    continue;
                }
                let same =
                    a.notes.get(b) == z.notes.get(b) && a.dynamics.get(b) == z.dynamics.get(b);
                if !same {
                    differing += 1;
                    example.get_or_insert_with(|| {
                        let empty = BTreeSet::new();
                        let (fa, fz) = (a.notes.get(b).unwrap_or(&empty), z.notes.get(b).unwrap_or(&empty));
                        format!(
                            "part {p}, bar index {b}:\n  only in file  {:?} {:?}\n  only in breve {:?} {:?}",
                            fa.difference(fz).collect::<Vec<_>>(),
                            a.dynamics.get(b),
                            fz.difference(fa).collect::<Vec<_>>(),
                            z.dynamics.get(b)
                        )
                    });
                }
            }
        }
        if differing > 0 {
            wrong.push(format!(
                "{name}: {differing} bars differ; first, {}",
                example.unwrap()
            ));
        }
        let again = breve::print(&musicxml::read(&written).unwrap().score).unwrap();
        let once = breve::print(&first.score).unwrap();
        if again != once {
            let (g, e): (Vec<&str>, Vec<&str>) = (again.lines().collect(), once.lines().collect());
            let i = (0..g.len().max(e.len()))
                .find(|&i| g.get(i) != e.get(i))
                .unwrap_or(0);
            wrong.push(format!(
                "{name}: the rewritten file reads as different Breve, line {}:\n  first {:?}\n  again {:?}",
                i + 1,
                e.get(i),
                g.get(i)
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
