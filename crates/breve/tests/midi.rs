//! Breve written as a Standard MIDI File (story 030): golden dumps of every
//! fixture, and how each marking plays.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use breve::midi::{self, MidiOptions};
use breve::{parse, print};
use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for dir in ["tests/fixtures/spec", "tests/fixtures/render"] {
        for entry in fs::read_dir(root().join(dir)).unwrap() {
            let p = entry.unwrap().path();
            if p.extension().is_some_and(|e| e == "breve") {
                let stem = p.file_stem().unwrap().to_string_lossy().into_owned();
                out.push((stem, fs::read_to_string(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// One line per event, at absolute ticks.
fn dump(bytes: &[u8]) -> String {
    let smf = Smf::parse(bytes).unwrap();
    let mut out = format!("{:?} {:?}\n", smf.header.format, smf.header.timing);
    for (n, track) in smf.tracks.iter().enumerate() {
        out.push_str(&format!("track {n}\n"));
        let mut tick = 0u32;
        for e in track {
            tick += e.delta.as_int();
            let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
            let line = match e.kind {
                TrackEventKind::Midi { channel, message } => {
                    let ch = channel.as_int();
                    match message {
                        MidiMessage::NoteOn { key, vel } => format!("on {ch} {key} {vel}"),
                        MidiMessage::NoteOff { key, .. } => format!("off {ch} {key}"),
                        MidiMessage::Controller { controller, value } => {
                            format!("cc {ch} {controller} {value}")
                        }
                        MidiMessage::PitchBend { bend } => format!("bend {ch} {}", bend.as_int()),
                        MidiMessage::ProgramChange { program } => {
                            format!("program {ch} {}", program.as_int() + 1)
                        }
                        other => format!("{other:?}"),
                    }
                }
                TrackEventKind::Meta(m) => match m {
                    MetaMessage::Tempo(t) => {
                        format!("tempo {:.1}", 60_000_000.0 / f64::from(t.as_int()))
                    }
                    MetaMessage::TimeSignature(n, d, _, _) => format!("time {n}/{}", 1 << d),
                    MetaMessage::KeySignature(f, minor) => format!("key {f} {minor}"),
                    MetaMessage::TrackName(b) => format!("name {}", text(b)),
                    MetaMessage::Marker(b) => format!("marker {}", text(b)),
                    MetaMessage::Lyric(b) => format!("lyric {}", text(b)),
                    MetaMessage::EndOfTrack => "end".to_owned(),
                    other => format!("{other:?}"),
                },
                other => format!("{other:?}"),
            };
            out.push_str(&format!("  {tick} {line}\n"));
        }
    }
    out
}

fn written(text: &str) -> Vec<u8> {
    midi::write(&parse(text).unwrap(), &MidiOptions::default())
}

/// A note in a track: `(start, end, key, velocity)`.
type Note = (u32, u32, u8, u8);

fn notes(bytes: &[u8], track: usize) -> Vec<Note> {
    let smf = Smf::parse(bytes).unwrap();
    let mut open: BTreeMap<u8, (u32, u8)> = BTreeMap::new();
    let mut out = Vec::new();
    let mut tick = 0;
    for e in &smf.tracks[track] {
        tick += e.delta.as_int();
        if let TrackEventKind::Midi { message, .. } = e.kind {
            match message {
                MidiMessage::NoteOn { key, vel } if vel > 0 => {
                    open.insert(key.as_int(), (tick, vel.as_int()));
                }
                MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                    if let Some((start, vel)) = open.remove(&key.as_int()) {
                        out.push((start, tick, key.as_int(), vel));
                    }
                }
                _ => {}
            }
        }
    }
    out.sort();
    out
}

fn lines(bytes: &[u8], track: usize, what: &str) -> Vec<String> {
    let dump = dump(bytes);
    let mut out = Vec::new();
    let mut current = None;
    for line in dump.lines() {
        if let Some(n) = line.strip_prefix("track ") {
            current = n.parse::<usize>().ok();
        } else if current == Some(track) && line.split_whitespace().nth(1) == Some(what) {
            out.push(line.trim().to_owned());
        }
    }
    out
}

fn score(body: &str) -> String {
    format!("breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\n{body}")
}

/// The same, for a piano, whose notes are detached by default.
fn piano(body: &str) -> String {
    format!("breve 0.4\n\ninstrument Vn name=\"Piano\" clef=treble\n\n{body}")
}

/// `BREVE_BLESS=1` rewrites the golden dumps, and a `.mid` of each to listen to.
#[test]
fn every_fixture_matches_its_golden_file() {
    let bless = std::env::var("BREVE_BLESS").is_ok_and(|v| v == "1");
    let dir = root().join("tests/fixtures/midi/written");
    let mut wrong = Vec::new();
    for (name, text) in fixtures() {
        let Ok(score) = parse(&text) else { continue };
        if score.bars().is_empty() {
            continue;
        }
        let bytes = midi::write(&score, &MidiOptions::default());
        let got = dump(&bytes);
        let path = dir.join(format!("{name}.txt"));
        if bless {
            fs::create_dir_all(&dir).unwrap();
            fs::write(&path, &got).unwrap();
            fs::write(path.with_extension("mid"), &bytes).unwrap();
        } else if fs::read_to_string(&path).ok().as_deref() != Some(got.as_str()) {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "golden files differ: {wrong:?}");
}

#[test]
fn a_type_1_file_with_a_track_per_staff_and_a_tempo_track() {
    let text = fs::read_to_string(root().join("tests/fixtures/spec/section-19-1.breve")).unwrap();
    let bytes = written(&text);
    let smf = Smf::parse(&bytes).unwrap();
    assert_eq!(smf.header.format, midly::Format::Parallel);
    assert!(matches!(smf.header.timing, Timing::Metrical(t) if t.as_int() == 480));
    assert_eq!(smf.tracks.len(), 4);
    assert_eq!(lines(&bytes, 0, "name"), ["0 name Example"]);
    assert_eq!(lines(&bytes, 2, "name"), ["0 name Piano R"]);
    assert!(lines(&bytes, 1, "tempo").is_empty());
    assert_eq!(lines(&bytes, 0, "tempo")[0], "0 tempo 72.0");
    assert_eq!(lines(&bytes, 0, "key"), ["0 key 2 false"]);
    assert_eq!(lines(&bytes, 0, "time"), ["0 time 4/4"]);
    let piano: Vec<_> = lines(&bytes, 2, "program");
    let violin: Vec<_> = lines(&bytes, 1, "program");
    assert_eq!(
        (violin[0].as_str(), piano[0].as_str()),
        ("0 program 0 41", "0 program 1 1")
    );
}

#[test]
fn dynamics_set_velocity_and_hairpins_move_it() {
    let bytes = written(&score(
        "bar 1 key=C meter=4/4\nVn: C5/4 <p> D5 cresc( E5 F5\n\nbar 2\nVn: G5/4 A5 cresc) <f> B5 C6\n",
    ));
    let vel: Vec<u8> = notes(&bytes, 1).iter().map(|n| n.3).collect();
    assert_eq!(vel[0], 80, "mf before the first dynamic");
    assert_eq!(vel[1], 48);
    assert_eq!(vel[2], 48, "the hairpin starts from p");
    assert!(vel[3] > 48 && vel[4] > vel[3] && vel[5] > vel[4] && vel[5] < 96);
    assert_eq!(vel[6], 96);
    let bytes = written(&score(
        "bar 1 key=C meter=4/4\nVn: <f> C5/4 dim( D5 E5 F5 dim)\n",
    ));
    let vel: Vec<u8> = notes(&bytes, 1).iter().map(|n| n.3).collect();
    assert!(
        vel[3] < vel[1] && vel[3] > 80,
        "one step down without a dynamic after"
    );
    let bytes = written(&score(
        "bar 1 key=C meter=4/4\nVn: <fp> C5/4 D5 <sfz> E5 F5\n",
    ));
    let vel: Vec<u8> = notes(&bytes, 1).iter().map(|n| n.3).collect();
    assert_eq!(vel, [96, 48, 112, 48]);
}

#[test]
fn articulations_change_length_and_velocity() {
    let bytes = written(&piano(
        "bar 1 key=C meter=4/4\nVn: C5/4 D5!stacc E5!stacciss F5!ten\n\nbar 2\nVn: G5/4!acc A5!marc (B5 C6)\n",
    ));
    let n = notes(&bytes, 1);
    let len: Vec<u32> = n.iter().map(|n| n.1 - n.0).collect();
    assert_eq!(&len[..4], [432, 240, 120, 480]);
    assert_eq!((n[4].3, n[5].3), (96, 104));
    assert_eq!(len[5], 360);
    assert_eq!(len[6], 480, "legato under a slur");
    assert_eq!(len[7], 432, "the slur's last note is not");
}

#[test]
fn ties_sound_as_one_note() {
    let bytes = written(&score(
        "bar 1 key=C meter=4/4\nVn: C5/2 D5/2~\n\nbar 2\nVn: D5/4 r/4 r/2\n",
    ));
    assert_eq!(notes(&bytes, 1), [(0, 960, 72, 80), (960, 2400, 74, 80)]);
}

#[test]
fn grace_notes_take_time_from_their_note() {
    let bytes = written(&score(
        "bar 1 key=C meter=4/4\nVn: {/B4/8} C5/4 {D5/8} C5/2 r/4\n",
    ));
    let n = notes(&bytes, 1);
    assert_eq!(n[0], (0, 60, 71, 80));
    assert_eq!((n[1].0, n[1].2), (60, 72));
    assert_eq!(
        n[2],
        (480, 960, 74, 80),
        "an appoggiatura takes half its note"
    );
    assert_eq!((n[3].0, n[3].2), (960, 72));
}

#[test]
fn ornaments_are_played_out() {
    let bytes = written(&score(
        "bar 1 key=D meter=4/4\nVn: E5/4!tr r/4 A5/4!turn B5/4!mord\n",
    ));
    let n = notes(&bytes, 1);
    let trill: Vec<u8> = n.iter().filter(|n| n.0 < 480).map(|n| n.2).collect();
    assert_eq!(&trill[..4], [76, 78, 76, 78], "E and F sharp, in D");
    let turn: Vec<u8> = n
        .iter()
        .filter(|n| (960..1440).contains(&n.0))
        .map(|n| n.2)
        .collect();
    assert_eq!(turn, [83, 81, 79, 81]);
    let mordent: Vec<u8> = n.iter().filter(|n| n.0 >= 1440).map(|n| n.2).collect();
    assert_eq!(mordent, [83, 81, 83]);
    let bytes = written(&score("bar 1 key=C meter=4/4\nVn: [C4 E4 G4]/1!arp\n"));
    let starts: Vec<u32> = notes(&bytes, 1).iter().map(|n| n.0).collect();
    assert_eq!(starts, [0, 29, 58]);
}

#[test]
fn tempo_follows_rit_accel_fermatas_and_a_tempo() {
    let bytes = written(&score(
        "bar 1 key=C meter=4/4\ntempo: @1 tempo=100 @3 rit( to=60\nVn: C5/1\n\nbar 2\ntempo: @1 rit) a-tempo @3 !ferm\nVn: C5/1\n",
    ));
    let tempo = lines(&bytes, 0, "tempo");
    assert_eq!(
        tempo,
        [
            "0 tempo 100.0",
            "1440 tempo 80.0",
            "1920 tempo 100.0",
            "2880 tempo 50.0",
            "3360 tempo 100.0"
        ]
    );
    let bytes = written(&score(
        "bar 1 key=C meter=4/4\ntempo: @1 tempo=80 @1 accel(\nVn: C5/2 D5/2!ferm\n\nbar 2\ntempo: @1 accel)\nVn: C5/1\n",
    ));
    let tempo = lines(&bytes, 0, "tempo");
    assert!(tempo.contains(&"1920 tempo 100.0".to_owned()), "{tempo:?}");
    assert!(tempo.contains(&"960 tempo 45.0".to_owned()), "{tempo:?}");
}

#[test]
fn pedal_writes_cc64_and_breath_and_caesura_shorten_and_pause() {
    let bytes = written(&score(
        "bar 1 key=C meter=4/4\nVn: ped( C5/4 D5 ped) E5 <breath> F5\n",
    ));
    assert_eq!(lines(&bytes, 1, "cc"), ["0 cc 0 64 127", "960 cc 0 64 0"]);
    let n = notes(&bytes, 1);
    assert_eq!(n[2].1 - n[2].0, 360);
    let bytes = written(&score("bar 1 key=C meter=4/4\nVn: C5/2 <caesura> D5/2\n"));
    let n = notes(&bytes, 1);
    assert_eq!(n[1].0, 1440, "a quarter's pause after the caesura");
}

#[test]
fn repeats_and_jumps_play_in_order() {
    let text = fs::read_to_string(root().join("tests/fixtures/spec/section-05-4.breve")).unwrap();
    let score = parse(&text).unwrap();
    let order = score.play_order();
    let bytes = midi::write(&score, &MidiOptions::default());
    let staves = score.staves().len();
    let played: usize = (1..=staves).map(|t| notes(&bytes, t).len()).sum();
    let mut written_notes = 0;
    for &bar in &order {
        for v in &score.bars()[bar].voices {
            written_notes += v
                .events()
                .iter()
                .filter(|id| score.event(**id).kind.is_sounding())
                .count();
        }
    }
    assert!(order.len() > score.bars().len());
    assert!(played > 0 && played <= written_notes);
    let bytes = written(&score_with_repeat());
    let keys: Vec<u8> = notes(&bytes, 1).iter().map(|n| n.2).collect();
    assert_eq!(keys, [72, 74, 72, 74, 76]);
}

fn score_with_repeat() -> String {
    score(
        "bar 1 key=C meter=2/4 repeat=start\nVn: C5/2\n\nbar 2 repeat=end\nVn: D5/2\n\nbar 3\nVn: E5/2\n",
    )
}

#[test]
fn programs_come_from_ext_then_options_then_names() {
    let text = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument X name=\"Ondes\" clef=treble\n\next midi program Vn=42\n\nbar 1 key=C meter=4/4\nVn: C5/1\nX: C5/1\n";
    let s = parse(text).unwrap();
    assert_eq!(midi::program_for(&s, &MidiOptions::default(), 0), 42);
    assert_eq!(midi::program_for(&s, &MidiOptions::default(), 1), 1);
    let options = MidiOptions {
        programs: [("X".to_owned(), 89), ("Vn".to_owned(), 1)].into(),
    };
    assert_eq!(midi::program_for(&s, &options, 0), 42);
    assert_eq!(midi::program_for(&s, &options, 1), 89);
    let bytes = midi::write(&s, &options);
    assert_eq!(lines(&bytes, 2, "program"), ["0 program 1 89"]);
}

#[test]
fn pizz_and_mutes_change_program() {
    let bytes = written(&score(
        "bar 1 key=C meter=4/4\nVn: C5/4 <pizz> D5 E5 <arco> F5\n",
    ));
    assert_eq!(
        lines(&bytes, 1, "program"),
        ["0 program 0 41", "480 program 0 46", "1440 program 0 41"]
    );
    let text = "breve 0.4\n\ninstrument Tp name=\"Trumpet\" clef=treble\n\nbar 1 key=C meter=4/4 repeat=start\nTp: C5/2 <mute=on> D5/2\n\nbar 2 repeat=end\nTp: C5/1\n";
    let bytes = written(text);
    assert_eq!(
        lines(&bytes, 1, "program"),
        [
            "0 program 0 57",
            "960 program 0 60",
            "3840 program 0 57",
            "4800 program 0 60"
        ]
    );
}

#[test]
fn lyrics_and_rehearsal_marks_are_meta_events() {
    let bytes = written(&score(
        "bar 1 key=C meter=4/4 rehearsal=A\nVn: C5/2 D5/2\nVn lyrics: Hel- lo\n",
    ));
    assert_eq!(lines(&bytes, 1, "lyric"), ["0 lyric Hel-", "960 lyric lo"]);
    assert_eq!(lines(&bytes, 0, "marker"), ["0 marker A"]);
}

#[test]
fn irregular_bars_get_their_own_time_signature() {
    let bytes = written(&score(
        "bar 0 key=C meter=3/4 len=1/4\nVn: G4/4\n\nbar 1\nVn: C5/2.\n",
    ));
    assert_eq!(lines(&bytes, 0, "time"), ["0 time 1/4", "480 time 3/4"]);
}

#[test]
fn ext_lines_parse_print_and_check() {
    let text = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\next midi program Vn=41\next notation-app layout \"A4 portrait\" staff=7 compact\n\nbar 1 key=C meter=4/4\nVn: C5/1\n";
    let s = parse(text).unwrap();
    assert_eq!(s.header().unwrap().extensions.len(), 2);
    assert_eq!(print(&s).unwrap(), text);
    let message = |ext: &str| {
        let text = format!(
            "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\n{ext}\n\nbar 1 key=C meter=4/4\nVn: C5/1\n"
        );
        let e = &parse(&text).unwrap_err()[0];
        format!("{}:{} {}", e.line, e.column, e.kind)
    };
    assert_eq!(
        message("ext midi program Va=41"),
        "5:18 no instrument \"Va\""
    );
    assert!(message("ext midi program Vn=200").starts_with("5:18 expected a General MIDI program"));
    assert!(message("ext midi progam Vn=4").contains("did you mean \"program\""));
    assert_eq!(
        message("ext midi program Vn=41 Vn=42"),
        "5:24 Vn is given more than once"
    );
    assert_eq!(
        parse(&format!(
            "{}ext midi program\next midi program\n",
            "breve 0.4\n"
        ))
        .unwrap_err()[0]
            .kind
            .to_string(),
        "ext midi program is given more than once"
    );
    assert!(message("ext Midi program").contains("a namespace"));
}

#[test]
fn trills_speed_up_through_the_first_beat_then_keep_time() {
    for tempo in [60, 72, 120] {
        let bytes = written(&score(&format!(
            "bar 1 key=C meter=4/4\ntempo: @1 tempo={tempo}\nVn: C5/1!tr\n"
        )));
        let n = notes(&bytes, 1);
        let starts: Vec<u32> = n.iter().map(|x| x.0).collect();
        let first_beat: Vec<u32> = starts.iter().copied().filter(|s| *s < 480).collect();
        let gaps: Vec<u32> = first_beat.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps[0] >= 100, "{tempo} bpm: starts slowly: {gaps:?}");
        let shrink: Vec<i64> = gaps.windows(2).map(|w| w[0] as i64 - w[1] as i64).collect();
        assert!(
            shrink.windows(2).all(|w| w[1] <= w[0] + 1),
            "{tempo} bpm: eases in, by less at each note: {gaps:?}"
        );
        assert!(
            gaps.windows(2).all(|w| w[1] <= w[0]),
            "{tempo} bpm: speeds up: {gaps:?}"
        );
        assert!(
            gaps.iter().all(|g| *g >= 60),
            "{tempo} bpm: never faster than 32nd notes: {gaps:?}"
        );
        assert_eq!(
            first_beat.len() % 2,
            0,
            "{tempo} bpm: an even number in the first beat"
        );
        for beat in 1..4 {
            let on = n
                .iter()
                .find(|x| x.0 == beat * 480)
                .unwrap_or_else(|| panic!("{tempo} bpm: beat {beat}: {starts:?}"));
            assert_eq!(on.2, 72, "{tempo} bpm: the main note on beat {beat}");
        }
        let later: Vec<u32> = starts
            .iter()
            .copied()
            .filter(|s| (480..1920 - 120).contains(s))
            .collect();
        assert!(
            later.windows(2).all(|w| w[1] - w[0] == 60),
            "{tempo} bpm: 32nd notes from beat 2: {later:?}"
        );
        assert_eq!(
            (n[0].2, n[1].2),
            (72, 74),
            "from the main note, then the note above"
        );
        assert_eq!(
            (n[0].3, n[1].3),
            (80, 74),
            "the upper note a little lighter than the main at mf"
        );
    }
}

#[test]
fn a_glissando_runs_through_up_to_five_notes() {
    let bytes = written(&score("bar 1 key=C meter=4/4\nVn: D5/4~gliss A5/4 r/2\n"));
    let n = notes(&bytes, 1);
    let keys: Vec<u8> = n.iter().map(|n| n.2).collect();
    assert_eq!(
        keys,
        [74, 75, 76, 78, 79, 80, 81],
        "five notes, spread evenly"
    );
    assert_eq!(
        (n[0].0, n[0].1),
        (0, 240),
        "held, then the run in half the note"
    );
    assert_eq!((n[1].0, n[1].1, n[5].1), (240, 288, 480));
    let bytes = written(&score(
        "bar 1 key=C meter=4/4\nVn: A5/8~gliss C5/8 r/4 r/2\n",
    ));
    let keys: Vec<u8> = notes(&bytes, 1).iter().map(|n| n.2).collect();
    assert_eq!(
        keys,
        [81, 79, 78, 76, 75, 73, 72],
        "down, never more than half the note"
    );
    assert!(lines(&bytes, 1, "bend").is_empty());
}

#[test]
fn bowed_and_blown_notes_join_and_plucked_ones_do_not() {
    let body = "bar 1 key=C meter=4/4\nVn: C5/4 D5 <pizz> E5 <arco> F5!stacc\n";
    let len =
        |text: &str| -> Vec<u32> { notes(&written(text), 1).iter().map(|n| n.1 - n.0).collect() };
    assert_eq!(len(&score(body)), [480, 480, 432, 240]);
    assert_eq!(len(&piano(body)), [432, 432, 432, 240]);
}

#[test]
fn movements_are_marked_and_restate_their_signatures() {
    let text = fs::read_to_string(root().join("tests/fixtures/render/movements.breve")).unwrap();
    let bytes = written(&text);
    let markers = lines(&bytes, 0, "marker");
    assert_eq!(markers.len(), 2);
    assert!(markers[0].ends_with("marker Allegro") && markers[1].ends_with("marker Andante"));
    assert_eq!(lines(&bytes, 0, "time").len(), 2);
}

#[test]
fn a_fragment_plays_from_what_it_reminds() {
    let plain = written("bar 10 key=C meter=4/4\nVn: C5/2 D5\n");
    assert_eq!(notes(&plain, 1)[0].3, 80, "mf with nothing reminded");
    let bytes =
        written("bar 10 key=C meter=4/4\ntempo: @1 ...tempo=72 @3 a-tempo\nVn: ...<f> C5/2 D5\n");
    let vel: Vec<u8> = notes(&bytes, 1).iter().map(|n| n.3).collect();
    assert_eq!(vel, [96, 96], "the reminded f holds");
    let tempo = lines(&bytes, 0, "tempo");
    assert_eq!(tempo[0], "0 tempo 72.0", "{tempo:?}");
    assert!(
        tempo.iter().all(|t| t.ends_with(" 72.0")),
        "a tempo returns to the reminded tempo: {tempo:?}"
    );
    let swell = written("bar 10 key=C meter=4/4\nVn: ...<p> C5/4 cresc( D5 E5 cresc) <f> F5\n");
    let vel: Vec<u8> = notes(&swell, 1).iter().map(|n| n.3).collect();
    assert_eq!(vel[0], 48, "the hairpin starts from the reminded p");
    assert!(vel[2] > vel[1] && vel[1] >= 48 && vel[3] == 96, "{vel:?}");
}

#[test]
fn a_performance_says_how_each_note_is_played() {
    let parsed = breve::parse(&score(
        "bar 1 key=C meter=4/4\ntempo: @1 tempo=60\nVn: <mf> C5/4!stacc D5!marc <pizz> E5 <arco> F5\n\nbar 2\nVn: G5/2!tr A5/4!ten r\n",
    ))
    .unwrap();
    let p = midi::perform(&parsed, &midi::MidiOptions::default());
    assert_eq!(p.ppq, 480);
    assert_eq!(p.seconds(480), 1.0, "60 quarter notes a minute");
    let staff = &p.staves[0];
    assert_eq!(staff.short, "Vn");
    assert_eq!(
        staff.programs[0],
        (0, 41),
        "a violin, as General MIDI numbers it"
    );
    let played: Vec<(u8, midi::Played)> = staff
        .notes
        .iter()
        .take(4)
        .map(|n| (n.key, n.played))
        .collect();
    assert_eq!(
        played,
        [
            (72, midi::Played::Short),
            (74, midi::Played::Short),
            (76, midi::Played::Pizzicato),
            (77, midi::Played::Sustain),
        ]
    );
    let mut trill: Vec<&midi::PerformedNote> = staff
        .notes
        .iter()
        .filter(|n| (1920..2880).contains(&n.start))
        .collect();
    trill.sort_by_key(|n| n.start);
    assert!(trill.len() > 4);
    let (main, upper) = (trill[0], trill[1]);
    assert_eq!((main.key, upper.key), (79, 81));
    assert_eq!(main.lighter_than, None);
    assert_eq!(
        upper.lighter_than,
        Some(main.velocity),
        "the upper note is lighter than the main"
    );
    assert!(upper.velocity < main.velocity);
    assert!(p.end >= 3840);

    let muted = breve::parse(
        "breve 0.4\n\ninstrument Tp name=\"Trumpet\" clef=treble\n\nbar 1 key=C meter=4/4\nTp: <mute=on> C5/2 <mute=off> D5\n",
    )
    .unwrap();
    let notes = &midi::perform(&muted, &midi::MidiOptions::default()).staves[0].notes;
    assert_eq!(
        notes.iter().map(|n| n.played).collect::<Vec<_>>(),
        [midi::Played::Muted, midi::Played::Sustain]
    );
}

/// The file is the performance written out: every note of it, in order.
#[test]
fn the_file_holds_the_performance() {
    for (name, text) in fixtures() {
        let parsed = breve::parse(&text).unwrap();
        let options = midi::MidiOptions::default();
        let p = midi::perform(&parsed, &options);
        let bytes = midi::write(&parsed, &options);
        for (s, staff) in p.staves.iter().enumerate() {
            let written: Vec<(u32, u8)> = notes(&bytes, s + 1).iter().map(|n| (n.0, n.2)).collect();
            let mut performed: Vec<(u32, u8)> = staff
                .notes
                .iter()
                .map(|n| (n.start as u32, n.key))
                .collect();
            let mut written = written;
            written.sort();
            performed.sort();
            assert_eq!(written, performed, "{name}, staff {s}");
        }
    }
}
