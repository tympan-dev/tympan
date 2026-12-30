//! What a choice of rows costs: the lower, the easier its arrows are to follow.

use super::board::Board;
use super::{LaneItem, Side};

/// Candidate vertical exit/entry x-coordinates on `item`.
fn vertical_ports(item: &LaneItem, inset: i32) -> [i32; 3] {
    let mid = item.x0.midpoint(item.x1);
    if item.point || item.x1.saturating_sub(item.x0) < inset.saturating_mul(2) {
        [mid, mid, mid]
    } else {
        [
            item.x1.saturating_sub(inset),
            mid,
            item.x0.saturating_add(inset),
        ]
    }
}

impl Board<'_> {
    /// How many items on row `row_idx` other than `skip` stand between `x0` and `x1`.
    fn blockers(&self, row_idx: usize, x0: i32, x1: i32, skip: (usize, usize)) -> usize {
        let Some(row) = self.rows.all.get(row_idx) else {
            return 0;
        };
        let lo = x0.saturating_sub(self.metrics.air);
        let hi = x1.saturating_add(self.metrics.air);
        row.iter()
            .filter(|&&(idx, _)| idx != skip.0 && idx != skip.1)
            .filter(|&&(idx, s_idx)| {
                self.items
                    .get(idx)
                    .and_then(|item| item.sides.get(s_idx))
                    .is_some_and(|&(_, span)| span.x0 < hi && lo < span.x1)
            })
            .count()
    }

    /// Where the words of placed item `i` stand.
    fn side(&self, i: usize, item: &LaneItem) -> Side {
        self.placed_side
            .get(i)
            .and_then(|&s| item.sides.get(s))
            .map_or(Side::Inside, |&(side, _)| side)
    }
}

/// Evaluates the quality of the current row assignment for placed items (lower is better).
pub(super) fn partial_cost(board: &Board<'_>) -> usize {
    let mut cost: usize = 0;

    // 1. Same-lane edges.
    for &(u, v) in board.same_edges {
        cost = cost.saturating_add(edge_cost(board, u, v));
    }

    // 2. Cross-lane edges: keep arrows to lanes above near row 0, and to lanes below near bottom.
    for (i, item) in board.items.iter().enumerate() {
        let Some(r) = board.row_of(i) else {
            continue;
        };
        if item.up > 0 {
            cost = cost.saturating_add(up_cost(board, (i, item), r));
        }
        if item.down > 0 {
            cost = cost.saturating_add(down_cost(board, (i, item), r));
        }
        if board.placed_side.get(i).copied().unwrap_or(0) > 0 {
            cost = cost.saturating_add(1);
        }
    }

    // 3. Row count penalty (allows opening an extra row to unblock a covered arrow, without
    //    inflating height for minor gains).
    cost.saturating_add(8_usize.saturating_mul(board.rows.all.len()))
}

/// What the arrow from `u` to `v` of the lane costs, once both are placed.
fn edge_cost(board: &Board<'_>, u: usize, v: usize) -> usize {
    let (Some(ru), Some(rv)) = (board.row_of(u), board.row_of(v)) else {
        return 0;
    };
    let (Some(iu), Some(iv)) = (board.items.get(u), board.items.get(v)) else {
        return 0;
    };
    let sides = (board.side(u, iu), board.side(v, iv));
    if ru == rv {
        level_cost(board, (u, iu), (v, iv), ru, sides)
    } else {
        upright_cost(board, (u, iu, ru), (v, iv, rv), sides)
    }
}

/// The cost of an arrow between two items of one row.
fn level_cost(
    board: &Board<'_>,
    (u, iu): (usize, &LaneItem),
    (v, iv): (usize, &LaneItem),
    ru: usize,
    (su, sv): (Side, Side),
) -> usize {
    let room_ok = iv.x0 >= iu.x1.saturating_add(board.metrics.straight_need);
    let labels_ok = su != Side::Right && sv != Side::Left;
    let between = if iu.x1 < iv.x0 {
        board.blockers(ru, iu.x1, iv.x0, (u, v))
    } else {
        1
    };
    if !(room_ok && labels_ok && between == 0) {
        let label_pen = usize::from(!labels_ok).saturating_add(usize::from(!room_ok));
        let penalty =
            24_usize.saturating_add(12_usize.saturating_mul(between.saturating_add(label_pen)));
        return penalty;
    }
    0
}

