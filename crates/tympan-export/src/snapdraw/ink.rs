//! Where text and symbols paint, and the rectangles made of that.

use std::collections::BTreeMap;

use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::Rect;

/// The ink of each text block, by its item, on whatever grid its drawing is.
pub(super) fn text_ink(ops: &[Op]) -> BTreeMap<usize, Rect> {
    let mut ink: BTreeMap<usize, Rect> = BTreeMap::new();
    for op in ops {
        let Some(placed) = glyph_ink(op) else {
            continue;
        };
        ink.entry(op.item)
            .and_modify(|all| *all = union(*all, placed))
            .or_insert(placed);
    }
    ink
}

/// Where the glyphs of one line paint, if they paint.
#[must_use]
pub fn glyph_ink(op: &Op) -> Option<Rect> {
    let OpKind::Glyphs { line, origin, .. } = &op.kind else {
        return None;
    };
    let r = line.ink;
    (r.x0 < r.x1 && r.y0 < r.y1).then(|| Rect {
        x0: origin.x.saturating_add(r.x0),
        y0: origin.y.saturating_add(r.y0),
        x1: origin.x.saturating_add(r.x1),
        y1: origin.y.saturating_add(r.y1),
    })
}

/// A rectangle containing the ink of a symbol: its points, control points included, and half of
/// each stroke beyond them.
#[must_use]
pub fn symbol_ink(op: &Op) -> Option<Rect> {
    let OpKind::Symbol { origin, shapes } = &op.kind else {
        return None;
    };
    shapes
        .iter()
        .filter_map(|shape| tympan_model::chrome::shape_ink(*origin, shape))
        .reduce(|a, b| Rect {
            x0: a.x0.min(b.x0),
            y0: a.y0.min(b.y0),
            x1: a.x1.max(b.x1),
            y1: a.y1.max(b.y1),
        })
}

pub(super) fn union(a: Rect, b: Rect) -> Rect {
    Rect {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    }
}

/// The common part, or a rectangle without area inside `a` when there is none.
pub(super) fn clipped(a: Rect, b: Rect) -> Rect {
    let x0 = a.x0.max(b.x0);
    let y0 = a.y0.max(b.y0);
    Rect {
        x0,
        y0,
        x1: a.x1.min(b.x1).max(x0),
        y1: a.y1.min(b.y1).max(y0),
    }
}

pub(super) fn grown(r: Rect, by: i32) -> Rect {
    Rect {
        x0: r.x0.saturating_sub(by),
        y0: r.y0.saturating_sub(by),
        x1: r.x1.saturating_add(by),
        y1: r.y1.saturating_add(by),
    }
}
