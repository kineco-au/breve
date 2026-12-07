mod common;

use std::fs;
use std::path::PathBuf;

use breve::model::*;
use breve::{PrintError, parse, print, print_bars};
use common::*;

fn fixture(dir: &str, name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(dir)
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn names(dir: &str) -> Vec<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(dir);
    let mut names: Vec<String> = fs::read_dir(path)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".breve"))
        .collect();
    names.sort();
    names
}

fn ok(text: &str) -> Score {
    parse(text).unwrap_or_else(|errors| {
        let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
        panic!("{}\n{text}", shown.join("\n"))
    })
}

#[test]
fn every_spec_example_prints_in_canonical_form() {
    let mut wrong = Vec::new();
    for name in names("spec") {
        let printed = print(&ok(&fixture("spec", &name))).unwrap();
        let canonical = fixture("canonical", &name);
        if printed != canonical {
            wrong.push(format!(
                "{name}\n--- printed\n{printed}--- canonical\n{canonical}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn canonical_forms_print_back_unchanged() {
    for name in names("canonical") {
        let text = fixture("canonical", &name);
        assert_eq!(print(&ok(&text)).unwrap(), text, "{name}");
    }
}

#[test]
fn section_19_built_by_hand_prints_canonically() {
    assert_eq!(
        print(&section_19()).unwrap(),
        fixture("canonical", "section-19-1.breve")
    );
}

#[test]
fn a_range_of_bars_prints_as_a_fragment() {
    let score = section_19();
    assert_eq!(
        print_bars(&score, 10..=11).unwrap(),
        concat!(
            "bar 10 key=D meter=4/4\n",
            "tempo: @1 ...tempo=72 @3 rit( to=56\n",
            "chords: @1 A7\n",
            "Vn: <clef=treble> ...<mp> cresc( D5/4~gliss A5 G5/2!tr\n",
            "Pf.R: <clef=treble> [C#4 E4 G4]/1!arp\n",
            "Pf.L: <clef=bass> ped( A2/1\n",
            "\n",
            "bar 11\n",
            "tempo: @4 !ferm\n",
            "chords: @1 D/F#\n",
            "Vn: F#5/2. cresc) <f> E5/4\n",
            "Pf.R: [D4 F#4 A4]/2. [C#4 E4 A4]/4\n",
            "Pf.L: F#2/2. ped) A2/4\n",
        )
    );
}

#[test]
fn a_cut_start_is_continued() {
    let score = section_19();
    let text = print_bars(&score, 11..=11).unwrap();
    assert_eq!(
        text,
        concat!(
            "bar 11 key=D meter=4/4\n",
            "tempo: @1 ...tempo=72 ...rit( to=56 @4 !ferm\n",
            "chords: @1 D/F#\n",
            "Vn: <clef=treble> ...<mp> ...cresc( F#5/2. cresc) <f> E5/4\n",
            "Pf.R: <clef=treble> [D4 F#4 A4]/2. [C#4 E4 A4]/4\n",
            "Pf.L: <clef=bass> ...ped( F#2/2. ped) A2/4\n",
        )
    );
    let fragment = ok(&text);
    assert_eq!(print(&fragment).unwrap(), text);
    assert!(matches!(
        fragment.spans()[0].start,
        Anchor::Before(SpanLine::Tempo)
    ));
}

#[test]
fn a_tie_across_the_cut_marks_the_first_note() {
    let score = ok(concat!(
        "bar 1 key=C meter=4/4\n",
        "Vn: C5/2 D5~\n",
        "Vc: C3/1\n",
        "\n",
        "bar 2\n",
        "Vn: D5/2 E5\n",
        "Vc: C3/1\n",
    ));
    let text = print_bars(&score, 2..=2).unwrap();
    assert_eq!(text, "bar 2 key=C meter=4/4\nVn: ~D5/2 E5\nVc: C3/1\n");
    let fragment = ok(&text);
    assert!(fragment.events()[0].tied_in);
    assert_eq!(print(&fragment).unwrap(), text);
}

#[test]
fn print_errors() {
    let score = section_19();
    assert_eq!(
        print_bars(&score, 20..=30),
        Err(PrintError::NoBars(20..=30))
    );
    let fragment = ok("bar 1 key=C meter=4/4\nVn: C5/1\n");
    let mut b = ScoreBuilder::new();
    b.header(Header {
        version: breve::language_version().into(),
        title: None,
        composer: None,
        extensions: Vec::new(),
    });
    b.instrument("Vn", None, &[(None, None)]).unwrap();
    assert!(matches!(
        print(&b.build().unwrap()),
        Err(PrintError::Unprintable { .. })
    ));
    assert!(print(&fragment).is_ok());
    let mut b = ScoreBuilder::new();
    b.header(Header {
        version: breve::language_version().into(),
        title: None,
        composer: None,
        extensions: Vec::new(),
    });
    let vn = b
        .instrument("Vn", Some("Violin"), &[(None, Some(Clef::Treble))])
        .unwrap()[0];
    bar(&mut b, 1, "C", "4/4");
    b.voice(vn, 1).unwrap();
    b.event(note("C5", "/1").tied_in()).unwrap();
    assert_eq!(
        print(&b.build().unwrap()),
        Err(PrintError::ContinuedInFullScore)
    );
}

#[test]
fn clefs_print_in_the_header_and_where_they_change() {
    let text = concat!(
        "breve 0.4\n",
        "\n",
        "instrument Vc name=\"Cello\" clef=bass\n",
        "instrument Pf name=\"Piano\" staves=R,L clef=treble,bass\n",
        "\n",
        "bar 1 key=C meter=4/4\n",
        "Vc: C3/2 <clef=tenor> D4\n",
        "Pf.R: C5/1\n",
        "Pf.L: C3/1\n",
        "\n",
        "bar 2\n",
        "Vc: E4/1\n",
        "Pf.R: C5/1\n",
        "Pf.L: C3/1\n",
    );
    let score = ok(text);
    assert_eq!(print(&score).unwrap(), text);
    let range = print_bars(&score, 2..=2).unwrap();
    assert_eq!(
        range,
        "bar 2 key=C meter=4/4\nVc: <clef=tenor> E4/1\nPf.R: <clef=treble> C5/1\nPf.L: <clef=bass> C3/1\n"
    );
    assert_eq!(print(&ok(&range)).unwrap(), range);
}

#[test]
fn transposition_prints_after_the_clefs() {
    let text = "breve 0.4\n\ninstrument Cl name=\"Clarinet\" clef=treble sounds=-M2\n\nbar 1 key=C meter=4/4\nCl: C5/1\n";
    assert_eq!(print(&breve::parse(text).unwrap()).unwrap(), text);
}

#[test]
fn verses_print_after_their_note_line() {
    let text = "bar 1 key=C meter=4/4\nSop: C5/4 D5 E5 F5\nSop lyrics: Twin- kle \"New York\" \"a-\"-\nSop lyrics 2: _ la \"_\" lu\nSop dyn: @1 <p>\n";
    assert_eq!(print(&parse(text).unwrap()).unwrap(), text);
}

const CONTEXT: &str = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\n\nbar 1 key=C meter=4/4\ntempo: @1 tempo=72\nVn: <f> C5/4 <pizz> D5 E5 F5\nVc: <p> C3/1\n\nbar 2\nVn: G5/1\nVc: <mf> D3/1\n";

#[test]
fn a_range_reminds_what_is_in_force() {
    let score = breve::parse(CONTEXT).unwrap();
    let fragment = breve::print_bars(&score, 2..=2).unwrap();
    assert_eq!(
        fragment,
        "bar 2 key=C meter=4/4\ntempo: @1 ...tempo=72\nVn: <clef=treble> <pizz> ...<f> G5/1\nVc: <clef=bass> <mf> D3/1\n"
    );
    let reread = breve::parse(&fragment).unwrap();
    let first = reread.bars()[0].voices[0].events()[0];
    assert_eq!(reread.event(first).reminder, Some(breve::model::Dynamic::F));
    assert_eq!(
        reread.event(first).dynamic,
        None,
        "a reminder is not a marking"
    );
    assert_eq!(breve::print(&reread).unwrap(), fragment);
    let whole = breve::print_bars(&score, 1..=2).unwrap();
    assert!(!whole.contains("..."), "nothing is in force before bar 1");
}

#[test]
fn chosen_staves_keep_the_tempo_line() {
    let score = breve::parse(CONTEXT).unwrap();
    let vn = score.staff("Vn").unwrap();
    let text = breve::print_staves(&score, 1, 2..=2, &[vn]).unwrap();
    assert_eq!(
        text,
        "bar 2 key=C meter=4/4\ntempo: @1 ...tempo=72\nVn: <clef=treble> <pizz> ...<f> G5/1\n"
    );
}

#[test]
fn reminders_belong_to_fragments_only() {
    let full = "breve 0.4\ninstrument Vn name=\"Violin\"\nbar 1 key=C meter=4/4\nVn: ...<f> C5/1\n";
    let e = &breve::parse(full).unwrap_err()[0];
    assert!(
        e.kind
            .to_string()
            .contains("a full score has nothing before it"),
        "{}",
        e.kind
    );
    let late = breve::parse("bar 1 key=C meter=4/4\nVn: C5/2 ...<f> D5\n").unwrap_err();
    assert!(
        late[0]
            .kind
            .to_string()
            .contains("before a voice's first event")
    );
    let tempo =
        breve::parse("bar 1 key=C meter=4/4\ntempo: @3 ...tempo=60\nVn: C5/1\n").unwrap_err();
    assert!(tempo[0].kind.to_string().contains("@1 of the first bar"));
}

#[test]
fn a_slur_s_and_a_hairpin_s_side_prints_back() {
    let text = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=4/4\nVn: ^cresc( _(C5/4 D5 cresc) E5) _dim( F5\nVn dyn: @1 ^dim( @4 dim)\n\nbar 2\nVn: G5/1 dim)\n";
    let score = ok(text);
    assert_eq!(breve::print(&score).unwrap(), text);
    let fragment = breve::print_bars(&score, 2..=2).unwrap();
    assert!(fragment.contains("..._dim( G5/1 dim)"), "{fragment}");
}
