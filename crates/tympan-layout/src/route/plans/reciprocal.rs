//! Paired reciprocals: `a -> b` and `b -> a`, routed side by side.

use std::collections::BTreeSet;

use tympan_model::figure::{Lane, Side};
use tympan_model::id::Name;

use crate::outline;
use crate::place::Measured;
use crate::ports::{opposite, sideways};
use crate::route::types::{Plan, Reciprocal, Shape, Way};
use crate::route::ways::{facing, near_lane};

use super::{common, is_bare_reciprocal_candidate};

/// Edge numbers that belong to a paired reciprocal whose facing sides accept two ports.
pub(in crate::route) fn paired_reciprocal_edges(measured: &Measured<'_>) -> BTreeSet<usize> {
    let edges = &measured.figure.edges;
    let mut used = BTreeSet::new();
    let mut paired = BTreeSet::new();
    for (i, a) in edges.iter().enumerate() {
        if used.contains(&i) || !is_bare_reciprocal_candidate(a) {
            continue;
        }
        let Some((j, _)) = edges
            .iter()
            .enumerate()
            .skip(i.saturating_add(1))
            .find(|(j, b)| {
                !used.contains(j)
                    && is_bare_reciprocal_candidate(b)
                    && b.from.value == a.to.value
                    && b.to.value == a.from.value
            })
        else {
            continue;
        };
        used.insert(i);
        used.insert(j);
        if let Some((_, area_a, area_b)) = common(measured, a)
            && !takes_one_point(
                measured,
                facing(area_a, area_b),
                (&a.from.value, &a.to.value),
            )
        {
            paired.insert(i);
            paired.insert(j);
        }
    }
    paired
}

/// Whether the two boxes face each other on one side each, and one of those takes one line
/// only.
fn takes_one_point(
    measured: &Measured<'_>,
    facing_pair: (Option<Side>, Option<Side>),
    (from, to): (&Name, &Name),
) -> bool {
    match facing_pair {
        (Some(side), None) | (None, Some(side)) => {
            outline::single(measured, from, side) || outline::single(measured, to, opposite(side))
        }
        _ => false,
    }
}

/// The plan indexes of the bare reciprocal pairs, each with the earlier first.
fn pairs(plans: &[Plan<'_>]) -> Vec<(usize, usize)> {
    let mut matched = BTreeSet::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for p in 0..plans.len() {
        if matched.contains(&p) {
            continue;
        }
        let Some(plan_p) = plans.get(p) else { continue };
        if !is_bare_reciprocal_candidate(plan_p.decl) || plan_p.trunk.is_some() {
            continue;
        }
        let found = plans
            .iter()
            .enumerate()
            .skip(p.saturating_add(1))
            .find(|(q, plan_q)| {
                !matched.contains(q)
                    && is_bare_reciprocal_candidate(plan_q.decl)
                    && plan_q.trunk.is_none()
                    && plan_q.decl.from.value == plan_p.decl.to.value
                    && plan_q.decl.to.value == plan_p.decl.from.value
            })
            .map(|(q, _)| q);
        if let Some(q) = found {
            matched.insert(p);
            matched.insert(q);
            pairs.push((p, q));
        }
    }
    pairs
}

/// Identifies bare reciprocal edge pairs (`a -> b` and `b -> a`) before greedy way selection.
/// Where both facing sides accept two ports, marks the pair as linked and synchronizes their
/// candidate ways onto the same corridor; where either facing side takes one point only, gives
/// the second edge the nearest flat-side 2-bend route first so it never fights for the point.
pub(super) fn pair_reciprocals(measured: &Measured<'_>, plans: &mut [Plan<'_>]) {
    for (pair_id, (p, q)) in pairs(plans).into_iter().enumerate() {
        let Some(plan_p) = plans.get(p).filter(|_| plans.get(q).is_some()) else {
            continue;
        };
        let (from, to) = (&plan_p.decl.from.value, &plan_p.decl.to.value);
        let (a, b) = plan_p.outer;
        let facing_pair = facing(a, b);
        if takes_one_point(measured, facing_pair, (from, to)) {
            // Single-point facing side: `p` takes the point, `q` leaves by the nearest flat side
            // with at most two bends, preferring the flat side matching `q`'s direction.
            let ((Some(side), None) | (None, Some(side))) = facing_pair else {
                continue;
            };
            let single_box = if outline::single(measured, from, side) {
                from
            } else {
                to
            };
            give_flat_side(measured, plans, (p, q), side, single_box);
        } else {
            // Both facing sides accept two ports: synchronize `q`'s ways to mirror `p`'s ways.
            link(measured, plans, (p, q), pair_id);
        }
    }
}

