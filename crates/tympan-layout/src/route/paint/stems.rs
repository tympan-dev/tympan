//! Lines of one trunk: which are one line, and how the stretch they share is painted.

use tympan_model::drawing::{Op, OpKind, Stem};
use tympan_model::geom::Point;
use tympan_model::id::Name;
use tympan_model::kit::Rgb8;

use crate::block::{add, half, sub};
use crate::route::types::{Trunk, UNIT};

use super::point;

/// Where an edge of a trunk begins and ends.
pub(super) struct Ported<'a> {
    pub(super) edge: usize,
    pub(super) trunk: &'a Trunk,
    /// The boxes it leaves and enters.
    pub(super) ends: [&'a Name; 2],
    pub(super) ports: [Option<(i64, i64)>; 2],
}

/// The trunk each edge is checked as part of. The lines of a trunk that do leave by one port, or
/// arrive by one, are one line, directly or through others; lines that only carry the same name
/// are not, and are judged like any two.
pub(super) fn one_line(ported: &[Ported<'_>]) -> Vec<(usize, u32)> {
    let joined = |a: &Ported<'_>, b: &Ported<'_>| {
        a.trunk == b.trunk
            && [0, 1].iter().any(|&end| {
                a.ends.get(end) == b.ends.get(end) && a.ports.get(end) == b.ports.get(end)
            })
    };
    let mut lines: Vec<Vec<&Ported<'_>>> = Vec::new();
    for one in ported {
        let (with, apart): (Vec<_>, Vec<_>) = lines
            .into_iter()
            .partition(|line| line.iter().any(|other| joined(one, other)));
        let mut line: Vec<_> = with.into_iter().flatten().collect();
        line.push(one);
        lines = apart;
        lines.push(line);
    }
    (0u32..)
        .zip(lines)
        .flat_map(|(n, line)| line.into_iter().map(move |p| (p.edge, n)))
        .collect()
}

/// A route of a trunk, as drawn.
pub(super) struct Branch<'a> {
    pub(super) trunk: &'a Trunk,
    /// The boxes it leaves and enters.
    pub(super) ends: [&'a Name; 2],
    /// Its entry in the drawing; its heads follow it.
    pub(super) op: usize,
    pub(super) color: Rgb8,
    pub(super) radius: i64,
    pub(super) points: Vec<Point>,
}

/// Where lines of one trunk in different colours run together, the shared stretch is painted in
/// `color`, up to where they part, and so is a head on it. Lines of one colour keep theirs.
pub(super) fn paint_stems(ops: &mut [Op], branches: &[Branch<'_>], color: Rgb8) {
    for branch in branches {
        // The longer of what it shares from its start and to its end.
        let mut found: Option<(i64, Stem)> = None;
        for at_end in [false, true] {
            let end = usize::from(at_end);
            let along = |b: &Branch<'_>| {
                let mut points = b.points.clone();
                if at_end {
                    points.reverse();
                }
                points
            };
            let points = along(branch);
            let shared = branches
                .iter()
                .filter(|other| {
                    other.trunk == branch.trunk
                        && other.ends.get(end) == branch.ends.get(end)
                        && other.color != branch.color
                })
                .map(|other| stem_length(&points, &along(other), branch.radius))
                .max()
                .unwrap_or(0);
            if shared > 0
                && found.is_none_or(|(length, _)| shared > length)
                && let Some(until) = point_at(&points, shared)
            {
                found = Some((
                    shared,
                    Stem {
                        until,
                        at_end,
                        color,
                    },
                ));
            }
        }
        let Some((_, stem)) = found else { continue };
        let Some(op) = ops.get_mut(branch.op) else {
            continue;
        };
        if let OpKind::Route { stem: of, .. } = &mut op.kind {
            *of = Some(stem);
        }
        // The head at the shared end is drawn once for all.
        let head = if stem.at_end {
            branch.points.last()
        } else {
            branch.points.first()
        };
        let Some(&head) = head else { continue };
        for op in ops.iter_mut().skip(branch.op.saturating_add(1)).take(2) {
            paint_head(&mut op.kind, head, color);
        }
    }
}

/// Paints the head whose tip is at `at`; any other entry is left.
fn paint_head(op: &mut OpKind, at: Point, color: Rgb8) {
    if let OpKind::Head { tip, color: of, .. } = op {
        if near_to(*tip, at) {
            *of = color;
        }
    } else if let OpKind::Polygon { points, fill } = op
        && points.first().is_some_and(|&tip| near_to(tip, at))
    {
        *fill = color;
    }
}

/// Whether a head's tip belongs to the line that stops at `stop`: a head is no longer than
/// this.
fn near_to(tip: Point, stop: Point) -> bool {
    let reach = 32 * UNIT;
    i64::from(tip.x)
        .saturating_sub(i64::from(stop.x))
        .saturating_abs()
        <= reach
        && i64::from(tip.y)
            .saturating_sub(i64::from(stop.y))
            .saturating_abs()
            <= reach
}

/// How far `a` is painted in the neutral stem colour against another branch `b` of a different
/// colour on the same trunk: at least what they coincide on, and for a fork/join with a
/// distributor bar, the entire bar up to `a`'s turn into its drop leg (or up to the bar for a
/// straight drop through the junction).
fn stem_length(a: &[Point], b: &[Point], radius: i64) -> i64 {
    let base = together(a, b, radius);
    if a.first() != b.first() {
        return base;
    }
    let dir_len = |from: Point, to: Point| {
        let (dx, dy) = (
            i64::from(to.x).saturating_sub(i64::from(from.x)),
            i64::from(to.y).saturating_sub(i64::from(from.y)),
        );
        (
            (dx.signum(), dy.signum()),
            dx.saturating_abs().saturating_add(dy.saturating_abs()),
        )
    };
    let (Some(&a0), Some(&a1), Some(&b0), Some(&b1)) = (a.first(), a.get(1), b.first(), b.get(1))
    else {
        return base;
    };
    let (a_dir0, a_len0) = dir_len(a0, a1);
    let (b_dir0, b_len0) = dir_len(b0, b1);
    if a_dir0 != b_dir0 || a_len0 == 0 || b_len0 == 0 {
        return base;
    }
    // A 3-leg fork/join branch (stem -> distributor bar -> drop): when another branch of a
    // different colour shares the stem to the same turn (or goes straight through it), paint the
    // whole distributor bar up to this branch's turn into its drop leg.
    if let [_, p1, p2, p3] = a {
        let shares_bar = (b.len() >= 3 && b1 == *p1) || (b.len() == 2 && b_len0 >= a_len0);
        if shares_bar {
            let (_, bar_len) = dir_len(*p1, *p2);
            let (_, drop_len) = dir_len(*p2, *p3);
            let turn_radius = radius.min(half(bar_len)).min(half(drop_len));
            return base.max(sub(add(a_len0, bar_len), turn_radius).max(0));
        }
    }
    // A straight drop through the junction of a fork whose other branch turns at `b1`.
    if a.len() == 2 && b.len() >= 3 && b_len0 < a_len0 {
        return base.max(b_len0);
    }
    base
}

/// How far two routes run together from their starts: to where they part, less the corner
/// that begins there.
fn together(a: &[Point], b: &[Point], radius: i64) -> i64 {
    let way = |from: Point, to: Point| {
        let (dx, dy) = (
            i64::from(to.x).saturating_sub(i64::from(from.x)),
            i64::from(to.y).saturating_sub(i64::from(from.y)),
        );
        (
            (dx.signum(), dy.signum()),
            dx.saturating_abs().saturating_add(dy.saturating_abs()),
        )
    };
    if a.first() != b.first() {
        return 0;
    }
    let legs = |points: &[Point]| -> Vec<((i64, i64), i64)> {
        points
            .iter()
            .zip(points.iter().skip(1))
            .map(|(&from, &to)| way(from, to))
            .collect()
    };
    let (a, b) = (legs(a), legs(b));
    let mut shared = 0_i64;
    for (i, (&(one, length), &(two, other))) in a.iter().zip(&b).enumerate() {
        if one != two {
            // They part at a corner already passed.
            return if i == 0 {
                0
            } else {
                sub(shared, radius).max(0)
            };
        }
        shared = add(shared, length.min(other));
        if length != other {
            // One turns, or ends, on the other's leg.
            let turns = if length < other { &a } else { &b };
            let on = turns.len() > i.saturating_add(1);
            return if on {
                sub(shared, radius).max(0)
            } else {
                shared
            };
        }
    }
    shared
}

/// The point so far along a route from its start.
fn point_at(points: &[Point], distance: i64) -> Option<Point> {
    let mut left = distance;
    for (&from, &to) in points.iter().zip(points.iter().skip(1)) {
        let (dx, dy) = (
            i64::from(to.x).saturating_sub(i64::from(from.x)),
            i64::from(to.y).saturating_sub(i64::from(from.y)),
        );
        let length = dx.saturating_abs().saturating_add(dy.saturating_abs());
        if left <= length {
            return Some(point((
                add(i64::from(from.x), dx.signum().saturating_mul(left)),
                add(i64::from(from.y), dy.signum().saturating_mul(left)),
            )));
        }
        left = sub(left, length);
    }
    None
}
