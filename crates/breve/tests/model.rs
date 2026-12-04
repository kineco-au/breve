mod common;

use breve::model::*;
use common::*;

fn events_of(score: &Score, bar: usize, staff: &str) -> Vec<EventId> {
    let staff = score.staff(staff).unwrap();
    score.bars()[bar].voice(staff, 1).unwrap().events()
}

fn timing_of(score: &Score, bar: usize, staff: &str) -> Vec<(Fraction, Fraction)> {
    let timing = score.timing();
    events_of(score, bar, staff)
        .into_iter()
        .map(|id| (timing.event(id).onset, timing.event(id).length))
        .collect()
}

#[test]
fn section_19_structure() {
    let score = section_19();
    assert_eq!(score.header().unwrap().title.as_deref(), Some("Example"));
    assert_eq!(score.instruments().len(), 2);
    assert_eq!(score.staves().len(), 3);
    assert_eq!(score.staff_label(score.staff("Pf.L").unwrap()), "Pf.L");
    let numbers: Vec<u32> = score.bars().iter().map(|b| b.number).collect();
    assert_eq!(numbers, vec![9, 10, 11, 12]);
    for bar in score.bars() {
        assert_eq!(bar.key.to_string(), "D");
        assert_eq!(bar.meter.to_string(), "4/4");
        assert_eq!(bar.length(), Fraction::ONE);
    }
    assert_eq!(score.events().len(), 21);
}

#[test]
fn section_19_timing() {
    let score = section_19();
    let timing = score.timing();
    let onsets: Vec<Fraction> = (0..4).map(|i| timing.bar_onset(i)).collect();
    assert_eq!(onsets, vec![f(0, 1), f(1, 1), f(2, 1), f(3, 1)]);

    assert_eq!(
        timing_of(&score, 0, "Vn"),
        vec![(f(0, 1), f(1, 2)), (f(1, 2), f(1, 4)), (f(3, 4), f(1, 4))]
    );
    assert_eq!(
        timing_of(&score, 2, "Vn"),
        vec![(f(0, 1), f(3, 4)), (f(3, 4), f(1, 4))]
    );
    assert_eq!(
        timing_of(&score, 2, "Pf.L"),
        vec![(f(0, 1), f(3, 4)), (f(3, 4), f(1, 4))]
    );
    let e5 = events_of(&score, 2, "Vn")[1];
    assert_eq!(timing.event(e5).score_onset, f(11, 4));
}

#[test]
fn section_19_spans() {
    let score = section_19();
    let spans = score.spans();
    assert_eq!(spans.len(), 3);

    let rit = &spans[0];
    assert_eq!(rit.kind, SpanKind::Rit { to: Some(56) });
    assert_eq!(
        rit.start,
        Anchor::Beat {
            bar: 1,
            offset: f(1, 2),
            scope: BeatScope::Score
        }
    );
    assert_eq!(
        rit.end,
        Some(Anchor::Beat {
            bar: 3,
            offset: f(0, 1),
            scope: BeatScope::Score
        })
    );

    let cresc = &spans[1];
    assert_eq!(cresc.kind, SpanKind::Cresc);
    let start = match cresc.start {
        Anchor::Event(id) => score.event(id),
        other => panic!("{other:?}"),
    };
    assert_eq!(start.at.bar, 1);
    assert!(matches!(start.kind, EventKind::Note { pitch, .. } if pitch.to_string() == "D5"));
    let end = match cresc.end {
        Some(Anchor::Event(id)) => score.event(id),
        other => panic!("{other:?}"),
    };
    assert_eq!(end.at.bar, 2);
    assert!(matches!(end.kind, EventKind::Note { pitch, .. } if pitch.to_string() == "F#5"));

    let ped = &spans[2];
    assert_eq!(ped.kind, SpanKind::Pedal);
    let ped_end = match ped.end {
        Some(Anchor::Event(id)) => score.event(id),
        other => panic!("{other:?}"),
    };
    assert_eq!(ped_end.at.staff, score.staff("Pf.L").unwrap());
}

