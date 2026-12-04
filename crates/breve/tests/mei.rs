//! Breve written as MEI 5.1 (story 032): golden files, and validation against
//! the MEI CMN schema with `xmllint`.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use breve::{mei, parse};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn spec_fixtures() -> Vec<(String, String)> {
    let dir = root().join("tests/fixtures/spec");
    let mut out: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "breve"))
        .map(|p| {
            let stem = p.file_stem().unwrap().to_string_lossy().into_owned();
            (stem, fs::read_to_string(&p).unwrap())
        })
        .collect();
    out.sort();
    out
}

/// Validates every file in one `xmllint` run; returns its complaints.
fn invalid(files: &[PathBuf]) -> Vec<String> {
    let schema = root().join("tests/schemas/mei-CMN-5.1.rng");
    let output = Command::new("xmllint")
        .arg("--noout")
        .arg("--relaxng")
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

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("breve-mei-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// `BREVE_BLESS=1` rewrites the golden files from the writer's output.
#[test]
fn every_spec_example_matches_its_golden_file() {
    let bless = std::env::var("BREVE_BLESS").is_ok_and(|v| v == "1");
    let dir = root().join("tests/fixtures/mei");
    let mut wrong = Vec::new();
    for (name, text) in spec_fixtures() {
        let written = mei::write(&parse(&text).unwrap());
        let path = dir.join(format!("{name}.mei"));
        if bless {
            fs::create_dir_all(&dir).unwrap();
            fs::write(&path, &written).unwrap();
        } else if fs::read_to_string(&path).ok().as_deref() != Some(written.as_str()) {
            wrong.push(name);
        }
    }
    assert!(
        wrong.is_empty(),
        "differ from their golden files: {wrong:?}"
    );
}

#[test]
fn golden_files_are_valid_mei() {
    let dir = root().join("tests/fixtures/mei");
    let files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "mei"))
        .collect();
    assert!(!files.is_empty());
    let complaints = invalid(&files);
    assert!(complaints.is_empty(), "{}", complaints.join("\n"));
}

#[test]
fn generated_scores_write_valid_mei() {
    let dir = scratch("generated");
    let mut scores = common::generate::sample(50);
    scores.extend(common::generate::sample_movements(10));
    let files: Vec<PathBuf> = scores
        .iter()
        .enumerate()
        .map(|(i, score)| {
            let path = dir.join(format!("g{i}.mei"));
            fs::write(&path, mei::write(score)).unwrap();
            path
        })
        .collect();
    let complaints = invalid(&files);
    let _ = fs::remove_dir_all(&dir);
    assert!(complaints.is_empty(), "{}", complaints.join("\n"));
}

fn written(text: &str) -> String {
    without_control_ids(&mei::write(&parse(text).unwrap()))
}

/// The document without control events' `xml:id="c{n}"`, which every check
/// here would otherwise have to spell out.
fn without_control_ids(doc: &str) -> String {
    let mut out = String::new();
    let mut rest = doc;
    while let Some(at) = rest.find(" xml:id=\"c") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 10..];
        let end = after.find('"').map_or(after.len(), |e| e + 1);
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

