//! The ink of an arrow: its legs, its bends and its head.

use super::shape::Shape;
use tympan_model::drawing::bends;
use tympan_model::geom::{Point, Rect};

/// The line of an arrow along `path`: it stops at the base of its head.
pub(super) fn line(path: &[Point], length: i32) -> Vec<Point> {
    let mut drawn = path.to_vec();
    let (Some(&tip), Some(&before)) = (path.last(), path.iter().rev().nth(1)) else {
        return drawn;
    };
    if let Some(last) = drawn.last_mut() {
        *last = Point {
            x: tip
                .x
                .saturating_sub(length.saturating_mul(tip.x.saturating_sub(before.x).signum())),
            y: tip
                .y
                .saturating_sub(length.saturating_mul(tip.y.saturating_sub(before.y).signum())),
        };
    }
    drawn
}

/// The boxes of the rounded corners of an arrow along `path`, each corner clamped to its own
/// adjoining legs by [`bends`].
pub(super) fn rounds(path: &[Point], shape: Shape) -> Vec<Rect> {
    let drawn = line(path, shape.length);
    let all = bends(&drawn, shape.corner, shape.width)
        .into_iter()
        .flatten();
    all.map(|bend| bend.ink).collect()
}
/// The ink of one leg: the line widened by its stroke, and half a stroke past a turn.
pub(in crate::place::timeline) fn strip(
    p: Point,
    q: Point,
    width: i32,
    turns: (bool, bool),
) -> Rect {
    let low = width >> 1;
    let high = width.saturating_sub(low);
    let along = |a: i32, b: i32, turns: (bool, bool)| {
        let ((start, first), (end, second)) = if a <= b {
            ((a, turns.0), (b, turns.1))
        } else {
            ((b, turns.1), (a, turns.0))
        };
        (
            if first {
                start.saturating_sub(low)
            } else {
                start
            },
            if second {
                end.saturating_add(high)
            } else {
                end
            },
        )
    };
    if p.y == q.y {
        let (x0, x1) = along(p.x, q.x, turns);
        Rect {
            x0,
            y0: p.y.saturating_sub(low),
            x1,
            y1: p.y.saturating_add(high),
        }
    } else {
        let (y0, y1) = along(p.y, q.y, turns);
        Rect {
            x0: p.x.saturating_sub(low),
            y0,
            x1: p.x.saturating_add(high),
            y1,
        }
    }
}

pub(super) fn bounds(points: &[Point]) -> Rect {
    let mut all = Rect {
        x0: i32::MAX,
        y0: i32::MAX,
        x1: i32::MIN,
        y1: i32::MIN,
    };
    for p in points {
        all = Rect {
            x0: all.x0.min(p.x),
            y0: all.y0.min(p.y),
            x1: all.x1.max(p.x),
            y1: all.y1.max(p.y),
        };
    }
    all
}

pub(in crate::place::timeline) fn meets(a: Rect, b: Rect, air: i32) -> bool {
    a.x0 < b.x1.saturating_add(air)
        && b.x0 < a.x1.saturating_add(air)
        && a.y0 < b.y1.saturating_add(air)
        && b.y0 < a.y1.saturating_add(air)
}
/// Where `ink` is within `air` of `other`.
pub(super) fn common(ink: Rect, other: Rect, air: i32) -> Rect {
    Rect {
        x0: ink.x0.max(other.x0.saturating_sub(air)),
        y0: ink.y0.max(other.y0.saturating_sub(air)),
        x1: ink.x1.min(other.x1.saturating_add(air)),
        y1: ink.y1.min(other.y1.saturating_add(air)),
    }
}

/// The box of the head an arrow along `path` ends in.
pub(in crate::place::timeline) fn head(path: &[Point], length: i32, across: i32) -> Option<Rect> {
    let (&tip, &before) = (path.last()?, path.iter().rev().nth(1)?);
    let back = |from: i32, to: i32| {
        from.saturating_sub(length.saturating_mul(from.saturating_sub(to).signum()))
    };
    let base = Point {
        x: back(tip.x, before.x),
        y: back(tip.y, before.y),
    };
    let wide = across >> 1;
    let (dx, dy) = if tip.y == before.y {
        (0, wide)
    } else {
        (wide, 0)
    };
    Some(bounds(&[
        tip,
        Point {
            x: base.x.saturating_add(dx),
            y: base.y.saturating_add(dy),
        },
        Point {
            x: base.x.saturating_sub(dx),
            y: base.y.saturating_sub(dy),
        },
    ]))
}
