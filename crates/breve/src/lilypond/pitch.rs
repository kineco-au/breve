//! Note names in LilyPond's languages (`\language`, or `\include
//! "english.ly"` before 2.14), and drum-mode names.

use crate::model::Sound;

/// The note-name languages, as `\language` names them.
pub(crate) const LANGUAGES: &[&str] = &[
    "nederlands",
    "english",
    "deutsch",
    "italiano",
    "francais",
    "espanol",
    "español",
    "catalan",
    "català",
    "portugues",
    "svenska",
    "suomi",
    "norsk",
    "vlaams",
];

/// The language an `\include` of LilyPond's own file sets, if it is one.
pub(crate) fn language_of_include(file: &str) -> Option<&'static str> {
    let name = file.trim_end_matches(".ly");
    LANGUAGES.iter().copied().find(|l| *l == name)
}

/// A note name's step from C and alteration in quarter tones, in `language`.
pub(crate) fn note_name(language: &str, word: &str) -> Option<(i32, i32)> {
    let solfege = matches!(
        language,
        "italiano"
            | "francais"
            | "espanol"
            | "español"
            | "catalan"
            | "català"
            | "portugues"
            | "vlaams"
    );
    let (step, rest) = if solfege {
        solfege_step(word)?
    } else {
        letter_step(language, word)?
    };
    let alter = if solfege {
        solfege_suffix(language, rest)?
    } else {
        letter_suffix(language, step, rest)?
    };
    Some((step, alter))
}

fn letter_step<'a>(language: &str, word: &'a str) -> Option<(i32, &'a str)> {
    let first = word.chars().next()?;
    let step = match first {
        'c' => 0,
        'd' => 1,
        'e' => 2,
        'f' => 3,
        'g' => 4,
        'a' => 5,
        'b' if !matches!(language, "deutsch" | "svenska" | "suomi" | "norsk") => 6,
        'h' if matches!(language, "deutsch" | "svenska" | "suomi" | "norsk") => 6,
        // German `b` is B flat; `bes` in Finnish and Swedish usage too.
        'b' => return (word == "b").then_some((6, "b")),
        _ => return None,
    };
    Some((step, &word[first.len_utf8()..]))
}

fn letter_suffix(language: &str, step: i32, rest: &str) -> Option<i32> {
    if rest == "b" && step == 6 {
        return Some(-2);
    }
    if language == "english" {
        let rest = rest.strip_prefix('-').unwrap_or(rest);
        return Some(match rest {
            "" => 0,
            "s" | "sharp" => 2,
            "x" | "ss" | "sharpsharp" => 4,
            "f" | "flat" => -2,
            "ff" | "flatflat" => -4,
            "qs" => 1,
            "qf" => -1,
            "tqs" => 3,
            "tqf" => -3,
            _ => return None,
        });
    }
    let (sharp, flat) = match language {
        "svenska" => ("iss", "ess"),
        "norsk" if rest.contains("iss") || rest.contains("ess") => ("iss", "ess"),
        _ => ("is", "es"),
    };
    // `es` and `as` take their flat's `e` from the vowel: `es`, `eses`.
    if flat == "es" && matches!(step, 2 | 5) {
        match rest {
            "s" => return Some(-2),
            "ses" => return Some(-4),
            _ => {}
        }
    }
    let mut alter = 0;
    let mut left = rest;
    while !left.is_empty() {
        if let Some(r) = left.strip_prefix(sharp) {
            alter += 2;
            left = r;
        } else if let Some(r) = left.strip_prefix(flat) {
            alter -= 2;
            left = r;
        } else if let Some(r) = left.strip_prefix("ih") {
            alter += 1;
            left = r;
        } else {
            left = left.strip_prefix("eh")?;
            alter -= 1;
        }
    }
    (-4..=4).contains(&alter).then_some(alter)
}

fn solfege_step(word: &str) -> Option<(i32, &str)> {
    for (name, step) in [
        ("do", 0),
        ("ré", 1),
        ("re", 1),
        ("mi", 2),
        ("fa", 3),
        ("sol", 4),
        ("la", 5),
        ("si", 6),
    ] {
        if let Some(rest) = word.strip_prefix(name) {
            return Some((step, rest));
        }
    }
    None
}

fn solfege_suffix(language: &str, rest: &str) -> Option<i32> {
    let sharp = match language {
        "espanol" | "español" | "portugues" => "s",
        "vlaams" => "k",
        _ => "d",
    };
    Some(match rest {
        "" => 0,
        "x" => 4,
        "b" => -2,
        "bb" => -4,
        r if r == sharp => 2,
        r if r.len() == 2 * sharp.len() && r.chars().all(|c| sharp.starts_with(c)) => 4,
        "sd" | "qd" => 1,
        "sb" | "qb" => -1,
        _ => return None,
    })
}

