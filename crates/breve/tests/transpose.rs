mod common;

use breve::model::{BarRange, Interval, Score};
use breve::transpose::{Selection, TransposeError, transpose};
use breve::{edit, parse, print};
use common::generate::{plan, realize};
use proptest::prelude::*;

const HEAD: &str = "breve 0.3\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Cl name=\"Clarinet in B♭\" clef=treble sounds=-M2\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\n\n";

const THREE: &str = "bar 1 key=C meter=4/4\nchords: @1 C @3 G/B\nVn: {C#5/8} D5/4 E5 [F5 A5]/2\nCl: C5/1\nPf.R: E5/1\nPf.L: C3/1\n\nbar 2\nVn: G5/1\nCl: D5/1\nPf.R: B4/1\nPf.L: G2/1\n\nbar 3\nVn: Gn5/1\nCl: E5/1\nPf.R: C5/1\nPf.L: C3/1\n";

fn score(bars: &str) -> Score {
    let text = format!("{HEAD}{bars}");
    parse(&text).unwrap_or_else(|e| panic!("{e:?}\n{text}"))
}

/// The bars as the printer writes them, for comparing with hand-written Breve.
fn printed(score: &Score) -> String {
    print(score).unwrap().strip_prefix(HEAD).unwrap().to_owned()
}

fn canonical(bars: &str) -> String {
    printed(&score(bars))
}

fn by(s: &str) -> Interval {
    s.parse().unwrap()
}

fn within(range: Option<std::ops::RangeInclusive<u32>>, labels: &[&str], s: &Score) -> Selection {
    Selection {
        bars: range.map(|bars| BarRange { movement: 1, bars }),
        parts: edit::parts(s, labels).unwrap(),
    }
}

