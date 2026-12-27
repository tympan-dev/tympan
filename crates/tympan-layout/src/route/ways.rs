//! Candidate routing ways and grid-topology queries between areas.
//!
//! - **Inputs:** pairs of grid [`Area`]s, measured grid definitions and optional lane hints.
//! - **Outputs:** ordered candidate [`Way`] lists (straight, elbow, channel, row, lane, detour)
//!   and area/gap queries.
//! - **Preconditions:** grid areas are resolved in [`Measured`]; box coordinates are not needed.

use std::num::NonZeroUsize;

use tympan_model::figure::{Area, Lane, Side};
use tympan_model::id::Name;

use crate::lanes;
use crate::place::Measured;
use crate::ports::{opposite, sideways};

use super::types::{Plan, Shape, Way};

/// The pairs of sides a route that must go round is tried on.
const DETOURS: usize = 16;
/// Where a grid's two boxes lie from one another: the sides of the first that face the second.
pub(super) fn facing(a: &Area, b: &Area) -> (Option<Side>, Option<Side>) {
    let across = if b.column >= a.column.saturating_add(a.columns) {
        Some(Side::E)
    } else if a.column >= b.column.saturating_add(b.columns) {
        Some(Side::W)
    } else {
        None
    };
    let down = if b.row >= a.row.saturating_add(a.rows) {
        Some(Side::S)
    } else if a.row >= b.row.saturating_add(b.rows) {
        Some(Side::N)
    } else {
        None
    };
    (across, down)
}

/// Every way there is between two areas, the preferred first. `fork` says the source has more
/// edges than the target; `claimed` counts, for an elbow leaving and entering on two sides,
/// how many of those sides a straight line of another edge wants.
pub(super) fn ways(
    a: &Area,
    b: &Area,
    fork: bool,
    claimed: &dyn Fn(Side, Side) -> usize,
) -> Vec<Way> {
    let (across, down) = facing(a, b);
    let mut found = Vec::new();
    let way = |shape, leave, enter| Way {
        shape,
        leave,
        enter,
    };
    match (across, down) {
        (Some(side), None) | (None, Some(side)) => {
            found.push(way(Shape::Straight, side, opposite(side)));
        }
        (Some(x), Some(y)) => {
            let vertical_first = way(Shape::Elbow, y, opposite(x));
            let sideways_first = way(Shape::Elbow, x, opposite(y));
            let mut elbows = if fork {
                [vertical_first, sideways_first]
            } else {
                [sideways_first, vertical_first]
            };
            elbows.sort_by_key(|w| claimed(w.leave, w.enter));
            found.extend(elbows);
        }
        (None, None) => {}
    }
    if let Some(side) = across {
        let (left, right) = if side == Side::E { (a, b) } else { (b, a) };
        if left.column.saturating_add(left.columns) == right.column
            && let Some(gap) = right.column.checked_sub(1)
        {
            found.push(way(Shape::Channel(gap), side, opposite(side)));
        }
    }
    if let Some(side) = down {
        let (upper, lower) = if side == Side::S { (a, b) } else { (b, a) };
        if upper.row.saturating_add(upper.rows) == lower.row
            && let Some(gap) = lower.row.checked_sub(1)
        {
            found.push(way(Shape::Channel(gap), side, opposite(side)));
        }
    }
    found
}

/// The ways of a line with an end at a row, between boxes above one another or in one box: a C on
/// the side towards the edge of the grid where their column is the first or the last, else on
/// the side whose gap `lines` counts fewer in, the right on a tie; then on the other.
pub(super) fn row_ways(
    measured: &Measured<'_>,
    grid: Option<&Name>,
    (a, b): (&Area, &Area),
    lines: &dyn Fn(usize) -> usize,
) -> Vec<Way> {
    let way = |lane: Lane, side: Side| {
        let shape = match near_lane(measured, grid, [a, b], lane) {
            Some(Lane::Column(n)) => Shape::Channel(n.get().saturating_sub(1)),
            _ => Shape::Lane(lane),
        };
        Way {
            shape,
            leave: side,
            enter: side,
        }
    };
    let (left, right) = (way(Lane::Left, Side::W), way(Lane::Right, Side::E));
    // Nothing runs in a margin but such lines.
    let busy = |way: Way| {
        let Shape::Channel(gap) = way.shape else {
            return None;
        };
        Some(lines(gap))
    };
    if busy(left) < busy(right) {
        vec![left, right]
    } else {
        vec![right, left]
    }
}

