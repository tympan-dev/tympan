//! Moving a drawn figure.

use tympan_kernel::{CurveKind, CurvePiece, Rect};
use tympan_model::drawing::OpKind;
use tympan_model::geom::Point;
use tympan_model::id::{FigurePart, ItemRef};

use super::Out;
use crate::place::Arrangement;

pub(crate) fn shift_point(p: &mut Point, (dx, dy): (i32, i32)) {
    p.x = p.x.saturating_add(dx);
    p.y = p.y.saturating_add(dy);
}

fn shift_rect(r: &mut Rect, (dx, dy): (i32, i32)) {
    r.x0 = r.x0.saturating_add(dx);
    r.y0 = r.y0.saturating_add(dy);
    r.x1 = r.x1.saturating_add(dx);
    r.y1 = r.y1.saturating_add(dy);
}

pub(crate) fn shift_piece(piece: &mut CurvePiece, by: (i32, i32)) {
    shift_point(&mut piece.p0, by);
    shift_point(&mut piece.p3, by);
    match &mut piece.kind {
        CurveKind::Line => {}
        CurveKind::Quad { ctrl } => shift_point(ctrl, by),
        CurveKind::Cubic { c1, c2 } => {
            shift_point(c1, by);
            shift_point(c2, by);
        }
    }
}

/// Moves everything but the figure's title right and down, and the canvas's far corner with it,
/// by whole units. Every distance but those to the title and to the canvas's left and top stays.
pub(crate) fn moved(arrangement: &mut Arrangement, out: &mut Out, (dx, dy): (i32, i32)) {
    let by = (dx, dy);
    let title: Vec<bool> = (0..out.items.len())
        .map(|i| {
            matches!(
                out.table.get(i),
                Some(ItemRef::Figure(FigurePart::Title | FigurePart::Subtitle))
            )
        })
        .collect();
    let stays = |i: usize| title.get(i).copied().unwrap_or(false);
    for (i, item) in out.items.iter_mut().enumerate() {
        if !stays(i) {
            shift_rect(&mut item.rect, by);
            shift_rect(&mut item.slot, by);
        }
    }
    for line in &mut out.curves {
        line.pieces.iter_mut().for_each(|p| shift_piece(p, by));
        for head in [&mut line.head, &mut line.tail].into_iter().flatten() {
            shift_point(&mut head.tip, by);
            shift_rect(&mut head.ink, by);
        }
    }
    out.outlines
        .iter_mut()
        .for_each(|outline| outline.shift(by));
    for frame in arrangement.boxes.values_mut() {
        shift_rect(&mut frame.rect, by);
        if let Some(h) = &mut frame.heading {
            shift_rect(h, by);
        }
        if let Some(b) = &mut frame.band {
            shift_rect(b, by);
        }
    }
    for op in &mut out.ops {
        if !stays(op.item) {
            shift_op(&mut op.kind, by);
        }
    }
    arrangement.canvas.x1 = arrangement.canvas.x1.saturating_add(dx);
    arrangement.canvas.y1 = arrangement.canvas.y1.saturating_add(dy);
}

fn shift_op(kind: &mut OpKind, by: (i32, i32)) {
    let point = |p: &mut Point| shift_point(p, by);
    let rect = |r: &mut Rect| shift_rect(r, by);
    let dy = by.1;
    match kind {
        OpKind::Rect {
            rect: r,
            dash,
            gaps,
            ..
        } => {
            rect(r);
            gaps.iter_mut().for_each(rect);
            if let Some(broken) = dash {
                broken.ends.iter_mut().for_each(rect);
                // The head of a table, round which its border is solid, moves too.
                broken.solid_to = broken.solid_to.map(|y| y.saturating_add(dy));
            }
        }
        OpKind::Outline { rect: r, dash, .. } => {
            rect(r);
            if let Some(broken) = dash {
                broken.ends.iter_mut().for_each(rect);
                broken.solid_to = broken.solid_to.map(|y| y.saturating_add(dy));
            }
        }
        OpKind::Route { points, gaps, .. } => {
            points.iter_mut().for_each(point);
            gaps.iter_mut().for_each(rect);
        }
        OpKind::Curve { pieces, .. } => pieces.iter_mut().for_each(|p| shift_piece(p, by)),
        OpKind::Polygon { points, .. } | OpKind::Line { points, .. } => {
            points.iter_mut().for_each(point);
        }
        OpKind::Area { upper, lower, .. } => {
            upper.iter_mut().chain(lower).for_each(point);
        }
        OpKind::Head { tip, .. } => point(tip),
        OpKind::Glyphs { origin, .. } | OpKind::Symbol { origin, .. } => point(origin),
        OpKind::Rule { from, to, .. } => {
            point(from);
            point(to);
        }
        OpKind::Dot { centre, .. } => point(centre),
    }
}
