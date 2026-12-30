//! What stands in the way of a path.

use super::flaws::{corners_apart, crowded_head, hook, off_end, tangle};
use super::ink::{bounds, common, head, meets, rounds, strip};
use super::shape::{AIR, CLOSE, CROSSED, End, IN, LAST, Shape, Way};
use crate::place::geometry::U;
use crate::place::sheet::Sheet;
use tympan_kernel::Role;
use tympan_model::geom::{Point, Rect};

/// One path tried between two items, against what is placed.
pub(super) struct Trial<'a> {
    pub(super) sheet: &'a Sheet<'a>,
    pub(super) ways: &'a [Way],
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) a: End,
    pub(super) b: End,
    pub(super) path: &'a [Point],
    pub(super) shape: Shape<'a>,
    /// Whether the path is one of the plain forms, which all run forward.
    pub(super) forward_only: bool,
    /// The box of its head.
    pub(super) mine: Option<Rect>,
}

/// What stands in the way of `path`: the index of a scene item, or `usize::MAX` where it is
/// another arrow or the path's own shape, and the spot where it stands.
pub(super) fn obstacle(
    sheet: &Sheet<'_>,
    ways: &[Way],
    (from, to): (usize, usize),
    (a, b): (End, End),
    path: &[Point],
    (shape, forward_only): (Shape<'_>, bool),
) -> Option<(usize, Rect)> {
    let trial = Trial {
        sheet,
        ways,
        from,
        to,
        a,
        b,
        path,
        shape,
        forward_only,
        // A head is wider than its line, so it is kept off the other arrows as they are off it.
        mine: head(path, shape.length, shape.across),
    };
    if let Some(spot) = trial.heads() {
        return Some((usize::MAX, spot));
    }
    // Every rounded corner is clear of what it passes and of the arrows that are not one
    // line with this one.
    let turns = rounds(path, shape);
    if let Some(found) = trial.over_items(&turns) {
        return Some(found);
    }
    if let Some(spot) = trial.corners(&turns) {
        return Some((usize::MAX, spot));
    }
    if let Some(spot) = tangle(path, shape.width) {
        return Some((usize::MAX, spot));
    }
    for (i, pair) in path.windows(2).enumerate() {
        let [p, q] = pair else { continue };
        if let Some(found) = trial.leg(i, *p, *q) {
            return Some(found);
        }
    }
    if let Some(spot) = crowded_head(path, shape) {
        return Some((usize::MAX, spot));
    }
    // Last, so that what is named here is a line with no other fault.
    hook(path, shape.corner).map(|spot| (usize::MAX, spot))
}

impl Trial<'_> {
    /// Where this head or another's meets an arrow.
    pub(super) fn heads(&self) -> Option<Rect> {
        let &Trial {
            ways,
            to,
            path,
            mine,
            ..
        } = self;
        let Shape {
            width,
            length,
            across,
            ..
        } = self.shape;
        for way in ways {
            // Into one item at one place, two arrows have one head.
            if way.to == to && way.points.last() == path.last() {
                continue;
            }
            let theirs = head(&way.points, length, across);
            let near = |points: &[Point], head: Option<Rect>| {
                head.is_some_and(|head| {
                    points.windows(2).any(|leg| match leg {
                        [p, q] => meets(strip(*p, *q, width, (true, true)), head, CLOSE),
                        _ => false,
                    })
                })
            };
            if let (Some(mine), Some(theirs)) = (mine, theirs)
                && meets(mine, theirs, CLOSE)
            {
                return Some(theirs);
            }
            if near(path, theirs) {
                return theirs;
            }
            if near(&way.points, mine) {
                return mine;
            }
        }
        None
    }

    /// Where the head or a rounded corner stands on a bar or on words.
    pub(super) fn over_items(&self, turns: &[Rect]) -> Option<(usize, Rect)> {
        let &Trial { sheet, b, mine, .. } = self;
        if let Some(head) = mine {
            for (n, item) in sheet.items.iter().enumerate().skip(1) {
                let words = item.role == Role::Label || (item.role == Role::Box && n != b.index);
                if words && meets(head, item.rect, CLOSE) {
                    return Some((n, head));
                }
            }
        }
        for (n, item) in sheet.items.iter().enumerate().skip(1) {
            let kept = matches!(item.role, Role::Box | Role::Label);
            if kept && let Some(&turn) = turns.iter().find(|&&turn| meets(turn, item.rect, CLOSE)) {
                return Some((n, turn));
            }
        }
        None
    }

    /// Where a rounded corner of this path or of another's meets the other's ink.
    pub(super) fn corners(&self, turns: &[Rect]) -> Option<Rect> {
        self.ways
            .iter()
            .find_map(|way| self.corners_against(way, turns))
    }

    pub(super) fn corners_against(&self, way: &Way, turns: &[Rect]) -> Option<Rect> {
        let &Trial {
            from,
            to,
            path,
            shape,
            mine,
            ..
        } = self;
        let Shape {
            width,
            length,
            across,
            ..
        } = shape;
        let joined = (way.from == from && way.points.first() == path.first())
            || (way.to == to && way.points.last() == path.last());
        if joined {
            // One line with them, it may turn off theirs or share a corner whole; it may not
            // round a corner of its own where theirs rounds another.
            // Nor may a corner of one touch a leg of the other that is not at the end they
            // share.
            let out = way.from == from && way.points.first() == path.first();
            let into = way.to == to && way.points.last() == path.last();
            let theirs = rounds(&way.points, shape);
            let spot = corners_apart(path, &way.points, shape.corner)
                .or_else(|| off_end(&way.points, turns, (out, into), width))
                .or_else(|| off_end(path, &theirs, (out, into), width));
            return spot;
        }
        let theirs = rounds(&way.points, shape);
        let on = |points: &[Point], turns: &[Rect]| {
            turns.iter().copied().find(|&turn| {
                points.windows(2).any(|leg| match leg {
                    [p, q] => meets(strip(*p, *q, width, (false, false)), turn, CLOSE),
                    _ => false,
                })
            })
        };
        let both = turns
            .iter()
            .copied()
            .find(|&a| theirs.iter().any(|&b| meets(a, b, CLOSE)));
        let tip = head(&way.points, length, across);
        let capped = turns
            .iter()
            .copied()
            .find(|&a| tip.is_some_and(|b| meets(a, b, CLOSE)));
        let capping = theirs
            .iter()
            .copied()
            .find(|&a| mine.is_some_and(|b| meets(a, b, CLOSE)));
        both.or(capped)
            .or(capping)
            .or_else(|| on(&way.points, turns))
            .or_else(|| on(path, &theirs))
    }

    /// What is wrong with leg `i`, from `p` to `q`.
    pub(super) fn leg(&self, i: usize, p: Point, q: Point) -> Option<(usize, Rect)> {
        let &Trial {
            sheet,
            a,
            b,
            path,
            shape,
            forward_only,
            ..
        } = self;
        let Shape { width, length, .. } = shape;
        let legs = path.len().saturating_sub(1);
        // Each leg is long enough to be seen, the last to carry its head, and none turns back
        // into the item it leaves. A last leg after a corner also holds the corner: where two
        // arrows come into one item, the one that turns does so well before the head.
        let run = p.x.abs_diff(q.x).max(p.y.abs_diff(q.y));
        let least = if i.saturating_add(1) == legs {
            if legs == 1 {
                length
            } else if forward_only {
                length.saturating_add(LAST)
            } else {
                shape.last
            }
        } else if forward_only {
            2 * U
        } else {
            CROSSED
        };
        let forward = !forward_only || p.y != q.y || q.x > p.x;
        if run < least.unsigned_abs() || !forward {
            let middle = Point {
                x: p.x.midpoint(q.x),
                y: p.y.midpoint(q.y),
            };
            return Some((usize::MAX, bounds(&[middle])));
        }
        let ink = strip(p, q, width, (i > 0, i.saturating_add(1) < legs));
        // A line lying along a rule reads as the rule.
        let near = AIR.saturating_add(width >> 1).unsigned_abs();
        if p.y == q.y && shape.rules.iter().any(|&rule| p.y.abs_diff(rule) < near) {
            return Some((usize::MAX, ink));
        }
        for (n, item) in sheet.items.iter().enumerate().skip(1) {
            let own = (i == 0 && n == a.index) || (i.saturating_add(1) == legs && n == b.index);
            let air = match item.role {
                Role::Box | Role::Label => AIR,
                Role::Segment | Role::Mark => continue,
            };
            if !own && meets(ink, item.rect, air) {
                return Some((n, common(ink, item.rect, air)));
            }
        }
        self.ways
            .iter()
            .find_map(|way| self.leg_against(way, (i, p, q), ink))
            .map(|spot| (usize::MAX, spot))
    }

    /// Where leg `i`, whose ink is `ink`, runs into a leg of `way`.
    pub(super) fn leg_against(
        &self,
        way: &Way,
        (i, p, q): (usize, Point, Point),
        ink: Rect,
    ) -> Option<Rect> {
        let &Trial {
            from,
            to,
            path,
            forward_only,
            ..
        } = self;
        let width = self.shape.width;
        let legs = path.len().saturating_sub(1);
        let theirs = way.points.len().saturating_sub(1);
        for (j, other) in way.points.windows(2).enumerate() {
            let [r, s] = other else { continue };
            let other = strip(*r, *s, width, (j > 0, j.saturating_add(1) < theirs));
            if !meets(ink, other, AIR) {
                continue;
            }
            let level = p.y == q.y;
            if level == (r.y == s.y) {
                // Two arrows out of one place, or into one, are one line there.
                let out = way.from == from && i == 0 && j == 0 && p == *r;
                let into = way.to == to
                    && i.saturating_add(1) == legs
                    && j.saturating_add(1) == theirs
                    && q == *s;
                if !out && !into {
                    return Some(common(ink, other, AIR));
                }
            } else {
                // A crossing goes well past on both sides, or it reads as a joint.
                let (h, v) = if level {
                    ((p, q), (*r, *s))
                } else {
                    ((*r, *s), (p, q))
                };
                // A way that was searched for may cross nearer to a corner, clear of its
                // round.
                let well = if forward_only { IN } else { CROSSED };
                let past = |low: i32, high: i32, at: i32| {
                    at >= low.min(high).saturating_add(well)
                        && at <= low.max(high).saturating_sub(well)
                };
                let crosses = past(h.0.x, h.1.x, v.0.x) && past(v.0.y, v.1.y, h.0.y);
                let joined =
                    (way.from == from && i == 0) || (way.to == to && i.saturating_add(1) == legs);
                if !crosses && !joined {
                    return Some(bounds(&[Point { x: v.0.x, y: h.0.y }]));
                }
            }
        }
        None
    }
}
