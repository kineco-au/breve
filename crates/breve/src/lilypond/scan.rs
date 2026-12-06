//! Characters of a LilyPond file, with their line and column, and the
//! lexical pieces every mode shares: blanks, comments, strings, numbers and
//! Scheme.

/// A place in a file, from 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct At {
    pub(crate) line: u32,
    pub(crate) col: u32,
}

#[derive(Clone)]
pub(crate) struct Scanner {
    chars: Vec<char>,
    i: usize,
    line: u32,
    col: u32,
}

impl Scanner {
    pub(crate) fn pos(&self) -> usize {
        self.i
    }

    /// The text read since `from`.
    pub(crate) fn since(&self, from: usize) -> String {
        self.chars[from.min(self.i)..self.i].iter().collect()
    }

    pub(crate) fn new(text: &str) -> Scanner {
        Scanner {
            chars: text.chars().collect(),
            i: 0,
            line: 1,
            col: 1,
        }
    }

    pub(crate) fn at(&self) -> At {
        At {
            line: self.line,
            col: self.col,
        }
    }

    pub(crate) fn done(&self) -> bool {
        self.i >= self.chars.len()
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }

    pub(crate) fn peek_at(&self, n: usize) -> Option<char> {
        self.chars.get(self.i + n).copied()
    }

    pub(crate) fn starts_with(&self, s: &str) -> bool {
        s.chars()
            .enumerate()
            .all(|(n, c)| self.peek_at(n) == Some(c))
    }

    pub(crate) fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    pub(crate) fn eat(&mut self, s: &str) -> bool {
        if self.starts_with(s) {
            for _ in s.chars() {
                self.bump();
            }
            true
        } else {
            false
        }
    }

    /// Skips white space and comments: `% …` to the line's end, `%{ … %}`.
    pub(crate) fn blank(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.bump();
                }
                Some('%') if self.peek_at(1) == Some('{') => {
                    self.bump();
                    self.bump();
                    while !self.done() && !self.starts_with("%}") {
                        self.bump();
                    }
                    self.eat("%}");
                }
                Some('%') => {
                    while !matches!(self.peek(), None | Some('\n')) {
                        self.bump();
                    }
                }
                _ => return,
            }
        }
    }

    /// A word of letters (a command's or variable's name), with `-` or `_`
    /// between letters, as LilyPond's identifiers allow.
    pub(crate) fn name(&mut self) -> String {
        let mut out = String::new();
        while let Some(c) = self.peek() {
            let joins = (c == '-' || c == '_')
                && !out.is_empty()
                && self.peek_at(1).is_some_and(char::is_alphabetic);
            if c.is_alphabetic() || joins {
                out.push(c);
                self.bump();
            } else {
                break;
            }
        }
        out
    }

    /// A double-quoted string, its escapes read; the opening quote is next.
    pub(crate) fn string(&mut self) -> Option<String> {
        if self.peek() != Some('"') {
            return None;
        }
        self.bump();
        let mut out = String::new();
        loop {
            match self.bump()? {
                '"' => return Some(out),
                '\\' => match self.bump()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    c => out.push(c),
                },
                c => out.push(c),
            }
        }
    }

    pub(crate) fn digits(&mut self) -> Option<u32> {
        let mut out: Option<u32> = None;
        while let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
            out = Some(out.unwrap_or(0).saturating_mul(10).saturating_add(d));
            self.bump();
        }
        out
    }

    /// Skips one Scheme expression after `#` or `$`, and returns its text.
    pub(crate) fn scheme(&mut self) -> String {
        let start = self.i;
        if !self.starts_with("#{") {
            self.eat("#");
        }
        self.eat("$");
        self.datum();
        self.chars[start..self.i].iter().collect()
    }

    fn datum(&mut self) {
        while matches!(self.peek(), Some('\'' | '`' | ',' | '#' | '@')) {
            let hash = self.peek() == Some('#');
            self.bump();
            if hash && self.peek() == Some('{') {
                // `#{ … #}`: LilyPond inside Scheme.
                while !self.done() && !self.starts_with("#}") {
                    self.bump();
                }
                self.eat("#}");
                return;
            }
            if hash && matches!(self.peek(), Some('\\')) {
                // A character: `#\a`.
                self.bump();
                self.bump();
                while self.peek().is_some_and(char::is_alphanumeric) {
                    self.bump();
                }
                return;
            }
        }
        match self.peek() {
            Some('(') => {
                self.bump();
                loop {
                    self.scheme_blank();
                    match self.peek() {
                        None => return,
                        Some(')') => {
                            self.bump();
                            return;
                        }
                        _ => self.datum(),
                    }
                }
            }
            Some('"') => {
                self.string();
            }
            _ => {
                while let Some(c) = self.peek() {
                    if c.is_whitespace() || matches!(c, '(' | ')' | '"' | '{' | '}') {
                        break;
                    }
                    self.bump();
                }
            }
        }
    }

    fn scheme_blank(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.bump();
                }
                Some(';') => {
                    while !matches!(self.peek(), None | Some('\n')) {
                        self.bump();
                    }
                }
                Some('#') if self.peek_at(1) == Some('|') => {
                    while !self.done() && !self.starts_with("|#") {
                        self.bump();
                    }
                    self.eat("|#");
                }
                _ => return,
            }
        }
    }

    /// Skips a `{ … }` block, nested braces, strings and comments included.
    pub(crate) fn skip_block(&mut self) -> bool {
        if !self.eat("{") {
            return false;
        }
        let mut depth = 1;
        while depth > 0 {
            self.blank();
            match self.peek() {
                None => return false,
                Some('{') => {
                    depth += 1;
                    self.bump();
                }
                Some('}') => {
                    depth -= 1;
                    self.bump();
                }
                Some('"') => {
                    self.string();
                }
                Some('#') => {
                    self.scheme();
                }
                _ => {
                    self.bump();
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_blanks_are_passed_over() {
        let mut s = Scanner::new("  % line\n %{ block\n %} x");
        s.blank();
        assert_eq!(s.peek(), Some('x'));
        assert_eq!(s.at(), At { line: 3, col: 5 });
    }

    #[test]
    fn scheme_is_skipped_whole() {
        for (text, rest) in [
            ("#(set-global-staff-size 19) c", " c"),
            ("#'(1 . 2) c", " c"),
            ("##t c", " c"),
            ("#\"str\" c", " c"),
            ("#(define (f x) \"(\" ; )\n x) c", " c"),
            ("#{ c4 #} d", " d"),
        ] {
            let mut s = Scanner::new(text);
            s.scheme();
            let left: String = std::iter::from_fn(|| s.bump()).collect();
            assert_eq!(left, rest, "{text}");
        }
    }

    #[test]
    fn names_join_letters_with_dashes() {
        let mut s = Scanner::new("posBeamA RH-one");
        assert_eq!(s.name(), "posBeamA");
        s.blank();
        assert_eq!(s.name(), "RH-one");
    }
}
