mod common;

use breve::model::*;
use breve::validate::{BeatLine, Site};
use breve::{ErrorKind, ProblemKind, parse, validate};
use common::*;

fn rest(duration: &str) -> EventSpec {
    EventSpec::new(EventKind::Rest(duration.parse().unwrap()))
}

/// A one-staff builder in bar 1 of 4/4, voice 1 current.
fn violin() -> (ScoreBuilder, StaffId) {
    let mut b = ScoreBuilder::new();
    let vn = b.instrument("Vn", None, &[(None, None)]).unwrap()[0];
    bar(&mut b, 1, "C", "4/4");
    b.voice(vn, 1).unwrap();
    (b, vn)
}

fn kinds(score: &Score) -> Vec<(Site, ProblemKind)> {
    validate(score)
        .into_iter()
        .map(|p| (p.site, p.kind))
        .collect()
}

#[test]
fn the_spec_examples_are_valid() {
    assert!(validate(&section_19()).is_empty());
}

#[test]
fn durations_add_up_to_the_meter_or_len() {
    let (mut b, vn) = violin();
    b.event(note("C5", "/2")).unwrap();
    b.start_tuplet(3, 2).unwrap();
    for p in ["D5", "E5", "F5"] {
        b.event(note(p, "/8")).unwrap();
    }
    b.end_tuplet().unwrap();
    b.start_grace(false).unwrap();
    b.event(note("A5", "/16")).unwrap();
    b.end_grace().unwrap();
    b.event(note("G5", "/4")).unwrap();
    b.bar(
        2,
        "C".parse().unwrap(),
        "4/4".parse().unwrap(),
        Some(f(1, 4)),
    )
    .unwrap();
    b.voice(vn, 1).unwrap();
    b.event(note("C5", "/4")).unwrap();
    bar(&mut b, 3, "C", "3/4");
    b.voice(vn, 1).unwrap();
    b.event(EventSpec::new(EventKind::BarRest)).unwrap();
    bar(&mut b, 4, "C", "3/4");
    b.voice(vn, 1).unwrap();
    b.event(note("C5", "/2")).unwrap();
    let score = b.build().unwrap();
    assert_eq!(
        kinds(&score),
        vec![(
            Site::Voice {
                bar: 3,
                staff: vn,
                voice: 1
            },
            ProblemKind::WrongLength {
                found: f(1, 2),
                expected: f(3, 4),
                meter: "3/4".parse().unwrap(),
                len: None
            }
        )]
    );
}

#[test]
fn a_bar_rest_is_alone() {
    let (mut b, _) = violin();
    let r = b.event(EventSpec::new(EventKind::BarRest)).unwrap();
    b.event(note("C5", "/4")).unwrap();
    let score = b.build().unwrap();
    assert_eq!(
        kinds(&score),
        vec![(Site::Event(r), ProblemKind::BarRestNotAlone)]
    );
}

#[test]
fn bar_numbers_increase_and_only_the_first_is_0() {
    let mut b = ScoreBuilder::new();
    b.instrument("Vn", None, &[(None, None)]).unwrap();
    for n in [0, 1, 3, 3, 0] {
        bar(&mut b, n, "C", "4/4");
    }
    let score = b.build().unwrap();
    assert_eq!(
        kinds(&score),
        vec![
            (
                Site::Bar(3),
                ProblemKind::BarNotIncreasing {
                    number: 3,
                    previous: 3
                }
            ),
            (Site::Bar(4), ProblemKind::PickupNotFirst),
        ]
    );
}

#[test]
/// `Fb5~ E5` is a mismatch: pitches are compared as spelled.
fn ties_join_a_shared_pitch_across_bars() {
    let (mut b, vn) = violin();
    b.event(chord(&["C5", "E5"], "/2").connector(Connector::Tie))
        .unwrap();
    b.event(note("E5", "/4")).unwrap();
    let mismatch = b
        .event(note("Fb5", "/4").connector(Connector::Tie))
        .unwrap();
    bar(&mut b, 2, "C", "4/4");
    b.voice(vn, 1).unwrap();
    let to_rest = b.event(note("E5", "/2").connector(Connector::Tie)).unwrap();
    b.event(rest("/4")).unwrap();
    let port = b
        .event(note("C5", "/4").connector(Connector::Port))
        .unwrap();
    bar(&mut b, 3, "C", "4/4");
    b.voice(vn, 1).unwrap();
    b.event(EventSpec::new(EventKind::BarRest)).unwrap();
    bar(&mut b, 4, "C", "4/4");
    b.voice(vn, 1).unwrap();
    b.event(note("D5", "/1").connector(Connector::Tie)).unwrap();
    let score = b.build().unwrap();
    assert_eq!(
        kinds(&score),
        vec![
            (Site::Event(mismatch), ProblemKind::TieMismatch),
            (Site::Event(to_rest), ProblemKind::TieToRest),
            (
                Site::Event(port),
                ProblemKind::ConnectorToRest(Connector::Port)
            ),
        ]
    );
}

