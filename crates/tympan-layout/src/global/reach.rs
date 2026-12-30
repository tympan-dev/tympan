//! Where a box stands in the grids above it, and how far it may move there.

use tympan_kernel::Rect;
use tympan_model::figure::{Align, Area, EdgeDecl};
use tympan_model::id::Name;

use super::Axis;
use crate::block::{add, half, sub};
use crate::overrides;
use crate::place::{Measured, MeasuredBox, SizedGrid};

/// The first track an area covers along the axis, and how many.
pub(super) fn span_on(area: &Area, across: bool) -> (usize, usize) {
    if across {
        (area.column, area.columns)
    } else {
        (area.row, area.rows)
    }
}

/// From where to where a rectangle reaches along the axis.
pub(super) fn extent_on(r: Rect, across: bool) -> (i64, i64) {
    if across {
        (i64::from(r.x0), i64::from(r.x1))
    } else {
        (i64::from(r.y0), i64::from(r.y1))
    }
}

/// Whether `b` is allowed to shift for automatic straight-edge or fork springs on `across`.
pub(super) fn movable_for_spring(b: &MeasuredBox<'_>, across: bool) -> bool {
    if b.decl.geometry.offset.is_some() {
        return false;
    }
    let (ax, ay) = overrides::alignment(b.decl);
    let align = if across { ax } else { ay };
    if b.decl.inside.container.is_some() {
        !matches!(align, Some(Align::Start | Align::End))
    } else {
        !overrides::placed(align)
    }
}

/// What one container takes on the way out from a box to its outer area.
fn margins_in(axis: Axis<'_, '_>, area: &Area, sg: &SizedGrid, pb: &MeasuredBox<'_>) -> (i64, i64) {
    let across = axis.across;
    let (tracks, span_total, pad_b, pad_a) = if across {
        (
            &sg.columns,
            sg.width,
            add(sg.inset.left, sg.lanes.left),
            add(sg.inset.right, sg.lanes.right),
        )
    } else {
        let band = axis.given.measured.band(pb, pb.head().1);
        let below = pb.heading_below();
        (
            &sg.rows,
            sg.height,
            add(
                sg.inset.top,
                add(if below { 0 } else { band }, sg.lanes.top),
            ),
            add(
                sg.inset.bottom,
                add(if below { band } else { 0 }, sg.lanes.bottom),
            ),
        )
    };
    let (first, span) = if across {
        (area.column, area.columns)
    } else {
        (area.row, area.rows)
    };
    let last = first.saturating_add(span).saturating_sub(1);
    let t_start = tracks.get(first).map_or(0, |t| i64::from(t.start));
    let t_end = tracks.get(last).map_or(span_total, |t| i64::from(t.end));
    (add(pad_b, t_start), add(pad_a, sub(span_total, t_end)))
}

/// Reachable centre interval `[min_c, max_c]` of `name` inside `outer`'s baseline cell in `grid`
/// without growing `grid` itself.
pub(super) fn reachable_in_grid<'a>(
    axis: Axis<'_, 'a>,
    name: &'a Name,
    outer: &'a Name,
    grid: Option<&'a Name>,
) -> (i64, i64) {
    let Axis { given, across } = axis;
    let measured = given.measured;
    let Some(r) = given.baseline.boxes.get(name).map(|f| f.rect) else {
        return (0, 0);
    };
    let (u0, u1) = extent_on(r, across);
    let u_size = sub(u1, u0);
    let u_center = half(add(u0, u1));

    if name == outer
        && let Some(b) = measured.boxes.get(name)
        && !movable_for_spring(b, across)
    {
        return (u_center, u_center);
    }

    let mut before = 0_i64;
    let mut after = 0_i64;
    let mut cur = name;
    while cur != outer {
        let Some(parent) = measured.figure.parent_of(cur) else {
            break;
        };
        let Some((_, area)) = own_area(measured, cur) else {
            break;
        };
        let Some(sg) = given.sized.get(&Some(parent)) else {
            break;
        };
        let Some(pb) = measured.boxes.get(parent) else {
            break;
        };
        let (taken_before, taken_after) = margins_in(axis, area, sg, pb);
        before = add(before, taken_before);
        after = add(after, taken_after);
        cur = parent;
    }

    let (cell_lo, cell_hi) = outer_bounds(axis, outer, grid);
    let min_c = add(add(cell_lo, before), half(u_size));
    let max_c = sub(sub(cell_hi, after), half(u_size));
    if min_c <= max_c {
        (min_c, max_c)
    } else {
        (min_c, min_c)
    }
}

/// The outer interval `[lo, hi]` that `outer` may occupy in `grid` in the baseline arrangement.
fn outer_bounds<'a>(axis: Axis<'_, 'a>, outer: &'a Name, grid: Option<&'a Name>) -> (i64, i64) {
    let Axis { given, across } = axis;
    let (measured, baseline) = (given.measured, given.baseline);
    let Some(outer_frame) = baseline.boxes.get(outer).map(|f| f.rect) else {
        return (0, 0);
    };
    let (o0, o1) = extent_on(outer_frame, across);
    let Some(outer_box) = measured.boxes.get(outer) else {
        return (o0, o1);
    };
    let (ax, ay) = overrides::alignment(outer_box.decl);
    let align = if across { ax } else { ay };
    if matches!(align, Some(Align::Start | Align::End)) {
        return (o0, o1);
    }
    let Some((_, area)) = own_area(measured, outer) else {
        return (o0, o1);
    };
    let Some(tracks) = baseline.grids.get(&grid.cloned()) else {
        return (o0, o1);
    };
    let list = if across {
        &tracks.columns
    } else {
        &tracks.rows
    };
    let (first, span) = span_on(area, across);
    let last = first.saturating_add(span).saturating_sub(1);
    let start = list.get(first).map_or(o0, |t| i64::from(t.start));
    let end = list.get(last).map_or(o1, |t| i64::from(t.end));
    (start, end)
}

/// Nearest common grid of an edge's two ends and the outer areas holding them.
pub(super) fn common_grid<'a>(
    measured: &Measured<'a>,
    decl: &'a EdgeDecl,
) -> Option<(Option<&'a Name>, &'a Area, &'a Area)> {
    let chain = |name: &'a Name| -> Vec<&'a Name> {
        std::iter::successors(Some(name), |n| measured.figure.parent_of(n)).collect()
    };
    let (from, to) = (&decl.from.value, &decl.to.value);
    let (a, b) = (chain(from), chain(to));
    if a.contains(&to) || b.contains(&from) {
        return None;
    }
    for &outer_a in &a {
        let grid = measured.figure.parent_of(outer_a);
        if let Some(&outer_b) = b.iter().find(|n| measured.figure.parent_of(n) == grid) {
            let &(_, areas) = measured.grids.iter().find(|(c, _)| *c == grid)?;
            let area = |name: &Name| areas.areas.value.areas().iter().find(|a| &a.name == name);
            return Some((grid, area(outer_a)?, area(outer_b)?));
        }
    }
    None
}

pub(super) fn own_area<'a>(
    measured: &Measured<'a>,
    name: &'a Name,
) -> Option<(Option<&'a Name>, &'a Area)> {
    let grid = measured.figure.parent_of(name);
    let &(_, areas) = measured.grids.iter().find(|(c, _)| *c == grid)?;
    let area = areas.areas.value.areas().iter().find(|a| &a.name == name)?;
    Some((grid, area))
}
