//! Which place beside its line a label takes.

use std::cmp::Reverse;

use tympan_kernel::Rect;

use super::Wanted;
use super::drawn::drawn;
use super::spot::{Leg, Spot, clear_start, forbidden, legs, nearest_start, opened, within};
use crate::block::{add, floor_whole, half, sub};
use crate::scene::Out;

/// The label to place and what it must keep clear of.
#[derive(Clone, Copy)]
struct Search<'s, 'w> {
    out: &'s Out,
    containers: &'s dyn Fn(usize) -> bool,
    wanted: &'s Wanted<'w>,
}

impl Search<'_, '_> {
    /// The middle of the widest clear start on `leg`, on the first side that has one.
    fn on_leg(self, leg: Leg, i: usize, margin: i64, canvas: Rect) -> Option<Spot> {
        let Search {
            out,
            containers,
            wanted,
        } = self;
        let margin = if leg.level() { margin } else { wanted.pen.gap };
        let free = wanted.free(leg, margin);
        let length = wanted.along(leg);
        wanted.sides_for(i).iter().find_map(|&first_side| {
            let blocked = forbidden(out, containers, canvas, wanted, leg, first_side);
            let at = clear_start(
                centre(wanted, leg, i, free),
                free.0,
                sub(free.1, length),
                &blocked,
            );
            at.map(|start| Spot {
                leg,
                first_side,
                start,
                length,
                clear: true,
            })
        })
    }

    /// The nearest clear start to `start` within `low..=high` on `leg`.
    fn near_end(
        self,
        (leg, leg_idx): (Leg, usize),
        (start, low, high): (i64, i64, i64),
        canvas: Rect,
        apart: bool,
    ) -> Option<Spot> {
        let Search {
            out,
            containers,
            wanted,
        } = self;
        let length = wanted.along(leg);
        wanted.sides_for(leg_idx).iter().find_map(|&first_side| {
            let blocked = forbidden(out, containers, canvas, wanted, leg, first_side);
            let at = |start| Spot {
                leg,
                first_side,
                start,
                length,
                clear: true,
            };
            let will_do = |start| {
                !apart || {
                    let ink = drawn(wanted, at(start)).ink;
                    !crate::near::near(ink, wanted.edge, &out.items).taken()
                }
            };
            nearest_start(start, low, high, &blocked, will_do).map(at)
        })
    }
}

/// Where a label on `leg`, number `i`, is centred when nothing is in the way.
fn centre(wanted: &Wanted<'_>, leg: Leg, i: usize, free: (i64, i64)) -> i64 {
    let home = wanted.home.filter(|_| i == wanted.leg);
    let (a, b) = home.map_or(free, |(a, b)| (a.max(free.0), b.min(free.1)));
    sub(half(add(a, b)), half(wanted.along(leg)))
}

/// Where on a leg the label of the `to` end, or else the `from` end, starts when it is as near
/// the end as it may be, and the stretch of the leg it may take.
fn near(wanted: &Wanted<'_>, leg: Leg, to: bool) -> (i64, (i64, i64)) {
    let free = wanted.free(leg, wanted.pen.gap);
    let length = wanted.along(leg);
    let rising = if leg.level() {
        leg.from.0 <= leg.to.0
    } else {
        leg.from.1 <= leg.to.1
    };
    if rising == to {
        (sub(free.1, length), free)
    } else {
        (free.0, free)
    }
}

