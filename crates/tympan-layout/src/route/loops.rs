//! Self-loop corner assignment, endpoint placement and clearance demands.
//!
//! - **Inputs:** [`Measured`] figure boxes and edges, current [`Arrangement`], [`Plan`]s and
//!   mutable [`Sides`] or [`Demand`].
//! - **Outputs:** self-loop corner [`Way`]s, pinned corner port coordinates and box/gap/lane
//!   demands for loops.
//! - **Preconditions:** box outlines and label sizes are measured; for endpoint placement and room
//!   demands, plans have chosen ways and [`Sides`] has been initialized.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Lane, Port, Side};
use tympan_model::geom::Insets;
use tympan_model::id::Name;
use tympan_model::outline::BoxShape;

use crate::block::{add, even_up, floor_whole, half, sub, to_i32, up_whole};
use crate::grid::Demand;
use crate::outline;
use crate::place::{Arrangement, Measured};
use crate::ports::side_key;

use super::types::{Plan, Shape, Sides, Way, frame};
use super::ways::has_gap_after;

/// A self-loop on the corner its lane names, the top right one without.
pub(super) fn loop_way(lane: Option<Lane>) -> Way {
    let (leave, enter) = match lane {
        Some(Lane::Below) => (Side::S, Side::E),
        Some(Lane::Left) => (Side::N, Side::W),
        _ => (Side::N, Side::E),
    };
    Way {
        shape: Shape::Loop,
        leave,
        enter,
    }
}

/// Corners of boxes that a loop holds.
pub(super) type Corners<'a> = BTreeSet<(&'a Name, (u8, u8))>;

/// A corner of a box, as something to keep a set of.
pub(super) fn corner_key(way: Way) -> (u8, u8) {
    (side_key(way.leave), side_key(way.enter))
}

/// The two corners a self-loop into a lane may take, the usual one first.
fn lane_corners(lane: Lane) -> [Way; 2] {
    let other = |(leave, enter)| Way {
        shape: Shape::Loop,
        leave,
        enter,
    };
    let usual = loop_way(Some(lane));
    let second = match lane {
        Lane::Below => (Side::S, Side::W),
        Lane::Left => (Side::S, Side::W),
        Lane::Right => (Side::S, Side::E),
        Lane::Above | Lane::Row(_) | Lane::Column(_) => (Side::N, Side::W),
    };
    [usual, other(second)]
}

/// Whether `name` allows self-loop way `way`. Clouds do not take loops; a same-side U-loop
/// needs a flat `Span::All` side, while a corner loop needs both sides to accept a line.
pub(super) fn allows_loop(measured: &Measured<'_>, name: &Name, way: Way) -> bool {
    if outline::shape_of(measured, name) == BoxShape::Cloud {
        return false;
    }
    if way.leave == way.enter {
        outline::spread(measured, name, way.leave)
    } else {
        outline::open(measured, name, way.leave) && outline::open(measured, name, way.enter)
    }
}

/// Whether `name` has two adjacent flat `Span::All` sides (like a plain box, `person` or
/// `document`) and therefore uses classic corner loops exclusively.
fn has_spread_corner(measured: &Measured<'_>, name: &Name) -> bool {
    let corners = [
        (Side::N, Side::E),
        (Side::N, Side::W),
        (Side::S, Side::E),
        (Side::S, Side::W),
    ];
    corners
        .into_iter()
        .any(|(a, b)| outline::spread(measured, name, a) && outline::spread(measured, name, b))
}

