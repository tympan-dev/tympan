//! One route as it is drawn: straight from end to end, as a curve, or along its corners.

use tympan_kernel::{CurveKind, CurvePiece, Head, Item, Rect, Role};
use tympan_model::drawing::{Dash, Op, OpKind, bends};
use tympan_model::figure::{JoinStyle, RouteStyle, Side};
use tympan_model::geom::Point;
use tympan_model::head::{HeadKind, HeadSize};
use tympan_model::id::ItemRef;

use crate::block::{half, rect, sub, to_i32};
use crate::route::coords::segment;
use crate::route::curve;
use crate::route::types::{Plan, UNIT, Way};
use crate::scene::{Inked, Out};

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

/// A line that does not follow its corners.
#[derive(Clone, Copy)]
enum Free {
    Direct,
    Curve { whisker: bool },
}

/// The box round a head: its tip and its two wings.
fn head_box(corners: [(i64, i64); 3]) -> Rect {
    let [tip, one, two] = corners;
    rect(
        tip.0.min(one.0).min(two.0),
        tip.1.min(one.1).min(two.1),
        tip.0.max(one.0).max(two.0),
        tip.1.max(one.1).max(two.1),
    )
}

/// What a route along its corners has put in the drawing.
pub(super) struct Drawn {
    /// Its first item.
    pub(super) first: usize,
    /// Its entry in the drawing, and the points that draws through.
    pub(super) op: usize,
    pub(super) points: Vec<Point>,
}

