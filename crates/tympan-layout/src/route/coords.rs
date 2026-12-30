//! Concrete polyline coordinates, channel tracks, around-routing and segment geometry.
//!
//! - **Inputs:** [`Measured`] figure, current [`Arrangement`], active [`Plan`]s and a mutable
//!   routing work counter.
//! - **Outputs:** a [`Geometry`] holding each plan's polyline corners, label homes, new
//!   [`Demand`] and fixed-gap misfits, plus [`segment`] ink strips.
//! - **Preconditions:** every plan's chosen [`Way`] is selected (and waypoints steered) in
//!   [`super::plans`]; port placement and room demands are provided by [`super::room`],
//!   [`super::straighten`] and [`super::loops`].
//!
//! [`Demand`]: crate::grid::Demand

mod around;
mod channels;
mod homes;
mod lane_lines;

use tympan_kernel::Rect;
use tympan_model::figure::Side;
use tympan_model::head::HeadKind;
use tympan_model::id::Name;

use crate::block::{add, half, rect, sub};
use crate::overrides;
use crate::place::{Arrangement, Measured};
use crate::ports::{border, sideways};

use super::room::{
    align_homes, room_below_title, room_between_rows, room_for_ends, room_for_reciprocals, sides,
};
use super::straighten::settle;
use super::types::{Geometry, PLAN_STEPS, Pen, Plan, Shape, Sides, UNIT, Way, count, frame};

use around::Round;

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
    let unaligned = settle(measured, arrangement, plans, &mut sides);
    let channels::Channels {
        turns,
        mut homes,
        misfits,
    } = channels::channels(measured, arrangement, plans, &sides, &mut need);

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
    Round {
        measured,
        arrangement,
        plans,
        sides: &mut sides,
        need: &mut need,
        points: &mut points,
        homes: &mut homes,
        work,
    }
    .draw();

    homes::place_homes(measured, arrangement, plans, &points, &mut homes, &mut need);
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

/// The point of the border of the box `name` at `at` along `side`.
fn on_side(arrangement: &Arrangement, name: &Name, side: Side, at: i64) -> (i64, i64) {
    let line = border(frame(arrangement, name), side);
    if sideways(side) {
        (line, at)
    } else {
        (at, line)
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
    // A route through waypoints meets its boxes level with them, to the sub-unit.
    let (from, to) = match plan.met {
        Some((from, to)) => (from.at, to.at),
        None => (sides.at(p, false)?, sides.at(p, true)?),
    };
    let a = on_side(arrangement, &plan.decl.from.value, way.leave, from);
    let b = on_side(arrangement, &plan.decl.to.value, way.enter, to);
    let points = match (way.shape, turn) {
        (Shape::Elbow, _) if sideways(way.leave) => vec![a, (b.0, a.1), b],
        (Shape::Elbow, _) => vec![a, (a.0, b.1), b],
        (Shape::Channel(_), Some(t)) if sideways(way.leave) => vec![a, (t, a.1), (t, b.1), b],
        (Shape::Channel(_), Some(t)) => vec![a, (a.0, t), (b.0, t), b],
        (Shape::Straight | Shape::Channel(_), _) => vec![a, b],
        // Drawn once the simple routes are.
        (Shape::Lane(_) | Shape::Loop | Shape::Detour, _) => return None,
        (Shape::Via, _) => {
            let via = plan.decl.routing.via.iter().flat_map(|v| &v.value);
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
