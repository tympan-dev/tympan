//! The display list export turns into SVG and PNG ([export RFC, "Design and boundaries"]).
//!
//! Coordinates are sub-units from the canvas's top left corner. A drawing snapped for a raster
//! is the same type with a device pixel as its unit: 1024 to a pixel.
//!
//! [export RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#design-and-boundaries

use crate::border::Broken;
use crate::outline::BoxShape;
use std::ops::Range;

use tympan_kernel::Rect;

use crate::geom::Point;
use crate::head::{HeadKind, HeadSize};

mod crossings;
mod route;

use crate::kit::{Rgb8, Shape, Stroke};
use crate::text::Line as Shaped;
pub use crossings::{apply_crossings, clear_crossings, has_crossings};
pub(crate) use route::fitted;
pub use route::{Bend, Dash, Stem, Stretch, bends, cut_stretches, dashes, parted};

/// The paper gap left on each side of a foreground stroke at a route crossing or container-border
/// crossing: `2.5` scene units in sub-units ([the look RFC]).
///
/// [the look RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-look.md
pub const CROSSING_GAP: i32 = 2560;

/// What one entry paints ([export RFC, "Design and boundaries"]).
///
/// [export RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#design-and-boundaries
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OpKind {
    /// A box or container, with rounded corners.
    Rect {
        /// The box.
        rect: Rect,
        /// Corner radius.
        radius: i32,
        /// Its inside.
        fill: Option<Rgb8>,
        /// Its border, **inside** `rect`.
        stroke: Option<Stroke<Rgb8>>,
        /// The pattern of a border that is not solid; [`crate::border::ring`] says what is
        /// painted, over an inside that then reaches to `rect`.
        dash: Option<Broken>,
        /// Cutout rectangles along the border where routes cross it.
        gaps: Vec<Rect>,
    },
    /// A box that is not drawn as its rectangle: [`BoxShape::painted`] says what is painted.
    Outline {
        /// The box; the outline lies inside it.
        rect: Rect,
        /// Its outline.
        shape: BoxShape,
        /// One unit of the figure in the sub-units of this drawing.
        unit: i32,
        /// Corner radius, used by outlines with rounded corners (`Document`, `Person`).
        radius: i32,
        /// Its inside.
        fill: Rgb8,
        /// Its border.
        stroke: Option<Stroke<Rgb8>>,
        /// The pattern of a border that is not solid.
        dash: Option<Broken>,
    },
    /// An edge's line: orthogonal legs with rounded bends. Leg `i`, from `points[i]` to
    /// `points[i + 1]`, is the segment item `item + i`; after the legs comes one mark item for
    /// each bend that [`bends`] finds, holding [`Bend::ink`]. The line stops at the base of
    /// its arrowhead.
    Route {
        /// The corners, ends included.
        points: Vec<Point>,
        /// Radius of the bends, before [`bends`] clamps it.
        radius: i32,
        /// Stroke width, centred on the points.
        width: i32,
        /// Its colour.
        color: Rgb8,
        /// The pattern of a line that is not solid; [`dashes`] says what is painted.
        dash: Option<Dash>,
        /// Where it is painted in another colour.
        stem: Option<Stem>,
        /// Cutout rectangles along straight legs where later routes cross this one.
        gaps: Vec<Rect>,
    },
    /// A certified curved or straight-angled route made of exact [`tympan_kernel::CurvePiece`]s
    /// (`#428`). Each piece corresponds to one segment item starting at `Op.item`.
    Curve {
        /// Ordered curve pieces (lines, quadratics, cubics).
        pieces: Vec<tympan_kernel::CurvePiece>,
        /// Stroke width, centred on the curve.
        width: i32,
        /// Its colour.
        color: Rgb8,
        /// Optional dash pattern (`~>`).
        dash: Option<Dash>,
    },
    /// An arrowhead that is not the filled triangle.
    Head {
        /// Which head.
        kind: HeadKind,
        /// Where it points: the border of the box.
        tip: Point,
        /// The direction its line arrives in: one of the two is zero, the other 1 or -1.
        direction: (i32, i32),
        /// Its box.
        size: HeadSize,
        /// Its colour.
        color: Rgb8,
    },
    /// A filled triangle: an arrowhead.
    Polygon {
        /// The corners.
        points: Vec<Point>,
        /// Its colour.
        fill: Rgb8,
    },
    /// The filled area of a chart, between two edges that share their ends' x. Snapping scales it
    /// with the data, as a [`OpKind::Line`]; its upright sides go to whole pixels.
    Area {
        /// The values, from left to right.
        upper: Vec<Point>,
        /// What the area stands on, from left to right.
        lower: Vec<Point>,
        /// Its colour.
        fill: Rgb8,
        /// What it is part of: the number of its series.
        group: usize,
    },
    /// One line of text.
    Glyphs {
        /// The shaped line.
        line: Shaped,
        /// The start of the baseline.
        origin: Point,
        /// Its colour.
        color: Rgb8,
    },
    /// A level or upright stroke of a chart's furniture, with butt ends: snapping puts its
    /// sides on pixel edges.
    Rule {
        /// One end.
        from: Point,
        /// The other.
        to: Point,
        /// Stroke width, centred.
        width: i32,
        /// Its colour.
        color: Rgb8,
        /// What it is part of: one number for a series, a set of gridlines or a mark.
        group: usize,
        /// The pattern of a rule that is not solid, as of a route.
        dash: Option<Dash>,
    },
    /// A line through data, with round joins and ends. Snapping scales its points and never
    /// moves them to a pixel.
    Line {
        /// The points, in order.
        points: Vec<Point>,
        /// Stroke width, centred.
        width: i32,
        /// Its colour.
        color: Rgb8,
        /// What it is part of: one number for a series, a set of gridlines or a mark.
        group: usize,
    },
    /// A round point of a chart.
    Dot {
        /// Its centre.
        centre: Point,
        /// Its radius.
        radius: i32,
        /// Its colour.
        color: Rgb8,
        /// What it is part of: one number for a series, a set of gridlines or a mark.
        group: usize,
    },
    /// A kit symbol with its colours resolved.
    Symbol {
        /// Where the symbol's origin is.
        origin: Point,
        /// Painted in order, relative to `origin`.
        shapes: Vec<Shape<Rgb8>>,
    },
}

