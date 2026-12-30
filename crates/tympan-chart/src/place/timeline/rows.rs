//! Per-lane row selection for timelines with `after` arrows.
//!
//! Each lane is laid out independently using only its own items, same-lane `after` edges, and
//! whether cross-lane arrows leave toward lanes above or below it. Editing an item in one lane
//! therefore leaves the rows of every other lane alone, and lanes with no arrows keep the
//! first-fit order of a plain timeline.

use super::model::{Side, Taken};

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
    let order = topological_order(items, same_edges);

    // Phase 1: incremental constructive placement.
    let mut rows: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut placed_row: Vec<Option<usize>> = vec![None; count];
    let mut placed_side: Vec<usize> = vec![0; count];

    for &item_idx in &order {
        let Some(item) = items.get(item_idx) else {
            continue;
        };
        let mut best: Option<(usize, usize, usize, bool)> = None;
        let mut any_existing = false;

        // Try every existing row and every clear candidate side.
        for r in 0..rows.len() {
            for (s_idx, &(_, span)) in item.sides.iter().enumerate() {
                if !rows.get(r).is_some_and(|row| row_clear(items, row, span)) {
                    continue;
                }
                any_existing = true;
                if let Some(row) = rows.get_mut(r) {
                    row.push((item_idx, s_idx));
                }
                set_opt(&mut placed_row, item_idx, Some(r));
                set_val(&mut placed_side, item_idx, s_idx);
                let cost =
                    partial_cost(items, same_edges, &rows, &placed_row, &placed_side, metrics);
                if let Some(row) = rows.get_mut(r) {
                    row.pop();
                }
                set_opt(&mut placed_row, item_idx, None);
                let candidate = (cost, r, s_idx, false);
                if best.is_none_or(|b| candidate < b) {
                    best = Some(candidate);
                }
            }
        }

        // Try opening a new row (at top, at bottom, or adjacent to a placed same-lane neighbour),
        // unless `compact` forbids opening a new row when an existing row fits.
        if !metrics.compact || !any_existing {
            let new_positions = new_row_positions(item_idx, same_edges, &placed_row, rows.len());
            for pos in new_positions {
                if pos > rows.len() {
                    continue;
                }
                for s_idx in 0..item.sides.len() {
                    rows.insert(pos, vec![(item_idx, s_idx)]);
                    sync_placed(&rows, &mut placed_row, &mut placed_side);
                    let cost =
                        partial_cost(items, same_edges, &rows, &placed_row, &placed_side, metrics);
                    rows.remove(pos);
                    sync_placed(&rows, &mut placed_row, &mut placed_side);
                    let candidate = (cost, pos, s_idx, true);
                    if best.is_none_or(|b| candidate < b) {
                        best = Some(candidate);
                    }
                }
            }
        }

        if let Some((_, pos, s_idx, is_new)) = best {
            if is_new && pos <= rows.len() {
                rows.insert(pos, vec![(item_idx, s_idx)]);
                sync_placed(&rows, &mut placed_row, &mut placed_side);
            } else if let Some(row) = rows.get_mut(pos) {
                row.push((item_idx, s_idx));
                set_opt(&mut placed_row, item_idx, Some(pos));
                set_val(&mut placed_side, item_idx, s_idx);
            }
        } else {
            rows.push(vec![(item_idx, 0)]);
            let r = rows.len().saturating_sub(1);
            set_opt(&mut placed_row, item_idx, Some(r));
            set_val(&mut placed_side, item_idx, 0);
        }
    }

    // Phase 2: deterministic local search (row swaps, single-item relocations, pairwise swaps).
    let mut current_cost =
        partial_cost(items, same_edges, &rows, &placed_row, &placed_side, metrics);
    let max_passes = if count <= 40 { 4 } else { 2 };
    for _ in 0..max_passes {
        let before = current_cost;
        current_cost = swap_rows(
            items,
            same_edges,
            &mut rows,
            &mut placed_row,
            &mut placed_side,
            metrics,
            current_cost,
        );
        current_cost = relocate_items(
            items,
            same_edges,
            &mut rows,
            &mut placed_row,
            &mut placed_side,
            metrics,
            current_cost,
        );
        if count <= 40 {
            current_cost = swap_items(
                items,
                same_edges,
                &mut rows,
                &mut placed_row,
                &mut placed_side,
                metrics,
                current_cost,
            );
        }
        if current_cost == before {
            break;
        }
    }

    (0..count)
        .map(|i| {
            (
                placed_row.get(i).copied().flatten().unwrap_or(0),
                placed_side.get(i).copied().unwrap_or(0),
            )
        })
        .collect()
}

