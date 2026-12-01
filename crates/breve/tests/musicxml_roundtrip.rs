//! Story 023: Breve → MusicXML → Breve is the identity, on every fixture and
//! on generated scores.

mod common;

use std::fs;
use std::path::PathBuf;

use breve::{musicxml, parse, print, print_range};
use common::generate::{plan, realize};
use proptest::prelude::*;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The Breve a score comes back as through MusicXML, what it should be, and
/// what the read dropped. MusicXML always reads back as a full score, so a
/// fragment is compared bar for bar: both printed as the fragment of all
/// their bars, with what is in force at its start.
fn trip(text: &str) -> Result<(String, String, String), String> {
    let score = parse(text).map_err(|e| format!("does not parse: {}", e[0]))?;
    let xml = musicxml::write(&score);
    let read = musicxml::read(&xml).map_err(|e| format!("does not read back: {e}"))?;
    let dropped = read.report().summary();
    let back = read.score;
    let as_written = |s: &breve::model::Score| {
        if score.header().is_some() {
            print(s)
        } else {
            let bars = s.bars();
            let (first, last) = (bars[0].number, bars[bars.len() - 1].number);
            let movement = s.movements().first().map_or(1, |m| m.number);
            print_range(s, movement, first..=last)
        }
        .map_err(|e| e.to_string())
    };
    let expected = as_written(&score)?;
    let got = as_written(&back)?;
    Ok((got, expected, dropped))
}

/// The first line that differs, with its neighbours.
fn first_difference(got: &str, expected: &str) -> String {
    let g: Vec<&str> = got.lines().collect();
    let e: Vec<&str> = expected.lines().collect();
    let i = (0..g.len().max(e.len()))
        .find(|&i| g.get(i) != e.get(i))
        .unwrap_or(0);
    format!(
        "line {}:\n  expected {:?}\n  got      {:?}",
        i + 1,
        e.get(i).copied().unwrap_or("<end>"),
        g.get(i).copied().unwrap_or("<end>")
    )
}

#[test]
fn every_fixture_comes_back_unchanged() {
    let mut lost = Vec::new();
    let mut count = 0;
    for dir in ["spec", "render", "canonical"] {
        let mut paths: Vec<PathBuf> = fs::read_dir(root().join("tests/fixtures").join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "breve"))
            .collect();
        paths.sort();
        for path in paths {
            let text = fs::read_to_string(&path).unwrap();
            if parse(&text).is_err() {
                continue;
            }
            count += 1;
            let name = format!("{dir}/{}", path.file_name().unwrap().to_string_lossy());
            match trip(&text) {
                Ok((got, expected, _)) if got == expected => {}
                Ok((got, expected, dropped)) => lost.push(format!(
                    "{name}: {}\n  dropped: {dropped}",
                    first_difference(&got, &expected)
                )),
                Err(e) => lost.push(format!("{name}: {e}")),
            }
        }
    }
    assert!(
        lost.is_empty(),
        "{} of {count} changed:\n{}",
        lost.len(),
        lost.join("\n")
    );
}

#[test]
fn a_clef_between_grace_notes_and_their_note_stays_there() {
    let text = "bar 1 key=C meter=4/4\nVc: C3/4 {D3/16} <clef=tenor> C4 <clef=bass> {D3/16} C3/2\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn a_whole_rest_filling_a_bar_is_not_a_bar_rest() {
    let text = "bar 1 key=C meter=4/4\nVc: r/1\n\nbar 2\nVc: R\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn spacers_keep_their_tuplets_and_spans() {
    let text = "bar 1 key=C meter=4/4\nVc: <clef=bass> C3/2 r/2\n\n\
                bar 2\nVc: 3{cresc( s/8 s cresc) s} 3{s s s} s/2\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn a_tempo_line_going_on_past_both_ends_stays() {
    let text = "bar 1 key=C meter=4/4\ntempo: @1 ...tempo=72 ...rit(\nVc: C3/1\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn a_verse_of_only_holds_in_a_bar_stays() {
    let text = "bar 1 key=C meter=4/4\nVc: C3/2 D3\nVc lyrics: la _\nVc lyrics 2: _ _\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn a_slur_or_trill_line_on_one_note_stays() {
    let text = "bar 1 key=C meter=4/4\nVc: (C3/4) tr( D3!tr tr) tr( E3/2 tr)\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn a_hairpin_going_on_past_the_end_is_told_from_one_ending_in_the_bar() {
    for text in [
        "bar 1 key=C meter=4/4\nVc: C3/4 cresc( D3 cresc) E3 F3\nVc dyn: @1 cresc(\n",
        "bar 1 key=C meter=4/4\nVc: C3/4 cresc( D3 E3 F3 cresc)\nVc dyn: @1 cresc(\n",
    ] {
        let (got, expected, _) = trip(text).unwrap();
        assert_eq!(got, expected);
    }
}