/// The sound of a LilyPond drum-mode note name, short or long.
pub(crate) fn drum_name(word: &str) -> Option<Sound> {
    use Sound::*;
    Some(match word {
        "acousticbassdrum" | "bda" => AcousticBassDrum,
        "bassdrum" | "bd" => BassDrum,
        "sidestick" | "ss" => SideStick,
        "acousticsnare" | "sna" | "snare" | "sn" => Snare,
        "handclap" | "hc" => HandClap,
        "electricsnare" | "sne" => ElectricSnare,
        "lowfloortom" | "tomfl" => LowFloorTom,
        "closedhihat" | "hhc" | "hihat" | "hh" => ClosedHiHat,
        "highfloortom" | "tomfh" => HighFloorTom,
        "pedalhihat" | "hhp" => PedalHiHat,
        "lowtom" | "toml" => LowTom,
        "openhihat" | "hho" | "halfopenhihat" | "hhho" => OpenHiHat,
        "lowmidtom" | "tomml" => LowMidTom,
        "himidtom" | "tommh" => HighMidTom,
        "crashcymbala" | "cymca" | "crashcymbal" | "cymc" => Crash,
        "hightom" | "tomh" => HighTom,
        "ridecymbala" | "cymra" | "ridecymbal" | "cymr" => Ride,
        "chinesecymbal" | "cymch" => China,
        "ridebell" | "rb" => RideBell,
        "tambourine" | "tamb" => Tambourine,
        "splashcymbal" | "cyms" => Splash,
        "cowbell" | "cb" => Cowbell,
        "crashcymbalb" | "cymcb" => Crash2,
        "vibraslap" | "vibs" => Vibraslap,
        "ridecymbalb" | "cymrb" => Ride2,
        "hibongo" | "boh" | "openhibongo" | "boho" | "mutehibongo" | "bohm" => HighBongo,
        "lobongo" | "bol" | "openlobongo" | "bolo" | "mutelobongo" | "bolm" => LowBongo,
        "mutehiconga" | "cghm" | "muteloconga" | "cglm" => MuteHighConga,
        "openhiconga" | "cgho" | "hiconga" | "cgh" => OpenHighConga,
        "openloconga" | "cglo" | "loconga" | "cgl" => LowConga,
        "hitimbale" | "timh" => HighTimbale,
        "lotimbale" | "timl" => LowTimbale,
        "hiagogo" | "agh" => HighAgogo,
        "loagogo" | "agl" => LowAgogo,
        "cabasa" | "cab" => Cabasa,
        "maracas" | "mar" => Maracas,
        "shortwhistle" | "whs" => ShortWhistle,
        "longwhistle" | "whl" => LongWhistle,
        "shortguiro" | "guis" => ShortGuiro,
        "longguiro" | "guil" | "guiro" | "gui" => LongGuiro,
        "claves" | "cl" => Claves,
        "hiwoodblock" | "wbh" => HighWoodBlock,
        "lowoodblock" | "wbl" => LowWoodBlock,
        "mutecuica" | "cuim" => MuteCuica,
        "opencuica" | "cuio" => OpenCuica,
        "mutetriangle" | "trim" => MuteTriangle,
        "triangle" | "tri" | "opentriangle" | "trio" => OpenTriangle,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dutch_names() {
        for (w, want) in [
            ("c", (0, 0)),
            ("cis", (0, 2)),
            ("ces", (0, -2)),
            ("cisis", (0, 4)),
            ("es", (2, -2)),
            ("ees", (2, -2)),
            ("eses", (2, -4)),
            ("as", (5, -2)),
            ("aes", (5, -2)),
            ("ases", (5, -4)),
            ("bes", (6, -2)),
            ("fih", (3, 1)),
        ] {
            assert_eq!(note_name("nederlands", w), Some(want), "{w}");
        }
        assert_eq!(note_name("nederlands", "bf"), None);
        assert_eq!(note_name("nederlands", "x"), None);
    }

    #[test]
    fn english_and_german_names() {
        assert_eq!(note_name("english", "bf"), Some((6, -2)));
        assert_eq!(note_name("english", "fs"), Some((3, 2)));
        assert_eq!(note_name("english", "css"), Some((0, 4)));
        assert_eq!(note_name("english", "e-flat"), Some((2, -2)));
        assert_eq!(note_name("deutsch", "h"), Some((6, 0)));
        assert_eq!(note_name("deutsch", "b"), Some((6, -2)));
        assert_eq!(note_name("deutsch", "fis"), Some((3, 2)));
    }

    #[test]
    fn solfege_names() {
        assert_eq!(note_name("italiano", "sib"), Some((6, -2)));
        assert_eq!(note_name("italiano", "fad"), Some((3, 2)));
        assert_eq!(note_name("espanol", "fas"), Some((3, 2)));
        assert_eq!(note_name("francais", "ré"), Some((1, 0)));
    }
}
