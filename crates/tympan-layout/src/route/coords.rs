//! Concrete polyline coordinates, channel tracks, around-routing and segment geometry.
//!
//! - **Inputs:** [`Measured`] figure, current [`Arrangement`], active [`Plan`]s and a mutable
//!   routing work counter.
//! - **Outputs:** a [`Geometry`] holding each plan's polyline corners, label homes, new
//!   [`Demand`] and fixed-gap misfits, plus [`segment`] ink strips.
//! - **Preconditions:** every plan's chosen [`Way`] is selected (and waypoints steered) in
//!   [`super::plans`]; port placement and room demands are provided by [`super::room`] and
//!   [`super::loops`].

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::Rect;
use tympan_model::figure::{Lane, Side};
use tympan_model::head::HeadKind;
use tympan_model::id::Name;

use crate::block::{add, floor_whole, half, rect, sub, up_whole};
use crate::channel::{Leg, Run, tracks};
use crate::grid::Demand;
use crate::lanes;
use crate::outline;
use crate::overrides;
use crate::place::{Arrangement, Measured};
use crate::ports::{border, side_key, sideways};
use crate::search::Costs;

use super::loops::{loop_reach, loop_room, loops_apart, set_loops};
use super::room::{
    air, align_homes, gap_size, label_end, label_need, part_jogs, part_mirrored, require_gap,
    room_below_title, room_beside, room_between_rows, room_for_ends, room_for_reciprocals,
    runs_through, sides, stretches, upright,
};
use super::types::{
    Geometry, Home, PLAN_STEPS, Pen, Plan, ROUTING_LIMIT, Shape, Sides, Trunk, UNIT, Way, count,
    fixed_gap, frame,
};
use super::ways::{gap_between, has_gap_after};

/// The most corners, ends included, of a route that goes round.
const CORNERS: usize = 7;
/// A gap of a grid: by the grid's container, columns or rows, and the gap's index.
type Gap<'a> = (Option<&'a Name>, bool, usize);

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

/// A lane: the grid it is of, and which.
type LaneOf<'a> = (Option<&'a Name>, (u8, usize));