#[test]
fn a_second_voice_keeps_its_dynamics_and_spans() {
    let text =
        "bar 1 key=C meter=4/4\nVc v1: C4/2 D4\nVc v2: ...cresc( C3/4 cresc) D3 <pizz> E3/2\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn trill_lines_going_on_past_the_end_stay_open() {
    for text in [
        "bar 1 key=C meter=4/4\nVc: C3/2 tr( D3\n",
        "bar 1 key=C meter=4/4\nVc: ...tr( C3/2 D3\n",
        "bar 1 key=C meter=4/4\nVc: ...tr( C3/1\n",
        "bar 1 key=C meter=4/4\nVc: ...tr( {C3/16} D3/1\n",
    ] {
        let (got, expected, _) = trip(text).unwrap();
        assert_eq!(got, expected);
    }
}

#[test]
fn a_continued_span_stays_on_its_own_staff() {
    let text = "bar 1 key=C meter=4/4\nPf.R: 8va( C5/2 8va) D5\nPf.L: ...8va( C3/2 D3\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn a_span_or_tie_continues_into_a_voice_starting_later() {
    for text in [
        "bar 1 key=C meter=4/4\nVc: C3/1\n\nbar 2\nVc v1: C3/1\nVc v2: ...(C2/2) D2\n",
        "bar 1 key=C meter=4/4\nVc: C3/1\n\nbar 2\nVc v1: C3/1\nVc v2: ~C2/2 D2\n",
    ] {
        let (got, expected, _) = trip(text).unwrap();
        assert_eq!(got, expected);
    }
}

#[test]
fn tempo_line_text_is_told_from_a_notes_text() {
    for text in [
        "bar 1 key=C meter=4/4\ntempo: @1 \"dolce\"\nVc: ^\"pesante\" C3/2 D3\n",
        "bar 1 key=C meter=4/4\ntempo: @1 tempo=60 _\"rall.\"\nVc: C3/1\n",
        "bar 1 key=C meter=4/4\ntempo: @1 tempo=60 \"say \\\"hi\\\"\" \"dolce\"\nVc: C3/1\n",
        "bar 1 key=C meter=4/4\ntempo: @1 tempo=60 _\"rall.\" \"dolce\"\nVc: C3/1\n",
    ] {
        let (got, expected, _) = trip(text).unwrap();
        assert_eq!(got, expected);
    }
}

