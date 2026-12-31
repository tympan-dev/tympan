//! Small geometry shared by the figure, the kit, text outlines and the drawing. Rectangles are
//! [`tympan_kernel::Rect`] ([kernel RFC, "Types"]).
//!
//! [kernel RFC, "Types"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#types

/// The kernel's rectangle, so that a stage needs only the model to build one.
pub use tympan_kernel::Rect;

/// The kernel's position: sub-units, except in a glyph outline, where it is in font units.
pub use tympan_kernel::Point;

/// The smallest rectangle containing both.
#[must_use]
pub fn union(a: Rect, b: Rect) -> Rect {
    Rect {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    }
}

/// Room on the four sides of a rectangle ([source and kit RFC, "Overrides" and "A kit"]).
///
/// [source and kit RFC, "Overrides" and "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Insets {
    /// Above.
    pub top: i32,
    /// To the right.
    pub right: i32,
    /// Below.
    pub bottom: i32,
    /// To the left.
    pub left: i32,
}

impl Insets {
    /// The paddings that keep a box's content off a round corner of `radius` under a border of
    /// `stroke`, painted inside the box: `None` when these already do, else these with every
    /// side that is short raised, in whole units, to the least that does on both sides of a
    /// corner.
    ///
    /// The inside of the border is round with radius `radius - stroke`, and the content's corner
    /// stands a side's padding in from each of its two edges; it has to be inside that round.
    #[must_use]
    pub fn past_corner(self, radius: i32, stroke: i32) -> Option<Insets> {
        let inner = i64::from(radius.saturating_sub(stroke.max(0)).max(0));
        let square = inner.saturating_mul(inner);
        let crosses = |x: i32, y: i32| {
            let out = |side: i32| inner.saturating_sub(i64::from(side.max(0))).max(0);
            let (dx, dy) = (out(x), out(y));
            dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy)) > square
        };
        // Where the diagonal meets the round, rounded up to a whole unit.
        let short = inner.saturating_sub((square >> 1).isqrt());
        let least = i32::try_from(short.saturating_add(1023) >> 10 << 10).unwrap_or(i32::MAX);
        let (top, right) = (self.top, self.right);
        let (bottom, left) = (self.bottom, self.left);
        let corners = [
            crosses(left, top),
            crosses(right, top),
            crosses(right, bottom),
            crosses(left, bottom),
        ];
        let [tl, tr, br, bl] = corners;
        let raised = |side: i32, short: bool| if short { side.max(least) } else { side };
        corners.contains(&true).then(|| Insets {
            top: raised(top, tl || tr),
            right: raised(right, tr || br),
            bottom: raised(bottom, br || bl),
            left: raised(left, bl || tl),
        })
    }

    /// Written as a kit or a figure writes four sides, each in whole units, rounded up.
    #[must_use]
    pub fn written(self) -> String {
        let units = |side: i32| side.saturating_add(1023) >> 10;
        format!(
            "[{}, {}, {}, {}]",
            units(self.top),
            units(self.right),
            units(self.bottom),
            units(self.left)
        )
    }
}

/// One step of a path, for glyph outlines and symbol shapes ([export RFC, "SVG"]; [source and
/// kit RFC, "A kit"]). Basic shapes, groups and transforms are flattened into these.
///
/// [export RFC, "SVG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#svg
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathCommand {
    /// Start a contour.
    MoveTo(Point),
    /// A straight line.
    LineTo(Point),
    /// A quadratic curve: control point, end.
    QuadTo(Point, Point),
    /// A cubic curve: two control points, end.
    CubicTo(Point, Point, Point),
    /// Close the contour.
    Close,
}

#[cfg(test)]
mod corner_tests {
    use super::Insets;

    fn sides(top: i32, right: i32, bottom: i32, left: i32) -> Insets {
        let units = |v: i32| v.saturating_mul(1024);
        Insets {
            top: units(top),
            right: units(right),
            bottom: units(bottom),
            left: units(left),
        }
    }

    /// Radius 39 inside a border of 10 leaves a round of 29, which the diagonal meets 8.5 in.
    #[test]
    fn the_least_padding_is_where_the_diagonal_meets_the_round() {
        let past = |p: Insets| p.past_corner(39 * 1024, 10 * 1024);
        assert_eq!(past(sides(9, 9, 9, 9)), None);
        assert_eq!(past(sides(8, 8, 8, 8)), Some(sides(9, 9, 9, 9)));
        // Only the sides of a corner that crosses are raised.
        assert_eq!(past(sides(30, 30, 0, 30)), None);
        assert_eq!(past(sides(9, 9, 0, 0)), Some(sides(9, 9, 9, 9)));
        assert_eq!(past(sides(30, 0, 0, 30)), Some(sides(30, 9, 9, 30)));
        // No round inside the border, no padding to ask.
        assert_eq!(sides(0, 0, 0, 0).past_corner(4096, 4096), None);
    }
}
