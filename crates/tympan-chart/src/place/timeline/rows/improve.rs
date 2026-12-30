//! The local search over a first placing: whole rows swapped, single items moved and pairs of
//! items swapped, while that costs less.

use super::LaneItem;
use super::board::Board;
use super::cost::partial_cost;

pub(super) fn improve(board: &mut Board<'_>) {
    let count = board.items.len();
    let mut current_cost = partial_cost(board);
    let max_passes = if count <= 40 { 4 } else { 2 };
    for _ in 0..max_passes {
        let before = current_cost;
        current_cost = swap_rows(board, current_cost);
        current_cost = relocate_items(board, current_cost);
        if count <= 40 {
            current_cost = swap_items(board, current_cost);
        }
        if current_cost == before {
            break;
        }
    }
}

/// Swaps the two rows that gain most, again and again.
fn swap_rows(board: &mut Board<'_>, mut current_cost: usize) -> usize {
    loop {
        let mut best_swap: Option<(usize, usize, usize)> = None;
        let num_rows = board.rows.all.len();
        for r1 in 0..num_rows {
            for r2 in r1.saturating_add(1)..num_rows {
                board.rows.all.swap(r1, r2);
                board.sync();
                let cost = partial_cost(board);
                board.rows.all.swap(r1, r2);
                if cost < current_cost && best_swap.is_none_or(|b| cost < b.0) {
                    best_swap = Some((cost, r1, r2));
                }
            }
        }
        if let Some((cost, r1, r2)) = best_swap {
            board.rows.all.swap(r1, r2);
            board.sync();
            current_cost = cost;
        } else {
            board.sync();
            return current_cost;
        }
    }
}

/// An item taken off its row, and the best place found for it elsewhere.
struct Lifted<'a> {
    item_idx: usize,
    item: &'a LaneItem,
    /// The cost to beat.
    current_cost: usize,
    /// The cost, the row, the side and whether the row is new.
    best: Option<(usize, usize, usize, bool)>,
}

impl Lifted<'_> {
    fn weigh(&mut self, cost: usize, row: usize, side: usize, is_new: bool) {
        if cost < self.current_cost && self.best.is_none_or(|b| cost < b.0) {
            self.best = Some((cost, row, side, is_new));
        }
    }
}

/// Moves each item in turn to where it costs less.
fn relocate_items(board: &mut Board<'_>, mut current_cost: usize) -> usize {
    for (item_idx, item) in board.items.iter().enumerate() {
        let lifted = Lifted {
            item_idx,
            item,
            current_cost,
            best: None,
        };
        current_cost = relocate(board, lifted);
    }
    current_cost
}

/// The cost once the lifted item is where it costs least.
fn relocate(board: &mut Board<'_>, mut lifted: Lifted<'_>) -> usize {
    let item_idx = lifted.item_idx;
    let Some(orig_row) = board.row_of(item_idx) else {
        return lifted.current_cost;
    };
    let orig_side = board.placed_side.get(item_idx).copied().unwrap_or(0);
    let Some(orig_pos) = board.rows.position(orig_row, item_idx) else {
        return lifted.current_cost;
    };
    board.rows.remove(orig_row, orig_pos);
    let removed_empty = board.rows.all.get(orig_row).is_some_and(Vec::is_empty);
    if removed_empty && orig_row < board.rows.all.len() {
        board.rows.all.remove(orig_row);
    }

    into_rows(board, &mut lifted);
    if !board.metrics.compact || removed_empty {
        into_new_rows(board, &mut lifted);
    }

    if let Some((cost, pos, s_idx, is_new)) = lifted.best {
        if is_new && pos <= board.rows.all.len() {
            board.rows.all.insert(pos, vec![(item_idx, s_idx)]);
        } else {
            board.rows.push(pos, (item_idx, s_idx));
        }
        board.sync();
        return cost;
    }
    if removed_empty && orig_row <= board.rows.all.len() {
        board.rows.all.insert(orig_row, vec![(item_idx, orig_side)]);
    } else {
        board
            .rows
            .restore(orig_row, orig_pos, (item_idx, orig_side));
    }
    board.sync();
    lifted.current_cost
}

