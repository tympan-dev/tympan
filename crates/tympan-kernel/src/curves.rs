//! The rules for lines that do not run along the axes: curves, straight slanted connectors,
//! their arrowheads, and where any line joins a box whose outline is not its rectangle (G002,
//! G006 to G009). The canvas rule is that of every item: admission holds a curve's ink inside
//! its item's `rect`.
//!
//! A finding names items: `a` is the item of the curve, `b` the item it meets. The amounts are
//! zero, as for strokes: the move that clears a curve needs division.
//!
//! Two words are used throughout:
//!
//! - the **contact** of an end is the point where the line joins what it ends at: the tip of its
//!   arrowhead, or the end of its last piece when it has none;
//! - a piece is **at** a contact when all its ink is within four clearances of it.

use alloc::vec::Vec;

use crate::INK_GAP;
use crate::check::{is_ancestor, room};
use crate::curve::{
    CurveKind, CurvePiece, curve_in_rect, curve_meets_rect, curve_meets_rect_gap,
    transverse_crossing,
};
use crate::geom::{self, Point, Rect};
use crate::scene::{Admitted, Curve, Finding, Head, Item, Role, Rule, Scene};

mod clash;
mod ends;
mod own;

use clash::between;
use ends::{broken, overfull, routes_off};
use own::{runs_along, wrong_at_end};

/// How far short of a label a line that points at it may stop, on each axis.
pub const LEAD_GAP: i32 = 4 * INK_GAP;

