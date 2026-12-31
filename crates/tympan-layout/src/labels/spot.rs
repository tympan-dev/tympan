//! The legs of a route and the places beside them.

use std::cmp::Reverse;

use tympan_kernel::{Rect, Role};

use super::Wanted;
use crate::block::{add, floor_whole, half, rect, sub};
use crate::place::Sides;
use crate::scene::Out;

/// One leg of a route, between its corners; the first and last end at a border, under a head
/// when there is one.
#[derive(Clone, Copy)]
pub(super) struct Leg {
    pub(super) from: (i64, i64),
    pub(super) to: (i64, i64),
    pub(super) first: bool,
    pub(super) last: bool,
}

impl Leg {
    pub(super) fn level(self) -> bool {
        self.from.1 == self.to.1
    }

    pub(super) fn length(self) -> i64 {
        sub(self.to.0, self.from.0)
            .saturating_abs()
            .saturating_add(sub(self.to.1, self.from.1).saturating_abs())
    }
}

/// A place beside a leg: the start along the leg, and which side.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    pub(super) leg: Leg,
    /// Above a level leg, right of an upright one.
    pub(super) first_side: bool,
    pub(super) start: i64,
    pub(super) length: i64,
    /// Whether nothing is in the way there.
    pub(super) clear: bool,
}

impl Wanted<'_> {
    /// The room across the leg: where the label's box begins and ends.
    pub(super) fn band(&self, leg: Leg, first_side: bool) -> (i64, i64) {
        let (low, high) = (
            half(self.pen.stroke),
            sub(self.pen.stroke, half(self.pen.stroke)),
        );
        if leg.level() {
            let height = self.text.height();
            if first_side {
                let end = sub(sub(leg.from.1, low), self.pen.gap);
                (sub(end, height), end)
            } else {
                let start = add(add(leg.from.1, high), self.pen.gap);
                (start, add(start, height))
            }
        } else if first_side {
            let start = add(add(leg.from.0, high), self.pen.gap);
            (start, add(start, self.text.width))
        } else {
            let end = sub(sub(leg.from.0, low), self.pen.gap);
            (sub(end, self.text.width), end)
        }
    }

    /// The stretch along a leg that a label may take, `margin` clear of both its ends and of
    /// the head.
    pub(super) fn free(&self, leg: Leg, margin: i64) -> (i64, i64) {
        let (a, b) = if leg.level() {
            (leg.from.0, leg.to.0)
        } else {
            (leg.from.1, leg.to.1)
        };
        let head = if leg.last { self.pen.head } else { 0 };
        let tail = if leg.first { self.pen.tail } else { 0 };
        let (start, end) = (add(margin, tail), add(margin, head));
        if a <= b {
            (add(a, start), sub(b, end))
        } else {
            (add(b, end), sub(a, start))
        }
    }

    pub(super) fn sides_for(&self, leg_idx: usize) -> &'static [bool] {
        if let Some(outer) = self.outer_sides.and_then(|s| s.get(leg_idx).copied()) {
            return if outer { &[true] } else { &[false] };
        }
        match self.side {
            Some(true) => &[true],
            Some(false) => &[false],
            None => &[true, false],
        }
    }

    pub(super) fn along(&self, leg: Leg) -> i64 {
        if leg.level() {
            self.text.width
        } else {
            self.text.height()
        }
    }

    pub(super) fn room(&self, spot: Spot) -> Rect {
        let (from, to) = self.band(spot.leg, spot.first_side);
        let end = add(spot.start, spot.length);
        if spot.leg.level() {
            rect(spot.start, from, end, to)
        } else {
            rect(from, spot.start, to, end)
        }
    }
}

