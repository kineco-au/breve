//! The library of scores (`library/`) drawn: each piece's opening bars, through
//! Verovio.

use std::fs;
use std::path::PathBuf;

use breve_render::{Options, Renderer};

#[test]
fn every_piece_draws_its_opening_bars() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../library");
    let renderer = Renderer::new().expect("Verovio");
    let mut drawn = 0;
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "breve"))
        .collect();
    paths.sort();
    for path in paths {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let text = fs::read_to_string(&path).unwrap();
        let score = breve::parse(&text).unwrap();
        let first = score.bars()[0].number;
        let pages = renderer
            .bars(&text, first..=first + 3, &Options::default())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let svg = pages.join("");
        let measures = svg.matches("class=\"measure\"").count();
        assert!(measures >= 1, "{name}: drawn: {measures} bars");
        assert!(svg.contains("class=\"note\""), "{name}: notes drawn");
        drawn += 1;
    }
    assert!(drawn >= 15, "{drawn} pieces");
}
