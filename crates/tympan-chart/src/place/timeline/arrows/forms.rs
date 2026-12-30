//! The places an arrow tries first: the plain forms of its path.

use super::shape::{CORNER, End, IN, OFF};
use tympan_model::geom::{Point, Rect};

pub(super) fn middle(a: i32, b: i32) -> i32 {
    a.midpoint(b)
}

/// The two items an arrow ties, and where it leaves the earlier one.
struct Pair {
    a: End,
    b: End,
    e: Rect,
    l: Rect,
    below: bool,
    /// The edge of the earlier item it leaves by, and of the later one it arrives at.
    leave: i32,
    arrive: i32,
    centre: i32,
}

fn at(x: i32, y: i32) -> Point {
    Point { x, y }
}

/// Where a line may stand on a side of `r`: clear of its round corners.
fn on(x: i32, r: Rect) -> bool {
    x >= r.x0.saturating_add(CORNER) && x <= r.x1.saturating_sub(CORNER)
}

/// The places to try, the most natural first.
pub(super) fn paths(a: End, b: End) -> Vec<Vec<Point>> {
    let (e, l) = (a.rect, b.rect);
    let (ey, ly) = (middle(e.y0, e.y1), middle(l.y0, l.y1));
    let mut all = Vec::new();
    if ey == ly {
        all.push(vec![at(e.x1, ey), at(l.x0, ly)]);
        return all;
    }
    let below = ly > ey;
    let pair = Pair {
        a,
        b,
        e,
        l,
        below,
        leave: if below { e.y1 } else { e.y0 },
        arrive: if below { l.y0 } else { l.y1 },
        centre: middle(e.x0, e.x1),
    };
    let from = pair.exits();
    let turn = pair.entries();
    // Down or up from the earlier item, then level into the later one.
    for &x in &from {
        all.push(vec![at(x, pair.leave), at(x, ly), at(l.x0, ly)]);
    }
    pair.straight(&mut all);
    // Level out of the earlier item, then down or up into the later one.
    for &x in &turn {
        if x > e.x1 {
            all.push(vec![at(e.x1, ey), at(x, ey), at(x, pair.arrive)]);
        }
    }
    pair.jogs(&from, &turn, &mut all);
    all
}

impl Pair {
    /// Where a line may leave the earlier item downwards or upwards.
    fn exits(&self) -> Vec<i32> {
        let (e, centre) = (self.e, self.centre);
        if self.a.point {
            return vec![centre];
        }
        let places = [e.x1.saturating_sub(IN), centre, e.x0.saturating_add(IN)];
        places.into_iter().filter(|&x| on(x, e)).collect()
    }

    /// Where a level line out of the earlier item may turn into the later one.
    fn entries(&self) -> Vec<i32> {
        let (e, l) = (self.e, self.l);
        if self.b.point {
            return vec![middle(l.x0, l.x1)];
        }
        let least = e.x1.max(l.x0).saturating_add(IN);
        let places = [least, middle(l.x0, l.x1).max(least)];
        places.into_iter().filter(|&x| on(x, l)).collect()
    }

    /// Straight down or up, where one stands over the other.
    fn straight(&self, all: &mut Vec<Vec<Point>>) {
        let &Pair {
            a,
            b,
            e,
            l,
            leave,
            arrive,
            centre,
            ..
        } = self;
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
    }

    /// Where the earlier item's own words stand in that way: off its row, along, and into the
    /// later item from above or below. Try roomier offsets first so corners keep their radius.
    fn jogs(&self, from: &[i32], turn: &[i32], all: &mut Vec<Vec<Point>>) {
        let &Pair {
            below,
            leave,
            arrive,
            ..
        } = self;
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
            if between {
                self.jog(by, (from, turn), all);
            }
        }
    }

    /// Every jog along `by`.
    fn jog(&self, by: i32, (from, turn): (&[i32], &[i32]), all: &mut Vec<Vec<Point>>) {
        for &x in from {
            for &into in turn.iter().filter(|&&into| into > x) {
                all.push(vec![
                    at(x, self.leave),
                    at(x, by),
                    at(into, by),
                    at(into, self.arrive),
                ]);
            }
        }
    }
}