/// Candidate self-loop ways for `name` given an optional `lane` hint.
pub(super) fn loop_candidates(
    measured: &Measured<'_>,
    name: &Name,
    lane: Option<Lane>,
) -> Vec<Way> {
    if outline::shape_of(measured, name) == BoxShape::Cloud {
        return Vec::new();
    }
    let mk = |leave, enter| Way {
        shape: Shape::Loop,
        leave,
        enter,
    };
    if has_spread_corner(measured, name) {
        return match lane {
            Some(l) => lane_corners(l).to_vec(),
            None => vec![
                mk(Side::N, Side::E),
                mk(Side::N, Side::W),
                mk(Side::S, Side::E),
                mk(Side::S, Side::W),
            ],
        };
    }
    // Shapes without two adjacent flat sides: prefer a same-side U-loop on any flat `Span::All`
    // side (`pill`, `hexagon`, `queue` on N/S; `cylinder` on E/W), then fall back to open corner
    // loops (`oval`, `circle`, `diamond`, or when a lane/port requests a corner).
    let flat_sides: &[Side] = match lane {
        Some(Lane::Below) => &[Side::S, Side::N, Side::E, Side::W],
        Some(Lane::Left) => &[Side::W, Side::E, Side::N, Side::S],
        Some(Lane::Right) => &[Side::E, Side::W, Side::N, Side::S],
        _ => &[Side::N, Side::S, Side::E, Side::W],
    };
    let mut ways: Vec<Way> = flat_sides
        .iter()
        .copied()
        .filter(|&s| outline::spread(measured, name, s))
        .map(|s| mk(s, s))
        .collect();
    let corners: Vec<Way> = match lane {
        Some(l) => lane_corners(l).to_vec(),
        None => vec![
            mk(Side::N, Side::E),
            mk(Side::N, Side::W),
            mk(Side::S, Side::E),
            mk(Side::S, Side::W),
        ],
    };
    ways.extend(
        corners
            .into_iter()
            .filter(|&w| allows_loop(measured, name, w)),
    );
    ways
}

/// The corners of the self-loops with a lane, by edge, and the corners they hold, by box. They
/// are dealt before the free loops take theirs, each the first of its two that is left.
pub(super) fn loop_corners<'a>(measured: &Measured<'a>) -> (BTreeMap<usize, Way>, Corners<'a>) {
    let (mut ways, mut taken) = (BTreeMap::new(), BTreeSet::new());
    for (number, edge) in measured.figure.edges.iter().enumerate() {
        let Some(lane) = edge
            .routing
            .lane
            .as_ref()
            .filter(|_| edge.from.value == edge.to.value)
        else {
            continue;
        };
        let fits = |port: &Option<tympan_model::span::Located<Port>>, side: Side| {
            port.as_ref().is_none_or(|p| p.value.side == side)
        };
        let name = &edge.from.value;
        let asked = |w: &Way| {
            fits(&edge.from_end.port, w.leave)
                && fits(&edge.to_end.port, w.enter)
                && allows_loop(measured, name, *w)
        };
        let way = loop_candidates(measured, name, Some(lane.value))
            .into_iter()
            .filter(asked)
            .min_by_key(|w| taken.contains(&(name, corner_key(*w))));
        if let Some(way) = way {
            taken.insert((name, corner_key(way)));
            ways.insert(number, way);
        }
    }
    (ways, taken)
}

/// The corners for a self-loop whose lane names none, the preferred first: of those its ports
/// allow, those no other loop of the box holds, then those on whose two sides the fewest
/// straight lines end, from the top right.
pub(super) fn free_corners(
    measured: &Measured<'_>,
    name: &Name,
    claimed: impl Fn(Side, Side) -> usize,
    held: impl Fn(Side, Side) -> bool,
    asked: impl Fn(&Way) -> bool,
) -> Vec<Way> {
    let mut found: Vec<Way> = loop_candidates(measured, name, None)
        .into_iter()
        .filter(asked)
        .collect();
    found.sort_by_key(|w| (held(w.leave, w.enter), claimed(w.leave, w.enter)));
    found
}

/// Puts the ends of each self-loop by their corner.
pub(super) fn set_loops(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    sides: &mut Sides,
) {
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan
            .way()
            .filter(|w| w.shape == Shape::Loop && w.leave != w.enter)
        else {
            continue;
        };
        let r = frame(arrangement, &plan.decl.from.value);
        let (x0, x1) = (i64::from(r.x0), i64::from(r.x1));
        let (y0, y1) = (i64::from(r.y0), i64::from(r.y1));
        let (along, down) = loop_ends(measured, plan);
        let along = along.min(half(sub(x1, x0)));
        let x = if way.enter == Side::E {
            sub(x1, along)
        } else {
            add(x0, along)
        };
        let y = if way.leave == Side::S {
            sub(y1, down)
        } else {
            add(y0, down)
        };
        let name = &plan.decl.from.value;
        let (low, high) = outline::within(measured, name, way.leave, r);
        let x = x.clamp(low, high);
        let (low, high) = outline::within(measured, name, way.enter, r);
        let y = y.clamp(low, high);
        // A port that is already held, by the author or beside a straight line, stays.
        if !sides.fixed(p, false) {
            sides.set(p, false, floor_whole(x));
        }
        if !sides.fixed(p, true) {
            sides.set(p, true, floor_whole(y));
        }
    }
}

