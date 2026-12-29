//! What a drawing without its paper cuts out ([export RFC, "Without the paper"]): an entry that
//! only parts what is under it ([`Op::parts`]) is in the paper's colour, which would show as a
//! patch on any other ground.
//!
//! [export RFC, "Without the paper"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#without-the-paper

use tympan_kernel::geom::intersects;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::{Paint, Rgb8, Stroke};

use crate::snapdraw::{glyph_ink, symbol_ink};

const BLACK: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };

/// The entries that paint, in order, each with the later partings that may lie on its ink.
pub(crate) fn through(ops: &[Op]) -> Vec<(&Op, Vec<&Op>)> {
    let partings: Vec<(usize, &Op, Option<Rect>)> = ops
        .iter()
        .enumerate()
        .filter(|(_, op)| op.parts)
        .map(|(n, op)| (n, op, ink(op)))
        .collect();
    ops.iter()
        .enumerate()
        .filter(|(_, op)| !op.parts)
        .map(|(n, op)| {
            let own = if partings.is_empty() { None } else { ink(op) };
            let over = partings
                .iter()
                .filter(|(at, _, hole)| {
                    let meets = own.zip(*hole).is_some_and(|(a, b)| intersects(a, b));
                    *at > n && meets
                })
                .map(|(_, parting, _)| *parting)
                .collect();
            (op, over)
        })
        .collect()
}

/// The entry in black, for a mask.
pub(crate) fn black(op: &Op) -> Op {
    let mut op = op.clone();
    match &mut op.kind {
        OpKind::Rect { fill, stroke, .. } => {
            *fill = fill.map(|_| BLACK);
            *stroke = stroke.map(|s| Stroke { color: BLACK, ..s });
        }
        OpKind::Outline { fill, stroke, .. } => {
            *fill = BLACK;
            *stroke = stroke.map(|s| Stroke { color: BLACK, ..s });
        }
        OpKind::Route { color, stem, .. } => {
            *color = BLACK;
            *stem = None;
        }
        OpKind::Curve { color, .. }
        | OpKind::Head { color, .. }
        | OpKind::Glyphs { color, .. }
        | OpKind::Rule { color, .. }
        | OpKind::Line { color, .. }
        | OpKind::Dot { color, .. } => *color = BLACK,
        OpKind::Polygon { fill, .. } | OpKind::Area { fill, .. } => *fill = BLACK,
        OpKind::Symbol { shapes, .. } => {
            for shape in shapes {
                shape.fill = shape.fill.as_ref().map(|_| Paint::Solid(BLACK));
                shape.stroke = shape.stroke.map(|s| Stroke { color: BLACK, ..s });
            }
        }
    }
    op
}

/// A rectangle that holds the ink of an entry; `None` when it paints nothing.
fn ink(op: &Op) -> Option<Rect> {
    match &op.kind {
        OpKind::Rect { rect, .. } | OpKind::Outline { rect, .. } => Some(*rect),
        OpKind::Route { points, width, .. } | OpKind::Line { points, width, .. } => {
            about(points.iter(), *width)
        }
        OpKind::Curve { pieces, .. } => pieces
            .iter()
            .map(|p| tympan_kernel::curve::control_hull_ink(*p))
            .reduce(|a, b| Rect {
                x0: a.x0.min(b.x0),
                y0: a.y0.min(b.y0),
                x1: a.x1.max(b.x1),
                y1: a.y1.max(b.y1),
            }),
        OpKind::Rule {
            from, to, width, ..
        } => about([from, to].into_iter(), *width),
        OpKind::Head { tip, size, .. } => about(
            [tip].into_iter(),
            size.length.saturating_add(size.width).saturating_mul(2),
        ),
        OpKind::Dot { centre, radius, .. } => about([centre].into_iter(), radius.saturating_mul(2)),
        OpKind::Polygon { points, .. } => about(points.iter(), 0),
        OpKind::Area { upper, lower, .. } => about(upper.iter().chain(lower), 0),
        OpKind::Glyphs { .. } => glyph_ink(op),
        OpKind::Symbol { .. } => symbol_ink(op),
    }
}

/// The rectangle about some points, with half of `width` more on every side.
fn about<'a>(points: impl Iterator<Item = &'a Point>, width: i32) -> Option<Rect> {
    let reach = width.saturating_add(1) >> 1;
    points
        .map(|p| Rect {
            x0: p.x.saturating_sub(reach),
            y0: p.y.saturating_sub(reach),
            x1: p.x.saturating_add(reach),
            y1: p.y.saturating_add(reach),
        })
        .reduce(|a, b| Rect {
            x0: a.x0.min(b.x0),
            y0: a.y0.min(b.y0),
            x1: a.x1.max(b.x1),
            y1: a.y1.max(b.y1),
        })
}
