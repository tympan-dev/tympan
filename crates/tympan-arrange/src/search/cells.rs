//! A grid while it is still being moved about: rows of cells, each empty or a box's.

use tympan_model::figure::{Area, Areas};
use tympan_model::id::Name;

pub(super) type Cells = Vec<Vec<Option<Name>>>;

pub(super) fn areas_to_cells(areas: &Areas) -> Vec<Vec<Option<Name>>> {
    let mut cells = vec![vec![None; areas.columns()]; areas.rows()];
    for r in 0..areas.rows() {
        for c in 0..areas.columns() {
            if let Some(row) = cells.get_mut(r)
                && let Some(slot) = row.get_mut(c)
            {
                *slot = areas.cell(c, r).cloned();
            }
        }
    }
    cells
}

pub(super) fn swap_rects(cells: &mut [Vec<Option<Name>>], a: &Area, b: &Area) {
    for dr in 0..a.rows {
        for dc in 0..a.columns {
            if let Some(row) = cells.get_mut(a.row.saturating_add(dr))
                && let Some(slot) = row.get_mut(a.column.saturating_add(dc))
            {
                *slot = Some(b.name.clone());
            }
            if let Some(row) = cells.get_mut(b.row.saturating_add(dr))
                && let Some(slot) = row.get_mut(b.column.saturating_add(dc))
            {
                *slot = Some(a.name.clone());
            }
        }
    }
}

pub(super) fn trim_empty_tracks(mut cells: Vec<Vec<Option<Name>>>) -> Vec<Vec<Option<Name>>> {
    cells.retain(|row| row.iter().any(Option::is_some));
    if cells.is_empty() {
        return cells;
    }
    let cols = cells.first().map_or(0, Vec::len);
    let keep_cols: Vec<usize> = (0..cols)
        .filter(|&c| {
            cells
                .iter()
                .any(|row| row.get(c).is_some_and(Option::is_some))
        })
        .collect();
    if keep_cols.len() == cols {
        return cells;
    }
    cells
        .into_iter()
        .map(|row| {
            keep_cols
                .iter()
                .map(|&c| row.get(c).cloned().flatten())
                .collect()
        })
        .collect()
}
