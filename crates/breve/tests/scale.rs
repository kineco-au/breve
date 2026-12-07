mod common;

use breve::model::{BarRange, Score};
use breve::scale::{Factor, ScaleError, ScaleOptions, Scaled, scale};
use breve::transpose::Selection;
use breve::{edit, parse, print};
use common::generate::{plan, realize};
use proptest::prelude::*;

const HEAD: &str = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\n\n";

fn score(bars: &str) -> Score {
    let text = format!("{HEAD}{bars}");
    parse(&text).unwrap_or_else(|e| panic!("{e:?}\n{text}"))
}

fn printed(score: &Score) -> String {
    print(score).unwrap().strip_prefix(HEAD).unwrap().to_owned()
}

fn factor(s: &str) -> Factor {
    s.parse().unwrap()
}

fn messages(e: &[ScaleError]) -> String {
    e.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

fn scaled_with(bars: &str, by: &str, within: &Selection, opts: &ScaleOptions) -> Scaled {
    let s = score(bars);
    scale(&s, factor(by), within, opts).unwrap_or_else(|e| panic!("{}", messages(&e)))
}

fn scaled(bars: &str, by: &str) -> String {
    printed(&scaled_with(bars, by, &Selection::all(), &ScaleOptions::default()).score)
}

fn refused(bars: &str, by: &str, within: &Selection, opts: &ScaleOptions) -> String {
    let s = score(bars);
    match scale(&s, factor(by), within, opts) {
        Ok(out) => panic!("not refused:\n{}", printed(&out.score)),
        Err(e) => messages(&e),
    }
}

fn parts(s: &Score, labels: &[&str]) -> Vec<edit::Part> {
    edit::parts(s, labels).unwrap()
}

#[test]
fn values_scale_where_they_stand() {
    let bars = "bar 1 key=C meter=4/4\nVn: (C5/4. D5/8) 3{E5/8 F5 G5} A5/4\nVc: C3/1\n";
    assert_eq!(
        scaled(bars, "1/2"),
        "bar 1 key=C meter=4/8\nVn: (C5/8. D5/16) 3{E5 F5 G5} A5/8\nVc: C3/2\n"
    );
    assert_eq!(
        scaled(bars, "2"),
        "bar 1 key=C meter=4/2\nVn: (C5/2. D5/4) 3{E5 F5 G5} A5/2\nVc: C3/1.~ C3/2\n"
    );
}

#[test]
fn halving_then_doubling_gives_back_the_text() {
    let bars = "bar 1 key=C meter=3/4\nVn: <p> C5/8.. D5/32 E5/4~ E5/16 F5/16 G5/8\nVn lyrics: la la la la la\nVc: C3/2.\n\nbar 2\nVn: {/A5/16} B5/2.!ferm\nVc: R\n";
    let half =
        printed(&scaled_with(bars, "1/2", &Selection::all(), &ScaleOptions::default()).score);
    let back = printed(&scaled_with(&half, "2", &Selection::all(), &ScaleOptions::default()).score);
    assert_eq!(back, printed(&score(bars)));
}

#[test]
fn three_halves_gives_compound_meters_and_ties_what_one_value_does_not_write() {
    let bars = "bar 1 key=C meter=2/4\nVn: C5/4. D5/8\nVc: C3/2\n";
    assert_eq!(
        scaled(bars, "3/2"),
        "bar 1 key=C meter=6/8\nVn: C5/4.~ C5/8. D5\nVc: C3/2.\n"
    );
}

#[test]
fn triplets_scaled_to_plain_values_lose_their_bracket() {
    let bars = "bar 1 key=C meter=2/4\nVn: 3{C5/8 D5 E5} 3{F5 G5 A5}\nVc: C3/2\n";
    assert_eq!(
        scaled(bars, "3/2"),
        "bar 1 key=C meter=6/8\nVn: C5/8 D5 E5 F5 G5 A5\nVc: C3/2.\n"
    );
    let five = "bar 1 key=C meter=2/4\nVn: 5{C5/16 D5 E5 F5 G5} r/4\nVc: C3/2\n";
    assert_eq!(
        scaled(five, "3/2"),
        "bar 1 key=C meter=6/8\nVn: 5{C5/16. D5 E5 F5 G5} r/4.\nVc: C3/2.\n"
    );
}

#[test]
fn what_no_value_writes_is_refused() {
    let short = "bar 1 key=C meter=1/16\nVn: C5/32 D5/64 E5/128 F5\nVc: R\n";
    let e = refused(short, "1/2", &Selection::all(), &ScaleOptions::default());
    assert!(e.starts_with("bar 1, Vn: E5/128 scaled by 1/2"), "{e}");
    let grace = "bar 1 key=C meter=4/4\nVn: {C5/32} D5/1\nVc: C3/1\n";
    let e = refused(grace, "1/8", &Selection::all(), &ScaleOptions::default());
    assert!(e.contains("the grace note C5"), "{e}");
}

#[test]
fn beat_lines_keep_their_place_and_tempo_scales_when_asked() {
    let bars = "bar 1 key=C meter=4/4\ntempo: @1 tempo=61 @3 \"rit.\"\nVn: C5/2 D5\nVn dyn: @3 <f>\nVc: C3/1\n";
    let plain = scaled(bars, "3/2");
    assert!(plain.contains("tempo: @1 tempo=61 @7 \"rit.\""), "{plain}");
    assert!(plain.contains("Vn dyn: @7 <f>"), "{plain}");
    let out = scaled_with(
        bars,
        "3/2",
        &Selection::all(),
        &ScaleOptions {
            meter: None,
            tempo: true,
        },
    );
    assert!(
        printed(&out.score).contains("tempo=92"),
        "{}",
        printed(&out.score)
    );
    assert_eq!(out.notes, ["bar 1: tempo=61 scaled is 183/2, written 92"]);
}

#[test]
fn a_pickup_and_its_length_scale() {
    let bars = "bar 0 key=C meter=4/4 len=1/4\nVn: G4/4\nVc: r/4\n\nbar 1\nVn: C5/1\nVc: C3/1\n";
    assert_eq!(
        scaled(bars, "1/2"),
        "bar 0 key=C meter=4/8 len=1/8\nVn: G4/8\nVc: r/8\n\nbar 1\nVn: C5/2\nVc: C3/2\n"
    );
}

#[test]
fn some_bars_change_meter_and_the_old_one_comes_back() {
    let bars = "bar 1 key=C meter=4/4\nVn: C5/1\nVc: C3/1\n\nbar 2\nVn: D5/1\nVc: D3/1\n\nbar 3\nVn: E5/1\nVc: E3/1\n";
    let within = Selection {
        bars: Some(BarRange {
            movement: 1,
            bars: 2..=2,
        }),
        parts: Vec::new(),
    };
    let out = scaled_with(bars, "1/2", &within, &ScaleOptions::default());
    assert_eq!(
        printed(&out.score),
        "bar 1 key=C meter=4/4\nVn: C5/1\nVc: C3/1\n\nbar 2 meter=4/8\nVn: D5/2\nVc: D3/2\n\nbar 3 meter=4/4\nVn: E5/1\nVc: E3/1\n"
    );
}

#[test]
fn a_meter_can_be_chosen_if_its_length_fits() {
    let bars = "bar 1 key=C meter=2/4\nVn: C5/4 D5\nVc: C3/2\n";
    let opts = |m: &str| ScaleOptions {
        meter: Some(m.parse().unwrap()),
        tempo: false,
    };
    let out = scaled_with(bars, "3/2", &Selection::all(), &opts("3/4"));
    assert_eq!(
        printed(&out.score),
        "bar 1 key=C meter=3/4\nVn: C5/4. D5\nVc: C3/2.\n"
    );
    let e = refused(bars, "3/2", &Selection::all(), &opts("4/4"));
    assert!(e.contains("4/4 is not the length"), "{e}");
}

#[test]
fn some_parts_scaled_down_are_padded_with_rests() {
    let bars = "bar 1 key=C meter=4/4\nVn: C5/1\nVc: C3/1\n\nbar 2\nVn: D5/1\nVc: D3/1\n";
    let s = score(bars);
    let within = Selection {
        bars: None,
        parts: parts(&s, &["Vn"]),
    };
    let out = scale(&s, factor("1/2"), &within, &ScaleOptions::default()).unwrap();
    assert_eq!(
        printed(&out.score),
        "bar 1 key=C meter=4/4\nVn: C5/2 D5\nVc: C3/1\n\nbar 2\nVn: R\nVc: D3/1\n"
    );
    assert_eq!(out.added, 0);
}

#[test]
fn some_parts_scaled_up_gain_bars_and_the_others_rest_in_them() {
    let bars = "bar 1 key=C meter=4/4\nVn: (C5/2 D5)\nVc: C3/1\n\nbar 2\nVn: E5/1\nVc: D3/1\n\nbar 3\nVn: F5/1\nVc: E3/1\n";
    let s = score(bars);
    let within = Selection {
        bars: Some(BarRange {
            movement: 1,
            bars: 1..=2,
        }),
        parts: parts(&s, &["Vn"]),
    };
    let out = scale(&s, factor("2"), &within, &ScaleOptions::default())
        .unwrap_or_else(|e| panic!("{}", messages(&e)));
    assert_eq!(
        printed(&out.score),
        "bar 1 key=C meter=4/4\nVn: (C5/1\nVc: C3/1\n\nbar 2\nVn: D5/1)\nVc: D3/1\n\nbar 3\nVn: E5/1~\nVc: R\n\nbar 4\nVn: E5/1\nVc: R\n\nbar 5\nVn: F5/1\nVc: E3/1\n"
    );
    assert_eq!(out.added, 2);
    assert_eq!(out.notes, ["2 bars added after bar 2"]);
}

#[test]
fn some_parts_refuse_a_tuplet_across_a_barline_and_meter_and_tempo() {
    let bars = "bar 1 key=C meter=4/4\nVn: r/2 5{C5/16 D5 E5 F5 G5} r/4\nVc: C3/1\n";
    let s = score(bars);
    let within = Selection {
        bars: None,
        parts: parts(&s, &["Vn"]),
    };
    let e = refused(bars, "3/2", &within, &ScaleOptions::default());
    assert!(e.contains("would cross a barline"), "{e}");
    let e = refused(
        bars,
        "2",
        &within,
        &ScaleOptions {
            meter: None,
            tempo: true,
        },
    );
    assert!(e.contains("--scale-tempo"), "{e}");
}

fn all_factors() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "1/8", "1/4", "1/2", "1", "2", "4", "8", "3/16", "3/8", "3/4", "3/2", "3", "6", "12",
    ])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Halving then doubling a score gives back its text.
    #[test]
    fn halved_and_doubled_is_the_same(plan in plan()) {
        let s = realize(&plan).score;
        let all = Selection::all();
        let opts = ScaleOptions::default();
        let Ok(half) = scale(&s, factor("1/2"), &all, &opts) else {
            return Ok(());
        };
        let back = scale(&half.score, factor("2"), &all, &opts)
            .map_err(|e| TestCaseError::fail(messages(&e)))?;
        prop_assert_eq!(print(&back.score).unwrap(), print(&s).unwrap());
    }

    /// A score scaled by any factor, whole or in one part, prints and reads back.
    #[test]
    fn a_scaled_score_prints_and_reads_back(plan in plan(), by in all_factors(), some in any::<bool>()) {
        let s = realize(&plan).score;
        let within = if some {
            Selection { bars: None, parts: vec![edit::Part::Voice(breve::model::StaffId::from_index(0), 1)] }
        } else {
            Selection::all()
        };
        let out = match scale(&s, factor(by), &within, &ScaleOptions::default()) {
            Ok(out) => out,
            Err(e) => {
                let text = messages(&e);
                prop_assume!(
                    text.contains("cannot be written")
                        || text.contains("no single value")
                        || text.contains("not a meter")
                        || text.contains("cross a barline")
                        || text.contains("not in every bar"),
                    "{}",
                    text
                );
                return Ok(());
            }
        };
        let text = print(&out.score).map_err(|e| TestCaseError::fail(format!("{e:?}")))?;
        let read = parse(&text).map_err(|e| TestCaseError::fail(format!("{e:?}\n{text}\nFROM {by} {some}\n{}", print(&s).unwrap())))?;
        prop_assert_eq!(print(&read).unwrap(), text);
    }
}
