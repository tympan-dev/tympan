//! Collecting diagnostics, and the words they share.

use tympan_model::diag::{Code, Diagnostic, Location, Subject};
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

    pub(crate) fn is_empty(&self) -> bool {
        self.found.is_empty() && self.dropped == 0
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
    const SHOWN: usize = 24;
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

/// The candidate most likely meant: at most a third of the word's letters differ (at least one,
/// at most three), where a swap of neighbours counts once and case not at all.
pub(crate) fn closest<'a>(
    word: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    const LONGEST: usize = 64;
    if word.len() > LONGEST {
        return None;
    }
    let word: Vec<char> = word.to_lowercase().chars().collect();
    let limit = word.len().saturating_div(3).clamp(1, 3);
    let mut best: Option<(usize, &'a str)> = None;
    for candidate in candidates {
        if candidate.len() > LONGEST || candidate.len().abs_diff(word.len()) > limit {
            continue;
        }
        let other: Vec<char> = candidate.to_lowercase().chars().collect();
        let d = distance(&word, &other);
        // A suggestion that keeps no letter of the word says nothing.
        if d <= limit && d < word.len() && best.is_none_or(|(least, _)| d < least) {
            best = Some((d, candidate));
        }
    }
    best.map(|(_, candidate)| candidate)
}

/// `; did you mean `x`?`, or nothing.
pub(crate) fn meant<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> String {
    closest(word, candidates).map_or_else(String::new, |c| format!("; did you mean `{c}`?"))
}

/// Optimal string alignment distance.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut before: Vec<usize> = Vec::new();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut last_x = None;
    for (i, &x) in a.iter().enumerate() {
        let mut row = vec![i.saturating_add(1)];
        let mut last_y = None;
        for (j, &y) in b.iter().enumerate() {
            let at = |v: &[usize], k: usize| v.get(k).copied().unwrap_or(usize::MAX);
            let mut d = at(&previous, j)
                .saturating_add(usize::from(x != y))
                .min(at(&previous, j.saturating_add(1)).saturating_add(1))
                .min(at(&row, j).saturating_add(1));
            if last_x == Some(y) && last_y == Some(x) {
                d = d.min(at(&before, j.saturating_sub(1)).saturating_add(1));
            }
            row.push(d);
            last_y = Some(y);
        }
        before = std::mem::replace(&mut previous, row);
        last_x = Some(x);
    }
    previous.last().copied().unwrap_or_default()
}