/// The cost of an arrow between two rows: least where it runs straight, more where it turns
/// once, most where no plain way is clear.
fn upright_cost(
    board: &Board<'_>,
    (u, iu, ru): (usize, &LaneItem, usize),
    (v, iv, rv): (usize, &LaneItem, usize),
    (su, sv): (Side, Side),
) -> usize {
    let dr = ru.abs_diff(rv);
    let (lo, hi) = (ru.min(rv), ru.max(rv));
    let mid_rows = lo.saturating_add(1)..hi;

    let straight_v = {
        let sx0 = iu.x0.max(iv.x0);
        let sx1 = iu.x1.min(iv.x1);
        let cand = if iu.point {
            let cx = iu.x0.midpoint(iu.x1);
            (cx >= iv.x0 && cx <= iv.x1).then_some(cx)
        } else if iv.point {
            let cx = iv.x0.midpoint(iv.x1);
            (cx >= iu.x0 && cx <= iu.x1).then_some(cx)
        } else if sx1.saturating_sub(sx0) >= board.metrics.inset.saturating_mul(2) {
            Some(sx0.midpoint(sx1))
        } else {
            None
        };
        cand.is_some_and(|x| {
            mid_rows
                .clone()
                .all(|r| board.blockers(r, x, x, (u, v)) == 0)
        })
    };

    let l1_clear = sv != Side::Left
        && vertical_ports(iu, board.metrics.inset)
            .into_iter()
            .any(|ux| {
                iv.x0 >= ux.saturating_add(board.metrics.straight_need)
                    && mid_rows
                        .clone()
                        .all(|r| board.blockers(r, ux, ux, (u, v)) == 0)
                    && board.blockers(rv, ux, iv.x0, (u, v)) == 0
            });

    let l2_clear = su != Side::Right
        && vertical_ports(iv, board.metrics.inset)
            .into_iter()
            .any(|vx| {
                vx >= iu.x1.saturating_add(board.metrics.straight_need)
                    && board.blockers(ru, iu.x1, vx, (u, v)) == 0
                    && mid_rows
                        .clone()
                        .all(|r| board.blockers(r, vx, vx, (u, v)) == 0)
            });

    if straight_v {
        dr
    } else if l1_clear || l2_clear {
        2_usize.saturating_add(2_usize.saturating_mul(dr.saturating_sub(1)))
    } else {
        20_usize.saturating_add(6_usize.saturating_mul(dr))
    }
}

/// What item `i` on row `r` costs its arrows to the lanes above.
fn up_cost(board: &Board<'_>, (i, item): (usize, &LaneItem), r: usize) -> usize {
    let ports = vertical_ports(item, board.metrics.inset);
    let min_block = ports
        .into_iter()
        .map(|x| {
            (0..r).fold(0_usize, |sum, above| {
                sum.saturating_add(board.blockers(above, x, x, (i, i)))
            })
        })
        .min()
        .unwrap_or(0);
    let any_block = (0..r).fold(0_usize, |sum, above| {
        sum.saturating_add(board.blockers(above, item.x0, item.x1, (i, i)))
    });
    let per_edge = 20_usize
        .saturating_mul(min_block)
        .saturating_add(4_usize.saturating_mul(any_block))
        .saturating_add(3_usize.saturating_mul(r));
    item.up.saturating_mul(per_edge)
}

/// What item `i` on row `r` costs its arrows to the lanes below.
fn down_cost(board: &Board<'_>, (i, item): (usize, &LaneItem), r: usize) -> usize {
    let num_rows = board.rows.all.len();
    let ports = vertical_ports(item, board.metrics.inset);
    let below_start = r.saturating_add(1);
    let min_block = ports
        .into_iter()
        .map(|x| {
            (below_start..num_rows).fold(0_usize, |sum, below| {
                sum.saturating_add(board.blockers(below, x, x, (i, i)))
            })
        })
        .min()
        .unwrap_or(0);
    let any_block = (below_start..num_rows).fold(0_usize, |sum, below| {
        sum.saturating_add(board.blockers(below, item.x0, item.x1, (i, i)))
    });
    let dist = num_rows.saturating_sub(1).saturating_sub(r);
    let per_edge = 20_usize
        .saturating_mul(min_block)
        .saturating_add(4_usize.saturating_mul(any_block))
        .saturating_add(3_usize.saturating_mul(dist));
    item.down.saturating_mul(per_edge)
}
