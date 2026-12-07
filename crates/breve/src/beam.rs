//! Which notes are beamed together (story 045). Breve has no beaming syntax,
//! so beams follow the meter; the rule is in `docs/mei.md`.

use std::ops::Range;

use crate::model::{EventKind, Fraction, Score, Timing, Value, VoiceItem};
use crate::spell::BarContext;

/// The runs of `items`, at the top of a voice in `bar`, to beam: index ranges
/// from a group's first note to its last, markers between them included.
pub(crate) fn groups(
    score: &Score,
    timing: &Timing,
    bar: usize,
    items: &[VoiceItem],
) -> Vec<Range<usize>> {
    let context = BarContext::of(&score.bars()[bar], bar == 0);
    let (beat, group) = (context.beat(), context.group());
    let shift = context.shift();
    struct Run {
        items: Vec<usize>,
        beat: i64,
        group: Option<i64>,
        eighths: bool,
        /// Follows the run before with nothing breaking between them.
        joined: bool,
    }
    let floor = |f: Fraction| f.numer().div_euclid(f.denom());
    let mut runs: Vec<Run> = Vec::new();
    let mut open = false;
    for (k, item) in items.iter().enumerate() {
        match item {
            VoiceItem::Marker(_) => {}
            VoiceItem::Event(id) if beamable(score, *id) => {
                let at = timing.event(*id).onset + shift;
                let b = floor(at / beat);
                let eighth = is_plain_eighth(score, *id);
                match runs.last_mut() {
                    Some(run) if open && run.beat == b => {
                        run.items.push(k);
                        run.eighths &= eighth;
                    }
                    _ => {
                        runs.push(Run {
                            items: vec![k],
                            beat: b,
                            group: group.map(|g| floor(at / g)),
                            eighths: eighth,
                            joined: open,
                        });
                        open = true;
                    }
                }
            }
            _ => open = false,
        }
    }
    let mut merged: Vec<Run> = Vec::new();
    for run in runs {
        match merged.last_mut() {
            Some(last)
                if run.joined
                    && last.eighths
                    && run.eighths
                    && last.group.is_some()
                    && last.group == run.group =>
            {
                last.items.extend(run.items);
            }
            _ => merged.push(run),
        }
    }
    merged
        .into_iter()
        .filter(|r| r.items.len() > 1)
        .map(|r| r.items[0]..r.items[r.items.len() - 1] + 1)
        .collect()
}

/// The runs inside a tuplet: consecutive beamable notes, whatever the beat.
pub(crate) fn tuplet_groups(score: &Score, items: &[VoiceItem]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut run: Vec<usize> = Vec::new();
    let mut close = |run: &mut Vec<usize>| {
        if run.len() > 1 {
            out.push(run[0]..run[run.len() - 1] + 1);
        }
        run.clear();
    };
    for (k, item) in items.iter().enumerate() {
        match item {
            VoiceItem::Marker(_) => {}
            VoiceItem::Event(id) if beamable(score, *id) => run.push(k),
            _ => close(&mut run),
        }
    }
    close(&mut run);
    out
}

/// Whether a grace group's notes are beamed: two or more, all beamable.
pub(crate) fn grace_beamed(score: &Score, events: &[crate::model::EventId]) -> bool {
    events.len() > 1 && events.iter().all(|id| beamable(score, *id))
}

/// A note, chord or hit of an eighth or shorter.
fn beamable(score: &Score, id: crate::model::EventId) -> bool {
    match &score.event(id).kind {
        EventKind::Note { duration, .. }
        | EventKind::Chord { duration, .. }
        | EventKind::Hit { duration, .. } => duration.value().denominator() >= 8,
        _ => false,
    }
}