/// Draws the routes that are no simple shape: the lanes, track by track, then the self-loops and
/// the ways round, each kept off those before it.
pub(super) fn around(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    sides: &mut Sides,
    need: &mut Demand,
    points: &mut [Option<Vec<(i64, i64)>>],
    (homes, work): (&mut BTreeMap<usize, Home>, &mut u64),
) {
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
    let mut lines: BTreeMap<usize, (bool, i64)> = BTreeMap::new();
    for ((grid, _), (lane, mut members)) in groups {
        // Lines that go out of one side and back at rows nest, the shortest inside.
        let returns = |p: usize| {
            let plan = plans.get(p)?;
            let way = plan
                .way()
                .filter(|w| w.leave == w.enter && plan.at_rows())?;
            let reach = sub(sides.at(p, false)?, sides.at(p, true)?).saturating_abs();
            sideways(way.leave).then_some(reach)
        };
        if members.iter().all(|m| returns(m.plan).is_some()) {
            members.sort_by_key(|m| returns(m.plan));
        }
        // What refers to one row has the track of the furthest of them.
        let join = |p: usize| {
            let plan = plans.get(p)?;
            let trunk = plan
                .trunk
                .as_ref()
                .filter(|t| matches!(t, Trunk::Row(..)))?;
            returns(p).map(|_| trunk)
        };
        let last: BTreeMap<&Trunk, usize> = members
            .iter()
            .filter_map(|m| Some((join(m.plan)?, m.plan)))
            .collect();
        let after = |p: usize| join(p).and_then(|t| last.get(&t).copied()).unwrap_or(p);
        let all: Vec<usize> = members.iter().map(|m| m.plan).collect();
        members.retain(|m| after(m.plan) == m.plan);
        // How far the self-loops on the boxes along that edge of the grid reach out of it.
        let loops = plans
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
                                w.enter == Side::E
                                    && !has_gap_after(measured, grid, true, plan.outer.0)
                            }
                            Lane::Row(_) | Lane::Column(_) => false,
                        }
                })
            })
            .map(|plan| loop_reach(measured, plan, lanes::level(lane)))
            .max()
            .unwrap_or(0);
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

    let mut order: Vec<usize> = (0..plans.len()).collect();
    order.sort_by_key(|&p| {
        let shape = plans.get(p).and_then(Plan::way).map(|w| w.shape);
        match shape {
            Some(Shape::Lane(_)) => 0,
            Some(Shape::Loop) => 1,
            Some(
                Shape::Straight | Shape::Elbow | Shape::Channel(_) | Shape::Detour | Shape::Via,
            )
            | None => 2,
        }
    });
    for p in order {
        let Some((plan, way)) = plans.get(p).and_then(|plan| Some((plan, plan.way()?))) else {
            continue;
        };
        if !matches!(way.shape, Shape::Lane(_) | Shape::Loop | Shape::Detour) {
            continue;
        }
        let pen = plan.pen;
        let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
        let (Some(a), Some(b)) = (sides.at(p, false), sides.at(p, true)) else {
            continue;
        };
        let on = |name: &Name, side: Side, at: i64| {
            let line = border(frame(arrangement, name), side);
            if sideways(side) {
                (line, at)
            } else {
                (at, line)
            }
        };
        if way.shape == Shape::Loop {
            let reach = pen.lead();
            let mut corners = lanes::looped(
                on(from, way.leave, a),
                on(to, way.enter, b),
                way.leave,
                way.enter,
                reach,
            );
            // If a corner loop's middle label is wider than the top/bottom crown `along_box +
            // reach`, extend the sideways leg so the label sits cleanly above the outer arc.
            if way.leave != way.enter
                && let Some(t) = measured.labels.get(&plan.number)
            {
                let r = frame(arrangement, from);
                let along_box = if way.enter == Side::E {
                    sub(i64::from(r.x1), a)
                } else {
                    sub(a, i64::from(r.x0))
                };
                let need_crown = add(
                    t.width,
                    add(pen.label_gap, add(pen.label_gap, add(UNIT, UNIT))),
                );
                let reach_x = reach.max(up_whole(sub(need_crown, along_box)));
                if reach_x > reach && corners.len() == 5 {
                    let outer_x = if way.enter == Side::E {
                        add(i64::from(r.x1), reach_x)
                    } else {
                        sub(i64::from(r.x0), reach_x)
                    };
                    corners[2].0 = outer_x;
                    corners[3].0 = outer_x;
                }
            }
            loop_room(measured, plan, way, need);
            loops_apart(measured, plans, p, need);
            if let Some(slot) = points.get_mut(p) {
                *slot = long_enough(pen, way, corners);
            }
            if measured.labels.contains_key(&plan.number) {
                homes.insert(p, (1, None));
            }
            continue;
        }
        // A C at rows in a margin has nothing in its way but what the checker finds.
        if matches!(way.shape, Shape::Lane(Lane::Left | Lane::Right))
            && way.leave == way.enter
            && plan.at_rows()
            && let Some(&(_, x)) = lines.get(&p)
        {
            let (a, b) = (on(from, way.leave, a), on(to, way.enter, b));
            if let Some(slot) = points.get_mut(p) {
                *slot = long_enough(pen, way, vec![a, (x, a.1), (x, b.1), b])
                    .filter(|points| ends_apart(plan, way, points));
            }
            if measured.labels.contains_key(&plan.number) {
                homes.insert(p, (1, None));
            }
            continue;
        }
        let clear = up_whole(add(pen.radius, add(pen.width, pen.width)));
        let near = up_whole(add(pen.radius, pen.width)).max(half(pen.pitch));
        let Some(mut ground) = lanes::Around::new(measured, arrangement, from, to, clear, near)
        else {
            continue;
        };
        if plan.plain {
            ground.costs = Costs::PLAIN;
        }
        let stubs = (
            up_whole(pen.tail_leg()).max(clear),
            up_whole(pen.head_leg(2)).max(clear),
        );
        // A port under or close to a heading moves along its side until its line keeps the
        // kit's clearance from it, or at least what a label keeps from another line.
        let passing = [
            i64::from(measured.kit.spacing.clearance).max(0),
            add(pen.label_gap, UNIT),
            UNIT,
        ];
        let mut at = [a, b];
        for (i, (name, side, stub)) in [(from, way.leave, stubs.0), (to, way.enter, stubs.1)]
            .into_iter()
            .enumerate()
        {
            let asked = if i == 0 {
                &plan.decl.from_port
            } else {
                &plan.decl.to_port
            };
            let at_row = plan.rows.get(i).is_some_and(Option::is_some);
            let inset = add(pen.head_width, pen.radius);
            if let Some(at) = at.get_mut(i)
                && asked.is_none()
                && !at_row
                && let Some(moved) = ground.clear_port(
                    narrowed(measured, arrangement, name, side),
                    side,
                    *at,
                    stub,
                    (inset, &passing),
                )
            {
                *at = moved;
                sides.set(p, i == 1, moved);
            }
        }
        let drawn: Vec<((i64, i64), (i64, i64))> = points
            .iter()
            .flatten()
            .flat_map(|route| {
                route.windows(2).filter_map(|w| match w {
                    [a, b] => Some((*a, *b)),
                    _ => None,
                })
            })
            .collect();
        let via = lines.get(&p).copied();
        if matches!(way.shape, Shape::Lane(_)) && via.is_none() || *work > ROUTING_LIMIT {
            continue;
        }
        let [a, b] = at;
        ground.heads = [
            (on(from, way.leave, a), way.leave, pen.tail_length),
            (on(to, way.enter, b), way.enter, pen.head_length),
        ]
        .into_iter()
        .filter_map(|(port, side, length)| head_zone(port, side, length, pen, clear))
        .collect();
        let found = ground
            .route(
                (on(from, way.leave, a), way.leave, stubs.0),
                (on(to, way.enter, b), way.enter, stubs.1),
                via,
                &drawn,
                work,
            )
            .filter(|c| c.len() <= CORNERS)
            .and_then(|c| long_enough(pen, way, c))
            .filter(|points| ends_apart(plan, way, points));
        if let (Some(found), Some(slot)) = (found, points.get_mut(p)) {
            if let Some((level, line)) = via
                && measured.labels.contains_key(&plan.number)
            {
                let on_lane = found.windows(2).position(|w| {
                    matches!(w, [a, b] if if level {
                        a.1 == line && b.1 == line
                    } else {
                        a.0 == line && b.0 == line
                    })
                });
                homes.insert(p, (on_lane.unwrap_or(0), None));
            }
            *slot = Some(found);
        }
    }
}

