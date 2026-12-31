//! G007: two lines that run into each other.

use alloc::vec::Vec;

use crate::INK_GAP;
use crate::curve::{CurvePiece, curve_meets_rect_gap, pieces_meet, transverse_crossing};
use crate::geom::{Point, Rect};
use crate::scene::{Curve, Finding, Head, Rule, Scene};

use super::{at_contact, end_contact, end_of, finding, joins_there, rects_near, start_contact};

/// G007 between two curves. `a` is the earlier one.
pub(super) fn between(whole: &Scene, out: &mut Vec<Finding>) {
    let mut k: usize = 0;
    while k < whole.curved.curves.len() {
        if let Some(line) = whole.curved.curves.get(k) {
            later_met(whole, k, *line, out);
        }
        k = k.saturating_add(1);
    }
}

fn later_met(whole: &Scene, k: usize, line: Curve, out: &mut Vec<Finding>) {
    let mut n = k.saturating_add(1);
    while n < whole.curved.curves.len() {
        if let Some(other) = whole.curved.curves.get(n)
            && lines_clash(whole, line, *other)
        {
            out.push(finding(Rule::CurvesMeet, line.item, Some(other.item)));
        }
        n = n.saturating_add(1);
    }
}

/// Whether two curves come within [`INK_GAP`] of one another other than by crossing at 30
/// degrees or more, or right at a contact they share.
fn lines_clash(whole: &Scene, line: Curve, other: Curve) -> bool {
    if heads_clash(whole, line, other) {
        return true;
    }
    if heads_clash(whole, other, line) {
        return true;
    }
    let mut k = line.first;
    while k < end_of(line) {
        if let Some(piece) = whole.curved.pieces.get(k)
            && piece_clashes_line(whole, line, *piece, other)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

fn piece_clashes_line(whole: &Scene, line: Curve, piece: CurvePiece, other: Curve) -> bool {
    let mut n = other.first;
    while n < end_of(other) {
        if let Some(second) = whole.curved.pieces.get(n)
            && pieces_meet(piece, *second)
            && !transverse_crossing(piece, *second)
            && !share_port(whole, (line, piece), (other, *second))
        {
            return true;
        }
        n = n.saturating_add(1);
    }
    false
}

/// Whether the two pieces are at a contact that their lines share: several lines may leave one
/// port or come to one. Lines that share both contacts are not excused, for one could hide the
/// other all the way.
fn share_port(
    whole: &Scene,
    (line, piece): (Curve, CurvePiece),
    (other, second): (Curve, CurvePiece),
) -> bool {
    let (start, end) = (start_contact(whole, line), end_contact(whole, line));
    let (from, to) = (start_contact(whole, other), end_contact(whole, other));
    if same_point(start, from) {
        return !same_point(end, to) && both_at(whole, piece, second, start);
    }
    if same_point(end, to) {
        return both_at(whole, piece, second, end);
    }
    if same_point(start, to) {
        return !same_point(end, from) && both_at(whole, piece, second, start);
    }
    same_point(end, from) && both_at(whole, piece, second, end)
}

fn both_at(whole: &Scene, piece: CurvePiece, second: CurvePiece, p: Point) -> bool {
    at_contact(whole, piece, p) && at_contact(whole, second, p)
}

pub(super) fn same_point(a: Point, b: Point) -> bool {
    a.x == b.x && a.y == b.y
}

/// Whether a head of `line` comes within [`INK_GAP`] of the ink of `other`, other than where
/// `other` has a contact at the tip of the head.
fn heads_clash(whole: &Scene, line: Curve, other: Curve) -> bool {
    if head_meets(whole, line.head, other) {
        return true;
    }
    head_meets(whole, line.tail, other)
}

fn head_meets(whole: &Scene, head: Option<Head>, other: Curve) -> bool {
    match head {
        Some(head) => {
            let tip = Rect {
                x0: head.tip.x,
                y0: head.tip.y,
                x1: head.tip.x,
                y1: head.tip.y,
            };
            if foreign_head(other.head, head) {
                return true;
            }
            if foreign_head(other.tail, head) {
                return true;
            }
            passes_head(whole, other, head.ink, tip)
        }
        None => false,
    }
}

/// Whether two heads are near one another and point at two places.
fn foreign_head(second: Option<Head>, head: Head) -> bool {
    match second {
        Some(second) => {
            rects_near(second.ink, head.ink, INK_GAP) && !same_point(second.tip, head.tip)
        }
        None => false,
    }
}

fn passes_head(whole: &Scene, line: Curve, ink: Rect, tip: Rect) -> bool {
    let mut k = line.first;
    while k < end_of(line) {
        if let Some(piece) = whole.curved.pieces.get(k)
            && curve_meets_rect_gap(*piece, ink, INK_GAP)
            && !joins_there(whole, line, *piece, tip)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}
