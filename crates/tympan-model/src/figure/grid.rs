//! The picture of a grid, and the sizes of its tracks and gaps.

use std::collections::BTreeMap;

use crate::geom::Insets;
use crate::id::Name;
use crate::refined::GridDim;
use crate::span::Located;

/// Where one declared name sits in a grid, counted from 0 ([source and kit RFC, "Rules of the
/// format"]).
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Area {
    /// The box.
    pub name: Name,
    /// The first column.
    pub column: usize,
    /// The first row.
    pub row: usize,
    /// Columns spanned, at least 1.
    pub columns: usize,
    /// Rows spanned, at least 1.
    pub rows: usize,
}

/// Why rows of cells are not an `areas` block ([source and kit RFC, "Rules of the format"]).
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AreasError {
    /// No row, or no cell.
    Empty,
    /// The row (from 0) has another number of cells than the first.
    RowLength(usize),
    /// The cells of this name do not fill one rectangle.
    NotRectangle(Name),
}

/// A picture of one grid: rows of cells, each empty or naming a box ([source and kit RFC,
/// "Rules of the format"]).
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Areas {
    columns: usize,
    cells: Vec<Vec<Option<Name>>>,
    areas: Vec<Area>,
}

impl Areas {
    /// Checks that the rows have equal length and that each name fills a rectangle.
    ///
    /// # Errors
    ///
    /// The first [`AreasError`].
    #[tauten::ensures(result.as_ref().is_ok_and(|a| a.columns() >= 1 && a.rows() >= 1) || result.is_err())]
    pub fn new(cells: Vec<Vec<Option<Name>>>) -> Result<Areas, AreasError> {
        let columns = cells.first().map_or(0, Vec::len);
        if columns == 0 {
            return Err(AreasError::Empty);
        }
        if let Some(row) = cells.iter().position(|row| row.len() != columns) {
            return Err(AreasError::RowLength(row));
        }
        // Each name's bounding box and cell count, names in order of first appearance.
        let mut found: Vec<(Name, [usize; 4], usize)> = Vec::new();
        let mut slot_of: BTreeMap<&Name, usize> = BTreeMap::new();
        for (row, line) in cells.iter().enumerate() {
            for (column, cell) in line.iter().enumerate() {
                let Some(name) = cell else { continue };
                let slot = *slot_of.entry(name).or_insert(found.len());
                if slot == found.len() {
                    found.push((name.clone(), [column, row, column, row], 0));
                }
                if let Some((_, [x0, y0, x1, y1], count)) = found.get_mut(slot) {
                    *x0 = (*x0).min(column);
                    *y0 = (*y0).min(row);
                    *x1 = (*x1).max(column);
                    *y1 = (*y1).max(row);
                    *count = count.saturating_add(1);
                }
            }
        }
        let mut areas = Vec::with_capacity(found.len());
        for (name, [column, row, last_column, last_row], count) in found {
            let wide = last_column.saturating_sub(column).saturating_add(1);
            let high = last_row.saturating_sub(row).saturating_add(1);
            // A name fills its bounding box exactly when it has as many cells as the box.
            if wide.saturating_mul(high) != count {
                return Err(AreasError::NotRectangle(name));
            }
            areas.push(Area {
                name,
                column,
                row,
                columns: wide,
                rows: high,
            });
        }
        Ok(Areas {
            columns,
            cells,
            areas,
        })
    }

    /// The number of columns, at least 1.
    #[must_use]
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// The number of columns as a bounded [`GridDim`] refinement.
    #[must_use]
    pub fn columns_refined(&self) -> Option<GridDim> {
        GridDim::try_new(self.columns)
    }

    /// The number of rows, at least 1.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.cells.len()
    }

    /// The number of rows as a bounded [`GridDim`] refinement.
    #[must_use]
    pub fn rows_refined(&self) -> Option<GridDim> {
        GridDim::try_new(self.cells.len())
    }

    /// The named rectangles, in order of first appearance.
    #[must_use]
    pub fn areas(&self) -> &[Area] {
        &self.areas
    }

    /// The name in a cell, or `None` for an empty cell or one outside the grid.
    #[must_use]
    pub fn cell(&self, column: usize, row: usize) -> Option<&Name> {
        self.cells.get(row)?.get(column)?.as_ref()
    }
}

/// The size of one track or gap ([source and kit RFC, "Overrides"]; decision D3).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrackSpec {
    /// The largest content of a track; for a gap, the kit's gap grown to what passes through.
    Fit,
    /// Exactly this size.
    Fixed(i32),
}

/// The grid of the figure or of one container ([source and kit RFC, "Overrides"]). An absent
/// list means every entry is `fit`. A scalar `gap` in the source is expanded to one entry per
/// gap, each keeping the scalar's span and path.
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Grid {
    /// The picture of the grid.
    pub areas: Located<Areas>,
    /// One entry per column.
    pub columns: Option<Vec<Located<TrackSpec>>>,
    /// One entry per row.
    pub rows: Option<Vec<Located<TrackSpec>>>,
    /// One entry per gap between columns: one fewer than the columns.
    pub column_gaps: Option<Vec<Located<TrackSpec>>>,
    /// One entry per gap between rows.
    pub row_gaps: Option<Vec<Located<TrackSpec>>>,
    /// Room between the border and the grid.
    pub padding: Option<Located<Insets>>,
}

impl Grid {
    /// A grid with no override.
    #[must_use]
    pub fn new(areas: Located<Areas>) -> Grid {
        Grid {
            areas,
            columns: None,
            rows: None,
            column_gaps: None,
            row_gaps: None,
            padding: None,
        }
    }

    pub(super) fn counts_match(&self) -> bool {
        let fits = |list: &Option<Vec<Located<TrackSpec>>>, count: usize| {
            list.as_ref().is_none_or(|list| list.len() == count)
        };
        let columns = self.areas.value.columns();
        let rows = self.areas.value.rows();
        fits(&self.columns, columns)
            && fits(&self.rows, rows)
            && fits(&self.column_gaps, columns.saturating_sub(1))
            && fits(&self.row_gaps, rows.saturating_sub(1))
    }
}
