//! G006 at the boxes a line belongs to: it does not come back to a box it ends at, does not get
//! out of one it goes into, and does not run along the border of one that holds an end of it.
//!
//! The piece of a line at its contact with a box is its first or its last. G009 holds that piece
//! to the outer side of the port it leaves from, or to the inner side for a line that goes
//! inward, so it is never inside a rectangle it leaves, however long it is. All that comes after
//! it is **beyond the contact** and keeps off the box like any other box.

use crate::INK_GAP;
use crate::check::is_ancestor;
use crate::curve::{
    CurvePiece, curve_in_rect, curve_meets_rect_gap, pieces_meet, transverse_crossing,
};
use crate::geom::{Point, Rect};
use crate::scene::{Curve, Item, Scene, Shape};

use super::ends::shape_of;
use super::{axis_of, end_of, head_near, pieces_near};

/// The pieces of a line that are beyond its contacts with a box: from `first` up to `end`.
#[derive(Clone, Copy)]
struct Beyond {
    first: usize,
    end: usize,
}

fn beyond(line: Curve, j: usize) -> Beyond {
    let first = if j == line.from {
        line.first.saturating_add(1)
    } else {
        line.first
    };
    let end = if j == line.to {
        end_of(line).saturating_sub(1)
    } else {
        end_of(line)
    };
    Beyond { first, end }
}

/// Whether the line does at box `j`, an end of it, what it may not.
pub(super) fn wrong_at_end(whole: &Scene, line: Curve, j: usize, other: Item) -> bool {
    if goes_inward(whole, line, j) {
        return gets_out(whole, line, j, other);
    }
    comes_back(whole, line, j, other)
}

/// Whether box `j`, an end of the line, holds its other end.
fn goes_inward(whole: &Scene, line: Curve, j: usize) -> bool {
    if is_ancestor(whole, j, line.from) {
        return true;
    }
    is_ancestor(whole, j, line.to)
}

/// Whether a line that leaves box `j` outward comes near it again. A box with an outline of its
/// own is that outline: between it and the rectangle there is room.
fn comes_back(whole: &Scene, line: Curve, j: usize, other: Item) -> bool {
    if j != line.to && head_near(line.head, other.rect, INK_GAP) {
        return true;
    }
    if j != line.from && head_near(line.tail, other.rect, INK_GAP) {
        return true;
    }
    let run = beyond(line, j);
    match shape_of(whole, j) {
        Some(outline) => back_to_outline(whole, line, run, outline, other),
        None => pieces_near(whole, run.first, run.end, other.rect, INK_GAP),
    }
}

/// Whether the line comes near the outline beyond its contacts, or is inside it: no piece may
/// reach the slot, the one at the contact included, and what never meets the outline is outside
/// all along when one point of it is.
fn back_to_outline(whole: &Scene, line: Curve, run: Beyond, outline: Shape, other: Item) -> bool {
    if pieces_near(whole, line.first, end_of(line), other.slot, 0) {
        return true;
    }
    if meets_outline(whole, run, outline, false) {
        return true;
    }
    run.first < run.end && !leaves_rect(whole, run, other.rect)
}

/// Whether some piece of the run starts or ends at a point that is not inside `r`.
fn leaves_rect(whole: &Scene, run: Beyond, r: Rect) -> bool {
    let mut k = run.first;
    while k < run.end {
        if let Some(piece) = whole.curved.pieces.get(k)
            && ends_outside(*piece, r)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

fn ends_outside(piece: CurvePiece, r: Rect) -> bool {
    if !strictly_in(r, piece.p0) {
        return true;
    }
    !strictly_in(r, piece.p3)
}

fn strictly_in(r: Rect, p: Point) -> bool {
    r.x0 < p.x && p.x < r.x1 && r.y0 < p.y && p.y < r.y1
}

/// Whether a line from box `j` to something in it gets out of it, or onto its border beyond the
/// contact. The border is what the rectangle has and the slot has not, or the drawn outline.
fn gets_out(whole: &Scene, line: Curve, j: usize, other: Item) -> bool {
    let entire = Beyond {
        first: line.first,
        end: end_of(line),
    };
    if some_out(whole, entire, other.rect, true) {
        return true;
    }
    let run = beyond(line, j);
    match shape_of(whole, j) {
        Some(outline) => meets_outline(whole, run, outline, false),
        None => some_out(whole, run, other.slot, false),
    }
}

/// Whether ink of the run is out of `r`; `thin` asks that of the middle of the line only.
fn some_out(whole: &Scene, run: Beyond, r: Rect, thin: bool) -> bool {
    let mut k = run.first;
    while k < run.end {
        if let Some(piece) = whole.curved.pieces.get(k)
            && piece_out(*piece, r, thin)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

fn piece_out(piece: CurvePiece, r: Rect, thin: bool) -> bool {
    let half = if thin { 0 } else { piece.half };
    !curve_in_rect(CurvePiece { half, ..piece }, r)
}

/// Whether a piece of the run comes near a piece of the outline; one that stands at 30 degrees
/// or more to it does not count when the line `may_cross`.
fn meets_outline(whole: &Scene, run: Beyond, outline: Shape, may_cross: bool) -> bool {
    let mut k = run.first;
    while k < run.end {
        if let Some(piece) = whole.curved.pieces.get(k)
            && piece_meets_outline(whole, *piece, outline, may_cross)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

fn piece_meets_outline(whole: &Scene, piece: CurvePiece, outline: Shape, may_cross: bool) -> bool {
    let end = outline
        .envelope
        .first_boundary
        .saturating_add(outline.envelope.boundary_count);
    let mut n = outline.envelope.first_boundary;
    while n < end {
        if let Some(border) = whole.curved.boundaries.get(n)
            && pieces_meet(piece, *border)
            && !crosses(piece, *border, may_cross)
        {
            return true;
        }
        n = n.saturating_add(1);
    }
    false
}

fn crosses(piece: CurvePiece, border: CurvePiece, may_cross: bool) -> bool {
    if may_cross {
        return transverse_crossing(piece, border);
    }
    false
}

/// Whether the line runs along the border of a box that holds an end of it without being one. It
/// may cross that border, at 30 degrees or more, as a route may.
pub(super) fn runs_along(whole: &Scene, line: Curve, j: usize, other: Item) -> bool {
    match shape_of(whole, j) {
        Some(outline) => meets_outline(whole, beyond(line, j), outline, true),
        None => along_sides(whole, line, other.rect, other.slot),
    }
}

/// The four sides of a border: what `outer` has and `inner` has not.
fn along_sides(whole: &Scene, line: Curve, outer: Rect, inner: Rect) -> bool {
    let top = Rect {
        y1: inner.y0,
        ..outer
    };
    if along(whole, line, top) {
        return true;
    }
    let bottom = Rect {
        y0: inner.y1,
        ..outer
    };
    if along(whole, line, bottom) {
        return true;
    }
    let left = Rect {
        x1: inner.x0,
        ..outer
    };
    if along(whole, line, left) {
        return true;
    }
    let right = Rect {
        x0: inner.x1,
        ..outer
    };
    along(whole, line, right)
}

/// Whether a piece of the line comes near a side of a border and does not cross it well.
fn along(whole: &Scene, line: Curve, side: Rect) -> bool {
    let mut k = line.first;
    while k < end_of(line) {
        if let Some(piece) = whole.curved.pieces.get(k)
            && curve_meets_rect_gap(*piece, side, INK_GAP)
            && !transverse_crossing(*piece, axis_of(side))
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}
