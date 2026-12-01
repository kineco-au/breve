//! General MIDI program names, and the program an instrument's name suggests.

/// The 128 General MIDI melodic programs; program `n` is `GM_NAMES[n - 1]`.
pub const GM_NAMES: [&str; 128] = [
    "Acoustic Grand Piano",
    "Bright Acoustic Piano",
    "Electric Grand Piano",
    "Honky-tonk Piano",
    "Electric Piano 1",
    "Electric Piano 2",
    "Harpsichord",
    "Clavinet",
    "Celesta",
    "Glockenspiel",
    "Music Box",
    "Vibraphone",
    "Marimba",
    "Xylophone",
    "Tubular Bells",
    "Dulcimer",
    "Drawbar Organ",
    "Percussive Organ",
    "Rock Organ",
    "Church Organ",
    "Reed Organ",
    "Accordion",
    "Harmonica",
    "Tango Accordion",
    "Acoustic Guitar (nylon)",
    "Acoustic Guitar (steel)",
    "Electric Guitar (jazz)",
    "Electric Guitar (clean)",
    "Electric Guitar (muted)",
    "Overdriven Guitar",
    "Distortion Guitar",
    "Guitar Harmonics",
    "Acoustic Bass",
    "Electric Bass (finger)",
    "Electric Bass (pick)",
    "Fretless Bass",
    "Slap Bass 1",
    "Slap Bass 2",
    "Synth Bass 1",
    "Synth Bass 2",
    "Violin",
    "Viola",
    "Cello",
    "Contrabass",
    "Tremolo Strings",
    "Pizzicato Strings",
    "Orchestral Harp",
    "Timpani",
    "String Ensemble 1",
    "String Ensemble 2",
    "Synth Strings 1",
    "Synth Strings 2",
    "Choir Aahs",
    "Voice Oohs",
    "Synth Voice",
    "Orchestra Hit",
    "Trumpet",
    "Trombone",
    "Tuba",
    "Muted Trumpet",
    "French Horn",
    "Brass Section",
    "Synth Brass 1",
    "Synth Brass 2",
    "Soprano Sax",
    "Alto Sax",
    "Tenor Sax",
    "Baritone Sax",
    "Oboe",
    "English Horn",
    "Bassoon",
    "Clarinet",
    "Piccolo",
    "Flute",
    "Recorder",
    "Pan Flute",
    "Blown Bottle",
    "Shakuhachi",
    "Whistle",
    "Ocarina",
    "Lead 1 (square)",
    "Lead 2 (sawtooth)",
    "Lead 3 (calliope)",
    "Lead 4 (chiff)",
    "Lead 5 (charang)",
    "Lead 6 (voice)",
    "Lead 7 (fifths)",
    "Lead 8 (bass + lead)",
    "Pad 1 (new age)",
    "Pad 2 (warm)",
    "Pad 3 (polysynth)",
    "Pad 4 (choir)",
    "Pad 5 (bowed)",
    "Pad 6 (metallic)",
    "Pad 7 (halo)",
    "Pad 8 (sweep)",
    "FX 1 (rain)",
    "FX 2 (soundtrack)",
    "FX 3 (crystal)",
    "FX 4 (atmosphere)",
    "FX 5 (brightness)",
    "FX 6 (goblins)",
    "FX 7 (echoes)",
    "FX 8 (sci-fi)",
    "Sitar",
    "Banjo",
    "Shamisen",
    "Koto",
    "Kalimba",
    "Bagpipe",
    "Fiddle",
    "Shanai",
    "Tinkle Bell",
    "Agogo",
    "Steel Drums",
    "Woodblock",
    "Taiko Drum",
    "Melodic Tom",
    "Synth Drum",
    "Reverse Cymbal",
    "Guitar Fret Noise",
    "Breath Noise",
    "Seashore",
    "Bird Tweet",
    "Telephone Ring",
    "Helicopter",
    "Applause",
    "Gunshot",
];

pub(super) const PIANO: u8 = 1;
pub(super) const PIZZICATO: u8 = 46;
pub(super) const TRUMPET: u8 = 57;
pub(super) const MUTED_TRUMPET: u8 = 60;
pub(super) const CHOIR: u8 = 53;

/// Two-word names, matched before single words.
const PHRASES: &[(&str, &str, u8)] = &[
    ("english", "horn", 70),
    ("cor", "anglais", 70),
    ("french", "horn", 61),
    ("double", "bass", 44),
    ("string", "bass", 44),
    ("bass", "guitar", 34),
    ("electric", "bass", 34),
    ("electric", "guitar", 28),
    ("electric", "piano", 5),
    ("bass", "clarinet", 72),
    ("bass", "trombone", 58),
    ("soprano", "sax", 65),
    ("soprano", "saxophone", 65),
    ("alto", "sax", 66),
    ("alto", "saxophone", 66),
    ("tenor", "sax", 67),
    ("tenor", "saxophone", 67),
    ("baritone", "sax", 68),
    ("baritone", "saxophone", 68),
];