fn new_row_positions(
    item_idx: usize,
    same_edges: &[(usize, usize)],
    placed_row: &[Option<usize>],
    num_rows: usize,
) -> Vec<usize> {
    let mut positions = vec![num_rows];
    if num_rows > 0 {
        positions.push(0);
    }
    for &(u, v) in same_edges {
        let other = if v == item_idx {
            Some(u)
        } else if u == item_idx {
            Some(v)
        } else {
            None
        };
        if let Some(other) = other
            && let Some(ro) = placed_row.get(other).copied().flatten()
        {
            positions.push(ro);
            positions.push(ro.saturating_add(1));
        }
    }
    positions.sort_unstable();
    positions.dedup();
    positions
}

fn swap_rows(
    items: &[LaneItem],
    same_edges: &[(usize, usize)],
    rows: &mut [Vec<(usize, usize)>],
    placed_row: &mut [Option<usize>],
    placed_side: &mut [usize],
    metrics: Metrics,
    mut current_cost: usize,
) -> usize {
    loop {
        let mut best_swap: Option<(usize, usize, usize)> = None;
        let num_rows = rows.len();
        for r1 in 0..num_rows {
            for r2 in r1.saturating_add(1)..num_rows {
                rows.swap(r1, r2);
                sync_placed(rows, placed_row, placed_side);
                let cost = partial_cost(items, same_edges, rows, placed_row, placed_side, metrics);
                rows.swap(r1, r2);
                if cost < current_cost && best_swap.is_none_or(|b| cost < b.0) {
                    best_swap = Some((cost, r1, r2));
                }
            }
        }
        if let Some((cost, r1, r2)) = best_swap {
            rows.swap(r1, r2);
            sync_placed(rows, placed_row, placed_side);
            current_cost = cost;
        } else {
            sync_placed(rows, placed_row, placed_side);
            return current_cost;
        }
    }
}

fn relocate_items(
    items: &[LaneItem],
    same_edges: &[(usize, usize)],
    rows: &mut Vec<Vec<(usize, usize)>>,
    placed_row: &mut [Option<usize>],
    placed_side: &mut [usize],
    metrics: Metrics,
    mut current_cost: usize,
) -> usize {
    for (item_idx, item) in items.iter().enumerate() {
        let Some(orig_row) = placed_row.get(item_idx).copied().flatten() else {
            continue;
        };
        let orig_side = placed_side.get(item_idx).copied().unwrap_or(0);
        let Some(orig_pos) = rows
            .get(orig_row)
            .and_then(|row| row.iter().position(|&(idx, _)| idx == item_idx))
        else {
            continue;
        };
        if let Some(row) = rows.get_mut(orig_row) {
            row.remove(orig_pos);
        }
        let removed_empty = rows.get(orig_row).is_some_and(Vec::is_empty);
        if removed_empty && orig_row < rows.len() {
            rows.remove(orig_row);
        }

        let mut best_move: Option<(usize, usize, usize, bool)> = None;
        let num_rows = rows.len();
        for r in 0..num_rows {
            for (s_idx, &(_, span)) in item.sides.iter().enumerate() {
                if !rows.get(r).is_some_and(|row| row_clear(items, row, span)) {
                    continue;
                }
                if let Some(row) = rows.get_mut(r) {
                    row.push((item_idx, s_idx));
                }
                sync_placed(rows, placed_row, placed_side);
                let cost = partial_cost(items, same_edges, rows, placed_row, placed_side, metrics);
                if let Some(row) = rows.get_mut(r) {
                    row.pop();
                }
                if cost < current_cost && best_move.is_none_or(|b| cost < b.0) {
                    best_move = Some((cost, r, s_idx, false));
                }
            }
        }

        if !metrics.compact || removed_empty {
            sync_placed(rows, placed_row, placed_side);
            let try_new = new_row_positions(item_idx, same_edges, placed_row, num_rows);
            for pos in try_new {
                if pos > rows.len() {
                    continue;
                }
                for s_idx in 0..item.sides.len() {
                    rows.insert(pos, vec![(item_idx, s_idx)]);
                    sync_placed(rows, placed_row, placed_side);
                    let cost =
                        partial_cost(items, same_edges, rows, placed_row, placed_side, metrics);
                    rows.remove(pos);
                    if cost < current_cost && best_move.is_none_or(|b| cost < b.0) {
                        best_move = Some((cost, pos, s_idx, true));
                    }
                }
            }
        }

        if let Some((cost, pos, s_idx, is_new)) = best_move {
            if is_new && pos <= rows.len() {
                rows.insert(pos, vec![(item_idx, s_idx)]);
            } else if let Some(row) = rows.get_mut(pos) {
                row.push((item_idx, s_idx));
            }
            sync_placed(rows, placed_row, placed_side);
            current_cost = cost;
        } else {
            if removed_empty && orig_row <= rows.len() {
                rows.insert(orig_row, vec![(item_idx, orig_side)]);
            } else if let Some(row) = rows.get_mut(orig_row)
                && orig_pos <= row.len()
            {
                row.insert(orig_pos, (item_idx, orig_side));
            }
            sync_placed(rows, placed_row, placed_side);
        }
    }
    current_cost
}

