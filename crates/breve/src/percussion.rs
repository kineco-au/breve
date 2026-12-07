//! What every reader shares for percussion (story 120): a sound told from a
//! name, and where each sound of a staff is drawn.

use crate::model::{Clef, DRUM_SET, Head, Place, Sound, Step, drum_set_place, drum_set_sound};

/// Words in an instrument's or part's name, in English, Italian, German and
/// French, and the sound they name; longer words are tried first.
const NAMES: &[(&str, Sound)] = &[
    ("acoustic bass drum", Sound::AcousticBassDrum),
    ("grosse caisse", Sound::BassDrum),
    ("große trommel", Sound::BassDrum),
    ("grosse trommel", Sound::BassDrum),
    ("gran cassa", Sound::BassDrum),
    ("grancassa", Sound::BassDrum),
    ("bass drum", Sound::BassDrum),
    ("bassdrum", Sound::BassDrum),
    ("kick", Sound::BassDrum),
    ("b.d.", Sound::BassDrum),
    ("b. d.", Sound::BassDrum),
    ("schellentrommel", Sound::Tambourine),
    ("tambourine", Sound::Tambourine),
    ("tamburello", Sound::Tambourine),
    ("tamburino", Sound::Tambourine),
    ("tambourin", Sound::Tambourine),
    ("pandereta", Sound::Tambourine),
    ("tamb.", Sound::Tambourine),
    ("cross stick", Sound::SideStick),
    ("side stick", Sound::SideStick),
    ("rim shot", Sound::SideStick),
    ("caisse claire", Sound::Snare),
    ("kleine trommel", Sound::Snare),
    ("tamburo militare", Sound::Snare),
    ("side drum", Sound::Snare),
    ("snare", Sound::Snare),
    ("s.d.", Sound::Snare),
    ("tambour", Sound::Snare),
    ("tamburo", Sound::Snare),
    ("drum", Sound::Snare),
    ("hand clap", Sound::HandClap),
    ("pedal hi-hat", Sound::PedalHiHat),
    ("open hi-hat", Sound::OpenHiHat),
    ("charleston", Sound::ClosedHiHat),
    ("hi-hat", Sound::ClosedHiHat),
    ("hihat", Sound::ClosedHiHat),
    ("hi hat", Sound::ClosedHiHat),
    ("floor tom", Sound::LowFloorTom),
    ("high tom", Sound::HighTom),
    ("low tom", Sound::LowTom),
    ("tom-tom", Sound::LowMidTom),
    ("tom", Sound::LowMidTom),
    ("ride bell", Sound::RideBell),
    ("ride", Sound::Ride),
    ("splash", Sound::Splash),
    ("china", Sound::China),
    ("tam-tam", Sound::China),
    ("tamtam", Sound::China),
    ("gong", Sound::China),
    ("crash", Sound::Crash),
    ("cymbales", Sound::Crash),
    ("cymbals", Sound::Crash),
    ("cymbal", Sound::Crash),
    ("piatti", Sound::Crash),
    ("piatto", Sound::Crash),
    ("becken", Sound::Crash),
    ("platillos", Sound::Crash),
    ("cym.", Sound::Crash),
    ("vibraslap", Sound::Vibraslap),
    ("cowbell", Sound::Cowbell),
    ("kuhglocke", Sound::Cowbell),
    ("cencerro", Sound::Cowbell),
    ("bongo", Sound::HighBongo),
    ("conga", Sound::LowConga),
    ("timbale", Sound::HighTimbale),
    ("agogo", Sound::HighAgogo),
    ("cabasa", Sound::Cabasa),
    ("maracas", Sound::Maracas),
    ("whistle", Sound::ShortWhistle),
    ("guiro", Sound::LongGuiro),
    ("claves", Sound::Claves),
    ("temple block", Sound::HighWoodBlock),
    ("woodblock", Sound::HighWoodBlock),
    ("wood block", Sound::HighWoodBlock),
    ("cuica", Sound::OpenCuica),
    ("triangolo", Sound::OpenTriangle),
    ("triangle", Sound::OpenTriangle),
    ("triangel", Sound::OpenTriangle),
    ("tri.", Sound::OpenTriangle),
];