/// The G006, G007, G008, G009 and G002 findings of the curves and the shaped boxes, in the
/// order of [`Rule`].
pub fn check_curves(admitted: &Admitted, out: &mut Vec<Finding>) {
    let whole = admitted.scene();
    on_items(whole, Rule::CurveThroughBox, out);
    on_items(whole, Rule::CurveOverRoute, out);
    on_items(whole, Rule::CurveOverLabel, out);
    between(whole, out);
    routes_off(whole, out);
    broken(whole, out);
    overfull(whole, out);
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

/// Every curve against every item, for one of the three rules that pair them.
fn on_items(whole: &Scene, rule: Rule, out: &mut Vec<Finding>) {
    let mut k: usize = 0;
    while k < whole.curved.curves.len() {
        if let Some(line) = whole.curved.curves.get(k) {
            items_on(whole, *line, rule, out);
        }
        k = k.saturating_add(1);
    }
}

fn items_on(whole: &Scene, line: Curve, rule: Rule, out: &mut Vec<Finding>) {
    let mut j: usize = 0;
    while j < whole.items.len() {
        if let Some(other) = whole.items.get(j)
            && hits(whole, line, j, *other, rule)
        {
            out.push(finding(rule, line.item, Some(j)));
        }
        j = j.saturating_add(1);
    }
}

fn hits(whole: &Scene, line: Curve, j: usize, other: Item, rule: Rule) -> bool {
    match rule {
        Rule::CurveThroughBox => hits_box(whole, line, j, other),
        Rule::CurveOverRoute => hits_route(whole, line, j, other),
        Rule::CurveOverLabel => hits_label(whole, line, j, other),
        _ => false,
    }
}

/// G006: the ink comes within [`INK_GAP`] of a box that neither is nor holds an end of the line,
/// or the line does at one that is or does what `own` says it may not.
fn hits_box(whole: &Scene, line: Curve, j: usize, other: Item) -> bool {
    if other.role != Role::Box {
        return false;
    }
    if j == line.from || j == line.to {
        return wrong_at_end(whole, line, j, other);
    }
    if is_ancestor(whole, j, line.from) {
        return runs_along(whole, line, j, other);
    }
    if is_ancestor(whole, j, line.to) {
        return runs_along(whole, line, j, other);
    }
    ink_meets(whole, line, other.rect, INK_GAP)
}

/// G008: the ink comes within [`INK_GAP`] of the room of a label, or onto the room of a label
/// that the line points at or that stands in a box it leaves outward.
fn hits_label(whole: &Scene, line: Curve, j: usize, other: Item) -> bool {
    if other.role != Role::Label {
        return false;
    }
    ink_meets(whole, line, room(other), gap_to_label(whole, line, j))
}

/// The distance a line keeps from label `j`. The words of a box at its end are behind the
/// border the line leaves, and the words it points at are where it goes.
fn gap_to_label(whole: &Scene, line: Curve, j: usize) -> i32 {
    if own_words(whole, line.from, line.to, j) {
        return 0;
    }
    if own_words(whole, line.to, line.from, j) {
        return 0;
    }
    INK_GAP
}

fn own_words(whole: &Scene, end: usize, other: usize, j: usize) -> bool {
    if j == end {
        return true;
    }
    is_ancestor(whole, end, j) && !is_ancestor(whole, end, other)
}

/// Whether a piece or a head of the line comes within `gap` of `target`.
fn ink_meets(whole: &Scene, line: Curve, target: Rect, gap: i32) -> bool {
    if head_near(line.head, target, gap) {
        return true;
    }
    if head_near(line.tail, target, gap) {
        return true;
    }
    pieces_near(whole, line.first, end_of(line), target, gap)
}

fn end_of(line: Curve) -> usize {
    line.first.saturating_add(line.count)
}

fn pieces_near(whole: &Scene, first: usize, end: usize, target: Rect, gap: i32) -> bool {
    let mut k = first;
    while k < end {
        if let Some(piece) = whole.curved.pieces.get(k)
            && curve_meets_rect_gap(*piece, target, gap)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

/// Whether a head is closer than `gap` to `target` on both axes.
fn head_near(head: Option<Head>, target: Rect, gap: i32) -> bool {
    match head {
        Some(head) => rects_near(head.ink, target, gap),
        None => false,
    }
}

fn rects_near(a: Rect, b: Rect, gap: i32) -> bool {
    if geom::width(b) <= 0 || geom::height(b) <= 0 {
        return false;
    }
    geom::gap_x(a, b) < gap && geom::gap_y(a, b) < gap
}

/// G007 with a segment or a mark of a route: they come within [`INK_GAP`] of one another and do
/// not cross at 30 degrees or more. At its contact the line may touch what the contact is on, and a
/// line that goes on from a segment is not compared with that segment.
fn hits_route(whole: &Scene, line: Curve, j: usize, other: Item) -> bool {
    if other.role != Role::Segment && other.role != Role::Mark {
        return false;
    }
    if j == line.from || j == line.to {
        return false;
    }
    if loose_head_near(line.head, other.rect) {
        return true;
    }
    if loose_head_near(line.tail, other.rect) {
        return true;
    }
    pieces_clash(whole, line, other)
}

/// Whether a head is near `target`, and its tip is not on `target`.
fn loose_head_near(head: Option<Head>, target: Rect) -> bool {
    match head {
        Some(head) => rects_near(head.ink, target, INK_GAP) && !point_in(target, head.tip),
        None => false,
    }
}

fn pieces_clash(whole: &Scene, line: Curve, other: Item) -> bool {
    let mut k = line.first;
    while k < end_of(line) {
        if let Some(piece) = whole.curved.pieces.get(k)
            && piece_clashes(*piece, other)
            && !joins_there(whole, line, *piece, other.rect)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

fn piece_clashes(piece: CurvePiece, other: Item) -> bool {
    if !curve_meets_rect(piece, other.rect) {
        return false;
    }
    if other.role != Role::Segment {
        return true;
    }
    !transverse_crossing(piece, axis_of(other.rect))
}

/// A line the way a segment runs: across when it is at least as wide as high, else down.
fn axis_of(r: Rect) -> CurvePiece {
    let along = if geom::width(r) >= geom::height(r) {
        Point { x: r.x1, y: r.y0 }
    } else {
        Point { x: r.x0, y: r.y1 }
    };
    CurvePiece {
        p0: Point { x: r.x0, y: r.y0 },
        p3: along,
        kind: CurveKind::Line,
        half: 0,
    }
}

/// Whether a contact of the line is on `target` and the piece still at that contact.
fn joins_there(whole: &Scene, line: Curve, piece: CurvePiece, target: Rect) -> bool {
    let start = start_contact(whole, line);
    if point_in(target, start) && at_contact(whole, piece, start) {
        return true;
    }
    let end = end_contact(whole, line);
    point_in(target, end) && at_contact(whole, piece, end)
}

/// Whether all ink of the piece is within four clearances of the contact `p` on each axis. Beyond
/// that, what shares a port has to have parted.
fn at_contact(whole: &Scene, piece: CurvePiece, p: Point) -> bool {
    let two = whole.clearance.saturating_add(whole.clearance);
    let reach = two.saturating_add(two);
    let port = Rect {
        x0: p.x.saturating_sub(reach),
        y0: p.y.saturating_sub(reach),
        x1: p.x.saturating_add(reach),
        y1: p.y.saturating_add(reach),
    };
    curve_in_rect(piece, port)
}

fn point_in(r: Rect, p: Point) -> bool {
    r.x0 <= p.x && p.x <= r.x1 && r.y0 <= p.y && p.y <= r.y1
}

fn start_contact(whole: &Scene, line: Curve) -> Point {
    match line.tail {
        Some(tail) => tail.tip,
        None => match whole.curved.pieces.get(line.first) {
            Some(piece) => piece.p0,
            None => Point { x: 0, y: 0 },
        },
    }
}

fn end_contact(whole: &Scene, line: Curve) -> Point {
    match line.head {
        Some(head) => head.tip,
        None => match whole.curved.pieces.get(end_of(line).saturating_sub(1)) {
            Some(piece) => piece.p3,
            None => Point { x: 0, y: 0 },
        },
    }
}

#[cfg(test)]
mod tests;