fn is_plain_eighth(score: &Score, id: crate::model::EventId) -> bool {
    score
        .event(id)
        .kind
        .duration()
        .is_some_and(|d| d.value() == Value::Eighth && d.dots() == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    /// The beamed groups of the first voice of bar 1, as the notes' pitches.
    fn beams(meter: &str, notes: &str) -> Vec<String> {
        let text = format!("bar 1 key=C meter={meter}\nVn: {notes}\n");
        let score = parse(&text).unwrap();
        let timing = score.timing();
        let voice = &score.bars()[0].voices[0];
        groups(&score, &timing, 0, &voice.items)
            .into_iter()
            .map(|r| {
                voice.items[r]
                    .iter()
                    .filter_map(|i| match i {
                        VoiceItem::Event(id) => match &score.event(*id).kind {
                            EventKind::Note { pitch, .. } => Some(pitch.to_string()),
                            EventKind::Chord { .. } => Some("[]".to_owned()),
                            _ => None,
                        },
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }

    #[test]
    fn eighths_beam_by_the_half_bar_in_four() {
        assert_eq!(
            beams("4/4", "C5/8 D5 E5 F5 G5 A5 B5 C6"),
            ["C5 D5 E5 F5", "G5 A5 B5 C6"]
        );
        assert_eq!(
            beams("12/8", "C5/8 D5 E5 F5 G5 A5 B5 C6 D6 E6 F6 G6"),
            ["C5 D5 E5 F5 G5 A5", "B5 C6 D6 E6 F6 G6"]
        );
    }

    #[test]
    fn eighths_beam_by_the_beat_without_a_group() {
        assert_eq!(
            beams("3/4", "C5/8 D5 E5 F5 G5 A5"),
            ["C5 D5", "E5 F5", "G5 A5"]
        );
        assert_eq!(
            beams("6/8", "C5/8 D5 E5 F5 G5 A5"),
            ["C5 D5 E5", "F5 G5 A5"]
        );
        assert_eq!(beams("2/4", "C5/8 D5 E5 F5"), ["C5 D5", "E5 F5"]);
    }

    #[test]
    fn shorter_values_beam_by_the_beat() {
        assert_eq!(
            beams("4/4", "C5/16 D5 E5 F5 G5 A5 B5 C6 C5/2"),
            ["C5 D5 E5 F5", "G5 A5 B5 C6"]
        );
        assert_eq!(
            beams("4/4", "C5/8 D5/16 E5 F5/8 G5 C5/2"),
            ["C5 D5 E5", "F5 G5"],
            "a half bar with sixteenths splits at the beat"
        );
        assert_eq!(
            beams("4/4", "C5/8. D5/16 E5/8. F5/16 C5/2"),
            ["C5 D5", "E5 F5"]
        );
    }

    #[test]
    fn rests_and_longer_notes_break_and_one_note_keeps_its_flag() {
        assert_eq!(
            beams("4/4", "C5/8 r D5 E5 F5/4 G5/8 A5"),
            ["D5 E5", "G5 A5"]
        );
        assert_eq!(
            beams("4/4", "C5/4 D5/8 E5/4 F5/8 G5/4"),
            Vec::<String>::new()
        );
        assert_eq!(beams("4/4", "[C5 E5]/8 [D5 F5] C5/2."), ["[] []"]);
    }

    #[test]
    fn a_pickup_beams_on_the_bar_s_real_beats() {
        let score = parse("breve 0.4\ninstrument Vn name=\"V\"\n\nbar 0 key=C meter=4/4 len=3/8\nVn: C5/8 D5 E5\n\nbar 1\nVn: C5/1\n").unwrap();
        let timing = score.timing();
        let items = &score.bars()[0].voices[0].items;
        assert_eq!(groups(&score, &timing, 0, items), vec![0..3]);
    }

    #[test]
    fn tuplets_and_grace_groups_beam_within_themselves() {
        let score =
            parse("bar 1 key=C meter=4/4\nVn: 3{C5/8 D5 E5} {F5/16 G5} A5/4 r/2\n").unwrap();
        let voice = &score.bars()[0].voices[0];
        let VoiceItem::Tuplet(t) = &voice.items[0] else {
            panic!()
        };
        assert_eq!(tuplet_groups(&score, &t.items), vec![0..3]);
        let VoiceItem::Grace(g) = &voice.items[1] else {
            panic!()
        };
        assert!(grace_beamed(&score, &g.events));
        let timing = score.timing();
        assert!(groups(&score, &timing, 0, &voice.items).is_empty());
    }
}
