//! The checker's route rules (G006 to G009) and the count of crossings (W001).
//!
//! The kernel is told no stroke widths and no directions, so both are read from the
//! rectangles, by the convention of the kernel RFC ("The segment convention"):
//!
//! - a segment runs **across** when its `rect` is wider than high and **down** when it is higher
//!   than wide; its stroke width is the shorter side. A square, or a rectangle without area,
//!   has no direction, joins nothing and touches nothing;
//! - the two **ends** of a segment are its short sides: `Low` is left or top, `High` is right
//!   or bottom;
//! - two consecutive segments **join** when one runs across and one down, both have the same
//!   width, and they share exactly the square of that width at an end of each.
//!
//! As in `check`, each rule is one function per loop and reports in order of `(a, b)`.

use alloc::vec::Vec;

use crate::INK_GAP;
use crate::check::{is_ancestor, room};
use crate::geom::{self, Rect};
use crate::scene::{Admitted, Edge, Finding, Item, Role, Rule, Scene};

mod chain;
mod convention;
mod legs;
mod overlap;

use chain::route_broken;
use convention::cross;
use overlap::edge_overlap;

/// Every violation of G006 to G009, appended to `out` in order of `(rule, a, b)`. Exceptions
/// are applied by [`crate::check`], which calls this.
pub fn check_routes(whole: &Admitted, out: &mut Vec<Finding>) {
    let whole = whole.scene();
    edge_through_box(whole, out);
    edge_overlap(whole, out);
    edge_over_label(whole, out);
    route_broken(whole, out);
}

/// Whether an item is something an edge paints.
fn is_painted_route(role: Role) -> bool {
    matches!(role, Role::Segment | Role::Mark)
}

fn edge_of(whole: &Scene, item: Item) -> Option<Edge> {
    if let Some(e) = item.edge
        && let Some(edge) = whole.edges.get(e)
    {
        return Some(*edge);
    }
    None
}

/// The finding for two items closer than `least` on both axes. `dx` and `dy` are how much
/// farther apart the nearer sides have to be on that axis alone. A rectangle without area holds
/// no ink and is never too near.
fn require_clear(
    rule: Rule,
    least: i32,
    i: usize,
    j: usize,
    a: Rect,
    b: Rect,
    out: &mut Vec<Finding>,
) {
    let gap_x = geom::gap_x(a, b);
    let gap_y = geom::gap_y(a, b);
    if has_area(a) && has_area(b) && gap_x < least && gap_y < least {
        out.push(Finding {
            rule,
            a: i,
            b: Some(j),
            dx: least.saturating_sub(gap_x),
            dy: least.saturating_sub(gap_y),
        });
    }
}

fn has_area(r: Rect) -> bool {
    geom::width(r) > 0 && geom::height(r) > 0
}

/// The finding for two own-route items (a mark and a non-incident segment or disjoint/head mark)
/// that touch or overlap (`gap_x <= 0 && gap_y <= 0`). `dx` and `dy` are the size of their
/// common rectangle, or `(0, 0)` when they only touch.
fn require_separated(rule: Rule, i: usize, j: usize, a: Rect, b: Rect, out: &mut Vec<Finding>) {
    if geom::gap_x(a, b) <= 0 && geom::gap_y(a, b) <= 0 {
        let (dx, dy) = match geom::intersection(a, b) {
            Some(common) => (geom::width(common), geom::height(common)),
            None => (0, 0),
        };
        out.push(Finding {
            rule,
            a: i,
            b: Some(j),
            dx,
            dy,
        });
    }
}

/// The finding for two segments of one route that meet, with the size of their common
/// rectangle.
fn require_disjoint(rule: Rule, i: usize, j: usize, a: Rect, b: Rect, out: &mut Vec<Finding>) {
    if let Some(common) = geom::intersection(a, b) {
        out.push(Finding {
            rule,
            a: i,
            b: Some(j),
            dx: geom::width(common),
            dy: geom::height(common),
        });
    }
}

/// G006: a segment or a mark comes within [`INK_GAP`] of a box that is not an ancestor of
/// either endpoint of its edge, the endpoints included. Only what joins a box may touch it (see
/// [`least_from_box`]). `a` is the segment or mark, `b` the box.
fn edge_through_box(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
            && is_painted_route(item.role)
            && let Some(edge) = edge_of(whole, *item)
        {
            boxes_met(whole, i, *item, edge, out);
        }
        i = i.saturating_add(1);
    }
}

fn boxes_met(whole: &Scene, i: usize, item: Item, edge: Edge, out: &mut Vec<Finding>) {
    let mut j: usize = 0;
    while j < whole.items.len() {
        if let Some(other) = whole.items.get(j)
            && other.role == Role::Box
        {
            box_met(whole, (i, item), edge, (j, *other), out);
        }
        j = j.saturating_add(1);
    }
}

/// One box against one item of a route. A route keeps off a box that holds neither of its
/// ends. It may be inside one that does and may cross its border, but not run along it.
fn box_met(
    whole: &Scene,
    (i, item): (usize, Item),
    edge: Edge,
    (j, other): (usize, Item),
    out: &mut Vec<Finding>,
) {
    if holds_an_end(whole, j, edge) {
        if item.role == Role::Segment
            && let Some(side) = run_along(item.rect, other.rect, other.slot)
        {
            require_clear(Rule::EdgeThroughBox, INK_GAP, i, j, item.rect, side, out);
        }
    } else {
        let least = least_from_box(i, item.role, edge, j);
        require_clear(
            Rule::EdgeThroughBox,
            least,
            i,
            j,
            item.rect,
            other.rect,
            out,
        );
    }
}