#[test]
fn control_events_have_ids_in_document_order() {
    let doc = mei::write(&parse("bar 1 key=C meter=4/4\nVn: <p> C5/2 <f> D5\n").unwrap());
    assert!(
        doc.contains(r##"<dynam staff="1" startid="#e0" xml:id="c0">p</dynam>"##),
        "{doc}"
    );
    assert!(
        doc.contains(r##"<dynam staff="1" startid="#e1" xml:id="c1">f</dynam>"##),
        "{doc}"
    );
}

fn has(doc: &str, needle: &str) -> bool {
    doc.contains(needle)
}

#[test]
fn structure_of_a_score() {
    let doc = written(
        &fs::read_to_string(root().join("tests/fixtures/spec/section-19-1.breve")).unwrap(),
    );
    for needle in [
        r##"<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1">"##,
        "<title>Example</title>",
        r##"<scoreDef xml:id="scoredef" keysig="2s" meter.count="4" meter.unit="4">"##,
        r##"<staffDef xml:id="staffdef-1" n="1" lines="5" clef.shape="G" clef.line="2">"##,
        r##"<staffGrp xml:id="staffgrp-2" symbol="brace" bar.thru="true">"##,
        r##"<staffDef xml:id="staffdef-3" n="3" lines="5" clef.shape="F" clef.line="4"/>"##,
        r##"<measure n="9" xml:id="m0">"##,
        r##"<note xml:id="e0" pname="a" oct="4" dur="2"/>"##,
        r##"<dynam staff="1" startid="#e0">mp</dynam>"##,
        r##"<trill staff="1" startid="#e0"/>"##,
        r##"<tempo staff="1" tstamp="1" midi.bpm="72" mm="72" mm.unit="4">Andante <rend glyph.auth="smufl"></rend> = 72</tempo>"##,
        r##"<harm staff="1" tstamp="3">G/B</harm>"##,
        r##"<gliss staff="1" startid="#e"##,
        r##"<hairpin form="cres" staff="1" startid="#e"##,
        r##"<dir extender="true" staff="1" tstamp="3" tstamp2="2m+1">rit.</dir>"##,
        r##"<pedal dir="down" form="line" staff="3""##,
        r##"<fermata staff="1" vo="1" startid="#e13"/>"##,
        r##"<fermata staff="3" vo="1" startid="#e17"/>"##,
        r##"<tempo staff="1" tstamp="1">a tempo</tempo>"##,
    ] {
        assert!(has(&doc, needle), "missing {needle}\n{doc}");
    }
}

#[test]
fn notes_and_groups() {
    let doc = written(concat!(
        "bar 1 key=C meter=4/4\n",
        "Vn: 3{B4/8 C#5 D5} {E5/16} [C4 E4 G4]/4.!stacc!acc r/8 s/4\n",
        "Va: R\n",
    ));
    for needle in [
        r##"<tuplet xml:id="t0" num="3" numbase="2">"##,
        r##"pname="c" oct="5" accid="s" dur="8""##,
        r##"<note xml:id="e3" pname="e" oct="5" dur="16" grace="acc"/>"##,
        r##"<chord xml:id="e4" dur="4" dots="1" artic="stacc acc">"##,
        r##"<note xml:id="e4-2" pname="g" oct="4"/>"##,
        r##"<rest xml:id="e5" dur="8"/>"##,
        r##"<space xml:id="e6" dur="4"/>"##,
        r##"<mRest xml:id="e7"/>"##,
    ] {
        assert!(has(&doc, needle), "missing {needle}\n{doc}");
    }
}

#[test]
fn ties_note_by_note_and_at_the_edges() {
    let doc = written(concat!(
        "bar 1 key=C meter=4/4\n",
        "Vn: ~[C4 E4]/2~ [E4 G4]/4 G4/8~ G4\n",
    ));
    assert!(
        has(&doc, r##"<note xml:id="e0-0" pname="c" oct="4" tie="t"/>"##),
        "{doc}"
    );
    assert!(
        has(&doc, r##"<tie staff="1" startid="#e0-1" endid="#e1-0"/>"##),
        "{doc}"
    );
    assert!(
        has(&doc, r##"<tie staff="1" startid="#e2" endid="#e3"/>"##),
        "{doc}"
    );
    let out = written("bar 1 key=C meter=4/4\nVn: C5/1~\n");
    assert!(has(&out, r##"tie="i""##), "{out}");
}

#[test]
fn beat_lines_use_tstamps_in_the_meter_unit() {
    let doc = written(concat!(
        "bar 1 key=C meter=6/8\n",
        "Vn: C5/2.\n",
        "Vn dyn: @1 <p> cresc( @4.5 <f>\n",
        "bar 2\n",
        "Vn: C5/2.\n",
        "Vn dyn: @2 cresc)\n",
    ));
    assert!(
        has(
            &doc,
            r##"<dynam staff="1" layer="1" tstamp="4.5">f</dynam>"##
        ),
        "{doc}"
    );
    assert!(
        has(
            &doc,
            r##"<hairpin form="cres" staff="1" layer="1" tstamp="1" tstamp2="1m+2"/>"##
        ),
        "{doc}"
    );
}

#[test]
fn key_and_meter_changes_and_irregular_bars() {
    let doc = written(concat!(
        "bar 0 key=G meter=3/4 len=1/4\n",
        "Vn: D5/4\n",
        "bar 1 key=Eb meter=4/4\n",
        "Vn: R\n",
    ));
    assert!(
        has(&doc, r##"<measure n="0" xml:id="m0" metcon="false">"##),
        "{doc}"
    );
    assert!(
        has(
            &doc,
            r##"<scoreDef xml:id="m1-def" keysig="3f" meter.count="4" meter.unit="4"/>"##
        ),
        "{doc}"
    );
}

#[test]
fn an_inferred_staff_takes_its_clef_from_its_notes() {
    let doc = written("bar 1 key=C meter=4/4\nVc: C3/1\nVn: C5/1\n");
    assert!(
        has(
            &doc,
            r##"<staffDef xml:id="staffdef-1" n="1" lines="5" clef.shape="F" clef.line="4">"##
        ),
        "{doc}"
    );
    assert!(
        has(
            &doc,
            r##"<staffDef xml:id="staffdef-2" n="2" lines="5" clef.shape="G" clef.line="2">"##
        ),
        "{doc}"
    );
}

#[test]
fn clefs_go_in_staff_defs_and_layers() {
    let doc = written("bar 1 key=C meter=4/4\nVc: <clef=bass> C3/2 <clef=tenor> D4\n");
    assert!(
        has(
            &doc,
            r##"<staffDef xml:id="staffdef-1" n="1" lines="5" clef.shape="F" clef.line="4">"##
        ),
        "{doc}"
    );
    assert_eq!(doc.matches("<clef ").count(), 1, "{doc}");
    assert!(has(&doc, r##"shape="C" line="4"/>"##), "{doc}");
}

#[test]
fn changes_become_directions_signs_and_staff_moves() {
    let doc = written(concat!(
        "breve 0.3\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\n",
        "bar 1 key=C meter=4/4\n",
        "Pf.R: <pizz> C5/4 <breath> D5 <staff=Pf.L> C3/2\n",
        "Pf.L: R\n",
    ));
    assert!(
        has(
            &doc,
            r##"<dir staff="1" startid="#e0" place="above">pizz.</dir>"##
        ),
        "{doc}"
    );
    assert!(has(&doc, r##"<breath staff="1" tstamp="2"/>"##), "{doc}");
    assert!(
        has(
            &doc,
            r##"<note xml:id="e2" pname="c" oct="3" dur="2" staff="2"/>"##
        ),
        "{doc}"
    );
}

#[test]
fn groups_nest_as_staff_groups() {
    let doc = written(
        &fs::read_to_string(root().join("tests/fixtures/spec/section-04-2.breve")).unwrap(),
    );
    let at = |needle: &str| {
        doc.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}\n{doc}"))
    };
    let strings = at(r##"<staffGrp xml:id="group-2" symbol="bracket" bar.thru="true">"##);
    let violins = at(r##"<staffGrp xml:id="subgroup-2" symbol="bracketsq" bar.thru="true">"##);
    assert!(at(r##"<staffGrp xml:id="group-0" symbol="bracket""##) < strings && strings < violins);
}

#[test]
fn transposing_staves_are_written_unless_concert_is_asked() {
    let text = concat!(
        "breve 0.3\ninstrument Cl name=\"Clarinet\" clef=treble sounds=-M2\n",
        "bar 1 key=Bb meter=4/4\nCl: Bb4/2 Eb5\n",
        "bar 2 key=C#\nCl: E#4/1\n",
    );
    let score = breve::parse(text).unwrap();
    let doc = breve::mei::write(&score);
    for needle in [
        r##"keysig="0" trans.diat="-1" trans.semi="-2""##,
        r##"<note xml:id="e0" pname="c" oct="5" dur="2"/>"##,
        r##"pname="f" oct="5""##,
        r##"<staffDef xml:id="m1-staffdef-1" n="1" keysig="3f"/>"##,
        r##"pname="g" oct="4""##,
    ] {
        assert!(has(&doc, needle), "missing {needle}\n{doc}");
    }
    let concert = breve::mei::write_with(
        &score,
        &breve::mei::MeiOptions {
            pitch: breve::mei::PitchMode::Concert,
            ..Default::default()
        },
    );
    assert!(has(&concert, r##"pname="b" oct="4""##) && !concert.contains("trans.semi"));
}

#[test]
fn syllables_become_verses() {
    let doc = written(concat!(
        "bar 1 key=C meter=4/4\n",
        "Sop: C5/4 C5 G5 G5\n",
        "Sop lyrics: Twin- kle star _\n",
    ));
    for needle in [
        r##"<verse xml:id="e0-v1" n="1">"##,
        r##"<syl xml:id="e0-v1-s" wordpos="i" con="d">Twin</syl>"##,
        r##"<syl xml:id="e1-v1-s" wordpos="t">kle</syl>"##,
        r##"<syl xml:id="e2-v1-s" con="u">star</syl>"##,
    ] {
        assert!(has(&doc, needle), "missing {needle}\n{doc}");
    }
    assert!(!doc.contains("e3-v1"));
}

#[test]
fn the_form_becomes_barlines_endings_and_signs() {
    let doc = written(
        &fs::read_to_string(root().join("tests/fixtures/spec/section-05-4.breve")).unwrap(),
    );
    for needle in [
        r##"<measure n="2" xml:id="m1" right="dbl">"##,
        r##"<measure n="3" xml:id="m2" left="rptstart">"##,
        r##"<ending xml:id="ending-5" n="1" label="1.">"##,
        r##"<measure n="6" xml:id="m5" right="rptend">"##,
        r##"<ending xml:id="ending-6" n="2" label="2.">"##,
        r##"<measure n="12" xml:id="m11" right="end">"##,
        r##"<rend xml:id="m0-reh-box" rend="box">A</rend>"##,
        r##"<repeatMark staff="1" tstamp="1" place="above" func="segno"/>"##,
        r##"<repeatMark staff="1" tstamp="3" place="above" func="coda">To Coda"##,
        r##">To Coda</repeatMark>"##,
        r##">D.S. al Coda</repeatMark>"##,
        r##"Play 3 times</dir>"##,
    ] {
        assert!(has(&doc, needle), "missing {needle}\n{doc}");
    }
}

/// The `beam` elements, each as the pitches of its notes.
fn beams(mei: &str) -> Vec<String> {
    mei.split("<beam ")
        .skip(1)
        .map(|b| {
            let inside = &b[..b.find("</beam>").unwrap()];
            inside
                .split(" pname=\"")
                .skip(1)
                .map(|p| p[..1].to_owned())
                .collect::<Vec<_>>()
                .join("")
        })
        .collect()
}

#[test]
fn beams_follow_the_meter() {
    let mei = written("bar 1 key=C meter=4/4\nVn: C5/8 D5 E5 F5 G5/16 A5 B5 C6 D6/4\n");
    assert_eq!(beams(&mei), ["cdef", "gabc"]);
    let mei = written("bar 1 key=C meter=4/4\nVn: 3{C5/8 D5 E5} {F5/16 G5} A5/4 r/2\n");
    assert_eq!(beams(&mei), ["cde", "fg"]);
    let tuplet = &mei[mei.find("<tuplet").unwrap()..mei.find("</tuplet>").unwrap()];
    assert!(tuplet.contains("<beam "), "the beam sits inside its tuplet");
}

#[test]
fn a_fragment_draws_what_its_edges_cut_open() {
    let text =
        fs::read_to_string(root().join("tests/fixtures/render/fragment-in-context.breve")).unwrap();
    let mei = written(&text);
    let tag = |name: &str, has: &str| {
        mei.split(&format!("<{name} "))
            .skip(1)
            .any(|t| t[..t.find('>').unwrap()].contains(has))
    };
    assert!(
        tag("tie", "tstamp=\"0\""),
        "a tie in starts at the bar line"
    );
    assert!(
        tag("tie", "tstamp2=\"0m+5\""),
        "a tie out runs to the bar line"
    );
    assert!(
        tag("slur", "tstamp2=\"0m+5\""),
        "a slur cut at the end is open"
    );
    assert!(
        tag("hairpin", "tstamp=\"0\""),
        "a continued hairpin starts at the bar line"
    );
    assert!(
        tag("hairpin", "tstamp2=\"0m+4\""),
        "and ends after the note it closes on"
    );
    assert!(tag("pedal", "tstamp=\"0\""));
    assert!(
        tag("dir", "tstamp=\"0\""),
        "a continued rit. starts at the bar line"
    );
    assert!(mei.contains("<measure ") && mei.contains(" n=\"11\""));
}

#[test]
fn names_and_page_heads() {
    let mei = written(
        "breve 0.3\ntitle \"T\"\ncomposer \"C\"\n\ninstrument Vn name=\"Violin\" abbr=\"Vln.\" clef=treble\ninstrument Pf name=\"Piano\" abbr=\"Pno.\" staves=R,L clef=treble,bass\ninstrument Vc name=\"Cello\" clef=bass\n\nbar 1 key=C meter=4/4\nVn: C5/1\nPf.R: C5/1\nPf.L: C3/1\nVc: C3/1\n",
    );
    assert!(mei.contains("<labelAbbr xml:id=\"labelabbr-1\">Vln.</labelAbbr>"));
    assert!(mei.contains("<labelAbbr xml:id=\"labelabbr-grp-2\">Pno.</labelAbbr>"));
    assert_eq!(mei.matches("<labelAbbr").count(), 2, "the cello has none");
    assert!(mei.contains("<pgHead func=\"first\">"));
    assert!(mei.contains("<pgHead func=\"all\">"));
    assert!(mei.contains("<num label=\"page\">#</num>"));
    let fragment = written("bar 1 key=C meter=4/4\nVn: C5/1\n");
    assert!(!fragment.contains("<pgHead"), "a fragment has no header");
}

#[test]
fn movements_are_mdivs() {
    let text = fs::read_to_string(root().join("tests/fixtures/render/movements.breve")).unwrap();
    let mei = written(&text);
    assert_eq!(mei.matches("<mdiv ").count(), 2);
    assert!(mei.contains("<mdiv xml:id=\"mdiv\" n=\"1\" label=\"Allegro\">"));
    assert!(mei.contains("<mdiv xml:id=\"mdiv-m2\" n=\"2\" label=\"Andante\">"));
    assert!(mei.contains("<scoreDef xml:id=\"scoredef-m2\" keysig=\"1s\" meter.count=\"3\""));
    assert!(
        mei.contains("xml:id=\"movement-2\""),
        "the title over its first bar"
    );
    assert_eq!(mei.matches("<pgHead").count(), 2, "page heads only once");
    for id in mei
        .split("startid=\"#")
        .skip(1)
        .chain(mei.split("endid=\"#").skip(1))
    {
        let id = &id[..id.find('"').unwrap()];
        assert!(
            mei.contains(&format!("xml:id=\"{id}\"")),
            "#{id} points at nothing"
        );
    }
}

#[test]
fn reminders_are_drawn_in_brackets() {
    let mei = written("bar 2 key=C meter=4/4\ntempo: @1 ...tempo=72\nVn: ...<f> G5/1\n");
    assert!(mei.contains(">(f)</dynam>"), "{mei}");
    assert!(mei.contains("mm=\"72\""));
    assert!(mei.contains(" = 72)</tempo>"));
}

fn part_mei(text: &str) -> String {
    let score = breve::parse(text).unwrap();
    breve::mei::write_with(
        &breve::part(&score, "Vn").unwrap(),
        &breve::mei::MeiOptions {
            part: true,
            ..Default::default()
        },
    )
}

fn rests(bars: &[&str]) -> String {
    let mut text = String::from(
        "breve 0.3\ntitle \"Suite\"\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\n\n",
    );
    for (k, b) in bars.iter().enumerate() {
        let (head, vn) = b.split_once('|').unwrap_or(("", b));
        let first = if k == 0 { " key=C meter=4/4" } else { "" };
        text.push_str(&format!("bar {}{first}{head}\nVn: {vn}\nVc: R\n\n", k + 1));
    }
    text
}

#[test]
fn a_part_combines_resting_bars() {
    let mei = part_mei(&rests(&["C5/1", "R", "R", "R", "r/1", "D5/1"]));
    assert_eq!(mei.matches("<multiRest").count(), 1, "{mei}");
    assert!(mei.contains(r#"<measure n="2" xml:id="m1">"#), "{mei}");
    assert!(mei.contains(r#"num="4""#), "{mei}");
    assert!(mei.contains(r#"<measure n="6""#), "{mei}");
    assert!(!mei.contains(r#"<measure n="3""#), "{mei}");
    let score = breve::mei::write(&breve::parse(&rests(&["C5/1", "R", "R", "D5/1"])).unwrap());
    assert!(!score.contains("multiRest"), "a score keeps its bars");
}

#[test]
fn a_run_of_rests_breaks_where_a_player_must_look() {
    for (bars, why) in [
        (vec!["R", "R", " rehearsal=A|R", "R"], "rehearsal"),
        (vec!["R", "R", " key=G|R", "R"], "key"),
        (vec!["R", "R", " meter=3/4|R", "R"], "meter"),
        (vec!["R", " barline=double|R", "R", "R"], "barline"),
        (vec!["R", " repeat=end|R", "R", "R"], "repeat end"),
        (vec!["R", "R", "r/1!ferm", "R", "R"], "fermata"),
    ] {
        let mei = part_mei(&rests(&bars));
        assert_eq!(mei.matches("<multiRest").count(), 2, "{why}: {mei}");
    }
    let text = rests(&["R", "R", "R", "R"]).replace("bar 3\n", "bar 3\ntempo: @1 tempo=60\n");
    assert_eq!(part_mei(&text).matches("<multiRest").count(), 2, "tempo");
    let text = rests(&["R", "R", "R", "R"]).replace("bar 3\n", "bar 3\nchords: @1 G\n");
    assert_eq!(part_mei(&text).matches("<multiRest").count(), 2, "chords");
    let marked = part_mei(&rests(&["C5/1", " rehearsal=A|R", "R", "D5/1"]));
    assert_eq!(
        marked.matches("<multiRest").count(),
        1,
        "a run starts at its mark"
    );
    assert!(marked.contains("<reh"), "{marked}");
    let single = part_mei(&rests(&["C5/1", "R", "D5/1"]));
    assert!(!single.contains("multiRest"), "one bar's rest stays a bar");
}

#[test]
fn a_part_names_its_instrument_in_the_page_heads() {
    let mei = part_mei(&rests(&["C5/1"]));
    assert_eq!(mei.matches(">Violin</rend>").count(), 2, "{mei}");
    assert!(!mei.contains("<label"), "no name beside the staff: {mei}");
}

#[test]
fn a_tempo_is_written_out() {
    let score = breve::parse("breve 0.3\n\ninstrument Vn name=\"Violin\"\n\nbar 1 key=C meter=4/4\ntempo: @1 tempo=96\nVn: C5/1\n\nbar 2\ntempo: @1 tempo=60 \"Adagio\"\nVn: C5/1\n").unwrap();
    let mei = breve::mei::write(&score);
    assert!(mei.contains("\u{E1D5}</rend> = 96</tempo>"), "{mei}");
    assert!(mei.contains(">Adagio <rend"), "{mei}");
}

#[test]
fn breaks_become_sb_and_pb() {
    use breve::layout::{Break, Layout};
    let score = breve::parse(&rests(&["C5/1", "R", "R", "R", "R", "D5/1"])).unwrap();
    let layout = Layout {
        breaks: [(0, Break::Page), (2, Break::System), (4, Break::Page)]
            .into_iter()
            .collect(),
    };
    let mei = breve::mei::write_laid_out(&score, &breve::mei::MeiOptions::default(), &layout);
    let sb = mei.find(r#"<sb xml:id="sb-2"/>"#).expect("a system break");
    assert!(sb < mei.find(r#"xml:id="m2""#).unwrap(), "before its bar");
    assert!(mei.contains(r#"<pb xml:id="pb-4"/>"#));
    assert!(!mei.contains("pb-0"), "nothing before the first bar");
    let part = breve::mei::write_laid_out(
        &breve::part(&score, "Vn").unwrap(),
        &breve::mei::MeiOptions {
            part: true,
            ..Default::default()
        },
        &layout,
    );
    // Bars 2–5 rest; the breaks before bars 3 and 5 leave one run, bars 3–4.
    assert_eq!(part.matches("<multiRest").count(), 1, "{part}");
    assert!(part.contains(r#"num="2""#), "{part}");
}

/// A tempo-line fermata sits on the note each staff starts at its beat, so
/// it centres on the head; a staff with nothing starting there keeps the beat.
#[test]
fn tempo_line_fermatas_sit_on_their_notes() {
    let doc = mei::write(
        &parse(
            "breve 0.3\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\n\n\
             bar 1 key=C meter=4/4\ntempo: @4 !ferm\nVn: C5/2. D5/4\nVc: C3/1\n",
        )
        .unwrap(),
    );
    let fermatas: Vec<&str> = doc
        .split("<fermata ")
        .skip(1)
        .map(|f| f.split("/>").next().unwrap())
        .collect();
    assert_eq!(fermatas.len(), 2, "{fermatas:?}");
    let on_note = fermatas.iter().find(|f| f.contains("staff=\"1\"")).unwrap();
    let id = on_note
        .split("startid=\"#")
        .nth(1)
        .and_then(|r| r.split('"').next())
        .unwrap_or_else(|| panic!("{on_note}"));
    let at = doc.find(&format!("xml:id=\"{id}\"")).unwrap();
    let open = doc[..at].rfind('<').unwrap();
    let note = &doc[open..open + doc[open..].find('>').unwrap()];
    assert!(
        note.starts_with("<note") && note.contains("pname=\"d\""),
        "{note}"
    );
    let on_beat = fermatas.iter().find(|f| f.contains("staff=\"2\"")).unwrap();
    assert!(on_beat.contains("tstamp=\"4\""), "{on_beat}");
    assert!(
        fermatas.iter().all(|f| f.contains("vo=\"1\"")),
        "lifted off the note: {fermatas:?}"
    );
}

#[test]
fn a_slur_across_staves_curves_toward_its_voice_s_staff() {
    let doc = written(
        "breve 0.3\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\n\nbar 1 key=C meter=4/4\n\
         Pf.R: (C5/8 A4 <staff=Pf.L> E4 C4) <staff=Pf.R> C5/2\n\
         Pf.L: (C3/8 E3 <staff=Pf.R> G4 C5) <staff=Pf.L> (C3/8 E3 G3 C4)\n",
    );
    let slurs: Vec<&str> = doc
        .split("<slur ")
        .skip(1)
        .map(|s| &s[..s.find("/>").unwrap()])
        .collect();
    assert_eq!(slurs.len(), 3, "{doc}");
    assert!(slurs[0].contains(r#"curvedir="above""#), "{}", slurs[0]);
    assert!(slurs[1].contains(r#"curvedir="below""#), "{}", slurs[1]);
    assert!(
        !slurs[2].contains("curvedir"),
        "a slur on one staff is left to the engraver: {}",
        slurs[2]
    );
}

#[test]
fn a_placed_slur_and_hairpin_take_their_side() {
    let doc = written(
        "breve 0.3\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=4/4\n\
         Vn: ^cresc( _(C5/4 D5 cresc) E5) (F5\n\nbar 2\nVn: G5/1)\n",
    );
    assert!(has(&doc, r#"<hairpin form="cres" place="above""#), "{doc}");
    assert!(has(&doc, r#"curvedir="below""#), "{doc}");
    let slurs = doc.matches("<slur ").count();
    assert_eq!(
        doc.matches("curvedir").count(),
        1,
        "{slurs} slurs, one placed"
    );
}
