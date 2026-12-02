//! Tremolos (story 091): written, checked, drawn, exchanged and played.

use breve::midi::{MidiOptions, perform};
use breve::model::{Mark, Tremolo, Value, VoiceItem};

const HEAD: &str = "breve 0.2\ntitle \"T\"\n\ninstrument Vn name=\"Violin\" clef=treble\n\n";

fn score(bars: &str) -> breve::model::Score {
    let text = format!("{HEAD}{bars}");
    breve::parse(&text).unwrap_or_else(|e| panic!("{}", e[0]))
}

fn problems(bars: &str) -> Vec<String> {
    match breve::parse(&format!("{HEAD}{bars}")) {
        Ok(_) => Vec::new(),
        Err(errors) => errors.iter().map(ToString::to_string).collect(),
    }
}

const DEMO: &str =
    "bar 1 key=C meter=4/4\nVn: C5/2!trem16 E5!trem\n\nbar 2\nVn: trem16{G4/2 B4} [G4 G5]!trem8\n";

#[test]
fn both_kinds_read_and_print_unchanged() {
    let s = score(DEMO);
    assert!(breve::validate(&s).is_empty(), "{:?}", breve::validate(&s));
    let events = s.events();
    assert_eq!(events[0].marks, [Mark::Trem16]);
    assert_eq!(events[1].tremolo(), Some(Tremolo::Unmeasured));
    match &s.bars()[1].voices[0].items[0] {
        VoiceItem::Tuplet(t) => {
            assert_eq!((t.actual, t.normal), (2, 1));
            assert_eq!(t.tremolo, Some(Tremolo::Measured(Value::Sixteenth)));
        }
        other => panic!("{other:?}"),
    }
    let printed = breve::print(&s).unwrap();
    assert_eq!(printed, format!("{HEAD}{DEMO}"));
}

#[test]
fn a_group_lasts_as_long_as_one_of_its_notes() {
    assert!(problems("bar 1 key=C meter=2/4\nVn: trem{C4/2 [E4 G4]/2}\n").is_empty());
    let long = problems("bar 1 key=C meter=2/4\nVn: trem{C4/2 E4/2} C5/2\n");
    assert!(long[0].contains("the voice lasts"), "{long:?}");
}

#[test]
fn a_group_holds_two_notes_of_one_length() {
    for bad in [
        "Vn: trem16{C5/2 D5/4} r/4 r/2",
        "Vn: trem16{C5/2 D5/2 E5/2} r/4",
        "Vn: trem16{C5/2 r/2} r/2",
        "Vn: trem16{C5/2!trem8 D5/2} r/2",
    ] {
        let text = format!("{HEAD}bar 1 key=C meter=4/4\n{bad}\n");
        let errors = breve::parse(&text).expect_err(bad);
        assert!(
            errors[0].to_string().contains("tremolo group"),
            "{bad}: {}",
            errors[0]
        );
    }
    let unknown = breve::parse(&format!(
        "{HEAD}bar 1 key=C meter=4/4\nVn: trem12{{C5/2 D5/2}} r/2\n"
    ));
    assert!(unknown.is_err());
}

#[test]
fn a_tremolo_goes_on_a_note_at_a_value_that_fits() {
    let rest = problems("bar 1 key=C meter=4/4\nVn: r/2!trem16 C5/2\n");
    assert!(rest[0].contains("on a note or chord"), "{rest:?}");
    let twice = problems("bar 1 key=C meter=4/4\nVn: C5/2!trem16!trem8 C5/2\n");
    assert!(twice[0].contains("on a note or chord"), "{twice:?}");
    let grace = problems("bar 1 key=C meter=4/4\nVn: {D5/8!trem32} C5/1\n");
    assert!(!grace.is_empty(), "grace notes take no marks at all");
    let slow = problems("bar 1 key=C meter=4/4\nVn: C5/8!trem8 r/8 r/4 r/2\n");
    assert!(slow[0].contains("trem8 must fit"), "{slow:?}");
    let dotted = problems("bar 1 key=C meter=3/4\nVn: C5/4.!trem16 D5/8 E5/4\n");
    assert!(dotted.is_empty(), "six sixteenths fit: {dotted:?}");
    let group = problems("bar 1 key=C meter=4/4\nVn: trem8{C5/8 D5/8} r/8 r/4 r/2\n");
    assert!(group[0].contains("trem8 must fit"), "{group:?}");
}

