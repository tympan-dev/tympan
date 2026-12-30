//! The places an arrow tries first: the plain forms of its path.

use super::shape::{CORNER, End, IN, OFF};
use tympan_model::geom::{Point, Rect};

pub(super) fn middle(a: i32, b: i32) -> i32 {
    a.midpoint(b)
}

/// The places to try, the most natural first.
pub(super) fn paths(a: End, b: End) -> Vec<Vec<Point>> {
    let (e, l) = (a.rect, b.rect);
    let (ey, ly) = (middle(e.y0, e.y1), middle(l.y0, l.y1));
    let at = |x, y| Point { x, y };
    let mut all = Vec::new();
    if ey == ly {
        all.push(vec![at(e.x1, ey), at(l.x0, ly)]);
        return all;
    }
    let below = ly > ey;
    let leave = if below { e.y1 } else { e.y0 };
    let arrive = if below { l.y0 } else { l.y1 };
    let centre = middle(e.x0, e.x1);
    // Where a line may stand on a side of `r`: clear of its round corners.
    let on = |x: i32, r: Rect| x >= r.x0.saturating_add(CORNER) && x <= r.x1.saturating_sub(CORNER);
    let from: Vec<i32> = if a.point {
        vec![centre]
    } else {
        let places = [e.x1.saturating_sub(IN), centre, e.x0.saturating_add(IN)];
        places.into_iter().filter(|&x| on(x, e)).collect()
    };
    // Down or up from the earlier item, then level into the later one.
    for &x in &from {
        all.push(vec![at(x, leave), at(x, ly), at(l.x0, ly)]);
    }
    // Straight down or up, where one stands over the other.
    let low = e.x0.max(l.x0).saturating_add(IN);
    let high = e.x1.min(l.x1).saturating_sub(IN);
    let straight = match (a.point, b.point) {
        (true, _) => vec![centre],
        (false, true) => vec![middle(l.x0, l.x1)],
        (false, false) => vec![middle(low, high), high, low],
    };
    for x in straight {
        let within = |r: Rect, point: bool| {
            if point {
                x == middle(r.x0, r.x1)
            } else {
                x >= r.x0.saturating_add(IN) && x <= r.x1.saturating_sub(IN)
            }
        };
        if within(e, a.point) && within(l, b.point) {
            all.push(vec![at(x, leave), at(x, arrive)]);
        }
    }
    // Level out of the earlier item, then down or up into the later one.
    let turn: Vec<i32> = if b.point {
        vec![middle(l.x0, l.x1)]
    } else {
        let least = e.x1.max(l.x0).saturating_add(IN);
        let places = [least, middle(l.x0, l.x1).max(least)];
        places.into_iter().filter(|&x| on(x, l)).collect()
    };
    for &x in &turn {
        if x > e.x1 {
            all.push(vec![at(e.x1, ey), at(x, ey), at(x, arrive)]);
        }
    }
    // Where the earlier item's own words stand in that way: off its row, along, and into the
    // later item from above or below. Try roomier offsets first so corners keep their radius.
    let offsets = [
        middle(leave, arrive),
        if below {
            leave.saturating_add(IN)
        } else {
            leave.saturating_sub(IN)
        },
        if below {
            leave.saturating_add(OFF)
        } else {
            leave.saturating_sub(OFF)
        },
    ];
    for by in offsets {
        let between = if below {
            by > leave && by < arrive
        } else {
            by < leave && by > arrive
        };
        if !between {
            continue;
        }
        for &x in &from {
            for &into in &turn {
                if into > x {
                    all.push(vec![
                        at(x, leave),
                        at(x, by),
                        at(into, by),
                        at(into, arrive),
                    ]);
                }
            }
        }
    }
    all
}