/// How the lines other than a pair's own that are on side `s` of a box mix with one that goes
/// out of it (`out`) or into it: lower is better.
fn mixing(
    plans: &[Plan<'_>],
    (p, q): (usize, usize),
    (single_box, out): (&Name, bool),
    s: Side,
) -> i32 {
    let mut same = 0_i32;
    let mut other = 0_i32;
    for (idx, plan) in plans.iter().enumerate() {
        if idx == p || idx == q {
            continue;
        }
        if let Some(w) = plan.ways.first() {
            if &plan.decl.from.value == single_box && w.leave == s {
                if out {
                    same = same.saturating_add(1);
                } else {
                    other = other.saturating_add(1);
                }
            }
            if &plan.decl.to.value == single_box && w.enter == s {
                if !out {
                    same = same.saturating_add(1);
                } else {
                    other = other.saturating_add(1);
                }
            }
        }
    }
    // Lower score is tried first: avoid mixing with opposite direction, prefer same.
    other.saturating_mul(10).saturating_sub(same)
}

/// Puts the ways by the flat sides beside the facing `side` before the other ways of `q`, and
/// takes away its straight line to the point that `p` has.
fn give_flat_side(
    measured: &Measured<'_>,
    plans: &mut [Plan<'_>],
    (p, q): (usize, usize),
    side: Side,
    single_box: &Name,
) {
    let Some(plan_q) = plans.get(q) else {
        return;
    };
    let q_grid = plan_q.grid;
    let (qa, qb) = plan_q.outer;
    let (q_from, q_to) = (&plan_q.decl.from.value, &plan_q.decl.to.value);
    let q_is_out = single_box == q_from;
    let perp: [(Side, Lane); 2] = if sideways(side) {
        [(Side::N, Lane::Above), (Side::S, Lane::Below)]
    } else {
        [(Side::W, Lane::Left), (Side::E, Lane::Right)]
    };
    // Score each perpendicular flat side: prefer the side whose other edges on
    // `single_box` already share `q`'s direction (so we avoid mixed directions).
    let mut scored: Vec<(i32, Side, Lane)> = perp
        .into_iter()
        .filter(|&(s, _)| outline::open(measured, q_from, s) && outline::open(measured, q_to, s))
        .map(|(s, lane)| {
            let score = mixing(plans, (p, q), (single_box, q_is_out), s);
            (score, s, lane)
        })
        .collect();
    scored.sort_by_key(|&(score, _, _)| score);
    let mut preferred = Vec::new();
    for (_, s, lane) in scored {
        let target_lane = near_lane(measured, q_grid, [qa, qb], lane).unwrap_or(lane);
        let shape = match target_lane {
            Lane::Row(n) | Lane::Column(n) => Shape::Channel(n.get().saturating_sub(1)),
            Lane::Above | Lane::Below | Lane::Left | Lane::Right => Shape::Lane(target_lane),
        };
        preferred.push(Way {
            shape,
            leave: s,
            enter: s,
        });
        preferred.push(Way {
            shape: Shape::Detour,
            leave: s,
            enter: s,
        });
    }
    if let Some(plan_q) = plans.get_mut(q) {
        plan_q
            .ways
            .retain(|w| !(w.shape == Shape::Straight && w.leave == opposite(side)));
        preferred.extend(plan_q.ways.iter().copied());
        plan_q.ways = preferred;
    }
}

/// Gives both plans of a pair the same ways, each the other's reversed, and marks them linked.
fn link(measured: &Measured<'_>, plans: &mut [Plan<'_>], (p, q): (usize, usize), pair: usize) {
    let Some(plan_p) = plans.get(p) else {
        return;
    };
    let (from, to) = (&plan_p.decl.from.value, &plan_p.decl.to.value);
    let p_ways: Vec<Way> = plan_p
        .ways
        .iter()
        .copied()
        .filter(|w| outline::open(measured, to, w.enter) && outline::open(measured, from, w.leave))
        .collect();
    let q_ways: Vec<Way> = p_ways
        .iter()
        .map(|w| Way {
            shape: w.shape,
            leave: w.enter,
            enter: w.leave,
        })
        .collect();
    if p_ways.is_empty() || q_ways.is_empty() {
        return;
    }
    if let Some(plan_p) = plans.get_mut(p) {
        plan_p.ways = p_ways;
        plan_p.reciprocal = Some(Reciprocal {
            partner: q,
            pair,
            first: true,
        });
    }
    if let Some(plan_q) = plans.get_mut(q) {
        plan_q.ways = q_ways;
        plan_q.reciprocal = Some(Reciprocal {
            partner: p,
            pair,
            first: false,
        });
    }
}
