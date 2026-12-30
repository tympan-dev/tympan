//! Which ends are on which side of every box, and the ports each side gives them.

use std::collections::BTreeMap;

use tympan_kernel::Rect;
use tympan_model::figure::Side;
use tympan_model::id::Name;

use crate::block::add;
use crate::grid::Demand;
use crate::lanes;
use crate::place::{Arrangement, Measured};
use crate::ports::{Bearing, side_key, sideways};
use crate::route::types::{Plan, Shape, Sides, Way, frame};

use super::side::BoxSide;

/// One end of one plan's route on a side.
#[derive(Clone, Copy)]
pub(super) struct End {
    pub(super) bearing: Bearing,
    pub(super) plan: usize,
    pub(super) target: bool,
}

/// The ends on each side of each box that has any, by box and side.
type Groups<'a> = BTreeMap<(&'a Name, u8), (Side, Vec<End>)>;

fn group_ends<'a>(arrangement: &Arrangement, plans: &[Plan<'a>]) -> Groups<'a> {
    let mut groups = Groups::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way() else { continue };
        let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
        for (target, here, there, side) in
            [(false, from, to, way.leave), (true, to, from, way.enter)]
        {
            let (here_at, there_at) = (frame(arrangement, here), frame(arrangement, there));
            let group = groups
                .entry((here, side_key(side)))
                .or_insert_with(|| (side, Vec::new()));
            group.1.push(End {
                bearing: bearing(plans, p, way, (here_at, there_at), (side, target)),
                plan: p,
                target,
            });
        }
    }
    groups
}

/// The way an end of plan `p` heads from its side, which orders it among the others there.
fn bearing(
    plans: &[Plan<'_>],
    p: usize,
    way: Way,
    (here, there): (Rect, Rect),
    (side, target): (Side, bool),
) -> Bearing {
    let toward = Bearing::new(here, side, there);
    match way.shape {
        Shape::Lane(_) => toward.around(past(here, there, side), lane_rank(plans, p)),
        // Each end at the corner the loop is on, or paired together for a same-side U-loop.
        Shape::Loop if way.leave == way.enter => toward.loop_pair(target),
        Shape::Loop => toward.cornered(match (sideways(side), way.leave, way.enter) {
            (false, _, enter) => enter == Side::E,
            (true, leave, _) => leave == Side::S,
        }),
        Shape::Straight | Shape::Elbow | Shape::Channel(_) | Shape::Detour | Shape::Via => toward,
    }
}

/// For each plan, how many ends its two sides have.
fn port_counts(groups: &Groups<'_>, plans: usize) -> Vec<[usize; 2]> {
    let mut counts = vec![[0_usize; 2]; plans];
    for (_, ends) in groups.values() {
        for end in ends {
            if let Some(count) = counts
                .get_mut(end.plan)
                .and_then(|c| c.get_mut(usize::from(end.target)))
            {
                *count = ends.len();
            }
        }
    }
    counts
}

pub(in crate::route) fn sides(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
) -> (Sides, Demand) {
    let groups = group_ends(arrangement, plans);
    let mut demand = Demand::default();
    let mut made = Sides {
        counts: port_counts(&groups, plans.len()),
        ports: Vec::new(),
        ends: vec![[None, None]; plans.len()],
    };
    for ((name, _), (side, ends)) in groups {
        let here = BoxSide {
            measured,
            arrangement,
            plans,
            name,
            side,
        };
        let laid = here.lay_out(ends, &made.counts, &mut demand);
        for (&i, end) in laid.at.iter().zip(&laid.ends) {
            if let Some(slot) = made
                .ends
                .get_mut(end.plan)
                .and_then(|e| e.get_mut(usize::from(end.target)))
            {
                *slot = Some((made.ports.len(), i));
            }
        }
        made.ports.push(laid.ports);
    }
    (made, demand)
}

/// Whether the other box is further along a side than this one: to the right of it along a top
/// or bottom, below it along a left or right.
fn past(here: Rect, there: Rect, side: Side) -> bool {
    let middle = |r: Rect| {
        if sideways(side) {
            add(i64::from(r.y0), i64::from(r.y1))
        } else {
            add(i64::from(r.x0), i64::from(r.x1))
        }
    };
    middle(there) > middle(here)
}

/// Which track of its lane a plan takes, counted from 0.
fn lane_rank(plans: &[Plan<'_>], p: usize) -> usize {
    let of = |plan: &Plan<'_>| match plan.way()?.shape {
        Shape::Lane(lane) => Some((plan.grid.cloned(), lanes::key(lane))),
        Shape::Straight
        | Shape::Elbow
        | Shape::Channel(_)
        | Shape::Loop
        | Shape::Detour
        | Shape::Via => None,
    };
    let Some(mine) = plans.get(p).and_then(of) else {
        return 0;
    };
    plans
        .iter()
        .take(p)
        .filter(|other| of(other) == Some(mine.clone()))
        .count()
}
