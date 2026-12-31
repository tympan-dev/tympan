//! Which arrowheads end which lines, and each head on the grid.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::geom::Point;
use tympan_model::head::{HeadKind, HeadSize};

use super::route::{Leg, Line, line};
use super::scale::Scale;
use super::{ExportError, PIXEL};

/// An arrowhead on the pixel grid: the filled triangle's corners, or another head's measures.
pub(super) struct Head {
    pub(super) points: Vec<Point>,
    pub(super) other: Option<(Point, HeadSize)>,
}

/// An arrowhead as layout draws it, at one end of a route.
#[derive(Clone, Copy)]
pub(super) struct Drawn {
    /// Its entry.
    pub(super) entry: usize,
    pub(super) tip: Point,
    /// Where its line stops.
    pub(super) stop: Point,
    /// The way it points: one of the two is zero.
    pub(super) towards: (i32, i32),
    pub(super) form: Form,
}

#[derive(Clone, Copy)]
pub(super) enum Form {
    /// The corners of a filled triangle beside its tip.
    Triangle(Point, Point),
    Other(HeadKind, HeadSize),
}

/// Every route and arrowhead of a drawing, by the index of its entry.
pub(super) struct Plan {
    pub(super) lines: BTreeMap<usize, Line>,
    pub(super) heads: BTreeMap<usize, Head>,
    /// The heights of the level rules, in the figure.
    pub(super) rules: BTreeSet<i32>,
}

