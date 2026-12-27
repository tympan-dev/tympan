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
use crate::kit::{Rgb8, Shape, Stroke};
use crate::text::Line as Shaped;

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
            OpKind::Rect { .. }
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

/// Where a route runs together with another of a different colour, and what that stretch is
/// painted in. Paint only: the line and its items are as without it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stem {
    /// Where the colour changes, on a straight part of the route.
    pub until: Point,
    /// Whether the shared stretch runs from `until` to the end of the route, else from its
    /// start to `until`.
    pub at_end: bool,
    /// The colour of the shared stretch.
    pub color: Rgb8,
}

/// The two paints of a route with a stem, as the stretches of each: first those in the route's
/// own colour, then those in the stem's, to be painted over them. `stretches` are the whole
/// route's ([`dashes`], or the route as one piece), so dashes run on across the change of
/// colour. The route's own paint reaches `overlap` into the stem, so that no seam shows, without
/// reaching into a bend behind `stem.until`.
#[must_use]
pub fn parted(
    points: &[Point],
    stretches: &[Stretch],
    stem: Stem,
    overlap: i32,
) -> (Vec<Stretch>, Vec<Stretch>) {
    let cut = travelled(points, stem.until);
    let by = i64::from(overlap);
    let (low_limit, high_limit) = straight_bounds(points, stretches, cut);
    let (own, shared) = if stem.at_end {
        (
            (i64::MIN, cut.saturating_add(by).min(high_limit)),
            (cut, i64::MAX),
        )
    } else {
        (
            (cut.saturating_sub(by).max(low_limit), i64::MAX),
            (i64::MIN, cut),
        )
    };
    let clip = |range| {
        stretches
            .iter()
            .filter_map(|s| clipped(points, s, range))
            .collect()
    };
    (clip(own), clip(shared))
}

/// The straight stretch around `cut` that holds no bend: `own`'s overlap stays inside it so
/// that it never pokes out behind a rounded corner painted by the stem.
fn straight_bounds(points: &[Point], stretches: &[Stretch], cut: i64) -> (i64, i64) {
    let mut low = i64::MIN;
    let mut high = i64::MAX;
    for stretch in stretches {
        for bend in stretch.bends.iter().flatten() {
            let enter = travelled(points, bend.enter);
            let leave = travelled(points, bend.leave);
            let (start, end) = (enter.min(leave), enter.max(leave));
            if end <= cut {
                low = low.max(end);
            }
            if start >= cut {
                high = high.min(start);
            }
        }
    }
    (low, high)
}

/// How far along a route a point on one of its legs is.
fn travelled(points: &[Point], at: Point) -> i64 {
    let mut before = 0_i64;
    for (&from, &to) in points.iter().zip(points.iter().skip(1)) {
        let length = distance(from, to);
        if distance(from, at).saturating_add(distance(at, to)) == length {
            return before.saturating_add(distance(from, at));
        }
        before = before.saturating_add(length);
    }
    before
}

fn distance(a: Point, b: Point) -> i64 {
    let across = i64::from(a.x)
        .saturating_sub(i64::from(b.x))
        .saturating_abs();
    let down = i64::from(a.y)
        .saturating_sub(i64::from(b.y))
        .saturating_abs();
    across.saturating_add(down)
}

/// The part of a stretch between two distances along its route. A corner and its bend are kept
/// with the part that holds the corner.
fn clipped(route: &[Point], stretch: &Stretch, (low, high): (i64, i64)) -> Option<Stretch> {
    let mut points = Vec::new();
    let mut bends = Vec::new();
    let marks: Vec<i64> = stretch
        .points
        .iter()
        .map(|&p| travelled(route, p))
        .collect();
    let at = |from: Point, to: Point, from_mark: i64, mark: i64| {
        let step = i32::try_from(mark.saturating_sub(from_mark)).unwrap_or(0);
        Point {
            x: from
                .x
                .saturating_add(to.x.saturating_sub(from.x).signum().saturating_mul(step)),
            y: from
                .y
                .saturating_add(to.y.saturating_sub(from.y).signum().saturating_mul(step)),
        }
    };
    let pairs = stretch.points.iter().zip(stretch.points.iter().skip(1));
    let spans = marks.iter().zip(marks.iter().skip(1));
    for (i, ((&from, &to), (&a, &b))) in pairs.zip(spans).enumerate() {
        let (start, end) = (a.max(low), b.min(high));
        if start >= end {
            continue;
        }
        if points.is_empty() {
            points.push(at(from, to, a, start));
        }
        points.push(at(from, to, a, end));
        // The corner this leg ends at, when the part goes on through it.
        if b < high && i.saturating_add(2) < stretch.points.len() {
            bends.push(stretch.bends.get(i).copied().flatten());
        }
    }
    bends.truncate(points.len().saturating_sub(2));
    (points.len() > 1).then_some(Stretch { points, bends })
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

/// The pattern of a dashed or dotted line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dash {
    /// The length of a dash.
    pub on: i32,
    /// The length of a gap, before it is fitted.
    pub off: i32,
    /// Dash ends fall on multiples of this: 1, or a device pixel of a snapped drawing.
    pub grid: i32,
}