fn dash(plan: &Plan) -> Option<Dash> {
    plan.pen.dash.map(|(on, off)| Dash { on, off, grid: 1 })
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

    /// How the line is drawn: `None` along its corners, else straight or curved.
    fn free(&self) -> Option<Free> {
        let routing = &self.plan.decl.routing;
        let whisker = routing
            .join
            .as_ref()
            .is_some_and(|j| j.value == JoinStyle::Whisker);
        match routing.style.as_ref().map(|r| r.value) {
            Some(RouteStyle::Direct) => Some(Free::Direct),
            Some(RouteStyle::Curve) => Some(Free::Curve { whisker }),
            None if whisker => Some(Free::Curve { whisker }),
            Some(_) | None => None,
        }
    }

    /// Draws the line. One along its corners is edge `number` of the checked scene, and is
    /// returned; another is a curve of it.
    pub(super) fn draw(&self, out: &mut Out, number: usize) -> Option<Drawn> {
        let ends = (self.points.first().copied(), self.points.last().copied());
        let (Some(free), (Some(start), Some(end))) = (self.free(), ends) else {
            return Some(self.draw_routed(out, number));
        };
        let start = out.contact(self.from, self.way.leave, point(start));
        let end = out.contact(self.to, self.way.enter, point(end));
        match free {
            Free::Direct => self.direct(out, start, end),
            Free::Curve { whisker } => self.curve(out, start, end, whisker),
        }
        None
    }

    /// Paints a curve and its heads and states them as one item: the head at `to` first.
    fn state(&self, out: &mut Out, line: Inked, heads: Vec<OpKind>) {
        let pieces = line.pieces.clone();
        let Some(item) = out.push_curve(line, ItemRef::Edge(self.plan.number)) else {
            return;
        };
        let stroke = OpKind::Curve {
            pieces,
            width: to_i32(self.width()),
            color: self.plan.color.line,
            dash: dash(self.plan),
        };
        for kind in std::iter::once(stroke).chain(heads) {
            out.ops.push(Op {
                item,
                parts: false,
                kind,
            });
        }
    }

    /// The head of an end whose tip is at `tip`: what the checker is told, and what draws it.
    fn head(&self, kind: HeadKind, tip: (i64, i64), direction: (i32, i32)) -> (Head, OpKind) {
        let size = self.size(kind);
        let reach = half(self.plan.pen.size.1);
        let (one, two) = wings(tip, (i64::from(size.length), reach), direction);
        let ink = head_box([tip, one, two]);
        let head = Head {
            tip: point(tip),
            ink,
        };
        let op = head_op(kind, (tip, one, two), direction, size, self.plan.color.line);
        (head, op)
    }

    fn direct(&self, out: &mut Out, start: Point, end: Point) {
        let pen = self.plan.pen;
        let inset = |k: HeadKind| i64::from(k.inset(self.size(k)));
        let head_len = pen.head.map_or(0, |k| i64::from(self.size(k).length));
        let (pieces, triangle) = curve::build_direct(
            start,
            end,
            to_i32(self.width()),
            pen.head.map_or(0, inset),
            0,
            head_len,
            half(pen.size.1),
        );
        let corner = |p: Point| (i64::from(p.x), i64::from(p.y));
        let head = triangle.map(|[tip, one, two]| Head {
            tip,
            ink: head_box([corner(tip), corner(one), corner(two)]),
        });
        let ops = triangle.map(|corners| OpKind::Polygon {
            points: corners.to_vec(),
            fill: self.plan.color.line,
        });
        let line = Inked {
            from: self.from,
            to: self.to,
            pieces,
            head,
            tail: None,
        };
        self.state(out, line, ops.into_iter().collect());
    }

    /// Smooth certified cubic Bézier (`route = "curve"` / `~>` / `join = "whisker"`).
    fn curve(&self, out: &mut Out, start: Point, end: Point, whisker: bool) {
        let corner = |p: Point| (i64::from(p.x), i64::from(p.y));
        let [at_end, at_start] = self.ends();
        let stop = |at: &End, tip: Point| {
            at.head.map_or(tip, |kind| {
                let inset = i64::from(kind.inset(self.size(kind)));
                point(back(corner(tip), inset, at.direction))
            })
        };
        let min_arch = if self.way.leave == self.way.enter {
            excursion(self.way.leave, self.points, corner(start)).saturating_mul(4) / 3
        } else {
            0
        };
        let obstacles =
            crate::route::curve_label::foreign_obstacles(&out.items, self.from, self.to);
        let pieces = curve::build_cubic_clear(
            stop(&at_start, start),
            stop(&at_end, end),
            self.way.leave,
            self.way.enter,
            to_i32(self.width()),
            whisker,
            min_arch,
            &obstacles,
        );
        let head = at_end
            .head
            .map(|kind| self.head(kind, corner(end), at_end.direction));
        let tail = at_start
            .head
            .map(|kind| self.head(kind, corner(start), at_start.direction));
        let line = Inked {
            from: self.from,
            to: self.to,
            pieces,
            head: head.as_ref().map(|(h, _)| *h),
            tail: tail.as_ref().map(|(h, _)| *h),
        };
        let ops = [head, tail].into_iter().flatten().map(|(_, op)| op);
        self.state(out, line, ops.collect());
    }

    /// Takes a route on from the rectangle of a shaped box to its outline, with the head of
    /// that end. `segment` is the item of the leg it goes on from. Nothing where the outline is on
    /// the rectangle, or the box has none.
    fn carry_on(
        &self,
        out: &mut Out,
        (at_to, segment): (bool, usize),
        at: &End,
    ) -> Option<(Inked, Option<OpKind>)> {
        let (owner, side) = if at_to {
            (self.to, self.way.enter)
        } else {
            (self.from, self.way.leave)
        };
        let border = at.tip?;
        let contact = out.contact(owner, side, point(border));
        if contact == point(border) {
            return None;
        }
        let tip = (i64::from(contact.x), i64::from(contact.y));
        let inset = at
            .head
            .map_or(0, |kind| i64::from(kind.inset(self.size(kind))));
        let stop = point(back(tip, inset, at.direction));
        // Under a head longer than the way to the outline, the piece starts on the leg.
        let short = sub(tip.0, border.0)
            .abs()
            .saturating_add(sub(tip.1, border.1).abs())
            .saturating_sub(inset);
        let start = if short >= UNIT {
            point(border)
        } else {
            point(back(tip, inset.saturating_add(UNIT), at.direction))
        };
        let piece = |p0, p3| CurvePiece {
            p0,
            p3,
            kind: CurveKind::Line,
            half: to_i32(half(self.width().saturating_add(1))),
        };
        let head = at.head.map(|kind| self.head(kind, tip, at.direction));
        let stated = head.as_ref().map(|(h, _)| *h);
        let line = if at_to {
            Inked {
                from: segment,
                to: owner,
                pieces: vec![piece(start, stop)],
                head: stated,
                tail: None,
            }
        } else {
            Inked {
                from: owner,
                to: segment,
                pieces: vec![piece(stop, start)],
                head: None,
                tail: stated,
            }
        };
        Some((line, head.map(|(_, op)| op)))
    }

    /// Draws a line along its corners as edge `number` of the checked scene: its segments, its
    /// bends, its stroke and its heads.
    fn draw_routed(&self, out: &mut Out, number: usize) -> Drawn {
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
        let [to, from] = self.ends();
        let last = first.saturating_add(legs).saturating_sub(1);
        let op = out.ops.len();
        let beyond = [
            self.carry_on(out, (true, last), &to),
            self.carry_on(out, (false, first), &from),
        ];
        let carried = beyond.each_ref().map(Option::is_some);
        let drawn = self.stopped_short(carried);
        let radius = to_i32(pen.radius);
        for bend in bends(&drawn, radius, to_i32(width)).into_iter().flatten() {
            out.push(item(Role::Mark, bend.ink), ItemRef::Edge(plan.number));
        }
        // The bends follow the legs without a gap, which is how the stroke's item stands for them
        // all. Then the stroke and its own heads, and last what carries it on.
        out.ops.push(Op {
            item: first,
            parts: false,
            kind: OpKind::Route {
                points: drawn.clone(),
                radius,
                width: to_i32(width),
                color: plan.color.line,
                dash: dash(self.plan),
                stem: None,
                gaps: Vec::new(),
            },
        });
        for (at, carried) in [to, from].into_iter().zip(carried) {
            let (Some(kind), Some(tip), false) = (at.head, at.tip, carried) else {
                continue;
            };
            // The mark is the head's box, whatever the head.
            let (head, op) = self.head(kind, tip, at.direction);
            let mark = out.push(item(Role::Mark, head.ink), ItemRef::EdgeMark(plan.number));
            out.ops.push(Op {
                item: mark,
                parts: false,
                kind: op,
            });
        }
        for (line, head) in beyond.into_iter().flatten() {
            self.state(out, line, head.into_iter().collect());
        }
        Drawn {
            first,
            op,
            points: drawn,
        }
    }

    /// The line stops short of each head; its segment runs on to the border.
    /// One that a curve carries on to an outline runs to the border there.
    fn stopped_short(&self, carried: [bool; 2]) -> Vec<Point> {
        let mut drawn: Vec<Point> = self.points.iter().map(|&p| point(p)).collect();
        for (end, at) in self.ends().iter().enumerate() {
            let (Some(kind), Some(tip)) = (at.head, at.tip) else {
                continue;
            };
            if carried.get(end).copied().unwrap_or(false) {
                continue;
            }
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
