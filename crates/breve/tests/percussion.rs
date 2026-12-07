//! Unpitched percussion (section 7, story 119): read, printed, checked, drawn,
//! played and written as MusicXML.

use breve::model::*;
use breve::{ErrorKind, ProblemKind, parse, print, validate};

const KIT: &str = "breve 0.4

instrument Dr name=\"Drum Set\" clef=perc
instrument Tri name=\"Triangle\" clef=perc1
perc Dr B5x=splash
perc Tri B4=open-triangle

bar 1 key=C meter=4/4
Dr v1: G5x/8 G5x [C5 G5x] G5x G5x G5x [C5!ghost G5x] G5x!open
Dr v2: F4/4 r F4 F4
Tri: B4/2 B4

bar 2
Dr v1: A5x/4 E5/8 E5 D5 D5 [C5 B5x]/4
Dr v2: F4/4 r F4 r
Tri: B4/1
";

fn kit() -> Score {
    parse(KIT).unwrap_or_else(|e| panic!("{e:?}"))
}

fn first_error(text: &str) -> ErrorKind {
    parse(text).unwrap_err().remove(0).kind
}

fn hits(score: &Score, staff: &str) -> Vec<Vec<Hit>> {
    let staff = score.staff(staff).unwrap();
    score
        .events()
        .iter()
        .filter(|e| e.at.staff == staff)
        .filter_map(|e| match &e.kind {
            EventKind::Hit { hits, .. } => Some(hits.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_drum_set_reads_as_hits_with_their_sounds() {
    let score = kit();
    let dr = score.staff("Dr").unwrap();
    assert_eq!(score.percussion_clef(dr), Some(Clef::Perc));
    let all = hits(&score, "Dr");
    assert_eq!(all[0][0].place.to_string(), "G5x");
    assert_eq!(score.sound(dr, all[0][0].place), Some(Sound::ClosedHiHat));
    let ghost = &all[6];
    assert_eq!(ghost[0].place.to_string(), "C5");
    assert!(ghost[0].ghost && !ghost[1].ghost);
    assert!(all[7][0].open);
    let splash: Place = "B5x".parse().unwrap();
    assert_eq!(score.sound(dr, splash), Some(Sound::Splash));
    let tri = score.staff("Tri").unwrap();
    assert_eq!(
        score.sound(tri, "B4".parse().unwrap()),
        Some(Sound::OpenTriangle)
    );
    assert_eq!(
        score.sound(tri, "F4".parse().unwrap()),
        None,
        "a one-line staff has nothing fixed"
    );
    assert!(validate(&score).is_empty());
}

#[test]
fn it_prints_as_written() {
    assert_eq!(print(&kit()).unwrap(), KIT);
}

#[test]
fn a_fragment_states_its_added_sounds_after_its_clef() {
    let score = kit();
    let bar = breve::print_bars(&score, 2..=2).unwrap();
    assert!(
        bar.contains("Dr v1: <clef=perc> <B5x=splash> A5x/4"),
        "{bar}"
    );
    assert!(
        bar.contains("Tri: <clef=perc1> <B4=open-triangle> B4/1"),
        "{bar}"
    );
    let back = parse(&bar).unwrap();
    assert_eq!(print(&back).unwrap(), bar);
}

#[test]
fn a_fragment_without_its_added_sound_is_an_error_not_another_sound() {
    let text = "bar 1 key=C meter=4/4\nDr: <clef=perc> B5x/1\n";
    match first_error(text) {
        ErrorKind::NoSound { place, valid } => {
            assert_eq!(place, "B5x");
            assert!(valid.contains(&"G5x".to_owned()));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn places_take_no_accidental_and_name_the_place_meant() {
    let text = KIT.replace("G5x/8 G5x [C5", "Gx5/8 G5x [C5");
    assert_eq!(
        first_error(&text),
        ErrorKind::PercussionAccidental {
            found: "Gx5".into(),
            write: "G5x".into()
        }
    );
}

#[test]
fn what_only_percussion_has_is_refused_elsewhere() {
    let head = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=4/4\n";
    assert_eq!(
        first_error(&format!("{head}Vn: G5x/1\n")),
        ErrorKind::PercussionOnly("G5x".into())
    );
    assert_eq!(
        first_error(&format!("{head}Vn: G5/1!ghost\n")),
        ErrorKind::PercussionOnly("!ghost".into())
    );
}

#[test]
fn open_is_for_the_hi_hat_and_marks_one_note_of_a_chord() {
    let text = KIT.replace("G5x!open", "C5!open");
    assert_eq!(first_error(&text), ErrorKind::OpenOffHiHat("C5".into()));
    let text = KIT.replace("[C5!ghost G5x]", "[C5 G5x]!ghost");
    assert_eq!(
        first_error(&text),
        ErrorKind::PercussionMarkOnChord("!ghost".into())
    );
}

#[test]
fn the_drum_set_cannot_be_redefined_and_a_place_is_added_once() {
    let text = KIT.replace("perc Dr B5x=splash", "perc Dr A5x=china");
    assert!(matches!(
        first_error(&text),
        ErrorKind::Build(BuildError::FixedPlace(_))
    ));
    let text = KIT.replace("perc Dr B5x=splash", "perc Dr B5x=splash B5x=china");
    assert!(matches!(
        first_error(&text),
        ErrorKind::Build(BuildError::PlaceTwice(_))
    ));
    let text = KIT.replace("perc Dr B5x=splash", "perc Dr B5x=splosh");
    assert!(matches!(
        first_error(&text),
        ErrorKind::Unknown { what: "sound", .. }
    ));
}

#[test]
fn a_sound_is_stated_in_the_line_only_at_a_fragments_start() {
    let text = KIT.replace("Dr v1: A5x/4", "Dr v1: <C6=cowbell> A5x/4");
    assert_eq!(first_error(&text), ErrorKind::SoundNotAtStart);
    let fragment = "bar 1 key=C meter=4/4\nDr: <clef=perc> F4/2 <C6=cowbell> C6\n";
    assert_eq!(first_error(fragment), ErrorKind::SoundNotAtStart);
}

#[test]
fn validation_refuses_pitched_markings_on_percussion() {
    let refused = |text: &str| match first_error(text) {
        ErrorKind::Invalid(problem) => problem.kind,
        other => panic!("{other:?}"),
    };
    let gliss = KIT.replace("Tri: B4/2 B4", "Tri: B4/2~gliss B4");
    assert_eq!(refused(&gliss), ProblemKind::NotOnPercussion("~gliss"));
    let ottava = KIT.replace("Tri: B4/1", "Tri: 8va( B4/1 8va)");
    assert_eq!(refused(&ottava), ProblemKind::NotOnPercussion("8va("));
    assert!(validate(&kit()).is_empty());
}

#[test]
fn ties_join_hits_at_the_same_place() {
    let tied = KIT.replace("Tri: B4/2 B4", "Tri: B4/2~ B4");
    assert!(validate(&parse(&tied).unwrap()).is_empty());
}

#[test]
fn transposing_leaves_hits_where_they_are() {
    let score = kit();
    let up: Interval = "+M2".parse().unwrap();
    let moved =
        breve::transpose::transpose(&score, up, &breve::transpose::Selection::all()).unwrap();
    assert_eq!(hits(&moved, "Dr"), hits(&score, "Dr"));
}

#[test]
fn mei_draws_places_noteheads_ghosts_and_open_hi_hats() {
    let mei = breve::mei::write(&kit());
    assert!(mei.contains("clef.shape=\"perc\""), "{mei}");
    assert!(mei.contains("lines=\"1\""));
    assert!(mei.contains("loc=\"9\" head.shape=\"x\""));
    assert!(mei.contains("head.mod=\"paren\""));
    assert!(mei.contains("artic=\"open\""));
}

#[test]
fn midi_plays_hits_on_channel_10_as_general_midi_sounds() {
    let score = kit();
    let performance = breve::midi::perform(&score, &Default::default());
    let dr = &performance.staves[0];
    assert!(dr.percussion && dr.programs.is_empty());
    let keys: Vec<u8> = dr.notes.iter().map(|n| n.key).collect();
    for key in [42, 38, 46, 36, 49, 55, 50, 48] {
        assert!(keys.contains(&key), "{key} in {keys:?}");
    }
    let snare = |n: usize| dr.notes.iter().filter(|x| x.key == 38).nth(n).unwrap();
    assert!(
        snare(1).velocity < snare(0).velocity,
        "the ghost note is softer"
    );
    let tri = &performance.staves[1];
    assert!(tri.notes.iter().all(|n| n.key == 81));
    let file = breve::midi::write(&score, &Default::default());
    let smf = midly::Smf::parse(&file).unwrap();
    let on_ten = smf.tracks.iter().flatten().any(|e| {
        matches!(e.kind, midly::TrackEventKind::Midi { channel, message: midly::MidiMessage::NoteOn { .. } } if channel == 9)
    });
    assert!(on_ten);
}

#[test]
fn musicxml_writes_unpitched_notes_with_their_instruments() {
    let xml = breve::musicxml::write(&kit());
    assert!(xml.contains("<sign>percussion</sign>"), "{xml}");
    assert!(xml.contains("<staff-lines>1</staff-lines>"));
    assert!(xml.contains("<display-step>G</display-step>"));
    assert!(xml.contains("<notehead>x</notehead>"));
    assert!(xml.contains("<notehead parentheses=\"yes\">normal</notehead>"));
    assert!(xml.contains("<midi-unpitched>43</midi-unpitched>"));
    assert!(xml.contains("<midi-channel>10</midi-channel>"));
    assert!(xml.contains("<instrument id=\"Dr-I42\"/>"));
    assert!(xml.contains("<open/>"));
}

#[test]
fn an_edit_keeps_the_sounds_a_score_adds() {
    let score = kit();
    let bar = breve::print_bars(&score, 2..=2).unwrap();
    let range = BarRange {
        movement: 1,
        bars: 2..=2,
    };
    let edited =
        breve::edit::replace(&score, &range, &[], &bar).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(print(&edited.score).unwrap(), KIT);
}