/// One unbroken piece of a dashed line: drawn as a route of these points with these bends.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stretch {
    /// Its corners, ends included.
    pub points: Vec<Point>,
    /// The bend at each inner corner, as in [`bends`].
    pub bends: Vec<Option<Bend>>,
}

/// The pieces of a dashed line. Its ends and bends are always painted: each bend is solid, and
/// each straight run between ends and bends starts and finishes with a dash, the gaps fitted
/// between them. A run too short for dash, gap, dash is solid.
#[must_use]
pub fn dashes(points: &[Point], radius: i32, width: i32, dash: Dash) -> Vec<Stretch> {
    let turns = bends(points, radius, width);
    let mut all = Vec::new();
    let Some(&first) = points.first() else {
        return all;
    };
    // The piece being built: it runs on through corners.
    let mut open = Stretch {
        points: vec![first],
        bends: Vec::new(),
    };
    let mut from = first;
    let legs = points.len().saturating_sub(1);
    for (i, &corner) in points.iter().skip(1).enumerate() {
        let last = i.saturating_add(1) == legs;
        let bend = if last {
            None
        } else {
            turns.get(i).copied().flatten()
        };
        let to = bend.map_or(corner, |b| b.enter);
        for (start, end) in gaps(from, to, dash) {
            open.points.push(start);
            all.push(open);
            open = Stretch {
                points: vec![end],
                bends: Vec::new(),
            };
        }
        if last {
            open.points.push(to);
        } else {
            open.points.push(corner);
            open.bends.push(bend);
        }
        from = bend.map_or(corner, |b| b.leave);
    }
    all.push(open);
    all
}

/// The gaps of one straight run, each as where the dash before it ends and the next starts.
fn gaps(from: Point, to: Point, dash: Dash) -> Vec<(Point, Point)> {
    let Some((dx, dy, length)) = leg(from, to) else {
        return Vec::new();
    };
    let grid = i64::from(dash.grid.max(1));
    // A distance from `from`, on the grid.
    let at = |d: i64| {
        let d = d
            .saturating_add(grid >> 1)
            .checked_div(grid)
            .unwrap_or(0)
            .saturating_mul(grid);
        let d = i32::try_from(d).unwrap_or(0);
        Point {
            x: from.x.saturating_add(dx.saturating_mul(d)),
            y: from.y.saturating_add(dy.saturating_mul(d)),
        }
    };
    fitted(i64::from(length), dash)
        .into_iter()
        .map(|(before, after)| (at(before), at(after)))
        .collect()
}

/// The gaps of a run of this length that starts and finishes with a dash, each as the distances
/// at which it starts and ends, before they are put on the grid: none when the run is too short.
pub(crate) fn fitted(length: i64, dash: Dash) -> Vec<(i64, i64)> {
    let (on, off) = (i64::from(dash.on), i64::from(dash.off));
    if on <= 0 || off <= 0 || length < on.saturating_mul(2).saturating_add(off) {
        return Vec::new();
    }
    let pitch = on.saturating_add(off);
    // The number of dashes that comes nearest to the pattern's own gap.
    let count = length
        .saturating_add(off)
        .saturating_add(pitch >> 1)
        .checked_div(pitch)
        .unwrap_or(0)
        .max(2);
    let between = count.saturating_sub(1);
    let room = length.saturating_sub(count.saturating_mul(on));
    if room < between.saturating_mul(i64::from(dash.grid.max(1))) {
        return Vec::new();
    }
    (0..between)
        .map(|n| {
            let dashes = n.saturating_add(1).saturating_mul(on);
            let gaps = |n: i64| {
                let share = n.saturating_mul(room).checked_div(between).unwrap_or(0);
                share.saturating_add(dashes)
            };
            (gaps(n), gaps(n.saturating_add(1)))
        })
        .collect()
}

/// Half of a length, rounded down.
fn half(length: i32) -> i32 {
    length.checked_div(2).unwrap_or(0)
}
