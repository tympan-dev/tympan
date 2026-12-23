//! The `areas` picture of a grid: its cells with their places in the source.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::diag::Code;
use tympan_model::figure::Areas;
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};

use crate::MAX_CELLS;
use crate::read::{Field, Table, bad_name};
use crate::sink::{Sink, list, plural, quote};

/// One grid as read.
pub(crate) struct Picture {
    /// The areas, or a stand-in that holds the same names when the picture was faulty, so that
    /// those boxes are still reached.
    pub(crate) areas: Located<Areas>,
    /// Every named cell with its own place in the source.
    pub(crate) cells: Vec<(Name, Span)>,
    /// Columns and rows, when the picture is sound.
    pub(crate) size: Option<(usize, usize)>,
}

impl Picture {
    /// Whether nothing is known of what the grid holds.
    pub(crate) fn unreadable(&self) -> bool {
        self.size.is_none() && self.cells.is_empty()
    }
}

/// The stand-in for an `areas` that is absent or unreadable.
pub(crate) fn nothing(span: Span, path: String) -> Option<Picture> {
    let areas = Areas::new(vec![vec![None]]).ok()?;
    Some(Picture {
        areas: Located::new(areas, span, path),
        cells: Vec::new(),
        size: None,
    })
}

struct Cell<'a> {
    text: &'a str,
    span: Span,
}

/// The rows of words. With no escape in the literal the value is a slice of the source, and
/// every word has its exact place; with one, every word is reported at the whole string.
fn rows<'a>(source: &'a str, value: &'a str, span: Span) -> Vec<Vec<Cell<'a>>> {
    let literal = source.get(span.start()..span.end()).unwrap_or_default();
    let triple = literal.starts_with("\"\"\"") || literal.starts_with("'''");
    let quotes = if triple { 3 } else { 1 };
    let mut inner = literal
        .get(quotes..literal.len().saturating_sub(quotes))
        .filter(|_| !literal.contains('\\'));
    let mut base = span.start().saturating_add(quotes);
    if triple && let Some(text) = inner {
        let trimmed = text
            .strip_prefix("\r\n")
            .or_else(|| text.strip_prefix('\n'));
        if let Some(trimmed) = trimmed {
            base = base.saturating_add(text.len().saturating_sub(trimmed.len()));
            inner = Some(trimmed);
        }
    }
    let exact = inner.is_some();
    let text = inner.unwrap_or(value);
    let mut rows = Vec::new();
    let mut count = 0usize;
    for line in text.split('\n') {
        let mut row = Vec::new();
        for word in line.split_whitespace() {
            let at = word.as_ptr().addr().saturating_sub(text.as_ptr().addr());
            let start = base.saturating_add(at);
            let place = if exact {
                Span::new(start, start.saturating_add(word.len()))
            } else {
                span
            };
            row.push(Cell {
                text: word,
                span: place,
            });
            count = count.saturating_add(1);
            if count > MAX_CELLS {
                break;
            }
        }
        if !row.is_empty() {
            rows.push(row);
        }
    }
    rows
}