/// A box's grid and its area there.
pub(crate) fn own_area<'a>(
    measured: &Measured<'a>,
    name: &'a Name,
) -> Option<(Option<&'a Name>, &'a Area)> {
    let grid = measured.figure.parent_of(name);
    let &(_, areas) = measured.grids.iter().find(|(c, _)| *c == grid)?;
    let area = areas.areas.value.areas().iter().find(|a| &a.name == name)?;
    Some((grid, area))
}

/// Whether the grid has the inner gap a lane names; outer lanes are always there.
pub(super) fn has_gap(measured: &Measured<'_>, grid: Option<&Name>, lane: Lane) -> bool {
    let Some(&(_, grid)) = measured.grids.iter().find(|(c, _)| *c == grid) else {
        return false;
    };
    let areas = grid.areas.value.areas();
    let count = |ends: &dyn Fn(&Area) -> usize| areas.iter().map(ends).max().unwrap_or(0);
    match lane {
        Lane::Row(n) => n.get() < count(&|a| a.row.saturating_add(a.rows)),
        Lane::Column(n) => n.get() < count(&|a| a.column.saturating_add(a.columns)),
        Lane::Above | Lane::Below | Lane::Left | Lane::Right => true,
    }
}

/// Whether an area of the grid reaches into the rectangle from one area's middle to the
/// other's: something a straight line between the two would meet.
pub(super) fn stands_between(
    measured: &Measured<'_>,
    grid: Option<&Name>,
    [a, b]: [&Area; 2],
) -> bool {
    let Some(&(_, grid)) = measured.grids.iter().find(|(c, _)| *c == grid) else {
        return false;
    };
    let ends = |a: &Area| {
        (
            (a.column, a.column.saturating_add(a.columns)),
            (a.row, a.row.saturating_add(a.rows)),
        )
    };
    let (one, other) = (ends(a), ends(b));
    let over = |p: (usize, usize), q: (usize, usize)| p.0 < q.1 && q.0 < p.1;
    let hull = |p: (usize, usize), q: (usize, usize)| (p.0.min(q.0), p.1.max(q.1));
    let (columns, rows) = (hull(one.0, other.0), hull(one.1, other.1));
    grid.areas.value.areas().iter().any(|area| {
        let here = ends(area);
        here != one && here != other && over(here.0, columns) && over(here.1, rows)
    })
}

/// The inner gap that serves an outer lane: the nearest one beyond the two ends and the boxes
/// the line passes between them, on the side the lane names, that no box reaches across.
/// `None` when only the outer lane does.
pub(super) fn near_lane(
    measured: &Measured<'_>,
    grid: Option<&Name>,
    ends: [&Area; 2],
    lane: Lane,
) -> Option<Lane> {
    let &(_, grid) = measured.grids.iter().find(|(c, _)| *c == grid)?;
    let level = match lane {
        Lane::Above | Lane::Below => true,
        Lane::Left | Lane::Right => false,
        Lane::Row(_) | Lane::Column(_) => return None,
    };
    let forward = matches!(lane, Lane::Below | Lane::Right);
    // An area as where it starts and ends along the lane, and across it, the far side up.
    let areas = grid.areas.value.areas();
    let count = |a: &Area| {
        if level {
            a.row.saturating_add(a.rows)
        } else {
            a.column.saturating_add(a.columns)
        }
    };
    let total = areas.iter().map(count).max()?;
    let spans = |a: &Area| {
        let across = (a.column, a.column.saturating_add(a.columns));
        let down = (a.row, a.row.saturating_add(a.rows));
        let (along, (start, end)) = if level {
            (across, down)
        } else {
            (down, across)
        };
        if forward {
            (along, (start, end))
        } else {
            (
                along,
                (total.saturating_sub(end), total.saturating_sub(start)),
            )
        }
    };
    let [(one, first), (other, second)] = ends.map(spans);
    let span = (one.0.min(other.0), one.1.max(other.1));
    let between = (one.1.min(other.1), one.0.max(other.0));
    let nearest = first.0.min(second.0);
    let mut gap = first.1.max(second.1);
    loop {
        let beyond = areas
            .iter()
            .map(spans)
            .filter(|&((lo, hi), (start, end))| {
                let passed = lo < between.1 && hi > between.0 && start < gap && end > nearest;
                let across = lo < span.1 && hi > span.0 && start < gap;
                (passed || across) && end > gap
            })
            .map(|(_, (_, end))| end)
            .max();
        match beyond {
            Some(end) => gap = end,
            None => break,
        }
    }
    if gap >= total {
        return None;
    }
    let after = NonZeroUsize::new(if forward {
        gap
    } else {
        total.saturating_sub(gap)
    })?;
    Some(if level {
        Lane::Row(after)
    } else {
        Lane::Column(after)
    })
}

