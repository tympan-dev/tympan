//! Where lines end (G009), and what a drawn outline leaves of the room of its box (G002).

use alloc::vec::Vec;

use crate::INK_GAP;
use crate::check::{is_ancestor, room};
use crate::curve::{CurveKind, CurvePiece};
use crate::geom::{self, Point, Rect};
use crate::route::either_end;
use crate::scene::{Curve, Edge, Finding, Head, Item, Role, Rule, Scene, Shape};
use crate::shape::{PortSpan, outward_dot, point_on_port, port_departure_ok, slot_in_shape};

use super::clash::same_point;
use super::{LEAD_GAP, end_contact, end_of, finding, pieces_near, point_in, start_contact};

/// G009: a route ends at the rectangle of a shaped box where the outline is not, and no curve
/// takes it on to the outline. `a` is the segment, `b` the box.
pub(super) fn routes_off(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
            && item.role == Role::Segment
            && let Some(e) = item.edge
            && let Some(edge) = whole.edges.get(e)
        {
            ends_off(whole, i, *item, *edge, out);
        }
        i = i.saturating_add(1);
    }
}

fn ends_off(whole: &Scene, i: usize, item: Item, edge: Edge, out: &mut Vec<Finding>) {
    let mut j: usize = 0;
    while j < whole.items.len() {
        if let Some(other) = whole.items.get(j)
            && either_end(i, edge, j)
            && stops_short(whole, i, item.rect, j, other.rect)
        {
            out.push(finding(Rule::RouteOffOutline, i, Some(j)));
        }
        j = j.saturating_add(1);
    }
}

fn stops_short(whole: &Scene, i: usize, ink: Rect, j: usize, frame: Rect) -> bool {
    match shape_of(whole, j) {
        Some(outline) => {
            if goes_on(whole, i, j) {
                return false;
            }
            !ends_on_outline(whole, outline, ink, frame)
        }
        None => false,
    }
}

