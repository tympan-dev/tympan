//! Each entry of a drawing on the grid.

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::snap::snap_span;
use tympan_model::border::Broken;
use tympan_model::drawing::{Dash, Drawing, Op, OpKind, Stem};
use tympan_model::geom::Point;
use tympan_model::head::HeadSize;
use tympan_model::kit::Stroke;

use super::PIXEL;
use super::heads::Plan;
use super::ink::symbol_ink;
use super::route::on_line;
use super::scale::Scale;
use super::shape::{fitted_custom_shape, scaled_line, scaled_shape};

/// The height on the grid of a level edge that lies on a rule, one of those at `rules`: the
/// middle of the rule as it is drawn there. The foot of a layer in a stack lies on none.
fn level_foot(edge: &[Point], rules: &BTreeSet<i32>, scale: &Scale) -> Option<i32> {
    let first = edge.first()?;
    let level = rules.contains(&first.y) && edge.iter().all(|p| p.y == first.y);
    level.then(|| {
        let (low, high) = snap_span(first.y, PIXEL, &scale.ratio);
        low.saturating_add(high).saturating_mul(PIXEL) >> 1
    })
}

/// An edge of an area: its ends on whole pixels across, every other point where it is.
fn scaled_edge(edge: &[Point], level: Option<i32>, scale: &Scale) -> Vec<Point> {
    let last = edge.len().saturating_sub(1);
    let point = |(n, p): (usize, &Point)| Point {
        x: if n == 0 || n == last {
            scale.edge(p.x)
        } else {
            scale.near(p.x)
        },
        y: level.unwrap_or_else(|| scale.near(p.y)),
    };
    edge.iter().enumerate().map(point).collect()
}

/// How far each text block moves to put its left side on a pixel edge, by its item.
pub(super) fn shifts(drawing: &Drawing, scale: &Scale) -> BTreeMap<usize, i32> {
    let mut left: BTreeMap<usize, i32> = BTreeMap::new();
    for op in &drawing.ops {
        if let OpKind::Glyphs { origin, .. } = &op.kind {
            let x = left.entry(op.item).or_insert(origin.x);
            *x = (*x).min(origin.x);
        }
    }
    left.into_iter()
        .map(|(item, x)| (item, scale.edge(x).saturating_sub(scale.near(x))))
        .collect()
}

/// The baseline of each line of text, by its entry: its own on a pixel edge. A line that the
/// rounding would bring onto the line of its block above, though their inks were apart, goes
/// down by the whole pixels that part them again.
pub(super) fn baselines(drawing: &Drawing, scale: &Scale) -> BTreeMap<usize, i32> {
    let mut baselines = BTreeMap::new();
    // By item, where the last line's ink ended: in the figure and on the grid.
    let mut above: BTreeMap<usize, (i32, i32)> = BTreeMap::new();
    for (n, op) in drawing.ops.iter().enumerate() {
        let OpKind::Glyphs { line, origin, .. } = &op.kind else {
            continue;
        };
        if line.ink.x0 >= line.ink.x1 || line.ink.y0 >= line.ink.y1 {
            continue;
        }
        let ink = scaled_line(line, scale).ink;
        let mut y = scale.edge(origin.y);
        if let Some(&(end, snapped_end)) = above.get(&op.item)
            && end < origin.y.saturating_add(line.ink.y0)
        {
            let over = snapped_end.saturating_sub(y.saturating_add(ink.y0));
            if over >= 0 {
                let pixels = over.checked_div(PIXEL).unwrap_or(0).saturating_add(1);
                y = y.saturating_add(pixels.saturating_mul(PIXEL));
            }
        }
        baselines.insert(n, y);
        let ends = (
            origin.y.saturating_add(line.ink.y1),
            y.saturating_add(ink.y1),
        );
        above.insert(op.item, ends);
    }
    baselines
}

