//! The routes that are no simple shape: self-loops, C's at rows, and the ways round what
//! stands between, through a lane or through any gap.

use std::collections::BTreeMap;

use tympan_kernel::Rect;
use tympan_model::figure::{Lane, Side};
use tympan_model::id::Name;

use crate::block::{add, half, rect, sub, up_whole};
use crate::grid::Demand;
use crate::lanes;
use crate::outline;
use crate::place::{Arrangement, Measured};
use crate::ports::sideways;
use crate::route::loops::{loop_room, loops_apart};
use crate::route::types::{Home, Pen, Plan, ROUTING_LIMIT, Shape, Sides, UNIT, Way, frame};
use crate::search::Costs;

use super::lane_lines::lane_lines;
use super::{ends_apart, long_enough, on_side};

/// The most corners, ends included, of a route that goes round.
const CORNERS: usize = 7;

/// What the routes that go round are drawn in, and into.
pub(super) struct Round<'a, 'm, 'p> {
    pub(super) measured: &'a Measured<'m>,
    pub(super) arrangement: &'a Arrangement,
    pub(super) plans: &'a [Plan<'p>],
    pub(super) sides: &'a mut Sides,
    pub(super) need: &'a mut Demand,
    pub(super) points: &'a mut [Option<Vec<(i64, i64)>>],
    pub(super) homes: &'a mut BTreeMap<usize, Home>,
    pub(super) work: &'a mut u64,
}

