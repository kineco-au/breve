//! Breve written as MusicXML 4.0 (story 020): golden files, and validation
//! against the MusicXML XSD with `xmllint`.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use breve::{musicxml, parse};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The spec examples and the render fixtures, by name.
fn fixtures() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for dir in ["tests/fixtures/spec", "tests/fixtures/render"] {
        for entry in fs::read_dir(root().join(dir)).unwrap() {
            let p = entry.unwrap().path();
            if p.extension().is_some_and(|e| e == "breve") {
                let stem = p.file_stem().unwrap().to_string_lossy().into_owned();
                out.push((stem, fs::read_to_string(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// Validates every file in one `xmllint` run; returns its complaints.
fn invalid(files: &[PathBuf]) -> Vec<String> {
    let schema = root().join("tests/schemas/musicxml-4.0/musicxml.xsd");
    let output = Command::new("xmllint")
        .arg("--noout")
        .arg("--nonet")
        .arg("--schema")
        .arg(&schema)
        .args(files)
        .output()
        .expect("xmllint is in the dev image");
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .filter(|l| !l.ends_with(" validates"))
        .map(str::to_owned)
        .collect()
}

fn written(text: &str) -> String {
    musicxml::write(&parse(text).unwrap())
}

/// `BREVE_BLESS=1` rewrites the golden files from the writer's output.
#[test]
fn every_fixture_matches_its_golden_file() {
    let bless = std::env::var("BREVE_BLESS").is_ok_and(|v| v == "1");
    let dir = root().join("tests/fixtures/musicxml/written");
    let mut wrong = Vec::new();
    for (name, text) in fixtures() {
        let doc = written(&text);
        let path = dir.join(format!("{name}.musicxml"));
        if bless {
            fs::create_dir_all(&dir).unwrap();
            fs::write(&path, &doc).unwrap();
        } else if fs::read_to_string(&path).ok().as_deref() != Some(doc.as_str()) {
            wrong.push(name);
        }
    }
    assert!(
        wrong.is_empty(),
        "differ from their golden files: {wrong:?}"
    );
}

#[test]
fn golden_files_are_valid_musicxml() {
    let dir = root().join("tests/fixtures/musicxml/written");
    let files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "musicxml"))
        .collect();
    assert!(!files.is_empty());
    let complaints = invalid(&files);
    assert!(complaints.is_empty(), "{}", complaints.join("\n"));
}

#[test]
fn generated_scores_write_valid_musicxml() {
    let dir = std::env::temp_dir().join(format!("breve-musicxml-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut scores = common::generate::sample(50);
    scores.extend(common::generate::sample_movements(10));
    let files: Vec<PathBuf> = scores
        .iter()
        .enumerate()
        .map(|(i, score)| {
            let path = dir.join(format!("g{i}.musicxml"));
            fs::write(&path, musicxml::write(score)).unwrap();
            path
        })
        .collect();
    let complaints = invalid(&files);
    let _ = fs::remove_dir_all(&dir);
    assert!(complaints.is_empty(), "{}", complaints.join("\n"));
}

fn has(doc: &str, needle: &str) -> bool {
    let flat: String = doc.lines().map(str::trim).collect();
    flat.contains(needle)
}

#[test]
fn divisions_cover_tuplets_and_voices_number_by_staff() {
    let doc = written(concat!(
        "breve 0.2\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\n",
        "bar 1 key=C meter=2/4\n",
        "Pf.R v1: 3{C5/8 D5 E5} F5/4\n",
        "Pf.R v2: C4/2\n",
        "Pf.L: C3/2\n",
    ));
    for needle in [
        "<divisions>3</divisions>",
        "<duration>1</duration><voice>1</voice><type>eighth</type><time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification><staff>1</staff>",
        "<backup><duration>6</duration></backup>",
        "<voice>2</voice><type>half</type><staff>1</staff>",
        "<voice>5</voice><type>half</type><staff>2</staff>",
        "<staves>2</staves><part-symbol>brace</part-symbol><clef number=\"1\"><sign>G</sign>",
    ] {
        assert!(has(&doc, needle), "missing {needle}\n{doc}");
    }
}

#[test]
fn transposing_parts_are_written_at_written_pitch() {
    let doc = written(concat!(
        "breve 0.2\ninstrument Bcl name=\"Bass Clarinet\" clef=treble sounds=-M9\n",
        "bar 1 key=Bb meter=4/4\nBcl: Bb2/1\n",
    ));
    for needle in [
        "<fifths>0</fifths>",
        "<transpose><diatonic>-1</diatonic><chromatic>-2</chromatic><octave-change>-1</octave-change></transpose>",
        "<pitch><step>C</step><octave>4</octave></pitch>",
    ] {
        assert!(has(&doc, needle), "missing {needle}\n{doc}");
    }
}

#[test]
fn the_form_becomes_barlines_and_sounds() {
    let doc = written(
        &fs::read_to_string(root().join("tests/fixtures/spec/section-05-4.breve")).unwrap(),
    );
    for needle in [
        "<barline location=\"left\"><bar-style>heavy-light</bar-style><repeat direction=\"forward\"/></barline>",
        "<barline location=\"left\"><ending number=\"1\" type=\"start\">1.</ending></barline>",
        "<ending number=\"1\" type=\"stop\"/><repeat direction=\"backward\"/>",
        "<ending number=\"2\" type=\"discontinue\"/>",
        "<repeat direction=\"backward\" times=\"3\"/>",
        "<rehearsal enclosure=\"square\">A</rehearsal>",
        "<sound dalsegno=\"segno\"/>",
        "<sound tocoda=\"coda\"/>",
        "<bar-style>light-light</bar-style>",
    ] {
        assert!(has(&doc, needle), "missing {needle}\n{doc}");
    }
}

#[test]
fn movements_are_joined_in_one_file() {
    let text = fs::read_to_string(root().join("tests/fixtures/render/movements.breve")).unwrap();
    let xml = written(&text);
    assert!(xml.contains("<movement-title>Allegro</movement-title>"));
    assert!(xml.contains("<measure number=\"2.1\" text=\"1\">"));
    assert!(xml.contains("<print new-system=\"yes\"/>"));
    assert!(xml.contains(">Andante</words>"));
    assert_eq!(
        xml.matches("<bar-style>light-heavy</bar-style>").count(),
        2,
        "one per part before movement 2"
    );
}

#[test]
fn reminders_are_words_and_a_bracketed_metronome() {
    let doc = written("bar 10 key=C meter=4/4\ntempo: @1 ...tempo=72\nVn: ...<f> C5/2 D5\n");
    assert!(has(&doc, ">(f)</words>"), "{doc}");
    assert!(
        !doc.contains("<dynamics"),
        "a reminder is not a dynamic: {doc}"
    );
    assert!(
        has(
            &doc,
            r#"<metronome parentheses="yes"><beat-unit>quarter</beat-unit><per-minute>72</per-minute></metronome>"#
        ),
        "{doc}"
    );
    assert!(has(&doc, r#"<sound tempo="72"/>"#), "{doc}");
    let restated = written("bar 10 key=C meter=4/4\nVn: <f> C5/2 D5\n");
    assert!(restated.contains("<dynamics") && !restated.contains("(f)"));
}
