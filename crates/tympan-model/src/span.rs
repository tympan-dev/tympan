//! Where a value was written, so that a diagnostic can point at it and a fix can name the edit
//! ([source and kit RFC, "Design and boundaries"]).
//!
//! [source and kit RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#design-and-boundaries

use serde::{Serialize, Serializer};

/// A half-open byte range `[start, end)` of a source file ([source and kit RFC, "Design and
/// boundaries"]). Serialises as `[start, end]`.
///
/// [source and kit RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#design-and-boundaries
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Span {
    start: usize,
    end: usize,
}

impl Span {
    /// The range; an `end` before `start` is raised to `start`.
    #[must_use]
    pub fn new(start: usize, end: usize) -> Span {
        Span {
            start,
            end: end.max(start),
        }
    }

    /// The first byte.
    #[must_use]
    pub fn start(self) -> usize {
        self.start
    }

    /// One past the last byte.
    #[must_use]
    pub fn end(self) -> usize {
        self.end
    }
}

impl Serialize for Span {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        [self.start, self.end].serialize(serializer)
    }
}

/// A value with where it was written ([source and kit RFC, "Design and boundaries"]).
///
/// [source and kit RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#design-and-boundaries
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Located<T> {
    /// The value.
    pub value: T,
    /// The bytes that produced it.
    pub span: Span,
    /// The TOML path: `box.archive.width`, `edge[4].lane`.
    pub path: String,
}

impl<T> Located<T> {
    /// A value at a place.
    pub fn new(value: T, span: Span, path: impl Into<String>) -> Located<T> {
        Located {
            value,
            span,
            path: path.into(),
        }
    }
}

/// A 1-based line and column; the column counts characters, not bytes ([diagnostics RFC, "The
/// report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    /// The line.
    pub line: usize,
    /// The character in the line.
    pub column: usize,
}

/// Turns byte offsets of one text into positions ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LineIndex {
    text: String,
    /// The byte offset of each line's first character; never empty.
    starts: Vec<usize>,
}

impl LineIndex {
    /// Indexes a text. For a file that is not UTF-8, index its valid prefix.
    #[must_use]
    pub fn new(text: &str) -> LineIndex {
        let after_newlines = text.match_indices('\n').map(|(i, _)| i.saturating_add(1));
        LineIndex {
            text: text.to_owned(),
            starts: std::iter::once(0).chain(after_newlines).collect(),
        }
    }

    /// The indexed source text.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.text
    }

    /// The position of a byte offset. An offset inside a character gives that character; one
    /// past the end gives the position after the last character.
    #[must_use]
    pub fn position(&self, offset: usize) -> Position {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset = offset.saturating_sub(1);
        }
        let line = self.starts.partition_point(|&start| start <= offset);
        let start = self
            .starts
            .get(line.saturating_sub(1))
            .copied()
            .unwrap_or(0);
        let before = self.text.get(start..offset).unwrap_or_default();
        Position {
            line,
            column: before.chars().count().saturating_add(1),
        }
    }
}
