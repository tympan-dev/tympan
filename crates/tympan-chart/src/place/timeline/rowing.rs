//! Which row of its lane each item takes.

use super::arrows;
use super::measure::{Measured, off};
use super::model::{ABOUT, Laid, Lane, Side, Taken};
use super::plan::Job;
use super::rows;
use crate::place::geometry::{U, up};

/// The row and the side of each measured item. Lanes are chosen independently: lanes without
/// arrows keep first-fit source order (byte-for-byte identical for plans without `after`), while
/// lanes with arrows choose rows so same-lane and cross-lane arrows stay short and unobstructed.
pub(super) fn choose_rows(
    job: &Job<'_>,
    measured: &[Measured],
    lanes: usize,
) -> Vec<(usize, usize)> {
    let &Job {
        timeline,
        kit,
        compact,
        ..
    } = job;
    let arrows_of = timeline.arrows();
    let mut chosen: Vec<(usize, usize)> = vec![(0, 0); measured.len()];
    let mut by_lane: Vec<Vec<usize>> = vec![Vec::new(); lanes];
    for (idx, m) in measured.iter().enumerate() {
        if let Some(slot) = by_lane.get_mut(m.lane) {
            slot.push(idx);
        }
    }
    let mut item_to_local: Vec<Option<(usize, usize)>> = vec![None; timeline.items.len()];
    for (lane_idx, members) in by_lane.iter().enumerate() {
        for (local, &m_idx) in members.iter().enumerate() {
            if let Some(m) = measured.get(m_idx)
                && let Some(slot) = item_to_local.get_mut(m.n)
            {
                *slot = Some((lane_idx, local));
            }
        }
    }
    let head_len = kit.edges.default.head.map_or(6 * U, |h| h.length);
    let straight_need = up(head_len.saturating_mul(4).div_euclid(5));
    let metrics = rows::Metrics {
        straight_need,
        inset: arrows::IN,
        air: arrows::AIR,
        compact,
    };
    for (lane_idx, members) in by_lane.iter().enumerate() {
        let edges = lane_edges(lane_idx, members.len(), &arrows_of, &item_to_local);
        let assigned = if edges.any {
            rows::assign(&lane_items(measured, members, &edges), &edges.same, metrics)
        } else {
            first_fit(measured, members)
        };
        for (&m_idx, (row, s_idx)) in members.iter().zip(assigned) {
            if let Some(slot) = chosen.get_mut(m_idx) {
                *slot = (row, s_idx);
            }
        }
    }
    chosen
}

/// The arrows of one lane, as its rows are chosen by them.
pub(super) struct LaneEdges {
    /// Those from one of its items to another, by their places in the lane.
    pub(super) same: Vec<(usize, usize)>,
    /// How many of each item's arrows leave the lane upwards, and downwards.
    pub(super) up: Vec<usize>,
    pub(super) down: Vec<usize>,
    pub(super) any: bool,
}

pub(super) fn lane_edges(
    lane_idx: usize,
    members: usize,
    arrows_of: &[(usize, usize)],
    item_to_local: &[Option<(usize, usize)>],
) -> LaneEdges {
    let mut same_edges = Vec::new();
    let mut up_counts = vec![0_usize; members];
    let mut down_counts = vec![0_usize; members];
    let mut has_arrows = false;
    let bump = |counts: &mut [usize], idx: usize| {
        if let Some(slot) = counts.get_mut(idx) {
            *slot = slot.saturating_add(1);
        }
    };
    for &(from, to) in arrows_of {
        let Some(&(fl, f_loc)) = item_to_local.get(from).and_then(Option::as_ref) else {
            continue;
        };
        let Some(&(tl, t_loc)) = item_to_local.get(to).and_then(Option::as_ref) else {
            continue;
        };
        if fl == lane_idx && tl == lane_idx {
            same_edges.push((f_loc, t_loc));
            has_arrows = true;
        } else if fl == lane_idx {
            if tl < lane_idx {
                bump(&mut up_counts, f_loc);
            } else {
                bump(&mut down_counts, f_loc);
            }
            has_arrows = true;
        } else if tl == lane_idx {
            if fl < lane_idx {
                bump(&mut up_counts, t_loc);
            } else {
                bump(&mut down_counts, t_loc);
            }
            has_arrows = true;
        }
    }
    LaneEdges {
        same: same_edges,
        up: up_counts,
        down: down_counts,
        any: has_arrows,
    }
}

