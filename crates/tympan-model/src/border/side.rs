//! One side of a path, level, upright or curved, measured along its length.

use tympan_kernel::Rect;

use crate::drawing::{Dash, fitted};
use crate::geom::{PathCommand, Point};

use super::{CHORDS, FINE, narrow};

/// One straight or curved part of an outline.
#[derive(Clone, Debug)]
pub(super) struct Side {
    /// Its four points: a straight one has its controls on its ends.
    pub(super) points: [Point; 4],
    pub(super) straight: bool,
    /// Whether it has no gaps whatever its length.
    pub(super) solid: bool,
    pub(super) length: i64,
    /// How far along it each chord of a curve ends.
    pub(super) marks: Vec<i64>,
}

/// The way from one point to another.
pub(super) fn way(from: Point, to: Point) -> (i64, i64) {
    (
        i64::from(to.x).saturating_sub(i64::from(from.x)),
        i64::from(to.y).saturating_sub(i64::from(from.y)),
    )
}

/// The length of a way given in `1 / 2^shift` of a sub-unit, to the nearest sub-unit below.
pub(super) fn length((x, y): (i64, i64)) -> i64 {
    let square = |v: i64| {
        let v = u128::from(v.unsigned_abs());
        v.saturating_mul(v)
    };
    i64::try_from(square(x).saturating_add(square(y)).isqrt()).unwrap_or(i64::MAX)
}

impl Side {
    pub(super) fn straight(from: Point, to: Point) -> Side {
        Side {
            points: [from, from, to, to],
            straight: true,
            solid: false,
            length: length(way(from, to)),
            marks: Vec::new(),
        }
    }

    pub(super) fn curved(from: Point, command: PathCommand) -> Side {
        let points = match command {
            PathCommand::CubicTo(one, two, to) => [from, one, two, to],
            PathCommand::MoveTo(to) | PathCommand::LineTo(to) | PathCommand::QuadTo(_, to) => {
                return Side::straight(from, to);
            }
            PathCommand::Close => return Side::straight(from, from),
        };
        // Places on the curve in 1 / 64^3 of a sub-unit, where they are exact.
        let place = |k: i64| {
            let l = CHORDS.saturating_sub(k);
            let part = |a: i64, b: i64, c: i64| a.saturating_mul(b).saturating_mul(c);
            let weights = [
                part(l, l, l),
                part(l, l, k).saturating_mul(3),
                part(l, k, k).saturating_mul(3),
                part(k, k, k),
            ];
            let on = |of: fn(Point) -> i32| {
                points.iter().zip(weights).fold(0_i64, |sum, (&p, w)| {
                    sum.saturating_add(i64::from(of(p)).saturating_mul(w))
                })
            };
            (on(|p| p.x), on(|p| p.y))
        };
        let mut marks = Vec::new();
        let mut gone = 0_i64;
        let mut last = place(0);
        for k in 1..=CHORDS {
            let next = place(k);
            let chord = (next.0.saturating_sub(last.0), next.1.saturating_sub(last.1));
            gone = gone.saturating_add(length(chord));
            marks.push(gone >> 18);
            last = next;
        }
        Side {
            points,
            straight: false,
            solid: false,
            length: gone >> 18,
            marks,
        }
    }

    /// The way it leaves its start, or arrives at its end.
    pub(super) fn heading(&self, at_end: bool) -> (i64, i64) {
        let [a, b, c, d] = self.points;
        let tries = if at_end {
            [(c, d), (b, d), (a, d)]
        } else {
            [(a, b), (a, c), (a, d)]
        };
        let mut ways = tries.into_iter().map(|(from, to)| way(from, to));
        ways.find(|&w| w != (0, 0)).unwrap_or((0, 0))
    }

