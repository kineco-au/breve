//! Story 024: nothing in a MusicXML file is silently ignored. Every element of
//! every suite file is read (named by the reader), reported in the import's
//! report (as music, or counted as layout) or inside an element that is, or
//! about the file.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::PathBuf;

use breve::musicxml::{self, read::FILE, read::LAYOUT};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The element names the reader's source names, as string literals.
fn named() -> HashSet<String> {
    let source = fs::read_to_string(root().join("crates/breve/src/musicxml/read.rs")).unwrap();
    source
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|s| {
            !s.is_empty()
                && s.chars().next().unwrap().is_ascii_lowercase()
                && s.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
        .filter(|s| !LAYOUT.contains(s) && !FILE.contains(s))
        .map(str::to_owned)
        .collect()
}

/// Names read through the model's own tables rather than the reader's.
const BY_TABLE: &[&str] = &[
    "p", "pp", "ppp", "pppp", "ppppp", "pppppp", "f", "ff", "fff", "ffff", "fffff", "ffffff", "mp",
    "mf", "sf", "sfp", "sfpp", "fp", "rf", "rfz", "sfz", "sffz", "fz",
];

#[test]
fn every_element_is_read_reported_or_counted() {
    let named = named();
    let mut missing: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut dir: Vec<PathBuf> = fs::read_dir(root().join("tests/fixtures/musicxml/suite"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dir.sort();
    for path in dir {
        let text = fs::read_to_string(&path).unwrap();
        let Ok(import) = musicxml::read(&text) else {
            continue;
        };
        let mut reported: HashSet<String> = HashSet::new();
        for s in &import.skipped {
            reported.insert(s.element.clone());
            if let Some(first) = s.element.split_whitespace().next() {
                reported.insert(first.to_owned());
            }
        }
        let options = roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        let doc = roxmltree::Document::parse_with_options(&text, options).unwrap();
        let dropped = |n: &str| reported.contains(n) || LAYOUT.contains(&n) || FILE.contains(&n);
        for node in doc.descendants().filter(roxmltree::Node::is_element) {
            let name = node.tag_name().name();
            let covered = named.contains(name)
                || BY_TABLE.contains(&name)
                || dropped(name)
                || node
                    .ancestors()
                    .skip(1)
                    .filter(roxmltree::Node::is_element)
                    .any(|a| dropped(a.tag_name().name()));
            if !covered {
                let file = path.file_name().unwrap().to_string_lossy();
                missing
                    .entry(name.to_owned())
                    .or_default()
                    .insert(file[..3].to_owned());
            }
        }
    }
    let list: Vec<String> = missing.iter().map(|(n, f)| format!("{n} {f:?}")).collect();
    assert!(
        missing.is_empty(),
        "{} unaccounted:\n{}",
        list.len(),
        list.join("\n")
    );
}
