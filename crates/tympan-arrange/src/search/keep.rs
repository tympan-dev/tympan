//! `--keep`: unplaced boxes go into holes or new tracks, placed ones stay in their order.

use tympan_model::figure::{Areas, FlowDir};
use tympan_model::id::Name;

use super::cells::{Cells, areas_to_cells};
use crate::score::SiblingEdge;

/// Strictly order-preserving `--keep` placement (`spec/ArrangeGrid.als`):
/// keeps every previously placed box fixed in its relative row/column order while inserting
/// unplaced boxes into empty cells or newly appended tracks adjacent to their neighbours.
pub(super) fn build_keep_candidates(
    prior: &Areas,
    missing: &[Name],
    children: &[Name],
    edges: &[SiblingEdge],
    flow: FlowDir,
) -> Vec<Cells> {
    let mut out = Vec::new();
    let base = areas_to_cells(prior);

    // Strategy A: Fill existing empty cells first, then append a new column (FlowDir::Right)
    // or row (FlowDir::Down) for remaining boxes.
    out.push(place_missing_keep(
        &base, missing, children, edges, flow, true,
    ));
    // Strategy B: Always append a clean new track along `flow` (without crowding existing holes).
    out.push(place_missing_keep(
        &base, missing, children, edges, flow, false,
    ));
    // Strategy C: Append orthogonal track.
    let alt = match flow {
        FlowDir::Right => FlowDir::Down,
        FlowDir::Down => FlowDir::Right,
    };
    out.push(place_missing_keep(
        &base, missing, children, edges, alt, false,
    ));
    out
}

fn place_missing_keep(
    base: &[Vec<Option<Name>>],
    missing: &[Name],
    children: &[Name],
    edges: &[SiblingEdge],
    flow: FlowDir,
    use_holes: bool,
) -> Cells {
    let mut cells = base.to_vec();
    for m in missing {
        let m_idx = children.iter().position(|c| c == m);
        // Find preferred `(row, col)` near any already-placed neighbour.
        let pref = m_idx.and_then(|idx| preferred_coord(&cells, idx, children, edges));
        if !(use_holes && fill_nearest_hole(&mut cells, m, pref)) {
            append_track(&mut cells, m, pref, flow);
        }
    }
    cells
}

/// Puts `m` into the empty cell nearest `pref`; `false` if there is none.
fn fill_nearest_hole(cells: &mut Cells, m: &Name, pref: Option<(usize, usize)>) -> bool {
    let holes = cells.iter().enumerate().flat_map(|(r, row)| {
        row.iter()
            .enumerate()
            .filter(|(_, cell)| cell.is_none())
            .map(move |(c, _)| (r, c))
    });
    let distance = |&(r, c): &(usize, usize)| {
        pref.map_or(r.saturating_add(c), |(pr, pc)| {
            r.abs_diff(pr).saturating_add(c.abs_diff(pc))
        })
    };
    // The first of the nearest, in reading order.
    let Some((r, c)) = holes.min_by_key(distance) else {
        return false;
    };
    let Some(slot) = cells.get_mut(r).and_then(|row| row.get_mut(c)) else {
        return false;
    };
    *slot = Some(m.clone());
    true
}

/// Puts `m` into a new track along `flow`, level with `pref`.
fn append_track(cells: &mut Cells, m: &Name, pref: Option<(usize, usize)>, flow: FlowDir) {
    match flow {
        FlowDir::Right => {
            // Append a new rightmost column and place at preferred row (clamped).
            let target_r = pref.map_or(0, |(pr, _)| pr.min(cells.len().saturating_sub(1)));
            for (r, row) in cells.iter_mut().enumerate() {
                row.push(if r == target_r { Some(m.clone()) } else { None });
            }
        }
        FlowDir::Down => {
            let cols = cells.first().map_or(1, Vec::len);
            let target_c = pref.map_or(0, |(_, pc)| pc.min(cols.saturating_sub(1)));
            let mut new_row = vec![None; cols];
            if let Some(slot) = new_row.get_mut(target_c) {
                *slot = Some(m.clone());
            }
            cells.push(new_row);
        }
    }
}

fn preferred_coord(
    cells: &[Vec<Option<Name>>],
    idx: usize,
    children: &[Name],
    edges: &[SiblingEdge],
) -> Option<(usize, usize)> {
    let mut sum_r = 0usize;
    let mut sum_c = 0usize;
    let mut cnt = 0usize;
    for e in edges {
        let other = if e.from == idx {
            e.to
        } else if e.to == idx {
            e.from
        } else {
            continue;
        };
        let Some(name) = children.get(other) else {
            continue;
        };
        for (r, row) in cells.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                if cell.as_ref() == Some(name) {
                    sum_r = sum_r.saturating_add(r);
                    sum_c = sum_c.saturating_add(c);
                    cnt = cnt.saturating_add(1);
                }
            }
        }
    }
    (cnt > 0).then(|| (sum_r / cnt, sum_c / cnt))
}
