//! The rules for the straight pieces of charts: each stays in the canvas and in its box, and
//! keeps [`INK_GAP`] from every label (G001, G002, G013).
//!
//! The strokes are listed by group, so each rule is one pass that remembers the first group it
//! has not yet reported: one finding for each group, and for G013 for each label and group. The
//! amounts are zero: the move that clears a slanted line needs division, and is computed by the
//! caller for its message.

use alloc::vec::Vec;

use crate::INK_GAP;
use crate::check::room;
use crate::geom::{self, Point, Rect};
use crate::scene::{Admitted, Finding, Role, Rule, Scene, Stroke};
use crate::snap::times;

/// The G001, G002 and G013 findings of the strokes, in that order.
pub fn check_strokes(admitted: &Admitted, out: &mut Vec<Finding>) {
    let whole = admitted.scene();
    outside_canvas(whole, out);
    outside_parent(whole, out);
    on_labels(whole, out);
}

/// The smallest rectangle holding a stroke's ink: the box around its ends, grown by its half
/// width.
fn ink(piece: Stroke) -> Rect {
    Rect {
        x0: lesser(piece.a.x, piece.b.x).saturating_sub(piece.half),
        y0: lesser(piece.a.y, piece.b.y).saturating_sub(piece.half),
        x1: greater(piece.a.x, piece.b.x).saturating_add(piece.half),
        y1: greater(piece.a.y, piece.b.y).saturating_add(piece.half),
    }
}

fn lesser(a: i32, b: i32) -> i32 {
    if a <= b { a } else { b }
}

fn greater(a: i32, b: i32) -> i32 {
    if a >= b { a } else { b }
}

fn outside_canvas(whole: &Scene, out: &mut Vec<Finding>) {
    let mut unreported: usize = 0;
    let mut k: usize = 0;
    while k < whole.strokes.len() {
        if let Some(piece) = whole.strokes.get(k)
            && piece.group >= unreported
            && !geom::contains(whole.canvas, ink(*piece))
        {
            out.push(finding(Rule::StrokeOutsideCanvas, piece.group, None));
            unreported = piece.group.saturating_add(1);
        }
        k = k.saturating_add(1);
    }
}

fn outside_parent(whole: &Scene, out: &mut Vec<Finding>) {
    let mut unreported: usize = 0;
    let mut k: usize = 0;
    while k < whole.strokes.len() {
        if let Some(piece) = whole.strokes.get(k)
            && piece.group >= unreported
            && !held(whole, *piece)
        {
            out.push(finding(
                Rule::StrokeOutsideParent,
                piece.group,
                piece.parent,
            ));
            unreported = piece.group.saturating_add(1);
        }
        k = k.saturating_add(1);
    }
}

/// Whether the stroke's ink is in the slot of its parent; one without a parent is held.
fn held(whole: &Scene, piece: Stroke) -> bool {
    match piece.parent {
        Some(p) => match whole.items.get(p) {
            Some(parent) => geom::contains(parent.slot, ink(piece)),
            None => true,
        },
        None => true,
    }
}

/// G013. `a` is the label, `b` the group.
fn on_labels(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
            && item.role == Role::Label
        {
            strokes_on(whole, i, room(*item), out);
        }
        i = i.saturating_add(1);
    }
}

fn strokes_on(whole: &Scene, i: usize, label: Rect, out: &mut Vec<Finding>) {
    let mut unreported: usize = 0;
    let mut k: usize = 0;
    while k < whole.strokes.len() {
        if let Some(piece) = whole.strokes.get(k)
            && piece.group >= unreported
            && stroke_meets(*piece, label)
        {
            out.push(finding(Rule::LabelOnStroke, i, Some(piece.group)));
            unreported = piece.group.saturating_add(1);
        }
        k = k.saturating_add(1);
    }
}

fn finding(rule: Rule, a: usize, b: Option<usize>) -> Finding {
    Finding {
        rule,
        a,
        b,
        dx: 0,
        dy: 0,
    }
}

/// A rectangle with its sides in the width the products below are taken in.
#[derive(Clone, Copy)]
struct Wide {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
}

/// Whether some point of the segment from `a` to `b` is less than [`INK_GAP`], with the half
/// width, from `label` on both axes: the segment meets the open rectangle `label` grown by
/// `half + INK_GAP`. The separating axes are x, y and the segment's normal. A label without
/// area meets nothing.
///
/// Exact on admitted coordinates: each difference is below `2^29` and each product below `2^58`,
/// so nothing saturates.
#[must_use]
pub fn stroke_meets(piece: Stroke, label: Rect) -> bool {
    if label.x0 >= label.x1 || label.y0 >= label.y1 {
        return false;
    }
    let grow = i64::from(piece.half).saturating_add(i64::from(INK_GAP));
    let grown = Wide {
        x0: i64::from(label.x0).saturating_sub(grow),
        y0: i64::from(label.y0).saturating_sub(grow),
        x1: i64::from(label.x1).saturating_add(grow),
        y1: i64::from(label.y1).saturating_add(grow),
    };
    spans(piece.a.x, piece.b.x, grown.x0, grown.x1)
        && spans(piece.a.y, piece.b.y, grown.y0, grown.y1)
        && (is_point(piece) || straddles(piece.a, piece.b, grown))
}

/// Whether the closed interval between `a` and `b` meets the open one from `low` to `high`,
/// which is not empty.
fn spans(a: i32, b: i32, low: i64, high: i64) -> bool {
    i64::from(greater(a, b)) > low && i64::from(lesser(a, b)) < high
}

fn is_point(piece: Stroke) -> bool {
    piece.a.x == piece.b.x && piece.a.y == piece.b.y
}

/// Whether the line through `a` and `b` has corners of the rectangle on both of its sides.
fn straddles(a: Point, b: Point, r: Wide) -> bool {
    let first = side(a, b, r.x0, r.y0);
    let second = side(a, b, r.x1, r.y0);
    let third = side(a, b, r.x1, r.y1);
    let fourth = side(a, b, r.x0, r.y1);
    // Not `||`: the translation gives a chain of comparisons no type.
    any_positive(first, second, third, fourth) && any_negative(first, second, third, fourth)
}

fn any_positive(a: i64, b: i64, c: i64, d: i64) -> bool {
    if a > 0 {
        return true;
    }
    if b > 0 {
        return true;
    }
    if c > 0 {
        return true;
    }
    d > 0
}

fn any_negative(a: i64, b: i64, c: i64, d: i64) -> bool {
    if a < 0 {
        return true;
    }
    if b < 0 {
        return true;
    }
    if c < 0 {
        return true;
    }
    d < 0
}

/// The cross product of `b - a` and `(x, y) - a`: its sign says which side of the line the point
/// is on.
fn side(a: Point, b: Point, x: i64, y: i64) -> i64 {
    let (ax, ay) = (i64::from(a.x), i64::from(a.y));
    let along = i64::from(b.x).saturating_sub(ax);
    let down = i64::from(b.y).saturating_sub(ay);
    times(along, y.saturating_sub(ay)).saturating_sub(times(down, x.saturating_sub(ax)))
}

#[cfg(test)]
mod tests;