#[test]
fn section_19_markings() {
    let score = section_19();
    let first = score.event(events_of(&score, 0, "Vn")[0]);
    assert_eq!(first.dynamic, Some(Dynamic::Mp));
    assert_eq!(first.texts, vec![Text::new("dolce")]);
    assert_eq!(first.marks, vec![Mark::Tr]);
    let d5 = score.event(events_of(&score, 1, "Vn")[0]);
    assert_eq!(d5.connector, Some(Connector::Gliss));
    assert_eq!(score.bars()[2].tempo, vec![(f(3, 4), TempoItem::Fermata)]);
}

#[test]
fn section_12_tuplets() {
    let mut b = ScoreBuilder::new();
    let vn = b.instrument("Vn", None, &[(None, None)]).unwrap()[0];
    bar(&mut b, 1, "C", "4/4");
    b.voice(vn, 1).unwrap();
    b.start_tuplet(3, 2).unwrap();
    for p in ["B4", "C#5", "D5"] {
        b.event(note(p, "/8")).unwrap();
    }
    b.end_tuplet().unwrap();
    b.start_tuplet(5, 4).unwrap();
    for p in ["C5", "D5", "E5", "F5", "G5"] {
        b.event(note(p, "/16")).unwrap();
    }
    b.end_tuplet().unwrap();
    b.event(note("A5", "/2")).unwrap();
    let score = b.build().unwrap();

    let t = timing_of(&score, 0, "Vn");
    assert!(t[..3].iter().all(|&(_, len)| len == f(1, 12)));
    assert!(t[3..8].iter().all(|&(_, len)| len == f(1, 20)));
    assert_eq!(t[3].0, f(1, 4));
    assert_eq!(t[8], (f(1, 2), f(1, 2)));
    let total = t.iter().fold(Fraction::ZERO, |acc, &(_, len)| acc + len);
    assert_eq!(total, Fraction::ONE);
}

#[test]
fn nested_tuplets_multiply() {
    let mut b = ScoreBuilder::new();
    let vn = b.instrument("Vn", None, &[(None, None)]).unwrap()[0];
    bar(&mut b, 1, "C", "2/4");
    b.voice(vn, 1).unwrap();
    b.start_tuplet(3, 2).unwrap();
    b.start_tuplet(3, 2).unwrap();
    for p in ["C5", "D5", "E5"] {
        b.event(note(p, "/16")).unwrap();
    }
    b.end_tuplet().unwrap();
    b.event(note("F5", "/8")).unwrap();
    b.event(note("G5", "/8")).unwrap();
    b.end_tuplet().unwrap();
    b.event(note("A5", "/4")).unwrap();
    let score = b.build().unwrap();
    let t = timing_of(&score, 0, "Vn");
    assert_eq!(t[0].1, f(1, 36));
    assert_eq!(t[3], (f(1, 12), f(1, 12)));
    assert_eq!(t[5].0, f(1, 4));
}

#[test]
fn section_13_grace_notes_take_no_time() {
    let mut b = ScoreBuilder::new();
    let vn = b.instrument("Vn", None, &[(None, None)]).unwrap()[0];
    bar(&mut b, 1, "C", "4/4");
    b.voice(vn, 1).unwrap();
    b.event(note("C5", "/2")).unwrap();
    b.start_grace(false).unwrap();
    b.event(note("C#5", "/16")).unwrap();
    b.event(note("D#5", "/16")).unwrap();
    b.end_grace().unwrap();
    b.event(note("E5", "/2")).unwrap();
    let score = b.build().unwrap();
    assert_eq!(
        timing_of(&score, 0, "Vn"),
        vec![
            (f(0, 1), f(1, 2)),
            (f(1, 2), f(0, 1)),
            (f(1, 2), f(0, 1)),
            (f(1, 2), f(1, 2)),
        ]
    );
}

#[test]
fn section_5_pickup_bar() {
    let mut b = ScoreBuilder::new();
    let vn = b.instrument("Vn", None, &[(None, None)]).unwrap()[0];
    b.bar(
        0,
        "G".parse().unwrap(),
        "3/4".parse().unwrap(),
        Some(f(1, 4)),
    )
    .unwrap();
    b.voice(vn, 1).unwrap();
    b.event(note("D5", "/4")).unwrap();
    bar(&mut b, 1, "G", "3/4");
    b.voice(vn, 1).unwrap();
    let g5 = b.event(note("G5", "/4")).unwrap();
    let score = b.build().unwrap();
    assert_eq!(score.bars()[0].length(), f(1, 4));
    assert_eq!(score.bars()[1].length(), f(3, 4));
    assert_eq!(score.timing().bar_onset(1), f(1, 4));
    assert_eq!(score.timing().event(g5).score_onset, f(1, 4));
}

