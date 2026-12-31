//! That everything painted is inside what the kernel checked for it.
//!
//! The kernel judges the items of a scene, and a drawing is a list of paint that names them. A
//! theorem about the items says something of the picture only when each entry stays inside its
//! own, so this is asked of every drawing before it is written, of the figure and on the pixel
//! grid alike. It says nothing of where the paint is meant to be: only that none of it was left
//! out of the check.

use tympan_export::{glyph_ink, symbol_ink};
use tympan_kernel::{Scene, control_hull_ink};
use tympan_model::drawing::{Drawing, Op, OpKind, bends};
use tympan_model::geom::{Point, Rect, union};
use tympan_model::symbol::PathCommand;

/// The numbers of the entries of `drawing` that paint outside the items of `scene` they name.
pub(crate) fn uncovered(drawing: &Drawing, scene: &Scene) -> Vec<usize> {
    let ops = drawing.ops.iter().enumerate();
    ops.filter(|(_, op)| !covered(op, scene))
        .map(|(number, _)| number)
        .collect()
}

fn covered(op: &Op, scene: &Scene) -> bool {
    hulls(op).iter().all(|&(item, ink)| {
        let item = scene.items.get(item);
        item.is_some_and(|item| holds(item.rect, ink))
    })
}

fn holds(outer: Rect, inner: Rect) -> bool {
    outer.x0 <= inner.x0 && outer.y0 <= inner.y0 && inner.x1 <= outer.x1 && inner.y1 <= outer.y1
}

/// Rectangles that together hold all an entry paints, each with the item it belongs to. A curve
/// lies in the hull of its control points.
fn hulls(op: &Op) -> Vec<(usize, Rect)> {
    let own = |ink: Option<Rect>| ink.map(|ink| (op.item, ink)).into_iter().collect();
    match &op.kind {
        OpKind::Rect { rect, .. } | OpKind::Outline { rect, .. } => own(Some(*rect)),
        OpKind::Route {
            points,
            radius,
            width,
            ..
        } => {
            let legs = points.iter().zip(points.iter().skip(1));
            let legs = legs.filter_map(|(a, b)| around([*a, *b], *width));
            let turns = bends(points, *radius, *width);
            let turns = turns.iter().flatten().map(|bend| bend.ink);
            (op.item..).zip(legs.chain(turns)).collect()
        }
        OpKind::Curve { pieces, .. } => {
            own(pieces.iter().map(|&p| control_hull_ink(p)).reduce(union))
        }
        OpKind::Head {
            kind,
            tip,
            direction,
            size,
            ..
        } => {
            let path = kind.path(*tip, *direction, *size);
            own(around(path.iter().flat_map(corners), 0))
        }
        OpKind::Polygon { points, .. } => own(around(points.iter().copied(), 0)),
        OpKind::Area { upper, lower, .. } => {
            own(around(upper.iter().chain(lower).copied(), 0))
        }
        OpKind::Glyphs { .. } => own(glyph_ink(op)),
        OpKind::Rule {
            from, to, width, ..
        } => own(around([*from, *to], *width)),
        OpKind::Line { points, width, .. } => own(around(points.iter().copied(), *width)),
        OpKind::Dot { centre, radius, .. } => {
            own(around([*centre], radius.saturating_mul(2)))
        }
        OpKind::Symbol { .. } => own(symbol_ink(op)),
    }
}

/// The points of one step of a path, its control points too.
fn corners(step: &PathCommand) -> Vec<Point> {
    match *step {
        PathCommand::MoveTo(p) | PathCommand::LineTo(p) => vec![p],
        PathCommand::QuadTo(c, p) => vec![c, p],
        PathCommand::CubicTo(c, d, p) => vec![c, d, p],
        PathCommand::Close => Vec::new(),
    }
}

/// The rectangle round the points and half of `width` beyond them.
fn around(points: impl IntoIterator<Item = Point>, width: i32) -> Option<Rect> {
    let half = width.saturating_add(1) >> 1;
    let square = |p: Point| Rect {
        x0: p.x.saturating_sub(half),
        y0: p.y.saturating_sub(half),
        x1: p.x.saturating_add(half),
        y1: p.y.saturating_add(half),
    };
    points.into_iter().map(square).reduce(union)
}
