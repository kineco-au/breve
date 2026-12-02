//! Print then parse is the identity on generated scores (story 013).

mod common;

use std::collections::HashMap;

use breve::{parse, print, print_bars};
use common::generate::{plan, realize, two_movements, two_plans};
use proptest::prelude::*;

fn shown(errors: &[breve::ParseError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn print_then_parse_is_the_identity(plan in plan()) {
        let score = realize(&plan).score;
        let text = print(&score).unwrap();
        let parsed = parse(&text).map_err(|e| TestCaseError::fail(format!("{}\n{text}", shown(&e))))?;
        prop_assert_eq!(print(&parsed).unwrap(), text.clone());
        prop_assert_eq!(parsed, score, "{}", text);
    }

    #[test]
    fn movements_print_then_parse_unchanged((a, b) in two_plans()) {
        // The joined text need not be canonical: a clef change at the start
        // of movement 2 may repeat the clef carried on from movement 1.
        let joined = two_movements(&a, &b);
        let parsed = parse(&joined).map_err(|e| TestCaseError::fail(format!("{}\n{joined}", shown(&e))))?;
        prop_assert_eq!(parsed.movements().len(), 2);
        let text = print(&parsed).unwrap();
        let reparsed = parse(&text).map_err(|e| TestCaseError::fail(format!("{}\n{text}", shown(&e))))?;
        prop_assert_eq!(print(&reparsed).unwrap(), text.clone());
        prop_assert_eq!(reparsed, parsed, "{}", text);
    }

    #[test]
    fn any_range_prints_as_a_fragment_that_parses(plan in plan(), a in 0usize..4, n in 0usize..4) {
        let mut plan = plan;
        plan.header = true;
        let score = realize(&plan).score;
        let numbers: Vec<u32> = score.bars().iter().map(|b| b.number).collect();
        let first = numbers[a % numbers.len()];
        let last = numbers[(a + n).min(numbers.len() - 1)];
        let text = print_bars(&score, first..=last).unwrap();
        let parsed = parse(&text).map_err(|e| TestCaseError::fail(format!("{}\n{text}", shown(&e))))?;
        prop_assert_eq!(print(&parsed).unwrap(), text);
    }
}

/// The generator reaches every construct the round trip is meant to cover.
#[test]
fn generated_scores_cover_every_construct() {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for score in common::generate::sample(300) {
        let text = print(&score).unwrap();
        let reminded = breve::model::Dynamic::ALL
            .iter()
            .any(|d| text.contains(&format!(" ...<{}> ", d.name())));
        let checks: [(&str, bool); 32] = [
            ("dynamic reminder", reminded),
            ("tempo reminder", text.contains("...tempo=")),
            ("ext line", text.contains("\next midi program Fl=74\n")),
            ("abbr", text.contains(" abbr=\"Fl.\"")),
            ("rehearsal", text.contains("rehearsal=")),
            ("repeat", text.contains("repeat=start")),
            ("ending", text.contains("passes=")),
            ("jump", text.contains("goto=segno then=fine retake=yes")),
            ("counted repeat", text.contains("repeats=")),
            ("lyrics", text.contains(" lyrics: ")),
            ("second verse", text.contains(" lyrics 2: ")),
            ("transposing", text.contains("sounds=")),
            ("technique", text.contains("<pizz>")),
            ("breath", text.contains("<breath>")),
            ("clef change", text.contains("<clef=")),
            ("slashed grace", text.contains("{/")),
            ("header", text.starts_with("breve")),
            ("fragment", text.starts_with("bar")),
            ("tuplet", text.contains("3{")),
            ("grace", text.contains(" {") || text.contains("({")),
            ("chord", text.contains('[')),
            ("bar rest", text.contains(": R")),
            ("tie", text.contains("~ ") || text.contains("~)")),
            ("tie in", text.contains("~[") || text.contains(": ~")),
            ("slur", text.contains('(') && text.contains(')')),
            (
                "note-line span",
                text.contains("ped(") || text.contains("8va("),
            ),
            ("continued", text.contains("...")),
            ("dyn line", text.contains("dyn:")),
            (
                "tempo span",
                text.contains("rit(") || text.contains("accel("),
            ),
            ("chords line", text.contains("chords:")),
            ("second voice", text.contains(" v2:")),
            ("pickup", text.contains("len=")),
        ];
        for (name, hit) in checks {
            *seen.entry(name).or_default() += usize::from(hit);
        }
    }
    let missing: Vec<_> = seen
        .iter()
        .filter(|(_, n)| **n == 0)
        .map(|(k, _)| *k)
        .collect();
    assert!(missing.is_empty(), "never generated: {missing:?}");
}