/// Single words, in order of preference.
const WORDS: &[(&str, u8)] = &[
    ("piccolo", 73),
    ("flute", 74),
    ("recorder", 75),
    ("oboe", 69),
    ("clarinet", 72),
    ("contrabassoon", 71),
    ("bassoon", 71),
    ("sax", 66),
    ("saxophone", 66),
    ("horn", 61),
    ("trumpet", 57),
    ("cornet", 57),
    ("flugelhorn", 57),
    ("trombone", 58),
    ("tuba", 59),
    ("euphonium", 59),
    ("violin", 41),
    ("fiddle", 111),
    ("viola", 42),
    ("violoncello", 43),
    ("cello", 43),
    ("contrabass", 44),
    ("strings", 49),
    ("harp", 47),
    ("timpani", 48),
    ("glockenspiel", 10),
    ("vibraphone", 12),
    ("marimba", 13),
    ("xylophone", 14),
    ("celesta", 9),
    ("harpsichord", 7),
    ("organ", 20),
    ("accordion", 22),
    ("harmonica", 23),
    ("guitar", 25),
    ("banjo", 106),
    ("sitar", 105),
    ("koto", 108),
    ("bagpipe", 110),
    ("bagpipes", 110),
    ("piano", 1),
    ("pianoforte", 1),
    ("keyboard", 1),
];

/// Words that name a singer.
const VOICES: &[&str] = &[
    "voice",
    "vocals",
    "choir",
    "chorus",
    "soprano",
    "mezzo",
    "mezzo-soprano",
    "alto",
    "contralto",
    "countertenor",
    "tenor",
    "baritone",
];

/// Short names, matched whole with any trailing digits dropped.
const SHORTS: &[(&str, u8)] = &[
    ("vn", 41),
    ("vln", 41),
    ("va", 42),
    ("vla", 42),
    ("vc", 43),
    ("vlc", 43),
    ("cb", 44),
    ("db", 44),
    ("fl", 74),
    ("picc", 73),
    ("ob", 69),
    ("cl", 72),
    ("bn", 71),
    ("bsn", 71),
    ("hn", 61),
    ("tpt", 57),
    ("tp", 57),
    ("tbn", 58),
    ("tba", 59),
    ("hp", 47),
    ("timp", 48),
    ("pf", 1),
    ("pno", 1),
    ("org", 20),
    ("gtr", 25),
];

fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn by_name(name: &str, choir: bool) -> Option<u8> {
    let words = words(name);
    for pair in words.windows(2) {
        if let Some(&(_, _, p)) = PHRASES
            .iter()
            .find(|(a, b, _)| pair[0] == *a && pair[1] == *b)
        {
            return Some(p);
        }
    }
    if let Some(&(_, p)) = WORDS.iter().find(|(w, _)| words.iter().any(|x| x == w)) {
        return Some(p);
    }
    if words.iter().any(|w| VOICES.contains(&w.as_str())) {
        return Some(CHOIR);
    }
    words
        .iter()
        .any(|w| w == "bass")
        .then_some(if choir { CHOIR } else { 44 })
}

pub(super) fn is_voice(name: &str) -> bool {
    words(name).iter().any(|w| VOICES.contains(&w.as_str()))
}

pub(super) fn program_in(name: Option<&str>, short: &str, choir: bool) -> u8 {
    name.and_then(|n| by_name(n, choir))
        .or_else(|| {
            let s = short.trim_end_matches(|c: char| c.is_ascii_digit());
            SHORTS
                .iter()
                .find(|(w, _)| w.eq_ignore_ascii_case(s))
                .map(|&(_, p)| p)
        })
        .or_else(|| by_name(short, choir))
        .unwrap_or(PIANO)
}

/// The program an instrument's full name (else its short name) suggests;
/// Acoustic Grand Piano when nothing matches. A score with singers plays a
/// lone "Bass" as a voice: see [`program_for`](super::program_for).
pub fn default_program(name: Option<&str>, short: &str) -> u8 {
    program_in(name, short, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_choose_programs() {
        let p = |name: &str| default_program(Some(name), "X");
        assert_eq!(p("Violin I"), 41);
        assert_eq!(p("Clarinet in B♭"), 72);
        assert_eq!(p("Bass Clarinet"), 72);
        assert_eq!(p("Horn in F"), 61);
        assert_eq!(p("English Horn"), 70);
        assert_eq!(p("Alto Saxophone"), 66);
        assert_eq!(p("Soprano"), CHOIR);
        assert_eq!(p("Double Bass"), 44);
        assert_eq!(p("Ondes Martenot"), PIANO);
        assert_eq!(default_program(None, "Vc2"), 43);
        assert_eq!(program_in(Some("Bass"), "B", true), CHOIR);
        assert_eq!(GM_NAMES[40], "Violin");
        assert_eq!(GM_NAMES[127], "Gunshot");
    }
}
