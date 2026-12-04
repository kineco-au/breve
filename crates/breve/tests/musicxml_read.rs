//! MusicXML read as Breve (story 021): every file of the test suite and of
//! `exports/` against its expected Breve, with what was skipped.

use std::fs;
use std::path::{Path, PathBuf};

use breve::{musicxml, print};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(root().join(dir))
        .map(|d| {
            d.map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|e| e == "xml" || e == "musicxml"))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// What reading a file gives, as text: the report's summary and the breaks
/// as comments, then the Breve; or the error.
fn outcome(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap();
    match musicxml::read(&text) {
        Ok(import) => {
            let mut out = format!("% report: {}\n", import.report().summary());
            for (i, b) in &import.layout.breaks {
                let bar = import.score.bars()[*i].number;
                out.push_str(&format!("% break: {} before bar {bar}\n", b.name()));
            }
            match print(&import.score) {
                Ok(breve) => out + &breve,
                Err(e) => out + &format!("% unprintable: {e}\n"),
            }
        }
        Err(e) => format!("% error: {e}\n"),
    }
}

/// `BREVE_BLESS=1` rewrites the expected files from the reader's output.
#[test]
fn every_file_reads_as_its_expected_breve() {
    let bless = std::env::var("BREVE_BLESS").is_ok_and(|v| v == "1");
    let dir = root().join("tests/fixtures/musicxml/read");
    let mut wrong = Vec::new();
    for path in files("tests/fixtures/musicxml/suite")
        .into_iter()
        .chain(files("tests/fixtures/musicxml/exports"))
    {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let got = outcome(&path);
        let expected = dir.join(format!("{name}.breve"));
        if bless {
            fs::create_dir_all(&dir).unwrap();
            fs::write(&expected, &got).unwrap();
        } else if fs::read_to_string(&expected).ok().as_deref() != Some(got.as_str()) {
            wrong.push(name);
        }
    }
    assert!(
        wrong.is_empty(),
        "differ from their expected Breve: {wrong:?}"
    );
}