/// Reads one `areas`. `budget` is what is left of [`MAX_CELLS`]; `bad` holds box ids already
/// reported as invalid.
pub(crate) fn read(
    sink: &mut Sink,
    source: &str,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
    budget: &mut usize,
    bad: &BTreeSet<String>,
) -> Option<Picture> {
    let (span, path) = (field.node.span, field.path.clone());
    let Some(value) = field.node.value.as_str() else {
        table.wrong_type(sink, field, "a string with one grid row per line");
        return nothing(span, path);
    };
    let rows = rows(source, value, span);
    let count = rows.iter().map(Vec::len).sum::<usize>();
    if count > *budget {
        table.error(sink, Code::S016, field, || {
            format!("The areas of this figure have more than {MAX_CELLS} cells in all.")
        });
        *budget = 0;
        return nothing(span, path);
    }
    *budget = budget.saturating_sub(count);
    let columns = rows.first().map_or(0, Vec::len);
    if columns == 0 {
        table.error(sink, Code::S013, field, || {
            format!("{path} is empty; write one line per row, with `.` for an empty cell.")
        });
        return nothing(span, path);
    }

    let mut cells = Vec::new();
    let mut grid = Vec::with_capacity(rows.len());
    let mut sound = true;
    for (r, row) in rows.iter().enumerate() {
        let number = r.saturating_add(1);
        if row.len() != columns {
            sound = false;
            let at = row.first().map_or(span, |c| c.span);
            sink.error(Code::S007, table.id.as_deref(), Some(&path), at, || {
                format!(
                    "Row {number} of {path} has {} but row 1 has {columns}; every row needs the \
                     same number, with `.` for an empty cell.",
                    plural(row.len(), "cell", "cells")
                )
            });
        }
        let mut line = Vec::with_capacity(row.len());
        for cell in row {
            let name = Name::new(cell.text);
            match &name {
                Some(name) => cells.push((name.clone(), cell.span)),
                None if cell.text == "." || bad.contains(cell.text) => {}
                None => sink.error(
                    Code::S005,
                    table.id.as_deref(),
                    Some(&path),
                    cell.span,
                    || bad_name(&path, cell.text),
                ),
            }
            line.push(name);
        }
        grid.push(line);
    }
    let size = (columns, grid.len());
    if sound {
        sound = rectangles(sink, table, &path, &grid, &cells);
    }
    let areas = sound
        .then(|| Areas::new(grid).ok())
        .flatten()
        .or_else(|| stand_in(&cells))?;
    Some(Picture {
        areas: Located::new(areas, span, path),
        cells,
        size: sound.then_some(size),
    })
}

/// Reports every name whose cells do not fill one rectangle.
fn rectangles(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    path: &str,
    grid: &[Vec<Option<Name>>],
    cells: &[(Name, Span)],
) -> bool {
    // First and last column, first and last row, and the number of cells.
    let mut found: BTreeMap<&Name, ([usize; 4], usize)> = BTreeMap::new();
    for (row, line) in grid.iter().enumerate() {
        for (column, name) in line.iter().enumerate() {
            let Some(name) = name else { continue };
            let entry = found.entry(name).or_insert(([column, column, row, row], 0));
            let [x0, x1, y0, y1] = &mut entry.0;
            *x0 = (*x0).min(column);
            *x1 = (*x1).max(column);
            *y0 = (*y0).min(row);
            *y1 = (*y1).max(row);
            entry.1 = entry.1.saturating_add(1);
        }
    }
    let mut sound = true;
    for (name, ([x0, x1, y0, y1], count)) in found {
        let [wide, high] =
            [x1.saturating_sub(x0), y1.saturating_sub(y0)].map(|d| d.saturating_add(1));
        if wide.saturating_mul(high) == count {
            continue;
        }
        sound = false;
        let at = cells
            .iter()
            .find(|(n, _)| n == name)
            .map_or(Span::default(), |(_, span)| *span);
        sink.error(Code::S008, Some(name.as_str()), Some(path), at, || {
            let others: BTreeSet<&str> = grid
                .iter()
                .skip(y0)
                .take(high)
                .flat_map(|line| line.iter().skip(x0).take(wide))
                .filter(|cell| cell.as_ref() != Some(name))
                .map(|cell| cell.as_ref().map_or(".", Name::as_str))
                .collect();
            format!(
                "{} in {path} is not a rectangle: it reaches rows {} to {} and columns {} to {}, \
                 where {} also stands. A box spans one solid block of cells{}.",
                quote(name.as_str()),
                y0.saturating_add(1),
                y1.saturating_add(1),
                x0.saturating_add(1),
                x1.saturating_add(1),
                list(others),
                table
                    .id
                    .as_ref()
                    .map_or_else(String::new, |id| format!(" (grid of `{id}`)")),
            )
        });
    }
    sound
}

/// One row holding each name once: a sound grid that reaches the same boxes.
fn stand_in(cells: &[(Name, Span)]) -> Option<Areas> {
    let names: BTreeSet<&Name> = cells.iter().map(|(name, _)| name).collect();
    let mut row: Vec<Option<Name>> = names.into_iter().cloned().map(Some).collect();
    if row.is_empty() {
        row.push(None);
    }
    Areas::new(vec![row]).ok()
}
