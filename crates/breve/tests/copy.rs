mod common;

use breve::edit::{Destination, Passage, copy, move_bars};
use breve::model::BarRange;
use common::generate::{plan, realize};
use proptest::prelude::*;

const SCORE: &str = "breve 0.4

instrument Vn name=\"Violin\" clef=treble
instrument Va name=\"Viola\" clef=alto

bar 1 key=C meter=4/4
tempo: @1 tempo=96
Vn: <p> C5/4 cresc( D5 E5 F5~
Va: C4/1

bar 2
Vn: F5/4 G5 <clef=bass> A3 B3 cresc)
Va: R

bar 3 key=G meter=3/4
tempo: @1 tempo=120
Vn: <clef=treble> <f> (G5/4 A5 B5)
Va: G3/2.

bar 4
Vn: G5/2.
Va: <mf> D4/2.
";

fn bars(text: &str) -> BarRange {
    text.parse().unwrap()
}

fn passage(range: &str, parts: &[&str], to: &[&str]) -> Passage {
    Passage {
        bars: bars(range),
        parts: parts.iter().map(|s| s.to_string()).collect(),
        to: to.iter().map(|s| s.to_string()).collect(),
        transpose: None,
    }
}

fn body(text: &str) -> String {
    let at = text.find("\nbar ").unwrap();
    text[at + 1..].to_string()
}

fn copied(what: Passage, dest: Destination) -> String {
    let score = breve::parse(SCORE).unwrap();
    match copy(&score, None, &what, &dest) {
        Ok(e) => body(&breve::print(&e.score).unwrap()),
        Err(e) => format!("ERR {e:?}"),
    }
}

fn moved(what: Passage, dest: Destination) -> String {
    let score = breve::parse(SCORE).unwrap();
    match move_bars(&score, &what, &dest) {
        Ok(e) => body(&breve::print(&e.score).unwrap()),
        Err(e) => format!("ERR {e:?}"),
    }
}

fn after(a: u32) -> Destination {
    Destination::After {
        movement: 1,
        after: a,
    }
}

fn at(b: u32) -> Destination {
    Destination::At {
        movement: 1,
        bar: b,
    }
}

/// The bars of `text` from `bar N` on.
fn from_bar(text: &str, n: u32) -> String {
    let at = text.find(&format!("bar {n}")).unwrap();
    text[at..].to_string()
}

#[test]
fn bars_are_copied_after_a_bar_and_renumbered() {
    let out = copied(passage("1", &[], &[]), after(2));
    assert_eq!(
        from_bar(&out, 3),
        "bar 3
tempo: @1 tempo=96
Vn: <clef=treble> <p> C5/4 cresc( D5 E5 F5 cresc)
Va: C4/1

bar 4 key=G meter=3/4
tempo: @1 tempo=120
Vn: <f> (G5/4 A5 B5)
Va: G3/2.

bar 5
Vn: G5/2.
Va: <mf> D4/2.
"
    );
}

#[test]
fn bars_are_copied_before_the_first() {
    let out = copied(passage("4", &[], &[]), after(0));
    assert!(out.starts_with(
        "bar 1 key=G meter=3/4\ntempo: @1 tempo=120\nVn: <f> G5/2.\nVa: <mf> D4/2.\n\nbar 2 key=C meter=4/4\ntempo: @1 tempo=96\nVn: <p> C5/4"
    ), "{out}");
}

#[test]
fn a_copy_over_bars_adds_none() {
    let out = copied(passage("3", &[], &[]), at(4));
    assert_eq!(
        from_bar(&out, 4),
        "bar 4\ntempo: @1 tempo=120\nVn: <f> (G5/4 A5 B5)\nVa: G3/2.\n"
    );
}

#[test]
fn what_crosses_the_edges_is_cut() {
    let out = copied(passage("2-3", &[], &[]), after(4));
    assert_eq!(
        from_bar(&out, 5),
        "bar 5 key=C meter=4/4
tempo: @1 tempo=96
Vn: cresc( <p> F5/4 G5 <clef=bass> A3 B3 cresc)
Va: R

bar 6 key=G meter=3/4
tempo: @1 tempo=120
Vn: <clef=treble> <f> (G5/4 A5 B5)
Va: G3/2.
"
    );
}

