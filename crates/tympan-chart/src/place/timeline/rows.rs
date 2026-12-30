//! Per-lane row selection for timelines with `after` arrows.
//!
//! Each lane is laid out independently using only its own items, same-lane `after` edges, and
//! whether cross-lane arrows leave toward lanes above or below it. Editing an item in one lane
//! therefore leaves the rows of every other lane alone, and lanes with no arrows keep the
//! first-fit order of a plain timeline.

mod board;
mod construct;
mod cost;
mod improve;
mod order;

use super::model::{Side, Taken};
use board::Board;

/// An item in one lane, as row selection sees it.
pub(super) struct LaneItem {
    /// Horizontal bounds of the bar or diamond.
    pub x0: i32,
    pub x1: i32,
    /// Whether this item is a point (diamond).
    pub point: bool,
    /// Start date/value for deterministic ordering.
    pub begins: i128,
    /// Candidate label placements `(side, occupied horizontal span)`, preferred first.
    pub sides: Vec<(Side, Taken)>,
    /// Number of `after` arrows connecting this item to a lane above this one.
    pub up: usize,
    /// Number of `after` arrows connecting this item to a lane below this one.
    pub down: usize,
}

/// Geometry constants needed to judge whether an arrow between two items in a lane is clear.
#[derive(Clone, Copy)]
pub(super) struct Metrics {
    /// Minimum horizontal gap between two bars on one row for a straight arrow.
    pub straight_need: i32,
    /// Inset from a bar's end where an arrow leaves or arrives vertically.
    pub inset: i32,
    /// Paper an arrow keeps from bars and words it passes.
    pub air: i32,
    /// When true, never open an extra row if an existing row holds the item.
    pub compact: bool,
}

/// Returns `(row, side_index)` for each item in `items` (in the same order as `items`).
pub(super) fn assign(
    items: &[LaneItem],
    same_edges: &[(usize, usize)],
    metrics: Metrics,
) -> Vec<(usize, usize)> {
    let count = items.len();
    if count == 0 {
        return Vec::new();
    }
    if count == 1 {
        return vec![(0, 0)];
    }

    // Order items topologically along same-lane `after` edges so predecessors are placed before
    // successors; break ties by items with arrows first, then chronological start, then source
    // order.
    let order = order::topological_order(items, same_edges);

    // Phase 1: incremental constructive placement.
    let mut board = Board::empty(items, same_edges, metrics);
    for &item_idx in &order {
        construct::place(&mut board, item_idx);
    }

    // Phase 2: deterministic local search (row swaps, single-item relocations, pairwise swaps).
    improve::improve(&mut board);
    board.into_places()
}
