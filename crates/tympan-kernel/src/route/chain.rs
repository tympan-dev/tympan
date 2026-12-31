//! G009: each route is one chain from its first box to its second, and its marks sit on it.

use alloc::vec::Vec;

use crate::check::is_ancestor;
use crate::geom::{self, Rect};
use crate::scene::{Edge, Finding, Item, Role, Rule, Scene, same_index};

use super::convention::{End, end_on, is_joined_at, join};
use super::legs::{is_head, stands_on};
use super::{edge_of, last_of, rect_of, require_disjoint, require_separated};

/// G009: a route is not one simple chain from its `from` box to its `to` box, or a mark hangs
/// in the air. See [`break_between`] and [`loose_mark`] for what `a` and `b` name.
pub(super) fn route_broken(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
            && let Some(edge) = edge_of(whole, *item)
        {
            match item.role {
                Role::Segment => breaks_of(whole, i, *item, edge, out),
                Role::Mark => match stands_on(whole, i, *item, edge) {
                    Some(span) => own_mark_breaks(whole, i, *item, edge, span, out),
                    None => loose_mark(whole, i, item.rect, edge, out),
                },
                Role::Box | Role::Label | Role::Curve => {}
            }
        }
        i = i.saturating_add(1);
    }
}

fn breaks_of(whole: &Scene, i: usize, item: Item, edge: Edge, out: &mut Vec<Finding>) {
    let mut j: usize = 0;
    while j < whole.items.len() {
        if let Some(other) = whole.items.get(j) {
            break_between(whole, i, item, edge, j, *other, out);
        }
        j = j.saturating_add(1);
    }
}

/// The break, if any, that segment `i` (`a`) has with item `j` (`b`):
///
/// - `j` is the next segment and the two do not join;
/// - `j` is a later segment of the same edge and the two meet at all, which covers a route that
///   crosses itself or doubles back. Only here are `dx` and `dy` not zero: the common rectangle;
/// - `j` is the `from` box and `i` the first segment, without an end on its border;
/// - `j` is the `to` box and `i` the last segment, without an end on its border.
fn break_between(
    whole: &Scene,
    i: usize,
    item: Item,
    edge: Edge,
    j: usize,
    other: Item,
    out: &mut Vec<Finding>,
) {
    let next = i.saturating_add(1);
    match other.role {
        Role::Segment => {
            if same_index(other.edge, item.edge) && j == next && !join(item.rect, other.rect) {
                out.push(broken(i, Some(j)));
            }
            if same_index(other.edge, item.edge) && j > next {
                require_disjoint(Rule::RouteBroken, i, j, item.rect, other.rect, out);
            }
        }
        Role::Box => {
            let at_from = i == edge.first && j == edge.from;
            let at_to = i == last_of(edge) && j == edge.to;
            let loose_start = at_from && !starts_on(whole, item.rect, edge);
            let loose_end = at_to && !ends_on(whole, item.rect, edge);
            if loose_start || loose_end {
                out.push(broken(i, Some(j)));
            }
        }
        Role::Label | Role::Mark | Role::Curve => {}
    }
}

fn broken(a: usize, b: Option<usize>) -> Finding {
    Finding {
        rule: Rule::RouteBroken,
        a,
        b,
        dx: 0,
        dy: 0,
    }
}

/// A mark that meets no segment of its own edge: `a` is the mark, `b` is absent.
fn loose_mark(whole: &Scene, i: usize, ink: Rect, edge: Edge, out: &mut Vec<Finding>) {
    let end = edge.first.saturating_add(edge.count);
    let mut s = edge.first;
    while s < end {
        if let Some(segment) = whole.items.get(s)
            && geom::intersects(ink, segment.rect)
        {
            return;
        }
        s = s.saturating_add(1);
    }
    out.push(broken(i, None));
}

/// A mark that touches or overlaps a non-incident segment of its own edge (outside `[lo - 1,
/// hi + 1]`) or another mark of its own edge on disjoint segments (or involving a head).
fn own_mark_breaks(
    whole: &Scene,
    i: usize,
    item: Item,
    edge: Edge,
    span: (usize, usize),
    out: &mut Vec<Finding>,
) {
    let mut j: usize = 0;
    while j < whole.items.len() {
        if let Some(other) = whole.items.get(j) {
            mark_break_between(whole, (i, item), edge, span, (j, *other), out);
        }
        j = j.saturating_add(1);
    }
}