fn messages(errors: &[TransposeError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_whole_score_moves_notes_keys_and_chord_symbols() {
    let s = score(THREE);
    let out = transpose(&s, by("+M2"), &Selection::all()).unwrap();
    assert_eq!(
        printed(&out),
        canonical(
            "bar 1 key=D meter=4/4\nchords: @1 D @3 A/C#\nVn: {D#5/8} E5/4 F#5 [G5 B5]/2\nCl: D5/1\nPf.R: F#5/1\nPf.L: D3/1\n\nbar 2\nVn: A5/1\nCl: E5/1\nPf.R: C#5/1\nPf.L: A2/1\n\nbar 3\nVn: An5/1\nCl: F#5/1\nPf.R: D5/1\nPf.L: D3/1\n"
        )
    );
    assert!(print(&out).unwrap().contains("sounds=-M2"));
}

#[test]
fn a_range_of_bars_gets_a_key_change_in_and_out() {
    let s = score(THREE);
    let out = transpose(&s, by("-m3"), &within(Some(2..=2), &[], &s)).unwrap();
    assert_eq!(
        printed(&out),
        canonical(
            &THREE
                .replace("bar 2\n", "bar 2 key=A\n")
                .replace("Vn: G5/1", "Vn: E5/1")
                .replace("Cl: D5/1", "Cl: B4/1")
                .replace("Pf.R: B4/1", "Pf.R: G#4/1")
                .replace("Pf.L: G2/1", "Pf.L: E2/1")
                .replace("bar 3\n", "bar 3 key=C\n")
        )
    );
}

#[test]
fn some_parts_move_and_the_key_stays() {
    let s = score(THREE);
    let out = transpose(&s, by("+P8"), &within(None, &["Pf.L", "Vn"], &s)).unwrap();
    assert_eq!(
        printed(&out),
        canonical(
            &THREE
                .replace("{C#5/8} D5/4 E5 [F5 A5]/2", "{C#6/8} D6/4 E6 [F6 A6]/2")
                .replace("Vn: G5/1", "Vn: G6/1")
                .replace("Vn: Gn5/1", "Vn: Gn6/1")
                .replace("Pf.L: C3/1", "Pf.L: C4/1")
                .replace("Pf.L: G2/1", "Pf.L: G3/1")
        )
    );
}

#[test]
fn a_key_past_seven_sharps_is_respelled_with_its_notes() {
    let s = score("bar 1 key=C# meter=4/4\nVn: C#5/2 E#5\nCl: R\nPf.R: R\nPf.L: R\n");
    let out = transpose(&s, by("+M2"), &Selection::all()).unwrap();
    assert_eq!(
        printed(&out),
        canonical("bar 1 key=Eb meter=4/4\nVn: Eb5/2 G5\nCl: R\nPf.R: R\nPf.L: R\n")
    );
}

#[test]
fn up_and_back_down_gives_back_the_score() {
    let s = score(&THREE.replace("Gn5", "G5"));
    let up = transpose(&s, by("+m3"), &Selection::all()).unwrap();
    let back = transpose(&up, by("-m3"), &Selection::all()).unwrap();
    assert_eq!(printed(&back), printed(&s));
}

#[test]
fn a_tie_between_keys_spelled_apart_keeps_one_spelling() {
    let s = score(
        "bar 1 key=E meter=4/4\nVn: E5/1~\nCl: R\nPf.R: R\nPf.L: R\n\nbar 2 key=C\nVn: E5/1\nCl: R\nPf.R: R\nPf.L: R\n",
    );
    let out = transpose(&s, by("+A4"), &Selection::all()).unwrap();
    assert_eq!(
        printed(&out),
        canonical(
            "bar 1 key=Bb meter=4/4\nVn: Bb5/1~\nCl: R\nPf.R: R\nPf.L: R\n\nbar 2 key=F#\nVn: Bb5/1\nCl: R\nPf.R: R\nPf.L: R\n"
        )
    );
}

#[test]
fn notes_out_of_range_are_all_refused() {
    let s = score("bar 1 key=C meter=4/4\nVn: G9/2 A9\nCl: C5/1\nPf.R: R\nPf.L: R\n");
    let errors = transpose(&s, by("+P8"), &Selection::all()).unwrap_err();
    assert_eq!(
        messages(&errors),
        "bar 1, Vn: G9 moved +P8 leaves the octaves Breve writes (0–9)\nbar 1, Vn: A9 moved +P8 leaves the octaves Breve writes (0–9)"
    );
    assert_eq!(errors[0].note, Some("G9".parse().unwrap()));
}

#[test]
fn a_tie_out_of_the_range_is_refused() {
    let s = score(
        &THREE
            .replace("Cl: D5/1", "Cl: D5/1~")
            .replace("Cl: E5/1", "Cl: D5/1"),
    );
    let errors = transpose(&s, by("+M2"), &within(Some(2..=2), &[], &s)).unwrap_err();
    assert_eq!(
        messages(&errors),
        "bar 2: a tie joins notes of different pitch"
    );
}

#[test]
fn a_range_with_no_bars_is_refused() {
    let s = score(THREE);
    let errors = transpose(&s, by("+M2"), &within(Some(7..=9), &[], &s)).unwrap_err();
    assert_eq!(messages(&errors), "no bar numbered 7 to 9");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// A transposed score prints as Breve that reads back as the same score.
    #[test]
    fn a_transposed_score_prints_and_reads_back(plan in plan(), up in any::<bool>(), n in 0usize..6) {
        let score = realize(&plan).score;
        let interval = ["M2", "m3", "P4", "A4", "P5", "M6"][n];
        let interval = by(&format!("{}{interval}", if up { '+' } else { '-' }));
        let out = match transpose(&score, interval, &Selection::all()) {
            Ok(out) => out,
            Err(e) if e.iter().all(|e| e.note.is_some()) => return Ok(()),
            Err(e) => return Err(TestCaseError::fail(messages(&e))),
        };
        let text = print(&out).unwrap();
        let read = parse(&text).map_err(|e| TestCaseError::fail(format!("{e:?}\n{text}")))?;
        prop_assert_eq!(print(&read).unwrap(), text);
    }
}
