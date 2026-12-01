//! A player's part from a score (story 044).

use crate::model::Score;
use crate::{PrintError, parse, print};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PartError {
    /// No instrument with this short name; the score's are listed.
    NoInstrument {
        short: String,
        shorts: Vec<String>,
    },
    Print(PrintError),
}

impl std::fmt::Display for PartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PartError::NoInstrument { short, shorts } => write!(
                f,
                "no instrument {short}; the score has {}",
                shorts.join(", ")
            ),
            PartError::Print(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PartError {}

/// One instrument's part: its staves, with the score's header, `tempo:` and
/// `chords:` lines, and each `ext` line's values for it alone.
pub fn part(score: &Score, short: &str) -> Result<Score, PartError> {
    let shorts: Vec<String> = score
        .instruments()
        .iter()
        .map(|i| i.short.clone())
        .collect();
    let Some(instrument) = score.instruments().iter().find(|i| i.short == short) else {
        return Err(PartError::NoInstrument {
            short: short.to_owned(),
            shorts,
        });
    };
    let labels: Vec<String> = instrument
        .staves
        .iter()
        .map(|s| score.staff_label(*s))
        .collect();
    let others: Vec<&str> = shorts
        .iter()
        .map(String::as_str)
        .filter(|s| *s != short)
        .collect();
    let text = print(score).map_err(PartError::Print)?;
    let mut out = String::new();
    for line in text.lines() {
        if let Some(kept) = keep(line, short, &labels, &others) {
            out.push_str(&kept);
            out.push('\n');
        }
    }
    Ok(parse(&out).expect("a score's lines for one instrument parse"))
}

fn keep(line: &str, short: &str, labels: &[String], others: &[&str]) -> Option<String> {
    let first = line.split_whitespace().next().unwrap_or("");
    match first {
        "instrument" => (line.split_whitespace().nth(1) == Some(short)).then(|| line.to_owned()),
        "group" | "subgroup" => None,
        "ext" => {
            let words: Vec<&str> = line.split_whitespace().collect();
            let is_other = |w: &&str| {
                w.split_once('=')
                    .is_some_and(|(name, _)| others.contains(&name))
            };
            let had = words.iter().any(|w| w.contains('='));
            let kept: Vec<&str> = words.iter().filter(|w| !is_other(w)).copied().collect();
            let has = kept.iter().any(|w| w.contains('='));
            (!had || has).then(|| kept.join(" "))
        }
        _ => {
            let Some((head, _)) = line.split_once(':') else {
                return Some(line.to_owned());
            };
            let label = head.split_whitespace().next().unwrap_or(head);
            let staff_line = label.chars().next().is_some_and(|c| c.is_ascii_uppercase());
            (!staff_line || labels.iter().any(|l| l == label)).then(|| line.to_owned())
        }
    }
}
