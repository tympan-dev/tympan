//! The legs of an edge, and where a mark stands on them.

use crate::geom::{self, Rect};
use crate::scene::{Edge, Item, Role, Scene};

use super::near;

/// Whether an item is a head: a mark on the first or the last leg of its edge, at that box.
pub(super) fn is_head(whole: &Scene, item: Item, edge: Edge) -> bool {
    item.role == Role::Mark && (arrives(whole, item.rect, edge) || leaves(whole, item.rect, edge))
}

/// The first and the last segment of its edge that item `i` stands on: a segment stands on
/// itself, and a mark on the segments it meets.
pub(super) fn stands_on(whole: &Scene, i: usize, item: Item, edge: Edge) -> Option<(usize, usize)> {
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
pub(super) enum Run {
    From,
    To,
}

/// The `n`th leg of an edge, counted from 0 at the end `run` starts at.
pub(super) fn leg(whole: &Scene, edge: Edge, n: usize, run: Run) -> Option<Rect> {
    let item = whole
        .items
        .get(edge.first.saturating_add(place(edge, n, run)));
    match (n < edge.count, item) {
        (true, Some(item)) => Some(item.rect),
        _ => None,
    }
}

/// Turns a count from the end `run` starts at into one from `from`, and back.
pub(super) fn place(edge: Edge, n: usize, run: Run) -> usize {
    match run {
        Run::From => n,
        Run::To => edge.count.saturating_sub(1).saturating_sub(n),
    }
}

/// Whether a mark is the head where `edge` arrives: on its last leg, at the box it goes to.
pub(super) fn arrives(whole: &Scene, mark: Rect, edge: Edge) -> bool {
    match (leg(whole, edge, 0, Run::To), whole.items.get(edge.to)) {
        (Some(last), Some(to)) => geom::intersects(mark, last) && near(mark, to.rect),
        _ => false,
    }
}

/// Whether a mark is the head where `edge` leaves: on its first leg, at the box it comes from.
pub(super) fn leaves(whole: &Scene, mark: Rect, edge: Edge) -> bool {
    match (leg(whole, edge, 0, Run::From), whole.items.get(edge.from)) {
        (Some(first), Some(from)) => geom::intersects(mark, first) && near(mark, from.rect),
        _ => false,
    }
}
