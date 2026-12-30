//! How far the lines and labels make the canvas grow, or the figure move.

use tympan_kernel::{Rect, Role};

use crate::block::{add, sub, to_i32, up_whole};
use crate::place::{Arrangement, Sides as Border};
use crate::route::types::{Geometry, Plan};
use crate::scene::Out;

/// The canvas grown to keep the margin and padding right of and below the lines: a line round
/// the outside has them as a box does. A line through waypoints is given the margin alone, and a
/// waypoint outside the canvas does not grow it: it is more likely a slip than a wish, and the
/// checker reports it.
pub(super) fn around_lines(
    arrangement: &Arrangement,
    margin: crate::place::Sides,
    plans: &[Plan<'_>],
    geometry: &Geometry,
) -> Rect {
    let canvas = arrangement.canvas;
    let (right, bottom) = (i64::from(canvas.x1), i64::from(canvas.y1));
    let mut grown = canvas;
    for (plan, points) in plans.iter().zip(&geometry.points) {
        let authored = plan.decl.routing.via.is_some();
        let keep = if authored { margin } else { arrangement.border };
        for &(x, y) in points.iter().flatten() {
            if x < right || !authored {
                grown.x1 = grown.x1.max(to_i32(up_whole(add(x, keep.right))));
            }
            if y < bottom || !authored {
                grown.y1 = grown.y1.max(to_i32(up_whole(add(y, keep.bottom))));
            }
        }
    }
    grown
}

/// How far right and down the figure is moved, its title aside, so that no line and no label of
/// an edge stands in the margin or padding on the left or at the top. Nothing is moved where an
/// edge has waypoints, which are places on the canvas.
pub(in crate::route) fn short_of_room(
    out: &Out,
    border: Border,
    plans: &[Plan<'_>],
    geometry: &Geometry,
) -> (i32, i32) {
    if plans.iter().any(|p| p.decl.routing.via.is_some()) {
        return (0, 0);
    }
    let points = || geometry.points.iter().flatten().flatten();
    let labels = || {
        out.items
            .iter()
            .filter(|item| item.role == Role::Label && item.edge.is_some())
    };
    let reach = |line: Option<i64>, label: Option<i64>| {
        to_i32(up_whole(
            line.into_iter().chain(label).max().unwrap_or(0).max(0),
        ))
    };
    (
        reach(
            points().map(|&(x, _)| sub(border.left, x)).max(),
            labels()
                .map(|l| sub(border.left, i64::from(l.slot.x0)))
                .max(),
        ),
        reach(
            points().map(|&(_, y)| sub(border.top, y)).max(),
            labels()
                .map(|l| sub(border.top, i64::from(l.slot.y0)))
                .max(),
        ),
    )
}
