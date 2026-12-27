//! What a reader of a string of lines needs, such as a sequence's `steps`: the place in the
//! file of each of its bytes, and one finding with one tried fix for all the lines that are
//! written wrong in the same way.
//!
//! A reader takes [`Text::of`] the string, cuts [`Text::meant`] as it likes and asks
//! [`Text::span`] for the place of any part. It notes each wrong line in [`Spellings`], which
//! [`Spellings::report`]s under a code and the path of the string. A [`Repair`] is only a
//! proposal: the engine tries it and offers it when it answers its finding.

use std::collections::BTreeMap;

use tympan_model::diag::Code;
use tympan_model::span::Span;

use crate::sink::{Sink, plural};

/// A rewrite that would answer one finding. It is offered as a fix only once it has been run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Repair {
    /// The finding's code.
    pub code: Code,
    /// The id of the finding's subject, or its path for an unknown key.
    pub id: String,
    /// The path of the finding's subject, such as `sequence.steps`.
    pub path: String,
    /// What it does, for the report.
    pub title: String,
    /// The bytes replaced and what takes their place.
    pub edits: Vec<(Span, String)>,
    /// The key of each edit, where the edits are of several keys; empty where all are of `path`.
    pub keys: Vec<String>,
}

/// The lines written wrong in one way.
pub(crate) struct Spelling {
    /// How many there are.
    pub(crate) count: usize,
    /// The place of the first.
    pub(crate) first: Span,
    /// What is wrong and what to write, of the first.
    pub(crate) advice: String,
    /// What the fix does.
    pub(crate) title: &'static str,
    /// What rewrites them all.
    pub(crate) edits: Vec<(Span, String)>,
    /// Whether the edits answer every one of the lines; no fix is proposed otherwise.
    pub(crate) whole: bool,
}

/// The wrong lines of one string, by their kind.
#[derive(Default)]
pub(crate) struct Spellings(BTreeMap<&'static str, Spelling>);

impl Spellings {
    /// Notes one line of a kind. `advice` gives what is said of the kind and what its fix is
    /// called, and is asked for the first line only. `edits` rewrite this line; a kind with a
    /// line that has none gets no fix.
    pub(crate) fn add(
        &mut self,
        kind: &'static str,
        place: Span,
        advice: impl FnOnce() -> (String, &'static str),
        edits: Vec<(Span, String)>,
    ) {
        let spelling = self.0.entry(kind).or_insert_with(|| {
            let (advice, title) = advice();
            Spelling {
                count: 0,
                first: place,
                advice,
                title,
                edits: Vec::new(),
                whole: true,
            }
        });
        spelling.count = spelling.count.saturating_add(1);
        spelling.whole &= !edits.is_empty();
        spelling.edits.extend(edits);
    }

    /// A kind whose lines are all known at once.
    pub(crate) fn set(&mut self, kind: &'static str, spelling: Spelling) {
        self.0.insert(kind, spelling);
    }

    /// One finding for each kind, with the id `stem:kind`, and its proposal.
    pub(crate) fn report(
        &mut self,
        sink: &mut Sink,
        repairs: &mut Vec<Repair>,
        code: Code,
        path: &str,
        stem: &str,
    ) {
        for (kind, spelling) in std::mem::take(&mut self.0) {
            let id = format!("{stem}:{kind}");
            let many = if spelling.count > 1 {
                format!(
                    " {} are written so; this is the first.",
                    plural(spelling.count, "line", "lines")
                )
            } else {
                String::new()
            };
            let message = format!("{}{many}", spelling.advice);
            sink.error(code, Some(&id), Some(path), spelling.first, || message);
            if spelling.whole && !spelling.edits.is_empty() {
                repairs.push(Repair {
                    keys: Vec::new(),
                    code,
                    id,
                    path: path.to_owned(),
                    title: spelling.title.to_owned(),
                    edits: spelling.edits,
                });
            }
        }
    }
}

/// The string as meant.
pub(crate) struct Text {
    /// Its characters. A `\n` escape of a basic string stays as the two characters written, which
    /// is what its author meant by them.
    pub(crate) meant: String,
    /// The file offset of each byte of `meant`, and one more for the end.
    at: Vec<usize>,
    /// The `\n` escapes of a basic string.
    pub(crate) escapes: Vec<Span>,
    /// The whole string with its quotes.
    pub(crate) whole: Span,
}

impl Text {
    /// Reads the TOML string written at `whole`, which the parser has accepted.
    pub(crate) fn of(source: &str, whole: Span) -> Text {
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
    pub(crate) fn span(&self, from: usize, to: usize) -> Span {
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