fn holds_an_end(whole: &Scene, j: usize, edge: Edge) -> bool {
    if is_ancestor(whole, j, edge.from) {
        true
    } else {
        is_ancestor(whole, j, edge.to)
    }
}

/// The side of a border that a segment comes within [`INK_GAP`] of while running the same way:
/// the top or bottom for a segment at least as wide as it is high, the left or right for one at
/// least as high as it is wide. The border is what `outer` has and `inner` has not.
fn run_along(segment: Rect, outer: Rect, inner: Rect) -> Option<Rect> {
    let across = geom::width(segment) >= geom::height(segment);
    let upright = geom::height(segment) >= geom::width(segment);
    let top = Rect {
        y1: inner.y0,
        ..outer
    };
    let bottom = Rect {
        y0: inner.y1,
        ..outer
    };
    let left = Rect {
        x1: inner.x0,
        ..outer
    };
    let right = Rect {
        x0: inner.x1,
        ..outer
    };
    if across && near(segment, top) {
        Some(top)
    } else if across && near(segment, bottom) {
        Some(bottom)
    } else if upright && near(segment, left) {
        Some(left)
    } else if upright && near(segment, right) {
        Some(right)
    } else {
        None
    }
}

/// Whether two rectangles with area are closer than [`INK_GAP`] on both axes.
fn near(a: Rect, b: Rect) -> bool {
    if has_area(a) && has_area(b) {
        geom::gap_x(a, b) < INK_GAP && geom::gap_y(a, b) < INK_GAP
    } else {
        false
    }
}

/// How near item `i` of `edge` may come to box `j`. The first segment may touch `from`, the last
/// segment `to`, and a mark either of them; none may reach inside. Everything else keeps
/// [`INK_GAP`].
fn least_from_box(i: usize, role: Role, edge: Edge, j: usize) -> i32 {
    let joined = match role {
        Role::Mark => either_index(j, edge.from, j, edge.to),
        Role::Segment => either_end(i, edge, j),
        Role::Box | Role::Label | Role::Curve => false,
    };
    if joined { 0 } else { INK_GAP }
}

/// Whether `a` is `b` or `c` is `d`.
fn either_index(a: usize, b: usize, c: usize, d: usize) -> bool {
    a == b || c == d
}

/// Whether segment `i` is the end of `edge` that reaches box `j`.
pub(crate) fn either_end(i: usize, edge: Edge, j: usize) -> bool {
    let at_from = if i == edge.first {
        j == edge.from
    } else {
        false
    };
    let at_to = if i == last_of(edge) {
        j == edge.to
    } else {
        false
    };
    at_from || at_to
}

/// G008: a segment or a mark comes within [`INK_GAP`] of the room of a label, its own edge's
/// label included. `a` is the segment or mark, `b` the label.
fn edge_over_label(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
            && is_painted_route(item.role)
        {
            labels_met(whole, i, item.rect, out);
        }
        i = i.saturating_add(1);
    }
}

fn labels_met(whole: &Scene, i: usize, ink: Rect, out: &mut Vec<Finding>) {
    let mut j: usize = 0;
    while j < whole.items.len() {
        if let Some(other) = whole.items.get(j)
            && other.role == Role::Label
        {
            require_clear(Rule::EdgeOverLabel, INK_GAP, i, j, ink, room(*other), out);
        }
        j = j.saturating_add(1);
    }
}

fn last_of(edge: Edge) -> usize {
    edge.first.saturating_add(edge.count).saturating_sub(1)
}

fn rect_of(whole: &Scene, i: usize) -> Option<Rect> {
    if let Some(item) = whole.items.get(i) {
        return Some(item.rect);
    }
    None
}

/// The places where segments of two different edges cross (W001), as pairs of edge indexes,
/// lower first, sorted. A pair of edges appears once for each pair of their segments that
/// cross. Trunks and exceptions do not change the count.
#[must_use]
pub fn crossings(whole: &Admitted) -> Vec<(usize, usize)> {
    let whole = whole.scene();
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut e: usize = 0;
    while e < whole.edges.len() {
        crossings_of(whole, e, &mut out);
        e = e.saturating_add(1);
    }
    out
}

fn crossings_of(whole: &Scene, e: usize, out: &mut Vec<(usize, usize)>) {
    let mut f = e.saturating_add(1);
    while f < whole.edges.len() {
        crossings_between(whole, e, f, out);
        f = f.saturating_add(1);
    }
}

fn crossings_between(whole: &Scene, e: usize, f: usize, out: &mut Vec<(usize, usize)>) {
    if let Some(first) = whole.edges.get(e)
        && let Some(second) = whole.edges.get(f)
    {
        let end = first.first.saturating_add(first.count);
        let mut i = first.first;
        while i < end {
            if let Some(ink) = rect_of(whole, i) {
                crossings_at(whole, ink, *second, (e, f), out);
            }
            i = i.saturating_add(1);
        }
    }
}

fn crossings_at(
    whole: &Scene,
    ink: Rect,
    edge: Edge,
    pair: (usize, usize),
    out: &mut Vec<(usize, usize)>,
) {
    let end = edge.first.saturating_add(edge.count);
    let mut j = edge.first;
    while j < end {
        if let Some(other) = rect_of(whole, j)
            && cross(ink, other)
        {
            out.push(pair);
        }
        j = j.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;