fn mark_break_between(
    whole: &Scene,
    (i, item): (usize, Item),
    edge: Edge,
    (lo, hi): (usize, usize),
    (j, other): (usize, Item),
    out: &mut Vec<Finding>,
) {
    if !same_index(other.edge, item.edge) {
        return;
    }
    match other.role {
        Role::Segment => {
            if outside_span(j, lo, hi) {
                require_separated(Rule::RouteBroken, i, j, item.rect, other.rect, out);
            }
        }
        Role::Mark => {
            if j > i
                && let Some((lo2, hi2)) = stands_on(whole, j, other, edge)
                && marks_must_part(whole, item, other, edge, (lo, hi), (lo2, hi2))
            {
                require_separated(Rule::RouteBroken, i, j, item.rect, other.rect, out);
            }
        }
        Role::Box | Role::Label | Role::Curve => {}
    }
}

fn outside_span(j: usize, lo: usize, hi: usize) -> bool {
    j < hi.saturating_sub(1) || j > lo.saturating_add(1)
}

fn spans_disjoint(lo1: usize, hi1: usize, lo2: usize, hi2: usize) -> bool {
    hi1 < lo2 || hi2 < lo1
}

fn marks_must_part(
    whole: &Scene,
    first: Item,
    second: Item,
    edge: Edge,
    span1: (usize, usize),
    span2: (usize, usize),
) -> bool {
    spans_disjoint(span1.0, span1.1, span2.0, span2.1)
        || is_head(whole, first, edge)
        || is_head(whole, second, edge)
}

/// Whether the first segment has an end on the border of the `from` box. With more segments it
/// must be the end that is not joined to the second; a segment that is the whole route may use
/// either end, and [`ends_on`] then wants `to` on the other.
fn starts_on(whole: &Scene, segment: Rect, edge: Edge) -> bool {
    if let Some(boxed) = rect_of(whole, edge.from) {
        let inside_too = is_ancestor(whole, edge.from, edge.to);
        let neighbour = if edge.count > 1 {
            rect_of(whole, edge.first.saturating_add(1))
        } else {
            None
        };
        free_end_on(segment, neighbour, boxed, inside_too)
    } else {
        false
    }
}

/// Whether the last segment has an end on the border of the `to` box: the end that is not joined
/// to the segment before it, or for a single segment the end opposite the one on `from`.
fn ends_on(whole: &Scene, segment: Rect, edge: Edge) -> bool {
    if let Some(boxed) = rect_of(whole, edge.to) {
        let inside_too = is_ancestor(whole, edge.to, edge.from);
        if edge.count > 1 {
            let neighbour = rect_of(whole, last_of(edge).saturating_sub(1));
            free_end_on(segment, neighbour, boxed, inside_too)
        } else if starts_on(whole, segment, edge) {
            opposite_ends_on(whole, segment, edge, boxed, inside_too)
        } else {
            free_end_on(segment, None, boxed, inside_too)
        }
    } else {
        false
    }
}

/// For a single segment: `to` at one end and `from` at the other.
fn opposite_ends_on(whole: &Scene, segment: Rect, edge: Edge, to: Rect, to_inside: bool) -> bool {
    if let Some(from) = rect_of(whole, edge.from) {
        let from_inside = is_ancestor(whole, edge.from, edge.to);
        let forward = end_on(segment, End::Low, from, from_inside)
            && end_on(segment, End::High, to, to_inside);
        let backward = end_on(segment, End::High, from, from_inside)
            && end_on(segment, End::Low, to, to_inside);
        forward || backward
    } else {
        false
    }
}

/// Whether some end of `segment` that is not joined to `neighbour` is on the border of `boxed`.
fn free_end_on(segment: Rect, neighbour: Option<Rect>, boxed: Rect, inside_too: bool) -> bool {
    let low =
        end_on(segment, End::Low, boxed, inside_too) && !is_joined_at(segment, End::Low, neighbour);
    let high = end_on(segment, End::High, boxed, inside_too)
        && !is_joined_at(segment, End::High, neighbour);
    low || high
}