/// What a head covers beside the line it ends, where that is more than a route keeps from the
/// box it ends on: a leg of the same edge that turned there would lie under it.
fn head_zone(
    (x, y): (i64, i64),
    side: Side,
    length: i64,
    pen: Pen,
    clear: i64,
) -> Option<(i64, i64, i64, i64)> {
    let across = up_whole(add(half(pen.head_width), pen.width));
    if length <= 0 || across <= clear {
        return None;
    }
    let (left, right) = (sub(x, across), add(x, across));
    let (top, bottom) = (sub(y, across), add(y, across));
    Some(match side {
        Side::N => (left, sub(y, length), right, y),
        Side::E => (x, top, add(x, length), bottom),
        Side::S => (left, y, right, add(y, length)),
        Side::W => (sub(x, length), top, x, bottom),
    })
}
/// A box as far as a side's lines may move on it: its frame, cut along that side to what its
/// outline leaves.
fn narrowed(measured: &Measured<'_>, arrangement: &Arrangement, name: &Name, side: Side) -> Rect {
    let r = frame(arrangement, name);
    let (low, high) = outline::within(measured, name, side, r);
    if sideways(side) {
        rect(i64::from(r.x0), low, i64::from(r.x1), high)
    } else {
        rect(low, i64::from(r.y0), high, i64::from(r.y1))
    }
}
/// The routes this arrangement gives the chosen ways.
pub(super) fn geometry(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    work: &mut u64,
) -> Geometry {
    let routed = plans.iter().filter(|plan| plan.way().is_some()).count();
    *work = work.saturating_add(count(routed).saturating_mul(PLAN_STEPS));
    let (mut sides, mut need) = sides(measured, arrangement, plans);
    let mut unaligned = BTreeSet::new();
    let mut paired_aligned = BTreeSet::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(rec) = plan.reciprocal.filter(|r| r.first) else {
            continue;
        };
        let q = rec.partner;
        let (Some(wp), Some(wq)) = (plan.way(), plans.get(q).and_then(Plan::way)) else {
            continue;
        };
        if wp.leave != wq.enter || wp.enter != wq.leave || wp.shape != wq.shape {
            continue;
        }
        let pitch = plan
            .pen
            .pitch
            .max(plans.get(q).map_or(0, |other| other.pen.pitch));
        match wp.shape {
            Shape::Straight => {
                if sides.align_reciprocal_straight(p, q, pitch, plan.hugs) {
                    paired_aligned.insert(p);
                    paired_aligned.insert(q);
                }
            }
            Shape::Elbow => {
                sides.align_reciprocal_elbow(p, q, pitch);
                paired_aligned.insert(p);
                paired_aligned.insert(q);
            }
            Shape::Channel(_) | Shape::Lane(_) | Shape::Loop | Shape::Detour | Shape::Via => {}
        }
    }
    for run in runs_through(plans, &sides) {
        sides.level(&run, plans);
    }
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
            if fork_off || !sides.align(p, plan.hugs) {
                unaligned.insert(p);
            }
        }
    }
    sides.respread_all();
    for (p, plan) in plans.iter().enumerate() {
        sides.nudge_elbow(measured, arrangement, plan, p);
    }

    part_mirrored(plans, &mut sides);
    part_jogs(plans, &mut sides);
    set_loops(measured, arrangement, plans, &mut sides);

    let mut too_narrow = Vec::new();
    // The plans that turn in each gap, and where each would turn.
    let mut channels: BTreeMap<Gap, Vec<(usize, Run)>> = BTreeMap::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way() else { continue };
        let simple = matches!(
            way.shape,
            Shape::Straight | Shape::Elbow | Shape::Channel(_)
        );
        for (columns, gap) in plan.boundaries().filter(|_| simple && !plan.returns()) {
            require_gap(&mut need, plan.grid, columns, gap, plan.pen.lead());
            let (start, end) = gap_size(arrangement, plan.grid, columns, gap);
            let size = sub(end, start);
            let least = up_whole(plan.pen.head_leg(1));
            if way.shape == Shape::Straight
                && sideways(way.leave) == columns
                && size < least
                && fixed_gap(measured, plan.grid, columns, gap).is_some()
            {
                too_narrow.push((plan.grid.cloned(), columns, gap, size, least));
            }
        }
        if let Shape::Channel(gap) = way.shape
            && let (Some(from), Some(to)) = (sides.at(p, false), sides.at(p, true))
            && from != to
        {
            let high = |side: Side| matches!(side, Side::W | Side::N);
            let legs = vec![
                Leg {
                    at: from,
                    high: high(way.leave),
                },
                Leg {
                    at: to,
                    high: high(way.enter),
                },
            ];
            channels
                .entry((plan.grid, sideways(way.leave), gap))
                .or_default()
                .push((p, Run { legs }));
        }
    }
    let mut turns: BTreeMap<usize, i64> = BTreeMap::new();
    let mut homes = BTreeMap::new();
    let mut misfits = too_narrow;
    for ((grid, columns, gap), routes) in channels {
        let pens = || {
            routes
                .iter()
                .filter_map(|(p, _)| plans.get(*p))
                .map(|p| p.pen)
        };
        let pitch = pens().map(|p| p.pitch).max().unwrap_or(0);
        let lead = pens().map(Pen::lead).max().unwrap_or(0);
        let near = pens().map(|p| add(p.width, p.radius)).max().unwrap_or(0);
        let least = pens()
            .map(|p| add(p.head_leg(2), p.tail_leg()))
            .max()
            .unwrap_or(0);
        // What refers to one row turns on one line, and is one run.
        let mut runs: Vec<Run> = Vec::new();
        let mut group = Vec::with_capacity(routes.len());
        let mut together: BTreeMap<(&Trunk, u8), usize> = BTreeMap::new();
        for (p, run) in &routes {
            let plan = plans.get(*p);
            let join = plan.and_then(|plan| match &plan.trunk {
                Some(trunk @ Trunk::Row(..)) => Some((trunk, side_key(plan.way()?.enter))),
                _ => None,
            });
            let known = join.and_then(|join| together.get(&join).copied());
            if let Some(joined) = known.and_then(|i| runs.get_mut(i)) {
                joined.legs.extend(&run.legs);
            } else {
                if let Some(join) = join {
                    together.insert(join, runs.len());
                }
                runs.push(run.clone());
            }
            group.push(known.unwrap_or(runs.len().saturating_sub(1)));
        }
        let at_rows = routes
            .iter()
            .any(|(p, _)| plans.get(*p).is_some_and(Plan::at_rows));
        let (track, count) = tracks(&runs, near, at_rows);
        let span = pitch.saturating_mul(i64::try_from(count.saturating_sub(1)).unwrap_or(0));
        let (start, end) = gap_size(arrangement, grid, columns, gap);

        // The room on each side of the tracks: a route's own, or more for a label there.
        let mut leads = (lead, lead);
        let mut ends = Vec::new();
        // Lines that go straight through the gap carry their labels beside the turns, so they
        // need the same room as those that turn.
        let through = plans.iter().enumerate().filter_map(|(p, plan)| {
            let way = plan.way()?;
            let here = way.shape == Shape::Straight
                && plan.grid == grid
                && sideways(way.leave) == columns
                && gap_between(plan, columns) == Some(gap);
            here.then_some((p, None))
        });
        let reach = |run: &Run| match run.legs.as_slice() {
            [a, b] => sub(a.at, b.at).saturating_abs(),
            _ => 0,
        };
        let turning = routes.iter().map(|(p, run)| (*p, Some(reach(run))));
        for (p, run) in turning.chain(through) {
            let Some((plan, way)) = plans.get(p).and_then(|plan| Some((plan, plan.way()?))) else {
                continue;
            };
            let Some(text) = measured.labels.get(&plan.number) else {
                continue;
            };
            let count = sides.counts.get(p).copied().unwrap_or_default();
            // A straight line has its label at the end a Z would.
            // A branch of a fork (automatic or named trunk) is labelled on its drop, where it is
            // by itself.
            let named_fork = matches!(plan.trunk, Some(Trunk::Named(_)))
                && plans
                    .iter()
                    .filter(|other| {
                        other.trunk == plan.trunk && other.decl.from.value == plan.decl.from.value
                    })
                    .count()
                    > 1;
            let branch = matches!(plan.trunk, Some(Trunk::Fork(..))) || named_fork;
            let target = branch || label_end(way, count).unwrap_or(count[0] > count[1]);
            let pen = plan.pen;
            // The source is on the low side when the route leaves east or south.
            let side = if target { way.enter } else { way.leave };
            let low = matches!(side, Side::E | Side::S);
            let level_middle = !columns
                && !branch
                && run.is_some_and(|reach| reach >= label_need(pen, text, true, false));
            if level_middle {
                let above = add(add(pen.label_gap, pen.label_gap), pen.width);
                leads.0 = leads.0.max(add(text.height(), above));
                homes.insert(p, (1, None));
                continue;
            }
            let (name, side) = if target {
                (&plan.decl.to.value, way.enter)
            } else {
                (&plan.decl.from.value, way.leave)
            };
            let port = border(frame(arrangement, name), side);
            let edge = if low { start } else { end };
            // A label stands wholly inside a container or wholly outside it, so for a box
            // inside one only the gap itself counts.
            let nested = measured.figure.parent_of(name) != plan.grid;
            let outside = if nested {
                0
            } else {
                sub(port, edge).saturating_abs()
            };
            let air = if columns { 0 } else { air(measured, plan, gap) };
            // A branch that turns into a level drop has its label clear of that bend as well,
            // so that the labels of a fork all find room above their lines.
            let bend = if branch && columns { pen.radius } else { 0 };
            let taken = add(add(label_need(pen, text, columns, target), air), bend);
            let need = sub(taken, outside);
            if low {
                leads.0 = leads.0.max(up_whole(need));
            } else {
                leads.1 = leads.1.max(up_whole(need));
            }
            let from = if nested { edge } else { port };
            let leg = if target && run.is_some() { 2 } else { 0 };
            ends.push((p, leg, low, from));
        }
        require_gap(
            &mut need,
            grid,
            columns,
            gap,
            add(add(leads.0, leads.1), span),
        );
        let size = sub(end, start);
        if size < add(least, span) && fixed_gap(measured, grid, columns, gap).is_some() {
            misfits.push((grid.cloned(), columns, gap, size, add(least, span)));
        }
        let spare = sub(size, add(add(leads.0, leads.1), span));
        let first = if spare >= 0 {
            add(add(start, leads.0), half(spare))
        } else {
            add(start, half(sub(size, span)))
        };
        for (p, leg, low, port) in ends {
            let home = if low {
                (port, add(start, leads.0))
            } else {
                (sub(end, leads.1), port)
            };
            homes.insert(p, (leg, Some(home)));
        }
        // Edges of one trunk that share an end turn on one line.
        let mut trunks: BTreeMap<(&Trunk, &Name, bool), i64> = BTreeMap::new();
        for ((p, _), run) in routes.iter().zip(group) {
            let t = track.get(run).copied().unwrap_or(0);
            let t = i64::try_from(t).unwrap_or(0);
            let mut turn = floor_whole(add(first, pitch.saturating_mul(t)));
            if let Some(plan) = plans.get(*p)
                && let Some(trunk) = &plan.trunk
            {
                let keys = [
                    (trunk, &plan.decl.from.value, false),
                    (trunk, &plan.decl.to.value, true),
                ];
                if let Some(&known) = keys.iter().find_map(|k| trunks.get(k)) {
                    turn = known;
                }
                for key in keys {
                    trunks.entry(key).or_insert(turn);
                }
            }
            turns.insert(*p, turn);
        }
    }

    let mut points = plans
        .iter()
        .enumerate()
        .map(|(p, plan)| {
            if unaligned.contains(&p) {
                return None;
            }
            route(arrangement, plan, &sides, p, turns.get(&p).copied())
        })
        .collect::<Vec<_>>();
    around(
        measured,
        arrangement,
        plans,
        &mut sides,
        &mut need,
        &mut points,
        (&mut homes, work),
    );

    // Labels of the other routes: each on one leg, and a gap it crosses grows to hold it.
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
        let level_leg = corners
            .windows(2)
            .position(|w| matches!(w, [a, b] if a.1 == b.1));
        let leg = match way.shape {
            Shape::Elbow => level_leg.unwrap_or(0),
            Shape::Loop => 1,
            Shape::Detour => longest_level(corners),
            Shape::Straight | Shape::Channel(_) | Shape::Lane(_) => 0,
            Shape::Via => longest_level(corners),
        };
        homes.insert(p, (leg, None));
        let Some(&[a, b]) = corners.windows(2).nth(leg) else {
            continue;
        };
        if way.shape == Shape::Via {
            continue;
        }
        let level = a.1 == b.1;
        if !level {
            let others = upright(measured, plans, &points, p);
            room_beside(
                measured,
                arrangement,
                plan,
                (a, b),
                (text, &others),
                &mut need,
            );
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
                &mut need,
                plan.grid,
                level,
                gap,
                up_whole(add(sub(end, start), short)),
            );
        }
    }
    align_homes(measured, plans, &points, &mut homes);
    room_between_rows(measured, arrangement, plans, &points, &mut need);
    room_for_reciprocals(measured, arrangement, plans, &points, &homes, &mut need);
    room_for_ends(measured, arrangement, plans, &points, &mut need);
    room_below_title(measured, arrangement, plans, &points, &mut need);
    Geometry {
        points,
        homes,
        need,
        misfits,
    }
}

