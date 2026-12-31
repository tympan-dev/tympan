//! A curve and its heads, moved on the pixel grid to where what they join went.

use tympan_kernel::snap::snap_span;
use tympan_kernel::{Curve, CurveKind, CurvePiece, Head};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::geom::{Point, Rect, union};
use tympan_model::head::HeadSize;

use super::PIXEL;
use super::scale::Scale;

pub(super) fn plus(p: Point, by: (i32, i32)) -> Point {
    Point {
        x: p.x.saturating_add(by.0),
        y: p.y.saturating_add(by.1),
    }
}

pub(super) fn from_to(a: Point, b: Point) -> (i32, i32) {
    (b.x.saturating_sub(a.x), b.y.saturating_sub(a.y))
}

/// The ends and the control points of a piece.
fn corners_mut(piece: &mut CurvePiece) -> impl Iterator<Item = &mut Point> {
    let (one, two) = match &mut piece.kind {
        CurveKind::Line => (None, None),
        CurveKind::Quad { ctrl } => (Some(ctrl), None),
        CurveKind::Cubic { c1, c2 } => (Some(c1), Some(c2)),
    };
    [Some(&mut piece.p0), one, two, Some(&mut piece.p3)]
        .into_iter()
        .flatten()
}

fn corners(piece: &CurvePiece) -> Vec<Point> {
    corners_mut(&mut piece.clone()).map(|p| *p).collect()
}

/// The parts a piece of a curve is measured in, which put the control points of a cubic and of a
/// quadratic piece at whole numbers.
const SHARES: i32 = 6;

/// The number `part` of `whole` equal steps from `a` to `b`, to the nearest unit.
fn between(a: i32, b: i32, (part, whole): (i32, i32)) -> i32 {
    let whole = i64::from(whole.max(1));
    let way = i64::from(b).saturating_sub(i64::from(a));
    let into = way
        .saturating_mul(i64::from(part))
        .saturating_mul(2)
        .saturating_add(whole)
        .div_euclid(whole.saturating_mul(2));
    a.saturating_add(i32::try_from(into).unwrap_or(0))
}

/// The two contacts of a curve in the figure and on the grid.
pub(super) struct Moved<'a> {
    pub(super) scale: &'a Scale,
    pub(super) start: (Point, Point),
    pub(super) end: (Point, Point),
    /// Whether both its ends may go along the side they are on: in a head, on the side of a box
    /// that is drawn as its rectangle, or at words.
    pub(super) rule: bool,
}

impl Moved<'_> {
    /// How far a contact is from where scaling alone puts it.
    fn by(&self, (was, now): (Point, Point)) -> (i32, i32) {
        from_to(self.scale.near_point(was), now)
    }

    /// A line that runs along an axis from end to end is a rule, and its sides go to pixel edges
    /// as a rule's do.
    fn as_rule(&self, op: &mut Op, was: &Op) {
        let (
            OpKind::Curve { pieces, .. },
            OpKind::Curve {
                pieces: old, width, ..
            },
        ) = (&mut op.kind, &was.kind)
        else {
            return;
        };
        let Some(first) = old.first().map(|piece| piece.p0) else {
            return;
        };
        let centre = |c: i32| {
            let (low, high) = snap_span(c, *width, &self.scale.ratio);
            low.saturating_mul(PIXEL)
                .midpoint(high.saturating_mul(PIXEL))
        };
        let all =
            |at: fn(&Point) -> i32| old.iter().flat_map(corners).all(|p| at(&p) == at(&first));
        let points = pieces.iter_mut().flat_map(corners_mut);
        if all(|p| p.x) {
            let x = centre(first.x);
            points.for_each(|p| p.x = x);
        } else if all(|p| p.y) {
            let y = centre(first.y);
            points.for_each(|p| p.y = y);
        }
    }

    /// Moves each end by what its contact moved, and what is between them by a share of both that
    /// goes evenly from the one to the other. So a line that is level stays level, and a smooth one
    /// smooth, where moving the ends alone would bend it there.
    pub(super) fn curve(&self, op: &mut Op, was: &Op) {
        let OpKind::Curve { pieces, .. } = &mut op.kind else {
            return;
        };
        let (at_start, at_end) = (self.by(self.start), self.by(self.end));
        let steps = i32::try_from(pieces.len()).map_or(i32::MAX, |n| n.saturating_mul(SHARES));
        for (n, piece) in (0_i32..).zip(pieces.iter_mut()) {
            let first = n.saturating_mul(SHARES);
            let shift = |p: &mut Point, share: i32| {
                let way = (first.saturating_add(share), steps);
                *p = plus(
                    *p,
                    (
                        between(at_start.0, at_end.0, way),
                        between(at_start.1, at_end.1, way),
                    ),
                );
            };
            shift(&mut piece.p0, 0);
            shift(&mut piece.p3, SHARES);
            match &mut piece.kind {
                CurveKind::Line => {}
                CurveKind::Quad { ctrl } => shift(ctrl, SHARES / 2),
                CurveKind::Cubic { c1, c2 } => {
                    shift(c1, SHARES / 3);
                    shift(c2, SHARES / 3 * 2);
                }
            }
        }
        if self.rule {
            self.as_rule(op, was);
        }
    }

    pub(super) fn head(&self, op: &mut Op, was: &Op, at_end: bool) {
        let (from, to) = if at_end { self.end } else { self.start };
        // On the grid unless its tip is on an outline that is not.
        let on_grid = to.x.rem_euclid(PIXEL) == 0 && to.y.rem_euclid(PIXEL) == 0;
        match (&mut op.kind, &was.kind) {
            (OpKind::Polygon { points, .. }, OpKind::Polygon { points: old, .. }) => {
                let by = from_to(self.scale.corner(from), to);
                for (n, (p, old)) in points.iter_mut().zip(old).enumerate() {
                    *p = if n == 0 {
                        to
                    } else if on_grid {
                        plus(self.scale.corner(*old), by)
                    } else {
                        plus(self.scale.near_point(*old), self.by((from, to)))
                    };
                }
            }
            (OpKind::Head { tip, .. }, _) => *tip = to,
            _ => {}
        }
    }
}

