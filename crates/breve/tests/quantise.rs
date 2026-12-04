mod common;

use breve::model::{BarRange, Score};
use breve::quantise::{Grid, Quantised, quantise};
use breve::transpose::Selection;
use breve::{edit, parse, print};
use common::generate::{plan, realize};
use proptest::prelude::*;

const HEAD: &str = "breve 0.3\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\n\n";

fn score(bars: &str) -> Score {
    let text = format!("{HEAD}{bars}");
    parse(&text).unwrap_or_else(|e| panic!("{e:?}\n{text}"))
}

fn printed(score: &Score) -> String {
    print(score).unwrap().strip_prefix(HEAD).unwrap().to_owned()
}

fn canonical(bars: &str) -> String {
    printed(&score(bars))
}

fn grid(s: &str) -> Grid {
    s.parse().unwrap()
}

fn q(bars: &str, g: &str) -> Quantised {
    let s = score(bars);
    quantise(&s, grid(g), false, &Selection::all()).unwrap_or_else(|e| {
        panic!(
            "{}",
            e.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    })
}

fn dropped(out: &Quantised) -> Vec<String> {
    out.dropped.iter().map(ToString::to_string).collect()
}

#[test]
fn onsets_snap_and_notes_run_to_the_next() {
    let out = q(
        "bar 1 key=C meter=4/4\nVn: C5/8. D5/16 E5/4 F5/16 G5/8. A5/4\nVc: C3/1\n",
        "1/8",
    );
    assert_eq!(
        printed(&out.score),
        canonical("bar 1 key=C meter=4/4\nVn: C5/4 D5 F5/8 G5 A5/4\nVc: C3/1\n")
    );
    assert_eq!(
        dropped(&out),
        vec!["bar 1, Vn: E5 dropped, on the onset of D5"]
    );
}

#[test]
fn halves_snap_later() {
    let out = q(
        "bar 1 key=C meter=4/4\nVn: r/16 C5/16 D5/8 r/4 r/2\nVc: C3/1\n",
        "1/8",
    );
    assert_eq!(
        printed(&out.score),
        canonical("bar 1 key=C meter=4/4\nVn: r/8 C5/8 r/4 r/2\nVc: C3/1\n")
    );
    assert_eq!(
        dropped(&out),
        vec!["bar 1, Vn: D5 dropped, on the onset of C5"]
    );
}

#[test]
fn notes_that_meet_keep_the_first_and_take_its_markings() {
    let out = q(
        "bar 1 key=C meter=4/4\nVn: C5/16 D5/16!stacc <f> E5/8 F5/2.\nVn lyrics: a b c d\nVc: C3/1\n",
        "1/4",
    );
    assert_eq!(
        printed(&out.score),
        canonical("bar 1 key=C meter=4/4\nVn: C5/4!stacc <f> E5~ E5/2\nVn lyrics: a c\nVc: C3/1\n")
    );
    assert_eq!(
        dropped(&out),
        vec![
            "bar 1, Vn: D5 dropped, on the onset of C5",
            "bar 1, Vn: its syllable \"b\" dropped",
            "bar 1, Vn: F5 dropped, on the onset of E5",
            "bar 1, Vn: its syllable \"d\" dropped",
        ]
    );
}

#[test]
fn ties_are_one_note_and_are_tied_again_where_needed() {
    let out = q(
        "bar 1 key=C meter=4/4\nVn: C5/4~ C5/8~ C5/8~ C5/2~\nVc: C3/1\n\nbar 2\nVn: C5/16 D5/4.. r/2\nVc: C3/1\n",
        "1/4",
    );
    assert_eq!(
        printed(&out.score),
        canonical("bar 1 key=C meter=4/4\nVn: C5/1\nVc: C3/1\n\nbar 2\nVn: D5/2 r\nVc: C3/1\n")
    );
}

#[test]
fn rests_shorter_than_the_grid_disappear() {
    let out = q(
        "bar 1 key=C meter=4/4\nVn: C5/4 r/16 D5/8. E5/2\nVc: C3/1\n",
        "1/4",
    );
    assert_eq!(
        printed(&out.score),
        canonical("bar 1 key=C meter=4/4\nVn: C5/4 D5 E5/2\nVc: C3/1\n")
    );
}

#[test]
fn quantising_at_a_grid_the_score_already_keeps_changes_nothing() {
    let bars = "bar 1 key=C meter=4/4\ntempo: @1 tempo=96\nVn: <mf> (C5/8 D5) E5/4~ E5/8 r/8 cresc( F5/8 G5 cresc)\nVn lyrics: la la la la la\nVc: {/D3/16} C3/2 G2\n\nbar 2\nVn: R\nVc: C3/1!ferm\n";
    let out = q(bars, "1/8");
    assert_eq!(printed(&out.score), canonical(bars));
    assert!(out.dropped.is_empty());
}

#[test]
fn a_pickup_snaps_on_its_beats() {
    let out = q(
        "bar 0 key=C meter=3/4 len=1/4\nVn: r/16 C5/8.\nVc: R\n\nbar 1\nVn: D5/2.\nVc: C3/2.\n",
        "1/4",
    );
    assert_eq!(
        printed(&out.score),
        canonical(
            "bar 0 key=C meter=3/4 len=1/4\nVn: C5/4\nVc: R\n\nbar 1\nVn: D5/2.\nVc: C3/2.\n"
        )
    );
}

#[test]
fn tuplets_become_plain_or_stay_with_triplets() {
    let bars = "bar 1 key=C meter=2/4\nVn: 3{C5/8 D5 E5} F5/4\nVc: C3/2\n";
    let plain = q(bars, "1/8");
    assert_eq!(
        printed(&plain.score),
        canonical("bar 1 key=C meter=2/4\nVn: C5/8 D5 F5/4\nVc: C3/2\n")
    );
    let s = score(bars);
    let kept = quantise(&s, grid("1/8"), true, &Selection::all()).unwrap();
    assert_eq!(printed(&kept.score), canonical(bars));
}

#[test]
fn a_triplet_grid_writes_triplet_beats() {
    let out = q(
        "bar 1 key=C meter=2/4\nVn: C5/16 D5/16 E5/8 F5/4\nVc: C3/2\n",
        "1/12",
    );
    assert_eq!(
        printed(&out.score),
        canonical("bar 1 key=C meter=2/4\nVn: 3{C5/8 D5 E5} F5/4\nVc: C3/2\n")
    );
}

#[test]
fn a_triplet_grid_in_a_compound_meter_is_refused() {
    let s = score("bar 1 key=C meter=6/8\nVn: C5/4. D5\nVc: C3/2.\n");
    let errors = quantise(&s, grid("1/12"), false, &Selection::all()).unwrap_err();
    assert_eq!(
        errors[0].to_string(),
        "bar 1: a triplet grid does not fit 6/8, whose beat is already in threes"
    );
}

#[test]
fn tremolo_pairs_stay_where_they_are() {
    let bars = "bar 1 key=C meter=4/4\nVn: C5/16 D5/8. trem16{E5/4 G5} F5/2\nVc: C3/1\n";
    let out = q(bars, "1/4");
    assert_eq!(
        printed(&out.score),
        canonical("bar 1 key=C meter=4/4\nVn: C5/4 trem16{E5/4 G5} F5/2\nVc: C3/1\n")
    );
}

#[test]
fn beat_lines_snap() {
    let out = q(
        "bar 1 key=C meter=4/4\nchords: @1 C @1.5 F @3 G\nVn: C5/1\nVc: C3/1\n",
        "1/2",
    );
    assert_eq!(
        printed(&out.score),
        canonical("bar 1 key=C meter=4/4\nchords: @1 C @3 G\nVn: C5/1\nVc: C3/1\n")
    );
    assert_eq!(
        dropped(&out),
        vec!["bar 1: chord F dropped, on the beat of another"]
    );
}

#[test]
fn bars_and_parts_choose_what_snaps() {
    let bars = "bar 1 key=C meter=4/4\nVn: C5/8. D5/16 E5/2.\nVc: C3/8. D3/16 E3/2.\n\nbar 2\nVn: C5/8. D5/16 E5/2.\nVc: C3/8. D3/16 E3/2.\n";
    let s = score(bars);
    let within = Selection {
        bars: Some(BarRange {
            movement: 1,
            bars: 2..=2,
        }),
        parts: edit::parts(&s, &["Vc"]).unwrap(),
    };
    let out = quantise(&s, grid("1/4"), false, &within).unwrap();
    assert_eq!(
        printed(&out.score),
        canonical(&format!(
            "{}Vc: C3/4 D3~ D3/2\n",
            bars.strip_suffix("Vc: C3/8. D3/16 E3/2.\n").unwrap()
        ))
    );
}

#[test]
fn a_slur_over_notes_that_meet_is_dropped() {
    let out = q(
        "bar 1 key=C meter=4/4\nVn: (C5/16 D5) E5/8 F5/2.\nVc: C3/1\n",
        "1/4",
    );
    assert!(
        dropped(&out).contains(&"bar 1, Vn: slur dropped, its notes merged into one".to_owned()),
        "{:?}",
        dropped(&out)
    );
}

#[test]
fn grids_read() {
    for ok in ["1/1", "1/8", "1/64", "1/12", "1/48"] {
        assert!(ok.parse::<Grid>().is_ok(), "{ok}");
    }
    for bad in ["1/3", "1/128", "1/10", "3/8", "8", ""] {
        assert!(bad.parse::<Grid>().is_err(), "{bad}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// A quantised score prints as Breve that reads back as the same score.
    #[test]
    fn a_quantised_score_prints_and_reads_back(plan in plan(), n in 0usize..6) {
        let score = realize(&plan).score;
        let g = grid(["1/4", "1/8", "1/16", "1/2", "1/12", "1/24"][n]);
        let out = match quantise(&score, g, false, &Selection::all()) {
            Ok(out) => out,
            Err(e) => {
                let text = e.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n");
                prop_assume!(text.contains("triplet grid does not fit"), "{}", text);
                return Ok(());
            }
        };
        let text = print(&out.score).unwrap();
        let read = parse(&text).map_err(|e| TestCaseError::fail(format!("{e:?}\n{text}")))?;
        prop_assert_eq!(print(&read).unwrap(), text);
    }

    /// A selection that matches no voice copies the score as it is.
    #[test]
    fn quantising_nothing_changes_nothing(plan in plan()) {
        let score = realize(&plan).score;
        let within = Selection {
            bars: None,
            parts: vec![breve::edit::Part::Voice(breve::model::StaffId::from_index(0), 9)],
        };
        let out = quantise(&score, grid("1/4"), false, &within).unwrap();
        prop_assert_eq!(print(&out.score).unwrap(), print(&score).unwrap());
        prop_assert!(out.dropped.is_empty());
    }

    /// Some bars, with tuplets kept where they fit, quantise to Breve that
    /// reads back, and the bars outside are untouched.
    #[test]
    fn some_bars_with_triplets_print_and_read_back(plan in plan(), n in 0usize..3, a in 0usize..4, k in 0usize..3) {
        let score = realize(&plan).score;
        let numbers: Vec<u32> = score.bars().iter().map(|b| b.number).collect();
        let first = numbers[a.min(numbers.len() - 1)];
        let last = numbers[(a + k).min(numbers.len() - 1)].max(first);
        let within = Selection {
            bars: Some(BarRange { movement: 1, bars: first..=last }),
            parts: Vec::new(),
        };
        let g = grid(["1/4", "1/8", "1/16"][n]);
        let out = match quantise(&score, g, true, &within) {
            Ok(out) => out,
            Err(e) => {
                let text = e.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n");
                prop_assume!(text.contains("no bar numbered") || text.contains("no movement"), "{}", text);
                return Ok(());
            }
        };
        let text = print(&out.score).unwrap();
        let read = parse(&text).map_err(|e| TestCaseError::fail(format!("{e:?}\n{text}")))?;
        prop_assert_eq!(print(&read).unwrap(), text.clone());
        // Notes and rests outside the range are untouched; ties into the bar
        // after it, and dynamics in force, can go with notes dropped inside.
        let kinds = |sc: &Score, b: usize| -> Vec<Vec<breve::model::EventKind>> {
            sc.bars()[b].voices.iter()
                .map(|v| v.events().iter().map(|id| sc.event(*id).kind.clone()).collect())
                .collect()
        };
        for (i, bar) in score.bars().iter().enumerate() {
            if bar.number < first || bar.number > last {
                prop_assert_eq!(kinds(&score, i), kinds(&out.score, i), "bar index {}", i);
            }
        }
    }
}