const SIDES: [Side; 4] = [Side::N, Side::E, Side::S, Side::W];

/// The ways into a lane: each end on the side that faces it, or else beside, to come at the
/// lane through the gap next to the box.
pub(super) fn lane_ways(a: &Area, b: &Area, lane: Lane) -> Vec<Way> {
    let choices = |here: &Area, there: &Area| {
        let toward = |before: bool, low: Side, high: Side| if before { high } else { low };
        let first = match lane {
            Lane::Above => Side::N,
            Lane::Below => Side::S,
            Lane::Left => Side::W,
            Lane::Right => Side::E,
            Lane::Row(n) => toward(here.row < n.get(), Side::N, Side::S),
            Lane::Column(n) => toward(here.column < n.get(), Side::W, Side::E),
        };
        let second = if lanes::level(lane) {
            toward(here.column < there.column, Side::W, Side::E)
        } else {
            toward(here.row < there.row, Side::N, Side::S)
        };
        [first, second, opposite(second)]
    };
    let (from, to) = (choices(a, b), choices(b, a));
    let mut ranked = Vec::new();
    for (i, &leave) in from.iter().enumerate() {
        for (j, &enter) in to.iter().enumerate() {
            ranked.push((
                i.saturating_add(j),
                Way {
                    shape: Shape::Lane(lane),
                    leave,
                    enter,
                },
            ));
        }
    }
    ranked.sort_by_key(|r| r.0);
    ranked.into_iter().map(|r| r.1).collect()
}

/// The ways left when no simple shape serves, the sides that face the other end first.
pub(super) fn detour_ways(a: &Area, b: &Area) -> Vec<Way> {
    let rank = |here: &Area, there: &Area, side: Side| {
        let (across, down) = facing(here, there);
        if across == Some(side) || down == Some(side) {
            0_usize
        } else if across == Some(opposite(side)) || down == Some(opposite(side)) {
            2
        } else {
            1
        }
    };
    // Past what stands between two boxes in line, the fewest bends are out of one side of
    // both and back.
    let (across, down) = facing(a, b);
    let in_line = across.is_none() || down.is_none();
    let beside = |side: Side| {
        across
            .or(down)
            .is_some_and(|f| sideways(f) != sideways(side))
    };
    let mut ranked = Vec::new();
    for leave in SIDES {
        for enter in SIDES {
            let order = if in_line && leave == enter && beside(leave) {
                0
            } else {
                rank(a, b, leave)
                    .saturating_add(rank(b, a, enter))
                    .saturating_add(1)
            };
            ranked.push((
                order,
                Way {
                    shape: Shape::Detour,
                    leave,
                    enter,
                },
            ));
        }
    }
    ranked.sort_by_key(|r| r.0);
    ranked.into_iter().take(DETOURS).map(|r| r.1).collect()
}

/// The gap just after the first of a plan's two boxes, by columns or by rows.
pub(super) fn gap_between(plan: &Plan<'_>, columns: bool) -> Option<usize> {
    let (a, b) = plan.outer;
    let span = |x: &Area| {
        if columns {
            (x.column, x.column.saturating_add(x.columns))
        } else {
            (x.row, x.row.saturating_add(x.rows))
        }
    };
    let (a, b) = (span(a), span(b));
    if a.1 <= b.0 {
        a.1.checked_sub(1)
    } else if b.1 <= a.0 {
        b.1.checked_sub(1)
    } else {
        None
    }
}

/// Whether the grid goes on past an area, to the right or downwards.
pub(super) fn has_gap_after(
    measured: &Measured<'_>,
    grid: Option<&Name>,
    columns: bool,
    a: &Area,
) -> bool {
    let lane = |n: usize| {
        NonZeroUsize::new(n).map(|n| {
            if columns {
                Lane::Column(n)
            } else {
                Lane::Row(n)
            }
        })
    };
    let end = if columns {
        a.column.saturating_add(a.columns)
    } else {
        a.row.saturating_add(a.rows)
    };
    lane(end).is_some_and(|lane| has_gap(measured, grid, lane))
}
