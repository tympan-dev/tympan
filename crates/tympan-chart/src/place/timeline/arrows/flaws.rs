//! The faults a path can have by its own shape, or against another's corners.

use super::ink::{bounds, common, head, line, meets, strip};
use super::shape::{OWN, Shape};
use crate::place::geometry::U;
use tympan_model::drawing::bends;
use tympan_model::geom::{Point, Rect};

/// The first of `turns` that touches a leg of `points` which is neither its first, where the
/// two leave as one, nor its last, where they arrive as one.
pub(super) fn off_end(
    points: &[Point],
    turns: &[Rect],
    (out, into): (bool, bool),
    width: i32,
) -> Option<Rect> {
    let legs = points.len().saturating_sub(1);
    turns.iter().copied().find(|&turn| {
        points.windows(2).enumerate().any(|(i, leg)| match leg {
            [p, q] => {
                let shared = (out && i == 0) || (into && i.saturating_add(1) == legs);
                !shared && meets(strip(*p, *q, width, (false, false)), turn, U)
            }
            _ => false,
        })
    })
}

/// Where the head of an arrow stands so near a leg or a bend of its own line, other than the
/// ones it stands on, that a picture snapped to pixels could put the one onto the other (X002).
pub(super) fn crowded_head(path: &[Point], shape: Shape) -> Option<Rect> {
    let head = head(path, shape.length, shape.across)?;
    let drawn = line(path, shape.length);
    let legs = drawn
        .windows(2)
        .zip(0_usize..)
        .filter_map(|(leg, i)| match leg {
            [p, q] if i.saturating_add(2) < drawn.len() => {
                Some(strip(*p, *q, shape.width, (i > 0, true)))
            }
            _ => None,
        });
    let turns = bends(&drawn, shape.corner, shape.width);
    let before_last = turns.len().saturating_sub(1);
    let turns = turns.into_iter().take(before_last).flatten().map(|b| b.ink);
    legs.chain(turns).find(|&part| meets(part, head, OWN))
}

/// Where a line turns back on itself just before its head, within less than two of its corners'
/// radii: a hook, which reads as a fault in the line, and whose bend the head lands on where
/// the picture is snapped to pixels.
pub(in crate::place::timeline) fn hook(path: &[Point], radius: i32) -> Option<Rect> {
    let [.., a, b, c, d] = path else { return None };
    let short = radius.saturating_mul(2).unsigned_abs();
    let back = (b.x.cmp(&a.x), b.y.cmp(&a.y)) == (c.x.cmp(&d.x), c.y.cmp(&d.y));
    let narrow = b.x.abs_diff(c.x) < short && b.y.abs_diff(c.y) < short;
    // A long leg that turns round and comes back is a way round, not a hook.
    let small = a.x.abs_diff(b.x) < short && a.y.abs_diff(b.y) < short;
    (back && narrow && small).then(|| Rect {
        x0: b.x.min(c.x),
        y0: b.y.min(c.y),
        x1: b.x.max(c.x).saturating_add(1),
        y1: b.y.max(c.y).saturating_add(1),
    })
}

/// Where a corner of `path` comes near a corner of `theirs` that is not the same corner.
pub(super) fn corners_apart(path: &[Point], theirs: &[Point], radius: i32) -> Option<Rect> {
    let near = radius.saturating_mul(2).unsigned_abs();
    path.windows(3).find_map(|mine| {
        let [a, p, b] = mine else { return None };
        let other = theirs.windows(3).any(|leg| match leg {
            [c, q, d] => {
                let close = p.x.abs_diff(q.x) < near && p.y.abs_diff(q.y) < near;
                let towards = |u: &Point, v: &Point| {
                    (
                        v.x.saturating_sub(u.x).signum(),
                        v.y.saturating_sub(u.y).signum(),
                    )
                };
                let same =
                    p == q && towards(a, p) == towards(c, q) && towards(p, b) == towards(q, d);
                close && !same
            }
            _ => false,
        });
        other.then(|| bounds(&[*p]))
    })
}

/// Where a path meets itself.
pub(super) fn tangle(path: &[Point], width: i32) -> Option<Rect> {
    let legs: Vec<Rect> = path
        .windows(2)
        .filter_map(|leg| match leg {
            [p, q] => Some(strip(*p, *q, width, (false, false))),
            _ => None,
        })
        .collect();
    legs.iter().enumerate().find_map(|(i, &a)| {
        let later = legs.iter().skip(i.saturating_add(2));
        later
            .copied()
            .find(|&b| meets(a, b, U))
            .map(|b| common(a, b, U))
    })
}
