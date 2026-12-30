//! One route as it is drawn: straight from end to end, as a curve, or along its corners.

use tympan_kernel::{CurvePiece, Item, Role};
use tympan_model::drawing::{Dash, Op, OpKind, bends};
use tympan_model::figure::{JoinStyle, RouteStyle, Side};
use tympan_model::geom::Point;
use tympan_model::head::{HeadKind, HeadSize};
use tympan_model::id::ItemRef;

use crate::block::{half, rect, sub, to_i32};
use crate::route::coords::segment;
use crate::route::curve;
use crate::route::types::{Plan, UNIT, Way};
use crate::scene::Out;

use super::heads::{End, arrival, back, head_op, wings};
use super::point;

/// One route while it is drawn.
pub(super) struct Line<'a, 'p> {
    pub(super) plan: &'a Plan<'p>,
    pub(super) way: Way,
    pub(super) points: &'a [(i64, i64)],
    /// The items of the boxes it leaves and enters.
    pub(super) from: usize,
    pub(super) to: usize,
}

/// What a route along its corners has put in the drawing.
pub(super) struct Drawn {
    /// Its first item.
    pub(super) first: usize,
    /// Its entry in the drawing, and the points that draws through.
    pub(super) op: usize,
    pub(super) points: Vec<Point>,
}

impl Line<'_, '_> {
    /// The stroke: a quiet line without a style of its own is no wider than a unit.
    fn width(&self) -> i64 {
        let decl = self.plan.decl;
        if decl.look.quiet && decl.look.style.is_none() {
            self.plan.pen.width.min(UNIT)
        } else {
            self.plan.pen.width
        }
    }

    fn size(&self, kind: HeadKind) -> HeadSize {
        let pen = self.plan.pen;
        HeadSize {
            length: kind.length(to_i32(pen.size.0)),
            width: to_i32(pen.size.1),
            stroke: to_i32(self.width()),
        }
    }

    /// The end at `to`, then the end at `from`.
    fn ends(&self) -> [End; 2] {
        let pen = self.plan.pen;
        [
            End {
                head: pen.head,
                tip: self.points.last().copied(),
                direction: arrival(self.way.enter),
            },
            End {
                head: pen.tail,
                tip: self.points.first().copied(),
                direction: arrival(self.way.leave),
            },
        ]
    }

    fn dash(&self) -> Option<Dash> {
        self.plan
            .pen
            .dash
            .map(|(on, off)| Dash { on, off, grid: 1 })
    }

    fn curve_op(&self, pieces: Vec<CurvePiece>) -> Op {
        Op {
            item: self.from,
            parts: false,
            kind: OpKind::Curve {
                pieces,
                width: to_i32(self.width()),
                color: self.plan.color.line,
                dash: self.dash(),
            },
        }
    }

    /// Draws a line that does not follow its corners, straight or curved; false where this one
    /// does follow them. Neither is an item of the checked scene.
    pub(super) fn draw_free(&self, out: &mut Out) -> bool {
        let decl = self.plan.decl;
        let route_style = decl.routing.style.as_ref().map(|r| r.value);
        let is_whisker = decl
            .routing
            .join
            .as_ref()
            .is_some_and(|j| j.value == JoinStyle::Whisker);
        let use_curve =
            route_style == Some(RouteStyle::Curve) || (is_whisker && route_style.is_none());
        let use_direct = route_style == Some(RouteStyle::Direct);
        if !(use_curve || use_direct) {
            return false;
        }
        let (Some(&p_start), Some(&p_end)) = (self.points.first(), self.points.last()) else {
            return false;
        };
        if use_direct {
            self.direct(out, p_start, p_end);
        } else {
            self.curve(out, p_start, p_end, is_whisker);
        }
        true
    }

    fn direct(&self, out: &mut Out, p_start: (i64, i64), p_end: (i64, i64)) {
        let pen = self.plan.pen;
        let inset = |k: HeadKind| i64::from(k.inset(self.size(k)));
        let head_len = pen.head.map_or(0, |k| i64::from(self.size(k).length));
        let (pieces, head_tri) = curve::build_direct(
            point(p_start),
            point(p_end),
            to_i32(self.width()),
            pen.head.map_or(0, inset),
            pen.tail.map_or(0, inset),
            head_len,
            half(pen.size.1),
        );
        out.ops.push(self.curve_op(pieces));
        if let Some(tri) = head_tri {
            out.ops.push(Op {
                item: self.to,
                parts: false,
                kind: OpKind::Polygon {
                    points: tri.to_vec(),
                    fill: self.plan.color.line,
                },
            });
        }
    }

