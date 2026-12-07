//! A Standard MIDI File read as Breve (story 031): round trips through story
//! 030's writer, expected Breve for real files, and the reading rules.

use std::fs;
use std::path::PathBuf;

use breve::midi::{self, MidiOptions, ReadError, ReadOptions};
use breve::model::Fraction;
use breve::{parse, print};
use midly::num::{u4, u7, u15, u28};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &str, ext: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root().join(dir)) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == ext))
        .collect();
    out.sort();
    out
}

fn read(bytes: &[u8]) -> String {
    print(&midi::read(bytes, &ReadOptions::default()).unwrap().score).unwrap()
}

#[test]
fn written_files_read_back_as_the_same_breve() {
    let mut wrong = Vec::new();
    for path in files("tests/fixtures/midi/roundtrip", "breve") {
        let text = fs::read_to_string(&path).unwrap();
        let score = parse(&text).unwrap();
        let expected = print(&score).unwrap();
        let got = read(&midi::write(&score, &MidiOptions::default()));
        if got != expected {
            wrong.push(format!("{}:\n{got}", path.display()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `BREVE_BLESS=1` writes each file's expected Breve from what is read.
#[test]
fn real_files_read_as_their_expected_breve() {
    let bless = std::env::var("BREVE_BLESS").is_ok_and(|v| v == "1");
    let mut wrong = Vec::new();
    for path in files("tests/fixtures/midi/read", "mid") {
        let import = midi::read(&fs::read(&path).unwrap(), &ReadOptions::default())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let mut got = String::new();
        for s in &import.skipped {
            got.push_str(&format!(
                "% skipped: {}{}{}\n",
                s.element,
                s.bar.map(|b| format!(", bar {b}")).unwrap_or_default(),
                s.staff
                    .as_ref()
                    .map(|s| format!(", {s}"))
                    .unwrap_or_default()
            ));
        }
        got.push_str(&print(&import.score).unwrap());
        parse(&got).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        let expected = path.with_extension("breve");
        if bless {
            fs::write(&expected, &got).unwrap();
        } else if fs::read_to_string(&expected).ok().as_deref() != Some(got.as_str()) {
            wrong.push(path.display().to_string());
        }
    }
    assert!(wrong.is_empty(), "expected Breve differs: {wrong:?}");
}

/// A file built by hand: `(tick, event)` per track, at 480 ticks per quarter.
fn smf(format: Format, tracks: Vec<Vec<(u32, TrackEventKind<'static>)>>) -> Vec<u8> {
    let tracks = tracks
        .into_iter()
        .map(|mut events| {
            events.sort_by_key(|(t, _)| *t);
            let mut last = 0;
            let mut out: Vec<TrackEvent> = events
                .into_iter()
                .map(|(t, kind)| {
                    let delta = u28::new(t - last);
                    last = t;
                    TrackEvent { delta, kind }
                })
                .collect();
            out.push(TrackEvent {
                delta: u28::new(0),
                kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
            });
            out
        })
        .collect();
    let smf = Smf {
        header: Header::new(format, Timing::Metrical(u15::new(480))),
        tracks,
    };
    let mut out = Vec::new();
    smf.write_std(&mut out).unwrap();
    out
}

fn midi(ch: u8, message: MidiMessage) -> TrackEventKind<'static> {
    TrackEventKind::Midi {
        channel: u4::new(ch),
        message,
    }
}

/// A note on channel `ch` from `on` to `off` ticks.
fn note(ch: u8, key: u8, vel: u8, on: u32, off: u32) -> [(u32, TrackEventKind<'static>); 2] {
    [
        (
            on,
            midi(
                ch,
                MidiMessage::NoteOn {
                    key: u7::new(key),
                    vel: u7::new(vel),
                },
            ),
        ),
        (
            off,
            midi(
                ch,
                MidiMessage::NoteOff {
                    key: u7::new(key),
                    vel: u7::new(0),
                },
            ),
        ),
    ]
}

fn notes(ch: u8, list: &[(u8, u8, u32, u32)]) -> Vec<(u32, TrackEventKind<'static>)> {
    list.iter()
        .flat_map(|&(k, v, on, off)| note(ch, k, v, on, off))
        .collect()
}

fn body(text: &str) -> String {
    text.lines()
        .filter(|l| l.contains(':') && !l.starts_with("tempo"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_grid_decides_the_finest_value() {
    let run: Vec<(u8, u8, u32, u32)> = (0..8)
        .map(|i| (60 + i as u8, 80, i * 60, i * 60 + 60))
        .collect();
    let mut tail = run.clone();
    tail.push((72, 80, 480, 1920));
    let bytes = smf(Format::SingleTrack, vec![notes(0, &tail)]);
    let fine = midi::read(
        &bytes,
        &ReadOptions {
            grid: Fraction::new(1, 32),
            triplets: false,
        },
    )
    .unwrap();
    let fine = print(&fine.score).unwrap();
    assert!(
        body(&fine).contains("C4/32 C#4 D4 D#4 E4 F4 F#4 G4"),
        "{fine}"
    );
    let coarse = body(&read(&bytes));
    assert!(!coarse.contains("/32"), "{coarse}");
}

#[test]
fn triplets_are_read_unless_turned_off() {
    let bytes = smf(
        Format::SingleTrack,
        vec![notes(
            0,
            &[
                (72, 80, 0, 160),
                (74, 80, 160, 320),
                (76, 80, 320, 480),
                (77, 80, 480, 1920),
            ],
        )],
    );
    let text = body(&read(&bytes));
    assert!(text.contains("3{<mf> C5/8 D5 E5} F5/4~ F5/2"), "{text}");
    let straight = midi::read(
        &bytes,
        &ReadOptions {
            triplets: false,
            ..ReadOptions::default()
        },
    )
    .unwrap();
    assert!(!print(&straight.score).unwrap().contains("3{"));
}

#[test]
fn type_0_files_split_by_channel() {
    let mut events = notes(0, &[(72, 80, 0, 1920)]);
    events.extend(notes(1, &[(48, 80, 0, 1920)]));
    events.push((
        0,
        midi(
            1,
            MidiMessage::ProgramChange {
                program: u7::new(42),
            },
        ),
    ));
    let text = read(&smf(Format::SingleTrack, vec![events]));
    assert!(
        text.contains("instrument Piano name=\"Acoustic Grand Piano\" clef=treble"),
        "{text}"
    );
    assert!(
        text.contains("instrument Cello name=\"Cello\" clef=bass"),
        "{text}"
    );
}

#[test]
fn a_piano_across_middle_c_is_split() {
    let bytes = smf(
        Format::Parallel,
        vec![
            vec![(0, TrackEventKind::Meta(MetaMessage::TrackName(b"Study")))],
            {
                let mut t = notes(0, &[(72, 80, 0, 1920), (48, 80, 0, 1920)]);
                t.push((0, TrackEventKind::Meta(MetaMessage::TrackName(b"Keys"))));
                t
            },
        ],
    );
    let text = read(&bytes);
    assert!(text.contains("title \"Study\""));
    assert!(
        text.contains("instrument Keys name=\"Keys\" staves=R,L clef=treble,bass"),
        "{text}"
    );
    assert!(
        text.contains("Keys.R: <mf> C5/1") && text.contains("Keys.L: <mf> C3/1"),
        "{text}"
    );
}

#[test]
fn velocities_become_dynamics_where_they_change() {
    let list = [
        (72, 48, 0, 480),
        (74, 50, 480, 960),
        (76, 46, 960, 1920),
        (77, 100, 1920, 3840),
        (79, 98, 3840, 5760),
    ];
    let text = body(&read(&smf(Format::SingleTrack, vec![notes(0, &list)])));
    assert_eq!(
        text, "Piano: <p> C5/4 D5 E5/2\nPiano: <f> F5/1\nPiano: G5/1",
        "{text}"
    );
}

#[test]
fn a_key_is_guessed_without_a_signature() {
    let scale = [62, 64, 66, 67, 69, 71, 73, 74];
    let list: Vec<(u8, u8, u32, u32)> = scale
        .iter()
        .enumerate()
        .map(|(i, &k)| (k, 80, i as u32 * 480, i as u32 * 480 + 480))
        .collect();
    let text = read(&smf(Format::SingleTrack, vec![notes(0, &list)]));
    assert!(text.contains("bar 1 key=D meter=4/4"), "{text}");
    assert!(text.contains("F#4") && text.contains("C#5"), "{text}");
}

#[test]
fn what_breve_cannot_hold_is_reported() {
    let mut events = notes(0, &[(72, 80, 0, 1920), (73, 80, 1920, 3840)]);
    events.push((
        1920,
        midi(
            0,
            MidiMessage::PitchBend {
                bend: midly::PitchBend(u14(9000)),
            },
        ),
    ));
    events.extend(notes(9, &[(36, 100, 0, 120), (20, 100, 0, 120)]));
    let import = midi::read(
        &smf(Format::SingleTrack, vec![events]),
        &ReadOptions::default(),
    )
    .unwrap();
    let skipped: Vec<(String, Option<u32>)> = import
        .skipped
        .iter()
        .map(|s| (s.element.clone(), s.bar))
        .collect();
    assert!(
        skipped.contains(&("pitch bend".into(), Some(2))),
        "{skipped:?}"
    );
    assert!(
        skipped.contains(&("drum note with no General MIDI sound".into(), None)),
        "{skipped:?}"
    );
}

fn u14(v: u16) -> midly::num::u14 {
    midly::num::u14::new(v)
}

#[test]
fn files_that_are_not_scores_are_refused() {
    let opts = ReadOptions::default();
    assert!(matches!(
        midi::read(b"not midi", &opts),
        Err(ReadError::NotMidi(_))
    ));
    let seq = smf(Format::Sequential, vec![notes(0, &[(60, 80, 0, 480)])]);
    assert_eq!(midi::read(&seq, &opts).unwrap_err(), ReadError::Sequential);
    let unknown = smf(Format::SingleTrack, vec![notes(9, &[(20, 80, 0, 480)])]);
    assert_eq!(midi::read(&unknown, &opts).unwrap_err(), ReadError::Empty);
    let odd = ReadOptions {
        grid: Fraction::new(1, 12),
        ..opts
    };
    let one = smf(Format::SingleTrack, vec![notes(0, &[(60, 80, 0, 480)])]);
    assert!(matches!(midi::read(&one, &odd), Err(ReadError::Grid(_))));
}

fn named(name: &'static str) -> (u32, TrackEventKind<'static>) {
    (
        0,
        TrackEventKind::Meta(MetaMessage::TrackName(name.as_bytes())),
    )
}

fn program(ch: u8, p: u8) -> (u32, TrackEventKind<'static>) {
    (
        0,
        midi(
            ch,
            MidiMessage::ProgramChange {
                program: u7::new(p - 1),
            },
        ),
    )
}

/// LilyPond names its tracks after its staves (`rh:`, `one:`) and its
/// conductor track `control track`: none of them names an instrument or a
/// title, and a piano's hands are two tracks in a row.
#[test]
fn lilypond_files_read_as_their_instruments() {
    let mut rh = vec![named("rh:"), program(0, 1)];
    rh.extend(notes(0, &[(72, 80, 0, 1920)]));
    let mut lh = vec![named("lh:"), program(1, 1)];
    lh.extend(notes(1, &[(48, 80, 0, 1920)]));
    let mut flute = vec![named("one:"), program(2, 74)];
    flute.extend(notes(2, &[(84, 80, 0, 1920)]));
    let bytes = smf(
        Format::Parallel,
        vec![vec![named("control track")], rh, lh, flute],
    );
    let text = read(&bytes);
    assert!(!text.contains("title "), "{text}");
    let instruments: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("instrument "))
        .collect();
    assert_eq!(instruments.len(), 2, "{text}");
    assert!(
        instruments[0].contains("staves=R,L") && instruments[0].contains("Piano"),
        "one piano, both hands: {text}"
    );
    assert!(instruments[1].contains("name=\"Flute\""), "{text}");
    assert!(!text.contains("rh") && !text.contains("One"), "{text}");
}

#[test]
fn channel_10_reads_as_a_drum_set_with_hands_over_feet() {
    let beat = |k: u8, at: u32| (k, 90, at, at + 30);
    let mut played = Vec::new();
    for b in 0..4 {
        played.push(beat(42, b * 480));
        played.push(beat(42, b * 480 + 240));
    }
    played.extend([beat(36, 0), beat(38, 480), beat(36, 960), beat(38, 1440)]);
    let text = read(&smf(Format::SingleTrack, vec![notes(9, &played)]));
    assert!(
        text.contains("key=C meter=4/4"),
        "drums tell no key: {text}"
    );
    assert!(
        text.contains("instrument DrumSet name=\"Drum Set\" clef=perc"),
        "{text}"
    );
    assert!(
        text.contains("v1: <f> G5x/8 G5x [C5 G5x] G5x G5x G5x [C5 G5x] G5x"),
        "{text}"
    );
    assert!(text.contains("v2: <f> F4/4 r F4 r"), "{text}");
}

#[test]
fn a_drum_hit_lasts_a_beat_at_most_unless_the_file_holds_it() {
    let short = read(&smf(
        Format::SingleTrack,
        vec![notes(9, &[(49, 90, 0, 30), (49, 90, 1440, 1470)])],
    ));
    assert!(short.contains("<f> B4/4 r r B4"), "{short}");
    let held = read(&smf(
        Format::SingleTrack,
        vec![notes(9, &[(49, 90, 0, 1200), (49, 90, 1440, 1470)])],
    ));
    assert!(held.contains("<f> B4/2. B4"), "{held}");
}
