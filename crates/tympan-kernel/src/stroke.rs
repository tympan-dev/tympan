//! The rules for the straight pieces of charts: each stays in the canvas and in its box, and
//! keeps [`INK_GAP`] from every label (G001, G002, G013).
//!
//! The strokes are listed by group, so each rule is one pass that remembers the first group it
//! has not yet reported: one finding for each group, and for G013 for each label and group. The
//! amounts are zero: the move that clears a slanted line needs division, and is computed by the
//! caller for its message.

use alloc::vec::Vec;

use crate::INK_GAP;
use crate::check::{is_ancestor, room};
use crate::geom::{self, Point, Rect};
use crate::scene::{Admitted, Finding, Role, Rule, Scene, Stroke, StrokeGroupKind};
use crate::snap::times;

/// The G001, G002, G013, G006 and G009 findings of the strokes, in that order.
pub fn check_strokes(admitted: &Admitted, out: &mut Vec<Finding>) {
    let whole = admitted.scene();
    outside_canvas(whole, out);
    outside_parent(whole, out);
    on_labels(whole, out);
    on_boxes(whole, out);
    broken_arrows(whole, out);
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

/// G006. `a` is the box, `b` the group.
fn on_boxes(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
            && item.role == Role::Box
        {
            strokes_on_box(whole, i, item.rect, out);
        }
        i = i.saturating_add(1);
    }
}

fn strokes_on_box(whole: &Scene, i: usize, boxed: Rect, out: &mut Vec<Finding>) {
    let mut unreported: usize = 0;
    let mut k: usize = 0;
    while k < whole.strokes.len() {
        if let Some(piece) = whole.strokes.get(k)
            && piece.group >= unreported
            && blocks_boxes(whole, piece.group)
            && !holds_stroke(whole, i, piece.parent)
            && stroke_meets(*piece, boxed)
        {
            out.push(finding(Rule::StrokeThroughBox, i, Some(piece.group)));
            unreported = piece.group.saturating_add(1);
        }
        k = k.saturating_add(1);
    }
}

/// Whether `group` is listed as a non-`PassBox` group (`Line` or `Arrow`).
fn blocks_boxes(whole: &Scene, group: usize) -> bool {
    matches!(
        group_kind(whole, group),
        Some(StrokeGroupKind::Line | StrokeGroupKind::Arrow { .. })
    )
}

fn group_kind(whole: &Scene, group: usize) -> Option<StrokeGroupKind> {
    let mut k: usize = 0;
    while k < whole.groups.len() {
        if let Some(entry) = whole.groups.get(k)
            && entry.group == group
        {
            return Some(entry.kind);
        }
        k = k.saturating_add(1);
    }
    None
}

/// Whether box `box_index` is the stroke's `parent` or an ancestor of it.
fn holds_stroke(whole: &Scene, box_index: usize, parent: Option<usize>) -> bool {
    match parent {
        Some(p) => box_index == p || is_ancestor(whole, box_index, p),
        None => false,
    }
}

/// G009. `a` is the arrow group, `b` is absent.
fn broken_arrows(whole: &Scene, out: &mut Vec<Finding>) {
    let mut k: usize = 0;
    while k < whole.groups.len() {
        if let Some(entry) = whole.groups.get(k)
            && let StrokeGroupKind::Arrow {
                from_group,
                to_group,
            } = entry.kind
            && !arrow_joined(whole, entry.group, from_group, to_group)
        {
            out.push(finding(Rule::StrokeBroken, entry.group, None));
        }
        k = k.saturating_add(1);
    }
}

fn arrow_joined(whole: &Scene, group: usize, from_group: usize, to_group: usize) -> bool {
    match group_ends(whole, group) {
        Some((first, last)) => {
            let start = point_ink(first.a, first.half);
            let end = point_ink(last.b, last.half);
            touches_group(whole, start, from_group) && touches_group(whole, end, to_group)
        }
        None => false,
    }
}

/// The first and last stroke belonging to `group`.
fn group_ends(whole: &Scene, group: usize) -> Option<(Stroke, Stroke)> {
    let mut found: Option<(Stroke, Stroke)> = None;
    let mut k: usize = 0;
    while k < whole.strokes.len() {
        if let Some(piece) = whole.strokes.get(k)
            && piece.group == group
        {
            found = match found {
                Some((first, _)) => Some((first, *piece)),
                None => Some((*piece, *piece)),
            };
        }
        k = k.saturating_add(1);
    }
    found
}

/// The swept square of a stroke at one endpoint `p`.
fn point_ink(p: Point, half: i32) -> Rect {
    Rect {
        x0: p.x.saturating_sub(half),
        y0: p.y.saturating_sub(half),
        x1: p.x.saturating_add(half),
        y1: p.y.saturating_add(half),
    }
}

/// Whether `end` touches or overlaps the ink box of some stroke in `target`.
fn touches_group(whole: &Scene, end: Rect, target: usize) -> bool {
    let mut k: usize = 0;
    while k < whole.strokes.len() {
        if let Some(piece) = whole.strokes.get(k)
            && piece.group == target
            && rects_touch(end, ink(*piece))
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

fn rects_touch(a: Rect, b: Rect) -> bool {
    geom::gap_x(a, b) <= 0 && geom::gap_y(a, b) <= 0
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
