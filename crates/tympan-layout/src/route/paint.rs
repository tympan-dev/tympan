//! Scene item emission, route/head/stem drawing and edge label placement.
//!
//! - **Inputs:** box scene output [`Out`], box index map, routed [`Plan`]s and their [`Geometry`].
//! - **Outputs:** kernel [`Edge`] records, route/head/bend [`Op`]s, painted shared stems, placed
//!   edge/end labels and canvas growth / shift amounts.
//! - **Preconditions:** [`super::coords::geometry`] has computed concrete polylines and label
//!   homes for the settled [`Arrangement`].

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::{Edge, Item, Rect, Role};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Dash, Op, OpKind, Stem, bends};
use tympan_model::figure::{EdgeDecl, JoinStyle, RouteStyle, Side};
use tympan_model::geom::Point;
use tympan_model::head::{HeadKind, HeadSize};
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::Rgb8;

use crate::block::{add, half, rect, sub, to_i32, up_whole};
use crate::labels;
use crate::place::{Arrangement, Measured, Sides as Border};
use crate::scene::Out;

use super::coords::segment;
use super::curve;
use super::types::{Geometry, Plan, Shape, Trunk, UNIT, Way};

fn point(p: (i64, i64)) -> Point {
    Point {
        x: to_i32(p.0),
        y: to_i32(p.1),
    }
}