    /// How far along the curve, in `FINE`ths of its parameter, `distance` along it is.
    pub(super) fn parameter(&self, distance: i64) -> i64 {
        let step = FINE.checked_div(CHORDS).unwrap_or(1);
        let mut before = 0_i64;
        let mut base = 0_i64;
        for &mark in &self.marks {
            if distance <= mark {
                let chord = mark.saturating_sub(before).max(1);
                let over = distance.saturating_sub(before).max(0);
                let part = over.saturating_mul(step).checked_div(chord);
                return base.saturating_add(part.unwrap_or(0)).min(FINE);
            }
            before = mark;
            base = base.saturating_add(step);
        }
        FINE
    }

    /// The part of it from one distance to another, as the point it starts at and one command.
    pub(super) fn part(&self, from: i64, to: i64) -> (Point, PathCommand) {
        if self.straight {
            return (self.on(from), PathCommand::LineTo(self.on(to)));
        }
        if from <= 0 && to >= self.length {
            let [a, b, c, d] = self.points;
            return (a, PathCommand::CubicTo(b, c, d));
        }
        let (s, t) = (self.parameter(from), self.parameter(to));
        let one = self.blossom([s, s, t]);
        let two = self.blossom([s, t, t]);
        (self.on(from), PathCommand::CubicTo(one, two, self.on(to)))
    }

    /// The point `distance` along it.
    pub(super) fn on(&self, distance: i64) -> Point {
        let [from, _, _, to] = self.points;
        if distance <= 0 {
            return from;
        }
        if distance >= self.length {
            return to;
        }
        if self.straight {
            let (x, y) = way(from, to);
            let on = |start: i32, whole: i64| {
                let gone = i128::from(whole).saturating_mul(i128::from(distance));
                let gone = gone.checked_div(i128::from(self.length)).unwrap_or(0);
                start.saturating_add(i32::try_from(gone).unwrap_or(0))
            };
            return Point {
                x: on(from.x, x),
                y: on(from.y, y),
            };
        }
        let t = self.parameter(distance);
        self.blossom([t, t, t])
    }

    /// The blossom of the curve, whose values are the points and controls of its parts.
    pub(super) fn blossom(&self, at: [i64; 3]) -> Point {
        // Kept in 1 / 256 of a sub-unit until the end.
        let fine = |p: Point| (i64::from(p.x) << 8, i64::from(p.y) << 8);
        let [mut a, mut b, mut c, d] = self.points.map(fine);
        let between = |p: (i64, i64), q: (i64, i64), t: i64| {
            let one = |p: i64, q: i64| {
                let step = q.saturating_sub(p).saturating_mul(t);
                p.saturating_add(step.checked_div(FINE).unwrap_or(0))
            };
            (one(p.0, q.0), one(p.1, q.1))
        };
        let [first, second, third] = at;
        (a, b, c) = (
            between(a, b, first),
            between(b, c, first),
            between(c, d, first),
        );
        (a, b) = (between(a, b, second), between(b, c, second));
        let (x, y) = between(a, b, third);
        let whole = |v: i64| narrow(v.saturating_add(128) >> 8);
        Point {
            x: whole(x),
            y: whole(y),
        }
    }

    /// Its gaps, each from where the dash before it ends to where the next starts. `into` is how
    /// much of a dash it has at each end: the whole of one, or half of one across a joint.
    pub(super) fn gaps(&self, dash: Dash, [first, last]: [i64; 2]) -> Vec<(i64, i64)> {
        if self.solid {
            return Vec::new();
        }
        let on = i64::from(dash.on);
        // Longer by what the dashes at its ends have on the other side of the joints.
        let before = on.saturating_sub(first);
        let whole = self
            .length
            .saturating_add(before)
            .saturating_add(on.saturating_sub(last));
        fitted(whole, dash)
            .into_iter()
            .map(|(from, to)| {
                (
                    self.gridded(from, before, dash.grid),
                    self.gridded(to, before, dash.grid),
                )
            })
            .filter(|&(from, to)| from > 0 && from < to && to < self.length)
            .collect()
    }

