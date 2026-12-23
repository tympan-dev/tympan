//! Axis-aligned rectangles in sub-units and the predicates the checker is built from.
//!
//! A rectangle is half-open, `[x0, x1) x [y0, y1)`: two that share only a border do not
//! intersect. Every function is total. Differences saturate, which never happens for admitted
//! coordinates (their differences are at most `2 * COORD_LIMIT = 2^28`).

use crate::COORD_LIMIT;

/// A position in sub-units.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Point {
    /// To the right.
    pub x: i32,
    /// Downwards.
    pub y: i32,
}

/// An axis-aligned rectangle, `[x0, x1) x [y0, y1)`, in sub-units.
///
/// The fields are public so that a scene can be written down directly; [`crate::admit`] refuses
/// a scene holding a malformed one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rect {
    /// Left edge.
    pub x0: i32,
    /// Top edge.
    pub y0: i32,
    /// Right edge, at least `x0`.
    pub x1: i32,
    /// Bottom edge, at least `y0`.
    pub y1: i32,
}

impl Rect {
    /// A well-formed rectangle, or `None` when the sides are out of order or a coordinate is
    /// beyond [`COORD_LIMIT`].
    #[must_use]
    pub fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Option<Rect> {
        let rect = Rect { x0, y0, x1, y1 };
        if in_range(rect) && ordered(rect) {
            Some(rect)
        } else {
            None
        }
    }
}

/// The smaller of two numbers.
fn lesser(a: i32, b: i32) -> i32 {
    if a <= b { a } else { b }
}

/// The larger of two numbers.
fn greater(a: i32, b: i32) -> i32 {
    if a >= b { a } else { b }
}

/// Whether one coordinate has magnitude at most [`COORD_LIMIT`].
fn coord_in_range(v: i32) -> bool {
    let above = v >= -COORD_LIMIT;
    let below = v <= COORD_LIMIT;
    above && below
}

/// Whether all four coordinates are within [`COORD_LIMIT`].
#[must_use]
pub fn in_range(r: Rect) -> bool {
    coord_in_range(r.x0) && coord_in_range(r.y0) && coord_in_range(r.x1) && coord_in_range(r.y1)
}

/// Whether the sides are in order. A zero-width or zero-height rectangle is allowed.
#[must_use]
pub fn ordered(r: Rect) -> bool {
    r.x0 <= r.x1 && r.y0 <= r.y1
}

/// `x1 - x0`.
#[must_use]
pub fn width(r: Rect) -> i32 {
    r.x1.saturating_sub(r.x0)
}

/// `y1 - y0`.
#[must_use]
pub fn height(r: Rect) -> i32 {
    r.y1.saturating_sub(r.y0)
}

/// Whether every side of `inner` is within `outer`; a shared border counts as inside.
#[must_use]
pub fn contains(outer: Rect, inner: Rect) -> bool {
    outer.x0 <= inner.x0 && outer.y0 <= inner.y0 && inner.x1 <= outer.x1 && inner.y1 <= outer.y1
}

/// The common area of two rectangles, or `None` when they share no point. Sharing a border is
/// not intersecting, and a rectangle with no area intersects nothing.
#[must_use]
pub fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let x0 = greater(a.x0, b.x0);
    let y0 = greater(a.y0, b.y0);
    let x1 = lesser(a.x1, b.x1);
    let y1 = lesser(a.y1, b.y1);
    if x0 < x1 && y0 < y1 {
        Some(Rect { x0, y0, x1, y1 })
    } else {
        None
    }
}

/// Whether two rectangles share a point.
#[must_use]
pub fn intersects(a: Rect, b: Rect) -> bool {
    greater(a.x0, b.x0) < lesser(a.x1, b.x1) && greater(a.y0, b.y0) < lesser(a.y1, b.y1)
}

/// The horizontal distance between the nearer sides: zero when they touch, negative when the
/// two overlap horizontally.
#[must_use]
pub fn gap_x(a: Rect, b: Rect) -> i32 {
    greater(b.x0.saturating_sub(a.x1), a.x0.saturating_sub(b.x1))
}

/// The vertical distance between the nearer sides: zero when they touch, negative when the two
/// overlap vertically.
#[must_use]
pub fn gap_y(a: Rect, b: Rect) -> i32 {
    greater(b.y0.saturating_sub(a.y1), a.y0.saturating_sub(b.y1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    #[test]
    fn new_refuses_disorder_and_range() {
        let l = COORD_LIMIT;
        assert_eq!(Rect::new(-l, -l, l, l), Some(r(-l, -l, l, l)));
        assert_eq!(Rect::new(1, 0, 0, 1), None);
        assert_eq!(Rect::new(0, 1, 1, 0), None);
        assert_eq!(Rect::new(0, 0, l + 1, 1), None);
        assert_eq!(Rect::new(0, -l - 1, 1, 1), None);
        assert_eq!(Rect::new(i32::MIN, 0, 0, 1), None);
        assert_eq!(Rect::new(3, 3, 3, 3), Some(r(3, 3, 3, 3)));
    }

    #[test]
    fn touching_is_not_intersecting() {
        let a = r(0, 0, 10, 10);
        assert!(!intersects(a, r(10, 0, 20, 10)));
        assert!(!intersects(a, r(0, 10, 10, 20)));
        assert!(intersects(a, r(9, 9, 20, 20)));
        assert_eq!(gap_x(a, r(10, 0, 20, 10)), 0);
        assert_eq!(gap_y(a, r(0, 13, 10, 20)), 3);
        assert_eq!(gap_x(a, r(7, 0, 20, 10)), -3);
    }

    #[test]
    fn a_rect_without_area_intersects_nothing() {
        let a = r(0, 0, 10, 10);
        assert!(!intersects(a, r(5, 5, 5, 8)));
        assert_eq!(intersection(a, r(5, 5, 8, 5)), None);
        assert!(contains(a, r(5, 5, 5, 8)));
    }

    #[test]
    fn a_shared_border_is_inside() {
        let a = r(0, 0, 10, 10);
        assert!(contains(a, a));
        assert!(!contains(a, r(0, 0, 11, 10)));
        assert!(!contains(a, r(0, -1, 10, 10)));
    }

    #[test]
    fn extremes_do_not_wrap() {
        let l = COORD_LIMIT;
        assert_eq!(width(r(-l, 0, l, 0)), 1 << 28);
        assert_eq!(height(r(0, -l, 0, l)), 1 << 28);
        assert_eq!(gap_x(r(-l, 0, -l, 1), r(l, 0, l, 1)), 1 << 28);
        let wild = r(i32::MIN, i32::MIN, i32::MAX, i32::MAX);
        assert_eq!(width(wild), i32::MAX);
        assert!(contains(wild, r(0, 0, 1, 1)));
    }
}
