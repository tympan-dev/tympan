//! Container headings that stand across the sides of the boxes under them.

use tympan_kernel::Rect;
use tympan_model::figure::{Heading, PortAt, Side};
use tympan_model::id::Name;

use crate::block::{add, even_up, floor_whole, half, sub, to_i32, up_whole};
use crate::place::{Arrangement, Measured};
use crate::ports::{clear_intervals, sideways};
use crate::route::plans::chain;
use crate::route::types::{Plan, UNIT, frame};
use crate::route::ways::{has_gap_after, own_area};

use super::sides::End;

/// Horizontal heading projections from enclosing containers that block `side` of `name`.
/// Only applies when `side` is `N` or `S`, `name` stands adjacent to the container's matching
/// border, and at least one unfixed end on `(name, side)` crosses that border.
/// Returns `(blocked_intervals, has_centered_heading)`.
pub(super) fn heading_blocks(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    name: &Name,
    side: Side,
    ends: &[End],
    plans: &[Plan<'_>],
) -> (Vec<(i64, i64)>, bool) {
    if sideways(side) {
        return (Vec::new(), false);
    }
    let box_rect = frame(arrangement, name);
    let clearance = i64::from(measured.kit.spacing.clearance).max(0);
    let ancestors = chain(measured, name);
    let mut blocked = Vec::new();
    let mut centered = false;
    // Walk outward from `name`, stopping once `child` is no longer on its parent's `side` border.
    for pair in ancestors.windows(2) {
        let [child, holder] = pair else { break };
        if !on_border(measured, child, side) {
            break;
        }
        let Some(heading) = heading_over(arrangement, holder, box_rect, side) else {
            continue;
        };
        // Only mask when at least one unfixed end crosses this container's border.
        let Some(half_ink) = crossing_ink(measured, holder, ends, plans) else {
            continue;
        };
        let pad = up_whole(add(clearance, half_ink));
        blocked.push((
            sub(i64::from(heading.x0), pad),
            add(i64::from(heading.x1), pad),
        ));
        let heading_pos = measured
            .boxes
            .get(*holder)
            .and_then(|b| b.decl.inside.container.as_ref())
            .and_then(|c| c.heading.as_ref())
            .map(|h| h.value);
        if matches!(heading_pos, Some(Heading::N | Heading::S)) {
            centered = true;
        }
    }
    (blocked, centered)
}

/// Whether a box stands on the `side` border of what holds it: in the first row for the top,
/// the last for the bottom.
fn on_border(measured: &Measured<'_>, child: &Name, side: Side) -> bool {
    let Some((grid, area)) = own_area(measured, child) else {
        return false;
    };
    match side {
        Side::N => area.row == 0,
        Side::S => !has_gap_after(measured, grid, false, area),
        Side::E | Side::W => false,
    }
}

/// The heading of `holder`, where it stands on the `side` of the box.
fn heading_over(
    arrangement: &Arrangement,
    holder: &Name,
    box_rect: Rect,
    side: Side,
) -> Option<Rect> {
    let heading = arrangement.boxes.get(holder).and_then(|f| f.heading)?;
    let on_same_side = match side {
        Side::N => heading.y1 <= box_rect.y0,
        Side::S => heading.y0 >= box_rect.y1,
        Side::E | Side::W => false,
    };
    on_same_side.then_some(heading)
}

/// Half of the widest ink, rounded up, of the ends that nothing holds in place and whose lines
/// leave `holder`; `None` when no such line does.
fn crossing_ink(
    measured: &Measured<'_>,
    holder: &Name,
    ends: &[End],
    plans: &[Plan<'_>],
) -> Option<i64> {
    let mut max_half_ink: Option<i64> = None;
    for end in ends {
        let Some(plan) = plans.get(end.plan) else {
            continue;
        };
        let asked = if end.target {
            &plan.decl.to_end.port
        } else {
            &plan.decl.from_end.port
        };
        let explicit = plan.met.is_some()
            || asked
                .as_ref()
                .is_some_and(|p| !matches!(p.value.at, PortAt::Auto));
        if explicit {
            continue;
        }
        let other = if end.target {
            &plan.decl.from.value
        } else {
            &plan.decl.to.value
        };
        if chain(measured, other).contains(&holder) {
            continue;
        }
        let has_head = if end.target {
            plan.pen.head.is_some()
        } else {
            plan.pen.tail.is_some()
        };
        let ink = if has_head {
            plan.pen.head_width.max(plan.pen.width)
        } else {
            plan.pen.width
        };
        let half_ink = sub(ink, half(ink));
        max_half_ink = Some(max_half_ink.map_or(half_ink, |m| m.max(half_ink)));
    }
    max_half_ink
}

/// Computes any extra box width needed when container headings mask out too much of `usable`
/// for `unfixed_count` ports spaced `apart`. Returns `None` when a clear span already fits.
pub(super) fn heading_width_demand(
    usable: (i64, i64),
    blocked: &[(i64, i64)],
    centered: bool,
    box_width: i64,
    unfixed_count: usize,
    apart: i64,
) -> Option<i32> {
    if blocked.is_empty() || unfixed_count == 0 {
        return None;
    }
    let needed = apart.saturating_mul(i64::try_from(unfixed_count.saturating_sub(1)).unwrap_or(0));
    let clear = clear_intervals(usable, blocked);
    let best_whole = clear
        .iter()
        .filter_map(|&(a, b)| {
            let lo = up_whole(a);
            let hi = floor_whole(b);
            (lo <= hi).then_some(sub(hi, lo))
        })
        .max();
    if best_whole.is_some_and(|w| w >= needed) {
        return None;
    }
    let deficit = if let Some(best) = best_whole {
        up_whole(sub(needed, best))
    } else {
        let b0 = blocked.iter().map(|&(a, _)| a).min().unwrap_or(usable.0);
        let b1 = blocked.iter().map(|&(_, b)| b).max().unwrap_or(usable.1);
        let left_short = sub(usable.0, b0).max(0);
        let right_short = sub(b1, usable.1).max(0);
        up_whole(add(left_short.min(right_short), add(needed, 2 * UNIT)))
    };
    let grow = if centered {
        add(deficit, deficit)
    } else {
        deficit
    };
    Some(to_i32(even_up(add(box_width, grow))))
}
