//! Small geometry shared by the figure, the kit, text outlines and the drawing. Rectangles are
//! [`tympan_kernel::Rect`] ([kernel RFC, "Types"]).
//!
//! [kernel RFC, "Types"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#types

/// The kernel's rectangle, so that a stage needs only the model to build one.
pub use tympan_kernel::Rect;

/// A position, or a displacement ([kernel RFC, "Numbers"]): sub-units, except in a glyph
/// outline, where it is in font units.
///
/// [kernel RFC, "Numbers"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#numbers
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Point {
    /// To the right.
    pub x: i32,
    /// Downwards; upwards in a glyph outline.
    pub y: i32,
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