    /// A distance along the pattern as one along the side, its place on a multiple of `grid` when
    /// the side is level or upright.
    pub(super) fn gridded(&self, along: i64, before: i64, grid: i32) -> i64 {
        let along = along.saturating_sub(before);
        let grid = i64::from(grid.max(1));
        let [from, _, _, to] = self.points;
        let (start, forward) = match way(from, to) {
            _ if !self.straight => return along,
            (x, 0) => (i64::from(from.x), x > 0),
            (0, y) => (i64::from(from.y), y > 0),
            _ => return along,
        };
        let start = if forward {
            start
        } else {
            start.saturating_neg()
        };
        let place = start.saturating_add(along).saturating_add(grid >> 1);
        let place = place
            .checked_div_euclid(grid)
            .unwrap_or(0)
            .saturating_mul(grid);
        place.saturating_sub(start)
    }

    /// Whether a line ends in the gap between these distances: whether what holds the gap meets
    /// one of `ends`.
    pub(super) fn met(&self, (from, to): (i64, i64), ends: &[Rect]) -> bool {
        let middle = from.saturating_add(to) >> 1;
        let points = [from, middle, to].map(|d| self.on(d));
        let fold = |of: fn(Point) -> i32| {
            points.iter().fold((i32::MAX, i32::MIN), |(low, high), &p| {
                (low.min(of(p)), high.max(of(p)))
            })
        };
        let ((x0, x1), (y0, y1)) = (fold(|p| p.x), fold(|p| p.y));
        ends.iter().any(|end| {
            x0 < end.x1
                && end.x0 < x1.max(x0.saturating_add(1))
                && y0 < end.y1
                && end.y0 < y1.max(y0.saturating_add(1))
        })
    }
}

/// Whether one side runs on into the next: they turn by less than a sixteenth at the joint.
pub(super) fn smooth(before: &Side, after: &Side) -> bool {
    let ((ax, ay), (bx, by)) = (before.heading(true), after.heading(false));
    let product = |a: i64, b: i64| i128::from(a).saturating_mul(i128::from(b));
    let turn = product(ax, by).saturating_sub(product(ay, bx));
    let on = product(ax, bx).saturating_add(product(ay, by));
    on > 0 && turn.saturating_abs().saturating_mul(16) <= on
}

/// Intervals along straight `side` covered by crossing `gaps`.
pub(super) fn crossing_intervals(side: &Side, gaps: &[Rect]) -> Vec<(i64, i64)> {
    if !side.straight || gaps.is_empty() || side.length <= 0 {
        return Vec::new();
    }
    let [from, _, _, to] = side.points;
    let mut out = Vec::new();
    for gap in gaps {
        let cut = if from.y == to.y {
            if gap.y0 <= from.y && from.y <= gap.y1 {
                let lo = from.x.min(to.x).max(gap.x0);
                let hi = from.x.max(to.x).min(gap.x1);
                if lo < hi {
                    let d0 = i64::from(lo).saturating_sub(i64::from(from.x)).abs();
                    let d1 = i64::from(hi).saturating_sub(i64::from(from.x)).abs();
                    Some((d0.min(d1), d0.max(d1)))
                } else {
                    None
                }
            } else {
                None
            }
        } else if from.x == to.x {
            if gap.x0 <= from.x && from.x <= gap.x1 {
                let lo = from.y.min(to.y).max(gap.y0);
                let hi = from.y.max(to.y).min(gap.y1);
                if lo < hi {
                    let d0 = i64::from(lo).saturating_sub(i64::from(from.y)).abs();
                    let d1 = i64::from(hi).saturating_sub(i64::from(from.y)).abs();
                    Some((d0.min(d1), d0.max(d1)))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        if let Some((a, b)) = cut {
            let a = a.clamp(0, side.length);
            let b = b.clamp(0, side.length);
            if a < b {
                out.push((a, b));
            }
        }
    }
    out
}

/// Merges overlapping or touching gap intervals.
pub(super) fn merge_intervals(mut intervals: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    intervals.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (a, b) in intervals {
        if a >= b {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && a <= last.1
        {
            last.1 = last.1.max(b);
        } else {
            merged.push((a, b));
        }
    }
    merged
}
