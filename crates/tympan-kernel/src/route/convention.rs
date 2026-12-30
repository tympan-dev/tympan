//! What the segment convention reads from rectangles: which way a segment runs, where its ends
//! are, and whether two segments form a corner or cross.

use crate::geom::{self, Rect};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Axis {
    Across,
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    Low,
    High,
}

/// Whether one segment runs across, the other down, and each goes on past the other, on both
/// sides, by at least its own width. Anything less reads as a junction.
pub(super) fn cross(a: Rect, b: Rect) -> bool {
    crosses(a, b) || crosses(b, a)
}

fn crosses(across: Rect, down: Rect) -> bool {
    matches!(axis(across), Some(Axis::Across))
        && matches!(axis(down), Some(Axis::Down))
        && goes_past(across.x0, across.x1, down.x0, down.x1, geom::height(across))
        && goes_past(down.y0, down.y1, across.y0, across.y1, geom::width(down))
}

/// Whether `[low, high)` reaches at least `by` beyond `[from, to)` on both sides.
fn goes_past(low: i32, high: i32, from: i32, to: i32, by: i32) -> bool {
    from.saturating_sub(low) >= by && high.saturating_sub(to) >= by
}

/// Whether `segment` joins `neighbour` at its `end`.
pub(super) fn is_joined_at(segment: Rect, end: End, neighbour: Option<Rect>) -> bool {
    if let Some(other) = neighbour
        && join(segment, other)
    {
        match (axis(segment), end) {
            (Some(Axis::Across), End::Low) => other.x0 == segment.x0,
            (Some(Axis::Across), End::High) => other.x1 == segment.x1,
            (Some(Axis::Down), End::Low) => other.y0 == segment.y0,
            (Some(Axis::Down), End::High) => other.y1 == segment.y1,
            (None, _) => false,
        }
    } else {
        false
    }
}

/// Whether the whole of one end of `segment` lies on a side of `boxed`: from outside, or with
/// `inside_too` (the box is an ancestor of the other endpoint) also from inside. A shared corner
/// point, or an end that reaches past the side, is not enough.
pub(super) fn end_on(segment: Rect, end: End, boxed: Rect, inside_too: bool) -> bool {
    match axis(segment) {
        Some(Axis::Across) => across_end_on(segment, end, boxed, inside_too),
        Some(Axis::Down) => across_end_on(transposed(segment), end, transposed(boxed), inside_too),
        None => false,
    }
}

fn across_end_on(segment: Rect, end: End, boxed: Rect, inside_too: bool) -> bool {
    let (at, outer, inner) = match end {
        End::Low => (segment.x0, boxed.x1, boxed.x0),
        End::High => (segment.x1, boxed.x0, boxed.x1),
    };
    let beside = boxed.y0 <= segment.y0 && segment.y1 <= boxed.y1;
    let on_a_side = at == outer || (inside_too && at == inner);
    boxed.x0 < boxed.x1 && beside && on_a_side
}

fn transposed(r: Rect) -> Rect {
    Rect {
        x0: r.y0,
        y0: r.x0,
        x1: r.y1,
        y1: r.x1,
    }
}

/// The direction of a segment, or `None` for a square or a rectangle without area.
pub(super) fn axis(r: Rect) -> Option<Axis> {
    let width = geom::width(r);
    let height = geom::height(r);
    if height > 0 && width > height {
        Some(Axis::Across)
    } else if width > 0 && height > width {
        Some(Axis::Down)
    } else {
        None
    }
}

/// Whether two segments form a corner.
pub(super) fn join(a: Rect, b: Rect) -> bool {
    corner(a, b) || corner(b, a)
}

/// Whether a segment across and a segment down, of one width, share exactly the square of that
/// width at an end of each.
fn corner(across: Rect, down: Rect) -> bool {
    let width = geom::height(across);
    if matches!(axis(across), Some(Axis::Across))
        && matches!(axis(down), Some(Axis::Down))
        && geom::width(down) == width
        && let Some(common) = geom::intersection(across, down)
    {
        // Each test is a function of its own: a `bool` bound with `let` to a `||` or `&&` of
        // comparisons does not translate (`AGENTS.md`, hard rule 3).
        let square = is_square(common, width);
        let ends_across = either_same(common.x0, across.x0, common.x1, across.x1);
        let ends_down = either_same(common.y0, down.y0, common.y1, down.y1);
        square && ends_across && ends_down
    } else {
        false
    }
}

fn is_square(r: Rect, side: i32) -> bool {
    geom::width(r) == side && geom::height(r) == side
}

/// Whether `a` is `b` or `c` is `d`.
fn either_same(a: i32, b: i32, c: i32, d: i32) -> bool {
    a == b || c == d
}