pub(super) fn snapped_op(
    n: usize,
    op: &Op,
    plan: &Plan,
    (shifts, baselines): (&BTreeMap<usize, i32>, &BTreeMap<usize, i32>),
    scale: &Scale,
) -> OpKind {
    match &op.kind {
        OpKind::Rect {
            rect,
            radius,
            fill,
            stroke,
            dash,
            ..
        } => OpKind::Rect {
            rect: scale.rect(*rect),
            radius: scale.radius(*radius),
            fill: *fill,
            stroke: stroke.map(|s| Stroke {
                color: s.color,
                width: scale.stroke(s.width),
            }),
            dash: dash.as_ref().map(|b| Broken {
                solid_to: b.solid_to.map(|y| scale.edge(y)),
                ..Broken::new(scale.dash(b.dash))
            }),
            gaps: Vec::new(),
        },
        OpKind::Outline {
            rect,
            shape,
            unit,
            radius,
            fill,
            stroke,
            dash,
        } => OpKind::Outline {
            rect: scale.rect(*rect),
            shape: *shape,
            unit: scale.near(*unit),
            radius: scale.radius(*radius),
            fill: *fill,
            stroke: stroke.map(|s| Stroke {
                color: s.color,
                width: scale.stroke(s.width),
            }),
            dash: dash.as_ref().map(|b| Broken::new(scale.dash(b.dash))),
        },
        OpKind::Route {
            points,
            radius,
            width,
            color,
            dash,
            stem,
            ..
        } => {
            let line = plan.lines.get(&n);
            OpKind::Route {
                points: line.map_or_else(
                    || points.iter().map(|&p| scale.corner(p)).collect(),
                    |l| l.points.clone(),
                ),
                radius: line.map_or_else(|| scale.radius(*radius), |l| l.radius),
                width: line.map_or_else(|| scale.stroke(*width), |l| l.width),
                color: *color,
                // Dashes and gaps are whole pixels, and at least one.
                dash: dash.map(|d| scale.dash(d)),
                // On a pixel edge along the line, and on the line across it.
                stem: stem.map(|stem| Stem {
                    until: line.map_or_else(
                        || scale.corner(stem.until),
                        |l| on_line(points, l, stem.until, scale),
                    ),
                    ..stem
                }),
                gaps: Vec::new(),
            }
        }
        OpKind::Curve {
            pieces,
            width,
            color,
            dash,
        } => {
            let scaled_w = scale.stroke(*width);
            let scaled_half = scaled_w.saturating_add(1) >> 1;
            let scaled_pieces = pieces
                .iter()
                .map(|p| tympan_kernel::CurvePiece {
                    p0: scale.near_point(p.p0),
                    p3: scale.near_point(p.p3),
                    kind: match p.kind {
                        tympan_kernel::CurveKind::Line => tympan_kernel::CurveKind::Line,
                        tympan_kernel::CurveKind::Quad { ctrl } => tympan_kernel::CurveKind::Quad {
                            ctrl: scale.near_point(ctrl),
                        },
                        tympan_kernel::CurveKind::Cubic { c1, c2 } => {
                            tympan_kernel::CurveKind::Cubic {
                                c1: scale.near_point(c1),
                                c2: scale.near_point(c2),
                            }
                        }
                    },
                    half: scaled_half,
                })
                .collect();
            OpKind::Curve {
                pieces: scaled_pieces,
                width: scaled_w,
                color: *color,
                dash: dash.map(|d| scale.dash(d)),
            }
        }
        OpKind::Head {
            kind,
            tip,
            direction,
            size,
            color,
        } => {
            let other = plan.heads.get(&n).and_then(|h| h.other);
            let (tip, size) = other.unwrap_or_else(|| {
                let size = HeadSize {
                    length: scale.stroke(size.length),
                    width: scale.stroke(size.width),
                    stroke: scale.stroke(size.stroke),
                };
                (scale.corner(*tip), size)
            });
            OpKind::Head {
                kind: *kind,
                tip,
                direction: *direction,
                size,
                color: *color,
            }
        }
        OpKind::Polygon { points, fill } => OpKind::Polygon {
            points: plan.heads.get(&n).map_or_else(
                || points.iter().map(|&p| scale.corner(p)).collect(),
                |h| h.points.clone(),
            ),
            fill: *fill,
        },
        OpKind::Glyphs {
            line,
            origin,
            color,
        } => OpKind::Glyphs {
            line: scaled_line(line, scale),
            origin: Point {
                x: scale
                    .near(origin.x)
                    .saturating_add(shifts.get(&op.item).copied().unwrap_or(0)),
                // Every baseline on a pixel edge.
                y: baselines
                    .get(&n)
                    .copied()
                    .unwrap_or_else(|| scale.edge(origin.y)),
            },
            color: *color,
        },
        OpKind::Rule {
            from,
            to,
            width,
            color,
            group,
            dash,
        } => {
            // Across the rule its sides go to pixel edges; along it, its ends do.
            let level = from.y == to.y;
            let across = if level { from.y } else { from.x };
            let (low, high) = snap_span(across, *width, &scale.ratio);
            let (low, high) = (low.saturating_mul(PIXEL), high.saturating_mul(PIXEL));
            let centre = low.saturating_add(high) >> 1;
            let end = |p: Point| {
                if level {
                    Point {
                        x: scale.edge(p.x),
                        y: centre,
                    }
                } else {
                    Point {
                        x: centre,
                        y: scale.edge(p.y),
                    }
                }
            };
            OpKind::Rule {
                from: end(*from),
                to: end(*to),
                width: high.saturating_sub(low),
                color: *color,
                group: *group,
                // Dash ends on whole pixels, as a route's are.
                dash: dash.map(|d| Dash {
                    on: scale.near(d.on),
                    off: scale.near(d.off),
                    grid: PIXEL,
                }),
            }
        }
        // Data is scaled and not moved: a point put on a pixel would show another value.
        OpKind::Line {
            points,
            width,
            color,
            group,
        } => OpKind::Line {
            points: points.iter().map(|&p| scale.near_point(p)).collect(),
            width: scale.near(*width),
            color: *color,
            group: *group,
        },
        // An area is data too. Only its upright sides, and a level foot, which stands on a rule,
        // go where the grid puts them.
        OpKind::Area {
            upper,
            lower,
            fill,
            group,
        } => OpKind::Area {
            upper: scaled_edge(upper, None, scale),
            lower: scaled_edge(lower, level_foot(lower, &plan.rules, scale), scale),
            fill: *fill,
            group: *group,
        },
        OpKind::Dot {
            centre,
            radius,
            color,
            group,
        } => OpKind::Dot {
            centre: scale.near_point(*centre),
            radius: scale.near(*radius),
            color: *color,
            group: *group,
        },
        // A symbol moves as a block: its origin onto the grid, its shapes scaled.
        // Custom parametric box/zone shapes (`round_joins == true`) snap their outer bounding box
        // with `scale.rect` and inset their path coordinates by the snapped half-stroke so their
        // stroke ink stays strictly inside the snapped box at every export width.
        OpKind::Symbol { origin, shapes } => {
            if shapes.iter().any(|s| s.round_joins)
                && let Some(outer) = symbol_ink(op)
            {
                let snapped_outer = scale.rect(outer);
                let new_origin = Point {
                    x: snapped_outer.x0,
                    y: snapped_outer.y0,
                };
                let target_w =
                    i64::from(snapped_outer.x1).saturating_sub(i64::from(snapped_outer.x0));
                let target_h =
                    i64::from(snapped_outer.y1).saturating_sub(i64::from(snapped_outer.y0));
                let orig_w = i64::from(outer.x1).saturating_sub(i64::from(outer.x0));
                let orig_h = i64::from(outer.y1).saturating_sub(i64::from(outer.y0));
                OpKind::Symbol {
                    origin: new_origin,
                    shapes: shapes
                        .iter()
                        .map(|s| {
                            fitted_custom_shape(
                                s,
                                *origin,
                                outer,
                                (orig_w, orig_h),
                                (target_w, target_h),
                                scale,
                            )
                        })
                        .collect(),
                }
            } else {
                OpKind::Symbol {
                    origin: scale.corner(*origin),
                    shapes: shapes.iter().map(|s| scaled_shape(s, scale)).collect(),
                }
            }
        }
    }
}