    /// Smooth certified cubic Bézier (`route = "curve"` / `~>` / `join = "whisker"`).
    fn curve(&self, out: &mut Out, p_start: (i64, i64), p_end: (i64, i64), is_whisker: bool) {
        let ends = self.ends();
        let mut p0_draw = point(p_start);
        let mut p3_draw = point(p_end);
        for (end, at) in ends.iter().enumerate() {
            let (Some(kind), Some(tip)) = (at.head, at.tip) else {
                continue;
            };
            let inset = i64::from(kind.inset(self.size(kind)));
            let stop = point(back(tip, inset, at.direction));
            if end == 0 {
                p3_draw = stop;
            } else {
                p0_draw = stop;
            }
        }
        let min_arch = if self.way.leave == self.way.enter {
            excursion(self.way.leave, self.points, p_start).saturating_mul(4) / 3
        } else {
            0
        };
        let obstacles =
            crate::route::curve_label::foreign_obstacles(&out.items, self.from, self.to);
        let pieces = curve::build_cubic_clear(
            p0_draw,
            p3_draw,
            self.way.leave,
            self.way.enter,
            to_i32(self.width()),
            is_whisker,
            min_arch,
            &obstacles,
        );
        out.ops.push(self.curve_op(pieces));
        for (end, at) in ends.iter().enumerate() {
            let (Some(kind), Some(tip)) = (at.head, at.tip) else {
                continue;
            };
            let size = self.size(kind);
            let reach = half(self.plan.pen.size.1);
            let (one, two) = wings(tip, (i64::from(size.length), reach), at.direction);
            out.ops.push(Op {
                item: if end == 0 { self.to } else { self.from },
                parts: false,
                kind: head_op(
                    kind,
                    (tip, one, two),
                    at.direction,
                    size,
                    self.plan.color.line,
                ),
            });
        }
    }

    /// Draws a line along its corners as edge `number` of the checked scene: its segments, its
    /// bends, its stroke and its heads.
    pub(super) fn draw_routed(&self, out: &mut Out, number: usize) -> Drawn {
        let item = |role, r| Item {
            role,
            rect: r,
            slot: r,
            parent: None,
            edge: Some(number),
        };
        let first = out.items.len();
        let width = self.width();
        let plan = self.plan;
        let pen = plan.pen;
        let legs = self.points.len().saturating_sub(1);
        for (i, pair) in self.points.windows(2).enumerate() {
            let [a, b] = pair else { continue };
            let turns = (i > 0, i.saturating_add(1) < legs);
            let strip = segment(*a, *b, width, turns);
            out.push(item(Role::Segment, strip), ItemRef::Edge(plan.number));
        }
        let drawn = self.stopped_short();
        let radius = to_i32(pen.radius);
        for bend in bends(&drawn, radius, to_i32(width)).into_iter().flatten() {
            out.push(item(Role::Mark, bend.ink), ItemRef::Edge(plan.number));
        }
        let op = out.ops.len();
        out.ops.push(Op {
            item: first,
            parts: false,
            kind: OpKind::Route {
                points: drawn.clone(),
                radius,
                width: to_i32(width),
                color: plan.color.line,
                dash: self.dash(),
                stem: None,
                gaps: Vec::new(),
            },
        });
        for at in self.ends() {
            let (Some(kind), Some(tip)) = (at.head, at.tip) else {
                continue;
            };
            // The mark is the head's box, whatever the head.
            let size = self.size(kind);
            let reach = half(pen.size.1);
            let (one, two) = wings(tip, (i64::from(size.length), reach), at.direction);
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
                kind: head_op(kind, (tip, one, two), at.direction, size, plan.color.line),
            });
        }
        Drawn {
            first,
            op,
            points: drawn,
        }
    }

    /// The line stops short of each head; its segment runs on to the border.
    fn stopped_short(&self) -> Vec<Point> {
        let mut drawn: Vec<Point> = self.points.iter().map(|&p| point(p)).collect();
        for (end, at) in self.ends().iter().enumerate() {
            let (Some(kind), Some(tip)) = (at.head, at.tip) else {
                continue;
            };
            let inset = i64::from(kind.inset(self.size(kind)));
            let stop = back(tip, inset, at.direction);
            let slot = if end == 0 {
                drawn.last_mut()
            } else {
                drawn.first_mut()
            };
            if let Some(slot) = slot {
                *slot = point(stop);
            }
        }
        drawn
    }
}

/// How far a route goes out beyond its start on the side it leaves.
fn excursion(side: Side, points: &[(i64, i64)], start: (i64, i64)) -> i64 {
    let out = |p: &(i64, i64)| match side {
        Side::N => sub(start.1, p.1),
        Side::S => sub(p.1, start.1),
        Side::W => sub(start.0, p.0),
        Side::E => sub(p.0, start.0),
    };
    points.iter().map(out).max().unwrap_or(0)
}