#[test]
fn expected_files_parse_as_breve() {
    let dir = root().join("tests/fixtures/musicxml/read");
    let mut bad = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        if text
            .lines()
            .any(|l| l.starts_with("% error") || l.starts_with("% unprintable"))
        {
            continue;
        }
        if let Err(e) = breve::parse(&text) {
            bad.push(format!("{}: {}", path.display(), e[0]));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn real_exports_read_as_valid_scores() {
    let mut paths: Vec<PathBuf> = [
        "99a-Sibelius5-IgnoreBeaming.xml",
        "99b-Lyrics-BeamsMelismata-IgnoreBeams.xml",
    ]
    .iter()
    .map(|n| root().join("tests/fixtures/musicxml/suite").join(n))
    .collect();
    paths.extend(files("tests/fixtures/musicxml/exports"));
    for path in paths {
        let text = fs::read_to_string(&path).unwrap();
        let import = musicxml::read(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            breve::validate(&import.score).is_empty(),
            "{}",
            path.display()
        );
    }
}

fn read(text: &str) -> musicxml::Import {
    musicxml::read(text).unwrap_or_else(|e| panic!("{e}"))
}

const HEAD: &str = r#"<?xml version="1.0"?><score-partwise version="4.0">"#;

#[test]
fn voices_staves_and_durations_come_from_the_file() {
    let xml = format!(
        "{HEAD}<part-list><score-part id=\"P1\"><part-name>Piano</part-name><part-abbreviation>Pno.</part-abbreviation></score-part></part-list>\
<part id=\"P1\"><measure number=\"1\"><attributes><divisions>2</divisions><key><fifths>0</fifths></key><time><beats>2</beats><beat-type>4</beat-type></time><staves>2</staves>\
<clef number=\"1\"><sign>G</sign><line>2</line></clef><clef number=\"2\"><sign>F</sign><line>4</line></clef></attributes>\
<note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type><staff>1</staff></note>\
<note><pitch><step>D</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type><staff>1</staff></note>\
<backup><duration>4</duration></backup>\
<forward><duration>2</duration><voice>2</voice><staff>1</staff></forward>\
<note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><voice>2</voice><type>quarter</type><staff>1</staff></note>\
<backup><duration>4</duration></backup>\
<note><pitch><step>C</step><octave>3</octave></pitch><duration>4</duration><voice>5</voice><type>half</type><staff>2</staff></note>\
</measure></part></score-partwise>"
    );
    let text = breve::print(&read(&xml).score).unwrap();
    assert_eq!(
        text,
        "breve 0.3\n\ninstrument Pno name=\"Piano\" abbr=\"Pno.\" staves=R,L clef=treble,bass\n\nbar 1 key=C meter=2/4\nPno.R v1: C5/4 D5\nPno.R v2: s/4 G4\nPno.L: C3/2\n"
    );
}

#[test]
fn a_chord_symbol_repeated_at_one_beat_is_dropped_and_said() {
    let harmony = "<harmony><root><root-step>C</root-step></root><kind>major</kind></harmony>";
    let xml = format!(
        "{HEAD}<part-list><score-part id=\"P1\"><part-name>Vn</part-name></score-part></part-list>\
<part id=\"P1\"><measure number=\"1\"><attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time>\
<clef><sign>G</sign><line>2</line></clef></attributes>{harmony}{harmony}\
<note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type></note>\
</measure></part></score-partwise>"
    );
    let import = read(&xml);
    assert!(
        breve::print(&import.score)
            .unwrap()
            .contains("chords: @1 C\n")
    );
    assert!(
        import
            .skipped
            .iter()
            .any(|s| s.element == "repeated item at one beat"),
        "{:?}",
        import.skipped
    );
}

#[test]
fn transposing_parts_read_at_concert_pitch() {
    let xml = format!(
        "{HEAD}<part-list><score-part id=\"P1\"><part-name>Clarinet in Bb</part-name><part-abbreviation>Cl.</part-abbreviation></score-part></part-list>\
<part id=\"P1\"><measure number=\"1\"><attributes><divisions>1</divisions><key><fifths>2</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time>\
<clef><sign>G</sign><line>2</line></clef><transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose></attributes>\
<note><pitch><step>E</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type></note>\
</measure></part></score-partwise>"
    );
    let text = breve::print(&read(&xml).score).unwrap();
    assert!(
        text.contains("instrument Cl name=\"Clarinet in Bb\" abbr=\"Cl.\" clef=treble sounds=-M2"),
        "{text}"
    );
    assert!(text.contains("bar 1 key=C meter=4/4\nCl: D5/1"), "{text}");
}

#[test]
fn timewise_files_read_as_partwise_ones() {
    let partwise =
        fs::read_to_string(root().join("tests/fixtures/musicxml/suite/43a-PianoStaff.xml"))
            .unwrap();
    let doc = roxml_timewise(&partwise);
    assert_eq!(
        breve::print(&read(&doc).score).unwrap(),
        breve::print(&read(&partwise).score).unwrap()
    );
}

/// A partwise file of one part turned timewise by hand.
fn roxml_timewise(partwise: &str) -> String {
    let start = partwise.find("<part id=\"P1\">").unwrap();
    let end = partwise.rfind("</part>").unwrap();
    let body = &partwise[start + "<part id=\"P1\">".len()..end];
    let mut out = partwise[..start].replace("score-partwise", "score-timewise");
    out = out
        .replace("partwise.dtd", "timewise.dtd")
        .replace("Partwise", "Timewise");
    let mut rest = body;
    while let Some(m) = rest.find("<measure") {
        let close = rest.find("</measure>").unwrap();
        let open_end = rest[m..].find('>').unwrap() + m + 1;
        out.push_str(&rest[m..open_end]);
        out.push_str("<part id=\"P1\">");
        out.push_str(&rest[open_end..close]);
        out.push_str("</part></measure>");
        rest = &rest[close + "</measure>".len()..];
    }
    out.push_str("</score-timewise>\n");
    out
}

#[test]
fn names_become_breve_names() {
    let xml = format!(
        "{HEAD}<part-list><score-part id=\"P1\"><part-name>Violin I</part-name><part-abbreviation>Vln. I</part-abbreviation></score-part>\
<score-part id=\"P2\"><part-name>violin</part-name></score-part><score-part id=\"P3\"><part-name>2nd</part-name></score-part></part-list>\
<part id=\"P1\"><measure number=\"1\"><note><rest measure=\"yes\"/><duration>4</duration></note></measure></part>\
<part id=\"P2\"><measure number=\"1\"><note><rest measure=\"yes\"/><duration>4</duration></note></measure></part>\
<part id=\"P3\"><measure number=\"1\"><note><rest measure=\"yes\"/><duration>4</duration></note></measure></part></score-partwise>"
    );
    let shorts: Vec<String> = read(&xml)
        .score
        .instruments()
        .iter()
        .map(|i| i.short.clone())
        .collect();
    assert_eq!(shorts, vec!["VlnI", "Violin", "P3"]);
}

#[test]
fn what_is_not_music_is_an_error() {
    assert!(matches!(
        musicxml::read("<a"),
        Err(musicxml::ReadError::Xml(_))
    ));
    assert!(matches!(
        musicxml::read("<mei/>"),
        Err(musicxml::ReadError::NotMusicXml(_))
    ));
    assert!(matches!(
        musicxml::read("<score-partwise><part-list/></score-partwise>"),
        Err(musicxml::ReadError::Empty)
    ));
}

/// What the writer writes reads back as a valid score. Breve, MusicXML and
/// back again unchanged is story 023's.
#[test]
fn written_files_read_back() {
    let dir = root().join("tests/fixtures/musicxml/written");
    let mut bad = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        match musicxml::read(&text) {
            Ok(import) if breve::validate(&import.score).is_empty() => {}
            Ok(_) => bad.push(format!("{}: invalid", path.display())),
            Err(e) => bad.push(format!("{}: {e}", path.display())),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn breaks_read_back_as_written() {
    use breve::layout::{Break, Layout};
    let mut text = String::from(
        "breve 0.3\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\n\n",
    );
    for b in 1..=6 {
        let head = if b == 1 { " key=C meter=4/4" } else { "" };
        text.push_str(&format!("bar {b}{head}\nVn: C5/1\nVc: C3/1\n\n"));
    }
    let score = breve::parse(&text).unwrap();
    let layout = Layout {
        breaks: [(2, Break::System), (4, Break::Page)].into_iter().collect(),
    };
    let xml = breve::musicxml::write_laid_out(&score, &layout);
    assert_eq!(
        xml.matches(r#"<print new-system="yes"/>"#).count(),
        2,
        "in each part"
    );
    assert_eq!(xml.matches(r#"<print new-page="yes"/>"#).count(), 2);
    let read = breve::musicxml::read(&xml).unwrap();
    assert_eq!(read.layout, layout);
    assert!(
        read.skipped.iter().all(|s| s.element != "print"),
        "{:?}",
        read.skipped
    );
    assert_eq!(
        breve::print(&read.score).unwrap(),
        breve::print(&score).unwrap()
    );
    let plain = breve::musicxml::read(&breve::musicxml::write(&score)).unwrap();
    assert!(plain.layout.is_empty());
}

/// A note crossing staves in a later part crosses within that part, not into
/// the staves of the parts before it (Schumann's "Widmung" in the library).
#[test]
fn cross_staff_notes_stay_in_their_own_part() {
    let text = "breve 0.3\n\ninstrument Vo name=\"Voice\" clef=treble\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\n\n\
bar 1 key=C meter=4/4\nVo: C5/1\nPf.R: E4/2 G4\nPf.L: C3/4 E3 <staff=Pf.R> G4 C3\n";
    let score = breve::parse(text).unwrap();
    let back = read(&breve::musicxml::write(&score));
    let printed = breve::print(&back.score).unwrap();
    assert!(breve::parse(&printed).is_ok(), "{printed}");
    assert!(printed.contains("<staff=Pf.R>"), "{printed}");
    assert!(!printed.contains("<staff=Vo>"), "{printed}");
}

/// A one-voice treble part: `notes` are its `<note>` elements, and `dirs`
/// directions before them.
fn one_voice(dirs: &str, notes: &str) -> String {
    format!(
        "{HEAD}<part-list><score-part id=\"P1\"><part-name>Violin</part-name></score-part></part-list>\
<part id=\"P1\"><measure number=\"1\"><attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time>\
<clef><sign>G</sign><line>2</line></clef></attributes>{dirs}{notes}</measure></part></score-partwise>"
    )
}

fn note(step: char, stem: &str, notations: &str) -> String {
    format!(
        "<note><pitch><step>{step}</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><stem>{stem}</stem><notations>{notations}</notations></note>"
    )
}

#[test]
fn a_slur_keeps_its_side_only_where_it_is_not_the_usual_one() {
    let slur = |stem: &str, side: &str| {
        one_voice(
            "",
            &[
                note(
                    'C',
                    stem,
                    &format!("<slur type=\"start\" number=\"1\" placement=\"{side}\"/>"),
                ),
                note('D', stem, ""),
                note('E', stem, "<slur type=\"stop\" number=\"1\"/>"),
                note('F', stem, ""),
            ]
            .concat(),
        )
    };
    let line = |xml: String| {
        let text = breve::print(&read(&xml).score).unwrap();
        text.lines().last().unwrap().to_owned()
    };
    assert_eq!(
        line(slur("down", "above")),
        "Violin: (C5/4 D5 E5) F5",
        "away from the stems"
    );
    assert_eq!(line(slur("up", "below")), "Violin: (C5/4 D5 E5) F5");
    assert_eq!(
        line(slur("up", "above")),
        "Violin: ^(C5/4 D5 E5) F5",
        "on the stems' side"
    );
    assert_eq!(line(slur("down", "below")), "Violin: _(C5/4 D5 E5) F5");
}

#[test]
fn a_hairpin_above_keeps_its_side_and_one_below_does_not() {
    let wedge = |side: &str| {
        let open = format!(
            "<direction placement=\"{side}\"><direction-type><wedge type=\"crescendo\" number=\"1\"/></direction-type></direction>"
        );
        let close = "<direction><direction-type><wedge type=\"stop\" number=\"1\"/></direction-type></direction>";
        let xml = one_voice(
            &open,
            &[
                note('C', "down", ""),
                note('D', "down", ""),
                close.to_owned(),
                note('E', "down", ""),
                note('F', "down", ""),
            ]
            .concat(),
        );
        let text = breve::print(&read(&xml).score).unwrap();
        text.lines().last().unwrap().to_owned()
    };
    assert!(
        wedge("above").starts_with("Violin: ^cresc( C5/4"),
        "{}",
        wedge("above")
    );
    assert!(
        wedge("below").starts_with("Violin: cresc( C5/4"),
        "{}",
        wedge("below")
    );
}