fn swap_items(
    items: &[LaneItem],
    same_edges: &[(usize, usize)],
    rows: &mut [Vec<(usize, usize)>],
    placed_row: &mut [Option<usize>],
    placed_side: &mut [usize],
    metrics: Metrics,
    mut current_cost: usize,
) -> usize {
    let count = items.len();
    for i in 0..count {
        for j in i.saturating_add(1)..count {
            let (Some(ri), Some(rj)) = (
                placed_row.get(i).copied().flatten(),
                placed_row.get(j).copied().flatten(),
            ) else {
                continue;
            };
            if ri == rj {
                continue;
            }
            let (Some(item_i), Some(item_j)) = (items.get(i), items.get(j)) else {
                continue;
            };
            let si_old = placed_side.get(i).copied().unwrap_or(0);
            let sj_old = placed_side.get(j).copied().unwrap_or(0);
            let Some(pi) = rows
                .get(ri)
                .and_then(|row| row.iter().position(|&(idx, _)| idx == i))
            else {
                continue;
            };
            let Some(pj) = rows
                .get(rj)
                .and_then(|row| row.iter().position(|&(idx, _)| idx == j))
            else {
                continue;
            };
            if let Some(row) = rows.get_mut(ri) {
                row.remove(pi);
            }
            if let Some(row) = rows.get_mut(rj) {
                row.remove(pj);
            }

            let mut best_pair: Option<(usize, usize, usize)> = None;
            for (si, &(_, span_i)) in item_i.sides.iter().enumerate() {
                if !rows
                    .get(rj)
                    .is_some_and(|row| row_clear(items, row, span_i))
                {
                    continue;
                }
                for (sj, &(_, span_j)) in item_j.sides.iter().enumerate() {
                    if !rows
                        .get(ri)
                        .is_some_and(|row| row_clear(items, row, span_j))
                    {
                        continue;
                    }
                    if let Some(row) = rows.get_mut(rj) {
                        row.push((i, si));
                    }
                    if let Some(row) = rows.get_mut(ri) {
                        row.push((j, sj));
                    }
                    sync_placed(rows, placed_row, placed_side);
                    let cost =
                        partial_cost(items, same_edges, rows, placed_row, placed_side, metrics);
                    if let Some(row) = rows.get_mut(rj) {
                        row.pop();
                    }
                    if let Some(row) = rows.get_mut(ri) {
                        row.pop();
                    }
                    if cost < current_cost && best_pair.is_none_or(|b| cost < b.0) {
                        best_pair = Some((cost, si, sj));
                    }
                }
            }

            if let Some((cost, si, sj)) = best_pair {
                if let Some(row) = rows.get_mut(rj) {
                    row.push((i, si));
                }
                if let Some(row) = rows.get_mut(ri) {
                    row.push((j, sj));
                }
                sync_placed(rows, placed_row, placed_side);
                current_cost = cost;
            } else {
                if let Some(row) = rows.get_mut(ri)
                    && pi <= row.len()
                {
                    row.insert(pi, (i, si_old));
                }
                if let Some(row) = rows.get_mut(rj)
                    && pj <= row.len()
                {
                    row.insert(pj, (j, sj_old));
                }
                sync_placed(rows, placed_row, placed_side);
            }
        }
    }
    current_cost
}

fn set_opt(slots: &mut [Option<usize>], index: usize, value: Option<usize>) {
    if let Some(slot) = slots.get_mut(index) {
        *slot = value;
    }
}

fn set_val(slots: &mut [usize], index: usize, value: usize) {
    if let Some(slot) = slots.get_mut(index) {
        *slot = value;
    }
}

