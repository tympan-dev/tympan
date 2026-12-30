//! Room the routes of one arrangement ask of its gaps, containers and canvas.

use tympan_model::geom::Insets;
use tympan_model::id::Name;

use crate::block::{add, sub, to_i32, up_whole};
use crate::grid::Demand;
use crate::labels;
use crate::place::{Arrangement, Measured};
use crate::route::types::{Plan, Shape};
use crate::route::ways::{has_gap_after, own_area};

use super::{gap_size, require_gap, widen_after, widen_before};

/// A line that goes over the top row keeps the title's gap from the title, as the boxes do:
/// the grid moves down by what the line, and a label on it, reach above the first row. A line
/// through waypoints is the author's, and moves nothing.
pub(in crate::route) fn room_below_title(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    need: &mut Demand,
) {
    if arrangement.title == 0 {
        return;
    }
    let root = arrangement.grids.get(&None);
    let Some(first) = root.and_then(|t| t.rows.first()) else {
        return;
    };
    let top = i64::from(first.start);
    for (plan, route) in plans.iter().zip(points) {
        let Some(route) = route else { continue };
        if plan.way().is_none_or(|w| w.shape == Shape::Via) {
            continue;
        }
        let Some(highest) = route.iter().map(|p| p.1).min().filter(|&y| y < top) else {
            continue;
        };
        // A label stands above a level leg that far up.
        let level = route
            .windows(2)
            .any(|w| matches!(w, [a, b] if a.1 == highest && b.1 == highest));
        let label = measured
            .labels
            .get(&plan.number)
            .filter(|_| level)
            .map_or(0, |t| {
                add(t.height(), add(plan.pen.label_gap, plan.pen.label_gap))
            });
        let room = Insets {
            top: to_i32(up_whole(add(sub(top, highest), label))),
            ..Insets::default()
        };
        need.require_lanes(None, room);
    }
}

/// An upright leg of another route: where it is, from where to where, and how much of the room
/// to its right its label takes.
pub(in crate::route) type Upright = (i64, i64, i64, i64);

pub(in crate::route) fn upright(
    measured: &Measured<'_>,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    but: usize,
) -> Vec<Upright> {
    let mut found = Vec::new();
    for (p, (plan, corners)) in plans.iter().zip(points).enumerate() {
        let (false, Some(corners)) = (p == but, corners) else {
            continue;
        };
        let taken = measured.labels.get(&plan.number).map_or(0, |t| {
            add(t.width, add(plan.pen.label_gap, plan.pen.label_gap))
        });
        for pair in corners.windows(2) {
            if let [a, b] = pair
                && a.0 == b.0
            {
                found.push((a.0, a.1.min(b.1), a.1.max(b.1), taken));
            }
        }
    }
    found
}

/// An upright line needs room for its label on one side or the other, up to the next box or
/// the border of the container it runs in. Where neither side has it, the right one is widened:
/// the gap before the box there, or the container. Past the last box of the figure the canvas
/// grows instead.
pub(in crate::route) fn room_beside(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plan: &Plan<'_>,
    (a, b): ((i64, i64), (i64, i64)),
    (text, others): (&labels::Text, &[Upright]),
    need: &mut Demand,
) {
    let pen = plan.pen;
    let width = add(
        text.width,
        add(pen.label_gap, add(pen.label_gap, pen.width)),
    );
    let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
    let x = a.0;
    // What stands nearest on each side: how far, and the box; a container's own border when
    // the line is inside it.
    let mut left: Option<i64> = None;
    let mut right: Option<(i64, &Name, bool)> = None;
    for (name, frame) in &arrangement.boxes {
        let r = frame.rect;
        let (x0, x1) = (i64::from(r.x0), i64::from(r.x1));
        if bottom <= i64::from(r.y0) || top >= i64::from(r.y1) {
            continue;
        }
        let holds = x0 < x && x < x1;
        let (near_left, near_right) = if holds {
            (Some(x0), Some(x1))
        } else {
            (Some(x1).filter(|&e| e <= x), Some(x0).filter(|&e| e >= x))
        };
        if let Some(e) = near_left {
            left = Some(left.map_or(e, |l| l.max(e)));
        }
        if let Some(e) = near_right
            && right.is_none_or(|(r, ..)| e < r)
        {
            right = Some((e, name, holds));
        }
    }
    // Another line to the left takes its own label's width of the room there.
    for &(at, from, to, taken) in others {
        if at < x && from < bottom && to > top {
            let end = add(at, taken);
            left = Some(left.map_or(end, |l| l.max(end)));
        }
    }
    let Some((edge, name, holds)) = right else {
        return;
    };
    let short = sub(width, sub(edge, x));
    if short <= 0 || left.is_some_and(|l| sub(x, l) >= width) {
        return;
    }
    if holds {
        let now = arrangement
            .grids
            .get(&Some(name.clone()))
            .and_then(|t| t.columns.last())
            .map_or(0, |t| i64::from(t.end));
        let inner = measured
            .boxes
            .get(name)
            .map_or(0, |b| i64::from(b.style.padding.right.max(0)));
        // What the container already has to the right of its grid counts.
        let spare = sub(sub(edge, inner), now).max(0);
        let lanes = Insets {
            right: to_i32(up_whole(add(spare, short))),
            ..Insets::default()
        };
        need.require_lanes(Some(name), lanes);
    } else {
        widen_before(measured, arrangement, name, true, short, need);
    }
}

