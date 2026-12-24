//! The text of the `steps` string with the place in the file of each of its bytes, so that a
//! finding names the line and column of the step and a fix edits those bytes.

use tympan_model::span::Span;

/// The string as meant.
pub(super) struct Text {
    /// Its characters. A `\n` escape of a basic string stays as the two characters written, which
    /// is what its author meant by them.
    pub(super) meant: String,
    /// The file offset of each byte of `meant`, and one more for the end.
    at: Vec<usize>,
    /// The `\n` escapes of a basic string.
    pub(super) escapes: Vec<Span>,
    /// The whole string with its quotes.
    pub(super) whole: Span,
}

impl Text {
    /// Reads the TOML string written at `whole`, which the parser has accepted.
    pub(super) fn of(source: &str, whole: Span) -> Text {
        let raw = source.get(whole.start()..whole.end()).unwrap_or_default();
        let basic = raw.starts_with('"');
        let multi = raw.starts_with("\"\"\"") || raw.starts_with("'''");
        let quotes = if multi { 3 } else { 1 };
        let end = raw.len().saturating_sub(quotes);
        let mut start = quotes.min(end);
        if multi {
            let rest = raw.get(start..end).unwrap_or_default();
            for newline in ["\r\n", "\n"] {
                if rest.starts_with(newline) {
                    start = start.saturating_add(newline.len());
                    break;
                }
            }
        }
        let mut text = Text {
            meant: String::new(),
            at: Vec::new(),
            escapes: Vec::new(),
            whole,
        };
        let content = raw.get(start..end).unwrap_or_default();
        let base = whole.start().saturating_add(start);
        let mut chars = content.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            let at = base.saturating_add(i);
            if c == '\r' && chars.peek().is_some_and(|&(_, n)| n == '\n') {
                continue;
            }
            if c != '\\' || !basic {
                text.push(c, at);
                continue;
            }
            let Some((_, escaped)) = chars.next() else {
                break;
            };
            match escaped {
                'n' => {
                    text.escapes.push(Span::new(at, at.saturating_add(2)));
                    text.push('\\', at);
                    text.push('n', at.saturating_add(1));
                }
                't' => text.push('\t', at),
                '"' => text.push('"', at),
                '\\' => text.push('\\', at),
                'x' | 'u' | 'U' => {
                    let digits = match escaped {
                        'x' => 2,
                        'u' => 4,
                        _ => 8,
                    };
                    let hex: String = (0..digits)
                        .filter_map(|_| chars.next())
                        .map(|(_, h)| h)
                        .collect();
                    let code = u32::from_str_radix(&hex, 16).ok();
                    if let Some(decoded) = code.and_then(char::from_u32) {
                        text.push(decoded, at);
                    }
                }
                // A backslash at the end of a line takes the white space that follows.
                ' ' | '\t' | '\r' | '\n' => {
                    while chars.next_if(|&(_, n)| n.is_whitespace()).is_some() {}
                }
                _ => text.push(' ', at),
            }
        }
        text.at.push(whole.start().saturating_add(end));
        text
    }

    fn push(&mut self, c: char, at: usize) {
        self.meant.push(c);
        self.at.extend((0..c.len_utf8()).map(|_| at));
    }

    /// The file's bytes of the bytes `from..to` of the meant text.
    pub(super) fn span(&self, from: usize, to: usize) -> Span {
        let at = |i: usize| {
            self.at
                .get(i)
                .or_else(|| self.at.last())
                .copied()
                .unwrap_or(0)
        };
        Span::new(at(from), at(to))
    }
}
