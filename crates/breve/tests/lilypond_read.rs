//! LilyPond read as Breve (story 115): each form the reader takes, and the
//! library's LilyPond pieces read as their expected Breve.

use std::fs;
use std::path::{Path, PathBuf};

use breve::import::{self, Format, Kind};
use breve::lilypond::{self, ReadError};
use breve::{parse, print};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn breve(ly: &str) -> String {
    print(&lilypond::read(ly).unwrap_or_else(|e| panic!("{e}")).score).unwrap()
}

/// What was skipped, as `--verbose` names it.
fn skipped(ly: &str) -> Vec<String> {
    lilypond::read(ly)
        .unwrap()
        .skipped
        .iter()
        .filter(|s| s.kind == Kind::Music)
        .map(|s| s.element.clone())
        .collect()
}

/// The lines of one part, `name:`, in every bar.
fn lines(text: &str, part: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.starts_with(&format!("{part}:")))
        .map(|l| l[part.len() + 1..].trim().to_owned())
        .collect()
}

#[test]
fn a_tune_reads_with_its_header_and_marks() {
    let ly = r#"
\version "2.18.2"
\header { title = "Tune" composer = "Anon" opus = "Op. 1" }
\relative c'' {
  \key g \major \time 3/4 \clef treble \tempo "Allegro" 4 = 120
  \partial 4 d4 | g,2.~ | g4 b8( c) d4-. | <g, b d>2 r4 | R2.*2 |
  e'4\p\< fis g\f | a2\> b4\! | \bar "|."
}
"#;
    assert_eq!(
        breve(ly),
        r#"breve 0.4
title "Tune, Op. 1"
composer "Anon"

instrument P1 name="P1" clef=treble

bar 0 key=G meter=3/4 len=1/4
tempo: @1 tempo=120 "Allegro"
P1: D5/4

bar 1
P1: G4/2.~

bar 2
P1: G4/4 (B4/8 C5) D5/4!stacc

bar 3
P1: [G4 B4 D5]/2 r/4

bar 4
P1: R

bar 5
P1: R

bar 6
P1: cresc( <p> E5/4 F#5 cresc) <f> G5

bar 7 barline=final
P1: dim( A5/2 dim) B5/4
"#
    );
}

#[test]
fn tuplets_repeats_tremolos_voices_and_grace_notes() {
    let ly = r#"
\version "2.18.2"
\score {
  \new PianoStaff \with { instrumentName = "Piano" } <<
    \new Staff = "up" \relative c'' {
      \time 2/4
      \tuplet 3/2 { c8 d e } \times 2/3 { f8 g a } |
      \repeat volta 2 { b4 c | } \alternative { { d2 | } { e2 | } }
      \repeat tremolo 4 c,16 \repeat tremolo 2 { c16 e } |
      << { g4 a } \\ { e4 f } >> |
      \acciaccatura b8 c4 \appoggiatura d8 e4 |
      c4^"dolce" d_\markup { \italic "cresc." } |
    }
    \new Staff = "down" { \clef bass c2 | c | c | c | c | c | c | c | c | }
  >>
}
"#;
    let text = breve(ly);
    assert_eq!(
        lines(&text, "Piano.R"),
        [
            "3{C5/8 D5 E5} 3{F5 G5 A5}",
            "B5/4 C6",
            "D6/2",
            "E6/2",
            "C5/4!trem16 trem16{C5 E5}",
            "{/B5/8} C6/4 {D6/8} E6",
            "^\"dolce\" C6/4 _\"cresc.\" D6",
        ]
        .map(String::from)
    );
    assert!(text.contains("bar 2 repeat=start\n"), "{text}");
    assert!(text.contains("bar 3 repeat=end passes=1\n"), "{text}");
    assert!(text.contains("bar 4 passes=2\n"), "{text}");
    assert!(text.contains("Piano.R v1: G5/4 A5\n"), "{text}");
    assert!(text.contains("Piano.R v2: E5/4 F5\n"), "{text}");
}

#[test]
fn staves_voices_names_lyrics_and_transposing_instruments() {
    let ly = r#"
\version "2.18.2"
melody = \relative c' { \time 3/4 c4 d( e) f2. }
words = \lyricmode { la -- la __ lu }
\score {
  <<
    \new Staff \with { instrumentName = "Voice" } \new Voice = "mel" \melody
    \new Lyrics \lyricsto "mel" \words
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Clarinet" } { \transposition bes \transpose c d \melody }
      \new Staff { \set Staff.instrument = "Horn" \melody }
    >>
  >>
}
"#;
    assert_eq!(
        breve(ly),
        r#"breve 0.4

instrument Voice name="Voice" clef=treble
instrument Clarinet name="Clarinet" clef=treble sounds=-M2
instrument Horn name="Horn" clef=treble
group Clarinet Horn

bar 1 key=C meter=3/4
Voice: C4/4 (D4 E4)
Voice lyrics: la- la _
Clarinet: C4/4 (D4 E4)
Horn: C4/4 (D4 E4)

bar 2
Voice: F4/2.
Voice lyrics: lu
Clarinet: F4/2.
Horn: F4/2.
"#
    );
}

#[test]
fn addlyrics_follows_the_music_before_it_and_phrasing_slurs_hold_no_melisma() {
    let ly = r#"\relative c'' { c4\( d\) e( f) g1 } \addlyrics { one two three four }"#;
    let text = breve(ly);
    assert!(text.contains("lyrics: one two three _\n"), "{text}");
    assert!(text.contains("lyrics: four\n"), "{text}");
}

#[test]
fn relative_resolves_once_for_every_pass_of_an_unfolded_repeat() {
    let text = breve(r#"\relative c' { \time 2/4 \repeat unfold 3 { c4 e } }"#);
    assert_eq!(lines(&text, "P1"), ["C4/4 E4", "C4/4 E4", "C4/4 E4"]);
    let text = breve(
        r#"\relative c' { \time 2/4 \repeat unfold 2 { c4 } \alternative { { e4 } { g4 } } }"#,
    );
    assert_eq!(lines(&text, "P1"), ["C4/4 E4", "C4/4 G4"]);
}

#[test]
fn relative_with_no_pitch_is_from_f_since_2_18_and_c_before() {
    assert_eq!(
        lines(
            &breve("\\version \"2.18.0\" \\relative { c'4 d e f }"),
            "P1"
        ),
        ["C4/4 D4 E4 F4"]
    );
    assert_eq!(
        lines(&breve("\\version \"2.12.0\" \\relative { c4 d e f }"), "P1"),
        ["C4/4 D4 E4 F4"]
    );
}

#[test]
fn durations_octave_marks_and_factors_may_stand_apart() {
    let text = breve(r#"{ \time 2/4 a 8. b16 c ' 4 | R2 * 2 | s1*0^"end" d'2 }"#);
    assert_eq!(
        lines(&text, "P1"),
        ["A3/8. B3/16 C4/4", "R", "R", "^\"end\" D4/2"]
    );
}

#[test]
fn old_forms_from_before_2_14_read() {
    let ly = r#"
\version "2.10.0"
\score {
  \new Staff {
    \set Staff.instrument = "Flute"
    \time 2/4 \times 2/3 { c''8 d'' e'' } c''4\cr | d''2\rc |
    \simultaneous { e''2 } | \sequential { f''2 } \bar "|:" | g''2 \bar ":|" |
  }
}
"#;
    let text = breve(ly);
    assert!(text.contains("instrument Flute name=\"Flute\""), "{text}");
    assert_eq!(
        lines(&text, "Flute"),
        [
            "3{C5/8 D5 E5} cresc( C5/4 cresc)",
            "D5/2",
            "E5/2",
            "F5/2",
            "G5/2"
        ]
    );
    assert!(text.contains("bar 5 repeat=start"), "{text}");
}

#[test]
fn files_before_2_6_are_refused_naming_their_version() {
    let e = lilypond::read("\\version \"2.4.2\" { c'4 }").unwrap_err();
    assert_eq!(e, ReadError::Version("2.4.2".into()));
    assert_eq!(
        e.to_string(),
        "written for LilyPond 2.4.2: only LilyPond 2.6 and later is read"
    );
}

#[test]
fn a_file_that_does_not_parse_is_refused_at_its_line_and_column() {
    let e = lilypond::read("\\version \"2.18.2\"\n{ c'4\n  << d'4 }").unwrap_err();
    let ReadError::Syntax(p) = &e else {
        panic!("{e:?}")
    };
    assert_eq!((p.line, p.col), (3, 3));
    assert!(matches!(
        lilypond::read("\\version \"2.18.2\""),
        Err(ReadError::Empty)
    ));
}

#[test]
fn what_cannot_be_read_is_skipped_and_reported() {
    let s = skipped(r#"{ \clef "G_8" c'4 \prall #(display "x") \unknownThing c'4 }"#);
    assert!(
        s.contains(&"G_8 clef, read without its octave".to_owned()),
        "{s:?}"
    );
    assert!(s.iter().any(|s| s.contains("prall")), "{s:?}");
    let import = lilypond::read(r#"{ \override NoteHead.color = #red c'4 }"#).unwrap();
    assert!(
        import.skipped.iter().any(|s| s.kind == Kind::Layout),
        "{:?}",
        import.skipped
    );
}

#[test]
fn includes_are_read_beside_the_file_and_lilypond_s_own_are_passed_over() {
    let includes = |name: &str| (name == "notes.ly").then(|| "tune = { e'4 f' }".to_owned());
    let text = print(
        &lilypond::read_with(
            "\\include \"english.ly\"\n\\include \"notes.ly\"\n{ \\tune cs'4 bf' }",
            &includes,
        )
        .unwrap()
        .score,
    )
    .unwrap();
    assert_eq!(lines(&text, "P1"), ["E4/4 F4 C#4 Bb4"]);
    let s = skipped("\\include \"missing.ly\" { c'4 }");
    assert!(
        s.contains(&"\\include \"missing.ly\", not found".to_owned()),
        "{s:?}"
    );
}

#[test]
fn functions_with_lilypond_bodies_expand_and_tags_filter() {
    let ly = r#"
named = #(define-music-function (parser location name music) (string? ly:music?) #{
  \new Staff { \set Staff.instrumentName = #$name $music }
#})
either = #(define-music-function (parser location a b) (ly:music? ly:music?)
  #{ \tag #'print $a \tag #'midi $b #})
\score { \removeWithTag #'midi \named "Oboe" { \either { c''2 } { d''2 } } }
\score { \named "Oboe" { e''2 } \midi { } }
"#;
    let text = breve(ly);
    assert!(text.contains("instrument Oboe name=\"Oboe\""), "{text}");
    assert_eq!(lines(&text, "Oboe"), ["C5/2"]);
}

#[test]
fn an_included_file_s_own_score_is_passed_over_for_the_main_file_s() {
    let includes = |_: &str| Some("part = { c'1 }\n\\score { \\part }".to_owned());
    let import =
        lilypond::read_with("\\include \"part.ly\"\n\\score { { d'1 } }", &includes).unwrap();
    let text = print(&import.score).unwrap();
    assert_eq!(lines(&text, "P1"), ["D4/1"]);
}

#[test]
fn piano_staves_are_one_instrument_unless_each_staff_names_its_own() {
    let piano = breve(r#"\new PianoStaff << \new Staff { c''1 } \new Staff { \clef bass c1 } >>"#);
    assert!(piano.contains("staves=R,L clef=treble,bass"), "{piano}");
    let violins = breve(
        r#"\new GrandStaff <<
  \new Staff { \set Staff.instrumentName = "Violin I" c''1 }
  \new Staff { \set Staff.instrumentName = "Violin II" c'1 }
>>"#,
    );
    assert!(
        violins.contains("instrument ViolinI name=\"Violin I\""),
        "{violins}"
    );
    assert!(violins.contains("group ViolinI ViolinII"), "{violins}");
}

#[test]
fn music_may_change_to_a_staff_written_after_it() {
    let text = breve(
        r#"\new PianoStaff <<
  \new Staff = "up" { c''4 \change Staff = "down" c4 c4 \change Staff = "up" c''4 }
  \new Staff = "down" { \clef bass s1 }
>>"#,
    );
    assert!(!text.contains("skipped"), "{text}");
    assert!(
        text.contains("Piano") || text.contains("staves=R,L"),
        "{text}"
    );
}

#[test]
fn marks_are_lettered_in_time_and_counted_on_from_a_number() {
    let text = breve(
        r#"<< { \time 2/4 c'2 \mark \default c'2 \mark #5 c'2 \mark \default c'2 }
   { d'2 \mark \default d'2 \mark #5 d'2 \mark \default d'2 } >>"#,
    );
    let marks: Vec<&str> = text
        .lines()
        .filter_map(|l| l.split("rehearsal=").nth(1))
        .collect();
    assert_eq!(marks, ["A", "E", "F"]);
}

#[test]
fn cadenzas_in_several_parts_are_one_and_measure_position_moves_the_barline() {
    let text = breve(
        r#"<< \new Staff { \time 2/4 c'2 \cadenzaOn c'4 c' c' \cadenzaOff c'2 }
   \new Staff { c'2 \cadenzaOn c'2. \cadenzaOff c'2 } >>"#,
    );
    assert!(text.contains("bar 2 len=5/4"), "{text}");
    let text = breve(
        r#"{ \time 3/8 c'4. c'8 \set Timing.measurePosition = #(ly:make-moment -1/8) d'8 e'4. }"#,
    );
    assert_eq!(lines(&text, "P1"), ["C4/4.", "C4/8 D4", "E4/4."]);
}

#[test]
fn lilypond_reads_through_import_by_extension() {
    assert_eq!(Format::from_extension("LY"), Some(Format::LilyPond));
    assert_eq!(Format::from_name("lilypond"), Some(Format::LilyPond));
    assert_eq!(Format::LilyPond.writer(), None);
    let import = import::read(b"{ c'4 }", Format::LilyPond).unwrap();
    assert!(print(&import.score).unwrap().contains("P1: C4/4"));
    assert!(matches!(
        import::read(b"\\version \"2.2.0\" { c'4 }", Format::LilyPond),
        Err(import::ImportError::LilyPond(ReadError::Version(_)))
    ));
}

/// The LilyPond pieces of `library/sources`: a file `<name>.ly`, or a
/// directory `<name>/` whose `<name>.ly` includes the files beside it.
fn pieces() -> Vec<(String, PathBuf)> {
    let dir = root().join("library/sources");
    let mut out: Vec<(String, PathBuf)> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter_map(|p| {
            let name = p.file_stem()?.to_string_lossy().into_owned();
            if p.is_dir() {
                Some((name.clone(), p.join(format!("{name}.ly"))))
            } else {
                p.extension()
                    .is_some_and(|e| e == "ly")
                    .then_some((name, p))
            }
        })
        .collect();
    out.sort();
    out
}

fn read_piece(main: &Path) -> import::Import {
    let dir = main.parent().unwrap().to_path_buf();
    let includes = move |name: &str| fs::read_to_string(dir.join(name)).ok();
    lilypond::read_with(&fs::read_to_string(main).unwrap(), &includes)
        .unwrap_or_else(|e| panic!("{}: {e}", main.display()))
}

/// `BREVE_BLESS=1` (`lilypond-fixtures`) writes each piece's expected Breve
/// from what is read.
#[test]
fn real_files_read_as_their_expected_breve() {
    let bless = std::env::var("BREVE_BLESS").is_ok_and(|v| v == "1");
    let pieces = pieces();
    assert!(pieces.len() >= 15, "the pieces are there: {}", pieces.len());
    let mut wrong = Vec::new();
    for (name, main) in pieces {
        let import = read_piece(&main);
        let mut got = String::new();
        for s in &import.skipped {
            got.push_str(&format!(
                "% skipped: {}{}{}\n",
                s.element.replace('\n', " "),
                s.bar.map(|b| format!(", bar {b}")).unwrap_or_default(),
                s.staff
                    .as_ref()
                    .map(|s| format!(", {s}"))
                    .unwrap_or_default()
            ));
        }
        got.push_str(&print(&import.score).unwrap());
        parse(&got).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let expected = root().join(format!("tests/fixtures/lilypond/{name}.breve"));
        if bless {
            fs::create_dir_all(expected.parent().unwrap()).unwrap();
            fs::write(&expected, &got).unwrap();
        } else if fs::read_to_string(&expected).ok().as_deref() != Some(got.as_str()) {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "expected Breve differs: {wrong:?}");
}

/// A Mutopia piece's main file: the path itself, or in its directory (or
/// the `-lys` folder there) the file no other includes, one with a
/// `\score` or `\book` first.
fn main_of(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    let ly = |dir: &Path| -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "ly"))
            .collect();
        out.sort();
        out
    };
    let mut files = ly(path);
    if files.is_empty() {
        let lys = fs::read_dir(path)
            .ok()?
            .map(|e| e.unwrap().path())
            .find(|p| p.is_dir() && p.to_string_lossy().ends_with("-lys"))?;
        files = ly(&lys);
    }
    let texts: Vec<String> = files
        .iter()
        .map(|f| String::from_utf8_lossy(&fs::read(f).unwrap()).into_owned())
        .collect();
    let included: Vec<String> = texts
        .iter()
        .flat_map(|t| t.split("\\include").skip(1))
        .filter_map(|s| s.trim_start().strip_prefix('"')?.split('"').next())
        .map(|s| s.rsplit('/').next().unwrap_or(s).to_owned())
        .collect();
    let top: Vec<usize> = (0..files.len())
        .filter(|&i| {
            !included
                .iter()
                .any(|n| files[i].file_name().is_some_and(|f| f == n.as_str()))
        })
        .collect();
    let scored = |i: &&usize| texts[**i].contains("\\score") || texts[**i].contains("\\book");
    let stem = path.file_name()?.to_string_lossy().into_owned();
    top.iter()
        .filter(scored)
        .find(|&&i| files[i].file_stem().is_some_and(|s| *s == *stem))
        .or_else(|| top.iter().find(scored))
        .or_else(|| top.first())
        .map(|&i| files[i].clone())
}

/// Story 115's sample of Mutopia (`lilypond-sample`): each listed piece read
/// from the checkout `BREVE_MUTOPIA` names, the share that reads written to
/// `out/lilypond-sample.txt` with what each refused or skipped; at least 80%
/// read.
#[test]
#[ignore = "needs a Mutopia checkout: cargo run-script lilypond-sample"]
fn the_mutopia_sample() {
    let mutopia = PathBuf::from(std::env::var("BREVE_MUTOPIA").expect("BREVE_MUTOPIA"));
    let mutopia = if mutopia.is_absolute() {
        mutopia
    } else {
        root().join(mutopia)
    };
    let list = fs::read_to_string(root().join("tests/fixtures/lilypond-sample.txt")).unwrap();
    let mut report = String::new();
    let (mut read, mut total) = (0, 0);
    for line in list
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let (id, dir) = line.split_once(' ').unwrap();
        total += 1;
        let Some(main) = main_of(&mutopia.join(dir)) else {
            report.push_str(&format!("{id} {dir}: not found\n"));
            continue;
        };
        let text = String::from_utf8_lossy(&fs::read(&main).unwrap()).into_owned();
        let beside = main.parent().unwrap().to_path_buf();
        let includes = move |name: &str| {
            fs::read(beside.join(name))
                .ok()
                .map(|b| String::from_utf8_lossy(&b).into_owned())
        };
        let outcome = std::panic::catch_unwind(|| lilypond::read_with(&text, &includes));
        match outcome {
            Ok(Ok(import)) => {
                read += 1;
                let bars = print(&import.score)
                    .map(|t| t.lines().filter(|l| l.starts_with("bar ")).count())
                    .unwrap_or(0);
                report.push_str(&format!(
                    "{id} {dir}: read, {bars} bars; {}\n",
                    import.report().summary()
                ));
            }
            Ok(Err(e)) => report.push_str(&format!("{id} {dir}: refused: {e}\n")),
            Err(_) => report.push_str(&format!("{id} {dir}: panicked\n")),
        }
    }
    let share = 100 * read / total.max(1);
    report.push_str(&format!("\n{read} of {total} read ({share}%)\n"));
    let out = root().join("out/lilypond-sample.txt");
    fs::create_dir_all(out.parent().unwrap()).unwrap();
    fs::write(&out, &report).unwrap();
    println!(
        "{read} of {total} read ({share}%); report in {}",
        out.display()
    );
    assert!(share >= 80, "{read} of {total} read");
}

#[test]
fn an_include_inside_music_reads_its_music_in_place() {
    let main = "\\score { \\new Staff { \\include \"part/notes.ily\" f'1 } }";
    let files = |name: &str| (name == "part/notes.ily").then(|| "c'2 d'2 | e'1 |".to_owned());
    let import = lilypond::read_with(main, &files).unwrap();
    let text = print(&import.score).unwrap();
    assert!(text.contains("P1: C4/2 D4\n"), "{text}");
    assert!(text.contains("P1: F4/1\n"), "{text}");
}