/// A level line that passes under a box, inside a container or out, needs room above it for
/// its label: the row gap below that box grows until it has it.
pub(in crate::route) fn room_between_rows(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    need: &mut Demand,
) {
    for (plan, corners) in plans.iter().zip(points) {
        // A route through waypoints stays where it was drawn, whatever grows.
        let (Some(text), Some(corners), None) =
            (measured.labels.get(&plan.number), corners, plan.met)
        else {
            continue;
        };
        let pen = plan.pen;
        let above = add(text.height(), add(pen.label_gap, pen.width));
        for pair in corners.windows(2) {
            let &[a, b] = pair else { continue };
            // A leg too short for the label will not carry it.
            if a.1 != b.1 || sub(a.0, b.0).saturating_abs() < text.width {
                continue;
            }
            let (left, right) = (a.0.min(b.0), a.0.max(b.0));
            for (name, frame) in &arrangement.boxes {
                let r = frame.rect;
                let short = sub(above, sub(a.1, i64::from(r.y1)));
                let under = i64::from(r.y1) <= a.1 && short > 0;
                let over = left < i64::from(r.x1) && right > i64::from(r.x0);
                let is_end = *name == plan.decl.from.value || *name == plan.decl.to.value;
                let detour = plan.way().is_some_and(|w| matches!(w.shape, Shape::Detour));
                if !under || !over || (is_end && !detour) {
                    continue;
                }
                widen_after(measured, arrangement, name, false, short, need);
            }
        }
    }
}

/// The labels of a line's ends need legs long enough beside them: where a leg at a labelled end
/// is too short, the gap its box faces there grows. A straight line shares one leg between both
/// ends and the label in the middle; a bent one has about half the gap at each end.
pub(in crate::route) fn room_for_ends(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    need: &mut Demand,
) {
    for (plan, corners) in plans.iter().zip(points) {
        let (Some(corners), None) = (corners, plan.met) else {
            continue;
        };
        let straight = corners.len() == 2;
        let ends = [
            (
                false,
                &plan.decl.from.value,
                corners.first(),
                corners.get(1),
            ),
            (
                true,
                &plan.decl.to.value,
                corners.last(),
                corners.iter().rev().nth(1),
            ),
        ];
        for (to, name, port, next) in ends {
            let (Some(text), Some(&a), Some(&b)) =
                (measured.ends.get(&(plan.number, to)), port, next)
            else {
                continue;
            };
            let short = end_shortfall(measured, plan, to, text, (a, b), straight);
            if short <= 0 {
                continue;
            }
            let more = if straight { short } else { add(short, short) };
            widen_at_end(measured, arrangement, name, (a, b), more, need);
        }
    }
}

/// How much longer the leg from `a` to `b` must be for the label of its end at `a`.
fn end_shortfall(
    measured: &Measured<'_>,
    plan: &Plan<'_>,
    to: bool,
    text: &labels::Text,
    (a, b): ((i64, i64), (i64, i64)),
    straight: bool,
) -> i64 {
    let pen = plan.pen;
    let level = a.1 == b.1;
    let size = |text: &labels::Text| {
        let body = if level { text.width } else { text.height() };
        add(body, add(pen.label_gap, pen.label_gap))
    };
    let head = if to { pen.head_length } else { pen.tail_length };
    let wanted = add(size(text), head);
    let length = add(
        sub(b.0, a.0).saturating_abs(),
        sub(b.1, a.1).saturating_abs(),
    );
    if !straight {
        return sub(wanted, length);
    }
    // Both ends and the label in the middle share the leg: that one stands in the
    // middle, so there is room for the longer end on both sides of it, and the
    // labels keep apart enough to be read as three.
    let other = measured.ends.get(&(plan.number, !to)).map_or(0, |t| {
        let head = if to { pen.tail_length } else { pen.head_length };
        add(size(t), head)
    });
    let middle = measured.labels.get(&plan.number);
    let apart = add(pen.label_margin, pen.label_margin);
    let all = middle.map_or_else(
        || add(add(wanted, other), if other > 0 { apart } else { 0 }),
        |t| {
            let ends = wanted.max(other);
            add(add(size(t), add(ends, ends)), apart)
        },
    );
    sub(all, length)
}

/// Grows the gap that the box `name` faces where its line leaves it from `a` toward `b`.
fn widen_at_end(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    name: &Name,
    (a, b): ((i64, i64), (i64, i64)),
    more: i64,
    need: &mut Demand,
) {
    let grid = measured.figure.parent_of(name);
    let Some((_, area)) = own_area(measured, name) else {
        return;
    };
    let columns = a.1 == b.1;
    // The gap after the box when the line leaves it eastwards or downwards.
    let after = if columns { b.0 > a.0 } else { b.1 > a.1 };
    let (first, span) = if columns {
        (area.column, area.columns)
    } else {
        (area.row, area.rows)
    };
    let gap = if after {
        has_gap_after(measured, grid, columns, area)
            .then(|| first.saturating_add(span).saturating_sub(1))
    } else {
        first.checked_sub(1)
    };
    let Some(gap) = gap else { return };
    let (start, end) = gap_size(arrangement, grid, columns, gap);
    require_gap(
        need,
        grid,
        columns,
        gap,
        up_whole(add(sub(end, start), more)),
    );
}