#[test]
fn mei_draws_strokes_and_beams() {
    let mei = breve::mei::write(&score(DEMO));
    assert!(
        mei.contains(r#"<bTrem xml:id="bt0" unitdur="16">"#),
        "{mei}"
    );
    assert!(mei.contains(r#"unitdur="32" form="unmeas""#), "{mei}");
    assert!(
        mei.contains(r#"<fTrem xml:id="ft2" unitdur="16">"#),
        "{mei}"
    );
    assert!(!mei.contains("<tuplet"), "no tuplet bracket: {mei}");
}

#[test]
fn musicxml_carries_them_both_ways() {
    let s = score(DEMO);
    let xml = breve::musicxml::write(&s);
    assert!(
        xml.contains(r#"<tremolo type="single">2</tremolo>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<tremolo type="unmeasured">3</tremolo>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<tremolo type="start">2</tremolo>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<tremolo type="single">1</tremolo>"#),
        "{xml}"
    );
    assert!(!xml.contains("<tuplet "), "{xml}");
    let back = breve::musicxml::read(&xml).unwrap();
    let printed = breve::print(&back.score).unwrap();
    for token in ["C5/2!trem16", "E5!trem", "trem16{G4/2 B4}", "[G4 G5]!trem8"] {
        assert!(printed.contains(token), "{token}: {printed}");
    }
}

#[test]
fn musicxml_strokes_add_to_the_notes_own_flags() {
    let s = score("bar 1 key=C meter=2/4\nVn: C5/8!trem32 D5/8!trem16 E5/4!trem32\n");
    let xml = breve::musicxml::write(&s);
    assert!(
        xml.contains(r#"<tremolo type="single">2</tremolo>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<tremolo type="single">1</tremolo>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<tremolo type="single">3</tremolo>"#),
        "{xml}"
    );
    let printed = breve::print(&breve::musicxml::read(&xml).unwrap().score).unwrap();
    assert!(
        printed.contains("C5/8!trem32 D5!trem16 E5/4!trem32"),
        "{printed}"
    );
}

#[test]
fn they_play_as_repeated_and_alternating_notes() {
    let p = perform(&score(DEMO), &MidiOptions::default());
    let notes = &p.staves[0].notes;
    let in_bar = |bar: i64| -> Vec<u8> {
        let whole = p.ppq as i64 * 4;
        let mut in_bar: Vec<(i64, u8)> = notes
            .iter()
            .filter(|n| n.start >= bar * whole && n.start < (bar + 1) * whole)
            .map(|n| (n.start, n.key))
            .collect();
        in_bar.sort();
        in_bar.into_iter().map(|(_, k)| k).collect()
    };
    let one = in_bar(0);
    let c5 = one.iter().filter(|k| **k == 72).count();
    assert_eq!(c5, 8, "a half note in sixteenths: {one:?}");
    let e5 = one.iter().filter(|k| **k == 76).count();
    assert!(e5 > 8, "unmeasured is faster: {e5}");
    let two = in_bar(1);
    assert_eq!(&two[..8], [67, 71, 67, 71, 67, 71, 67, 71], "{two:?}");
    let octaves = &two[8..];
    assert_eq!(octaves.len(), 8, "four eighths of two notes: {octaves:?}");
    let mut by_key: Vec<_> = notes.iter().map(|n| (n.key, n.start, n.end)).collect();
    by_key.sort();
    assert!(
        by_key
            .windows(2)
            .all(|w| w[0].0 != w[1].0 || w[0].2 <= w[1].1),
        "no overlaps"
    );
}