/// How far `to` lies from `from` in the direction out of a side.
fn outward(side: Side, from: (i64, i64), to: (i64, i64)) -> i64 {
    match side {
        Side::N => sub(from.1, to.1),
        Side::E => sub(to.0, from.0),
        Side::S => sub(to.1, from.1),
        Side::W => sub(from.0, to.0),
    }
}

/// The corners of one route, or `None` when a leg would be too short or run backwards.
pub(super) fn route(
    arrangement: &Arrangement,
    plan: &Plan<'_>,
    sides: &Sides,
    p: usize,
    turn: Option<i64>,
) -> Option<Vec<(i64, i64)>> {
    let way = plan.way()?;
    let on = |name: &Name, side: Side, at: i64| {
        let line = border(frame(arrangement, name), side);
        if sideways(side) {
            (line, at)
        } else {
            (at, line)
        }
    };
    // A route through waypoints meets its boxes level with them, to the sub-unit.
    let (from, to) = match plan.met {
        Some((from, to)) => (from.at, to.at),
        None => (sides.at(p, false)?, sides.at(p, true)?),
    };
    let a = on(&plan.decl.from.value, way.leave, from);
    let b = on(&plan.decl.to.value, way.enter, to);
    let points = match (way.shape, turn) {
        (Shape::Elbow, _) if sideways(way.leave) => vec![a, (b.0, a.1), b],
        (Shape::Elbow, _) => vec![a, (a.0, b.1), b],
        (Shape::Channel(_), Some(t)) if sideways(way.leave) => vec![a, (t, a.1), (t, b.1), b],
        (Shape::Channel(_), Some(t)) => vec![a, (a.0, t), (b.0, t), b],
        (Shape::Straight | Shape::Channel(_), _) => vec![a, b],
        // Drawn once the simple routes are.
        (Shape::Lane(_) | Shape::Loop | Shape::Detour, _) => return None,
        (Shape::Via, _) => {
            let via = plan.decl.via.iter().flat_map(|v| &v.value);
            let through = via.map(|p| (i64::from(p.x), i64::from(p.y)));
            let all: Vec<_> = std::iter::once(a)
                .chain(through)
                .chain(std::iter::once(b))
                .collect();
            return Some(overrides::corners(&all));
        }
    };
    long_enough(plan.pen, way, points).filter(|points| ends_apart(plan, way, points))
}

