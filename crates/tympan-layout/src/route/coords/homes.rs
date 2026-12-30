//! The leg that carries the label of a route no gap has given a place, and the room it asks.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use crate::block::{add, sub, up_whole};
use crate::grid::Demand;
use crate::place::{Arrangement, Measured};
use crate::route::room::{air, gap_size, label_need, require_gap, room_beside, stretches, upright};
use crate::route::types::{Home, Plan, Shape};
use crate::route::ways::gap_between;

/// The index of the longest level leg, or of the first leg.
fn longest_level(corners: &[(i64, i64)]) -> usize {
    corners
        .windows(2)
        .enumerate()
        .filter_map(|(i, w)| match w {
            [a, b] if a.1 == b.1 => Some((sub(a.0, b.0).saturating_abs(), Reverse(i))),
            _ => None,
        })
        .max()
        .map_or(0, |(_, Reverse(i))| i)
}

/// The leg of a route of this shape that its label is beside.
fn label_leg(shape: Shape, corners: &[(i64, i64)]) -> usize {
    let level_leg = || {
        corners
            .windows(2)
            .position(|w| matches!(w, [a, b] if a.1 == b.1))
    };
    match shape {
        Shape::Elbow => level_leg().unwrap_or(0),
        Shape::Loop => 1,
        Shape::Detour => longest_level(corners),
        Shape::Straight | Shape::Channel(_) | Shape::Lane(_) => 0,
        Shape::Via => longest_level(corners),
    }
}

/// Labels of the other routes: each on one leg, and a gap it crosses grows to hold it.
pub(super) fn place_homes(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    homes: &mut BTreeMap<usize, Home>,
    need: &mut Demand,
) {
    for (p, plan) in plans.iter().enumerate() {
        let (Some(text), Some(way), Some(Some(corners))) =
            (measured.labels.get(&plan.number), plan.way(), points.get(p))
        else {
            continue;
        };
        if homes.contains_key(&p) {
            continue;
        }
        let legs = corners.len().saturating_sub(1);
        let leg = label_leg(way.shape, corners);
        homes.insert(p, (leg, None));
        let Some(&[a, b]) = corners.windows(2).nth(leg) else {
            continue;
        };
        if way.shape == Shape::Via {
            continue;
        }
        let level = a.1 == b.1;
        if !level {
            let others = upright(measured, plans, points, p);
            room_beside(measured, arrangement, plan, (a, b), (text, &others), need);
        }
        let head = leg.saturating_add(1) == legs;
        let air = match gap_between(plan, level) {
            Some(gap) if !level => air(measured, plan, gap),
            _ => 0,
        };
        let wanted = add(label_need(plan.pen, text, level, head), air);
        let (longest, middle) = stretches(measured, arrangement, plan, a, b);
        let short = if longest >= wanted {
            0
        } else {
            sub(wanted, middle)
        };
        if short > 0
            && let Some(gap) = gap_between(plan, level)
        {
            let (start, end) = gap_size(arrangement, plan.grid, level, gap);
            require_gap(
                need,
                plan.grid,
                level,
                gap,
                up_whole(add(sub(end, start), short)),
            );
        }
    }
}
