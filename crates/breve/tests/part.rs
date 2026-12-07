use breve::{PartError, parse, part, print};

pub const SUITE: &str = "breve 0.4\ntitle \"Suite\"\ncomposer \"A. Composer\"\n\ninstrument Fl name=\"Flute\" clef=treble\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\ngroup Vn Vc\next midi program Fl=74 Vn=41 Vc=43\n\nbar 1 key=C meter=4/4\ntempo: @1 tempo=96\nchords: @1 C\nFl: C5/1\nVn: E5/1\nVc: C3/1\n\nbar 2\nFl: D5/1\nVn: R\nVc: G2/1\n";

#[test]
fn a_part_keeps_its_instrument_and_the_shared_lines() {
    let score = parse(SUITE).unwrap();
    let vn = print(&part(&score, "Vn").unwrap()).unwrap();
    assert_eq!(
        vn,
        "breve 0.4\ntitle \"Suite\"\ncomposer \"A. Composer\"\n\ninstrument Vn name=\"Violin\" clef=treble\next midi program Vn=41\n\nbar 1 key=C meter=4/4\ntempo: @1 tempo=96\nchords: @1 C\nVn: E5/1\n\nbar 2\nVn: R\n"
    );
}

#[test]
fn a_piano_part_keeps_both_staves() {
    let score = parse("breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\n\nbar 1 key=C meter=4/4\nVn: C5/1\nPf.R: E4/1\nPf.R v2: C4/1\nPf.L: C3/1\nPf.L dyn: @1 <p>\n").unwrap();
    let pf = print(&part(&score, "Pf").unwrap()).unwrap();
    assert!(
        pf.contains("Pf.R v1: E4/1\nPf.R v2: C4/1\nPf.L: C3/1\nPf.L dyn: @1 <p>\n"),
        "{pf}"
    );
    assert!(!pf.contains("Vn"), "{pf}");
}

#[test]
fn an_unknown_instrument_lists_the_others() {
    let score = parse(SUITE).unwrap();
    let e = part(&score, "Ob").unwrap_err();
    assert!(matches!(e, PartError::NoInstrument { .. }));
    assert_eq!(e.to_string(), "no instrument Ob; the score has Fl, Vn, Vc");
}