/// How far the ends of a self-loop stand from the corner of the box it is on: along the top or
/// bottom, and down the side.
pub(super) fn loop_ends(measured: &Measured<'_>, plan: &Plan<'_>) -> (i64, i64) {
    let pen = plan.pen;
    let inset = add(
        measured
            .boxes
            .get(&plan.decl.from.value)
            .map_or(0, |b| i64::from(b.style.radius.max(b.style.stroke))),
        add(pen.head_width, pen.width),
    );
    // The leg beyond the box is as long as the label over it needs.
    let label = measured
        .labels
        .get(&plan.number)
        .map_or(0, |t| add(t.width, add(pen.label_margin, pen.label_margin)));
    let back = sub(label.max(add(pen.lead(), pen.lead())), pen.lead());
    (up_whole(back.max(inset)), up_whole(inset))
}

/// How far a self-loop reaches out of its box: up or down with its label, or sideways.
pub(super) fn loop_reach(measured: &Measured<'_>, plan: &Plan<'_>, vertical: bool) -> i64 {
    let pen = plan.pen;
    if vertical {
        let label = measured
            .labels
            .get(&plan.number)
            .map_or(0, |t| add(t.height(), add(pen.label_gap, pen.label_gap)));
        return up_whole(add(pen.lead(), label));
    }
    // For a corner loop whose middle label is wider than half the box plus `lead`, extend the
    // sideways reach so the horizontal crown leg holds the label cleanly above the outer arc.
    let need = measured
        .labels
        .get(&plan.number)
        .filter(|_| plan.way().is_some_and(|w| w.leave != w.enter))
        .map_or(0, |t| {
            let crown = add(
                t.width,
                add(pen.label_gap, add(pen.label_gap, add(2048, 0))),
            );
            let box_half = measured.boxes.get(&plan.decl.from.value).map_or(0, |b| {
                let pad = add(
                    i64::from(b.style.padding.left),
                    i64::from(b.style.padding.right),
                );
                let stroke = add(i64::from(b.style.stroke), i64::from(b.style.stroke));
                let raw = add(add(b.head().0, pad), stroke);
                let w = b
                    .style
                    .widths
                    .iter()
                    .map(|&s| i64::from(s))
                    .find(|&s| s >= raw)
                    .unwrap_or(raw);
                half(w)
            });
            sub(crown, box_half)
        });
    up_whole(pen.lead().max(need))
}

