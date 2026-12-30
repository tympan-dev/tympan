//! Bringing the ports of one arrangement where its lines run best: straight lines straight,
//! reciprocals on parallel tracks, and legs that would lie on each other apart.

mod pairs;

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::Side;
use tympan_model::id::Name;

use crate::block::{add, floor_whole, half, sub, up_whole};
use crate::place::{Arrangement, Measured};
use crate::ports::sideways;

use super::loops::set_loops;
use super::nudge::nudge_elbow;
use super::types::{Plan, Shape, Sides, Trunk, Way};

/// Moves the ports of every side into place. Returns the plans that were to run straight and
/// cannot.
pub(super) fn settle(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    sides: &mut Sides,
) -> BTreeSet<usize> {
    let paired_aligned = pairs::align_pairs(plans, sides);
    for run in runs_through(plans, sides) {
        level(sides, &run, plans);
    }
    let unaligned = align_straight(plans, sides, &paired_aligned);
    sides.respread_all();
    for (p, plan) in plans.iter().enumerate() {
        nudge_elbow(sides, measured, arrangement, plan, p);
    }

    part_mirrored(plans, sides);
    part_jogs(plans, sides);
    set_loops(measured, arrangement, plans, sides);
    unaligned
}

/// Aligns the two ends of every straight line that is not one of an aligned pair; returns those
/// whose ends could not be brought to one line.
fn align_straight(
    plans: &[Plan<'_>],
    sides: &mut Sides,
    paired_aligned: &BTreeSet<usize>,
) -> BTreeSet<usize> {
    let mut unaligned = BTreeSet::new();
    for (p, plan) in plans.iter().enumerate() {
        if paired_aligned.contains(&p) {
            continue;
        }
        if plan.way().is_some_and(|w| w.shape == Shape::Straight) {
            // A solo pinned fork branch only stays straight when its target already stands under
            // the stem; when the stem shares a side with other ports, let the straight child align it.
            let fork_off = matches!(plan.trunk, Some(Trunk::Fork(..)))
                && sides.fixed(p, false)
                && sides
                    .at(p, false)
                    .zip(sides.at(p, true))
                    .is_some_and(|(a, b)| a != b);
            if fork_off || !align(sides, p, plan.hugs) {
                unaligned.insert(p);
            }
        }
    }
    unaligned
}

/// The straight lines that run on through a box: each set has two or more, and every two
/// neighbours in it are the only lines on two opposite sides of one box.
fn runs_through(plans: &[Plan<'_>], sides: &Sides) -> Vec<BTreeSet<usize>> {
    let mut alone: BTreeMap<(&Name, bool), Vec<usize>> = BTreeMap::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way().filter(|way| way.shape == Shape::Straight) else {
            continue;
        };
        let counts = sides.counts.get(p).copied().unwrap_or_default();
        let ends = [
            (&plan.decl.from.value, way.leave),
            (&plan.decl.to.value, way.enter),
        ];
        for ((name, side), count) in ends.into_iter().zip(counts) {
            if count == 1 {
                alone.entry((name, sideways(side))).or_default().push(p);
            }
        }
    }
    let mut runs: Vec<BTreeSet<usize>> = Vec::new();
    for through in alone.into_values().filter(|through| through.len() > 1) {
        let mut run: BTreeSet<usize> = through.into_iter().collect();
        runs.retain(|other| {
            let apart = other.is_disjoint(&run);
            if !apart {
                run.extend(other.iter().copied());
            }
            apart
        });
        runs.push(run);
    }
    runs
}

/// Puts straight lines that run on through a box at one height (or at one x), where the
/// sides of all their boxes allow it: each alone would take the middle of its own shorter
/// side, and the two would meet the box between them a few units apart, which reads as a
/// mistake. The height is the middle of the row: the one that most ends have at the middle
/// of what their box's outline offers, and of equals that of the shortest, so that a tall
/// box beside the row does not pull the lines off it.
fn level(sides: &mut Sides, chain: &BTreeSet<usize>, plans: &[Plan<'_>]) {
    let mut range = (i64::MIN, i64::MAX);
    // By middle: how many ends have it, and the shortest of their stretches.
    let mut middles: BTreeMap<i64, (usize, i64)> = BTreeMap::new();
    for &p in chain {
        let hugs = plans.get(p).is_some_and(|plan| plan.hugs);
        for target in [false, true] {
            let (Some((room, ..)), Some((low, high))) =
                (sides.look(p, target, hugs), sides.within(p, target))
            else {
                return;
            };
            range = (range.0.max(room.0), range.1.min(room.1));
            let entry = middles
                .entry(floor_whole(half(add(low, high))))
                .or_insert((0, i64::MAX));
            *entry = (entry.0.saturating_add(1), entry.1.min(sub(high, low)));
        }
    }
    let (low, high) = (up_whole(range.0), floor_whole(range.1));
    let row = middles
        .into_iter()
        .max_by_key(|&(_, (ends, shortest))| (ends, std::cmp::Reverse(shortest)));
    let Some((middle, _)) = row.filter(|_| low <= high) else {
        return;
    };
    let at = middle.clamp(low, high);
    for &p in chain {
        sides.set(p, false, at);
        sides.set(p, true, at);
    }
}

/// Moves the two ports of a plan to one coordinate, when both have room for it.
fn align(sides: &mut Sides, plan: usize, hugs: bool) -> bool {
    let Some(&[Some(a), Some(b)]) = sides.ends.get(plan) else {
        return false;
    };
    let (Some((ra, pa, na, sa)), Some((rb, pb, nb, sb))) =
        (sides.look(plan, false, hugs), sides.look(plan, true, hugs))
    else {
        return false;
    };
    let (low, high) = (up_whole(ra.0.max(rb.0)), floor_whole(ra.1.min(rb.1)));
    if low > high {
        return false;
    }
    let centre = |(s, e): (i64, i64)| half(add(s, e));
    // A port alone on its side goes to meet a crowded one; two alone take the middle of
    // the shorter side.
    let wanted = match (na, nb) {
        (1, 1) if sub(sb.1, sb.0) < sub(sa.1, sa.0) => centre(sb),
        (1, 1) => centre(sa),
        (1, _) => pb,
        (_, 1) => pa,
        _ => half(add(pa, pb)),
    };
    let at = floor_whole(wanted).clamp(low, high);
    for (side, i) in [a, b] {
        if let Some(port) = sides.ports.get_mut(side).and_then(|s| s.ports.get_mut(i)) {
            port.at = at;
            port.fixed = true;
        }
    }
    true
}

/// Two routes through one gap that trade heights, each entering level with where the other
/// leaves, lie along each other whichever takes the nearer track. One end of the later one is
/// moved off the line, and the two cross cleanly.
fn part_mirrored(plans: &[Plan<'_>], sides: &mut Sides) {
    let turning: Vec<(usize, &Plan<'_>, Way)> = plans
        .iter()
        .enumerate()
        .filter_map(|(p, plan)| Some((p, plan, plan.way()?)))
        .filter(|(_, _, way)| matches!(way.shape, Shape::Channel(_)) && way.leave != way.enter)
        .collect();
    for (n, &(p, plan, way)) in turning.iter().enumerate() {
        for &(q, other, otherwise) in turning.iter().skip(n.saturating_add(1)) {
            if plan.grid != other.grid
                || way.shape != otherwise.shape
                || sideways(way.leave) != sideways(otherwise.leave)
            {
                continue;
            }
            let near = add(plan.pen.width, plan.pen.radius);
            let ((low, high), (low2, high2)) = (low_high(way), low_high(otherwise));
            let level = |a: Option<i64>, b: Option<i64>| {
                a.zip(b)
                    .is_some_and(|(a, b)| sub(a, b).saturating_abs() < near)
            };
            if level(sides.at(p, high), sides.at(q, low2))
                && level(sides.at(q, high2), sides.at(p, low))
                && let Some(from) = sides.at(p, high)
            {
                let step = add(near, plan.pen.apart);
                // Whichever end of the later route has room to move.
                if !sides.shift(q, low2, from, step) {
                    sides.shift(q, high2, from, step);
                }
            }
        }
    }
}

/// A Z whose two ends are all but level would step by less than its bends can show. It is made
/// straight where a port has room for that, and a plain step where none has.
fn part_jogs(plans: &[Plan<'_>], sides: &mut Sides) {
    for (p, plan) in plans.iter().enumerate() {
        if !plan
            .way()
            .is_some_and(|w| matches!(w.shape, Shape::Channel(_)))
            || plan.returns()
        {
            continue;
        }
        let plain = add(add(plan.pen.radius, plan.pen.radius), plan.pen.width);
        let (Some(from), Some(to)) = (sides.at(p, false), sides.at(p, true)) else {
            continue;
        };
        let step = sub(from, to).saturating_abs();
        if step == 0 || step >= plain || align(sides, p, plan.hugs) {
            continue;
        }
        // Away from the other end, so that the step grows.
        let wanted = up_whole(plain);
        // With its ports' full spacing, or else with them as near as two bare lines may be: a
        // label then finds the other side of its line.
        for apart in [None, Some(plan.pen.apart)] {
            if sides.shift_within(p, true, from, wanted, apart)
                || sides.shift_within(p, false, to, wanted, apart)
            {
                break;
            }
        }
    }
}

/// The ends of a plan's route on the low (left or upper) and the high side of its gap, as
/// whether each is the target end.
fn low_high(way: Way) -> (bool, bool) {
    let low_is_source = matches!(way.leave, Side::E | Side::S);
    (!low_is_source, low_is_source)
}