/// Whether the two ends of a line that comes back to the side it left keep clear of one another,
/// each with its head. Rows are close, and the checker does not hold a line against itself.
fn ends_apart(plan: &Plan<'_>, way: Way, points: &[(i64, i64)]) -> bool {
    let (Some(a), Some(b)) = (points.first(), points.last()) else {
        return false;
    };
    let across = |head: Option<HeadKind>| {
        let width = if head.is_some() { plan.pen.size.1 } else { 0 };
        half(width.max(plan.pen.width))
    };
    let need = add(add(across(plan.pen.head), across(plan.pen.tail)), UNIT);
    way.leave != way.enter
        || !plan.at_rows()
        || !sideways(way.leave)
        || sub(a.1, b.1).saturating_abs() >= need
}

/// The corners, if every leg is long enough for what it carries.
pub(super) fn long_enough(pen: Pen, way: Way, points: Vec<(i64, i64)>) -> Option<Vec<(i64, i64)>> {
    let (a, b) = (*points.first()?, *points.last()?);
    let legs = points.len().saturating_sub(1);
    let second = *points.get(1)?;
    let before_last = *points.get(legs.checked_sub(1)?)?;
    let both = if legs == 1 { pen.tail_length } else { 0 };
    let arrives = outward(way.enter, b, before_last) >= add(pen.head_leg(legs), both);
    let leaves = legs == 1 || outward(way.leave, a, second) >= pen.tail_leg();
    let straight = legs > 1 || a.0 == b.0 || a.1 == b.1;
    let middle = points
        .windows(2)
        .skip(1)
        .take(legs.saturating_sub(2))
        .all(|w| {
            let [p, q] = w else { return true };
            sub(p.0, q.0)
                .saturating_abs()
                .max(sub(p.1, q.1).saturating_abs())
                >= pen.width
        });
    (arrives && leaves && straight && middle).then_some(points)
}

/// The strip one leg paints: the centre line widened by the stroke, and half a stroke past the
/// point where it turns.
pub(super) fn segment(from: (i64, i64), to: (i64, i64), width: i64, turns: (bool, bool)) -> Rect {
    let (low, high) = (half(width), sub(width, half(width)));
    let along = |a: i64, b: i64, turns: (bool, bool)| {
        let ((start, first), (end, second)) = if a <= b {
            ((a, turns.0), (b, turns.1))
        } else {
            ((b, turns.1), (a, turns.0))
        };
        (
            if first { sub(start, low) } else { start },
            if second { add(end, high) } else { end },
        )
    };
    if from.1 == to.1 {
        let (x0, x1) = along(from.0, to.0, turns);
        rect(x0, sub(from.1, low), x1, add(from.1, high))
    } else {
        let (y0, y1) = along(from.1, to.1, turns);
        rect(sub(from.0, low), y0, add(from.0, high), y1)
    }
}