fn sync_placed(
    rows: &[Vec<(usize, usize)>],
    placed_row: &mut [Option<usize>],
    placed_side: &mut [usize],
) {
    for slot in placed_row.iter_mut() {
        *slot = None;
    }
    for (r, row) in rows.iter().enumerate() {
        for &(item_idx, side_idx) in row {
            set_opt(placed_row, item_idx, Some(r));
            set_val(placed_side, item_idx, side_idx);
        }
    }
}

fn clear_pair(a: Taken, b: Taken) -> bool {
    a.x0 >= b.x1.saturating_add(b.right.max(a.left))
        || b.x0 >= a.x1.saturating_add(a.right.max(b.left))
}

fn row_clear(items: &[LaneItem], row: &[(usize, usize)], span: Taken) -> bool {
    row.iter().all(|&(other_idx, other_side)| {
        items
            .get(other_idx)
            .and_then(|item| item.sides.get(other_side))
            .is_none_or(|&(_, other)| clear_pair(span, other))
    })
}

/// Topological order over `same_edges`, breaking ties by arrow involvement, start date, and index.
fn topological_order(items: &[LaneItem], same_edges: &[(usize, usize)]) -> Vec<usize> {
    let count = items.len();
    let mut indeg = vec![0_usize; count];
    let mut has_same = vec![false; count];
    for &(u, v) in same_edges {
        if u < count && v < count && u != v {
            if let Some(slot) = indeg.get_mut(v) {
                *slot = slot.saturating_add(1);
            }
            if let Some(slot) = has_same.get_mut(u) {
                *slot = true;
            }
            if let Some(slot) = has_same.get_mut(v) {
                *slot = true;
            }
        }
    }
    let key = |i: usize| {
        let (involved, begins) = items.get(i).map_or((false, 0_i128), |item| {
            let same = has_same.get(i).copied().unwrap_or(false);
            (item.up > 0 || item.down > 0 || same, item.begins)
        });
        (!involved, begins, i)
    };
    let mut ready: Vec<usize> = (0..count)
        .filter(|&i| indeg.get(i).copied() == Some(0))
        .collect();
    let mut order = Vec::with_capacity(count);
    let mut seen = vec![false; count];
    while !ready.is_empty() {
        ready.sort_by_key(|&i| key(i));
        let next = ready.remove(0);
        if seen.get(next).copied().unwrap_or(true) {
            continue;
        }
        if let Some(slot) = seen.get_mut(next) {
            *slot = true;
        }
        order.push(next);
        for &(u, v) in same_edges {
            if u == next
                && !seen.get(v).copied().unwrap_or(true)
                && let Some(slot) = indeg.get_mut(v)
            {
                *slot = slot.saturating_sub(1);
                if *slot == 0 {
                    ready.push(v);
                }
            }
        }
    }
    for (i, &was_seen) in seen.iter().enumerate() {
        if !was_seen {
            order.push(i);
        }
    }
    order
}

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

