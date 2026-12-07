//! A character cursor over one line, with 1-based columns.

use super::{ErrorKind, ParseError};

pub(crate) struct Cursor {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    base: usize,
}

/// Characters that make a token a word for [Separation] (appendix A).
pub(crate) fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '#' | '/' | '@')
}

impl Cursor {
    pub(crate) fn new(text: &str, line: usize) -> Cursor {
        Cursor {
            chars: text.chars().collect(),
            pos: 0,
            line,
            base: 0,
        }
    }

    pub(crate) fn col(&self) -> usize {
        self.pos + 1 + self.base
    }

    pub(crate) fn line(&self) -> usize {
        self.line
    }

    /// Counts columns as if the text started after `col`: for a token re-read
    /// on its own.
    pub(crate) fn offset(&mut self, col: usize) {
        self.base = col;
    }

    pub(crate) fn save(&self) -> usize {
        self.pos
    }

    pub(crate) fn restore(&mut self, pos: usize) {
        self.pos = pos;
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    pub(crate) fn peek_at(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.pos + ahead).copied()
    }

    /// The character at a saved position.
    pub(crate) fn peek_at_start(&self, pos: usize) -> Option<char> {
        self.chars.get(pos).copied()
    }

    pub(crate) fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    pub(crate) fn at_end(&self) -> bool {
        self.pos >= self.chars.len()
    }

    /// Skips spaces and tabs; true if any were skipped.
    pub(crate) fn skip_ws(&mut self) -> bool {
        let start = self.pos;
        while matches!(self.peek(), Some(' ' | '\t')) {
            self.pos += 1;
        }
        self.pos > start
    }

    pub(crate) fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    pub(crate) fn starts_with(&self, s: &str) -> bool {
        s.chars()
            .enumerate()
            .all(|(i, c)| self.chars.get(self.pos + i) == Some(&c))
    }

    pub(crate) fn eat_str(&mut self, s: &str) -> bool {
        if self.starts_with(s) {
            self.pos += s.chars().count();
            true
        } else {
            false
        }
    }

    pub(crate) fn take_while(&mut self, f: impl Fn(char) -> bool) -> String {
        let start = self.pos;
        while self.peek().is_some_and(&f) {
            self.pos += 1;
        }
        self.chars[start..self.pos].iter().collect()
    }

    /// The rest of the current token, for error messages.
    pub(crate) fn rest_of_token(&self) -> String {
        self.chars[self.pos..]
            .iter()
            .take_while(|c| !matches!(c, ' ' | '\t'))
            .collect()
    }

    /// The previous character, if any.
    pub(crate) fn prev(&self) -> Option<char> {
        self.pos.checked_sub(1).map(|i| self.chars[i])
    }

    pub(crate) fn error_at(&self, column: usize, kind: ErrorKind) -> ParseError {
        ParseError::new(self.line, column, kind)
    }

    pub(crate) fn error(&self, kind: ErrorKind) -> ParseError {
        self.error_at(self.col(), kind)
    }

    pub(crate) fn expected(&self, expected: &'static str) -> ParseError {
        self.error(ErrorKind::Expected {
            expected,
            found: self.rest_of_token(),
        })
    }

    pub(crate) fn digits(&mut self) -> Option<String> {
        let d = self.take_while(|c| c.is_ascii_digit());
        (!d.is_empty()).then_some(d)
    }

    /// An unsigned integer, or an error naming what was expected.
    pub(crate) fn number<T: std::str::FromStr>(
        &mut self,
        expected: &'static str,
    ) -> Result<T, ParseError> {
        let col = self.col();
        let digits = self.digits().ok_or_else(|| self.expected(expected))?;
        digits.parse().map_err(|_| {
            self.error_at(
                col,
                ErrorKind::Expected {
                    expected,
                    found: digits.clone(),
                },
            )
        })
    }

    /// Requires the end of the line, or whitespace then the end.
    pub(crate) fn finish(&mut self) -> Result<(), ParseError> {
        self.skip_ws();
        if self.at_end() {
            Ok(())
        } else {
            Err(self.expected("the end of the line"))
        }
    }
}
