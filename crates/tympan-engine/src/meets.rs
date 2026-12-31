//! What a snapped file paints that its scene has no item or rule for: a leaf box's symbol,
//! which is part of the box, and ink crossing a round corner. Each is judged only where the
//! unsnapped drawing keeps the two apart, so snapping is blamed for nothing the figure already had.

use std::collections::BTreeSet;

use tympan_export::{glyph_ink, symbol_ink};
use tympan_kernel::geom::{contains, gap_x, gap_y};
use tympan_kernel::{Rect, Role, Scene};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::geom::{Insets, PathCommand, Point};
use tympan_model::kit::{Rgb8, Shape};
use tympan_model::outline::BoxShape;

fn apart(a: Rect, b: Rect) -> bool {
    gap_x(a, b) > 0 || gap_y(a, b) > 0
}

/// The symbols that come onto the border of their box or touch a caption of it, by their item:
/// the box itself, or for a container the item its symbol has. Touching counts whether or not
/// the two were apart before: a symbol and words are never meant to meet.
pub(crate) fn symbols(
    scene: &Scene,
    drawing: &Drawing,
    snapped: &Drawing,
    on_grid: &Scene,
) -> Vec<usize> {
    let mut found = Vec::new();
    let mut seen_frame = BTreeSet::new();
    for (was, now) in drawing.ops.iter().zip(&snapped.ops) {
        if matches!(was.kind, OpKind::Rect { .. } | OpKind::Outline { .. }) {
            seen_frame.insert(was.item);
            continue;
        }
        let item = was.item;
        let (Some(before), Some(after)) = (symbol_ink(was), symbol_ink(now)) else {
            continue;
        };
        let Some(symbol) = scene.items.get(item) else {
            continue;
        };
        // Skip custom parametric box outlines (which enclose their box and are audited at load
        // time via `K011`, not interior icons) and clipped border-flush fill bands (such as
        // rounded `accent_bar` strips, checked by `meets::corners`).
        let is_fill_band = matches!(
            &was.kind,
            OpKind::Symbol { shapes, .. }
                if !shapes.is_empty() && shapes.iter().all(|s| s.stroke.is_none() && s.round_joins)
        );
        if is_fill_band {
            continue;
        }
        let covers_box = i64::from(before.x1)
            .saturating_sub(i64::from(before.x0))
            .saturating_mul(2)
            >= i64::from(symbol.rect.x1).saturating_sub(i64::from(symbol.rect.x0))
            && i64::from(before.y1)
                .saturating_sub(i64::from(before.y0))
                .saturating_mul(2)
                >= i64::from(symbol.rect.y1).saturating_sub(i64::from(symbol.rect.y0));
        if symbol.role == Role::Box && !seen_frame.contains(&item) && covers_box {
            seen_frame.insert(item);
            continue;
        }
        // A box paints its own symbol; a container's symbol is an item inside the container.
        let owner = match symbol.role {
            Role::Box => Some(item),
            Role::Label | Role::Segment | Role::Mark | Role::Curve => symbol.parent,
        };
        let Some(owner) = owner else { continue };
        let over_border = inside(drawing, owner).is_some_and(|r| contains(r, before))
            && !inside(snapped, owner).is_some_and(|r| contains(r, after));
        let over_caption = scene.items.iter().enumerate().any(|(i, caption)| {
            i != item
                && caption.role == Role::Label
                && caption.parent == Some(owner)
                && on_grid.items.get(i).is_some_and(|c| !apart(after, c.rect))
        });
        if over_border || over_caption {
            found.push(item);
        }
    }
    found
}

