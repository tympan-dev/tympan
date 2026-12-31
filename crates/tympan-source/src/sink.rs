//! Collecting diagnostics, and the words they share.

use tympan_model::diag::{Code, Diagnostic, Location, Subject};
use tympan_model::near::closest;
use tympan_model::span::{LineIndex, Span};

use crate::MAX_DIAGNOSTICS;

/// The diagnostics of one run.
pub(crate) struct Sink {
    file: String,
    lines: LineIndex,
    found: Vec<(Span, Diagnostic)>,
    dropped: usize,
}

impl Sink {
    pub(crate) fn new(file: &str, text: &str) -> Sink {
        Sink {
            file: file.to_owned(),
            lines: LineIndex::new(text),
            found: Vec::new(),
            dropped: 0,
        }
    }

    /// Whether another diagnostic would be kept. Past the cap only the count grows, so that a
    /// hostile file cannot make messages (and their suggestions) without bound.
    fn room(&mut self) -> bool {
        let room = self.found.len() < MAX_DIAGNOSTICS;
        if !room {
            self.dropped = self.dropped.saturating_add(1);
        }
        room
    }

    /// A diagnostic about a place in the source.
    pub(crate) fn error(
        &mut self,
        code: Code,
        id: Option<&str>,
        path: Option<&str>,
        span: Span,
        message: impl FnOnce() -> String,
    ) {
        if !self.room() {
            return;
        }
        let mut diagnostic = Diagnostic::new(code, message());
        diagnostic.subjects.push(Subject {
            id: id.map(str::to_owned),
            path: path.map(str::to_owned),
            file: self.file.clone(),
            location: Some(Location::new(&self.lines, span)),
        });
        self.found.push((span, diagnostic));
    }

    /// A diagnostic about the file as a whole.
    pub(crate) fn whole_file(&mut self, code: Code, message: String) {
        let mut diagnostic = Diagnostic::new(code, message);
        diagnostic.subjects.push(Subject {
            id: None,
            path: None,
            file: self.file.clone(),
            location: None,
        });
        self.found.push((Span::default(), diagnostic));
    }

    /// Takes over what was found in another file, ordered at `span` of this one.
    pub(crate) fn absorb(&mut self, other: Sink, span: Span) {
        self.dropped = self.dropped.saturating_add(other.dropped);
        for (_, diagnostic) in other.found {
            if self.room() {
                self.found.push((span, diagnostic));
            }
        }
    }

    /// Whether something at `path` is refused.
    pub(crate) fn has(&self, path: &str) -> bool {
        let subjects = self.found.iter().flat_map(|(_, d)| &d.subjects);
        subjects
            .into_iter()
            .any(|s| s.path.as_deref() == Some(path))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.found.is_empty() && self.dropped == 0
    }

    /// The 1-based line number where `span` starts.
    pub(crate) fn line_of(&self, span: Span) -> usize {
        self.lines.position(span.start()).line
    }

    /// The diagnostics in source order.
    pub(crate) fn finish(mut self) -> Vec<Diagnostic> {
        self.found.sort_by_key(|(span, d)| (*span, d.code()));
        let mut out: Vec<Diagnostic> = self.found.into_iter().map(|(_, d)| d).collect();
        if self.dropped > 0
            && let Some(last) = out.last_mut()
        {
            last.message = format!("{} ({} more errors not shown.)", last.message, self.dropped);
        }
        out
    }
}

/// `1 cell`, `2 cells`.
pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// User text as a message quotes it: shortened, so that a message stays readable.
pub(crate) fn quote(text: &str) -> String {
    const LONG: usize = 40;
    let mut out: String = text
        .chars()
        .take(LONG)
        .flat_map(char::escape_debug)
        .collect();
    if text.chars().nth(LONG).is_some() {
        out.push_str("...");
    }
    format!("`{out}`")
}

/// Names for a message: the first few, then how many more.
pub(crate) fn list<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    const SHOWN: usize = 40;
    let mut names = names.into_iter();
    let mut out: Vec<String> = names.by_ref().take(SHOWN).map(quote).collect();
    let more = names.count();
    if more > 0 {
        out.push(format!("and {more} more"));
    }
    if out.is_empty() {
        "none".to_owned()
    } else {
        out.join(", ")
    }
}

/// `; did you mean `x`?`, or nothing.
pub(crate) fn meant<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> String {
    closest(word, candidates).map_or_else(String::new, |c| format!("; did you mean `{c}`?"))
}
