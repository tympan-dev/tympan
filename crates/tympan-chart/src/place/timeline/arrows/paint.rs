//! The ways found, drawn: their lines and heads, and the kernel's edges.

use super::ink::{bounds, line, strip};
use super::shape::{End, LINE_CONTRAST, Way};
use crate::place::geometry::mix;
use crate::place::sheet::Sheet;
use tympan_kernel::{Edge, Item, Role};
use tympan_model::contrast::apca_lc;
use tympan_model::drawing::{Op, OpKind, bends};
use tympan_model::geom::Point;
use tympan_model::id::ItemRef;
use tympan_model::kit::{Kit, Rgb8};

/// The line's colour: the lightest mix of the neutral line and the paper, from seven tenths of
/// the line up, that stands against the paper as a line must, and else the line itself.
/// Mixes `line` toward `paper` as quietly as possible while keeping enough headroom over
/// `LINE_CONTRAST` to clear APCA Lc 30 across tinted timeline bands as well as bare paper.
pub(super) fn legible(paper: Rgb8, line: Rgb8) -> Rgb8 {
    let target = LINE_CONTRAST.saturating_add(40);
    (70..100)
        .map(|percent| mix(paper, line, percent))
        .find(|&color| apca_lc(color, paper).unsigned_abs() >= target)
        .unwrap_or(line)
}
/// Puts everything in the group of `n` into the group of `m`.
fn join(group: &mut [usize], n: usize, m: usize) {
    let (old, new) = (group.get(n).copied(), group.get(m).copied());
    for slot in group {
        if Some(*slot) == old {
            *slot = new.unwrap_or(*slot);
        }
    }
}

/// A trunk for each set of arrows that leave by one place or arrive by one.
pub(super) fn shared(ways: &[Way]) -> Vec<Option<u32>> {
    let mut group: Vec<usize> = (0..ways.len()).collect();
    for (n, way) in ways.iter().enumerate() {
        for (m, other) in ways.iter().enumerate().take(n) {
            let out = way.from == other.from && way.points.first() == other.points.first();
            let into = way.to == other.to && way.points.last() == other.points.last();
            if out || into {
                join(&mut group, n, m);
            }
        }
    }
    group
        .iter()
        .map(|&g| {
            let many = group.iter().filter(|&&other| other == g).count() > 1;
            u32::try_from(g).ok().filter(|_| many)
        })
        .collect()
}
/// Draws each way; the kernel's edges.
pub(super) fn paint(
    sheet: &mut Sheet<'_>,
    kit: &Kit,
    ways: &[Way],
    ends: &[Option<End>],
    (width, length, across): (i32, i32, i32),
) -> Vec<Edge> {
    let trunks = shared(ways);
    // Lighter than a line of a diagram: the bars are what is read, the arrows their order.
    let color = legible(kit.palette.paper, kit.palette.neutral.line);
    let mut edges = Vec::new();
    for (n, way) in ways.iter().enumerate() {
        let (Some(&Some(a)), Some(&Some(b))) = (ends.get(way.from), ends.get(way.to)) else {
            continue;
        };
        let first = sheet.items.len();
        let number = edges.len();
        if !paint_one(
            sheet,
            (n, number),
            way,
            (width, length, across),
            (kit.edges.default.corner, color),
        ) {
            continue;
        }
        edges.push(Edge {
            from: a.index,
            to: b.index,
            first,
            count: way.points.len().saturating_sub(1),
            trunk: trunks.get(n).copied().flatten(),
        });
    }
    edges
}

/// The segments, bends, line and head of arrow `n`, which is edge `number`; whether it has the
/// points to be drawn.
pub(super) fn paint_one(
    sheet: &mut Sheet<'_>,
    (n, number): (usize, usize),
    way: &Way,
    (width, length, across): (i32, i32, i32),
    (radius, color): (i32, Rgb8),
) -> bool {
    let item = |role, rect| Item {
        role,
        rect,
        slot: rect,
        parent: None,
        edge: Some(number),
    };
    let first = sheet.items.len();
    let legs = way.points.len().saturating_sub(1);
    for (i, pair) in way.points.windows(2).enumerate() {
        let [p, q] = pair else { continue };
        let turns = (i > 0, i.saturating_add(1) < legs);
        sheet.table.push(ItemRef::Edge(n));
        sheet
            .items
            .push(item(Role::Segment, strip(*p, *q, width, turns)));
    }
    // The line stops at the base of its head; its segment runs on to the border.
    let drawn = line(&way.points, length);
    let (Some(&tip), Some(&back)) = (way.points.last(), drawn.last()) else {
        return false;
    };
    let (Some(&before), dir) = (way.points.iter().rev().nth(1), |a: i32, b: i32| {
        a.saturating_sub(b).signum()
    }) else {
        return false;
    };
    let (dx, dy) = (dir(tip.x, before.x), dir(tip.y, before.y));
    for bend in bends(&drawn, radius, width).into_iter().flatten() {
        sheet.table.push(ItemRef::Edge(n));
        sheet.items.push(item(Role::Mark, bend.ink));
    }
    sheet.ops.push(Op {
        item: first,
        parts: false,
        kind: OpKind::Route {
            points: drawn,
            radius,
            width,
            color,
            dash: None,
            stem: None,
            gaps: Vec::new(),
        },
    });
    let half = across >> 1;
    let wing = |sign: i32| Point {
        x: back
            .x
            .saturating_add(half.saturating_mul(sign).saturating_mul(dy)),
        y: back
            .y
            .saturating_add(half.saturating_mul(sign).saturating_mul(dx)),
    };
    let corners = [tip, wing(1), wing(-1)];
    let mark = sheet.table.push(ItemRef::EdgeMark(n));
    sheet.items.push(item(Role::Mark, bounds(&corners)));
    sheet.ops.push(Op {
        item: mark,
        parts: false,
        kind: OpKind::Polygon {
            points: corners.to_vec(),
            fill: color,
        },
    });
    true
}