/// Lanes are drawn first, then self-loops, then the ways round.
fn turn_of(plans: &[Plan<'_>], p: usize) -> u8 {
    let shape = plans.get(p).and_then(Plan::way).map(|w| w.shape);
    match shape {
        Some(Shape::Lane(_)) => 0,
        Some(Shape::Loop) => 1,
        Some(Shape::Straight | Shape::Elbow | Shape::Channel(_) | Shape::Detour | Shape::Via)
        | None => 2,
    }
}

impl Round<'_, '_, '_> {
    /// Draws the routes that are no simple shape: the lanes, track by track, then the
    /// self-loops and the ways round, each kept off those before it.
    pub(super) fn draw(&mut self) {
        let lines = lane_lines(
            self.measured,
            self.arrangement,
            self.plans,
            self.sides,
            self.need,
        );
        let plans = self.plans;
        let mut order: Vec<usize> = (0..plans.len()).collect();
        order.sort_by_key(|&p| turn_of(plans, p));
        for p in order {
            let Some((plan, way)) = plans.get(p).and_then(|plan| Some((plan, plan.way()?))) else {
                continue;
            };
            if !matches!(way.shape, Shape::Lane(_) | Shape::Loop | Shape::Detour) {
                continue;
            }
            let (Some(a), Some(b)) = (self.sides.at(p, false), self.sides.at(p, true)) else {
                continue;
            };
            if way.shape == Shape::Loop {
                self.self_loop(p, plan, way, [a, b]);
                continue;
            }
            // A C at rows in a margin has nothing in its way but what the checker finds.
            if matches!(way.shape, Shape::Lane(Lane::Left | Lane::Right))
                && way.leave == way.enter
                && plan.at_rows()
                && let Some(&(_, x)) = lines.get(&p)
            {
                self.row_return(p, plan, way, [a, b], x);
                continue;
            }
            self.way_round(p, plan, way, [a, b], lines.get(&p).copied());
        }
    }

    /// The point of the border of the box `name` at `at` along `side`.
    fn on(&self, name: &Name, side: Side, at: i64) -> (i64, i64) {
        on_side(self.arrangement, name, side, at)
    }

    fn self_loop(&mut self, p: usize, plan: &Plan<'_>, way: Way, [a, b]: [i64; 2]) {
        let pen = plan.pen;
        let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
        let reach = pen.lead();
        let mut corners = lanes::looped(
            self.on(from, way.leave, a),
            self.on(to, way.enter, b),
            way.leave,
            way.enter,
            reach,
        );
        // If a corner loop's middle label is wider than the top/bottom crown `along_box +
        // reach`, extend the sideways leg so the label sits cleanly above the outer arc.
        if way.leave != way.enter
            && let Some(t) = self.measured.labels.get(&plan.number)
        {
            let r = frame(self.arrangement, from);
            widen_crown(&mut corners, r, way.enter, a, (t.width, pen));
        }
        loop_room(self.measured, plan, way, self.need);
        loops_apart(self.measured, self.plans, p, self.need);
        if let Some(slot) = self.points.get_mut(p) {
            *slot = long_enough(pen, way, corners);
        }
        if self.measured.labels.contains_key(&plan.number) {
            self.homes.insert(p, (1, None));
        }
    }

    fn row_return(&mut self, p: usize, plan: &Plan<'_>, way: Way, [a, b]: [i64; 2], x: i64) {
        let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
        let (a, b) = (self.on(from, way.leave, a), self.on(to, way.enter, b));
        if let Some(slot) = self.points.get_mut(p) {
            *slot = long_enough(plan.pen, way, vec![a, (x, a.1), (x, b.1), b])
                .filter(|points| ends_apart(plan, way, points));
        }
        if self.measured.labels.contains_key(&plan.number) {
            self.homes.insert(p, (1, None));
        }
    }

    /// A route round what stands between, along its lane's line `via` when it takes one.
    fn way_round(
        &mut self,
        p: usize,
        plan: &Plan<'_>,
        way: Way,
        mut at: [i64; 2],
        via: Option<(bool, i64)>,
    ) {
        let measured = self.measured;
        let arrangement = self.arrangement;
        let pen = plan.pen;
        let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
        let clear = up_whole(add(pen.radius, add(pen.width, pen.width)));
        let near = up_whole(add(pen.radius, pen.width)).max(half(pen.pitch));
        let Some(mut ground) = lanes::Around::new(measured, arrangement, from, to, clear, near)
        else {
            return;
        };
        if plan.plain {
            ground.costs = Costs::PLAIN;
        }
        let stubs = (
            up_whole(pen.tail_leg()).max(clear),
            up_whole(pen.head_leg(2)).max(clear),
        );
        self.clear_ports(&ground, (p, plan, way), &mut at, stubs);
        let drawn = legs_of(self.points);
        if matches!(way.shape, Shape::Lane(_)) && via.is_none() || *self.work > ROUTING_LIMIT {
            return;
        }
        let [a, b] = at;
        ground.heads = [
            (self.on(from, way.leave, a), way.leave, pen.tail_length),
            (self.on(to, way.enter, b), way.enter, pen.head_length),
        ]
        .into_iter()
        .filter_map(|(port, side, length)| head_zone(port, side, length, pen, clear))
        .collect();
        let found = ground
            .route(
                (self.on(from, way.leave, a), way.leave, stubs.0),
                (self.on(to, way.enter, b), way.enter, stubs.1),
                via,
                &drawn,
                self.work,
            )
            .filter(|c| c.len() <= CORNERS)
            .and_then(|c| long_enough(pen, way, c))
            .filter(|points| ends_apart(plan, way, points));
        if let (Some(found), Some(slot)) = (found, self.points.get_mut(p)) {
            if let Some(via) = via
                && measured.labels.contains_key(&plan.number)
            {
                self.homes.insert(p, (leg_on(&found, via), None));
            }
            *slot = Some(found);
        }
    }

    /// A port under or close to a heading moves along its side until its line keeps the
    /// kit's clearance from it, or at least what a label keeps from another line.
    fn clear_ports(
        &mut self,
        ground: &lanes::Around,
        (p, plan, way): (usize, &Plan<'_>, Way),
        at: &mut [i64; 2],
        stubs: (i64, i64),
    ) {
        let pen = plan.pen;
        let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
        let passing = [
            i64::from(self.measured.kit.spacing.clearance).max(0),
            add(pen.label_gap, UNIT),
            UNIT,
        ];
        for (i, (name, side, stub)) in [(from, way.leave, stubs.0), (to, way.enter, stubs.1)]
            .into_iter()
            .enumerate()
        {
            let asked = if i == 0 {
                &plan.decl.from_end.port
            } else {
                &plan.decl.to_end.port
            };
            let at_row = plan.rows.get(i).is_some_and(Option::is_some);
            let inset = add(pen.head_width, pen.radius);
            if let Some(at) = at.get_mut(i)
                && asked.is_none()
                && !at_row
                && let Some(moved) = ground.clear_port(
                    narrowed(self.measured, self.arrangement, name, side),
                    side,
                    *at,
                    stub,
                    (inset, &passing),
                )
            {
                *at = moved;
                self.sides.set(p, i == 1, moved);
            }
        }
    }
}

/// Extends the sideways leg of a corner loop on a box framed `r`, from the port at `a`, until a
/// label `width` wide fits on its crown.
fn widen_crown(corners: &mut [(i64, i64)], r: Rect, enter: Side, a: i64, (width, pen): (i64, Pen)) {
    let reach = pen.lead();
    let along_box = if enter == Side::E {
        sub(i64::from(r.x1), a)
    } else {
        sub(a, i64::from(r.x0))
    };
    let need_crown = add(
        width,
        add(pen.label_gap, add(pen.label_gap, add(UNIT, UNIT))),
    );
    let reach_x = reach.max(up_whole(sub(need_crown, along_box)));
    if reach_x > reach && corners.len() == 5 {
        let outer_x = if enter == Side::E {
            add(i64::from(r.x1), reach_x)
        } else {
            sub(i64::from(r.x0), reach_x)
        };
        corners[2].0 = outer_x;
        corners[3].0 = outer_x;
    }
}

/// Every leg of the routes drawn so far.
fn legs_of(points: &[Option<Vec<(i64, i64)>>]) -> Vec<((i64, i64), (i64, i64))> {
    points
        .iter()
        .flatten()
        .flat_map(|route| {
            route.windows(2).filter_map(|w| match w {
                [a, b] => Some((*a, *b)),
                _ => None,
            })
        })
        .collect()
}

/// The first leg of a route that lies on the line of its lane.
fn leg_on(found: &[(i64, i64)], (level, line): (bool, i64)) -> usize {
    let on_lane = found.windows(2).position(|w| {
        matches!(w, [a, b] if if level {
            a.1 == line && b.1 == line
        } else {
            a.0 == line && b.0 == line
        })
    });
    on_lane.unwrap_or(0)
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
