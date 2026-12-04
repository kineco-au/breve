mod common;

use std::fs;
use std::path::PathBuf;

use breve::model::*;
use breve::{ErrorKind, ParseError, parse};
use common::*;

fn fixtures(dir: &str) -> Vec<(String, String)> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(dir);
    let mut files: Vec<_> = fs::read_dir(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "breve"))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read_to_string(&p).unwrap())
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no fixtures in {dir}");
    files
}

fn fixture(dir: &str, name: &str) -> String {
    fixtures(dir)
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no fixture {dir}/{name}"))
        .1
}

fn ok(text: &str) -> Score {
    parse(text).unwrap_or_else(|errors| {
        let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
        panic!("{}\n{text}", shown.join("\n"))
    })
}

fn errors(text: &str) -> Vec<ParseError> {
    parse(text).expect_err("expected errors")
}

fn events<'a>(score: &'a Score, bar: usize, staff: &str, voice: u8) -> Vec<&'a Event> {
    let staff = score.staff(staff).unwrap();
    score.bars()[bar]
        .voice(staff, voice)
        .unwrap()
        .events()
        .into_iter()
        .map(|id| score.event(id))
        .collect()
}

#[test]
fn every_spec_example_parses() {
    for (name, text) in fixtures("spec") {
        assert!(parse(&text).is_ok(), "{name}: {:?}", parse(&text).err());
    }
}

#[test]
fn canonical_forms_parse_to_the_same_score() {
    for (name, text) in fixtures("spec") {
        let canonical = fixture("canonical", &name);
        assert_eq!(ok(&text), ok(&canonical), "{name}");
    }
}

#[test]
fn section_19_matches_the_score_built_by_hand() {
    assert_eq!(ok(&fixture("spec", "section-19-1.breve")), section_19());
}

#[test]
fn section_4_header() {
    let score = ok(&fixture("spec", "section-04-1.breve"));
    let header = score.header().unwrap();
    assert_eq!(header.title.as_deref(), Some("Sonatina"));
    assert_eq!(header.composer.as_deref(), Some("A. Composer"));
    let shorts: Vec<&str> = score
        .instruments()
        .iter()
        .map(|i| i.short.as_str())
        .collect();
    assert_eq!(shorts, vec!["Fl", "Vn", "Pf", "Vc"]);
    assert_eq!(score.staves().len(), 5);
    assert_eq!(
        score.staves()[score.staff("Vc").unwrap().index()].clef,
        Some(Clef::Bass)
    );
    assert!(score.bars().is_empty());
}

#[test]
fn section_5_fragment_infers_its_staves() {
    let score = ok(&fixture("spec", "section-05-1.breve"));
    assert!(score.is_fragment());
    let order = ["Vn", "Pf.R", "Pf.L"].map(|l| score.staff(l).unwrap().index());
    assert_eq!(order, [0, 1, 2]);
    assert_eq!(score.instruments().len(), 2);
    assert_eq!(score.instruments()[1].name, None);
    let vn = events(&score, 0, "Vn", 1);
    assert_eq!(vn[0].dynamic, Some(Dynamic::Mp));
    assert_eq!(vn[0].marks, vec![Mark::Tr]);
    assert_eq!(vn[2].kind.duration().unwrap().to_string(), "/4");
    assert_eq!(score.bars()[0].chords[1].0, f(1, 2));
}

#[test]
fn section_5_pickup() {
    let score = ok(&fixture("spec", "section-05-3.breve"));
    assert_eq!(score.bars()[0].number, 0);
    assert_eq!(score.bars()[0].length(), f(1, 4));
    assert_eq!(score.bars()[1].len, None);
    assert_eq!(score.bars()[1].key.to_string(), "G");
    assert_eq!(score.bars()[1].length(), f(3, 4));
}

#[test]
fn section_6_voices() {
    let score = ok(&fixture("spec", "section-06-1.breve"));
    let v1 = events(&score, 0, "Pf.R", 1);
    assert!(matches!(v1[0].kind, EventKind::Spacer(_)));
    assert_eq!(v1[1].kind.duration().unwrap().to_string(), "/2");
    let v2 = events(&score, 0, "Pf.R", 2);
    assert!(matches!(&v2[0].kind, EventKind::Chord { pitches, .. } if pitches.len() == 3));
}

