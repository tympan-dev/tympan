//! Lines of one stem that part and meet again, or run into a head that is not theirs too.

use std::collections::BTreeSet;

use tympan_kernel::{INK_GAP, Rect};
use tympan_model::drawing::OpKind;
use tympan_model::geom::Point;
use tympan_model::id::ItemRef;
use tympan_model::placed::Placed;

use crate::block::{add, sub};

/// The edges of stems whose lines, having left each other, meet again, or meet a head that is
/// not theirs too.
pub(super) fn meeting_again(placed: &Placed) -> BTreeSet<usize> {
    let mut lines: Vec<Line<'_>> = Vec::new();
    for (at, edge) in placed.scene().edges.iter().enumerate() {
        let Some(trunk) = edge.trunk else { continue };
        let Some(&ItemRef::Edge(number)) = placed.items().get(edge.first) else {
            continue;
        };
        let route = placed.drawing().ops.iter().find_map(|op| {
            if let OpKind::Route { points, .. } = &op.kind
                && op.item == edge.first
            {
                Some(points.as_slice())
            } else {
                None
            }
        });
        if let Some(points) = route {
            lines.push(Line {
                trunk,
                number,
                points,
                at,
            });
        }
    }
    let mut found = BTreeSet::new();
    for (i, one) in lines.iter().enumerate() {
        for other in lines.iter().skip(i.saturating_add(1)) {
            if one.trunk == other.trunk
                && (cross_after_parting(one.points, other.points)
                    || meets_head(placed, one, other)
                    || meets_head(placed, other, one))
            {
                found.extend([one.number, other.number]);
            }
        }
    }
    found
}

/// A line of a stem, as drawn.
struct Line<'a> {
    trunk: u32,
    /// The edge's number in the figure, and its place in the scene.
    number: usize,
    at: usize,
    points: &'a [Point],
}

/// Whether what `other` paints comes within a unit of a head of `one`, other than a head of the
/// same kind and box that both lines share.
fn meets_head(placed: &Placed, one: &Line<'_>, other: &Line<'_>) -> bool {
    let scene = placed.scene();
    // Every rectangle an edge paints.
    let painted = |at: usize| {
        scene
            .items
            .iter()
            .filter(move |item| item.edge == Some(at))
            .map(|item| item.rect)
    };
    let heads = |at: usize| {
        placed.drawing().ops.iter().filter_map(move |op| {
            let item = scene.items.get(op.item)?;
            if item.edge != Some(at) {
                return None;
            }
            if let OpKind::Head { kind, .. } = op.kind {
                Some((item.rect, kind))
            } else {
                None
            }
        })
    };
    let near = |a: Rect, b: Rect| {
        let apart = |a0: i32, a1: i32, b0: i32, b1: i32| {
            a1.saturating_add(INK_GAP) <= b0 || b1.saturating_add(INK_GAP) <= a0
        };
        !apart(a.x0, a.x1, b.x0, b.x1) && !apart(a.y0, a.y1, b.y0, b.y1)
    };
    heads(one.at).any(|(head, kind)| {
        let shared = heads(other.at).any(|(h, k)| h == head && k == kind);
        !shared && painted(other.at).any(|ink| near(head, ink))
    })
}

/// Whether two routes that may start or end together touch again after they part.
fn cross_after_parting(one: &[Point], other: &[Point]) -> bool {
    let whole = |p: &[Point]| -> Vec<(i64, i64)> {
        p.iter().map(|p| (i64::from(p.x), i64::from(p.y))).collect()
    };
    let (mut a, mut b) = (whole(one), whole(other));
    // Where they part, from the start they share or from the end.
    let mut partings = Vec::new();
    for _ in 0..2 {
        if a.first() == b.first() {
            part(&mut a, &mut b);
            partings.extend(a.first().filter(|&p| Some(p) == b.first()).copied());
        }
        a.reverse();
        b.reverse();
    }
    let legs = |p: &[(i64, i64)]| -> Vec<((i64, i64), (i64, i64))> {
        p.iter().copied().zip(p.iter().copied().skip(1)).collect()
    };
    let over = |(a, b): ((i64, i64), (i64, i64)), (c, d): ((i64, i64), (i64, i64))| {
        a.0.min(b.0) <= c.0.max(d.0)
            && c.0.min(d.0) <= a.0.max(b.0)
            && a.1.min(b.1) <= c.1.max(d.1)
            && c.1.min(d.1) <= a.1.max(b.1)
    };
    // Where they part they still touch: a shared corner is no meeting.
    let ends = |(from, to): ((i64, i64), (i64, i64)), p| from == p || to == p;
    legs(&a).into_iter().any(|x| {
        legs(&b)
            .into_iter()
            .any(|y| over(x, y) && !partings.iter().any(|&p| ends(x, p) && ends(y, p)))
    })
}

/// Takes off two routes that start together what they run together, leaving each to start
/// where they part.
fn part(a: &mut Vec<(i64, i64)>, b: &mut Vec<(i64, i64)>) {
    while let (Some(&from), Some(&x), Some(&y)) = (a.first(), a.get(1), b.get(1)) {
        let way = |to: (i64, i64)| (sub(to.0, from.0).signum(), sub(to.1, from.1).signum());
        if way(x) != way(y) {
            break;
        }
        let far = |to: (i64, i64)| add(sub(to.0, from.0).abs(), sub(to.1, from.1).abs());
        let near = if far(x) <= far(y) { x } else { y };
        for (route, end) in [(&mut *a, x), (&mut *b, y)] {
            if end == near {
                route.remove(0);
            } else if let Some(first) = route.first_mut() {
                *first = near;
            }
        }
    }
}
