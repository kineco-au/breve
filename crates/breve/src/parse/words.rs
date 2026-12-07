//! The valid words listed by an unknown-word error, and the nearest one.

pub(crate) const LINE_TYPES: &[&str] = &[
    "breve",
    "title",
    "composer",
    "instrument",
    "perc",
    "group",
    "subgroup",
    "ext",
    "movement",
    "bar",
    "tempo:",
    "chords:",
    "Staff:",
    "Staff dyn:",
];

/// Lowercase words that start a note-line item.
pub(crate) const NOTE_WORDS: &[&str] = &[
    "r", "s", "cresc(", "dim(", "tr(", "8va(", "8vb(", "ped(", "trem{",
];

pub(crate) const DYN_WORDS: &[&str] = &[
    "cresc(", "dim(", "<pppp>", "<ppp>", "<pp>", "<p>", "<mp>", "<mf>", "<f>", "<ff>", "<fff>",
    "<ffff>", "<fp>", "<sf>", "<sfz>", "<fz>", "<rfz>",
];

pub(crate) const TEMPO_WORDS: &[&str] = &["tempo=", "a-tempo", "rit(", "accel(", "!ferm"];

pub(crate) const TEMPO_MARKS: &[&str] = &["!ferm"];

pub(crate) const CONNECTORS: &[&str] = &["~", "~gliss", "~port"];

/// Marks after `!`: section 14's table, then the percussion marks of one note.
pub(crate) const MARK_WORDS: &[&str] = &[
    "stacc", "stacciss", "ten", "acc", "marc", "ferm", "tr", "turn", "mord", "arp", "trem",
    "trem8", "trem16", "trem32", "open", "ghost",
];

/// What `<…>` accepts in a note line: the dynamics, then the changes (section 14).
pub(crate) const MARKERS: &[&str] = &[
    "pppp",
    "ppp",
    "pp",
    "p",
    "mp",
    "mf",
    "f",
    "ff",
    "fff",
    "ffff",
    "fp",
    "sf",
    "sfz",
    "fz",
    "rfz",
    "clef=treble",
    "clef=bass",
    "clef=alto",
    "clef=tenor",
    "pizz",
    "arco",
    "mute=on",
    "mute=off",
    "breath",
    "caesura",
    "staff=",
];

/// The nearest valid word: one within two edits (one for a word of two or three
/// letters, none for a single letter), or else the longest that starts `word`
/// (`staccato` → `stacc`).
pub(crate) fn suggest(word: &str, valid: &[&'static str]) -> Option<&'static str> {
    nearest(word, valid.iter().copied())
}

/// The nearest valid word within `max` edits, whatever its length. On a tie,
/// one reached by deleting letters wins: `min7` → `m7`, not `maj7`.
pub(crate) fn within(word: &str, valid: &[&'static str], max: usize) -> Option<&'static str> {
    valid
        .iter()
        .map(|v| (distance(word, v), !by_deleting(word, v), *v))
        .filter(|&(d, _, _)| d <= max)
        .min_by_key(|&(d, not_deleted, _)| (d, not_deleted))
        .map(|(_, _, v)| v)
}

pub(crate) fn suggest_owned<'a>(word: &str, valid: &'a [String]) -> Option<&'a str> {
    nearest(word, valid.iter().map(String::as_str))
}

fn nearest<'a>(word: &str, valid: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    if word.is_empty() {
        return None;
    }
    let valid: Vec<&str> = valid.collect();
    let bare = |v: &str| v.trim_end_matches(['(', '=', ':']).to_owned();
    valid
        .iter()
        .map(|v| (distance(word, &bare(v)), bare(v).chars().count(), *v))
        .filter(|&(d, len, _)| d <= 2.min(len / 2))
        .min_by_key(|&(d, _, v)| (d, !by_deleting(word, &bare(v))))
        .map(|(_, _, v)| v)
        .or_else(|| {
            valid
                .iter()
                .filter(|v| bare(v).chars().count() >= 3 && word.starts_with(&bare(v)))
                .max_by_key(|v| v.len())
                .copied()
        })
}

/// True if `v` is `word` with some letters taken out.
fn by_deleting(word: &str, v: &str) -> bool {
    let mut rest = word.chars();
    v.chars().all(|c| rest.any(|w| w == c))
}

/// Levenshtein distance, counted in characters.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let substitute = previous + usize::from(ca != cb);
            previous = row[j + 1];
            row[j + 1] = substitute.min(row[j] + 1).min(previous + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Dynamic, Mark, Quality};

    #[test]
    fn distances() {
        assert_eq!(distance("staccato", "stacc"), 3);
        assert_eq!(distance("stac", "stacc"), 1);
        assert_eq!(distance("", "ab"), 2);
        assert_eq!(distance("tmepo", "tempo"), 2);
    }

    #[test]
    fn suggestions_are_within_two_edits() {
        assert_eq!(suggest("tmepo", LINE_TYPES), Some("tempo:"));
        assert_eq!(suggest("chord", LINE_TYPES), Some("chords:"));
        assert_eq!(suggest("staccato", Mark::NAMES), Some("stacc"));
        assert_eq!(suggest("crescendo", NOTE_WORDS), Some("cresc("));
        assert_eq!(suggest("loud", NOTE_WORDS), None);
        assert_eq!(suggest("stac", Mark::NAMES), Some("stacc"));
        assert_eq!(suggest("crecs", NOTE_WORDS), Some("cresc("));
        assert_eq!(suggest("", Mark::NAMES), None);
        assert_eq!(suggest("x", NOTE_WORDS), None);
        assert_eq!(suggest("fzz", MARKERS), Some("fz"));
        assert_eq!(suggest("mmp", MARKERS), Some("mp"));
        assert_eq!(within("min7", Quality::NAMES, 2), Some("m7"));
    }

    #[test]
    fn word_lists_hold_every_dynamic() {
        for d in Dynamic::NAMES {
            assert!(MARKERS.contains(d), "{d}");
            assert!(DYN_WORDS.contains(&format!("<{d}>").as_str()), "{d}");
            assert!(!NOTE_WORDS.contains(d), "{d}");
        }
    }
}