/// The starts along a leg that something forbids, each an open interval.
pub(super) fn forbidden(
    out: &Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    wanted: &Wanted<'_>,
    leg: Leg,
    first_side: bool,
) -> Vec<(i64, i64)> {
    let (from, to) = wanted.band(leg, first_side);
    let length = wanted.along(leg);
    let level = leg.level();
    let ends = |r: Rect| {
        let (x, y) = (
            (i64::from(r.x0), i64::from(r.x1)),
            (i64::from(r.y0), i64::from(r.y1)),
        );
        if level { (x, y) } else { (y, x) }
    };
    let mut found = Vec::new();
    let mut avoid = |along: (i64, i64), pad: i64| {
        found.push((sub(sub(along.0, pad), length), add(along.1, pad)));
    };
    let beside = wanted.pen.margin.max(add(wanted.pen.gap, 1024));
    // Nothing leaves the canvas.
    let (along, across) = ends(canvas);
    if from < across.0 || to > across.1 {
        avoid(along, 0);
    }
    avoid((along.0, along.0), 0);
    avoid((along.1, along.1), 0);
    for (i, item) in out.items.iter().enumerate() {
        let own = wanted.edge.is_some() && item.edge == wanted.edge;
        // How far to keep away across the leg, and along it.
        let (seen, pad, clear) = match item.role {
            Role::Box => (item.rect, wanted.pen.gap, wanted.pen.gap),
            Role::Label => {
                // The three labels of one line, on one side of it, may stand closer to one
                // another than to a stranger's.
                let pad = if own && wanted.side.is_some() {
                    wanted.pen.gap
                } else {
                    add(wanted.pen.gap, wanted.pen.gap)
                };
                (item.slot, pad, pad)
            }
            // The checker keeps a label off a curve: its rectangle says little of where it is.
            Role::Curve => continue,
            // Another edge is farther away than the label's own, and one that crosses the leg
            // well away, so that it cannot be taken for the labelled one.
            Role::Segment | Role::Mark if !own => (item.rect, add(wanted.pen.gap, 1024), beside),
            Role::Segment | Role::Mark => {
                let gap = i64::from(tympan_kernel::INK_GAP);
                (item.rect, gap, gap)
            }
        };
        let (along, across) = ends(seen);
        if to <= sub(across.0, pad) || from >= add(across.1, pad) {
            continue;
        }
        if item.role == Role::Box
            && containers(i)
            && from >= add(across.0, pad)
            && to <= sub(across.1, pad)
        {
            // Inside a container or outside it, never across its border.
            avoid((along.0, along.0), pad);
            avoid((along.1, along.1), pad);
        } else {
            avoid(along, clear);
        }
    }
    found
}

/// The start within `low..=high` to use: `wanted` if it is allowed, else the middle of the
/// widest clear stretch, so that a label that must move goes well away from what moved it.
pub(super) fn clear_start(
    wanted: i64,
    low: i64,
    high: i64,
    forbidden: &[(i64, i64)],
) -> Option<i64> {
    if low > high {
        return None;
    }
    let allowed =
        |at: i64| low <= at && at <= high && !forbidden.iter().any(|&(a, b)| a < at && at < b);
    let wanted = wanted.clamp(low, high);
    if let Some(at) = [floor_whole(wanted), wanted]
        .into_iter()
        .find(|&at| allowed(at))
    {
        return Some(at);
    }
    let mut blocked = forbidden.to_vec();
    blocked.sort_unstable();
    let mut stretches = Vec::new();
    let mut from = low;
    for (a, b) in blocked {
        if a >= from {
            stretches.push((from, a.min(high)));
        }
        from = from.max(b);
    }
    stretches.push((from, high));
    stretches
        .into_iter()
        .filter(|&(a, b)| a <= b)
        .max_by_key(|&(a, b)| {
            (
                sub(b, a),
                Reverse(sub(half(add(a, b)), wanted).saturating_abs()),
            )
        })
        .and_then(|(a, b)| {
            let middle = half(add(a, b));
            [floor_whole(middle), middle, a, b]
                .into_iter()
                .find(|&at| allowed(at))
        })
}

pub(super) fn legs(points: &[(i64, i64)]) -> Vec<Leg> {
    let count = points.len().saturating_sub(1);
    points
        .windows(2)
        .enumerate()
        .filter_map(|(i, pair)| match pair {
            [from, to] => Some(Leg {
                from: *from,
                to: *to,
                first: i == 0,
                last: i.saturating_add(1) == count,
            }),
            _ => None,
        })
        .collect()
}

/// The allowed start in `low..=high` nearest to `wanted`, of those that will `do`.
pub(super) fn nearest_start(
    wanted: i64,
    low: i64,
    high: i64,
    forbidden: &[(i64, i64)],
    will_do: impl Fn(i64) -> bool,
) -> Option<i64> {
    let allowed =
        |at: i64| low <= at && at <= high && !forbidden.iter().any(|&(a, b)| a < at && at < b);
    forbidden
        .iter()
        .flat_map(|&(a, b)| [a, b])
        .chain([wanted, low, high])
        .flat_map(|at| [floor_whole(at), at])
        .filter(|&at| allowed(at) && will_do(at))
        .min_by_key(|&at| (sub(at, wanted).saturating_abs(), at))
}

/// The canvas without its margin and padding.
pub(super) fn within(canvas: Rect, border: Sides) -> Rect {
    rect(
        add(i64::from(canvas.x0), border.left),
        add(i64::from(canvas.y0), border.top),
        sub(i64::from(canvas.x1), border.right),
        sub(i64::from(canvas.y1), border.bottom),
    )
}

/// The room inside the padding, widened or deepened past the canvas by a label's size.
pub(super) fn opened(canvas: Rect, inner: Rect, wanted: &Wanted<'_>) -> Rect {
    rect(
        i64::from(inner.x0),
        i64::from(inner.y0),
        add(i64::from(canvas.x1), wanted.text.width),
        add(i64::from(canvas.y1), wanted.text.height()),
    )
}