/// The sound a name names, if a word of the table is in it.
pub(crate) fn sound_named(name: &str) -> Option<Sound> {
    let name = name.to_lowercase();
    if name.contains("timpan") || name.contains("pauke") {
        return None;
    }
    NAMES
        .iter()
        .find(|(word, _)| name.contains(word))
        .map(|(_, s)| *s)
}

/// One hit as a reader found it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct HitIn {
    pub(crate) sound: Option<Sound>,
    /// Where the source drew it, with its notehead.
    pub(crate) place: Option<Place>,
    pub(crate) ghost: bool,
    pub(crate) open: bool,
}

/// How a staff's hits are drawn: its clef, each sound's place, the sounds it
/// adds, and the sounds moved from where the source drew them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kit {
    pub(crate) clef: Clef,
    pub(crate) places: Vec<(Sound, Place)>,
    pub(crate) added: Vec<(Place, Sound)>,
    pub(crate) moved: Vec<Sound>,
}

impl Kit {
    /// The hit as drawn: its place, open for an open hi-hat on a drum set.
    pub(crate) fn hit(&self, hit: &HitIn) -> Option<crate::model::Hit> {
        let sound = hit.sound?;
        let (sound, open) = match (self.clef, sound) {
            (Clef::Perc, Sound::OpenHiHat) => (Sound::ClosedHiHat, true),
            (Clef::Perc, Sound::ClosedHiHat) => (sound, hit.open),
            _ => (sound, false),
        };
        let place = self.places.iter().find(|(s, _)| *s == sound)?.1;
        Some(crate::model::Hit {
            place,
            open,
            ghost: hit.ghost,
        })
    }
}

/// Drawn with an x notehead when the source does not say.
fn cymbal(sound: Sound) -> bool {
    matches!(
        sound,
        Sound::Crash | Sound::Crash2 | Sound::China | Sound::Splash | Sound::Ride | Sound::Ride2
    )
}

/// A staff's sound, told from its place on a five-line staff when the
/// source does not say.
pub(crate) fn resolve(hit: &mut HitIn, lines: u8) {
    if hit.sound.is_none() && lines == 5 {
        hit.sound = hit.place.and_then(drum_set_sound);
    }
}