/// What a drawing paints across the round corner of a box, as (what, the box): words, a symbol,
/// or a box inside, whose own corner is round too.
///
/// A kit keeps its padding clear of the corner (K009). A container's own padding may still be
/// short of that, and rounding radius, border and places to whole pixels may take back the little
/// there was to spare, so both drawings are looked at.
pub(crate) fn corners(scene: &Scene, drawing: &Drawing) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut framed = BTreeSet::new();
    for frame in &drawing.ops {
        let (rect, round, border, top_only) = match &frame.kind {
            OpKind::Rect {
                rect,
                radius,
                stroke,
                ..
            } => {
                let border = stroke.map_or(0, |s| s.width);
                (
                    rect,
                    drawn_radius(*rect, *radius).saturating_sub(border),
                    border,
                    false,
                )
            }
            OpKind::Outline {
                rect,
                shape: BoxShape::Document,
                radius,
                stroke,
                ..
            } => {
                let border = stroke.map_or(0, |s| s.width);
                (
                    rect,
                    document_radius(*rect, *radius).saturating_sub(border),
                    border,
                    true,
                )
            }
            OpKind::Outline {
                rect,
                shape: BoxShape::Person,
                radius,
                stroke,
                ..
            } => {
                let border = stroke.map_or(0, |s| s.width);
                (
                    rect,
                    drawn_radius(*rect, *radius).saturating_sub(border),
                    border,
                    false,
                )
            }
            OpKind::Outline {
                shape:
                    BoxShape::Rectangle
                    | BoxShape::Cylinder
                    | BoxShape::Hexagon
                    | BoxShape::Queue
                    | BoxShape::Diamond
                    | BoxShape::Pill
                    | BoxShape::Oval
                    | BoxShape::Circle
                    | BoxShape::Cloud
                    | BoxShape::Text,
                ..
            }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => continue,
        };
        let is_box = scene
            .items
            .get(frame.item)
            .is_some_and(|i| i.role == Role::Box);
        // The first is the box's frame; the head of a table is painted in it.
        if !framed.insert(frame.item) || !is_box || round <= 0 {
            continue;
        }
        let inner = Rect {
            x0: rect.x0.saturating_add(border),
            y0: rect.y0.saturating_add(border),
            x1: rect.x1.saturating_sub(border),
            y1: rect.y1.saturating_sub(border),
        };
        for op in &drawing.ops {
            // What is painted, and how round its own corners are.
            let painted = match &op.kind {
                OpKind::Rect { rect, radius, .. } => Some((*rect, drawn_radius(*rect, *radius))),
                // A shape is judged by its outline, not by the rectangle round it.
                OpKind::Outline {
                    rect: ink,
                    shape,
                    unit,
                    radius,
                    fill,
                    stroke,
                    // Its gaps are not looked for: they are inside the solid border.
                    dash: _,
                } => {
                    let shapes = shape.paint(*ink, *unit, *radius, *fill, *stroke);
                    if ink != rect
                        && contains(*rect, *ink)
                        && strays(inner, round, top_only, &shapes)
                    {
                        found.push((op.item, frame.item));
                    }
                    None
                }
                OpKind::Symbol { origin, shapes } => {
                    if symbol_strays(op, *origin, shapes, *rect, inner, round, top_only) {
                        found.push((op.item, frame.item));
                    }
                    None
                }
                OpKind::Glyphs { .. } => glyph_ink(op).map(|ink| (ink, 0)),
                // Lines, heads and marks are the route's and the chart's, checked as such.
                OpKind::Route { .. }
                | OpKind::Head { .. }
                | OpKind::Polygon { .. }
                | OpKind::Area { .. }
                | OpKind::Rule { .. }
                | OpKind::Line { .. }
                | OpKind::Curve { .. }
                | OpKind::Dot { .. } => None,
            };
            let Some((ink, own)) = painted else { continue };
            if ink != *rect && contains(*rect, ink) && crosses(inner, round, ink, own, top_only) {
                found.push((op.item, frame.item));
            }
        }
    }
    found
}

/// Whether a symbol op contained inside `rect` strays outside `inner`'s rounded corners.
fn symbol_strays(
    op: &Op,
    origin: Point,
    shapes: &[Shape<Rgb8>],
    rect: Rect,
    inner: Rect,
    round: i32,
    top_only: bool,
) -> bool {
    let Some(ink) = symbol_ink(op) else {
        return false;
    };
    if ink == rect || !contains(rect, ink) {
        return false;
    }
    let placed_shapes: Vec<Shape<Rgb8>> =
        shapes.iter().map(|s| translated_shape(s, origin)).collect();
    strays(inner, round, top_only, &placed_shapes)
}

/// Translates a [`Shape`] from symbol-local coordinates into drawing coordinates by `origin`.
fn translated_shape(shape: &Shape<Rgb8>, origin: Point) -> Shape<Rgb8> {
    let shift = |p: Point| Point {
        x: p.x.saturating_add(origin.x),
        y: p.y.saturating_add(origin.y),
    };
    let path = shape
        .path
        .iter()
        .map(|cmd| match *cmd {
            PathCommand::MoveTo(p) => PathCommand::MoveTo(shift(p)),
            PathCommand::LineTo(p) => PathCommand::LineTo(shift(p)),
            PathCommand::CubicTo(a, b, c) => PathCommand::CubicTo(shift(a), shift(b), shift(c)),
            PathCommand::QuadTo(a, b) => PathCommand::QuadTo(shift(a), shift(b)),
            PathCommand::Close => PathCommand::Close,
        })
        .collect();
    Shape {
        path,
        fill: shape.fill.clone(),
        stroke: shape.stroke,
        round_caps: shape.round_caps,
        round_joins: shape.round_joins,
    }
}