#[test]
fn section_12_tuplets() {
    let score = ok(&fixture("spec", "section-12-1.breve"));
    let staff = score.staff("Vn").unwrap();
    let voice = score.bars()[0].voice(staff, 1).unwrap();
    let ratios: Vec<(u32, u32)> = voice
        .items
        .iter()
        .filter_map(|i| match i {
            VoiceItem::Tuplet(t) => Some((t.actual, t.normal)),
            _ => None,
        })
        .collect();
    assert_eq!(ratios, vec![(3, 2), (5, 4)]);
    let timing = score.timing();
    let total = voice
        .events()
        .into_iter()
        .fold(Fraction::ZERO, |acc, id| acc + timing.event(id).length);
    assert_eq!(total, Fraction::ONE);
}

#[test]
fn section_15_tempo_spans_and_positions() {
    let score = ok(&fixture("spec", "section-15-1.breve"));
    let rit = &score.spans()[0];
    assert_eq!(rit.kind, SpanKind::Rit { to: Some(56) });
    assert_eq!(
        rit.start,
        Anchor::Beat {
            bar: 0,
            offset: f(1, 2),
            scope: BeatScope::Score
        }
    );
    assert_eq!(
        rit.end,
        Some(Anchor::Beat {
            bar: 2,
            offset: f(0, 1),
            scope: BeatScope::Score
        })
    );
    assert_eq!(score.bars()[1].tempo, vec![(f(3, 4), TempoItem::Fermata)]);
}

#[test]
fn section_15_dyn_lines() {
    let score = ok(&fixture("spec", "section-15-2.breve"));
    let vn = score.staff("Vn").unwrap();
    let scope = BeatScope::Voice {
        staff: vn,
        voice: 1,
    };
    assert_eq!(
        score.bars()[0].voice(vn, 1).unwrap().dynamics,
        vec![(f(0, 1), Dynamic::P)]
    );
    let kinds: Vec<_> = score
        .spans()
        .iter()
        .map(|s| (s.kind, Some(s.start), s.end))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (
                SpanKind::Cresc,
                Some(Anchor::Beat {
                    bar: 0,
                    offset: f(0, 1),
                    scope
                }),
                Some(Anchor::Beat {
                    bar: 0,
                    offset: f(1, 2),
                    scope
                })
            ),
            (
                SpanKind::Dim,
                Some(Anchor::Beat {
                    bar: 0,
                    offset: f(1, 2),
                    scope
                }),
                Some(Anchor::Beat {
                    bar: 1,
                    offset: f(0, 1),
                    scope
                })
            ),
        ]
    );
    assert!(matches!(
        events(&score, 1, "Vn", 1)[0].kind,
        EventKind::BarRest
    ));
}