#[test]
fn chord_symbols_sharing_a_beat_stay() {
    let text = "bar 1 key=C meter=4/4\nchords: @1 C Am @3 G7\nVc: C3/1\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn a_dyn_line_hairpin_from_a_pickup_beside_short_ones_stays() {
    let text = "bar 0 key=C meter=4/4 len=1/4\nFl.R: 3{C4/8 D4 E4}\nFl.R lyrics: lu _ \"New York\"\nFl.R lyrics 2: _ \"New York\" \"a-\"\nFl.L: 3{cresc( C4/8 cresc) D4 cresc( E4 cresc)}\nFl.L dyn: @1.5 cresc(\n\nbar 1\nFl.R: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4}\nFl.L: 3{C4/16 cresc( D4 cresc) E4} 3{cresc( C4 cresc) D4 cresc( E4 cresc)} 3{C4 cresc( D4 cresc) E4} 3{cresc( C4 cresc) D4 cresc( E4 cresc)} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4}\nFl.L lyrics: lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\"\nFl.L dyn: @1 cresc)\n\nbar 2\nFl.R: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4~}\nFl.R lyrics: lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _\nFl.L: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4~}\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn a_second_voices_slur_going_on_past_the_end_stays_open() {
    let text = "bar 1 key=C meter=4/4\nFl.R: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4}\nFl.R lyrics: lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _\nFl.R lyrics 2: _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _ \"New York\"\nFl.L: {C4/16} (C4/4~ {C4/16 D4} C4/8~) {/C4/16} C4/4~ <breath> {/C4/16} C4~ {/C4/16} <clef=tenor> (C4/8~\nPf: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4}\nPf lyrics: lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _\nPf lyrics 2: _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _ \"New York\"\nVc.R: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4}\nVc.L v1: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4}\nVc.L v1 lyrics: lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _\nVc.L v1 lyrics 2: _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _ \"New York\"\nVc.L v2: {C4/16} (C4/4~ {C4/16 D4} C4/8~) {/C4/16} C4/4~ <breath> {/C4/16} C4~ {/C4/16} (C4/8~\n\nbar 2\nFl.R: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4~}\nFl.L: 3{C4/8) D4 E4} 3{(C4 D4) E4} 3{C4 (D4 E4)} 3{C4 D4 E4~}\nFl.L lyrics: lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu\nPf: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4~}\nVc.R: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4~}\nVc.R lyrics: lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu _\nVc.L: 3{C4/8 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4} 3{C4 D4 E4~}\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn a_span_keeps_its_number_beside_another_staffs() {
    let text = "bar 1 key=C meter=4/4\nFl.R: {C4/16 D4} C4/2~ 3{C4/16 dim( D4 E4} {C4/16} C4/4~ C4/8~\nFl.R lyrics: lu _ \"New York\" \"a-\"\nFl.R lyrics 2: _ \"New York\" \"a-\" la-\nFl.L: {C4/16 D4} cresc( C4/8~ cresc) {/C4/16 D4} <pizz> cresc( C4~ cresc) {C4/16 D4} cresc( C4~ cresc) {/C4/16 D4} cresc( C4~ cresc) {C4/16 D4} cresc( C4~ cresc) {/C4/16 D4} <clef=tenor> cresc( C4~ cresc) {C4/16 D4} cresc( C4~ cresc) {/C4/16 D4} cresc( C4~ cresc)\n\nbar 2\nFl.R: 3{C4/8 dim) D4 E4} 3{C4 dim( D4 E4} 3{C4 D4 E4 dim)} 3{C4 D4 E4~}\nFl.L: 3{cresc( C4/8 cresc) cresc( D4 cresc) cresc( E4 cresc)} 3{cresc( C4 cresc) cresc( D4 cresc) cresc( E4 cresc)} 3{cresc( C4 cresc) cresc( D4 cresc) E4} 3{C4 D4 E4~}\nFl.L lyrics: lu _ \"New York\" \"a-\" la- lu _ \"New York\" \"a-\" la- lu\n";
    let (got, expected, _) = trip(text).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn a_transposing_score_keeps_its_enharmonic_keys() {
    let mut bad = Vec::new();
    let head = "breve 0.1\ntitle \"t\"\n\ninstrument Vc name=\"Vc\" clef=treble sounds=-M9\n\n";
    for body in [
        "bar 1 key=C meter=4/4\nVc: D4/2 [D4 F#4 C5]/2~\n\nbar 2 key=D#m\nVc: D4/1\n",
        "bar 1 key=F# meter=4/4\nVc: {G4/16} G4/1~\n\nbar 2\nVc: G4/1\n",
        "bar 1 key=C meter=4/4\nVc: G4/1~\n\nbar 2 key=D#m\nVc: G4/1\n",
    ] {
        let text = format!("{head}{body}");
        match trip(&text) {
            Ok((g, e, _)) if g == e => {}
            Ok((g, e, d)) => bad.push(format!(
                "{body}-> {}\n  dropped: {d}",
                first_difference(&g, &e)
            )),
            Err(e) => bad.push(format!("{body}-> {e}")),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n=====\n"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// The generated scores reach every construct in the spec (their own
    /// coverage test says so), so none is exempt from the trip.
    #[test]
    fn generated_scores_come_back_unchanged(plan in plan()) {
        let score = realize(&plan).score;
        let text = print(&score).unwrap();
        match trip(&text) {
            Ok((got, expected, dropped)) => prop_assert!(
                got == expected,
                "{}\n  dropped: {dropped}\n{text}",
                first_difference(&got, &expected)
            ),
            Err(e) => prop_assert!(false, "{e}\n{text}"),
        }
    }
}

/// A token with its pitches and lengths taken out, so differences group by
/// kind: `C#4/8.~` is `N~`, other numbers `9`.
fn shape(token: &str) -> String {
    let c: Vec<char> = token.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let mut j = i + 1;
        while j < c.len() && matches!(c[j], '#' | 'b' | 'x') {
            j += 1;
        }
        if ('A'..='G').contains(&c[i]) && j < c.len() && c[j].is_ascii_digit() {
            while j < c.len() && c[j].is_ascii_digit() {
                j += 1;
            }
            if j < c.len() && c[j] == '/' {
                j += 1;
                while j < c.len() && (c[j].is_ascii_digit() || c[j] == '.') {
                    j += 1;
                }
            }
            out.push('N');
            i = j;
        } else {
            out.push(if c[i].is_ascii_digit() { '9' } else { c[i] });
            i += 1;
        }
    }
    out
}

/// What a failure is, as a group: the shapes only one side has on the first
/// line that differs, or the error.
fn signature(got: &str, expected: &str) -> String {
    let (g, e): (Vec<&str>, Vec<&str>) = (got.lines().collect(), expected.lines().collect());
    let Some(i) = (0..g.len().max(e.len())).find(|&i| g.get(i) != e.get(i)) else {
        return "same lines, different text".into();
    };
    let tokens = |l: Option<&&str>| -> Vec<String> {
        l.map(|l| l.split_whitespace().skip(1).map(shape).collect())
            .unwrap_or_default()
    };
    let (mut gt, mut et) = (tokens(g.get(i)), tokens(e.get(i)));
    let mut lost = Vec::new();
    for t in et.drain(..) {
        match gt.iter().position(|x| *x == t) {
            Some(k) => {
                gt.remove(k);
            }
            None => lost.push(t),
        }
    }
    lost.dedup();
    gt.dedup();
    let line = e
        .get(i)
        .or(g.get(i))
        .map_or("", |l| l.split(':').next().unwrap_or(""));
    let kind = if line.starts_with("bar ") {
        "bar line"
    } else if line.contains("lyrics") {
        "lyrics"
    } else if line.contains("dyn") {
        "dyn line"
    } else if matches!(line, "tempo" | "chords") {
        line
    } else {
        "voice"
    };
    format!("{kind}: lost {lost:?}, gained {gt:?}")
}

/// Runs many generated scores without stopping at the first failure and
/// prints each kind of failure with its count and smallest example.
/// `BREVE_SWEEP` sets how many (`roundtrip-sweep`).
#[test]
#[ignore]
fn sweep() {
    use proptest::strategy::{Strategy, ValueTree};
    use proptest::test_runner::TestRunner;
    use std::collections::BTreeMap;
    let cases: usize = std::env::var("BREVE_SWEEP")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(2000);
    let mut runner = TestRunner::deterministic();
    let strategy = plan();
    // What a score's failure is, as its group and its first difference.
    let outcome = |text: &str| -> Option<(String, String)> {
        match trip(text) {
            Ok((got, expected, _)) if got == expected => None,
            Ok((got, expected, _)) => Some((
                signature(&got, &expected),
                first_difference(&got, &expected),
            )),
            Err(e) => {
                let shaped: String = e
                    .chars()
                    .map(|c| if c.is_ascii_digit() { '9' } else { c })
                    .collect();
                Some((format!("error: {shaped}"), e))
            }
        }
    };
    let text_of = |p: &_| print(&realize(p).score).unwrap();
    let mut groups: BTreeMap<String, (usize, String, String)> = BTreeMap::new();
    let mut failed = 0;
    for _ in 0..cases {
        let mut tree = strategy.new_tree(&mut runner).unwrap();
        let text = text_of(&tree.current());
        let Some((key, diff)) = outcome(&text) else {
            continue;
        };
        failed += 1;
        if let Some(entry) = groups.get_mut(&key) {
            entry.0 += 1;
            continue;
        }
        // The group's first example, shrunk while it fails the same way.
        let mut smallest = (text, diff);
        let mut steps = 0;
        if tree.simplify() {
            while steps < 500 {
                steps += 1;
                let t = text_of(&tree.current());
                match outcome(&t) {
                    Some((k, d)) if k == key => {
                        smallest = (t, d);
                        if !tree.simplify() {
                            break;
                        }
                    }
                    _ => {
                        if !tree.complicate() {
                            break;
                        }
                    }
                }
            }
        }
        groups.insert(key, (1, smallest.0, smallest.1));
    }
    let mut sorted: Vec<_> = groups.into_iter().collect();
    sorted.sort_by_key(|(_, (n, _, _))| std::cmp::Reverse(*n));
    println!("{failed} of {cases} changed, in {} kinds", sorted.len());
    for (key, (n, example, diff)) in sorted {
        println!("\n== {n} × {key}\n{diff}\n{example}");
    }
}