/// The place for the label of one end: on the leg at that end, else on the next, as near the
/// end as is clear and never more than its own length further off. With `apart`, only a place
/// where the words do not read as another line's, or none.
fn end_spot(
    out: &Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    wanted: &Wanted<'_>,
    to: bool,
    apart: bool,
) -> Option<Spot> {
    let mut all: Vec<(usize, Leg)> = legs(wanted.points).into_iter().enumerate().collect();
    if to {
        all.reverse();
        // On a 4-leg corner self-loop's outer arc, prefer the vertical outer leg (leg 2) over
        // the short horizontal return stub (leg 3) so all three labels group along the outer arc.
        if wanted.outer_sides.is_some() && all.len() == 4 {
            all.swap(0, 1);
        }
    }
    let inner = within(canvas, wanted.border);
    let open = opened(canvas, inner, wanted);
    let search = Search {
        out,
        containers,
        wanted,
    };
    for &(leg_idx, leg) in all.iter().take(2) {
        let (start, free) = near(wanted, leg, to);
        let length = wanted.along(leg);
        let low = free.0.max(sub(start, length));
        let high = sub(free.1, length).min(add(start, length));
        let padding = (wanted.side.is_none() && wanted.outer_sides.is_none()).then_some(canvas);
        for canvas in [Some(inner), Some(open), padding].into_iter().flatten() {
            if let Some(spot) = search.near_end((leg, leg_idx), (start, low, high), canvas, apart) {
                return Some(spot);
            }
        }
    }
    if apart {
        return None;
    }
    // Nowhere clear: where it belongs, for the checker to say what it meets.
    let &(_, leg) = all.first()?;
    Some(Spot {
        leg,
        first_side: true,
        start: floor_whole(near(wanted, leg, to).0),
        length: wanted.along(leg),
        clear: false,
    })
}

/// The clear place for a label, or else the place it belongs.
pub(super) fn spot(
    out: &Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    wanted: &Wanted<'_>,
    apart: bool,
) -> Option<Spot> {
    if let Some(to) = wanted.end {
        return end_spot(out, containers, canvas, wanted, to, apart);
    }
    let all = legs(wanted.points);
    let preferred = wanted.forced.unwrap_or(wanted.leg);
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|&i| {
        let leg = all.get(i);
        (
            i != preferred,
            leg.is_some_and(|l| !l.level()),
            leg.map_or(Reverse(0), |l| Reverse(l.length())),
        )
    });
    if wanted.forced.is_some() {
        order.truncate(1);
    }
    // The full margins first; then only the gap off each end; then a canvas that may be
    // widened or deepened, which a label beside a line at its edge needs. The padding is
    // used only where nothing inside it has a place, and the figure is then given room there.
    let inner = within(canvas, wanted.border);
    let open = opened(canvas, inner, wanted);
    let padding = (wanted.side.is_none() && wanted.outer_sides.is_none()).then_some(canvas);
    let search = Search {
        out,
        containers,
        wanted,
    };
    // When placing along a self-loop's outer arc, try the preferred crown leg with both full
    // margin and tight gap before falling back to shorter stub legs.
    if wanted.outer_sides.is_some()
        && let Some(&leg) = all.get(preferred)
    {
        for (margin, canvas) in [
            (wanted.pen.margin, inner),
            (wanted.pen.gap, inner),
            (wanted.pen.gap, open),
        ] {
            if let Some(spot) = search.on_leg(leg, preferred, margin, canvas) {
                return Some(spot);
            }
        }
    }
    let passes = [
        Some((wanted.pen.margin, inner)),
        Some((wanted.pen.gap, inner)),
        Some((wanted.pen.gap, open)),
        padding.map(|canvas| (wanted.pen.gap, canvas)),
    ];
    for (margin, canvas) in passes.into_iter().flatten() {
        for &i in &order {
            let Some(&leg) = all.get(i) else { continue };
            if let Some(spot) = search.on_leg(leg, i, margin, canvas) {
                return Some(spot);
            }
        }
    }
    belonging(wanted, &all, preferred)
}

/// Where the label belongs on the preferred leg, clear or not.
fn belonging(wanted: &Wanted<'_>, all: &[Leg], preferred: usize) -> Option<Spot> {
    let &leg = all.get(preferred.min(all.len().checked_sub(1)?))?;
    let free = wanted.free(leg, wanted.pen.gap);
    let length = wanted.along(leg).min(sub(free.1, free.0).max(0));
    let start = if length < wanted.along(leg) {
        free.0.min(free.1)
    } else {
        centre(wanted, leg, preferred, free)
    };
    Some(Spot {
        leg,
        first_side: true,
        start: floor_whole(start),
        length,
        clear: false,
    })
}
