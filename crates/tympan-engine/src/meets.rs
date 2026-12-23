//! What a snapped file paints that its scene has no item or rule for: a head against the rest of
//! its own route, and a leaf box's symbol, which is part of the box. Each is judged only where the
//! unsnapped drawing keeps the two apart, so snapping is blamed for nothing the figure already had.

use std::collections::BTreeSet;

use tympan_kernel::geom::{contains, gap_x, gap_y};
use tympan_kernel::{Rect, Role, Scene};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::geom::{Insets, PathCommand, Point};
use tympan_model::kit::{Rgb8, Shape};

fn apart(a: Rect, b: Rect) -> bool {
    gap_x(a, b) > 0 || gap_y(a, b) > 0
}

/// The arrowheads that come to touch a bend or another leg of their own route.
pub(crate) fn heads(drawing: &Drawing, scene: &Scene, on_grid: &Scene) -> Vec<usize> {
    let heads: BTreeSet<usize> = drawing
        .ops
        .iter()
        .filter(|op| matches!(op.kind, OpKind::Polygon { .. } | OpKind::Head { .. }))
        .map(|op| op.item)
        .collect();
    let rect = |scene: &Scene, i: usize| scene.items.get(i).map(|item| item.rect);
    let met = |&head: &usize| {
        let edge = scene.items.get(head).and_then(|item| item.edge);
        edge.is_some()
            && scene.items.iter().enumerate().any(|(i, other)| {
                i != head
                    && other.edge == edge
                    && other.role != Role::Label
                    && rect(scene, head).is_some_and(|h| apart(h, other.rect))
                    && rect(on_grid, head)
                        .zip(rect(on_grid, i))
                        .is_some_and(|(h, o)| !apart(h, o))
            })
    };
    heads.iter().copied().filter(met).collect()
}

/// The boxes whose symbol comes onto the border or onto a caption of the box.
pub(crate) fn symbols(
    scene: &Scene,
    drawing: &Drawing,
    snapped: &Drawing,
    on_grid: &Scene,
) -> Vec<usize> {
    let mut found = Vec::new();
    for (was, now) in drawing.ops.iter().zip(&snapped.ops) {
        let item = was.item;
        // A container's symbol is an item of its own, which the checker judges.
        if scene.items.get(item).map(|i| i.role) != Some(Role::Box) {
            continue;
        }
        let (Some(before), Some(after)) = (symbol_ink(was), symbol_ink(now)) else {
            continue;
        };
        let over_border = inside(drawing, item).is_some_and(|r| contains(r, before))
            && !inside(snapped, item).is_some_and(|r| contains(r, after));
        let over_caption = scene.items.iter().enumerate().any(|(i, caption)| {
            caption.role == Role::Label
                && caption.parent == Some(item)
                && apart(before, caption.rect)
                && on_grid.items.get(i).is_some_and(|c| !apart(after, c.rect))
        });
        if over_border || over_caption {
            found.push(item);
        }
    }
    found
}

/// The inside of the border of a box, which is painted within its rectangle.
fn inside(drawing: &Drawing, item: usize) -> Option<Rect> {
    drawing
        .ops
        .iter()
        .filter(|op| op.item == item)
        .find_map(|op| {
            let (rect, stroke, room) = match &op.kind {
                OpKind::Rect { rect, stroke, .. } => (rect, stroke, Insets::default()),
                // Within the outline: the room its ends take, at this drawing's scale.
                OpKind::Outline {
                    rect,
                    stroke,
                    shape,
                    unit,
                    ..
                } => (rect, stroke, scaled(shape.room(), *unit)),
                OpKind::Route { .. }
                | OpKind::Head { .. }
                | OpKind::Polygon { .. }
                | OpKind::Glyphs { .. }
                | OpKind::Rule { .. }
                | OpKind::Line { .. }
                | OpKind::Dot { .. }
                | OpKind::Symbol { .. } => return None,
            };
            let border = stroke.map_or(0, |s| s.width);
            Some(Rect {
                x0: rect.x0.saturating_add(border).saturating_add(room.left),
                y0: rect.y0.saturating_add(border).saturating_add(room.top),
                x1: rect.x1.saturating_sub(border).saturating_sub(room.right),
                y1: rect.y1.saturating_sub(border).saturating_sub(room.bottom),
            })
        })
}

/// Room stated in units of a figure, in the sub-units of a drawing whose unit is `unit`.
fn scaled(room: Insets, unit: i32) -> Insets {
    let one = |v: i32| {
        let scaled = i64::from(v).saturating_mul(i64::from(unit)) >> 10;
        i32::try_from(scaled).unwrap_or(i32::MAX)
    };
    Insets {
        top: one(room.top),
        right: one(room.right),
        bottom: one(room.bottom),
        left: one(room.left),
    }
}

/// A rectangle containing the ink of a symbol: its points, control points included, and half of
/// each stroke beyond them.
fn symbol_ink(op: &Op) -> Option<Rect> {
    let OpKind::Symbol { origin, shapes } = &op.kind else {
        return None;
    };
    shapes
        .iter()
        .filter_map(|shape| shape_ink(*origin, shape))
        .reduce(|a, b| Rect {
            x0: a.x0.min(b.x0),
            y0: a.y0.min(b.y0),
            x1: a.x1.max(b.x1),
            y1: a.y1.max(b.y1),
        })
}

fn shape_ink(origin: Point, shape: &Shape<Rgb8>) -> Option<Rect> {
    let reach = shape.stroke.map_or(0, |s| s.width.saturating_add(1) >> 1);
    shape
        .path
        .iter()
        .flat_map(|command| match *command {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => [Some(p), None, None],
            PathCommand::QuadTo(c, p) => [Some(c), Some(p), None],
            PathCommand::CubicTo(a, b, p) => [Some(a), Some(b), Some(p)],
            PathCommand::Close => [None, None, None],
        })
        .flatten()
        .map(|p| {
            let (x, y) = (origin.x.saturating_add(p.x), origin.y.saturating_add(p.y));
            Rect {
                x0: x.saturating_sub(reach),
                y0: y.saturating_sub(reach),
                x1: x.saturating_add(reach),
                y1: y.saturating_add(reach),
            }
        })
        .reduce(|a, b| Rect {
            x0: a.x0.min(b.x0),
            y0: a.y0.min(b.y0),
            x1: a.x1.max(b.x1),
            y1: a.y1.max(b.y1),
        })
}
