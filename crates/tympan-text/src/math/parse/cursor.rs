//! Where the reading is in the source, and the single marks read from there.

use super::fault::{Fault, Refusal};

/// A place in the source.
pub(super) struct Cursor<'a> {
    pub(super) source: &'a str,
    pub(super) at: usize,
}

impl<'a> Cursor<'a> {
    pub(super) fn peek(&self) -> Option<char> {
        self.source.get(self.at..)?.chars().next()
    }

    pub(super) fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at = self.at.saturating_add(c.len_utf8());
        Some(c)
    }

    /// A refusal of the character about to be read.
    pub(super) fn here(&self, fault: Fault) -> Refusal {
        let width = self.peek().map_or(0, char::len_utf8);
        Refusal::new(self.at, self.at.saturating_add(width), fault)
    }

    pub(super) fn blanks(&mut self) {
        while self.peek() == Some(' ') {
            self.bump();
        }
    }

    /// Whether `\name`, and no longer name, is what comes next.
    pub(super) fn at_command(&self, name: &str) -> bool {
        self.source
            .get(self.at..)
            .and_then(|rest| rest.strip_prefix('\\'))
            .and_then(|rest| rest.strip_prefix(name))
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphabetic()))
    }

    /// The ASCII letters that come next, read: a command's name, or nothing.
    pub(super) fn name(&mut self) -> &'a str {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.bump();
        }
        self.source.get(from..self.at).unwrap_or_default()
    }

    /// The delimiter after the `\left` or `\right` at `asked`; `None` for `.`.
    pub(super) fn delimiter(&mut self, asked: usize) -> Result<Option<char>, Refusal> {
        let missing = Refusal::new(asked, self.at, Fault::Argument);
        self.blanks();
        Ok(Some(match self.bump() {
            Some('.') => return Ok(None),
            Some(c @ ('(' | ')' | '[' | ']' | '|')) => c,
            Some('<') => '\u{27e8}',
            Some('>') => '\u{27e9}',
            Some('\\') => {
                let name = self.name();
                if name.is_empty() {
                    match self.bump() {
                        Some(c @ ('{' | '}')) => c,
                        Some('|') => '\u{2016}',
                        _ => return Err(missing),
                    }
                } else {
                    match name {
                        "langle" => '\u{27e8}',
                        "rangle" => '\u{27e9}',
                        "lfloor" => '\u{230a}',
                        "rfloor" => '\u{230b}',
                        "lceil" => '\u{2308}',
                        "rceil" => '\u{2309}',
                        "vert" => '|',
                        "Vert" => '\u{2016}',
                        _ => return Err(missing),
                    }
                }
            }
            _ => return Err(missing),
        }))
    }
}
