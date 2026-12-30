//! The first placing: each item in turn where it costs least.

use super::LaneItem;
use super::board::Board;
use super::cost::partial_cost;

/// The cost, the row, the side and whether the row is new.
type Candidate = (usize, usize, usize, bool);

fn keep_least(best: &mut Option<Candidate>, candidate: Candidate) {
    if best.is_none_or(|b| candidate < b) {
        *best = Some(candidate);
    }
}

/// Places item `item_idx` on the row and side that cost least.
pub(super) fn place(board: &mut Board<'_>, item_idx: usize) {
    let items = board.items;
    let Some(item) = items.get(item_idx) else {
        return;
    };
    let mut best = None;
    let any_existing = existing_rows(board, (item_idx, item), &mut best);

    // Try opening a new row (at top, at bottom, or adjacent to a placed same-lane neighbour),
    // unless `compact` forbids opening a new row when an existing row fits.
    if !board.metrics.compact || !any_existing {
        new_rows(board, (item_idx, item), &mut best);
    }

    if let Some((_, pos, s_idx, is_new)) = best {
        if is_new && pos <= board.rows.all.len() {
            board.rows.all.insert(pos, vec![(item_idx, s_idx)]);
            board.sync();
        } else if pos < board.rows.all.len() {
            board.rows.push(pos, (item_idx, s_idx));
            board.note(item_idx, pos, s_idx);
        }
    } else {
        board.rows.all.push(vec![(item_idx, 0)]);
        let r = board.rows.all.len().saturating_sub(1);
        board.note(item_idx, r, 0);
    }
}

/// Tries every existing row and every clear candidate side; whether any was clear.
fn existing_rows(
    board: &mut Board<'_>,
    (item_idx, item): (usize, &LaneItem),
    best: &mut Option<Candidate>,
) -> bool {
    let mut any = false;
    for r in 0..board.rows.all.len() {
        for (s_idx, &(_, span)) in item.sides.iter().enumerate() {
            if !board.clear_in(r, span) {
                continue;
            }
            any = true;
            board.rows.push(r, (item_idx, s_idx));
            board.note(item_idx, r, s_idx);
            let cost = partial_cost(board);
            board.rows.pop(r);
            board.forget(item_idx);
            keep_least(best, (cost, r, s_idx, false));
        }
    }
    any
}

/// Tries each side on a new row at each place one may be opened.
fn new_rows(
    board: &mut Board<'_>,
    (item_idx, item): (usize, &LaneItem),
    best: &mut Option<Candidate>,
) {
    for pos in board.new_row_positions(item_idx) {
        if pos > board.rows.all.len() {
            continue;
        }
        for s_idx in 0..item.sides.len() {
            board.rows.all.insert(pos, vec![(item_idx, s_idx)]);
            board.sync();
            let cost = partial_cost(board);
            board.rows.all.remove(pos);
            board.sync();
            keep_least(best, (cost, pos, s_idx, true));
        }
    }
}
