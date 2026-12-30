//! Which line of its lane every route that goes round through one takes.

use std::collections::BTreeMap;

use tympan_model::figure::{Lane, Side};
use tympan_model::id::Name;

use crate::block::sub;
use crate::grid::Demand;
use crate::lanes;
use crate::place::{Arrangement, Measured};
use crate::ports::sideways;
use crate::route::loops::loop_reach;
use crate::route::types::{Plan, Shape, Sides, Trunk};
use crate::route::ways::has_gap_after;

/// A lane: the grid it is of, and which.
type LaneOf<'a> = (Option<&'a Name>, (u8, usize));

/// The plans of each lane, and what each needs of it.
fn members<'a>(
    measured: &Measured<'_>,
    plans: &[Plan<'a>],
) -> BTreeMap<LaneOf<'a>, (Lane, Vec<lanes::Member>)> {
    let mut groups: BTreeMap<LaneOf, (Lane, Vec<lanes::Member>)> = BTreeMap::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(Shape::Lane(lane)) = plan.way().map(|w| w.shape) else {
            continue;
        };
        let pen = plan.pen;
        let label = measured.labels.get(&plan.number).map_or(0, |t| {
            if lanes::level(lane) {
                t.height()
            } else {
                t.width
            }
        });
        groups
            .entry((plan.grid, lanes::key(lane)))
            .or_insert_with(|| (lane, Vec::new()))
            .1
            .push(lanes::Member {
                plan: p,
                label,
                lead: pen.lead(),
                pitch: pen.pitch,
                stroke: pen.width,
                gap: pen.label_gap,
            });
    }
    groups
}

/// How far a line that goes out of one side and back at rows reaches along that side.
fn returns(plans: &[Plan<'_>], sides: &Sides, p: usize) -> Option<i64> {
    let plan = plans.get(p)?;
    let way = plan
        .way()
        .filter(|w| w.leave == w.enter && plan.at_rows())?;
    let reach = sub(sides.at(p, false)?, sides.at(p, true)?).saturating_abs();
    sideways(way.leave).then_some(reach)
}

/// How far the self-loops on the boxes along that edge of the grid reach out of it.
fn loops_beyond(
    measured: &Measured<'_>,
    plans: &[Plan<'_>],
    grid: Option<&Name>,
    lane: Lane,
) -> i64 {
    plans
        .iter()
        .filter(|plan| plan.grid == grid)
        .filter(|plan| {
            plan.way().is_some_and(|w| {
                w.shape == Shape::Loop
                    && match lane {
                        Lane::Above => w.leave == Side::N && plan.outer.0.row == 0,
                        Lane::Below => {
                            w.leave == Side::S
                                && !has_gap_after(measured, grid, false, plan.outer.0)
                        }
                        Lane::Left => w.enter == Side::W && plan.outer.0.column == 0,
                        Lane::Right => {
                            w.enter == Side::E && !has_gap_after(measured, grid, true, plan.outer.0)
                        }
                        Lane::Row(_) | Lane::Column(_) => false,
                    }
            })
        })
        .map(|plan| loop_reach(measured, plan, lanes::level(lane)))
        .max()
        .unwrap_or(0)
}

/// For each plan that takes a lane: whether its line there is level, and where it is.
pub(super) fn lane_lines(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    sides: &Sides,
    need: &mut Demand,
) -> BTreeMap<usize, (bool, i64)> {
    let mut lines: BTreeMap<usize, (bool, i64)> = BTreeMap::new();
    for ((grid, _), (lane, mut members)) in members(measured, plans) {
        // Lines that go out of one side and back at rows nest, the shortest inside.
        if members
            .iter()
            .all(|m| returns(plans, sides, m.plan).is_some())
        {
            members.sort_by_key(|m| returns(plans, sides, m.plan));
        }
        // What refers to one row has the track of the furthest of them.
        let join = |p: usize| {
            let plan = plans.get(p)?;
            let trunk = plan
                .trunk
                .as_ref()
                .filter(|t| matches!(t, Trunk::Row(..)))?;
            returns(plans, sides, p).map(|_| trunk)
        };
        let last: BTreeMap<&Trunk, usize> = members
            .iter()
            .filter_map(|m| Some((join(m.plan)?, m.plan)))
            .collect();
        let after = |p: usize| join(p).and_then(|t| last.get(&t).copied()).unwrap_or(p);
        let all: Vec<usize> = members.iter().map(|m| m.plan).collect();
        members.retain(|m| after(m.plan) == m.plan);
        let loops = loops_beyond(measured, plans, grid, lane);
        let tracks: BTreeMap<usize, i64> =
            lanes::tracks(arrangement, need, grid, lane, (&members, loops))
                .into_iter()
                .collect();
        for p in all {
            if let Some(&at) = tracks.get(&after(p)) {
                lines.insert(p, (lanes::level(lane), at));
            }
        }
    }
    lines
}
