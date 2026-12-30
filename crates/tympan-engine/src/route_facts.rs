//! Shared geometric facts of a placed route: which side of each box it touches, how many
//! orthogonal legs it has, which way it goes, its overall direction, and the heads drawn on its
//! ends ([figure in words RFC]).
//!
//! Both [`crate::words`] and future reading rules read these facts so they cannot disagree about
//! a route.
//!
//! [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md

use tympan_kernel::Rect;
use tympan_model::diag::{CompassSide, FlowDirection, RouteWay, Units};
use tympan_model::drawing::OpKind;
use tympan_model::id::ItemRef;
use tympan_model::placed::Placed;

/// The geometric facts of one placed route.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct RouteFacts {
    /// Side of the `from` box its first segment touches.
    pub(crate) leaves: CompassSide,
    /// Side of the `to` box its last segment touches.
    pub(crate) enters: CompassSide,
    /// Number of orthogonal legs.
    pub(crate) legs: usize,
    /// Shape of the route.
    pub(crate) way: RouteWay,
    /// Overall direction from `from` to `to`, absent for a self-loop.
    pub(crate) direction: Option<FlowDirection>,
    /// Heads drawn at `[from, to]`, `"none"` when absent.
    pub(crate) heads: [String; 2],
}

/// Computes all shared facts for one placed route.
pub(crate) fn facts(
    placed: &Placed,
    edge: usize,
    from_rect: Rect,
    to_rect: Rect,
    same_box: bool,
    points: &[[Units; 2]],
) -> RouteFacts {
    let corners = collapse_legs(points);
    let leaves = match (corners.first(), corners.get(1)) {
        (Some(&tip), Some(&next)) => side_of(tip, next, from_rect),
        (Some(&tip), None) => nearest_side(tip, from_rect),
        (None, _) => CompassSide::E,
    };
    let enters = match (
        corners.last(),
        corners.len().checked_sub(2).and_then(|i| corners.get(i)),
    ) {
        (Some(&tip), Some(&prev)) => side_of(tip, prev, to_rect),
        (Some(&tip), None) => nearest_side(tip, to_rect),
        (None, _) => CompassSide::W,
    };
    let legs = corners.len().saturating_sub(1);
    let way = way_of(&corners, leaves, enters, from_rect, to_rect, same_box);
    let direction = direction_of(from_rect, to_rect, same_box);
    let heads = heads_of(placed, edge, &corners);
    RouteFacts {
        leaves,
        enters,
        legs,
        way,
        direction,
        heads,
    }
}

/// Collapses zero-length and collinear consecutive runs into corner points.
pub(crate) fn collapse_legs(points: &[[Units; 2]]) -> Vec<[Units; 2]> {
    let mut out: Vec<[Units; 2]> = Vec::with_capacity(points.len());
    for &p in points {
        if out.last().copied() == Some(p) {
            continue;
        }
        if let [.., a, b] = out.as_slice() {
            let same_x = a[0] == b[0] && b[0] == p[0];
            let same_y = a[1] == b[1] && b[1] == p[1];
            if (same_x || same_y)
                && let Some(last) = out.last_mut()
            {
                *last = p;
                continue;
            }
        }
        out.push(p);
    }
    out
}

/// The outward compass direction from `tip` towards `next`, when orthogonal and non-zero.
fn away_side(tip: [Units; 2], next: [Units; 2]) -> Option<CompassSide> {
    let dx = i64::from(next[0].0).saturating_sub(i64::from(tip[0].0));
    let dy = i64::from(next[1].0).saturating_sub(i64::from(tip[1].0));
    match (dx.cmp(&0), dy.cmp(&0)) {
        (std::cmp::Ordering::Greater, std::cmp::Ordering::Equal) => Some(CompassSide::E),
        (std::cmp::Ordering::Less, std::cmp::Ordering::Equal) => Some(CompassSide::W),
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Greater) => Some(CompassSide::S),
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Less) => Some(CompassSide::N),
        _ => None,
    }
}

/// Which side of `rect` the segment starting at `tip` towards `next` touches.
pub(crate) fn side_of(tip: [Units; 2], next: [Units; 2], rect: Rect) -> CompassSide {
    let [Units(x), Units(y)] = tip;
    let touches = |side: CompassSide| match side {
        CompassSide::N => y == rect.y0 && rect.x0 <= x && x <= rect.x1,
        CompassSide::E => x == rect.x1 && rect.y0 <= y && y <= rect.y1,
        CompassSide::S => y == rect.y1 && rect.x0 <= x && x <= rect.x1,
        CompassSide::W => x == rect.x0 && rect.y0 <= y && y <= rect.y1,
    };
    let away = away_side(tip, next);
    if let Some(side) = away
        && touches(side)
    {
        return side;
    }
    for side in [
        CompassSide::N,
        CompassSide::E,
        CompassSide::S,
        CompassSide::W,
    ] {
        if touches(side) {
            return side;
        }
    }
    away.unwrap_or_else(|| nearest_side(tip, rect))
}

