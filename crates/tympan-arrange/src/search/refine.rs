//! Small changes to the best grids: swaps, moves into empty cells and wider boxes.

use tympan_model::figure::{Area, Areas};
use tympan_model::id::Name;

use super::cells::{Cells, areas_to_cells, swap_rects};

/// Every grid one change away from one of `seeds`, in the order they are tried.
pub(super) fn local_moves(seeds: &[Areas]) -> Vec<Cells> {
    let mut moves = Vec::new();
    for seed in seeds {
        // 1. Swap pairs of equal-span boxes.
        swap_boxes(seed, &mut moves);
        // 2. Swap adjacent rows or adjacent columns.
        swap_tracks(seed, &mut moves);
        // 3. Move 1x1 box into an empty cell (if any).
        let base_cells = areas_to_cells(seed);
        fill_empty(seed, &base_cells, &mut moves);
        // 4. Expand 1x1 box into an adjacent empty cell (to centre a hub/parent).
        for area in seed.areas() {
            moves.extend(expand_into_empty(&base_cells, area));
        }
    }
    moves
}

fn swap_boxes(seed: &Areas, moves: &mut Vec<Cells>) {
    let rects = seed.areas();
    for (i, a) in rects.iter().enumerate() {
        for b in rects.iter().skip(i.saturating_add(1)) {
            if a.columns == b.columns && a.rows == b.rows {
                let mut cells = areas_to_cells(seed);
                swap_rects(&mut cells, a, b);
                moves.push(cells);
            }
        }
    }
}

fn swap_tracks(seed: &Areas, moves: &mut Vec<Cells>) {
    if seed.rows() >= 2 {
        for r in 0..seed.rows().saturating_sub(1) {
            let mut cells = areas_to_cells(seed);
            cells.swap(r, r.saturating_add(1));
            moves.push(cells);
        }
    }
    if seed.columns() >= 2 {
        for c in 0..seed.columns().saturating_sub(1) {
            let mut cells = areas_to_cells(seed);
            for row in &mut cells {
                row.swap(c, c.saturating_add(1));
            }
            moves.push(cells);
        }
    }
}

fn fill_empty(seed: &Areas, base_cells: &Cells, moves: &mut Vec<Cells>) {
    let empties: Vec<(usize, usize)> = base_cells
        .iter()
        .enumerate()
        .flat_map(|(r, row)| {
            row.iter()
                .enumerate()
                .filter_map(move |(c, cell)| cell.is_none().then_some((r, c)))
        })
        .collect();
    if empties.is_empty() {
        return;
    }
    let single = |a: &&Area| a.columns == 1 && a.rows == 1;
    for area in seed.areas().iter().filter(single) {
        for &to in empties.iter().take(8) {
            moves.push(moved(base_cells, area, to));
        }
    }
}

/// `base_cells` with the box of one cell `area` at `(row, column)` instead.
fn moved(base_cells: &Cells, area: &Area, (er, ec): (usize, usize)) -> Cells {
    let mut cells = base_cells.clone();
    if let Some(src_row) = cells.get_mut(area.row)
        && let Some(src_cell) = src_row.get_mut(area.column)
    {
        *src_cell = None;
    }
    if let Some(dst_row) = cells.get_mut(er)
        && let Some(dst_cell) = dst_row.get_mut(ec)
    {
        *dst_cell = Some(area.name.clone());
    }
    cells
}

fn expand_into_empty(cells: &[Vec<Option<Name>>], area: &Area) -> Vec<Cells> {
    let rows = cells.len();
    let cols = cells.first().map_or(0, Vec::len);
    let mut out = Vec::new();
    // Try expanding right by 1 col if all adjacent cells are None.
    let next_c = area.column.saturating_add(area.columns);
    if next_c < cols
        && (area.row..area.row.saturating_add(area.rows)).all(|r| {
            cells
                .get(r)
                .and_then(|row| row.get(next_c))
                .is_some_and(Option::is_none)
        })
    {
        let mut next = cells.to_vec();
        for r in area.row..area.row.saturating_add(area.rows) {
            if let Some(row) = next.get_mut(r)
                && let Some(slot) = row.get_mut(next_c)
            {
                *slot = Some(area.name.clone());
            }
        }
        out.push(next);
    }
    // Try expanding down by 1 row if all adjacent cells are None.
    let next_r = area.row.saturating_add(area.rows);
    if next_r < rows
        && (area.column..area.column.saturating_add(area.columns)).all(|c| {
            cells
                .get(next_r)
                .and_then(|row| row.get(c))
                .is_some_and(Option::is_none)
        })
    {
        let mut next = cells.to_vec();
        for c in area.column..area.column.saturating_add(area.columns) {
            if let Some(row) = next.get_mut(next_r)
                && let Some(slot) = row.get_mut(c)
            {
                *slot = Some(area.name.clone());
            }
        }
        out.push(next);
    }
    out
}