/// Appends the items and drawing of every route, and returns `(edges, edge_plans)` where
/// `edge_plans[e]` is the index in `plans` corresponding to `edges[e]`.
pub(super) fn draw(
    out: &mut Out,
    indexes: &BTreeMap<&Name, usize>,
    plans: &[Plan<'_>],
    geometry: &Geometry,
    stem: Rgb8,
) -> (Vec<Edge>, Vec<usize>) {
    let mut edges = Vec::new();
    let mut edge_plans = Vec::new();
    let mut ported = Vec::new();
    let mut branches = Vec::new();
    for (plan_idx, (plan, points)) in plans.iter().zip(&geometry.points).enumerate() {
        let (Some(points), Some(way)) = (points, plan.way()) else {
            continue;
        };
        let (Some(&from), Some(&to)) = (
            indexes.get(&plan.decl.from.value),
            indexes.get(&plan.decl.to.value),
        ) else {
            continue;
        };
        let pen = plan.pen;
        let effective_width = if plan.decl.quiet && plan.decl.style.is_none() {
            pen.width.min(UNIT)
        } else {
            pen.width
        };
        let number = edges.len();
        let item = |role, r| Item {
            role,
            rect: r,
            slot: r,
            parent: None,
            edge: Some(number),
        };
        let first = out.items.len();
        let size = |kind: HeadKind| HeadSize {
            length: kind.length(to_i32(pen.size.0)),
            width: to_i32(pen.size.1),
            stroke: to_i32(effective_width),
        };
        // The tip of the head at an end and the direction the line arrives in, one unit long.
        let arrival = |side: Side| match side {
            Side::N => (0, 1),
            Side::E => (-1, 0),
            Side::S => (0, -1),
            Side::W => (1, 0),
        };
        let ends = [
            (pen.head, points.last().copied(), arrival(way.enter)),
            (pen.tail, points.first().copied(), arrival(way.leave)),
        ];
        let route_style = plan.decl.route.as_ref().map(|r| r.value);
        let is_whisker = plan
            .decl
            .join
            .as_ref()
            .is_some_and(|j| j.value == JoinStyle::Whisker);
        let use_curve =
            route_style == Some(RouteStyle::Curve) || (is_whisker && route_style.is_none());
        let use_direct = route_style == Some(RouteStyle::Direct);

        if (use_curve || use_direct)
            && let (Some(&p_start), Some(&p_end)) = (points.first(), points.last())
        {
            let width = to_i32(effective_width);
            let p0_tip = point(p_start);
            let p3_tip = point(p_end);
            if use_direct {
                let head_inset = pen.head.map_or(0, |k| i64::from(k.inset(size(k))));
                let tail_inset = pen.tail.map_or(0, |k| i64::from(k.inset(size(k))));
                let head_len = pen.head.map_or(0, |k| i64::from(size(k).length));
                let head_half_w = half(pen.size.1);
                let (pieces, head_tri) = curve::build_direct(
                    p0_tip,
                    p3_tip,
                    width,
                    head_inset,
                    tail_inset,
                    head_len,
                    head_half_w,
                );
                out.ops.push(Op {
                    item: from,
                    parts: false,
                    kind: OpKind::Curve {
                        pieces,
                        width,
                        color: plan.color.line,
                        dash: pen.dash.map(|(on, off)| Dash { on, off, grid: 1 }),
                    },
                });
                if let Some(tri) = head_tri {
                    out.ops.push(Op {
                        item: to,
                        parts: false,
                        kind: OpKind::Polygon {
                            points: tri.to_vec(),
                            fill: plan.color.line,
                        },
                    });
                }
                continue;
            }
            // Smooth certified cubic Bézier (`route = "curve"` / `~>` / `join = "whisker"`).
            let mut p0_draw = p0_tip;
            let mut p3_draw = p3_tip;
            for (end, &(kind, tip, (dx, dy))) in ends.iter().enumerate() {
                let (Some(kind), Some(tip)) = (kind, tip) else {
                    continue;
                };
                let inset = i64::from(kind.inset(size(kind)));
                let stop = point((
                    sub(tip.0, inset.saturating_mul(i64::from(dx))),
                    sub(tip.1, inset.saturating_mul(i64::from(dy))),
                ));
                if end == 0 {
                    p3_draw = stop;
                } else {
                    p0_draw = stop;
                }
            }
            let min_arch = if way.leave == way.enter {
                let excursion = match way.leave {
                    Side::N => points
                        .iter()
                        .map(|p| sub(p_start.1, p.1))
                        .max()
                        .unwrap_or(0),
                    Side::S => points
                        .iter()
                        .map(|p| sub(p.1, p_start.1))
                        .max()
                        .unwrap_or(0),
                    Side::W => points
                        .iter()
                        .map(|p| sub(p_start.0, p.0))
                        .max()
                        .unwrap_or(0),
                    Side::E => points
                        .iter()
                        .map(|p| sub(p.0, p_start.0))
                        .max()
                        .unwrap_or(0),
                };
                excursion.saturating_mul(4) / 3
            } else {
                0
            };
            let pieces = curve::build_cubic(
                p0_draw, p3_draw, way.leave, way.enter, width, is_whisker, min_arch,
            );
            out.ops.push(Op {
                item: from,
                parts: false,
                kind: OpKind::Curve {
                    pieces,
                    width,
                    color: plan.color.line,
                    dash: pen.dash.map(|(on, off)| Dash { on, off, grid: 1 }),
                },
            });
            for (end, &(kind, tip, (dx, dy))) in ends.iter().enumerate() {
                let (Some(kind), Some(tip)) = (kind, tip) else {
                    continue;
                };
                let (length, reach) = (i64::from(size(kind).length), half(pen.size.1));
                let back = (
                    sub(tip.0, length.saturating_mul(i64::from(dx))),
                    sub(tip.1, length.saturating_mul(i64::from(dy))),
                );
                let wing = |p: (i64, i64), sign: i64| {
                    (
                        add(
                            p.0,
                            reach.saturating_mul(sign).saturating_mul(i64::from(dy)),
                        ),
                        add(
                            p.1,
                            reach.saturating_mul(sign).saturating_mul(i64::from(dx)),
                        ),
                    )
                };
                let (one, two) = (wing(back, 1), wing(back, -1));
                out.ops.push(Op {
                    item: if end == 0 { to } else { from },
                    parts: false,
                    kind: if kind == HeadKind::Triangle {
                        OpKind::Polygon {
                            points: vec![point(tip), point(one), point(two)],
                            fill: plan.color.line,
                        }
                    } else {
                        OpKind::Head {
                            kind,
                            tip: point(tip),
                            direction: (dx, dy),
                            size: size(kind),
                            color: plan.color.line,
                        }
                    },
                });
            }
            continue;
        }

        let legs = points.len().saturating_sub(1);
        for (i, pair) in points.windows(2).enumerate() {
            let [a, b] = pair else { continue };
            let turns = (i > 0, i.saturating_add(1) < legs);
            let strip = segment(*a, *b, effective_width, turns);
            out.push(item(Role::Segment, strip), ItemRef::Edge(plan.number));
        }
        // The line stops short of each head; its segment runs on to the border.
        let mut drawn: Vec<Point> = points.iter().map(|&p| point(p)).collect();
        for (end, &(kind, tip, (dx, dy))) in ends.iter().enumerate() {
            let (Some(kind), Some(tip)) = (kind, tip) else {
                continue;
            };
            let inset = i64::from(kind.inset(size(kind)));
            let stop = (
                sub(tip.0, inset.saturating_mul(i64::from(dx))),
                sub(tip.1, inset.saturating_mul(i64::from(dy))),
            );
            let slot = if end == 0 {
                drawn.last_mut()
            } else {
                drawn.first_mut()
            };
            if let Some(slot) = slot {
                *slot = point(stop);
            }
        }
        let radius = to_i32(pen.radius);
        let width = to_i32(effective_width);
        for bend in bends(&drawn, radius, width).into_iter().flatten() {
            out.push(item(Role::Mark, bend.ink), ItemRef::Edge(plan.number));
        }
        if let Some(trunk) = &plan.trunk {
            branches.push(Branch {
                trunk,
                ends: [&plan.decl.from.value, &plan.decl.to.value],
                op: out.ops.len(),
                color: plan.color.line,
                radius: pen.radius,
                points: drawn.clone(),
            });
        }
        out.ops.push(Op {
            item: first,
            parts: false,
            kind: OpKind::Route {
                points: drawn,
                radius,
                width,
                color: plan.color.line,
                dash: pen.dash.map(|(on, off)| Dash { on, off, grid: 1 }),
                stem: None,
                gaps: Vec::new(),
            },
        });
        for &(kind, tip, (dx, dy)) in &ends {
            let (Some(kind), Some(tip)) = (kind, tip) else {
                continue;
            };
            // The mark is the head's box, whatever the head.
            let (length, reach) = (i64::from(size(kind).length), half(pen.size.1));
            let back = (
                sub(tip.0, length.saturating_mul(i64::from(dx))),
                sub(tip.1, length.saturating_mul(i64::from(dy))),
            );
            let wing = |p: (i64, i64), sign: i64| {
                (
                    add(
                        p.0,
                        reach.saturating_mul(sign).saturating_mul(i64::from(dy)),
                    ),
                    add(
                        p.1,
                        reach.saturating_mul(sign).saturating_mul(i64::from(dx)),
                    ),
                )
            };
            let (one, two) = (wing(back, 1), wing(back, -1));
            let bounds = rect(
                tip.0.min(one.0).min(two.0),
                tip.1.min(one.1).min(two.1),
                tip.0.max(one.0).max(two.0),
                tip.1.max(one.1).max(two.1),
            );
            let mark = out.push(item(Role::Mark, bounds), ItemRef::EdgeMark(plan.number));
            out.ops.push(Op {
                item: mark,
                parts: false,
                kind: if kind == HeadKind::Triangle {
                    OpKind::Polygon {
                        points: vec![point(tip), point(one), point(two)],
                        fill: plan.color.line,
                    }
                } else {
                    OpKind::Head {
                        kind,
                        tip: point(tip),
                        direction: (dx, dy),
                        size: size(kind),
                        color: plan.color.line,
                    }
                },
            });
        }
        if let Some(trunk) = &plan.trunk {
            ported.push(Ported {
                edge: edges.len(),
                trunk,
                ends: [&plan.decl.from.value, &plan.decl.to.value],
                ports: [points.first().copied(), points.last().copied()],
            });
        }
        edges.push(Edge {
            from,
            to,
            first,
            count: legs,
            trunk: None,
        });
        edge_plans.push(plan_idx);
    }
    for (edge, trunk) in one_line(&ported) {
        if let Some(edge) = edges.get_mut(edge) {
            edge.trunk = Some(trunk);
        }
    }
    paint_stems(&mut out.ops, &branches, stem);
    (edges, edge_plans)
}

/// Where an edge of a trunk begins and ends.
struct Ported<'a> {
    edge: usize,
    trunk: &'a Trunk,
    /// The boxes it leaves and enters.
    ends: [&'a Name; 2],
    ports: [Option<(i64, i64)>; 2],
}

/// The trunk each edge is checked as part of. The lines of a trunk that do leave by one port, or
/// arrive by one, are one line, directly or through others; lines that only carry the same name
/// are not, and are judged like any two.
fn one_line(ported: &[Ported<'_>]) -> Vec<(usize, u32)> {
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
struct Branch<'a> {
    trunk: &'a Trunk,
    /// The boxes it leaves and enters.
    ends: [&'a Name; 2],
    /// Its entry in the drawing; its heads follow it.
    op: usize,
    color: Rgb8,
    radius: i64,
    points: Vec<Point>,
}

/// Where lines of one trunk in different colours run together, the shared stretch is painted in
/// `color`, up to where they part, and so is a head on it. Lines of one colour keep theirs.
fn paint_stems(ops: &mut [Op], branches: &[Branch<'_>], color: Rgb8) {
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

/// The items that are containers holding an end of `edge`: those its label may stand in, as its
/// line may run through them. Any other box is in its way.
fn containers(measured: &Measured<'_>, out: &Out, edge: &EdgeDecl) -> BTreeSet<usize> {
    let holders: BTreeSet<&Name> = [&edge.from.value, &edge.to.value]
        .into_iter()
        .flat_map(|end| {
            std::iter::successors(measured.figure.parent_of(end), |name| {
                measured.figure.parent_of(name)
            })
        })
        .collect();
    (0..out.items.len())
        .filter(|&i| {
            // A container's symbol goes by its name too, and holds nothing.
            out.items.get(i).is_some_and(|item| item.role == Role::Box)
                && matches!(out.what(i), Some(ItemRef::Box(name)) if holders.contains(name))
        })
        .collect()
}

/// What the labels of a plan's line keep out of. Where keeping out of the padding leaves a
/// figure the checker refuses, and for a label the author offsets from its place, they are
/// placed as if there were none.
fn border_of(arrangement: &Arrangement, plan: &Plan<'_>) -> Border {
    if plan.tight || plan.decl.label_offset.is_some() {
        Border::default()
    } else {
        arrangement.border
    }
}

/// The labels wanted next to the ends of a plan's route.
fn ends_of<'a>(
    measured: &'a Measured<'_>,
    arrangement: &Arrangement,
    plan: &Plan<'_>,
    (edge, points): (Option<usize>, &'a [(i64, i64)]),
) -> Vec<labels::Wanted<'a>> {
    let pen = plan.pen;
    [false, true]
        .into_iter()
        .filter_map(|to| {
            let text = measured.ends.get(&(plan.number, to))?;
            Some(labels::Wanted {
                text,
                color: plan.color.text,
                edge,
                number: plan.number,
                points,
                leg: 0,
                home: None,
                forced: None,
                end: Some(to),
                stroke: pen.width,
                gap: pen.label_gap,
                margin: pen.label_margin,
                head: pen.head_length,
                tail: pen.tail_length,
                border: border_of(arrangement, plan),
                side: None,
                outer_sides: None,
            })
        })
        .collect()
}

/// Which side of `leg` lies on the outside of a paired reciprocal's parallel tracks: true for
/// above a level leg or right of an upright one, false for below or left.
fn reciprocal_outer_side(
    plans: &[Plan<'_>],
    geometry: &Geometry,
    p: usize,
    leg: usize,
) -> Option<bool> {
    let rec = plans.get(p)?.reciprocal?;
    let mine = geometry.points.get(p)?.as_ref()?;
    let other = geometry.points.get(rec.partner)?.as_ref()?;
    let &[a, b] = mine.windows(2).nth(leg)? else {
        return None;
    };
    let level = a.1 == b.1;
    let best = other
        .windows(2)
        .filter_map(|w| match w {
            [pa, pb] if (pa.1 == pb.1) == level => {
                let delta = if level {
                    sub(a.1, pa.1)
                } else {
                    sub(a.0, pa.0)
                };
                (delta != 0).then_some((delta.saturating_abs(), delta))
            }
            _ => None,
        })
        .min_by_key(|&(dist, _)| dist);
    let (_, delta) = best?;
    if level {
        // Smaller y is upper track -> outer side is above (true); lower track -> below (false).
        Some(delta < 0)
    } else {
        // Larger x is right track -> outer side is right (true); left track -> left (false).
        Some(delta > 0)
    }
}

/// Per-leg `first_side` values pointing outward from a self-loop's arc.
fn loop_outer_sides(way: Way, points: &[(i64, i64)]) -> Option<[bool; 4]> {
    if way.shape != Shape::Loop {
        return None;
    }
    if way.leave != way.enter {
        let top = way.leave == Side::N;
        let right = way.enter == Side::E;
        return Some([!right, top, right, !top]);
    }
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return None;
    };
    match way.leave {
        Side::N | Side::S => {
            let crown = way.leave == Side::N;
            let first_left = first.0 <= last.0;
            Some([!first_left, crown, first_left, crown])
        }
        Side::E | Side::W => {
            let crown = way.leave == Side::E;
            let first_above = first.1 <= last.1;
            Some([first_above, crown, !first_above, crown])
        }
    }
}

/// The canvas grown to keep the margin and padding right of and below the lines: a line round
/// the outside has them as a box does. A line through waypoints is given the margin alone, and a
/// waypoint outside the canvas does not grow it: it is more likely a slip than a wish, and the
/// checker reports it.
fn around_lines(
    arrangement: &Arrangement,
    margin: crate::place::Sides,
    plans: &[Plan<'_>],
    geometry: &Geometry,
) -> Rect {
    let canvas = arrangement.canvas;
    let (right, bottom) = (i64::from(canvas.x1), i64::from(canvas.y1));
    let mut grown = canvas;
    for (plan, points) in plans.iter().zip(&geometry.points) {
        let authored = plan.decl.via.is_some();
        let keep = if authored { margin } else { arrangement.border };
        for &(x, y) in points.iter().flatten() {
            if x < right || !authored {
                grown.x1 = grown.x1.max(to_i32(up_whole(add(x, keep.right))));
            }
            if y < bottom || !authored {
                grown.y1 = grown.y1.max(to_i32(up_whole(add(y, keep.bottom))));
            }
        }
    }
    grown
}

/// How far right and down the figure is moved, its title aside, so that no line and no label of
/// an edge stands in the margin or padding on the left or at the top. Nothing is moved where an
/// edge has waypoints, which are places on the canvas.
pub(super) fn short_of_room(
    out: &Out,
    border: Border,
    plans: &[Plan<'_>],
    geometry: &Geometry,
) -> (i32, i32) {
    if plans.iter().any(|p| p.decl.via.is_some()) {
        return (0, 0);
    }
    let points = || geometry.points.iter().flatten().flatten();
    let labels = || {
        out.items
            .iter()
            .filter(|item| item.role == Role::Label && item.edge.is_some())
    };
    let reach = |line: Option<i64>, label: Option<i64>| {
        to_i32(up_whole(
            line.into_iter().chain(label).max().unwrap_or(0).max(0),
        ))
    };
    (
        reach(
            points().map(|&(x, _)| sub(border.left, x)).max(),
            labels()
                .map(|l| sub(border.left, i64::from(l.slot.x0)))
                .max(),
        ),
        reach(
            points().map(|&(_, y)| sub(border.top, y)).max(),
            labels()
                .map(|l| sub(border.top, i64::from(l.slot.y0)))
                .max(),
        ),
    )
}

/// Puts every edge's label beside its route, in the order of the edges.
pub(super) fn label(
    measured: &Measured<'_>,
    arrangement: &mut Arrangement,
    out: &mut Out,
    plans: &[Plan<'_>],
    geometry: &Geometry,
    routed: &[usize],
    edge_plans: &[usize],
) -> Result<(), Vec<Diagnostic>> {
    let mut found = Vec::new();
    let margin = crate::place::Sides::new(measured.kit.spacing.margin, 0);
    let mut canvas = around_lines(arrangement, margin, plans, geometry);
    let mut nudged = Vec::new();
    type LabelSideChoice = (Option<bool>, Option<[bool; 4]>, bool);
    let mut sides: BTreeMap<usize, LabelSideChoice> = BTreeMap::new();
    for &p in routed {
        let edge = edge_plans.iter().position(|&ep| ep == p);
        let Some(plan) = plans.get(p) else { continue };
        let (Some(text), Some(Some(points)), Some(&(leg, home))) = (
            measured.labels.get(&plan.number),
            geometry.points.get(p),
            geometry.homes.get(&p),
        ) else {
            continue;
        };
        let count = points.len().saturating_sub(1);
        let forced = plan
            .decl
            .label_at
            .as_ref()
            .map(|at| (at, at.value.get().saturating_sub(1)));
        if let Some((at, leg)) = forced
            && leg >= count
        {
            let mut diagnostic = Diagnostic::new(
                Code::S013,
                format!(
                    "{} is {}, and the route has {count} leg{}, counted from 1 at 'from'.",
                    at.path,
                    at.value.get(),
                    if count == 1 { "" } else { "s" }
                ),
            );
            let item = ItemRef::EdgeLabel(plan.number);
            diagnostic
                .subjects
                .push(measured.figure.subject(Some(&item), &at.path, at.span));
            found.push(diagnostic);
            continue;
        }
        let pen = plan.pen;
        // For certified curved/direct edges (`edge.is_none()`), place the label beside the actual
        // curve midpoint so diagonal/curved strokes never slice through the label text (#428).
        if edge.is_none()
            && let (Some(&p_start), Some(&p_end)) = (points.first(), points.last())
        {
            let mid_x = half(add(p_start.0, p_end.0));
            let mid_y = half(add(p_start.1, p_end.1));
            let lw = text.width;
            let lh = text.height();
            let gap = pen.label_gap.max(6 * UNIT);
            let curve_pieces: Vec<tympan_kernel::CurvePiece> = out
                .ops
                .iter()
                .filter_map(|op| match &op.kind {
                    OpKind::Curve { pieces, .. } => Some(pieces.as_slice()),
                    _ => None,
                })
                .flatten()
                .copied()
                .collect();
            let candidates = [
                (sub(mid_x, half(lw)), sub(sub(mid_y, gap), lh)),
                (sub(mid_x, add(lw, gap)), sub(sub(mid_y, gap), lh)),
                (add(mid_x, gap), sub(sub(mid_y, gap), lh)),
                (sub(mid_x, half(lw)), add(mid_y, gap)),
                (sub(mid_x, add(lw, gap)), add(mid_y, gap)),
                (add(mid_x, gap), add(mid_y, gap)),
                (sub(sub(mid_x, gap), lw), sub(mid_y, half(lh))),
                (add(mid_x, gap), sub(mid_y, half(lh))),
            ];
            let chosen = candidates
                .into_iter()
                .find(|&(lx, ly)| {
                    let cand = rect(lx, ly, add(lx, lw), add(ly, lh));
                    let hits_curve = curve_pieces
                        .iter()
                        .any(|pc| tympan_kernel::curve::curve_meets_rect(*pc, cand));
                    let hits_item = out.items.iter().any(|it| {
                        matches!(it.role, Role::Box | Role::Label)
                            && tympan_kernel::geom::gap_x(cand, it.rect) < 2 * 1024
                            && tympan_kernel::geom::gap_y(cand, it.rect) < 2 * 1024
                    });
                    !hits_curve && !hits_item
                })
                .unwrap_or((sub(mid_x, half(lw)), sub(sub(mid_y, gap), lh)));
            labels::place_at(out, text, chosen.0, chosen.1, plan.number, plan.color.text);
            continue;
        }
        let recip_side = reciprocal_outer_side(plans, geometry, p, forced.map_or(leg, |(_, l)| l));
        let wanted = labels::Wanted {
            text,
            color: plan.color.text,
            edge,
            number: plan.number,
            points,
            leg,
            home,
            forced: forced.map(|(_, leg)| leg),
            stroke: pen.width,
            gap: pen.label_gap,
            margin: pen.label_margin,
            head: pen.head_length,
            tail: pen.tail_length,
            end: None,
            border: border_of(arrangement, plan),
            side: recip_side,
            outer_sides: None,
        };
        let containers = containers(measured, out, plan.decl);
        let ends = ends_of(measured, arrangement, plan, (edge, points));
        let mut wanted = wanted;
        let outer_arc = plan
            .way()
            .and_then(|w| loop_outer_sides(w, points))
            .filter(|_| !ends.is_empty() && !plan.tight);
        if let Some(arc) = outer_arc
            && labels::fits_outer_arc(
                out,
                &|i| containers.contains(&i),
                canvas,
                &wanted,
                &ends,
                arc,
            )
        {
            wanted.outer_sides = Some(arc);
            sides.insert(plan.number, (None, Some(arc), false));
        } else if !ends.is_empty() && !plan.tight {
            let within = |i| containers.contains(&i);
            let (side, ends_first) = labels::together(out, &within, canvas, &wanted, &ends);
            let side = recip_side.or(side);
            sides.insert(plan.number, (side, None, ends_first));
            wanted.side = side;
            if ends_first {
                for end in &ends {
                    let end = labels::Wanted { side, ..*end };
                    labels::place(out, &within, &mut canvas, &end);
                }
            }
        }
        let index = out.items.len();
        labels::place(out, &|i| containers.contains(&i), &mut canvas, &wanted);
        if let Some(offset) = &plan.decl.label_offset
            && out.items.len() > index
        {
            let by = (i64::from(offset.value.x), i64::from(offset.value.y));
            nudged.push(((index, pen.label_margin), by, containers));
        }
    }
    // The labels of the ends go in once every edge's own label has its place, but for those of
    // a line whose ends had to go first.
    for &p in routed {
        let edge = edge_plans.iter().position(|&ep| ep == p);
        let (Some(plan), Some(Some(points))) = (plans.get(p), geometry.points.get(p)) else {
            continue;
        };
        let chosen = sides.get(&plan.number).copied();
        for wanted in ends_of(measured, arrangement, plan, (edge, points)) {
            let wanted = match chosen {
                Some((_, _, true)) => continue,
                Some((side, outer_sides, false)) => labels::Wanted {
                    side,
                    outer_sides,
                    ..wanted
                },
                None => wanted,
            };
            let containers = containers(measured, out, plan.decl);
            labels::place(out, &|i| containers.contains(&i), &mut canvas, &wanted);
        }
    }
    for (label, by, containers) in nudged {
        labels::nudge(out, &|i| containers.contains(&i), &mut canvas, label, by);
    }
    arrangement.canvas = canvas;
    if found.is_empty() { Ok(()) } else { Err(found) }
}
