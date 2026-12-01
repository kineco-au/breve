//! `ext` header lines: settings that are not notation (section 4).

use std::fmt;

/// `ext midi program Vn=41 Pf=1`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Extension {
    pub namespace: String,
    pub key: String,
    pub args: Vec<ExtArg>,
}

/// A value on an `ext` line: a word, quoted text, or a `name=value` pair.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum ExtArg {
    Word(String),
    Text(String),
    Pair { name: String, value: ExtValue },
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum ExtValue {
    Word(String),
    Text(String),
}

impl Extension {
    pub fn new(namespace: &str, key: &str, args: Vec<ExtArg>) -> Extension {
        Extension {
            namespace: namespace.to_owned(),
            key: key.to_owned(),
            args,
        }
    }

    /// The `name=value` pairs whose value is a word.
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.args.iter().filter_map(|a| match a {
            ExtArg::Pair {
                name,
                value: ExtValue::Word(v),
            } => Some((name.as_str(), v.as_str())),
            _ => None,
        })
    }
}

impl ExtArg {
    pub fn pair(name: &str, value: &str) -> ExtArg {
        ExtArg::Pair {
            name: name.to_owned(),
            value: ExtValue::Word(value.to_owned()),
        }
    }
}

/// Whether `s` is a namespace or key: `[a-z][a-z0-9-]*`.
pub fn is_ext_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Whether `s` is a word value: `[A-Za-z0-9_.+#-]+`.
pub fn is_ext_word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_ext_word_char)
}

pub(crate) fn is_ext_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '+' | '#' | '-')
}

fn quoted(f: &mut fmt::Formatter, text: &str) -> fmt::Result {
    f.write_str("\"")?;
    for c in text.chars() {
        if matches!(c, '"' | '\\') {
            f.write_str("\\")?;
        }
        write!(f, "{c}")?;
    }
    f.write_str("\"")
}

impl fmt::Display for ExtValue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ExtValue::Word(w) => f.write_str(w),
            ExtValue::Text(t) => quoted(f, t),
        }
    }
}

impl fmt::Display for ExtArg {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ExtArg::Word(w) => f.write_str(w),
            ExtArg::Text(t) => quoted(f, t),
            ExtArg::Pair { name, value } => write!(f, "{name}={value}"),
        }
    }
}

/// The line as printed in canonical form.
impl fmt::Display for Extension {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "ext {} {}", self.namespace, self.key)?;
        for arg in &self.args {
            write!(f, " {arg}")?;
        }
        Ok(())
    }
}