#[test]
fn a_tempo_span_crossing_out_ends_on_the_last_beat() {
    let text = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=4/4\ntempo: @1 tempo=96 @3 rit(\nVn: C5/1\n\nbar 2\ntempo: @3 rit) tempo=60\nVn: D5/1\n";
    let score = breve::parse(text).unwrap();
    let out = copy(&score, None, &passage("1", &[], &[]), &after(2)).unwrap();
    let printed = breve::print(&out.score).unwrap();
    assert!(
        printed.ends_with("bar 3\ntempo: @1 tempo=96 @3 rit( @4 rit)\nVn: C5/1\n"),
        "{printed}"
    );
}

#[test]
fn a_move_deletes_the_bars_and_restates_what_was_in_force() {
    let out = moved(passage("1", &[], &[]), after(4));
    assert_eq!(
        out,
        "bar 1 key=C meter=4/4
tempo: @1 tempo=96
Vn: cresc( <p> F5/4 G5 <clef=bass> A3 B3 cresc)
Va: R

bar 2 key=G meter=3/4
tempo: @1 tempo=120
Vn: <clef=treble> <f> (G5/4 A5 B5)
Va: G3/2.

bar 3
Vn: G5/2.
Va: <mf> D4/2.

bar 4 key=C meter=4/4
tempo: @1 tempo=96
Vn: <p> C5/4 cresc( D5 E5 F5 cresc)
Va: C4/1
"
    );
}

#[test]
fn a_move_to_the_start() {
    let out = moved(passage("3-4", &[], &[]), after(0));
    assert!(out.starts_with("bar 1 key=G meter=3/4\ntempo: @1 tempo=120\nVn: <f> (G5/4 A5 B5)\n"));
    assert!(out.contains("bar 3 key=C meter=4/4\ntempo: @1 tempo=96\n"));
}

#[test]
fn a_part_is_copied_to_another_keeping_its_clef() {
    let out = copied(passage("3", &["Vn"], &["Va"]), at(4));
    assert_eq!(
        from_bar(&out, 4),
        "bar 4\nVn: G5/2.\nVa: <f> (G5/4 A5 B5)\n"
    );
}

#[test]
fn a_part_moved_leaves_rests_and_the_next_bar_restated() {
    let out = moved(passage("3", &["Vn"], &["Va"]), at(4));
    assert_eq!(
        from_bar(&out, 3),
        "bar 3 key=G meter=3/4\ntempo: @1 tempo=120\nVn: R\nVa: G3/2.\n\nbar 4\nVn: <clef=treble> <f> G5/2.\nVa: <f> (G5/4 A5 B5)\n"
    );
}

#[test]
fn a_part_copies_to_the_same_part_without_to() {
    let out = copied(passage("4", &["Va"], &[]), at(3));
    assert!(out.contains("bar 3 key=G meter=3/4\ntempo: @1 tempo=120\nVn: <clef=treble> <f> (G5/4 A5 B5)\nVa: <mf> D4/2.\n"), "{out}");
}

#[test]
fn a_voice_is_copied_to_a_voice() {
    let text = "breve 0.4\n\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\n\nbar 1 key=C meter=4/4\nPf.R v1: C5/1\nPf.R v2: E4/1\nPf.L: C3/1\n\nbar 2\nPf.R: D5/1\nPf.L: G2/1\n";
    let score = breve::parse(text).unwrap();
    let out = copy(
        &score,
        None,
        &passage("1", &["Pf.R v2"], &["Pf.L v2"]),
        &at(2),
    )
    .unwrap();
    let printed = breve::print(&out.score).unwrap();
    assert!(
        printed.ends_with("bar 2\nPf.R: D5/1\nPf.L v1: G2/1\nPf.L v2: E4/1\n"),
        "{printed}"
    );
}

#[test]
fn a_copy_comes_from_another_score() {
    let other = breve::parse("breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=4/4\nVn: E5/1\n").unwrap();
    let score = breve::parse(SCORE).unwrap();
    let out = copy(&score, Some(&other), &passage("1", &["Vn"], &[]), &at(1)).unwrap();
    let printed = breve::print(&out.score).unwrap();
    assert!(printed.contains("bar 1 key=C meter=4/4\ntempo: @1 tempo=96\nVn: E5/1\nVa: C4/1\n\nbar 2\nVn: cresc( <p> F5/4"), "{printed}");
    let bars_only = copy(&other, Some(&score), &passage("2", &[], &[]), &after(1)).unwrap_err();
    assert_eq!(bars_only[0].message, "the score has no staff \"Va\"");
}

