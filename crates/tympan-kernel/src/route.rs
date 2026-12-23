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
use crate::scene::{Admitted, Edge, Finding, Item, Role, Rule, Scene, same_index};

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
        Role::Box | Role::Label => false,
    };
    if joined { 0 } else { INK_GAP }
}

/// Whether `a` is `b` or `c` is `d`.
fn either_index(a: usize, b: usize, c: usize, d: usize) -> bool {
    a == b || c == d
}

/// Whether segment `i` is the end of `edge` that reaches box `j`.
fn either_end(i: usize, edge: Edge, j: usize) -> bool {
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

/// G007: what two different edges paint comes within [`INK_GAP`], other than in a crossing.
/// Edges of one trunk that share a `from` or a `to` are exempt. `a` is the lower item index, `b`
/// the higher.
fn edge_overlap(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
            && is_painted_route(item.role)
        {
            overlapped_after(whole, i, *item, out);
        }
        i = i.saturating_add(1);
    }
}

fn overlapped_after(whole: &Scene, i: usize, item: Item, out: &mut Vec<Finding>) {
    let mut j = i.saturating_add(1);
    while j < whole.items.len() {
        if let Some(other) = whole.items.get(j)
            && is_painted_route(other.role)
            && !same_index(other.edge, item.edge)
            && !share_trunk(whole, item, *other)
            && !is_crossing(item, *other)
        {
            require_clear(Rule::EdgeOverlap, INK_GAP, i, j, item.rect, other.rect, out);
        }
        j = j.saturating_add(1);
    }
}

/// Whether the edges of two items asked for one trunk and leave one box or arrive at one.
fn share_trunk(whole: &Scene, a: Item, b: Item) -> bool {
    match (edge_of(whole, a), edge_of(whole, b)) {
        (Some(first), Some(second)) => {
            same_trunk(first.trunk, second.trunk)
                && (first.from == second.from || first.to == second.to)
        }
        _ => false,
    }
}

/// Whether two edges name one trunk. No trunk is never the same trunk.
fn same_trunk(a: Option<u32>, b: Option<u32>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x == y,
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
    matches!(axis(across), Some(Axis::Across))
        && matches!(axis(down), Some(Axis::Down))
        && goes_past(across.x0, across.x1, down.x0, down.x1, geom::height(across))
        && goes_past(down.y0, down.y1, across.y0, across.y1, geom::width(down))
}

/// Whether `[low, high)` reaches at least `by` beyond `[from, to)` on both sides.
fn goes_past(low: i32, high: i32, from: i32, to: i32, by: i32) -> bool {
    from.saturating_sub(low) >= by && high.saturating_sub(to) >= by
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

/// G009: a route is not one simple chain from its `from` box to its `to` box, or a mark hangs
/// in the air. See [`break_between`] and [`loose_mark`] for what `a` and `b` name.
fn route_broken(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
            && let Some(edge) = edge_of(whole, *item)
        {
            match item.role {
                Role::Segment => breaks_of(whole, i, *item, edge, out),
                Role::Mark => loose_mark(whole, i, item.rect, edge, out),
                Role::Box | Role::Label => {}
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

fn last_of(edge: Edge) -> usize {
    edge.first.saturating_add(edge.count).saturating_sub(1)
}

fn rect_of(whole: &Scene, i: usize) -> Option<Rect> {
    if let Some(item) = whole.items.get(i) {
        return Some(item.rect);
    }
    None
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
    if matches!(axis(across), Some(Axis::Across))
        && matches!(axis(down), Some(Axis::Down))
        && geom::width(down) == width
        && let Some(common) = geom::intersection(across, down)
    {
        // Each test is a function of its own: a `bool` bound with `let` to a `||` or `&&` of
        // comparisons does not translate (`AGENTS.md`, hard rule 3).
        let square = is_square(common, width);
        let ends_across = either_same(common.x0, across.x0, common.x1, across.x1);
        let ends_down = either_same(common.y0, down.y0, common.y1, down.y1);
        square && ends_across && ends_down
    } else {
        false
    }
}

fn is_square(r: Rect, side: i32) -> bool {
    geom::width(r) == side && geom::height(r) == side
}

/// Whether `a` is `b` or `c` is `d`.
fn either_same(a: i32, b: i32, c: i32, d: i32) -> bool {
    a == b || c == d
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
