//! Scores built by hand, shared by the integration tests.
#![allow(dead_code)]

pub mod generate;

use breve::model::*;

pub fn f(num: i64, den: i64) -> Fraction {
    Fraction::new(num, den)
}

pub fn note(pitch: &str, duration: &str) -> EventSpec {
    EventSpec::new(EventKind::Note {
        pitch: pitch.parse().unwrap(),
        duration: duration.parse().unwrap(),
    })
}

pub fn chord(pitches: &[&str], duration: &str) -> EventSpec {
    EventSpec::new(EventKind::Chord {
        pitches: pitches.iter().map(|p| p.parse().unwrap()).collect(),
        duration: duration.parse().unwrap(),
    })
}

pub fn bar(b: &mut ScoreBuilder, number: u32, key: &str, meter: &str) -> usize {
    b.bar(number, key.parse().unwrap(), meter.parse().unwrap(), None)
        .unwrap()
}

pub fn symbol(s: &str) -> ChordItem {
    ChordItem::Symbol(s.parse().unwrap())
}

/// The complete example of `SPEC.md` section 19, built in document order.
pub fn section_19() -> Score {
    let mut b = ScoreBuilder::new();
    b.header(Header {
        version: breve::language_version().into(),
        title: Some("Example".into()),
        composer: None,
        extensions: Vec::new(),
    });
    let vn = b
        .instrument("Vn", Some("Violin"), &[(None, Some(Clef::Treble))])
        .unwrap()[0];
    let pf = b
        .instrument(
            "Pf",
            Some("Piano"),
            &[
                (Some("R"), Some(Clef::Treble)),
                (Some("L"), Some(Clef::Bass)),
            ],
        )
        .unwrap();
    let (pr, pl) = (pf[0], pf[1]);

    bar(&mut b, 9, "D", "4/4");
    b.tempo(f(0, 1), TempoItem::Tempo(72)).unwrap();
    b.tempo(f(0, 1), TempoItem::Text(Text::new("Andante")))
        .unwrap();
    b.chord(f(0, 1), symbol("D")).unwrap();
    b.chord(f(1, 2), symbol("G/B")).unwrap();
    b.voice(vn, 1).unwrap();
    b.event(
        note("A4", "/2")
            .dynamic(Dynamic::Mp)
            .text(Text::new("dolce"))
            .mark(Mark::Tr),
    )
    .unwrap();
    b.event(note("B4", "/4").mark(Mark::Turn)).unwrap();
    b.event(note("C#5", "/4")).unwrap();
    b.voice(pr, 1).unwrap();
    b.event(chord(&["D4", "F#4", "A4"], "/2")).unwrap();
    b.event(chord(&["D4", "G4", "B4"], "/2")).unwrap();
    b.voice(pl, 1).unwrap();
    b.event(note("D3", "/2")).unwrap();
    b.event(note("B2", "/2")).unwrap();

    let bar10 = bar(&mut b, 10, "D", "4/4");
    let rit = b
        .open_span(
            SpanKind::Rit { to: Some(56) },
            Anchor::Beat {
                bar: bar10,
                offset: f(1, 2),
                scope: BeatScope::Score,
            },
        )
        .unwrap();
    b.chord(f(0, 1), symbol("A7")).unwrap();
    b.voice(vn, 1).unwrap();
    let d5 = b
        .event(note("D5", "/4").connector(Connector::Gliss))
        .unwrap();
    let cresc = b.open_span(SpanKind::Cresc, Anchor::Event(d5)).unwrap();
    b.event(note("A5", "/4")).unwrap();
    b.event(note("G5", "/2").mark(Mark::Tr)).unwrap();
    b.voice(pr, 1).unwrap();
    b.event(chord(&["C#4", "E4", "G4"], "/1").mark(Mark::Arp))
        .unwrap();
    b.voice(pl, 1).unwrap();
    let a2 = b.event(note("A2", "/1")).unwrap();
    let ped = b.open_span(SpanKind::Pedal, Anchor::Event(a2)).unwrap();

    bar(&mut b, 11, "D", "4/4");
    b.tempo(f(3, 4), TempoItem::Fermata).unwrap();
    b.chord(f(0, 1), symbol("D/F#")).unwrap();
    b.voice(vn, 1).unwrap();
    let fs5 = b.event(note("F#5", "/2.")).unwrap();
    b.close_span(cresc, Anchor::Event(fs5)).unwrap();
    b.event(note("E5", "/4").dynamic(Dynamic::F)).unwrap();
    b.voice(pr, 1).unwrap();
    b.event(chord(&["D4", "F#4", "A4"], "/2.")).unwrap();
    b.event(chord(&["C#4", "E4", "A4"], "/4")).unwrap();
    b.voice(pl, 1).unwrap();
    let fs2 = b.event(note("F#2", "/2.")).unwrap();
    b.close_span(ped, Anchor::Event(fs2)).unwrap();
    b.event(note("A2", "/4")).unwrap();

    let bar12 = bar(&mut b, 12, "D", "4/4");
    b.close_span(
        rit,
        Anchor::Beat {
            bar: bar12,
            offset: f(0, 1),
            scope: BeatScope::Score,
        },
    )
    .unwrap();
    b.tempo(f(0, 1), TempoItem::ATempo).unwrap();
    b.chord(f(0, 1), symbol("D")).unwrap();
    b.voice(vn, 1).unwrap();
    b.event(note("D5", "/1").dynamic(Dynamic::P)).unwrap();
    b.voice(pr, 1).unwrap();
    b.event(chord(&["D4", "F#4", "A4"], "/1")).unwrap();
    b.voice(pl, 1).unwrap();
    b.event(note("D2", "/1")).unwrap();

    b.build().unwrap()
}
