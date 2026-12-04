//! Every Breve file in the repository reads and validates, but those written
//! to fail (`tests/fixtures/invalid`): a change to the language that leaves a
//! file behind fails here.

use std::fs;
use std::path::{Path, PathBuf};

fn breve_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy();
        if path.is_dir() {
            if !name.starts_with('.')
                && !["target", "out", "node_modules", "invalid"].contains(&name.as_ref())
            {
                breve_files(&path, out);
            }
        } else if path.extension().is_some_and(|x| x == "breve") {
            out.push(path);
        }
    }
}

#[test]
fn every_breve_file_reads_and_validates() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    breve_files(&root, &mut files);
    assert!(files.len() > 100, "the files are found: {}", files.len());
    let mut failures = Vec::new();
    for path in &files {
        let name = path.strip_prefix(&root).unwrap().display().to_string();
        let text = fs::read_to_string(path).unwrap();
        match breve::parse(&text) {
            Err(errors) => failures.push(format!("{name}:{}", errors[0])),
            Ok(score) => {
                if let Some(p) = breve::validate(&score).first() {
                    failures.push(format!("{name}: {p}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