fn into_rows(board: &mut Board<'_>, lifted: &mut Lifted<'_>) {
    let item = lifted.item;
    for r in 0..board.rows.all.len() {
        for (s_idx, &(_, span)) in item.sides.iter().enumerate() {
            if !board.clear_in(r, span) {
                continue;
            }
            board.rows.push(r, (lifted.item_idx, s_idx));
            board.sync();
            let cost = partial_cost(board);
            board.rows.pop(r);
            lifted.weigh(cost, r, s_idx, false);
        }
    }
}

fn into_new_rows(board: &mut Board<'_>, lifted: &mut Lifted<'_>) {
    board.sync();
    for pos in board.new_row_positions(lifted.item_idx) {
        if pos > board.rows.all.len() {
            continue;
        }
        for s_idx in 0..lifted.item.sides.len() {
            board.rows.all.insert(pos, vec![(lifted.item_idx, s_idx)]);
            board.sync();
            let cost = partial_cost(board);
            board.rows.all.remove(pos);
            lifted.weigh(cost, pos, s_idx, true);
        }
    }
}

/// Swaps each pair of items on different rows where that costs less.
fn swap_items(board: &mut Board<'_>, mut current_cost: usize) -> usize {
    let count = board.items.len();
    for i in 0..count {
        for j in i.saturating_add(1)..count {
            current_cost = swap_pair(board, (i, j), current_cost);
        }
    }
    current_cost
}

/// The cost once `i` and `j` have traded rows, if that gains.
fn swap_pair(board: &mut Board<'_>, (i, j): (usize, usize), current_cost: usize) -> usize {
    let (Some(ri), Some(rj)) = (board.row_of(i), board.row_of(j)) else {
        return current_cost;
    };
    if ri == rj {
        return current_cost;
    }
    let items = board.items;
    let (Some(item_i), Some(item_j)) = (items.get(i), items.get(j)) else {
        return current_cost;
    };
    let si_old = board.placed_side.get(i).copied().unwrap_or(0);
    let sj_old = board.placed_side.get(j).copied().unwrap_or(0);
    let Some(pi) = board.rows.position(ri, i) else {
        return current_cost;
    };
    let Some(pj) = board.rows.position(rj, j) else {
        return current_cost;
    };
    board.rows.remove(ri, pi);
    board.rows.remove(rj, pj);

    if let Some((cost, si, sj)) = best_trade(board, (i, item_i, ri), (j, item_j, rj), current_cost)
    {
        board.rows.push(rj, (i, si));
        board.rows.push(ri, (j, sj));
        board.sync();
        return cost;
    }
    board.rows.restore(ri, pi, (i, si_old));
    board.rows.restore(rj, pj, (j, sj_old));
    board.sync();
    current_cost
}

/// The sides with which `i` on row `rj` and `j` on row `ri` cost least, if less than now.
fn best_trade(
    board: &mut Board<'_>,
    (i, item_i, ri): (usize, &LaneItem, usize),
    (j, item_j, rj): (usize, &LaneItem, usize),
    current_cost: usize,
) -> Option<(usize, usize, usize)> {
    let mut best_pair: Option<(usize, usize, usize)> = None;
    for (si, &(_, span_i)) in item_i.sides.iter().enumerate() {
        if !board.clear_in(rj, span_i) {
            continue;
        }
        for (sj, &(_, span_j)) in item_j.sides.iter().enumerate() {
            if !board.clear_in(ri, span_j) {
                continue;
            }
            board.rows.push(rj, (i, si));
            board.rows.push(ri, (j, sj));
            board.sync();
            let cost = partial_cost(board);
            board.rows.pop(rj);
            board.rows.pop(ri);
            if cost < current_cost && best_pair.is_none_or(|b| cost < b.0) {
                best_pair = Some((cost, si, sj));
            }
        }
    }
    best_pair
}