/// An entry as the head of the line that stops at `end`.
fn head_at(entry: usize, op: &Op, end: Point) -> Option<Drawn> {
    let drawn = match &op.kind {
        OpKind::Polygon { points, .. } => {
            let [tip, one, two] = points.as_slice() else {
                return None;
            };
            let middle = |a: i32, b: i32| {
                let sum = i64::from(a).saturating_add(i64::from(b));
                (sum & 1 == 0)
                    .then(|| i32::try_from(sum >> 1).ok())
                    .flatten()
            };
            let base = Point {
                x: middle(one.x, two.x)?,
                y: middle(one.y, two.y)?,
            };
            ((base.x == tip.x) != (base.y == tip.y)).then_some(())?;
            Drawn {
                entry,
                tip: *tip,
                stop: base,
                towards: (
                    tip.x.saturating_sub(base.x).signum(),
                    tip.y.saturating_sub(base.y).signum(),
                ),
                form: Form::Triangle(*one, *two),
            }
        }
        OpKind::Head {
            kind,
            tip,
            direction: (dx, dy),
            size,
            ..
        } => {
            let inset = kind.inset(*size);
            Drawn {
                entry,
                tip: *tip,
                stop: Point {
                    x: tip.x.saturating_sub(dx.saturating_mul(inset)),
                    y: tip.y.saturating_sub(dy.saturating_mul(inset)),
                },
                towards: (*dx, *dy),
                form: Form::Other(*kind, *size),
            }
        }
        OpKind::Rect { .. }
        | OpKind::Outline { .. }
        | OpKind::Route { .. }
        | OpKind::Curve { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Rule { .. }
        | OpKind::Line { .. }
        | OpKind::Dot { .. }
        | OpKind::Area { .. }
        | OpKind::Symbol { .. } => return None,
    };
    (drawn.stop == end).then_some(drawn)
}

pub(super) fn plan(drawing: &Drawing, scale: &Scale) -> Result<Plan, ExportError> {
    let mut heads = BTreeMap::new();
    let mut lines = BTreeMap::new();
    for (n, op) in drawing.ops.iter().enumerate() {
        let OpKind::Route {
            points,
            radius,
            width,
            ..
        } = &op.kind
        else {
            continue;
        };
        let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
            continue;
        };
        // The heads this line stops at: layout writes them after their line, its own first.
        let head = |end: Point| {
            drawing
                .ops
                .iter()
                .enumerate()
                .skip(n.saturating_add(1))
                .take(2)
                // What a curve carries on is not this line's.
                .take_while(|(_, op)| !matches!(op.kind, OpKind::Curve { .. }))
                .find_map(|(m, other)| head_at(m, other, end))
        };
        let ends = [head(last), head(first)];
        let (line, painted) = line(points, *radius, *width, ends, scale)?;
        for (drawn, painted) in ends.iter().zip(painted) {
            if let (Some(drawn), Some(painted)) = (drawn, painted) {
                heads.insert(drawn.entry, painted);
            }
        }
        lines.insert(n, line);
    }
    let rule = |op: &Op| match &op.kind {
        OpKind::Rule { from, to, .. } if from.y == to.y => Some(from.y),
        OpKind::Rule { .. }
        | OpKind::Line { .. }
        | OpKind::Area { .. }
        | OpKind::Dot { .. }
        | OpKind::Rect { .. }
        | OpKind::Route { .. }
        | OpKind::Curve { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Outline { .. }
        | OpKind::Symbol { .. } => None,
    };
    let rules = drawing.ops.iter().filter_map(rule).collect();
    Ok(Plan {
        lines,
        heads,
        rules,
    })
}

/// A head on the grid at one end of a line whose last leg there is `leg`: where its line stops,
/// its tip along the leg, and what is painted. `ahead` is whether the head points towards
/// larger coordinates.
pub(super) fn snapped_head(
    drawn: Drawn,
    leg: Leg,
    scale: &Scale,
) -> Result<(i32, i32, Head), ExportError> {
    let tip_along = scale.edge(leg.along(drawn.tip));
    let (dx, dy) = drawn.towards;
    let ahead = if leg.horizontal { dx } else { dy } > 0;
    let back = |by: i32| {
        if ahead {
            tip_along.saturating_sub(by)
        } else {
            tip_along.saturating_add(by)
        }
    };
    let across = |p: Point| if leg.horizontal { p.y } else { p.x };
    let half = leg.high.saturating_sub(leg.low) >> 1;
    // How far the head reaches to a side: half the line's width and then whole pixels.
    let out = |reach: i32| {
        let beyond = reach
            .saturating_sub(half)
            .saturating_add(PIXEL >> 1)
            .checked_div_euclid(PIXEL)
            .unwrap_or(0)
            .max(1)
            .saturating_mul(PIXEL);
        half.saturating_add(beyond)
    };
    let whole = |length: i32| {
        let length = scale.stroke(length);
        // A head one pixel long is a tick: it no longer says which way the edge goes.
        if length < PIXEL.saturating_mul(2) {
            Err(ExportError::TooSmall)
        } else {
            Ok(length)
        }
    };
    let tip = leg.at(tip_along, leg.centre());
    match drawn.form {
        Form::Triangle(one, two) => {
            let base = drawn.stop;
            let length = whole(
                leg.along(drawn.tip)
                    .saturating_sub(leg.along(base))
                    .saturating_abs(),
            )?;
            let stop = back(length);
            let out = out(scale.near(across(one).saturating_sub(across(base)).saturating_abs()));
            let wing = |p: Point| {
                let side = if across(p) < across(base) {
                    leg.centre().saturating_sub(out)
                } else {
                    leg.centre().saturating_add(out)
                };
                leg.at(stop, side)
            };
            let painted = Head {
                points: vec![tip, wing(one), wing(two)],
                other: None,
            };
            Ok((stop, tip_along, painted))
        }
        Form::Other(kind, size) => {
            let size = HeadSize {
                length: whole(size.length)?,
                width: out(scale.near(size.width >> 1)).saturating_mul(2),
                stroke: scale.stroke(size.stroke),
            };
            // The line stops on a pixel edge.
            let inset = kind
                .inset(size)
                .saturating_add(PIXEL >> 1)
                .checked_div(PIXEL)
                .unwrap_or(0)
                .saturating_mul(PIXEL);
            let reach = size.width >> 1;
            let painted = Head {
                points: vec![
                    leg.at(tip_along, leg.centre().saturating_sub(reach)),
                    leg.at(back(size.length), leg.centre().saturating_add(reach)),
                ],
                other: Some((tip, size)),
            };
            Ok((back(inset), tip_along, painted))
        }
    }
}