/// Two loops that end on one side of their box need it long enough to keep their ends apart.
pub(super) fn loops_apart(
    measured: &Measured<'_>,
    plans: &[Plan<'_>],
    p: usize,
    need: &mut Demand,
) {
    let Some((plan, way)) = plans.get(p).and_then(|plan| Some((plan, plan.way()?))) else {
        return;
    };
    let name = &plan.decl.from.value;
    let shares = |side: Side| {
        plans.iter().enumerate().any(|(q, other)| {
            q != p
                && &other.decl.from.value == name
                && other
                    .way()
                    .is_some_and(|w| w.shape == Shape::Loop && (w.leave == side || w.enter == side))
        })
    };
    let (along, down) = loop_ends(measured, plan);
    let least = |from_corner| to_i32(even_up(add(add(from_corner, from_corner), plan.pen.apart)));
    if shares(way.leave) {
        need.require_box(name, least(along), 0);
    }
    if shares(way.enter) {
        need.require_box(name, 0, least(down));
    }
}

/// The room a self-loop needs beside its box: a wider gap, or a lane at the edge of its grid.
pub(super) fn loop_room(measured: &Measured<'_>, plan: &Plan<'_>, way: Way, need: &mut Demand) {
    let pen = plan.pen;
    let (area, _) = plan.outer;
    let label = measured
        .labels
        .get(&plan.number)
        .map_or(0, |t| add(t.height(), add(pen.label_gap, pen.label_gap)));
    let vertical = up_whole(add(add(pen.lead(), label), pen.lead()));
    let across = up_whole(add(pen.lead(), pen.lead()));
    let mut lanes = Insets::default();
    if way.leave == way.enter {
        let name = &plan.decl.from.value;
        match way.leave {
            Side::N => {
                match area.row.checked_sub(1) {
                    Some(row) => need.require_row_gap(plan.grid, row, to_i32(vertical)),
                    None => lanes.top = to_i32(up_whole(add(pen.lead(), label))),
                }
                if let Some(t) = measured.labels.get(&plan.number) {
                    let span = add(t.width, add(pen.label_margin, pen.label_margin));
                    let pad = add(pen.apart, pen.apart);
                    need.require_box(name, to_i32(even_up(add(span, pad))), 0);
                }
            }
            Side::S => {
                let row = has_gap_after(measured, plan.grid, false, area)
                    .then(|| area.row.saturating_add(area.rows).saturating_sub(1));
                match row {
                    Some(row) => need.require_row_gap(plan.grid, row, to_i32(vertical)),
                    None => lanes.bottom = to_i32(up_whole(add(pen.lead(), label))),
                }
                if let Some(t) = measured.labels.get(&plan.number) {
                    let span = add(t.width, add(pen.label_margin, pen.label_margin));
                    let pad = add(pen.apart, pen.apart);
                    need.require_box(name, to_i32(even_up(add(span, pad))), 0);
                }
            }
            Side::E => {
                let column = has_gap_after(measured, plan.grid, true, area)
                    .then(|| area.column.saturating_add(area.columns).saturating_sub(1));
                let lw = measured
                    .labels
                    .get(&plan.number)
                    .map_or(0, |t| add(t.width, add(pen.label_gap, pen.label_gap)));
                match column {
                    Some(column) => need.require_column_gap(
                        plan.grid,
                        column,
                        to_i32(up_whole(add(across, lw))),
                    ),
                    None => lanes.right = to_i32(up_whole(add(pen.lead(), lw))),
                }
            }
            Side::W => {
                let lw = measured
                    .labels
                    .get(&plan.number)
                    .map_or(0, |t| add(t.width, add(pen.label_gap, pen.label_gap)));
                match area.column.checked_sub(1) {
                    Some(column) => need.require_column_gap(
                        plan.grid,
                        column,
                        to_i32(up_whole(add(across, lw))),
                    ),
                    None => lanes.left = to_i32(up_whole(add(pen.lead(), lw))),
                }
            }
        }
        need.require_lanes(plan.grid, lanes);
        return;
    }
    let (before, after) = (way.leave == Side::N, way.enter == Side::E);
    let row = if before {
        area.row.checked_sub(1)
    } else {
        has_gap_after(measured, plan.grid, false, area)
            .then(|| area.row.saturating_add(area.rows).saturating_sub(1))
    };
    match row {
        Some(row) => need.require_row_gap(plan.grid, row, to_i32(vertical)),
        None if before => lanes.top = to_i32(up_whole(add(pen.lead(), label))),
        None => lanes.bottom = to_i32(up_whole(add(pen.lead(), label))),
    }
    let column = if after {
        has_gap_after(measured, plan.grid, true, area)
            .then(|| area.column.saturating_add(area.columns).saturating_sub(1))
    } else {
        area.column.checked_sub(1)
    };
    let reach_x = loop_reach(measured, plan, false);
    let end_w = measured
        .ends
        .get(&(plan.number, true))
        .map_or(0, |t| add(t.width, pen.label_gap));
    let lane_x = up_whole(add(reach_x, end_w));
    let across_x = up_whole(add(lane_x, pen.lead()));
    match column {
        Some(column) => need.require_column_gap(plan.grid, column, to_i32(across_x)),
        None if after => lanes.right = to_i32(lane_x),
        None => lanes.left = to_i32(lane_x),
    }
    need.require_lanes(plan.grid, lanes);
}