#[test]
fn a_copy_is_transposed_on_the_way() {
    let up = Passage {
        transpose: Some("+M2".parse().unwrap()),
        ..passage("3", &[], &[])
    };
    let out = copied(up, after(4));
    assert_eq!(
        from_bar(&out, 5),
        "bar 5 key=A\ntempo: @1 tempo=120\nVn: <f> (A5/4 B5 C#6)\nVa: A3/2.\n"
    );
    let down = Passage {
        transpose: Some("-P5".parse().unwrap()),
        ..passage("3", &["Vn"], &["Va"])
    };
    let out = copied(down, at(4));
    assert_eq!(
        from_bar(&out, 4),
        "bar 4\nVn: G5/2.\nVa: <f> (C5/4 D5 E5)\n"
    );
}

#[test]
fn refusals() {
    let err = |out: String| {
        out.strip_prefix("ERR ")
            .map(str::to_owned)
            .unwrap_or_else(|| panic!("{out}"))
    };
    assert!(err(moved(passage("1-2", &[], &[]), after(1))).contains("a move cannot overlap"));
    assert!(err(moved(passage("2-3", &[], &[]), at(3))).contains("a move cannot overlap"));
    assert!(
        err(copied(passage("1", &["Vn"], &[]), at(3)))
            .contains("bar 3 is in 3/4; bar 1, copied to it, is in 4/4")
    );
    assert!(err(copied(passage("1", &["Vn"], &[]), after(3))).contains("cannot be inserted"));
    assert!(err(copied(passage("1", &["Vn"], &["Va", "Vn"]), at(2))).contains("name as many"));
    assert!(
        err(copied(passage("1-3", &[], &[]), at(3)))
            .contains("the copy is 3 bars; from bar 3 its movement has 2")
    );
    let vc = err(copied(passage("1", &["Vc"], &[]), at(2)));
    assert!(vc.contains("no staff or voice"), "{vc}");
    assert!(err(copied(passage("9", &[], &[]), at(2))).contains("no bar numbered 9"));
}

#[test]
fn a_move_of_another_part_may_overlap() {
    let out = moved(passage("3-4", &["Vn"], &["Va"]), at(3));
    assert!(
        out.contains("bar 3 key=G meter=3/4\ntempo: @1 tempo=120\nVn: R\nVa: <f> (G5/4 A5 B5)\n"),
        "{out}"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Any copy or move of a score's bars, every staff or its first, is
    /// refused for a reason given or prints and reads back.
    #[test]
    fn a_copied_score_prints_and_reads_back(
        plan in plan(),
        a in 0usize..4,
        n in 1usize..3,
        d in 0usize..5,
        over in any::<bool>(),
        part in any::<bool>(),
        remove in any::<bool>(),
    ) {
        let s = realize(&plan).score;
        prop_assume!(s.header().is_some() && s.movements().is_empty());
        let count = s.bars().len();
        prop_assume!(a < count);
        let last = (a + n - 1).min(count - 1);
        let number = |i: usize| s.bars()[i].number;
        let what = Passage {
            bars: BarRange { movement: 1, bars: number(a)..=number(last) },
            parts: if part { vec![s.staff_label(breve::model::StaffId::from_index(0))] } else { vec![] },
            to: vec![],
            transpose: None,
        };
        let dest = if over || part {
            Destination::At { movement: 1, bar: number(d.min(count - 1)) }
        } else {
            Destination::After { movement: 1, after: if d == 0 { 0 } else { number((d - 1).min(count - 1)) } }
        };
        let out = if remove { move_bars(&s, &what, &dest) } else { copy(&s, None, &what, &dest) };
        let out = match out {
            Ok(out) => out,
            Err(e) => {
                let text = format!("{e:?}");
                prop_assume!(
                    text.contains("cannot overlap")
                        || text.contains("its movement has")
                        || text.contains("copied to it")
                        || text.contains("repeat")
                        || text.contains("ending")
                        || text.contains("jump"),
                    "{}",
                    format!("{text}\n{}", breve::print(&s).unwrap())
                );
                return Ok(());
            }
        };
        let text = breve::print(&out.score).map_err(|e| TestCaseError::fail(format!("{e:?} {what:?} {dest:?} remove={remove}\nFROM\n{}", breve::print(&s).unwrap())))?;
        let read = breve::parse(&text).map_err(|e| TestCaseError::fail(format!("{e:?}\n{text}\nFROM\n{}", breve::print(&s).unwrap())))?;
        prop_assert_eq!(breve::print(&read).unwrap(), text);
    }
}
