//! The paper cutouts where a later route crosses an earlier one, or a box's border.

use tympan_kernel::Rect;

use crate::geom::Point;

use super::{Op, OpKind, half};

/// Clears crossing cutouts on every route and box border in `ops`.
pub fn clear_crossings(ops: &mut [Op]) {
    for op in ops {
        match &mut op.kind {
            OpKind::Rect { gaps, .. } | OpKind::Route { gaps, .. } => gaps.clear(),
            OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Symbol { .. } => {}
        }
    }
}

/// Whether any route or box border in `ops` carries crossing cutouts.
#[must_use]
pub fn has_crossings(ops: &[Op]) -> bool {
    ops.iter().any(|op| match &op.kind {
        OpKind::Rect { gaps, .. } | OpKind::Route { gaps, .. } => !gaps.is_empty(),
        OpKind::Outline { .. }
        | OpKind::Curve { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Area { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Rule { .. }
        | OpKind::Line { .. }
        | OpKind::Dot { .. }
        | OpKind::Symbol { .. } => false,
    })
}

/// Computes `gap`-wide cutouts on each background route segment crossed orthogonally by a later
/// route of a different edge, and on each box/container border crossed strictly by a later route.
pub fn apply_crossings(ops: &mut [Op], gap: i32) {
    let gap = gap.max(0);
    // Snapshot route geometries.
    let routes: Vec<Routed> = ops
        .iter()
        .enumerate()
        .filter_map(|(at, op)| Routed::of(at, op))
        .collect();
    if routes.is_empty() {
        return;
    }
    break_routes(ops, &routes, gap);
    break_borders(ops, &routes, gap);
}

/// A route as it was before any cutout.
struct Routed {
    /// Its place in the display list.
    op: usize,
    item: usize,
    points: Vec<Point>,
    width: i32,
}

impl Routed {
    /// The route `op` draws, if it draws one that can be seen.
    fn of(at: usize, op: &Op) -> Option<Routed> {
        match &op.kind {
            OpKind::Route { points, width, .. } if *width > 0 && points.len() >= 2 => {
                Some(Routed {
                    op: at,
                    item: op.item,
                    points: points.clone(),
                    width: *width,
                })
            }
            OpKind::Route { .. }
            | OpKind::Curve { .. }
            | OpKind::Rect { .. }
            | OpKind::Outline { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Area { .. }
            | OpKind::Dot { .. }
            | OpKind::Symbol { .. } => None,
        }
    }

    /// How much of the stroke lies before its centre line, and how much after.
    fn halves(&self) -> (i32, i32) {
        let low = half(self.width);
        (low, self.width.saturating_sub(low))
    }

    /// Its legs that are level or upright and have a length.
    fn legs(&self) -> impl Iterator<Item = Leg> {
        self.points.windows(2).filter_map(|pair| match *pair {
            [from, to] => Leg::between(from, to),
            _ => None,
        })
    }
}

/// A level or upright leg: where it lies across its direction, and what it spans along it.
#[derive(Clone, Copy)]
struct Leg {
    upright: bool,
    at: i32,
    low: i32,
    high: i32,
}

impl Leg {
    fn between(from: Point, to: Point) -> Option<Leg> {
        let level = from.y == to.y && from.x != to.x;
        let upright = from.x == to.x && from.y != to.y;
        let (at, a, b) = if level {
            (from.y, from.x, to.x)
        } else if upright {
            (from.x, from.y, to.y)
        } else {
            return None;
        };
        Some(Leg {
            upright,
            at,
            low: a.min(b),
            high: a.max(b),
        })
    }

    /// Whether `at`, on this leg's direction, lies strictly within it.
    fn passes(self, at: i32) -> bool {
        self.low < at && at < self.high
    }

    /// The rectangle that spans `along` this leg's direction and `across` it.
    fn rect(self, along: (i32, i32), across: (i32, i32)) -> Rect {
        let (x, y) = if self.upright {
            (across, along)
        } else {
            (along, across)
        };
        Rect {
            x0: x.0,
            y0: y.0,
            x1: x.1,
            y1: y.1,
        }
    }
}

/// Route-route orthogonal crossings: background (earlier) route breaks for foreground (later).
fn break_routes(ops: &mut [Op], routes: &[Routed], gap: i32) {
    let mut route_gaps: Vec<(usize, Rect)> = Vec::new();
    for (i, under) in routes.iter().enumerate() {
        for over in routes.iter().skip(i.saturating_add(1)) {
            if under.item == over.item || over.op <= under.op {
                continue;
            }
            crossed(under, over, gap, &mut route_gaps);
        }
    }
    for (op, cut) in route_gaps {
        if let Some(Op {
            kind: OpKind::Route { gaps, .. },
            ..
        }) = ops.get_mut(op)
        {
            gaps.push(cut);
        }
    }
}

/// Adds the cutout of `under` at each place a leg of `over` crosses one of its legs.
fn crossed(under: &Routed, over: &Routed, gap: i32, found: &mut Vec<(usize, Rect)>) {
    let (under_low, under_high) = under.halves();
    let (over_low, over_high) = over.halves();
    for a in under.legs() {
        for b in over.legs() {
            if a.upright == b.upright || !a.passes(b.at) || !b.passes(a.at) {
                continue;
            }
            let along = (
                b.at.saturating_sub(over_low).saturating_sub(gap),
                b.at.saturating_add(over_high).saturating_add(gap),
            );
            let across = (
                a.at.saturating_sub(under_low).saturating_sub(1),
                a.at.saturating_add(under_high).saturating_add(1),
            );
            found.push((under.op, a.rect(along, across)));
        }
    }
}

/// Route-container-border crossings: break a bordered Rect where a later route strictly
/// straddles one of its sides.
fn break_borders(ops: &mut [Op], routes: &[Routed], gap: i32) {
    for (at, op) in ops.iter_mut().enumerate() {
        let OpKind::Rect {
            rect,
            radius,
            stroke: Some(border),
            gaps,
            ..
        } = &mut op.kind
        else {
            continue;
        };
        if border.width <= 0 {
            continue;
        }
        let edge = Border::new(*rect, *radius, border.width);
        for route in routes.iter().filter(|route| route.op > at) {
            for leg in route.legs() {
                edge.cut(leg, route.halves(), gap, gaps);
            }
        }
    }
}

/// The border of a box as routes break it.
struct Border {
    rect: Rect,
    /// The corner radius drawn.
    round: i32,
    width: i32,
}

impl Border {
    fn new(rect: Rect, radius: i32, width: i32) -> Border {
        let round = radius
            .min(half(rect.x1.saturating_sub(rect.x0)))
            .min(half(rect.y1.saturating_sub(rect.y0)))
            .max(0);
        Border { rect, round, width }
    }

    /// Adds the cutouts where `leg` passes through a side, clear of the corners.
    fn cut(&self, leg: Leg, (low, high): (i32, i32), gap: i32, gaps: &mut Vec<Rect>) {
        let rect = self.rect;
        // The ends of the sides the leg can pass through, and where those sides stand.
        let (side, stands) = if leg.upright {
            ((rect.x0, rect.x1), [rect.y0, rect.y1])
        } else {
            ((rect.y0, rect.y1), [rect.x0, rect.x1])
        };
        let (start, end) = (
            side.0.saturating_add(self.round),
            side.1.saturating_sub(self.round),
        );
        if leg.at <= start || leg.at >= end {
            return;
        }
        for stand in stands {
            if !leg.passes(stand) {
                continue;
            }
            let from = leg.at.saturating_sub(low).saturating_sub(gap).max(start);
            let to = leg.at.saturating_add(high).saturating_add(gap).min(end);
            if from < to {
                let through = (
                    stand.saturating_sub(self.width).saturating_sub(1),
                    stand.saturating_add(self.width).saturating_add(1),
                );
                gaps.push(leg.rect(through, (from, to)));
            }
        }
    }
}