#[test]
fn whole_bar_rest_fills_the_bar() {
    let mut b = ScoreBuilder::new();
    let vn = b.instrument("Vn", None, &[(None, None)]).unwrap()[0];
    b.bar(1, "C".parse().unwrap(), "6/8".parse().unwrap(), None)
        .unwrap();
    b.voice(vn, 1).unwrap();
    let r = b.event(EventSpec::new(EventKind::BarRest)).unwrap();
    let score = b.build().unwrap();
    assert_eq!(score.timing().event(r).length, f(3, 4));
}

#[test]
fn a_fragment_has_no_header_and_inferred_instruments() {
    let mut b = ScoreBuilder::new();
    b.instrument("Pf", None, &[(Some("R"), None), (Some("L"), None)])
        .unwrap();
    let score = b.build().unwrap();
    assert!(score.is_fragment());
    assert_eq!(score.instruments()[0].name, None);
    assert_eq!(score.staves()[1].clef, None);
}

#[test]
fn built_scores_compare_equal() {
    assert_eq!(section_19(), section_19());
}

fn spec_example(name: &str) -> Score {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/spec")
        .join(name);
    breve::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Bar numbers in the order they sound.
fn played(score: &Score) -> Vec<u32> {
    score
        .play_order()
        .iter()
        .map(|&i| score.bars()[i].number)
        .collect()
}

#[test]
fn repeats_and_jumps_unfold_as_the_demos_say() {
    let score = spec_example("section-05-4.breve");
    assert_eq!(
        played(&score),
        vec![
            1, 2, 3, 4, 3, 4, 5, 6, 5, 7, 8, 9, 3, 4, 5, 7, 8, 10, 11, 10, 11, 10, 11, 12
        ]
    );
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/spec/section-05-4.breve"),
    )
    .unwrap()
    .replace("then=coda", "then=coda retake=yes");
    assert_eq!(
        played(&breve::parse(&text).unwrap()),
        vec![
            1, 2, 3, 4, 3, 4, 5, 6, 5, 7, 8, 9, 3, 4, 3, 4, 5, 6, 5, 7, 8, 10, 11, 10, 11, 10, 11,
            12
        ]
    );
}

#[test]
fn endings_take_their_passes() {
    let score = breve::parse(concat!(
        "breve 0.3\ninstrument Vn name=\"Violin\"\n",
        "bar 1 key=C meter=4/4 repeat=start\nVn: C5/1\n",
        "bar 2 exit=fine\nVn: C5/1\n",
        "bar 3 repeat=end passes=1-4\nVn: C5/1\n",
        "bar 4 passes=5 barline=double\nVn: C5/1\n",
        "bar 5 repeat=start\nVn: C5/1\n",
        "bar 6 repeats=3\nVn: C5/1\n",
        "bar 7 repeat=start-end\nVn: C5/1\n",
        "bar 8 goto=start then=fine\nVn: C5/1\n",
    ))
    .unwrap();
    let mut expected = Vec::new();
    for _ in 0..4 {
        expected.extend([1, 2, 3]);
    }
    expected.extend([1, 2, 4, 5, 6, 5, 6, 5, 6, 7, 7, 8, 1, 2]);
    assert_eq!(played(&score), expected);
}

#[test]
fn movements_play_one_after_another() {
    let text = "breve 0.3\ninstrument Vn name=\"Violin\"\n\nmovement 1\n\nbar 1 key=C meter=4/4 repeat=start\nVn: C5/1\n\nbar 2 repeat=end\nVn: D5/1\n\nmovement 2\n\nbar 1 key=C meter=4/4\nVn: E5/1\n\nbar 2 repeat=end\nVn: F5/1\n";
    let score = breve::parse(text).unwrap();
    assert_eq!(
        score.play_order(),
        [0, 1, 0, 1, 2, 3, 2, 3],
        "each repeat stays in its movement"
    );
    assert!(score.starts_movement(2) && !score.starts_movement(1));
}