/// Whether a curve joins segment `i` and box `j`.
fn goes_on(whole: &Scene, i: usize, j: usize) -> bool {
    let mut k: usize = 0;
    while k < whole.curved.curves.len() {
        if let Some(line) = whole.curved.curves.get(k)
            && joins_both(*line, i, j)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

fn joins_both(line: Curve, i: usize, j: usize) -> bool {
    if line.from == i {
        return line.to == j;
    }
    line.to == i && line.from == j
}

/// Whether the short side by which a segment touches `frame` lies on a port of the outline.
fn ends_on_outline(whole: &Scene, outline: Shape, ink: Rect, frame: Rect) -> bool {
    let top_left = Point {
        x: ink.x0,
        y: ink.y0,
    };
    let top_right = Point {
        x: ink.x1,
        y: ink.y0,
    };
    let low_right = Point {
        x: ink.x1,
        y: ink.y1,
    };
    let low_left = Point {
        x: ink.x0,
        y: ink.y1,
    };
    if ink.y1 == frame.y0 {
        return on_one_port(whole, outline, low_left, low_right);
    }
    if ink.y0 == frame.y1 {
        return on_one_port(whole, outline, top_left, top_right);
    }
    if ink.x1 == frame.x0 {
        return on_one_port(whole, outline, top_right, low_right);
    }
    if ink.x0 == frame.x1 {
        return on_one_port(whole, outline, top_left, low_left);
    }
    false
}

fn on_one_port(whole: &Scene, outline: Shape, a: Point, b: Point) -> bool {
    let end = outline
        .envelope
        .first_port
        .saturating_add(outline.envelope.port_count);
    let mut k = outline.envelope.first_port;
    while k < end {
        if let Some(port) = whole.curved.ports.get(k)
            && on_outline(whole, outline, *port)
            && point_on_port(a, *port)
            && point_on_port(b, *port)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

/// G009: the line is not one chain, does not join what it says it joins, or runs back over its
/// own head.
pub(super) fn broken(whole: &Scene, out: &mut Vec<Finding>) {
    let mut k: usize = 0;
    while k < whole.curved.curves.len() {
        if let Some(line) = whole.curved.curves.get(k)
            && !joined(whole, *line)
        {
            out.push(finding(Rule::CurveBroken, line.item, None));
        }
        k = k.saturating_add(1);
    }
}

fn joined(whole: &Scene, line: Curve) -> bool {
    if !chained(whole, line) {
        return false;
    }
    if !starts_well(whole, line) {
        return false;
    }
    if !ends_well(whole, line) {
        return false;
    }
    clears_own_heads(whole, line)
}

/// Whether each piece starts exactly where the one before it ends.
fn chained(whole: &Scene, line: Curve) -> bool {
    let mut k = line.first.saturating_add(1);
    while k < end_of(line) {
        if let Some(piece) = whole.curved.pieces.get(k)
            && let Some(before) = whole.curved.pieces.get(k.saturating_sub(1))
            && !same_point(before.p3, piece.p0)
        {
            return false;
        }
        k = k.saturating_add(1);
    }
    true
}

/// One end of a line: its contact, and its piece there read from that end.
#[derive(Clone, Copy)]
struct Arrival {
    contact: Point,
    near: Point,
    next: Point,
    after: Point,
    far: Point,
}

fn starts_well(whole: &Scene, line: Curve) -> bool {
    match whole.curved.pieces.get(line.first) {
        Some(piece) => {
            let (next, after) = controls(*piece);
            let arrival = Arrival {
                contact: start_contact(whole, line),
                near: piece.p0,
                next,
                after,
                far: piece.p3,
            };
            head_holds(line.tail, arrival) && reaches(whole, line.from, line.to, arrival)
        }
        None => false,
    }
}

fn ends_well(whole: &Scene, line: Curve) -> bool {
    match whole.curved.pieces.get(end_of(line).saturating_sub(1)) {
        Some(piece) => {
            let (after, next) = controls(*piece);
            let arrival = Arrival {
                contact: end_contact(whole, line),
                near: piece.p3,
                next,
                after,
                far: piece.p0,
            };
            head_holds(line.head, arrival) && reaches(whole, line.to, line.from, arrival)
        }
        None => false,
    }
}

/// The two inner control points of a piece; those of a straight one are its ends.
fn controls(piece: CurvePiece) -> (Point, Point) {
    match piece.kind {
        CurveKind::Line => (piece.p0, piece.p3),
        CurveKind::Quad { ctrl } => (ctrl, ctrl),
        CurveKind::Cubic { c1, c2 } => (c1, c2),
    }
}

/// Whether a head covers both its tip and the end of the line it is on.
fn head_holds(head: Option<Head>, arrival: Arrival) -> bool {
    match head {
        Some(head) => point_in(head.ink, arrival.contact) && point_in(head.ink, arrival.near),
        None => true,
    }
}

/// Whether an end reaches item `end`: it leaves a box outward from its outline, touches the
/// segment it goes on from, or stops just short of a label. `other` is the item at the other
/// end; a line to something inside the box leaves it inward.
fn reaches(whole: &Scene, end: usize, other: usize, arrival: Arrival) -> bool {
    match whole.items.get(end) {
        Some(item) => match item.role {
            Role::Box => departs(whole, end, *item, is_ancestor(whole, end, other), arrival),
            Role::Segment => point_in(item.rect, arrival.contact),
            Role::Label => leads_to(room(*item), arrival.contact),
            Role::Mark | Role::Curve => false,
        },
        None => false,
    }
}

fn leads_to(target: Rect, p: Point) -> bool {
    let at = Rect {
        x0: p.x,
        y0: p.y,
        x1: p.x,
        y1: p.y,
    };
    geom::gap_x(at, target) <= LEAD_GAP && geom::gap_y(at, target) <= LEAD_GAP
}

/// Whether the line leaves box `end` from its outline: from a port of its shape if it has one,
/// else from a side of its rectangle.
fn departs(whole: &Scene, end: usize, item: Item, inward: bool, arrival: Arrival) -> bool {
    match shape_of(whole, end) {
        Some(outline) => departs_shape(whole, outline, inward, arrival),
        None => departs_rect(item.rect, inward, arrival),
    }
}

pub(super) fn shape_of(whole: &Scene, item: usize) -> Option<Shape> {
    let mut k: usize = 0;
    while k < whole.curved.shapes.len() {
        if let Some(outline) = whole.curved.shapes.get(k)
            && outline.item == item
        {
            return Some(*outline);
        }
        k = k.saturating_add(1);
    }
    None
}

fn departs_shape(whole: &Scene, outline: Shape, inward: bool, arrival: Arrival) -> bool {
    let end = outline
        .envelope
        .first_port
        .saturating_add(outline.envelope.port_count);
    let mut k = outline.envelope.first_port;
    while k < end {
        if let Some(port) = whole.curved.ports.get(k)
            && on_outline(whole, outline, *port)
            && leaves(*port, inward, arrival)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

/// Whether a port lies on the drawn outline: both its ends on the straight piece it names, or,
/// on a curved piece, the one point it is at an end of that piece.
fn on_outline(whole: &Scene, outline: Shape, port: PortSpan) -> bool {
    if port.on_boundary >= outline.envelope.boundary_count {
        return false;
    }
    let at = outline
        .envelope
        .first_boundary
        .saturating_add(port.on_boundary);
    match whole.curved.boundaries.get(at) {
        Some(piece) => match piece.kind {
            CurveKind::Line => on_piece(*piece, port.a) && on_piece(*piece, port.b),
            CurveKind::Quad { .. } | CurveKind::Cubic { .. } => {
                same_point(port.a, port.b) && at_end_of(*piece, port.a)
            }
        },
        None => false,
    }
}

fn on_piece(piece: CurvePiece, p: Point) -> bool {
    point_on_port(
        p,
        PortSpan {
            a: piece.p0,
            b: piece.p3,
            nx: 0,
            ny: 0,
            on_boundary: 0,
        },
    )
}

fn at_end_of(piece: CurvePiece, p: Point) -> bool {
    if same_point(piece.p0, p) {
        return true;
    }
    same_point(piece.p3, p)
}

/// Whether the end is on the port and its piece lies on the outer side of it, or on the inner
/// side for a line that goes inward.
fn leaves(port: PortSpan, inward: bool, arrival: Arrival) -> bool {
    let port = if inward { turned(port) } else { port };
    outward_dot(arrival.contact, arrival.near, port) >= 0
        && port_departure_ok(
            arrival.contact,
            arrival.next,
            arrival.after,
            arrival.far,
            port,
        )
}

fn turned(port: PortSpan) -> PortSpan {
    PortSpan {
        nx: 0_i32.saturating_sub(port.nx),
        ny: 0_i32.saturating_sub(port.ny),
        ..port
    }
}

/// Whether the end leaves one of the four sides of a rectangle.
fn departs_rect(r: Rect, inward: bool, arrival: Arrival) -> bool {
    let top_left = Point { x: r.x0, y: r.y0 };
    let top_right = Point { x: r.x1, y: r.y0 };
    let low_right = Point { x: r.x1, y: r.y1 };
    let low_left = Point { x: r.x0, y: r.y1 };
    if leaves(side(top_left, top_right, 0, -1), inward, arrival) {
        return true;
    }
    if leaves(side(top_right, low_right, 1, 0), inward, arrival) {
        return true;
    }
    if leaves(side(low_left, low_right, 0, 1), inward, arrival) {
        return true;
    }
    leaves(side(top_left, low_left, -1, 0), inward, arrival)
}

fn side(a: Point, b: Point, nx: i32, ny: i32) -> PortSpan {
    PortSpan {
        a,
        b,
        nx,
        ny,
        on_boundary: 0,
    }
}

/// Whether no piece of the line but the two nearest a head comes within [`INK_GAP`] of it.
fn clears_own_heads(whole: &Scene, line: Curve) -> bool {
    let end = end_of(line);
    let after_tail = line.first.saturating_add(2);
    let before_head = end.saturating_sub(2);
    if let Some(head) = line.head
        && pieces_near(whole, line.first, before_head, head.ink, INK_GAP)
    {
        return false;
    }
    if let Some(tail) = line.tail
        && pieces_near(whole, after_tail, end, tail.ink, INK_GAP)
    {
        return false;
    }
    true
}

/// G002: the room a shaped box gives its contents reaches the outline that is drawn.
pub(super) fn overfull(whole: &Scene, out: &mut Vec<Finding>) {
    let mut k: usize = 0;
    while k < whole.curved.shapes.len() {
        if let Some(outline) = whole.curved.shapes.get(k)
            && let Some(item) = whole.items.get(outline.item)
            && !slot_in_shape(
                item.slot,
                outline.envelope,
                &whole.curved.parts,
                &whole.curved.planes,
                &whole.curved.boundaries,
            )
        {
            out.push(finding(Rule::ShapeOverflow, outline.item, None));
        }
        k = k.saturating_add(1);
    }
}