#[test]
fn beat_positions_fall_inside_the_bar() {
    let (mut b, vn) = violin();
    b.event(note("C5", "/1")).unwrap();
    b.chord(f(3, 4), symbol("G")).unwrap();
    b.chord(f(1, 1), symbol("C")).unwrap();
    b.voice_dynamic(vn, 1, f(5, 4), Dynamic::P).unwrap();
    let cresc = b
        .open_span(
            SpanKind::Cresc,
            Anchor::Beat {
                bar: 0,
                offset: f(0, 1),
                scope: BeatScope::Voice {
                    staff: vn,
                    voice: 1,
                },
            },
        )
        .unwrap();
    b.close_span(
        cresc,
        Anchor::Beat {
            bar: 0,
            offset: f(9, 8),
            scope: BeatScope::Voice {
                staff: vn,
                voice: 1,
            },
        },
    )
    .unwrap();
    let score = b.build().unwrap();
    assert_eq!(
        kinds(&score),
        vec![
            (
                Site::Beat {
                    bar: 0,
                    line: BeatLine::Chords,
                    offset: f(1, 1)
                },
                ProblemKind::BeatOutsideBar { beat: f(5, 1) }
            ),
            (
                Site::Beat {
                    bar: 0,
                    line: BeatLine::Dyn {
                        staff: vn,
                        voice: 1
                    },
                    offset: f(5, 4)
                },
                ProblemKind::BeatOutsideBar { beat: f(6, 1) }
            ),
            (
                Site::Span {
                    index: 0,
                    end: true
                },
                ProblemKind::BeatOutsideBar { beat: f(11, 2) }
            ),
        ]
    );
}

#[test]
fn problems_print_without_source_text() {
    let (mut b, _) = violin();
    b.event(note("C5", "/2")).unwrap();
    let problems = validate(&b.build().unwrap());
    assert_eq!(
        problems[0].to_string(),
        "the voice lasts 1/2 of a whole note, but the bar lasts a whole note (meter=4/4)"
    );
}

#[test]
fn every_error_in_a_document_is_reported() {
    let errors = parse(concat!(
        "bar 1 key=C meter=4/4\n",
        "Vn: C5/4D5 E5/2\n",
        "\n",
        "bar 2\n",
        "Vn: C5/1 cresc)\n",
        "\n",
        "bar 3\n",
        "Vn: C5/2~ D5/2\n",
        "\n",
        "bar 4\n",
        "Vn: C5/2\n",
    ))
    .unwrap_err();
    let found: Vec<(usize, usize, Option<u32>, &str)> = errors
        .iter()
        .map(|e| (e.line, e.column, e.bar, e.token.as_str()))
        .collect();
    assert_eq!(
        found,
        vec![
            (2, 9, Some(1), "D5"),
            (5, 10, Some(2), "cresc)"),
            (8, 5, Some(3), "C5/2~"),
            (11, 1, Some(4), "Vn:"),
        ]
    );
    assert!(matches!(errors[0].kind, ErrorKind::NotSeparated));
    assert!(matches!(errors[1].kind, ErrorKind::SpanNotOpen("cresc")));
    assert!(matches!(
        &errors[2].kind,
        ErrorKind::Invalid(p) if p.kind == ProblemKind::TieMismatch
    ));
    assert!(matches!(
        &errors[3].kind,
        ErrorKind::Invalid(p) if matches!(p.kind, ProblemKind::WrongLength { .. })
    ));
}

#[test]
fn header_errors_have_no_bar() {
    let e = &parse("breve 0.3\ninstrument vn \"Violin\"\n").unwrap_err()[0];
    assert_eq!((e.bar, e.token.as_str()), (None, "vn"));
    assert!(e.to_string().starts_with("2:12: expected a name"));
}