/// The side of `rect` nearest to `end`.
pub(crate) fn nearest_side(end: [Units; 2], rect: Rect) -> CompassSide {
    let far = |a: i32, b: i32| i64::from(a).saturating_sub(i64::from(b)).saturating_abs();
    let [Units(x), Units(y)] = end;
    [
        (far(y, rect.y0), CompassSide::N),
        (far(x, rect.x1), CompassSide::E),
        (far(y, rect.y1), CompassSide::S),
        (far(x, rect.x0), CompassSide::W),
    ]
    .into_iter()
    .min_by_key(|&(d, _)| d)
    .map_or(CompassSide::W, |(_, side)| side)
}

/// Classifies the shape of a placed route.
pub(crate) fn way_of(
    points: &[[Units; 2]],
    leaves: CompassSide,
    enters: CompassSide,
    from_rect: Rect,
    to_rect: Rect,
    same_box: bool,
) -> RouteWay {
    if same_box {
        return RouteWay::Loop;
    }
    let legs = points.len().saturating_sub(1);
    if legs <= 1 {
        return RouteWay::Straight;
    }
    if legs == 2 {
        return RouteWay::OneBend;
    }
    if leaves == enters {
        return match leaves {
            CompassSide::N => RouteWay::Above,
            CompassSide::S => RouteWay::Below,
            CompassSide::W => RouteWay::Left,
            CompassSide::E => RouteWay::Right,
        };
    }
    side_of_detour(points, from_rect, to_rect).unwrap_or(RouteWay::Legs)
}

/// The side of both boxes that a route's inner legs go round, where they keep to one.
fn side_of_detour(points: &[[Units; 2]], from_rect: Rect, to_rect: Rect) -> Option<RouteWay> {
    let inner = points
        .get(1..points.len().saturating_sub(1))
        .unwrap_or_default();
    if inner.is_empty() {
        return None;
    }
    let min_y = from_rect.y0.min(to_rect.y0);
    let max_y = from_rect.y1.max(to_rect.y1);
    let min_x = from_rect.x0.min(to_rect.x0);
    let max_x = from_rect.x1.max(to_rect.x1);
    let mut has_above = false;
    let mut has_below = false;
    let mut has_left = false;
    let mut has_right = false;
    for (a, b) in inner.iter().zip(inner.iter().skip(1)) {
        if a[1] == b[1] {
            if a[1].0 < min_y {
                has_above = true;
            }
            if a[1].0 > max_y {
                has_below = true;
            }
        }
        if a[0] == b[0] {
            if a[0].0 < min_x {
                has_left = true;
            }
            if a[0].0 > max_x {
                has_right = true;
            }
        }
    }
    if has_above && !has_below {
        return Some(RouteWay::Above);
    }
    if has_below && !has_above {
        return Some(RouteWay::Below);
    }
    if has_left && !has_right {
        return Some(RouteWay::Left);
    }
    if has_right && !has_left {
        return Some(RouteWay::Right);
    }
    None
}

/// Overall compass direction between the centres of `from_rect` and `to_rect`.
pub(crate) fn direction_of(
    from_rect: Rect,
    to_rect: Rect,
    same_box: bool,
) -> Option<FlowDirection> {
    if same_box {
        return None;
    }
    let from_x = i64::from(from_rect.x0).saturating_add(i64::from(from_rect.x1));
    let from_y = i64::from(from_rect.y0).saturating_add(i64::from(from_rect.y1));
    let to_x = i64::from(to_rect.x0).saturating_add(i64::from(to_rect.x1));
    let to_y = i64::from(to_rect.y0).saturating_add(i64::from(to_rect.y1));
    let dx = to_x.saturating_sub(from_x);
    let dy = to_y.saturating_sub(from_y);
    if dx == 0 && dy == 0 {
        return None;
    }
    if dx.saturating_abs() >= dy.saturating_abs() {
        Some(if dx >= 0 {
            FlowDirection::Right
        } else {
            FlowDirection::Left
        })
    } else {
        Some(if dy >= 0 {
            FlowDirection::Down
        } else {
            FlowDirection::Up
        })
    }
}