/// Whether the ink of any of these paths lies outside the round corner of `inner`. A curve is
/// followed in eighths.
fn strays(inner: Rect, radius: i32, top_only: bool, shapes: &[Shape<Rgb8>]) -> bool {
    shapes.iter().any(|shape| {
        let half = shape.stroke.map_or(0, |s| s.width >> 1);
        let within = radius.saturating_sub(half).max(0);
        let shrunk = Rect {
            x0: inner.x0.saturating_add(half),
            y0: inner.y0.saturating_add(half),
            x1: inner.x1.saturating_sub(half),
            y1: inner.y1.saturating_sub(half),
        };
        // Whether the border round a point of the path reaches past the round.
        let out = |p: (i64, i64)| {
            let at = |v: i64| i32::try_from(v).unwrap_or(i32::MAX);
            let (x, y) = (at(p.0), at(p.1));
            let centre = Rect {
                x0: x,
                y0: y,
                x1: x,
                y1: y,
            };
            crosses(shrunk, within, centre, 0, top_only)
        };
        let mut last = (0, 0);
        shape.path.iter().any(|command| {
            let of = |p: Point| (i64::from(p.x), i64::from(p.y));
            match *command {
                PathCommand::MoveTo(to) | PathCommand::LineTo(to) => {
                    last = of(to);
                    out(last)
                }
                PathCommand::CubicTo(one, two, to) => {
                    let (from, one, two, to) = (last, of(one), of(two), of(to));
                    last = to;
                    (1..=8_i64).any(|k| {
                        out((
                            cubic(from.0, one.0, two.0, to.0, k),
                            cubic(from.1, one.1, two.1, to.1, k),
                        ))
                    })
                }
                // Its control lies outside the curve, so judging that one errs on the safe side.
                PathCommand::QuadTo(one, to) => {
                    last = of(to);
                    out(of(one)) || out(last)
                }
                PathCommand::Close => false,
            }
        })
    })
}

/// A cubic curve `k` eighths of the way along, on one axis.
fn cubic(a: i64, b: i64, c: i64, d: i64, k: i64) -> i64 {
    let l = 8_i64.saturating_sub(k);
    let part = |weight: i64, value: i64| weight.saturating_mul(value);
    let square = |v: i64| v.saturating_mul(v);
    part(square(l).saturating_mul(l), a)
        .saturating_add(part(square(l).saturating_mul(k).saturating_mul(3), b))
        .saturating_add(part(square(k).saturating_mul(l).saturating_mul(3), c))
        .saturating_add(part(square(k).saturating_mul(k), d))
        >> 9
}

/// A corner radius as the SVG draws it: no more than half a side.
fn drawn_radius(rect: Rect, radius: i32) -> i32 {
    let half = |a: i32, b: i32| b.saturating_sub(a) >> 1;
    radius
        .min(half(rect.x0, rect.x1))
        .min(half(rect.y0, rect.y1))
        .max(0)
}

/// A document's top corner radius: clamped to a quarter of width and height.
fn document_radius(rect: Rect, radius: i32) -> i32 {
    let quarter = |a: i32, b: i32| b.saturating_sub(a) >> 2;
    radius
        .min(quarter(rect.x0, rect.x1))
        .min(quarter(rect.y0, rect.y1))
        .max(0)
}

/// Whether a corner of `ink`, itself rounded by `own`, lies outside the round corner of `inner`.
/// Past one straight side alone is for the rules of rectangles.
fn crosses(inner: Rect, radius: i32, ink: Rect, own: i32, top_only: bool) -> bool {
    let radius = i64::from(radius.saturating_sub(own));
    let out = |from_edge: i32| radius.saturating_sub(i64::from(from_edge)).max(0);
    let left = out(ink.x0.saturating_sub(inner.x0));
    let right = out(inner.x1.saturating_sub(ink.x1));
    let top = out(ink.y0.saturating_sub(inner.y0));
    let bottom = if top_only {
        0
    } else {
        out(inner.y1.saturating_sub(ink.y1))
    };
    [(left, top), (right, top), (right, bottom), (left, bottom)]
        .into_iter()
        .any(|(dx, dy)| {
            dx > 0
                && dy > 0
                && dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
                    > radius.saturating_mul(radius)
        })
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
                | OpKind::Area { .. }
                | OpKind::Glyphs { .. }
                | OpKind::Rule { .. }
                | OpKind::Line { .. }
                | OpKind::Dot { .. }
                | OpKind::Curve { .. }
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