/// Evaluates the quality of the current row assignment for placed items (lower is better).
fn partial_cost(
    items: &[LaneItem],
    same_edges: &[(usize, usize)],
    rows: &[Vec<(usize, usize)>],
    placed_row: &[Option<usize>],
    placed_side: &[usize],
    metrics: Metrics,
) -> usize {
    let num_rows = rows.len();
    let mut cost: usize = 0;

    let blockers_on_row =
        |row_idx: usize, x0: i32, x1: i32, skip_a: usize, skip_b: usize| -> usize {
            let Some(row) = rows.get(row_idx) else {
                return 0;
            };
            let lo = x0.saturating_sub(metrics.air);
            let hi = x1.saturating_add(metrics.air);
            row.iter()
                .filter(|&&(idx, _)| idx != skip_a && idx != skip_b)
                .filter(|&&(idx, s_idx)| {
                    items
                        .get(idx)
                        .and_then(|item| item.sides.get(s_idx))
                        .is_some_and(|&(_, span)| span.x0 < hi && lo < span.x1)
                })
                .count()
        };

    // 1. Same-lane edges.
    for &(u, v) in same_edges {
        let (Some(ru), Some(rv)) = (
            placed_row.get(u).copied().flatten(),
            placed_row.get(v).copied().flatten(),
        ) else {
            continue;
        };
        let (Some(iu), Some(iv)) = (items.get(u), items.get(v)) else {
            continue;
        };
        let su = placed_side
            .get(u)
            .and_then(|&s| iu.sides.get(s))
            .map_or(Side::Inside, |&(side, _)| side);
        let sv = placed_side
            .get(v)
            .and_then(|&s| iv.sides.get(s))
            .map_or(Side::Inside, |&(side, _)| side);

        if ru == rv {
            let room_ok = iv.x0 >= iu.x1.saturating_add(metrics.straight_need);
            let labels_ok = su != Side::Right && sv != Side::Left;
            let between = if iu.x1 < iv.x0 {
                blockers_on_row(ru, iu.x1, iv.x0, u, v)
            } else {
                1
            };
            if !(room_ok && labels_ok && between == 0) {
                let label_pen = usize::from(!labels_ok).saturating_add(usize::from(!room_ok));
                let penalty = 24_usize
                    .saturating_add(12_usize.saturating_mul(between.saturating_add(label_pen)));
                cost = cost.saturating_add(penalty);
            }
        } else {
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
                } else if sx1.saturating_sub(sx0) >= metrics.inset.saturating_mul(2) {
                    Some(sx0.midpoint(sx1))
                } else {
                    None
                };
                cand.is_some_and(|x| {
                    mid_rows
                        .clone()
                        .all(|r| blockers_on_row(r, x, x, u, v) == 0)
                })
            };

            let l1_clear = sv != Side::Left
                && vertical_ports(iu, metrics.inset).into_iter().any(|ux| {
                    iv.x0 >= ux.saturating_add(metrics.straight_need)
                        && mid_rows
                            .clone()
                            .all(|r| blockers_on_row(r, ux, ux, u, v) == 0)
                        && blockers_on_row(rv, ux, iv.x0, u, v) == 0
                });

            let l2_clear = su != Side::Right
                && vertical_ports(iv, metrics.inset).into_iter().any(|vx| {
                    vx >= iu.x1.saturating_add(metrics.straight_need)
                        && blockers_on_row(ru, iu.x1, vx, u, v) == 0
                        && mid_rows
                            .clone()
                            .all(|r| blockers_on_row(r, vx, vx, u, v) == 0)
                });

            if straight_v {
                cost = cost.saturating_add(dr);
            } else if l1_clear || l2_clear {
                cost = cost.saturating_add(
                    2_usize.saturating_add(2_usize.saturating_mul(dr.saturating_sub(1))),
                );
            } else {
                cost = cost.saturating_add(20_usize.saturating_add(6_usize.saturating_mul(dr)));
            }
        }
    }

    // 2. Cross-lane edges: keep arrows to lanes above near row 0, and to lanes below near bottom.
    for (i, item) in items.iter().enumerate() {
        let Some(r) = placed_row.get(i).copied().flatten() else {
            continue;
        };
        if item.up > 0 {
            let ports = vertical_ports(item, metrics.inset);
            let min_block = ports
                .into_iter()
                .map(|x| {
                    (0..r).fold(0_usize, |sum, above| {
                        sum.saturating_add(blockers_on_row(above, x, x, i, i))
                    })
                })
                .min()
                .unwrap_or(0);
            let any_block = (0..r).fold(0_usize, |sum, above| {
                sum.saturating_add(blockers_on_row(above, item.x0, item.x1, i, i))
            });
            let per_edge = 20_usize
                .saturating_mul(min_block)
                .saturating_add(4_usize.saturating_mul(any_block))
                .saturating_add(3_usize.saturating_mul(r));
            cost = cost.saturating_add(item.up.saturating_mul(per_edge));
        }
        if item.down > 0 {
            let ports = vertical_ports(item, metrics.inset);
            let below_start = r.saturating_add(1);
            let min_block = ports
                .into_iter()
                .map(|x| {
                    (below_start..num_rows).fold(0_usize, |sum, below| {
                        sum.saturating_add(blockers_on_row(below, x, x, i, i))
                    })
                })
                .min()
                .unwrap_or(0);
            let any_block = (below_start..num_rows).fold(0_usize, |sum, below| {
                sum.saturating_add(blockers_on_row(below, item.x0, item.x1, i, i))
            });
            let dist = num_rows.saturating_sub(1).saturating_sub(r);
            let per_edge = 20_usize
                .saturating_mul(min_block)
                .saturating_add(4_usize.saturating_mul(any_block))
                .saturating_add(3_usize.saturating_mul(dist));
            cost = cost.saturating_add(item.down.saturating_mul(per_edge));
        }
        if placed_side.get(i).copied().unwrap_or(0) > 0 {
            cost = cost.saturating_add(1);
        }
    }

    // 3. Row count penalty (allows opening an extra row to unblock a covered arrow, without
    //    inflating height for minor gains).
    cost.saturating_add(8_usize.saturating_mul(num_rows))
}