/// Ends a curve within each of its heads: a head is a whole number of pixels long, which may be
/// less than the line stopped short of its tip.
pub(super) fn reach_heads(on_grid: &mut Drawing, line: &Curve) {
    let own = |op: &&Op| op.item == line.item;
    let mut heads = on_grid.ops.iter().filter(own).filter_map(head_of);
    let head = line.head.and_then(|_| heads.next());
    let tail = line.tail.and_then(|_| heads.next());
    let within = |p: &mut Point, head: Option<Head>| {
        if let Some(Head { ink, .. }) = head {
            *p = Point {
                x: p.x.clamp(ink.x0, ink.x1),
                y: p.y.clamp(ink.y0, ink.y1),
            };
        }
    };
    for op in on_grid.ops.iter_mut().filter(|op| op.item == line.item) {
        if let OpKind::Curve { pieces, .. } = &mut op.kind {
            if let Some(first) = pieces.first_mut() {
                within(&mut first.p0, tail);
            }
            if let Some(last) = pieces.last_mut() {
                within(&mut last.p3, head);
            }
        }
    }
}

pub(super) fn head_of(op: &Op) -> Option<Head> {
    let at = |p: Point| Rect {
        x0: p.x,
        y0: p.y,
        x1: p.x,
        y1: p.y,
    };
    match &op.kind {
        OpKind::Polygon { points, .. } => Some(Head {
            tip: *points.first()?,
            ink: points.iter().map(|&p| at(p)).reduce(union)?,
        }),
        OpKind::Head {
            tip,
            direction,
            size,
            ..
        } => Some(Head {
            tip: *tip,
            ink: reached(*tip, *direction, *size),
        }),
        OpKind::Rect { .. }
        | OpKind::Outline { .. }
        | OpKind::Route { .. }
        | OpKind::Curve { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Rule { .. }
        | OpKind::Line { .. }
        | OpKind::Dot { .. }
        | OpKind::Area { .. }
        | OpKind::Symbol { .. } => None,
    }
}

/// The box round a head: its length back from its tip, and half its width to either hand.
fn reached(tip: Point, (dx, dy): (i32, i32), size: HeadSize) -> Rect {
    let half = size.width.saturating_add(1) >> 1;
    let back = Point {
        x: tip.x.saturating_sub(dx.saturating_mul(size.length)),
        y: tip.y.saturating_sub(dy.saturating_mul(size.length)),
    };
    let (wide, high) = if dx == 0 { (half, 0) } else { (0, half) };
    Rect {
        x0: tip.x.min(back.x).saturating_sub(wide),
        y0: tip.y.min(back.y).saturating_sub(high),
        x1: tip.x.max(back.x).saturating_add(wide),
        y1: tip.y.max(back.y).saturating_add(high),
    }
}