/// Each member in the first row that has one of its sides clear, in the order written.
pub(super) fn first_fit(measured: &[Measured], members: &[usize]) -> Vec<(usize, usize)> {
    let clear = |taken: &[Taken], one: Taken| {
        taken.iter().all(|other| {
            one.x0 >= other.x1.saturating_add(other.right.max(one.left))
                || other.x0 >= one.x1.saturating_add(one.right.max(other.left))
        })
    };
    let mut taken_rows: Vec<Vec<Taken>> = Vec::new();
    let mut chosen = Vec::with_capacity(members.len());
    for &m_idx in members {
        let Some(m) = measured.get(m_idx) else {
            chosen.push((0, 0));
            continue;
        };
        let found = (0..taken_rows.len()).find_map(|row| {
            let taken = taken_rows.get(row)?;
            m.sides
                .iter()
                .enumerate()
                .find(|(_, (_, span))| clear(taken, *span))
                .map(|(s_idx, &(_, span))| (row, s_idx, span))
        });
        let (row, s_idx, span) = match (found, m.sides.first()) {
            (Some(found), _) => found,
            (None, Some(&(_, span))) => {
                taken_rows.push(Vec::new());
                (taken_rows.len().saturating_sub(1), 0, span)
            }
            (None, None) => {
                chosen.push((0, 0));
                continue;
            }
        };
        if let Some(taken) = taken_rows.get_mut(row) {
            taken.push(span);
        }
        chosen.push((row, s_idx));
    }
    chosen
}

pub(super) fn lane_items(
    measured: &[Measured],
    members: &[usize],
    edges: &LaneEdges,
) -> Vec<rows::LaneItem> {
    let (up_counts, down_counts) = (&edges.up, &edges.down);
    members
        .iter()
        .enumerate()
        .filter_map(|(local, &m_idx)| {
            let m = measured.get(m_idx)?;
            Some(rows::LaneItem {
                x0: m.x0,
                x1: m.x1,
                point: m.point,
                begins: m.begins,
                sides: m.sides.clone(),
                up: up_counts.get(local).copied().unwrap_or(0),
                down: down_counts.get(local).copied().unwrap_or(0),
            })
        })
        .collect()
}

/// Gives each item its row in its lane, as high as it needs.
pub(super) fn lay(
    job: &Job<'_>,
    lanes: &mut [Lane],
    measured: Vec<Measured>,
    chosen: Vec<(usize, usize)>,
) -> Vec<(usize, Laid)> {
    let look = job.kit.timeline;
    let mut laid = Vec::with_capacity(measured.len());
    for (m, (row, s_idx)) in measured.into_iter().zip(chosen) {
        let Some(&(side, span)) = m.sides.get(s_idx) else {
            continue;
        };
        let Some(lane) = lanes.get_mut(m.lane) else {
            continue;
        };
        if lane.taken.len() <= row {
            lane.taken.resize_with(row.saturating_add(1), Vec::new);
            lane.rows.resize(row.saturating_add(1), 0);
        }
        let tall = if m.point {
            look.diamond
        } else if side == Side::Inside {
            look.bar_height.max(up(m.high.saturating_add(ABOUT)))
        } else {
            look.bar_height
        };
        if let Some(taken) = lane.taken.get_mut(row) {
            taken.push(span);
        }
        if let Some(had) = lane.rows.get_mut(row) {
            let needs = if m.point { look.bar_height } else { tall };
            *had = (*had).max(needs).max(up(m.high));
        }
        laid.push((
            m.n,
            Laid {
                x0: m.x0,
                x1: m.x1,
                point: m.point,
                words: m.sets,
                off: off(job, if side == Side::Left { m.into } else { m.out }),
                side,
                row,
                tall,
                color: m.color,
            },
        ));
    }
    laid
}
