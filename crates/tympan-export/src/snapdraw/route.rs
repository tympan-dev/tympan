//! A route on the pixel grid: its legs, its line and the rectangles they paint.

use tympan_kernel::snap::snap_span;
use tympan_model::drawing::{Bend, Op, OpKind, bends};
use tympan_model::geom::{Point, Rect};

use super::heads::{Drawn, Head, snapped_head};
use super::scale::Scale;
use super::{ExportError, PIXEL};

/// One leg of a snapped route.
#[derive(Clone, Copy)]
pub(super) struct Leg {
    pub(super) horizontal: bool,
    /// Whether it runs towards larger coordinates.
    pub(super) forward: bool,
    /// The sides of the stroke across the line.
    pub(super) low: i32,
    pub(super) high: i32,
}

impl Leg {
    pub(super) fn centre(self) -> i32 {
        // Both are whole pixels, so the sum is even.
        self.low.saturating_add(self.high) >> 1
    }

    pub(super) fn along(self, p: Point) -> i32 {
        if self.horizontal { p.x } else { p.y }
    }

    pub(super) fn at(self, along: i32, across: i32) -> Point {
        if self.horizontal {
            Point {
                x: along,
                y: across,
            }
        } else {
            Point {
                x: across,
                y: along,
            }
        }
    }
}

/// A route on the pixel grid.
pub(super) struct Line {
    pub(super) legs: Vec<Leg>,
    /// The drawn corners, ends included.
    pub(super) points: Vec<Point>,
    /// Where each leg's strip ends along itself: under an arrowhead, at its tip.
    pub(super) ends: Vec<(i32, i32)>,
    pub(super) width: i32,
    pub(super) radius: i32,
}

/// Where a point of a route lies on the route snapped: on the centre line of its leg, and on a
/// pixel edge along it, kept clear of the leg's snapped bends.
pub(super) fn on_line(points: &[Point], line: &Line, at: Point, scale: &Scale) -> Point {
    let holds = |(from, to): (&Point, &Point)| {
        from.x.min(to.x) <= at.x
            && at.x <= from.x.max(to.x)
            && from.y.min(to.y) <= at.y
            && at.y <= from.y.max(to.y)
    };
    let found = points
        .iter()
        .zip(points.iter().skip(1))
        .position(holds)
        .and_then(|n| Some((n, line.legs.get(n)?)));
    let Some((n, leg)) = found else {
        return scale.corner(at);
    };
    let raw = scale.edge(leg.along(at));
    let turns = bends(&line.points, line.radius, line.width);
    let (Some(&a), Some(&b)) = (line.points.get(n), line.points.get(n.saturating_add(1))) else {
        return leg.at(raw, leg.centre());
    };
    let (start, end) = (leg.along(a), leg.along(b));
    let mut low = start.min(end);
    let mut high = start.max(end);
    // Keep the colour cut on the straight stretch between any snapped bends of this leg.
    if let Some(prev) = n
        .checked_sub(1)
        .and_then(|i| turns.get(i))
        .copied()
        .flatten()
    {
        let leave = leg.along(prev.leave);
        if leg.forward {
            low = low.max(leave);
        } else {
            high = high.min(leave);
        }
    }
    if let Some(next) = turns.get(n).copied().flatten() {
        let enter = leg.along(next.enter);
        if leg.forward {
            high = high.min(enter);
        } else {
            low = low.max(enter);
        }
    }
    let clamped = if low <= high {
        raw.clamp(low, high)
    } else {
        raw
    };
    leg.at(clamped, leg.centre())
}

