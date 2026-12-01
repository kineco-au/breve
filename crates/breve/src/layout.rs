//! How a score is laid out where Breve does not say: system and page breaks
//! from an imported file (story 076). Kept beside a score, never in it.

use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Break {
    System,
    Page,
}

impl Break {
    pub fn name(self) -> &'static str {
        match self {
            Break::System => "system",
            Break::Page => "page",
        }
    }

    pub fn from_name(name: &str) -> Option<Break> {
        match name {
            "system" => Some(Break::System),
            "page" => Some(Break::Page),
            _ => None,
        }
    }
}

/// Breaks before bars, by bar index.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Layout {
    pub breaks: BTreeMap<usize, Break>,
}

impl Layout {
    pub fn is_empty(&self) -> bool {
        self.breaks.is_empty()
    }

    /// The breaks of bars `from..to`, renumbered from 0, for a range of them.
    pub fn range(&self, from: usize, to: usize) -> Layout {
        Layout {
            breaks: self
                .breaks
                .range(from..to)
                .map(|(i, b)| (i - from, *b))
                .collect(),
        }
    }
}