#[test]
fn invalid_fixtures_fail_with_the_message_they_expect() {
    let mut wrong = Vec::new();
    for (name, text) in fixtures("invalid") {
        let expect = text
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("% expect "))
            .unwrap_or_else(|| panic!("{name} has no % expect line"));
        let shown: Vec<String> = errors(&text).iter().map(ToString::to_string).collect();
        if shown != vec![expect.to_owned()] {
            wrong.push(format!("{name}\n  expect {expect}\n  got    {shown:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_bad_line_is_reported() {
    let errors = errors("bar 1 key=C meter=4/4\nVn: C5/4D5\nVa: !acc C5/1\nVc: C5/1\n");
    let lines: Vec<usize> = errors.iter().map(|e| e.line).collect();
    assert_eq!(lines, vec![2, 3]);
}

#[test]
fn sticky_durations_through_tuplets_and_grace_groups() {
    let score = ok("bar 1 key=C meter=4/4\nVn: C5/8 3{D5 E5 F5} {G5/16 A5} B5 r C6/4.\n");
    let durations: Vec<String> = events(&score, 0, "Vn", 1)
        .iter()
        .map(|e| e.kind.duration().unwrap().to_string())
        .collect();
    assert_eq!(
        durations,
        vec!["/8", "/8", "/8", "/8", "/16", "/16", "/8", "/8", "/4."]
    );
    assert_eq!(
        errors("bar 1 key=C meter=4/4\nVn: C5\n")[0].kind,
        ErrorKind::MissingDuration
    );
    assert_eq!(
        errors("bar 1 key=C meter=4/4\nVn: C5/4 {D5} E5\n")[0].kind,
        ErrorKind::MissingDuration
    );
}

#[test]
fn dynamics_and_text_start_at_the_next_event() {
    let score = ok("bar 1 key=C meter=4/4\nVn: <f> ^\"solo\" 3{C5/8 D5 E5} <p> {F5/16} G5/2.\n");
    let vn = events(&score, 0, "Vn", 1);
    assert_eq!(vn[0].dynamic, Some(Dynamic::F));
    assert_eq!(vn[0].texts, vec![Text::placed("solo", Placement::Above)]);
    assert_eq!(vn[3].dynamic, Some(Dynamic::P));
    assert_eq!(vn[4].dynamic, None);
    assert_eq!(
        errors("bar 1 key=C meter=4/4\nVn: C5/1 <p>\n")[0].kind,
        ErrorKind::NothingToStart
    );
}

#[test]
fn spans_cross_bars_and_nest() {
    let score = ok(concat!(
        "bar 1 key=C meter=4/4\n",
        "Vn: (C5/4 (D5 E5) F5 cresc(\n",
        "bar 2\n",
        "Vn: G5/2 cresc) A5)\n",
    ));
    let spans = score.spans();
    assert_eq!(spans.len(), 3);
    let pitch = |a: Option<Anchor>| match a {
        Some(Anchor::Event(id)) => match &score.event(id).kind {
            EventKind::Note { pitch, .. } => pitch.to_string(),
            _ => panic!(),
        },
        other => panic!("{other:?}"),
    };
    assert_eq!(
        (pitch(Some(spans[0].start)), pitch(spans[0].end)),
        ("C5".into(), "A5".into())
    );
    assert_eq!(
        (pitch(Some(spans[1].start)), pitch(spans[1].end)),
        ("D5".into(), "E5".into())
    );
    assert_eq!(spans[2].kind, SpanKind::Cresc);
    assert_eq!(
        (pitch(Some(spans[2].start)), pitch(spans[2].end)),
        ("G5".into(), "G5".into())
    );
}

#[test]
fn span_errors() {
    let e = |s: &str| {
        errors(&format!("bar 1 key=C meter=4/4\n{s}\n"))[0]
            .kind
            .clone()
    };
    assert_eq!(e("Vn: C5/1 cresc)"), ErrorKind::SpanNotOpen("cresc"));
    assert_eq!(e("Vn: C5/1)"), ErrorKind::SpanNotOpen("slur"));
    assert_eq!(e("Vn: C5/1 dim("), ErrorKind::SpanNeverStarted("dim"));
    assert_eq!(e("tempo: @1 rit)"), ErrorKind::SpanNotOpen("rit"));
    assert_eq!(
        e("Vn: cresc( C5/1\nVn dyn: @3 cresc)"),
        ErrorKind::SpanNotOpen("cresc")
    );
}

#[test]
fn an_unclosed_span_has_no_end() {
    let score = ok("bar 1 key=C meter=4/4\nVn: ped( C5/1\n");
    assert_eq!(score.spans()[0].end, None);
}

#[test]
fn structure_errors() {
    let kind = |s: &str| errors(s)[0].kind.clone();
    assert_eq!(kind("bar 1 meter=4/4\nVn: C5/1\n"), ErrorKind::MissingKey);
    assert_eq!(kind("bar 1 key=C\nVn: C5/1\n"), ErrorKind::MissingMeter);
    assert_eq!(
        kind("bar 1 key=C meter=4/4\nVn: C5/1\nVn: D5/1\n"),
        ErrorKind::DuplicateLine("Vn v1".into())
    );
    assert_eq!(
        kind("Vn: C5/1\nbar 1 key=C meter=4/4\n"),
        ErrorKind::ContentBeforeBar
    );
    assert_eq!(
        kind("bar 1 key=C meter=4/4\ntitle \"Late\"\n"),
        ErrorKind::HeaderAfterBar
    );
    assert_eq!(kind("title \"T\"\n"), ErrorKind::HeaderWithoutVersion);
    assert_eq!(
        kind(
            "breve 0.3\ninstrument Vn name=\"Violin\" clef=treble\nbar 1 key=C meter=4/4\nVa: C4/1\n"
        ),
        ErrorKind::UnknownStaff {
            label: "Va".into(),
            declared: vec!["Vn".into()]
        }
    );
    assert_eq!(
        kind("bar 1 key=C meter=4/4\nPf: C4/1\nPf.R: C5/1\n"),
        ErrorKind::MixedStaves("Pf".into())
    );
}

#[test]
fn key_and_meter_carry_forward_and_change() {
    let score = ok("bar 1 key=C meter=4/4\nVn: R\nbar 2 meter=3/4\nVn: R\nbar 3 key=Bbm\nVn: R\n");
    let sigs: Vec<(String, String)> = score
        .bars()
        .iter()
        .map(|b| (b.key.to_string(), b.meter.to_string()))
        .collect();
    assert_eq!(
        sigs,
        vec![
            ("C".into(), "4/4".into()),
            ("C".into(), "3/4".into()),
            ("Bbm".into(), "3/4".into())
        ]
    );
}

#[test]
/// Items are kept in beat order, whatever order they were written in.
fn positions_use_the_meter_in_force() {
    let score = ok("bar 1 key=C meter=6/8\nchords: @4 G @2.5 C @1+1/3 D\n");
    let offsets: Vec<Fraction> = score.bars()[0].chords.iter().map(|(o, _)| *o).collect();
    assert_eq!(offsets, vec![f(1, 24), f(3, 16), f(3, 8)]);
}

#[test]
fn comments_and_blank_lines_are_ignored() {
    let score = ok("% a fragment\n\nbar 1 key=C meter=4/4  % first\nVn: C5/1 % whole\n\n");
    assert_eq!(score.events().len(), 1);
}

#[test]
fn continuation_markers_in_fragments() {
    let score = ok(concat!(
        "bar 11 key=D meter=4/4\n",
        "tempo: @1 ...rit( to=56 @4 !ferm\n",
        "Vn: ...cresc( ...(~F#5/2. cresc) <f> E5/4)\n",
        "Vn dyn: @1 ...dim( @3 dim)\n",
    ));
    let vn = score.staff("Vn").unwrap();
    let starts: Vec<Anchor> = score.spans().iter().map(|s| s.start).collect();
    assert_eq!(
        starts,
        vec![
            Anchor::Before(SpanLine::Tempo),
            Anchor::Before(SpanLine::Notes {
                staff: vn,
                voice: 1
            }),
            Anchor::Before(SpanLine::Notes {
                staff: vn,
                voice: 1
            }),
            Anchor::Before(SpanLine::Dyn {
                staff: vn,
                voice: 1
            }),
        ]
    );
    assert_eq!(score.spans()[0].kind, SpanKind::Rit { to: Some(56) });
    assert!(score.events()[0].tied_in);
    assert!(!score.events()[1].tied_in);
}

#[test]
fn continuation_markers_only_start_a_fragment() {
    let kind = |s: &str| errors(s)[0].kind.clone();
    let full = "breve 0.3\ninstrument Vn name=\"Violin\" clef=treble\n";
    assert_eq!(
        kind(&format!(
            "{full}bar 1 key=C meter=4/4\nVn: ...cresc( C5/1 cresc)\n"
        )),
        ErrorKind::ContinuedInFullScore
    );
    assert_eq!(
        kind(&format!("{full}bar 1 key=C meter=4/4\nVn: ~C5/1\n")),
        ErrorKind::ContinuedInFullScore
    );
    assert_eq!(
        kind("bar 1 key=C meter=4/4\nVn: C5/1\nbar 2\nVn: ~C5/1\n"),
        ErrorKind::ContinuedNotFirst
    );
    assert_eq!(
        kind("bar 1 key=C meter=4/4\nVn: C5/2 ...ped( D5 ped)\n"),
        ErrorKind::ContinuedNotFirst
    );
    assert_eq!(
        kind("bar 1 key=C meter=4/4\ntempo: @2 ...rit(\nVn: C5/1\n"),
        ErrorKind::ContinuedNotFirst
    );
    assert_eq!(
        kind("bar 1 key=C meter=4/4\nVn: C5/1\nbar 2\nVn dyn: @1 ...dim(\nVn: C5/1\n"),
        ErrorKind::ContinuedNotFirst
    );
    assert!(matches!(
        kind("bar 1 key=C meter=4/4\nVn: ~r/1\n"),
        ErrorKind::Build(BuildError::NotFirstEvent)
    ));
}

#[test]
fn chord_pitches_are_kept_in_ascending_order() {
    let score = ok("bar 1 key=C meter=4/4\nVn: [G4 C4 E4]/1\n");
    match &score.events()[0].kind {
        EventKind::Chord { pitches, .. } => {
            let names: Vec<String> = pitches.iter().map(ToString::to_string).collect();
            assert_eq!(names, vec!["C4", "E4", "G4"]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn clef_changes_keep_one_form() {
    let full = "breve 0.3\ninstrument Vc name=\"Cello\" clef=bass\nbar 1 key=C meter=4/4\n";
    let score = ok(&format!(
        "{full}Vc: <clef=bass> C3/4 <tenor> D4 <clef=tenor> E4 F4\n"
    ));
    let vc = score.staff("Vc").unwrap();
    let markers: Vec<&VoiceItem> = score.bars()[0]
        .voice(vc, 1)
        .unwrap()
        .items
        .iter()
        .filter(|i| matches!(i, VoiceItem::Marker(_)))
        .collect();
    assert_eq!(markers, vec![&VoiceItem::Marker(Marker::Clef(Clef::Tenor))]);
    let fragment = ok("bar 1 key=C meter=4/4\nVc: <clef=bass> C3/1\n");
    assert!(matches!(
        fragment.bars()[0].voices[0].items[0],
        VoiceItem::Marker(Marker::Clef(Clef::Bass))
    ));
    assert_eq!(fragment.staves()[0].clef, None);
}

#[test]
fn a_clef_is_changed_in_voice_1() {
    let e = &errors("bar 1 key=C meter=4/4\nPf v1: C4/1\nPf v2: <clef=bass> C3/1\n")[0];
    assert_eq!(
        (e.line, e.column, e.kind.clone()),
        (3, 8, ErrorKind::ClefNotInVoice1)
    );
}

#[test]
fn changes_hold_until_changed_and_sit_beside_events() {
    let score = ok("bar 1 key=C meter=4/4\nVc: <pizz> C3/4 <pizz> E3 <breath> G3 <arco> C4\n");
    let markers: Vec<Marker> = score.bars()[0].voices[0]
        .items
        .iter()
        .filter_map(|i| match i {
            VoiceItem::Marker(m) => Some(*m),
            _ => None,
        })
        .collect();
    assert_eq!(
        markers,
        vec![
            Marker::Technique(Technique::Pizz),
            Marker::Breath,
            Marker::Technique(Technique::Arco)
        ]
    );
    let kind = |s: &str| {
        errors(&format!("bar 1 key=C meter=4/4\n{s}\n"))[0]
            .kind
            .clone()
    };
    assert_eq!(kind("Vc: <breath> C3/1"), ErrorKind::NothingBefore);
    assert_eq!(kind("Vc: C3/1 <pizz>"), ErrorKind::NothingToStart);
}

#[test]
fn notes_cross_only_to_their_own_instruments_staves() {
    let head = "breve 0.3\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\ninstrument Vc name=\"Cello\" clef=bass\nbar 1 key=C meter=4/4\n";
    let score = ok(&format!(
        "{head}Pf.R: C5/2 <staff=Pf.L> C3 \nPf.L: R\nVc: R\n"
    ));
    let l = score.staff("Pf.L").unwrap();
    assert!(
        score.bars()[0].voices[0]
            .items
            .contains(&VoiceItem::Marker(Marker::Staff(l)))
    );
    let e = &errors(&format!("{head}Pf.R: C5/2 <staff=Vc> C3\nPf.L: R\nVc: R\n"))[0];
    assert_eq!(e.kind, ErrorKind::StaffOfAnotherInstrument("Vc".into()));
}

#[test]
fn groups_join_neighbours() {
    let head = "breve 0.3\ninstrument Fl name=\"Flute\"\ninstrument Ob name=\"Oboe\"\ninstrument Vn name=\"Violin\"\ninstrument Vc name=\"Cello\"\n";
    let score = ok(&format!("{head}subgroup Fl Ob\ngroup Fl Ob Vn\n"));
    let groups: Vec<(GroupLevel, std::ops::Range<usize>)> = score
        .groups()
        .iter()
        .map(|g| (g.level, g.instruments.clone()))
        .collect();
    assert_eq!(
        groups,
        vec![(GroupLevel::Group, 0..3), (GroupLevel::Subgroup, 0..2)]
    );
    let kind = |s: &str| errors(&format!("{head}{s}\n"))[0].kind.clone();
    assert_eq!(
        kind("group Fl"),
        ErrorKind::Build(BuildError::GroupTooSmall)
    );
    assert_eq!(
        kind("group Fl Vn"),
        ErrorKind::Build(BuildError::GroupNotNeighbours)
    );
    assert_eq!(
        kind("group Ob Fl"),
        ErrorKind::Build(BuildError::GroupNotNeighbours)
    );
    assert_eq!(
        kind("group Fl Ob\ngroup Ob Vn"),
        ErrorKind::Build(BuildError::GroupsOverlap)
    );
    assert_eq!(
        kind("subgroup Vn Vc"),
        ErrorKind::Build(BuildError::SubgroupOutsideGroup)
    );
    let e = &errors(&format!("{head}group Fl Hn\n"))[0];
    assert_eq!(
        (e.column, e.kind.clone()),
        (
            10,
            ErrorKind::Build(BuildError::UnknownInstrument("Hn".into()))
        )
    );
}

#[test]
fn instruments_say_what_they_sound_at() {
    let score = ok(
        "breve 0.3\ninstrument Cl name=\"Clarinet\" sounds=-M2\nbar 1 key=C meter=4/4\nCl: C5/1\n",
    );
    let sounds = score.instruments()[0].sounds.unwrap();
    assert_eq!((sounds.steps(), sounds.semitones()), (-1, -2));
    let e = &errors("breve 0.3\ninstrument Cl name=\"Clarinet\" sounds=-M5\n")[0];
    assert_eq!(e.column, 38);
    assert!(
        e.kind.to_string().contains("an interval such as -M2"),
        "{}",
        e.kind
    );
}

#[test]
fn syllables_go_to_notes_that_take_them() {
    let score = ok(concat!(
        "bar 1 key=C meter=4/4\n",
        "Sop: C5/4 r {D5/8} E5/4~ E5\n",
        "Sop lyrics: Twin- kle\n",
        "Sop lyrics 2: \"New York\" _\n",
        "\n",
        "bar 2\n",
        "Sop: E5/2~ E5\n",
        "Sop lyrics: star\n",
    ));
    let lyrics: Vec<Vec<(u8, Lyric)>> = score
        .events()
        .iter()
        .filter(|e| e.kind.is_sounding())
        .map(|e| e.lyrics.clone())
        .collect();
    let syl = |text: &str, joined| Lyric::Syllable {
        text: text.into(),
        joined,
    };
    assert_eq!(
        lyrics,
        vec![
            vec![(1, syl("Twin", true)), (2, syl("New York", false))],
            vec![],
            vec![(1, syl("kle", false)), (2, Lyric::Hold)],
            vec![],
            vec![(1, syl("star", false))],
            vec![],
        ]
    );
    let kind = |s: &str| {
        errors(&format!("bar 1 key=C meter=4/4\n{s}\n"))[0]
            .kind
            .clone()
    };
    assert_eq!(
        kind("Sop: C5/2 D5\nSop lyrics: la"),
        ErrorKind::LyricCount {
            verse: 1,
            syllables: 1,
            notes: 2
        }
    );
    assert_eq!(
        kind("Sop lyrics: la\nSop: C5/1"),
        ErrorKind::LyricsWithoutNotes
    );
}

#[test]
fn bar_lines_carry_the_form() {
    let score = ok(&std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/spec/section-05-4.breve"),
    )
    .unwrap());
    let form = |n: usize| score.bars()[n].form.clone();
    assert_eq!(form(0).rehearsal.as_deref(), Some("A"));
    assert_eq!(form(1).barline, Some(Barline::Double));
    assert!(form(2).repeat_start && form(2).label == Some(JumpLabel::Segno));
    assert_eq!(form(5).passes, vec![1..=1]);
    assert_eq!(
        (form(5).repeat_end, form(10).repeat_end),
        (Some(2), Some(3))
    );
    assert_eq!(
        form(8).jump,
        Some(Jump {
            target: JumpTarget::Segno,
            then: Some(Exit::Coda),
            retake: false
        })
    );
    let head = "breve 0.3\ninstrument Vn name=\"Violin\"\n";
    let message = |s: &str| {
        let e = &errors(&format!("{head}{s}"))[0];
        format!("{}:{} {}", e.line, e.column, e.kind)
    };
    assert_eq!(
        message("bar 1 key=C meter=4/4 repeat=end repeats=3\nVn: C5/1\n"),
        "3:34 repeats= stands for repeat=end: write one or the other"
    );
    assert_eq!(
        message("bar 1 key=C meter=4/4 then=fine\nVn: C5/1\n"),
        "3:23 then= and retake= go with goto="
    );
    assert!(message("bar 1 key=C meter=4/4 passes=2-1\nVn: C5/1\n").contains("passes such as"));
    assert!(message("bar 1 key=C meter=4/4 repeats=2\nVn: C5/1\n").contains("3 or more"));
    for (text, expected) in [
        (
            "bar 1 key=C meter=4/4 repeat=start\nVn: C5/1\nbar 2 repeat=start\nVn: C5/1\nbar 3 repeat=end\nVn: C5/1\n",
            "5:1 repeats do not nest",
        ),
        (
            "bar 1 key=C meter=4/4 repeat=start\nVn: C5/1\n",
            "3:1 a repeat=start with no end",
        ),
        (
            "bar 1 key=C meter=4/4 repeat=end passes=1\nVn: C5/1\nbar 2 passes=3\nVn: C5/1\n",
            "3:1 endings follow a repeat",
        ),
        (
            "bar 1 key=C meter=4/4 repeats=3 passes=1\nVn: C5/1\nbar 2 passes=2\nVn: C5/1\n",
            "3:1 repeats= cannot count",
        ),
        (
            "bar 1 key=C meter=4/4 goto=segno\nVn: C5/1\n",
            "3:1 no label=segno before",
        ),
        (
            "bar 1 key=C meter=4/4 label=segno\nVn: C5/1\nbar 2 goto=segno then=coda\nVn: C5/1\n",
            "5:1 then=coda needs exit=coda",
        ),
        (
            "bar 1 key=C meter=4/4 repeat=end barline=final\nVn: C5/1\n",
            "3:1 a bar ending a repeat",
        ),
        (
            "bar 1 key=C meter=4/4 repeat=start\nVn: C5/1\nbar 2 repeat=end passes=1\nVn: C5/1\nbar 3 repeat=start passes=2\nVn: C5/1\nbar 4 repeat=end\nVn: C5/1\n",
            "7:1 repeats do not nest",
        ),
    ] {
        assert!(message(text).starts_with(expected), "{}", message(text));
    }
    assert!(breve::parse("bar 1 key=C meter=4/4 repeat=start\nVn: C5/1\n").is_ok());
}

#[test]
fn instruments_are_named_with_attributes() {
    let score = ok(
        "breve 0.3\ninstrument Vn name=\"Violin I\" abbr=\"Vln. I\" clef=treble\nbar 1 key=C meter=4/4\nVn: C5/1\n",
    );
    let vn = &score.instruments()[0];
    assert_eq!(
        (vn.name.as_deref(), vn.abbr.as_deref()),
        (Some("Violin I"), Some("Vln. I"))
    );
    let message = |text: &str| {
        let e = &errors(text)[0];
        format!("{}:{} {}", e.line, e.column, e.kind)
    };
    assert_eq!(
        message("breve 0.3\ninstrument Vn clef=treble\nbar 1 key=C meter=4/4\nVn: C5/1\n"),
        "2:1 instrument Vn has no name=; a full score names every instrument"
    );
    assert_eq!(
        message("breve 0.3\ninstrument Vn \"Violin\"\n"),
        "2:15 an instrument's full name is an attribute: write name=\"Violin\""
    );
}

#[test]
fn movements_restart_bar_numbers() {
    let score = ok(&fixture("spec", "section-05-2.breve"));
    let m = score.movements();
    assert_eq!(m.len(), 2);
    assert_eq!(
        (m[0].number, m[0].title.as_deref(), m[0].bars.clone()),
        (1, Some("Allegro"), 0..1)
    );
    assert_eq!(
        (m[1].number, m[1].title.as_deref(), m[1].bars.clone()),
        (2, Some("Andante"), 1..2)
    );
    assert_eq!(score.bar_at(2, 1), Some(1));
    assert_eq!(score.bar_at(1, 1), Some(0));
    assert_eq!(score.bars()[1].meter.to_string(), "3/4");
    let text = fixture("spec", "section-05-2.breve");
    let fragment = breve::print_range(&score, 2, 1..=1).unwrap();
    assert_eq!(
        fragment,
        "movement 2 \"Andante\"\n\nbar 1 key=G meter=3/4\nVn: <clef=treble> G4/2.\n"
    );
    let reread = ok(&fragment);
    assert_eq!(reread.movements()[0].number, 2);
    assert!(
        breve::print(&ok(&text))
            .unwrap()
            .contains("\n\nmovement 2 \"Andante\"\n\nbar 1 key=G meter=3/4\n")
    );
}

#[test]
fn movement_errors() {
    let head = "breve 0.3\ninstrument Vn name=\"Violin\"\n";
    let message = |s: &str| {
        let e = &errors(&format!("{head}{s}"))[0];
        format!("{}:{} {}", e.line, e.column, e.kind)
    };
    assert_eq!(
        message("movement 2\nbar 1 key=C meter=4/4\nVn: C5/1\n"),
        "3:10 movement 2 where movement 1 comes next"
    );
    assert!(
        message("movement 1\nbar 1 key=C meter=4/4\nVn: C5/1\nmovement 2\nbar 1\nVn: C5/1\n")
            .contains("key")
    );
    assert!(
        message("movement 1\nbar 1 key=C meter=4/4\nVn: C5/1~\nmovement 2\nbar 1 key=C meter=4/4\nVn: C5/1\n")
            .contains("in the movement they start in")
    );
    assert!(
        message("movement 1\nVn: C5/1\nbar 1 key=C meter=4/4\nVn: C5/1\n")
            .contains("before the first bar")
            || message("movement 1\nVn: C5/1\nbar 1 key=C meter=4/4\nVn: C5/1\n")
                .contains("content line")
    );
    let fragment = errors(
        "movement 1\nbar 1 key=C meter=4/4\nVn: C5/1\nmovement 2\nbar 1 key=C meter=4/4\nVn: C5/1\n",
    );
    assert!(fragment[0].kind.to_string().contains("one movement"));
    assert!(ok(&format!("{head}movement 1\nbar 3 key=C meter=4/4\nVn: C5/1\nmovement 2\nbar 0 key=C meter=4/4 len=1/4\nVn: C5/4\nbar 1\nVn: C5/1\n")).movements().len() == 2);
}