/// The heads drawn on edge `edge` in `placed`, as `[from_head, to_head]` (`"none"` when absent).
pub(crate) fn heads_of(placed: &Placed, edge: usize, points: &[[Units; 2]]) -> [String; 2] {
    let mut heads = ["none".to_owned(), "none".to_owned()];
    let (Some(&start), Some(&end)) = (points.first(), points.last()) else {
        return heads;
    };
    let dist = |p: (i32, i32), q: [Units; 2]| {
        i64::from(p.0)
            .saturating_sub(i64::from(q[0].0))
            .saturating_abs()
            .saturating_add(
                i64::from(p.1)
                    .saturating_sub(i64::from(q[1].0))
                    .saturating_abs(),
            )
    };
    for op in &placed.drawing().ops {
        if placed.items().get(op.item) != Some(&ItemRef::EdgeMark(edge)) {
            continue;
        }
        let (kind, tip) = match &op.kind {
            OpKind::Polygon { points: poly, .. } => {
                let Some(tip) = poly.first() else { continue };
                ("triangle", (tip.x, tip.y))
            }
            OpKind::Head { kind, tip, .. } => (kind.name(), (tip.x, tip.y)),
            OpKind::Rect { .. }
            | OpKind::Outline { .. }
            | OpKind::Route { .. }
            | OpKind::Curve { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Symbol { .. } => continue,
        };
        let d_start = dist(tip, start);
        let d_end = dist(tip, end);
        if d_start < d_end {
            heads[0] = kind.to_owned();
        } else if d_end < d_start || heads[1] == "none" {
            heads[1] = kind.to_owned();
        } else {
            heads[0] = kind.to_owned();
        }
    }
    heads
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(n: i32) -> Units {
        Units(n * 1024)
    }

    fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect {
            x0: x0 * 1024,
            y0: y0 * 1024,
            x1: x1 * 1024,
            y1: y1 * 1024,
        }
    }

    #[test]
    fn sides_and_ways_match_geometry() {
        let a = rect(0, 0, 100, 50);
        let b = rect(150, 0, 250, 50);
        let c = rect(150, 100, 250, 150);

        // Straight right.
        let pts = [[u(100), u(25)], [u(150), u(25)]];
        assert_eq!(side_of(pts[0], pts[1], a), CompassSide::E);
        assert_eq!(side_of(pts[1], pts[0], b), CompassSide::W);
        assert_eq!(
            way_of(&pts, CompassSide::E, CompassSide::W, a, b, false),
            RouteWay::Straight
        );
        assert_eq!(direction_of(a, b, false), Some(FlowDirection::Right));

        // Straight up.
        let up_pts = [[u(200), u(100)], [u(200), u(50)]];
        assert_eq!(side_of(up_pts[0], up_pts[1], c), CompassSide::N);
        assert_eq!(side_of(up_pts[1], up_pts[0], b), CompassSide::S);
        assert_eq!(direction_of(c, b, false), Some(FlowDirection::Up));

        // Round below (s to s, 3 legs).
        let below = [
            [u(200), u(50)],
            [u(200), u(90)],
            [u(50), u(90)],
            [u(50), u(50)],
        ];
        assert_eq!(
            way_of(&below, CompassSide::S, CompassSide::S, b, a, false),
            RouteWay::Below
        );
        assert_eq!(direction_of(b, a, false), Some(FlowDirection::Left));

        // One bend.
        let bend = [[u(50), u(50)], [u(50), u(125)], [u(150), u(125)]];
        assert_eq!(
            way_of(&bend, CompassSide::S, CompassSide::W, a, c, false),
            RouteWay::OneBend
        );

        // Self-loop.
        let loop_pts = [
            [u(100), u(15)],
            [u(120), u(15)],
            [u(120), u(35)],
            [u(100), u(35)],
        ];
        assert_eq!(
            way_of(&loop_pts, CompassSide::E, CompassSide::E, a, a, true),
            RouteWay::Loop
        );
        assert_eq!(direction_of(a, a, true), None);

        // Z-step (3 legs, E -> W, stays between y0..y1).
        let z = [
            [u(100), u(25)],
            [u(125), u(25)],
            [u(125), u(125)],
            [u(150), u(125)],
        ];
        assert_eq!(
            way_of(&z, CompassSide::E, CompassSide::W, a, c, false),
            RouteWay::Legs
        );
    }

    #[test]
    fn collapse_legs_merges_collinear_and_zero_length_runs() {
        let pts = [
            [u(0), u(0)],
            [u(0), u(0)],
            [u(50), u(0)],
            [u(100), u(0)],
            [u(100), u(50)],
        ];
        assert_eq!(
            collapse_legs(&pts),
            vec![[u(0), u(0)], [u(100), u(0)], [u(100), u(50)]]
        );
    }
}
