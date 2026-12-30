//! G007: what different edges paint keeps apart, other than in a crossing or along a trunk.

use alloc::vec::Vec;

use crate::INK_GAP;
use crate::geom::{self, Rect};
use crate::scene::{Edge, Finding, Item, Role, Rule, Scene, same_index};

use super::convention::cross;
use super::legs::{Run, arrives, is_head, leg, place, stands_on};
use super::{edge_of, is_painted_route, require_clear};

/// G007: what two different edges paint comes within [`INK_GAP`], other than in a crossing.
/// Edges of one trunk are exempt where they run as one line from a port they share. `a` is the
/// lower item index, `b` the higher.
pub(super) fn edge_overlap(whole: &Scene, out: &mut Vec<Finding>) {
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

/// Whether two segments are on the run from the end their edges share.
fn shared_legs(whole: &Scene, (i, first): (usize, Edge), (j, second): (usize, Edge)) -> bool {
    let leaving =
        first.from == second.from && legs_on_run(whole, (i, first), (j, second), Run::From);
    let arriving = first.to == second.to && legs_on_run(whole, (i, first), (j, second), Run::To);
    leaving || arriving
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