/// One entry, tied to the item it draws ([export RFC, "Design and boundaries"]; [architecture
/// RFC, "Proof obligations"], the pixel audit).
///
/// [export RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#design-and-boundaries
/// [architecture RFC, "Proof obligations"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#proof-obligations
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Op {
    /// The index of the kernel item whose rectangle holds this ink; for a route, of its first
    /// leg.
    pub item: usize,
    /// Whether this paint only parts what is under it from what comes after: paper round a point,
    /// or where a line is broken. It is in [`Drawing::background`], and where the paper is left
    /// out it is not painted but cuts out what is under it, so that the ground shows there
    /// ([export RFC, "Without the paper"]).
    ///
    /// [export RFC, "Without the paper"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#without-the-paper
    pub parts: bool,
    /// What is painted.
    pub kind: OpKind,
}

impl Op {
    /// The items whose rectangles together hold this entry's ink: one, or one per leg and
    /// one per bend of a route.
    #[must_use]
    pub fn items(&self) -> Range<usize> {
        let count = match &self.kind {
            OpKind::Route {
                points,
                radius,
                width,
                ..
            } => points
                .len()
                .saturating_sub(1)
                .saturating_add(bends(points, *radius, *width).iter().flatten().count()),
            OpKind::Curve { .. }
            | OpKind::Rect { .. }
            | OpKind::Outline { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Head { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Symbol { .. } => 1,
        };
        self.item..self.item.saturating_add(count)
    }
}

/// The outline of an [`OpKind::Area`]: along the values and back along what they stand on.
#[must_use]
pub fn area_outline(upper: &[Point], lower: &[Point]) -> Vec<Point> {
    upper.iter().chain(lower.iter().rev()).copied().collect()
}

/// The display list of one figure ([export RFC, "Design and boundaries"]).
///
/// [export RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#design-and-boundaries
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Drawing {
    /// Canvas width.
    pub width: i32,
    /// Canvas height.
    pub height: i32,
    /// The paper, painted over the whole canvas first.
    pub background: Rgb8,
    /// Painted in order.
    pub ops: Vec<Op>,
}

/// Half of a length, rounded down.
fn half(length: i32) -> i32 {
    length.checked_div(2).unwrap_or(0)
}