/// Places a staff's sounds (decided 2026-12-08): one sound is a one-line
/// staff; otherwise the drum set, a sound with a fixed place drawn there,
/// another at the source's place if free, else the next free place above the
/// staff, in order of first use.
pub(crate) fn kit(hits: &[HitIn]) -> Option<Kit> {
    let mut order: Vec<(Sound, Option<Place>)> = Vec::new();
    for h in hits {
        let Some(sound) = h.sound else { continue };
        let sound = if sound == Sound::OpenHiHat {
            Sound::ClosedHiHat
        } else {
            sound
        };
        if !order.iter().any(|(s, _)| *s == sound) {
            order.push((sound, h.place));
        }
    }
    let raw: Vec<Sound> = hits.iter().filter_map(|h| h.sound).collect();
    let mut distinct = raw.clone();
    distinct.sort();
    distinct.dedup();
    match distinct.as_slice() {
        [] => None,
        [one] => {
            let line = Place::new(Step::B, 4, None);
            let moved = hits
                .iter()
                .any(|h| h.place.is_some_and(|p| p != line))
                .then_some(*one)
                .into_iter()
                .collect();
            Some(Kit {
                clef: Clef::Perc1,
                places: vec![(*one, line)],
                added: vec![(line, *one)],
                moved,
            })
        }
        _ => {
            let mut places: Vec<(Sound, Place)> = Vec::new();
            let mut added: Vec<(Place, Sound)> = Vec::new();
            let mut moved = Vec::new();
            let taken = |p: Place, added: &[(Place, Sound)]| {
                drum_set_sound(p).is_some() || added.iter().any(|(q, _)| *q == p)
            };
            for (sound, source) in &order {
                if let Some(p) = drum_set_place(*sound) {
                    places.push((*sound, p));
                    if source.is_some_and(|s| s != p) {
                        moved.push(*sound);
                    }
                    continue;
                }
                let place = match source {
                    Some(p) if !taken(*p, &added) => *p,
                    _ => {
                        let head: Option<Head> = match source {
                            Some(p) => p.head,
                            None => cymbal(*sound).then_some(Head::X),
                        };
                        let top = DRUM_SET.iter().map(|(p, _)| p.loc(5)).max().unwrap_or(10);
                        let p = (top + 1..)
                            .filter_map(|loc| Place::at_loc(loc, 5, head))
                            .find(|p| !taken(*p, &added))
                            .expect("a free place above the staff");
                        if source.is_some() {
                            moved.push(*sound);
                        }
                        p
                    }
                };
                places.push((*sound, place));
                added.push((place, *sound));
            }
            added.sort_by_key(|(p, _)| p.sort_key());
            Some(Kit {
                clef: Clef::Perc,
                places,
                added,
                moved,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(sound: Sound, place: Option<&str>) -> HitIn {
        HitIn {
            sound: Some(sound),
            place: place.map(|p| p.parse().unwrap()),
            ..HitIn::default()
        }
    }

    #[test]
    fn names_tell_sounds_in_four_languages() {
        assert_eq!(sound_named("Piatti"), Some(Sound::Crash));
        assert_eq!(sound_named("Grosse Trommel"), Some(Sound::BassDrum));
        assert_eq!(sound_named("Tambourin  "), Some(Sound::Tambourine));
        assert_eq!(sound_named("Tambour"), Some(Sound::Snare));
        assert_eq!(sound_named("Triangle"), Some(Sound::OpenTriangle));
        assert_eq!(sound_named("Timpani"), None);
        assert_eq!(sound_named("Violin"), None);
    }

    #[test]
    fn one_sound_is_a_one_line_staff() {
        let kit = kit(&[hit(Sound::Crash, Some("E5")), hit(Sound::Crash, Some("C5"))]).unwrap();
        assert_eq!(kit.clef, Clef::Perc1);
        assert_eq!(kit.added[0].0.to_string(), "B4");
        assert_eq!(kit.moved, vec![Sound::Crash]);
    }

    #[test]
    fn fixed_sounds_go_to_the_drum_set_and_others_to_free_places() {
        let kit = kit(&[
            hit(Sound::BassDrum, Some("F4")),
            hit(Sound::Cowbell, Some("E5t")),
            hit(Sound::Tambourine, Some("C5")),
            hit(Sound::Crash, Some("B5x")),
        ])
        .unwrap();
        assert_eq!(kit.clef, Clef::Perc);
        let at = |s: Sound| {
            kit.places
                .iter()
                .find(|(t, _)| *t == s)
                .unwrap()
                .1
                .to_string()
        };
        assert_eq!(at(Sound::BassDrum), "F4");
        assert_eq!(at(Sound::Cowbell), "E5t", "a free source place is kept");
        assert_eq!(at(Sound::Tambourine), "B5", "the snare's place is taken");
        assert_eq!(at(Sound::Crash), "A5x");
        assert_eq!(kit.moved, vec![Sound::Tambourine, Sound::Crash]);
    }

    #[test]
    fn an_open_hi_hat_is_the_hi_hat_played_open() {
        let kit = kit(&[hit(Sound::BassDrum, None), hit(Sound::OpenHiHat, None)]).unwrap();
        let h = kit.hit(&hit(Sound::OpenHiHat, None)).unwrap();
        assert_eq!(h.place.to_string(), "G5x");
        assert!(h.open);
    }
}
