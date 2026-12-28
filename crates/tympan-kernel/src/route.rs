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
/// Edges of one trunk are exempt where they run as one line from a port they share. `a` is the
/// lower item index, `b` the higher.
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
            && !share_trunk(whole, (i, item), (j, *other))
            && !is_crossing(item, *other)
        {
            require_clear(Rule::EdgeOverlap, INK_GAP, i, j, item.rect, other.rect, out);
        }
        j = j.saturating_add(1);
    }
}

/// Whether items `i` and `j`, of two edges of one trunk, are where those edges run as one line
/// (kernel RFC, "Trunks").
fn share_trunk(whole: &Scene, (i, a): (usize, Item), (j, b): (usize, Item)) -> bool {
    match (edge_of(whole, a), edge_of(whole, b)) {
        (Some(first), Some(second)) if same_trunk(first.trunk, second.trunk) => {
            shared_ink(whole, (i, a, first), (j, b, second))
        }
        _ => false,
    }
}

/// [`share_trunk`] for edges that do ask for one trunk. A head is judged by where it arrives;
/// everything else, the legs and the corners between them, by the legs it stands on.
fn shared_ink(
    whole: &Scene,
    (i, a, first): (usize, Item, Edge),
    other: (usize, Item, Edge),
) -> bool {
    let (j, b, second) = other;
    let head = is_head(whole, a, first);
    let mate = is_head(whole, b, second);
    if head && mate {
        shared_heads(whole, (a.rect, first), (b.rect, second))
    } else if head {
        match stands_on(whole, j, b, second) {
            Some(legs) => shared_head(whole, (a.rect, first), (legs, second), b.edge),
            None => false,
        }
    } else if mate {
        match stands_on(whole, i, a, first) {
            Some(legs) => shared_head(whole, (b.rect, second), (legs, first), a.edge),
            None => false,
        }
    } else {
        match (
            stands_on(whole, i, a, first),
            stands_on(whole, j, b, second),
        ) {
            (Some((n, o)), Some((m, q))) => {
                let low = shared_legs(whole, (n, first), (m, second))
                    && shared_legs(whole, (n, first), (q, second));
                let high = shared_legs(whole, (o, first), (m, second))
                    && shared_legs(whole, (o, first), (q, second));
                low && high
            }
            _ => false,
        }
    }
}

/// Whether an item is a head: a mark on the first or the last leg of its edge, at that box.
fn is_head(whole: &Scene, item: Item, edge: Edge) -> bool {
    item.role == Role::Mark && (arrives(whole, item.rect, edge) || leaves(whole, item.rect, edge))
}

/// The first and the last segment of its edge that item `i` stands on: a segment stands on
/// itself, and a mark on the segments it meets.
fn stands_on(whole: &Scene, i: usize, item: Item, edge: Edge) -> Option<(usize, usize)> {
    if item.role == Role::Segment {
        return Some((i, i));
    }
    let last = edge.first.saturating_add(edge.count);
    let mut found: Option<(usize, usize)> = None;
    let mut k = edge.first;
    while k < last {
        if let Some(segment) = whole.items.get(k)
            && geom::intersects(item.rect, segment.rect)
        {
            found = match found {
                Some((low, _)) => Some((low, k)),
                None => Some((k, k)),
            };
        }
        k = k.saturating_add(1);
    }
    found
}

/// The end of its edges that a run is counted from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Run {
    From,
    To,
}

/// Whether two segments are on the run from the end their edges share.
fn shared_legs(whole: &Scene, (i, first): (usize, Edge), (j, second): (usize, Edge)) -> bool {
    let leaving =
        first.from == second.from && legs_on_run(whole, (i, first), (j, second), Run::From);
    let arriving = first.to == second.to && legs_on_run(whole, (i, first), (j, second), Run::To);
    leaving || arriving
}

/// The `n`th leg of an edge, counted from 0 at the end `run` starts at.
fn leg(whole: &Scene, edge: Edge, n: usize, run: Run) -> Option<Rect> {
    let item = whole
        .items
        .get(edge.first.saturating_add(place(edge, n, run)));
    match (n < edge.count, item) {
        (true, Some(item)) => Some(item.rect),
        _ => None,
    }
}

/// Turns a count from the end `run` starts at into one from `from`, and back.
fn place(edge: Edge, n: usize, run: Run) -> usize {
    match run {
        Run::From => n,
        Run::To => edge.count.saturating_sub(1).saturating_sub(n),
    }
}

/// How many legs the two edges have in common, one for one, from the end `run` starts at.
fn common_legs(whole: &Scene, a: Edge, b: Edge, run: Run) -> usize {
    let mut n: usize = 0;
    while n < a.count && same_leg(leg(whole, a, n, run), leg(whole, b, n, run)) {
        n = n.saturating_add(1);
    }
    n
}

