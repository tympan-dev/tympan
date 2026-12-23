//! The display list export turns into SVG and PNG ([export RFC, "Design and boundaries"]).
//!
//! Coordinates are sub-units from the canvas's top left corner. A drawing snapped for a raster
//! is the same type with a device pixel as its unit: 1024 to a pixel.
//!
//! [export RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#design-and-boundaries

use std::ops::Range;

use tympan_kernel::Rect;

use crate::geom::Point;
use crate::kit::{Rgb8, Shape, Stroke};
use crate::text::Run;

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
    },
    /// An arrowhead.
    Polygon {
        /// The corners.
        points: Vec<Point>,
        /// Its colour.
        fill: Rgb8,
    },
    /// One line of text.
    Glyphs {
        /// The shaped line.
        run: Run,
        /// The start of the baseline.
        origin: Point,
        /// Its colour.
        color: Rgb8,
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
            OpKind::Rect { .. }
            | OpKind::Polygon { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Symbol { .. } => 1,
        };
        self.item..self.item.saturating_add(count)
    }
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

/// A rounded corner of a route: a quarter circle from `enter`, on the leg before the corner, to
/// `leave`, on the leg after it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bend {
    /// Where the leg before the corner ends.
    pub enter: Point,
    /// Where the leg after the corner starts.
    pub leave: Point,
    /// The radius drawn, at least 1.
    pub radius: i32,
    /// Whether the route turns clockwise here.
    pub clockwise: bool,
    /// What holds the bend's ink: from the far side of the corner square to `enter` and
    /// `leave`. The curve leaves the two legs on the inner side of the turn, so the bend is a
    /// mark item of its own ([kernel RFC, "The segment convention"]).
    ///
    /// [kernel RFC, "The segment convention"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#the-segment-convention
    pub ink: Rect,
}

/// The bend at each inner point of a route, `None` where the line stays sharp or does not turn.
/// The radius is at most half of each adjoining leg, so two bends never share any of one.
/// Layout checks these bends and export draws them.
#[must_use]
pub fn bends(points: &[Point], radius: i32, width: i32) -> Vec<Option<Bend>> {
    points
        .iter()
        .zip(points.iter().skip(1))
        .zip(points.iter().skip(2))
        .map(|((before, corner), after)| bend(*before, *corner, *after, radius, width))
        .collect()
}

fn bend(before: Point, corner: Point, after: Point, radius: i32, width: i32) -> Option<Bend> {
    let (ix, iy, length_in) = leg(before, corner)?;
    let (ox, oy, length_out) = leg(corner, after)?;
    let turn = ix.saturating_mul(oy).saturating_sub(iy.saturating_mul(ox));
    let radius = radius.min(half(length_in)).min(half(length_out));
    if turn == 0 || radius <= 0 {
        return None;
    }
    let along = |dx: i32, dy: i32| Point {
        x: corner.x.saturating_add(dx.saturating_mul(radius)),
        y: corner.y.saturating_add(dy.saturating_mul(radius)),
    };
    let enter = along(ix.saturating_neg(), iy.saturating_neg());
    let leave = along(ox, oy);
    // The corner square, as the two legs share it, and the ends of the curve.
    let low = half(width.max(0));
    let high = width.max(0).saturating_sub(low);
    let ink = Rect::new(
        corner.x.saturating_sub(low).min(enter.x).min(leave.x),
        corner.y.saturating_sub(low).min(enter.y).min(leave.y),
        corner.x.saturating_add(high).max(enter.x).max(leave.x),
        corner.y.saturating_add(high).max(enter.y).max(leave.y),
    )?;
    Some(Bend {
        enter,
        leave,
        radius,
        clockwise: turn > 0,
        ink,
    })
}

/// The direction and length of a horizontal or vertical leg; `None` for any other.
fn leg(from: Point, to: Point) -> Option<(i32, i32, i32)> {
    let dx = to.x.saturating_sub(from.x);
    let dy = to.y.saturating_sub(from.y);
    match (dx, dy) {
        (0, 0) => None,
        (_, 0) => Some((dx.signum(), 0, dx.saturating_abs())),
        (0, _) => Some((0, dy.signum(), dy.saturating_abs())),
        (_, _) => None,
    }
}

/// Half of a length, rounded down.
fn half(length: i32) -> i32 {
    length.checked_div(2).unwrap_or(0)
}
