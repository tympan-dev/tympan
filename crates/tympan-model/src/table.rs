//! The rows of a box that is a table ([tables RFC, "Tables"]).
//!
//! [tables RFC, "Tables"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md#tables

use crate::id::{Name, RowPart};
use crate::span::Located;

/// The most lines of one box, comments and blank lines not counted.
pub const MAX_LINES: usize = 60;

/// What `table` of a box says, line by line. Every part keeps where it was written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Table {
    /// The rows and the lines that say what is left out, in source order.
    pub lines: Vec<TableLine>,
}

/// One line of a table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TableLine {
    /// `name: type`, with its keys.
    Row(Row),
    /// `... 12 more columns`: words for rows that are left out, drawn as written.
    Rest(Located<String>),
}

/// One column of the table a box stands for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    /// One word, unlike that of any other row of the box.
    pub name: Located<String>,
    /// The type, its words parted by single spaces.
    pub kind: Located<String>,
    /// `PK`: the row is the primary key, or a part of it.
    pub primary: bool,
    /// `unique`.
    pub unique: bool,
    /// `-> box.row`: the row this one refers to. It is drawn as a line, one of the figure's
    /// edges.
    pub refers: Option<Reference>,
}

/// What a row refers to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Reference {
    /// The box.
    pub to: Located<Name>,
    /// The name of the row there.
    pub row: Located<String>,
}

impl Row {
    /// What the key column says of the row: `PK`, `FK` where it refers to another, `UQ`, in
    /// that order, or nothing.
    #[must_use]
    pub fn keys(&self) -> &'static str {
        match (self.primary, self.refers.is_some(), self.unique) {
            (true, true, true) => "PK FK UQ",
            (true, true, false) => "PK FK",
            (true, false, true) => "PK UQ",
            (false, true, true) => "FK UQ",
            (true, false, false) => "PK",
            (false, true, false) => "FK",
            (false, false, true) => "UQ",
            (false, false, false) => "",
        }
    }
}

impl TableLine {
    /// What the line is known by: the name of a row, or the words of one that has none.
    #[must_use]
    pub fn name(&self) -> &Located<String> {
        match self {
            TableLine::Row(row) => &row.name,
            TableLine::Rest(words) => words,
        }
    }
}

impl Table {
    /// The rows, without the lines that say what is left out.
    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.lines.iter().filter_map(|line| match line {
            TableLine::Row(row) => Some(row),
            TableLine::Rest(_) => None,
        })
    }

    /// The row of this name.
    #[must_use]
    pub fn row(&self, name: &str) -> Option<&Row> {
        self.rows().find(|row| row.name.value == name)
    }

    /// The line known by `name`.
    #[must_use]
    pub fn line(&self, name: &str) -> Option<&TableLine> {
        self.lines.iter().find(|line| line.name().value == name)
    }

    /// One word of the line known by `name`: what it says, and the part of the source that says
    /// it.
    #[must_use]
    pub fn word(&self, name: &str, part: RowPart) -> Option<(&str, &Located<String>)> {
        let line = self.line(name)?;
        match (line, part) {
            (_, RowPart::Name) => Some((&line.name().value, line.name())),
            (TableLine::Row(row), RowPart::Kind) => Some((&row.kind.value, &row.kind)),
            (TableLine::Row(row), RowPart::Keys) => Some((row.keys(), &row.name)),
            (TableLine::Rest(_), RowPart::Kind | RowPart::Keys) => None,
        }
    }
}
