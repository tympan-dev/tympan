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

use crate::check::{is_ancestor, room};
use crate::geom::{self, Rect};
use crate::scene::{Admitted, Edge, Finding, Item, Role, Rule, Scene};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Across,
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Low,
    High,
}

/// Every violation of G006 to G009, appended to `out` in order of `(rule, a, b)`. Exceptions
/// are applied by [`crate::check`], which calls this.
pub fn check_routes(scene: &Admitted, out: &mut Vec<Finding>) {
    let scene = scene.scene();
    edge_through_box(scene, out);
    edge_overlap(scene, out);
    edge_over_label(scene, out);
    route_broken(scene, out);
}

/// Whether an item is something an edge paints.
fn is_painted_route(role: Role) -> bool {
    matches!(role, Role::Segment | Role::Mark)
}

fn edge_of(scene: &Scene, item: Item) -> Option<Edge> {
    match item.edge {
        Some(e) => scene.edges.get(e).copied(),
        None => None,
    }
}

/// The finding for two items that must not meet, with the size of their common rectangle.
fn require_clear(rule: Rule, i: usize, j: usize, a: Rect, b: Rect, out: &mut Vec<Finding>) {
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

/// G006: a segment or a mark meets a box that is not an ancestor of either endpoint of its
/// edge, the endpoints included. `a` is the segment or mark, `b` the box, `dx` and `dy` the size
/// of the common rectangle.
fn edge_through_box(scene: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < scene.items.len() {
        if let Some(item) = scene.items.get(i)
            && is_painted_route(item.role)
            && let Some(edge) = edge_of(scene, *item)
        {
            boxes_met(scene, i, item.rect, edge, out);
        }
        i = i.saturating_add(1);
    }
}

fn boxes_met(scene: &Scene, i: usize, ink: Rect, edge: Edge, out: &mut Vec<Finding>) {
    let mut j: usize = 0;
    while j < scene.items.len() {
        if let Some(other) = scene.items.get(j)
            && other.role == Role::Box
            && !is_ancestor(scene, j, edge.from)
            && !is_ancestor(scene, j, edge.to)
        {
            require_clear(Rule::EdgeThroughBox, i, j, ink, other.rect, out);
        }
        j = j.saturating_add(1);
    }
}

/// G007: what two different edges paint meets, other than in a crossing. Edges of one trunk that
/// share a `from` or a `to` are exempt. `a` is the lower item index, `b` the higher, `dx` and
/// `dy` the size of the common rectangle.
fn edge_overlap(scene: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < scene.items.len() {
        if let Some(item) = scene.items.get(i)
            && is_painted_route(item.role)
        {
            overlapped_after(scene, i, *item, out);
        }
        i = i.saturating_add(1);
    }
}

fn overlapped_after(scene: &Scene, i: usize, item: Item, out: &mut Vec<Finding>) {
    let mut j = i.saturating_add(1);
    while j < scene.items.len() {
        if let Some(other) = scene.items.get(j)
            && is_painted_route(other.role)
            && other.edge != item.edge
            && !share_trunk(scene, item, *other)
            && !is_crossing(item, *other)
        {
            require_clear(Rule::EdgeOverlap, i, j, item.rect, other.rect, out);
        }
        j = j.saturating_add(1);
    }
}

/// Whether the edges of two items asked for one trunk and leave one box or arrive at one.
fn share_trunk(scene: &Scene, a: Item, b: Item) -> bool {
    match (edge_of(scene, a), edge_of(scene, b)) {
        (Some(first), Some(second)) => {
            let one_trunk = first.trunk.is_some() && first.trunk == second.trunk;
            one_trunk && (first.from == second.from || first.to == second.to)
        }
        _ => false,
    }
}

/// Whether two items are segments that cross. A mark never crosses anything.
fn is_crossing(a: Item, b: Item) -> bool {
    a.role == Role::Segment && b.role == Role::Segment && cross(a.rect, b.rect)
}

/// Whether one segment runs across, the other down, and each goes on past the other, on both
/// sides, by at least its own width. Anything less reads as a junction.
fn cross(a: Rect, b: Rect) -> bool {
    crosses(a, b) || crosses(b, a)
}

fn crosses(across: Rect, down: Rect) -> bool {
    axis(across) == Some(Axis::Across)
        && axis(down) == Some(Axis::Down)
        && goes_past(across.x0, across.x1, down.x0, down.x1, geom::height(across))
        && goes_past(down.y0, down.y1, across.y0, across.y1, geom::width(down))
}

/// Whether `[low, high)` reaches at least `by` beyond `[from, to)` on both sides.
fn goes_past(low: i32, high: i32, from: i32, to: i32, by: i32) -> bool {
    from.saturating_sub(low) >= by && high.saturating_sub(to) >= by
}

/// G008: a segment or a mark meets the room of a label, its own edge's label included. `a` is the
/// segment or mark, `b` the label, `dx` and `dy` the size of the common rectangle.
fn edge_over_label(scene: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < scene.items.len() {
        if let Some(item) = scene.items.get(i)
            && is_painted_route(item.role)
        {
            labels_met(scene, i, item.rect, out);
        }
        i = i.saturating_add(1);
    }
}

fn labels_met(scene: &Scene, i: usize, ink: Rect, out: &mut Vec<Finding>) {
    let mut j: usize = 0;
    while j < scene.items.len() {
        if let Some(other) = scene.items.get(j)
            && other.role == Role::Label
        {
            require_clear(Rule::EdgeOverLabel, i, j, ink, room(*other), out);
        }
        j = j.saturating_add(1);
    }
}

/// G009: a route is not one simple chain from its `from` box to its `to` box, or a mark hangs
/// in the air. See [`break_between`] and [`loose_mark`] for what `a` and `b` name.
fn route_broken(scene: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < scene.items.len() {
        if let Some(item) = scene.items.get(i)
            && let Some(edge) = edge_of(scene, *item)
        {
            match item.role {
                Role::Segment => breaks_of(scene, i, *item, edge, out),
                Role::Mark => loose_mark(scene, i, item.rect, edge, out),
                Role::Box | Role::Label => {}
            }
        }
        i = i.saturating_add(1);
    }
}

fn breaks_of(scene: &Scene, i: usize, item: Item, edge: Edge, out: &mut Vec<Finding>) {
    let mut j: usize = 0;
    while j < scene.items.len() {
        if let Some(other) = scene.items.get(j) {
            break_between(scene, i, item, edge, j, *other, out);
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
    scene: &Scene,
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
            if other.edge == item.edge && j == next && !join(item.rect, other.rect) {
                out.push(broken(i, Some(j)));
            }
            if other.edge == item.edge && j > next {
                require_clear(Rule::RouteBroken, i, j, item.rect, other.rect, out);
            }
        }
        Role::Box => {
            let at_from = i == edge.first && j == edge.from;
            let at_to = i == last_of(edge) && j == edge.to;
            let loose_start = at_from && !starts_on(scene, item.rect, edge);
            let loose_end = at_to && !ends_on(scene, item.rect, edge);
            if loose_start || loose_end {
                out.push(broken(i, Some(j)));
            }
        }
        Role::Label | Role::Mark => {}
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
fn loose_mark(scene: &Scene, i: usize, ink: Rect, edge: Edge, out: &mut Vec<Finding>) {
    let end = edge.first.saturating_add(edge.count);
    let mut s = edge.first;
    while s < end {
        if let Some(segment) = scene.items.get(s)
            && geom::intersects(ink, segment.rect)
        {
            return;
        }
        s = s.saturating_add(1);
    }
    out.push(broken(i, None));
}

fn last_of(edge: Edge) -> usize {
    edge.first.saturating_add(edge.count).saturating_sub(1)
}

fn rect_of(scene: &Scene, i: usize) -> Option<Rect> {
    if let Some(item) = scene.items.get(i) {
        return Some(item.rect);
    }
    None
}

/// Whether the first segment has an end on the border of the `from` box. With more segments it
/// must be the end that is not joined to the second; a segment that is the whole route may use
/// either end, and [`ends_on`] then wants `to` on the other.
fn starts_on(scene: &Scene, segment: Rect, edge: Edge) -> bool {
    if let Some(boxed) = rect_of(scene, edge.from) {
        let inside_too = is_ancestor(scene, edge.from, edge.to);
        let neighbour = if edge.count > 1 {
            rect_of(scene, edge.first.saturating_add(1))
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
fn ends_on(scene: &Scene, segment: Rect, edge: Edge) -> bool {
    if let Some(boxed) = rect_of(scene, edge.to) {
        let inside_too = is_ancestor(scene, edge.to, edge.from);
        if edge.count > 1 {
            let neighbour = rect_of(scene, last_of(edge).saturating_sub(1));
            free_end_on(segment, neighbour, boxed, inside_too)
        } else if starts_on(scene, segment, edge) {
            opposite_ends_on(scene, segment, edge, boxed, inside_too)
        } else {
            free_end_on(segment, None, boxed, inside_too)
        }
    } else {
        false
    }
}

/// For a single segment: `to` at one end and `from` at the other.
fn opposite_ends_on(scene: &Scene, segment: Rect, edge: Edge, to: Rect, to_inside: bool) -> bool {
    if let Some(from) = rect_of(scene, edge.from) {
        let from_inside = is_ancestor(scene, edge.from, edge.to);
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

/// Whether `segment` joins `neighbour` at its `end`.
fn is_joined_at(segment: Rect, end: End, neighbour: Option<Rect>) -> bool {
    if let Some(other) = neighbour
        && join(segment, other)
    {
        match (axis(segment), end) {
            (Some(Axis::Across), End::Low) => other.x0 == segment.x0,
            (Some(Axis::Across), End::High) => other.x1 == segment.x1,
            (Some(Axis::Down), End::Low) => other.y0 == segment.y0,
            (Some(Axis::Down), End::High) => other.y1 == segment.y1,
            (None, _) => false,
        }
    } else {
        false
    }
}

/// Whether the whole of one end of `segment` lies on a side of `boxed`: from outside, or with
/// `inside_too` (the box is an ancestor of the other endpoint) also from inside. A shared corner
/// point, or an end that reaches past the side, is not enough.
fn end_on(segment: Rect, end: End, boxed: Rect, inside_too: bool) -> bool {
    match axis(segment) {
        Some(Axis::Across) => across_end_on(segment, end, boxed, inside_too),
        Some(Axis::Down) => across_end_on(transposed(segment), end, transposed(boxed), inside_too),
        None => false,
    }
}

fn across_end_on(segment: Rect, end: End, boxed: Rect, inside_too: bool) -> bool {
    let (at, outer, inner) = match end {
        End::Low => (segment.x0, boxed.x1, boxed.x0),
        End::High => (segment.x1, boxed.x0, boxed.x1),
    };
    let beside = boxed.y0 <= segment.y0 && segment.y1 <= boxed.y1;
    let on_a_side = at == outer || (inside_too && at == inner);
    boxed.x0 < boxed.x1 && beside && on_a_side
}

fn transposed(r: Rect) -> Rect {
    Rect {
        x0: r.y0,
        y0: r.x0,
        x1: r.y1,
        y1: r.x1,
    }
}

/// The direction of a segment, or `None` for a square or a rectangle without area.
fn axis(r: Rect) -> Option<Axis> {
    let width = geom::width(r);
    let height = geom::height(r);
    if height > 0 && width > height {
        Some(Axis::Across)
    } else if width > 0 && height > width {
        Some(Axis::Down)
    } else {
        None
    }
}

/// Whether two segments form a corner.
fn join(a: Rect, b: Rect) -> bool {
    corner(a, b) || corner(b, a)
}

/// Whether a segment across and a segment down, of one width, share exactly the square of that
/// width at an end of each.
fn corner(across: Rect, down: Rect) -> bool {
    let width = geom::height(across);
    if axis(across) == Some(Axis::Across)
        && axis(down) == Some(Axis::Down)
        && geom::width(down) == width
        && let Some(common) = geom::intersection(across, down)
    {
        let square = geom::width(common) == width && geom::height(common) == width;
        let ends_across = common.x0 == across.x0 || common.x1 == across.x1;
        let ends_down = common.y0 == down.y0 || common.y1 == down.y1;
        square && ends_across && ends_down
    } else {
        false
    }
}

/// The places where segments of two different edges cross (W001), as pairs of edge indexes,
/// lower first, sorted. A pair of edges appears once for each pair of their segments that
/// cross. Trunks and exceptions do not change the count.
#[must_use]
pub fn crossings(scene: &Admitted) -> Vec<(usize, usize)> {
    let scene = scene.scene();
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut e: usize = 0;
    while e < scene.edges.len() {
        crossings_of(scene, e, &mut out);
        e = e.saturating_add(1);
    }
    out
}

fn crossings_of(scene: &Scene, e: usize, out: &mut Vec<(usize, usize)>) {
    let mut f = e.saturating_add(1);
    while f < scene.edges.len() {
        crossings_between(scene, e, f, out);
        f = f.saturating_add(1);
    }
}

fn crossings_between(scene: &Scene, e: usize, f: usize, out: &mut Vec<(usize, usize)>) {
    if let Some(first) = scene.edges.get(e)
        && let Some(second) = scene.edges.get(f)
    {
        let end = first.first.saturating_add(first.count);
        let mut i = first.first;
        while i < end {
            if let Some(ink) = rect_of(scene, i) {
                crossings_at(scene, ink, *second, (e, f), out);
            }
            i = i.saturating_add(1);
        }
    }
}

fn crossings_at(
    scene: &Scene,
    ink: Rect,
    edge: Edge,
    pair: (usize, usize),
    out: &mut Vec<(usize, usize)>,
) {
    let end = edge.first.saturating_add(edge.count);
    let mut j = edge.first;
    while j < end {
        if let Some(other) = rect_of(scene, j)
            && cross(ink, other)
        {
            out.push(pair);
        }
        j = j.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;