/// A route on the grid, with the heads at its end and its start as they are painted.
pub(super) fn line(
    points: &[Point],
    radius: i32,
    width: i32,
    [end_head, start_head]: [Option<Drawn>; 2],
    scale: &Scale,
) -> Result<(Line, [Option<Head>; 2]), ExportError> {
    let mut legs = Vec::new();
    for (from, to) in points.iter().zip(points.iter().skip(1)) {
        let horizontal = from.y == to.y && from.x != to.x;
        let (centre, forward) = if horizontal {
            (from.y, to.x > from.x)
        } else {
            (from.x, to.y > from.y)
        };
        let (low, high) = snap_span(centre, width, &scale.ratio);
        legs.push(Leg {
            horizontal,
            forward,
            low: low.saturating_mul(PIXEL),
            high: high.saturating_mul(PIXEL),
        });
    }
    let (Some(first), Some(last), Some(start), Some(end)) = (
        legs.first().copied(),
        legs.last().copied(),
        points.first().copied(),
        points.last().copied(),
    ) else {
        let line = Line {
            legs,
            points: points.iter().map(|&p| scale.corner(p)).collect(),
            ends: Vec::new(),
            width: scale.stroke(width),
            radius: scale.radius(radius),
        };
        return Ok((line, [None, None]));
    };

    // Each end: where the drawn line stops, how far its strip goes, and the head there.
    let at_end = |drawn: Option<Drawn>, leg: Leg, at: Point| {
        Ok::<_, ExportError>(match drawn {
            Some(drawn) => {
                let (stop, tip, head) = snapped_head(drawn, leg, scale)?;
                (stop, tip, Some(head))
            }
            None => {
                let along = scale.edge(leg.along(at));
                (along, along, None)
            }
        })
    };
    let (start_stop, start_tip, start_painted) = at_end(start_head, first, start)?;
    let (end_stop, end_tip, end_painted) = at_end(end_head, last, end)?;

    let mut snapped = vec![first.at(start_stop, first.centre())];
    for (before, after) in legs.iter().zip(legs.iter().skip(1)) {
        // The corner is where the two centre lines meet.
        snapped.push(before.at(after.centre(), before.centre()));
    }
    snapped.push(last.at(end_stop, last.centre()));

    let mut ends = Vec::new();
    for (n, leg) in legs.iter().enumerate() {
        let near = match n.checked_sub(1).and_then(|m| legs.get(m)) {
            // At a turn the strip reaches the far side of the other leg.
            Some(other) if leg.forward => other.low,
            Some(other) => other.high,
            None => start_tip,
        };
        let far = match legs.get(n.saturating_add(1)) {
            Some(other) if leg.forward => other.high,
            Some(other) => other.low,
            None => end_tip,
        };
        ends.push((near, far));
    }

    // The line, without its heads, must still run the right way from end to end.
    let runs = |leg: Leg, from: i32, to: i32| if leg.forward { to > from } else { to < from };
    let before = snapped.iter().rev().nth(1).map_or(0, |&p| last.along(p));
    let after = snapped.get(1).map_or(0, |&p| first.along(p));
    if (end_painted.is_some() && !runs(last, before, end_stop))
        || (start_painted.is_some() && !runs(first, start_stop, after))
    {
        return Err(ExportError::TooSmall);
    }
    let line = Line {
        legs,
        points: snapped,
        ends,
        width: scale.stroke(width),
        radius: scale.radius(radius),
    };
    Ok((line, [end_painted, start_painted]))
}

/// The rectangles of a route's legs and bends, with the items they are.
pub(super) fn strips(line: &Line, op: &Op) -> Vec<(usize, Rect)> {
    let mut all = Vec::new();
    for (leg, &(a, b)) in line.legs.iter().zip(&line.ends) {
        let (from, to) = (leg.at(a.min(b), leg.low), leg.at(a.max(b), leg.high));
        all.push(Rect {
            x0: from.x,
            y0: from.y,
            x1: to.x,
            y1: to.y,
        });
    }
    let OpKind::Route {
        points,
        radius,
        width,
        ..
    } = &op.kind
    else {
        return Vec::new();
    };
    let now = bends(&line.points, line.radius, line.width);
    let corners = line.legs.iter().zip(line.legs.iter().skip(1));
    for ((was, bend), (before, after)) in
        bends(points, *radius, *width).iter().zip(now).zip(corners)
    {
        if was.is_none() {
            continue;
        }
        let (across, down) = if before.horizontal {
            (before, after)
        } else {
            (after, before)
        };
        let square = Rect {
            x0: down.low,
            y0: across.low,
            x1: down.high,
            y1: across.high,
        };
        all.push(bend.map_or(square, |b: Bend| b.ink));
    }
    (op.item..).zip(all).collect()
}