fn same_leg(a: Option<Rect>, b: Option<Rect>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => geom::contains(x, y) && geom::contains(y, x),
        _ => false,
    }
}

/// Whether the second leg is all on the first.
fn holds(a: Option<Rect>, b: Option<Rect>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => geom::contains(x, y),
        _ => false,
    }
}

/// Whether the two edges use one port at the end `run` starts at: there one of their legs is all
/// on the other.
fn one_port(whole: &Scene, a: Edge, b: Edge, run: Run) -> bool {
    let x = leg(whole, a, 0, run);
    let y = leg(whole, b, 0, run);
    holds(x, y) || holds(y, x)
}

/// Whether segment `i` of one edge and segment `j` of another are on their common run. With `p`
/// legs in common, those are the pairs up to the legs that part, `p` itself included; and, where
/// one of the parting legs is all on the other, the next leg of the one that turns off against
/// the one that goes on.
fn legs_on_run(
    whole: &Scene,
    (i, first): (usize, Edge),
    (j, second): (usize, Edge),
    run: Run,
) -> bool {
    let p = common_legs(whole, first, second, run);
    let k = place(first, i.saturating_sub(first.first), run);
    let l = place(second, j.saturating_sub(second.first), run);
    if p == 0 && !one_port(whole, first, second, run) {
        false
    } else if k <= p && l <= p {
        true
    } else if l == p && k == p.saturating_add(1) {
        holds(leg(whole, second, p, run), leg(whole, first, p, run))
    } else if k == p && l == p.saturating_add(1) {
        holds(leg(whole, first, p, run), leg(whole, second, p, run))
    } else {
        false
    }
}

/// Whether a mark is the head where `edge` arrives: on its last leg, at the box it goes to.
fn arrives(whole: &Scene, mark: Rect, edge: Edge) -> bool {
    match (leg(whole, edge, 0, Run::To), whole.items.get(edge.to)) {
        (Some(last), Some(to)) => geom::intersects(mark, last) && near(mark, to.rect),
        _ => false,
    }
}

/// Whether a mark is the head where `edge` leaves: on its first leg, at the box it comes from.
fn leaves(whole: &Scene, mark: Rect, edge: Edge) -> bool {
    match (leg(whole, edge, 0, Run::From), whole.items.get(edge.from)) {
        (Some(first), Some(from)) => geom::intersects(mark, first) && near(mark, from.rect),
        _ => false,
    }
}

/// Whether two marks of two edges are one head, or both the heads of edges that arrive by one
/// port.
fn shared_heads(whole: &Scene, (x, first): (Rect, Edge), (y, second): (Rect, Edge)) -> bool {
    let leaving = first.from == second.from && one_port(whole, first, second, Run::From);
    let arriving = first.to == second.to && one_port(whole, first, second, Run::To);
    let one = same_leg(Some(x), Some(y)) && (leaving || arriving);
    let both = arriving && arrives(whole, x, first) && arrives(whole, y, second);
    one || both
}

/// Whether a head of one edge may lie on what stands on segments `low` to `high` of another:
/// both arrive by one port and those are on their common run, or the other edge has the same
/// head where they leave.
fn shared_head(
    whole: &Scene,
    (mark, first): (Rect, Edge),
    ((low, high), second): ((usize, usize), Edge),
    other: Option<usize>,
) -> bool {
    let arriving = first.to == second.to
        && arrives(whole, mark, first)
        && on_run(whole, (low, second), first, Run::To)
        && on_run(whole, (high, second), first, Run::To);
    let leaving = first.from == second.from
        && has_mark(whole, other, mark)
        && on_run(whole, (low, second), first, Run::From)
        && on_run(whole, (high, second), first, Run::From);
    arriving || leaving
}

/// Whether segment `j` of `edge` is on the run it has in common with `mate`.
fn on_run(whole: &Scene, (j, edge): (usize, Edge), mate: Edge, run: Run) -> bool {
    let p = common_legs(whole, edge, mate, run);
    one_port(whole, edge, mate, run) && place(edge, j.saturating_sub(edge.first), run) <= p
}

/// Whether the edge numbered `edge` has a mark in the same place.
fn has_mark(whole: &Scene, edge: Option<usize>, mark: Rect) -> bool {
    let mut k: usize = 0;
    while k < whole.items.len() {
        if let Some(item) = whole.items.get(k)
            && item.role == Role::Mark
            && same_index(item.edge, edge)
            && same_leg(Some(item.rect), Some(mark))
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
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
                Role::Mark => match stands_on(whole, i, *item, edge) {
                    Some(span) => own_mark_breaks(whole, i, *item, edge, span, out),
                    None => loose_mark(whole, i, item.rect, edge, out),
                },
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
        Role::Box | Role::Label => {}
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
