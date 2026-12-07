mod common;

use breve::edit::{self, EditError, Part};
use breve::model::{BarRange, Score, StaffId};
use breve::{parse, print};
use common::generate::{plan, realize};
use proptest::prelude::*;

const HEAD: &str = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\n\n";

fn score(bars: &str) -> Score {
    let text = format!("{HEAD}{bars}");
    parse(&text).unwrap_or_else(|e| panic!("{e:?}\n{text}"))
}

fn printed(score: &Score) -> String {
    print(score).unwrap().strip_prefix(HEAD).unwrap().to_owned()
}

fn bars(range: std::ops::RangeInclusive<u32>) -> BarRange {
    BarRange {
        movement: 1,
        bars: range,
    }
}

fn parts(score: &Score, labels: &[&str]) -> Vec<Part> {
    edit::parts(score, labels).unwrap()
}

fn messages(errors: &[EditError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

const THREE: &str = "bar 1 key=C meter=4/4\nVn: C5/4 D5 E5 F5\nPf.R: C5/1\nPf.L: C3/1\n\nbar 2\nVn: G5/1\nPf.R: D5/1\nPf.L: D3/1\n\nbar 3\nVn: A5/1\nPf.R: E5/1\nPf.L: E3/1\n";

#[test]
fn replacing_every_staff() {
    let s = score(THREE);
    let out = edit::replace(
        &s,
        &bars(2..=2),
        &[],
        "bar 2 key=C meter=4/4\nVn: B5/1\nPf.R: F5/1\nPf.L: F3/1\n",
    )
    .map(|e| e.score)
    .unwrap();
    assert_eq!(
        printed(&out),
        THREE
            .replace("Vn: G5/1", "Vn: B5/1")
            .replace("Pf.R: D5/1", "Pf.R: F5/1")
            .replace("Pf.L: D3/1", "Pf.L: F3/1")
    );
}

#[test]
fn replacing_one_staff_keeps_the_others() {
    let s = score(THREE);
    let out = edit::replace(
        &s,
        &bars(2..=3),
        &parts(&s, &["Vn"]),
        "bar 2 key=C meter=4/4\nVn: B5/2 C6\n\nbar 3\nVn: D6/1\n",
    )
    .map(|e| e.score)
    .unwrap();
    assert_eq!(
        printed(&out),
        THREE
            .replace("Vn: G5/1", "Vn: B5/2 C6")
            .replace("Vn: A5/1", "Vn: D6/1")
    );
}

const VOICES: &str = "bar 1 key=C meter=4/4\nVn: C5/1\nPf.R v1: D5/1\nPf.R v2: B4/1\nPf.L: C3/1\n";

#[test]
fn a_voice_or_its_whole_staff() {
    let s = score(VOICES);
    let one = edit::replace(
        &s,
        &bars(1..=1),
        &parts(&s, &["Pf.R v2"]),
        "bar 1 key=C meter=4/4\nPf.R v2: A4/1\n",
    )
    .map(|e| e.score)
    .unwrap();
    assert_eq!(printed(&one), VOICES.replace("B4/1", "A4/1"));
    let staff = edit::replace(
        &s,
        &bars(1..=1),
        &parts(&s, &["Pf.R"]),
        "bar 1 key=C meter=4/4\nPf.R: E5/1\n",
    )
    .map(|e| e.score)
    .unwrap();
    assert_eq!(
        printed(&staff),
        "bar 1 key=C meter=4/4\nVn: C5/1\nPf.R: E5/1\nPf.L: C3/1\n",
        "a voice the content leaves out is removed from the staff"
    );
}

#[test]
fn content_outside_the_target_is_refused() {
    let s = score(THREE);
    let e = edit::replace(
        &s,
        &bars(2..=2),
        &parts(&s, &["Vn"]),
        "bar 2 key=C meter=4/4\nVn: B5/1\nPf.R: F5/1\n",
    )
    .map(|e| e.score)
    .unwrap_err();
    assert!(
        messages(&e).contains("Pf.R v1, outside the target"),
        "{e:?}"
    );
    let e = edit::replace(
        &s,
        &bars(2..=2),
        &parts(&s, &["Vn"]),
        "bar 2 key=C meter=3/4\nVn: B5/2.\n",
    )
    .map(|e| e.score)
    .unwrap_err();
    assert!(messages(&e).contains("keeps the bar's key, meter"), "{e:?}");
    let e = edit::replace(
        &s,
        &bars(2..=2),
        &[],
        "bar 3 key=C meter=4/4\nVn: B5/1\n\nbar 4\nVn: C6/1\n",
    )
    .map(|e| e.score)
    .unwrap_err();
    assert!(
        messages(&e).contains("the content has 2 bars; the target has 1"),
        "{e:?}"
    );
    assert!(edit::parts(&s, &["Vc"]).is_err());
}

#[test]
fn errors_point_into_the_content() {
    let s = score(THREE);
    let e = edit::replace(
        &s,
        &bars(2..=2),
        &[],
        "bar 2 key=C meter=4/4\nVn: B5/1 Q9\n",
    )
    .map(|e| e.score)
    .unwrap_err();
    assert_eq!((e[0].line, e[0].bar), (Some(2), Some(2)), "{e:?}");
    assert_eq!(e[0].token, "Q9");
    assert!(e[0].column.is_some());
}

const CRESC: &str = "bar 1 key=C meter=4/4\nVn: C5/4 cresc( D5 E5 F5\n\nbar 2\nVn: G5/1\n\nbar 3\nVn: A5/1 cresc)\n";

fn vn(bars: &str) -> Score {
    let text = format!("breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\n{bars}");
    parse(&text).unwrap_or_else(|e| panic!("{e:?}\n{text}"))
}

fn vn_printed(score: &Score) -> String {
    print(score)
        .unwrap()
        .split_once("clef=treble\n\n")
        .unwrap()
        .1
        .to_owned()
}

fn write_bar_2(base: &str, line: &str) -> Result<Score, Vec<EditError>> {
    edit::replace(
        &vn(base),
        &bars(2..=2),
        &[],
        &format!("bar 2 key=C meter=4/4\nVn: {line}\n"),
    )
    .map(|e| e.score)
}

#[test]
fn a_span_left_out_ends_at_the_edge() {
    let out = write_bar_2(CRESC, "B5/1").unwrap();
    assert_eq!(
        vn_printed(&out),
        "bar 1 key=C meter=4/4\nVn: C5/4 cresc( D5 E5 F5 cresc)\n\nbar 2\nVn: B5/1\n\nbar 3\nVn: A5/1\n"
    );
}

#[test]
fn a_span_continued_through_is_kept() {
    let out = write_bar_2(CRESC, "...cresc( B5/1").unwrap();
    assert_eq!(vn_printed(&out), CRESC.replace("G5/1", "B5/1"));
}

#[test]
fn a_span_continued_and_closed_ends_in_the_content() {
    let out = write_bar_2(CRESC, "...cresc( B5/2 cresc) C6").unwrap();
    assert_eq!(
        vn_printed(&out),
        "bar 1 key=C meter=4/4\nVn: C5/4 cresc( D5 E5 F5\n\nbar 2\nVn: B5/2 cresc) C6\n\nbar 3\nVn: A5/1\n"
    );
}

#[test]
fn a_span_left_open_joins_the_one_crossing_out() {
    let out = write_bar_2(CRESC, "B5/2 cresc( C6").unwrap();
    assert_eq!(
        vn_printed(&out),
        "bar 1 key=C meter=4/4\nVn: C5/4 cresc( D5 E5 F5 cresc)\n\nbar 2\nVn: B5/2 cresc( C6\n\nbar 3\nVn: A5/1 cresc)\n"
    );
}

#[test]
fn unmatched_spans_are_refused() {
    let e = write_bar_2(CRESC, "...dim( B5/1").unwrap_err();
    assert!(messages(&e).contains("does not cross into"), "{e:?}");
    let plain = "bar 1 key=C meter=4/4\nVn: C5/1\n\nbar 2\nVn: D5/1\n\nbar 3\nVn: A5/1\n";
    let e = write_bar_2(plain, "B5/2 cresc( C6").unwrap_err();
    assert!(messages(&e).contains("none closes after"), "{e:?}");
}

const TIED: &str = "bar 1 key=C meter=4/4\nVn: C5/2 D5~\n\nbar 2\nVn: D5/1\n\nbar 3\nVn: A5/1\n";

#[test]
fn ties_into_the_written_bars() {
    let cut = write_bar_2(TIED, "E5/1").unwrap();
    assert_eq!(
        vn_printed(&cut),
        "bar 1 key=C meter=4/4\nVn: C5/2 D5\n\nbar 2\nVn: E5/1\n\nbar 3\nVn: A5/1\n",
        "a tie into a note the content does not tie is dropped"
    );
    let kept = write_bar_2(TIED, "~D5/2 E5").unwrap();
    assert_eq!(vn_printed(&kept), TIED.replace("Vn: D5/1", "Vn: D5/2 E5"));
    let wrong = write_bar_2(TIED, "~E5/1").unwrap_err();
    assert_eq!(wrong[0].bar, Some(1), "{wrong:?}");
    let nothing = write_bar_2(&TIED.replace("D5~", "D5"), "~D5/1").unwrap_err();
    assert!(
        messages(&nothing).contains("no tie crosses into it"),
        "{nothing:?}"
    );
}

#[test]
fn ties_out_of_the_written_bars() {
    let ok = write_bar_2(TIED, "D5/2 A5~").unwrap();
    assert!(vn_printed(&ok).contains("Vn: D5/2 A5~"));
    let e = write_bar_2(TIED, "D5/2 G5~").unwrap_err();
    assert_eq!(e[0].bar, Some(2), "{e:?}");
}

#[test]
fn inserting_renumbers_what_follows() {
    let s = score(THREE);
    let content = "bar 2 key=C meter=4/4\nVn: B5/1\nPf.R: B4/1\nPf.L: B2/1\n";
    let out = edit::insert(&s, 1, 1, content).map(|e| e.score).unwrap();
    let numbers: Vec<u32> = out.bars().iter().map(|b| b.number).collect();
    assert_eq!(numbers, [1, 2, 3, 4]);
    assert!(printed(&out).contains("bar 2\nVn: B5/1\n"));
    assert!(printed(&out).contains("bar 3\nVn: G5/1\n"));
    let first = edit::insert(
        &s,
        1,
        0,
        "bar 1 key=C meter=4/4\nVn: B5/1\nPf.R: B4/1\nPf.L: B2/1\n",
    )
    .map(|e| e.score)
    .unwrap();
    assert!(printed(&first).starts_with("bar 1 key=C meter=4/4\nVn: B5/1\n"));
    assert_eq!(first.bars().len(), 4);
    let last = edit::insert(&s, 1, 3, &content.replace("bar 2", "bar 4"))
        .map(|e| e.score)
        .unwrap();
    assert!(printed(&last).ends_with("bar 4\nVn: B5/1\nPf.R: B4/1\nPf.L: B2/1\n"));
    let renumbered = edit::insert(&s, 1, 1, &content.replace("bar 2", "bar 5"))
        .map(|e| e.score)
        .unwrap();
    assert!(printed(&renumbered).contains("bar 2\nVn: B5/1\n"));
}

#[test]
fn inserting_between_tied_notes_cuts_the_tie() {
    let out = edit::insert(&vn(TIED), 1, 1, "bar 2 key=C meter=4/4\nVn: B5/1\n")
        .map(|e| e.score)
        .unwrap();
    assert!(
        vn_printed(&out).contains("Vn: C5/2 D5\n"),
        "{}",
        vn_printed(&out)
    );
}

#[test]
fn deleting_renumbers_and_keeps_a_key_change() {
    let text = THREE.replace("\nbar 2\n", "\nbar 2 key=G\n");
    let s = score(&text);
    let out = edit::delete(&s, &bars(2..=2)).map(|e| e.score).unwrap();
    assert_eq!(
        printed(&out),
        "bar 1 key=C meter=4/4\nVn: C5/4 D5 E5 F5\nPf.R: C5/1\nPf.L: C3/1\n\nbar 2 key=G\nVn: A5/1\nPf.R: E5/1\nPf.L: E3/1\n"
    );
    let e = edit::delete(&s, &bars(1..=3)).map(|e| e.score).unwrap_err();
    assert!(messages(&e).contains("at least one bar"), "{e:?}");
}

#[test]
fn deleting_a_spans_end_ends_it_before() {
    let out = edit::delete(&vn(CRESC), &bars(3..=3))
        .map(|e| e.score)
        .unwrap();
    assert_eq!(
        vn_printed(&out),
        "bar 1 key=C meter=4/4\nVn: C5/4 cresc( D5 E5 F5\n\nbar 2\nVn: G5/1 cresc)\n"
    );
}

/// A generated full score and a range of its bars.
fn generated(plan: common::generate::Plan, a: usize, n: usize) -> (Score, u32, u32) {
    let mut plan = plan;
    plan.header = true;
    let score = realize(&plan).score;
    let numbers: Vec<u32> = score.bars().iter().map(|b| b.number).collect();
    let first = numbers[a % numbers.len()];
    let last = numbers[(a % numbers.len() + n).min(numbers.len() - 1)];
    (score, first, last)
}

/// A refusal because the edit would break the score's repeats, endings or
/// jumps, which a random delete or insert may do.
fn breaks_the_form(errors: &[EditError]) -> bool {
    errors.iter().all(|e| {
        e.bar.is_some()
            && ["ending", "repeat", "jump", "fine", "coda", "segno"]
                .iter()
                .any(|w| e.message.contains(w))
    })
}

fn consecutive(score: &Score) -> bool {
    score
        .bars()
        .windows(2)
        .all(|w| w[1].number == w[0].number + 1)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// What a read returns, written back unchanged, leaves the score as it was.
    #[test]
    fn writing_back_a_read_changes_nothing(plan in plan(), a in 0usize..4, n in 0usize..4) {
        let (score, first, last) = generated(plan, a, n);
        let read = breve::print_bars(&score, first..=last).unwrap();
        let out = edit::replace(&score, &bars(first..=last), &[], &read).map(|e| e.score)
            .map_err(|e| TestCaseError::fail(format!("{}\n{read}", messages(&e))))?;
        prop_assert_eq!(print(&out).unwrap(), print(&score).unwrap(), "{}", read);
    }

    #[test]
    fn writing_back_one_staff_changes_nothing(
        plan in plan(), a in 0usize..4, n in 0usize..4, s in 0usize..6,
    ) {
        let (score, first, last) = generated(plan, a, n);
        let staff = StaffId::from_index(s % score.staves().len());
        let read = breve::print_staves(&score, 1, first..=last, &[staff]).unwrap();
        let out = edit::replace(&score, &bars(first..=last), &[Part::Staff(staff)], &read).map(|e| e.score)
            .map_err(|e| TestCaseError::fail(format!("{}\n{read}", messages(&e))))?;
        prop_assert_eq!(print(&out).unwrap(), print(&score).unwrap(), "{}", read);
    }

    #[test]
    fn deleting_keeps_the_bars_numbered(plan in plan(), a in 0usize..4, n in 0usize..4) {
        let (score, first, last) = generated(plan, a, n);
        let gone = score.bars().iter().filter(|b| (first..=last).contains(&b.number)).count();
        match edit::delete(&score, &bars(first..=last)).map(|e| e.score) {
            Ok(out) => {
                prop_assert_eq!(out.bars().len(), score.bars().len() - gone);
                prop_assert!(consecutive(&out));
                prop_assert_eq!(out.bars()[0].number, score.bars()[0].number.min(first));
            }
            Err(e) => prop_assert!(gone == score.bars().len() || breaks_the_form(&e), "{}", messages(&e)),
        }
    }

    #[test]
    fn inserting_a_bar_of_rests_renumbers_what_follows(plan in plan(), a in 0usize..4) {
        let (score, after, _) = generated(plan, a, 0);
        let index = score.bars().iter().position(|b| b.number == after).unwrap();
        let bar = &score.bars()[index];
        let mut content = format!("bar {} key={} meter={}\n", after + 1, bar.key, bar.meter);
        for i in 0..score.staves().len() {
            content.push_str(&format!("{}: R\n", score.staff_label(StaffId::from_index(i))));
        }
        let out = match edit::insert(&score, 1, after, &content).map(|e| e.score) {
            Ok(out) => out,
            Err(e) if breaks_the_form(&e) => return Ok(()),
            Err(e) => return Err(TestCaseError::fail(format!("{}\n{content}", messages(&e)))),
        };
        prop_assert_eq!(out.bars().len(), score.bars().len() + 1);
        prop_assert!(consecutive(&out));
        prop_assert_eq!(out.bars()[index + 1].number, after + 1);
    }
}

#[test]
fn an_edit_says_where_each_bar_came_from() {
    let s = score(THREE);
    let row = "bar 2 key=C meter=4/4\nVn: B5/1\nPf.R: B4/1\nPf.L: B2/1\n";
    let inserted = edit::insert(&s, 1, 1, row).unwrap();
    assert_eq!(inserted.origin, [Some(0), None, Some(1), Some(2)]);
    let deleted = edit::delete(&s, &bars(2..=2)).unwrap();
    assert_eq!(deleted.origin, [Some(0), Some(2)]);
    let replaced = edit::replace(&s, &bars(2..=2), &[], row).unwrap();
    assert_eq!(replaced.origin, [Some(0), Some(1), Some(2)]);
}

/// The header is written on its own, every bar kept.
#[test]
fn a_header_is_replaced_and_the_bars_kept() {
    let s = score(THREE);
    let new = "breve 0.4\ntitle \"Sonata\"\n\ninstrument Vn name=\"Violino\" clef=treble\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\ninstrument Vc name=\"Cello\" clef=bass";
    let edited = edit::header(&s, new).unwrap_or_else(|e| panic!("{}", messages(&e)));
    let text = print(&edited.score).unwrap();
    assert!(text.starts_with("breve 0.4\ntitle \"Sonata\"\n"), "{text}");
    assert!(text.contains("name=\"Violino\""), "{text}");
    assert!(text.ends_with(THREE), "{text}");
    assert_eq!(edited.origin, [Some(0), Some(1), Some(2)]);
}

#[test]
fn a_header_must_keep_the_instruments_the_bars_use() {
    let s = score(THREE);
    let dropped =
        edit::header(&s, "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble").unwrap_err();
    assert!(messages(&dropped).contains("Pf"), "{}", messages(&dropped));
    let renamed = edit::header(
        &s,
        "breve 0.4\n\ninstrument Vl name=\"Violin\" clef=treble\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass",
    )
    .unwrap_err();
    assert!(!renamed.is_empty());
    let bars = edit::header(&s, "breve 0.4\n\nbar 1 key=C meter=4/4").unwrap_err();
    assert!(messages(&bars).contains("no bars"), "{}", messages(&bars));
    let unread = edit::header(&s, "breve 0.4\n\ninstrument vn clef=treble").unwrap_err();
    assert!(unread[0].line.is_some(), "{}", messages(&unread));
}

/// Story 097: several edits as one, each naming bars as they were before it.
#[test]
fn a_batch_names_bars_as_they_were_before_it() {
    let s = score(THREE);
    let steps = [
        edit::Step::Delete { range: bars(1..=1) },
        edit::Step::Replace {
            range: bars(3..=3),
            parts: vec!["Vn".into()],
            content: "bar 3 key=C meter=4/4\nVn: B5/1\n".into(),
        },
        edit::Step::Insert {
            movement: 1,
            after: 2,
            content: "bar 3 key=C meter=4/4\nVn: F5/1\nPf.R: F5/1\nPf.L: F3/1\n".into(),
        },
    ];
    let out = edit::batch(&s, &steps).unwrap();
    // Bar 3 of the score is bar 2 after the delete; the insert goes after the
    // score's bar 2, now bar 1.
    assert_eq!(
        printed(&out.score),
        "bar 1 key=C meter=4/4\nVn: G5/1\nPf.R: D5/1\nPf.L: D3/1\n\nbar 2\nVn: F5/1\nPf.R: F5/1\nPf.L: F3/1\n\nbar 3\nVn: B5/1\nPf.R: E5/1\nPf.L: E3/1\n"
    );
    assert_eq!(out.origin, [Some(1), None, Some(2)]);
}

#[test]
fn a_batch_is_all_or_none() {
    let s = score(THREE);
    let gone = [
        edit::Step::Delete { range: bars(2..=2) },
        edit::Step::Delete { range: bars(2..=3) },
    ];
    let e = edit::batch(&s, &gone).unwrap_err();
    assert_eq!(e.step, 1);
    assert!(messages(&e.errors).contains("bar 2 was removed by an earlier step"));
    let bad = [
        edit::Step::Delete { range: bars(1..=1) },
        edit::Step::Replace {
            range: bars(2..=2),
            parts: vec![],
            content: "bar 2 key=C meter=4/4\nVn: B5/2\n".into(),
        },
    ];
    let e = edit::batch(&s, &bad).unwrap_err();
    assert_eq!(e.step, 1);
    assert!(!e.errors.is_empty());
}

#[test]
fn a_header_step_first_lets_later_steps_use_its_instrument() {
    let s = score(THREE);
    let steps = [
        edit::Step::Header {
            content: format!("{HEAD}instrument Vc name=\"Cello\" clef=bass\n"),
        },
        edit::Step::Replace {
            range: bars(2..=2),
            parts: vec!["Vc".into()],
            content: "bar 2 key=C meter=4/4\nVc: C3/1\n".into(),
        },
    ];
    let out = edit::batch(&s, &steps).unwrap();
    assert!(print(&out.score).unwrap().contains("Vc: C3/1"));
}

#[test]
fn the_header_prints_alone() {
    let s = score(THREE);
    assert_eq!(
        breve::print_header(&s).unwrap(),
        HEAD.trim_end().to_owned() + "\n"
    );
    let fragment = parse("bar 1 key=C meter=4/4\nVn: C5/1\n").unwrap();
    assert_eq!(breve::print_header(&fragment).unwrap(), "");
}

#[test]
fn content_numbered_for_other_bars_is_renumbered() {
    let s = score(THREE);
    let content = |n: u32| format!("bar {n} key=C meter=4/4\nVn: B5/1\nPf.R: F5/1\nPf.L: F3/1\n");
    let replaced = edit::replace(&s, &bars(2..=2), &[], &content(9)).unwrap();
    assert!(printed(&replaced.score).contains("bar 2\nVn: B5/1\n"));
    let inserted = edit::insert(&s, 1, 1, &content(7)).unwrap();
    assert!(printed(&inserted.score).contains("bar 2\nVn: B5/1\n"));
    assert!(printed(&inserted.score).contains("bar 3\nVn: G5/1\n"));
}

#[test]
fn a_tremolo_kept_outside_the_target_stays_a_tremolo() {
    let text = "bar 1 key=C meter=4/4\nVn: trem16{G4/2 B4} C5\n\nbar 2\nVn: D5/1\n";
    let s = score(text);
    let out = edit::replace(&s, &bars(2..=2), &[], "bar 2 key=C meter=4/4\nVn: E5/1\n")
        .map(|e| e.score)
        .unwrap();
    assert_eq!(printed(&out), text.replace("D5/1", "E5/1"));
}
