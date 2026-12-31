//! Curves and drawn outlines on the pixel grid, and the same for the checker.
//!
//! A curve is scaled and not put on the grid: its points would show it bent. What it joins is on
//! the grid, so its ends go where the border, the outline or the leg went, and each head with
//! its end.

use std::collections::BTreeMap;

use tympan_kernel::{
    Curve, CurveKind, CurvePiece, Curved, Item, PortSpan, Role, Scene, ShapeEnvelope,
    control_hull_ink,
};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::geom::{Point, Rect, union};

use super::heads::{Plan, plan};
use super::ink::{clipped, grown};
use super::moved::{Moved, head_of, reach_heads};
use super::route::strips;
use super::scale::Scale;
use super::{ExportError, PIXEL, snapped};

/// `v` on the way from `low` to `high`, as far on the way from `to_low` to `to_high`, to the
/// nearest unit.
fn stretched(v: i32, (low, high): (i32, i32), (to_low, to_high): (i32, i32)) -> i32 {
    let way = i64::from(high).saturating_sub(i64::from(low));
    let span = way.saturating_abs().max(1);
    let grid = i64::from(to_high).saturating_sub(i64::from(to_low));
    let into = i64::from(v)
        .saturating_sub(i64::from(low))
        .saturating_mul(way.signum());
    let scaled = into
        .saturating_mul(grid)
        .saturating_mul(2)
        .saturating_add(span)
        .div_euclid(span.saturating_mul(2));
    let at = i64::from(to_low).saturating_add(scaled);
    i32::try_from(at).unwrap_or(if at < 0 { i32::MIN } else { i32::MAX })
}

/// Where a point of a box goes when the box goes from `frame` to `target`: a point on its
/// border stays on it.
fn with_box(p: Point, frame: Rect, target: Rect) -> Point {
    Point {
        x: stretched(p.x, (frame.x0, frame.x1), (target.x0, target.x1)),
        y: stretched(p.y, (frame.y0, frame.y1), (target.y0, target.y1)),
    }
}

fn mapped(piece: CurvePiece, half: i32, to: impl Fn(Point) -> Point) -> CurvePiece {
    CurvePiece {
        p0: to(piece.p0),
        p3: to(piece.p3),
        kind: match piece.kind {
            CurveKind::Line => CurveKind::Line,
            CurveKind::Quad { ctrl } => CurveKind::Quad { ctrl: to(ctrl) },
            CurveKind::Cubic { c1, c2 } => CurveKind::Cubic {
                c1: to(c1),
                c2: to(c2),
            },
        },
        half,
    }
}

/// The ends of a curve on the grid.
struct Ends<'a> {
    scene: &'a Scene,
    scale: &'a Scale,
    /// The legs of the routes on the grid, by item.
    legs: BTreeMap<usize, Rect>,
}

impl Ends<'_> {
    fn new<'a>(scene: &'a Scene, scale: &'a Scale, drawing: &Drawing, plan: &Plan) -> Ends<'a> {
        let legs = drawing
            .ops
            .iter()
            .enumerate()
            .filter_map(|(n, op)| Some((op, plan.lines.get(&n)?)))
            .flat_map(|(op, line)| strips(line, op))
            .collect();
        Ends { scene, scale, legs }
    }

    fn shaped(&self, item: usize) -> bool {
        self.scene.curved.shapes.iter().any(|s| s.item == item)
    }

    /// The leg on the grid that a line takes on to the contact `p` of box `item`.
    fn leg_to(&self, item: usize, p: Point) -> Option<Rect> {
        self.scene.curved.curves.iter().find_map(|line| {
            let (start, end) = contacts(self.scene, line)?;
            let other = if (line.from, start) == (item, p) {
                line.to
            } else if (line.to, end) == (item, p) {
                line.from
            } else {
                return None;
            };
            self.legs.get(&other).copied()
        })
    }

    /// The contact `p` of a shaped box, moved along the outline by the part of a pixel that puts
    /// it level with the leg that comes to it.
    fn level(&self, item: usize, p: Point, to: impl Fn(Point) -> Point) -> Option<Point> {
        let leg = self.leg_to(item, p)?;
        let curved = &self.scene.curved;
        let e = curved.shapes.iter().find(|s| s.item == item)?.envelope;
        let end = e.first_boundary.saturating_add(e.boundary_count);
        let outline = curved.boundaries.get(e.first_boundary..end)?;
        let before = outline.iter().find(|piece| piece.p3 == p)?;
        let after = outline.iter().find(|piece| piece.p0 == p)?;
        // The outline runs from one to the other through the contact, straight or nearly so.
        let a = to(match before.kind {
            CurveKind::Line => before.p0,
            CurveKind::Quad { ctrl } => ctrl,
            CurveKind::Cubic { c2, .. } => c2,
        });
        let b = to(match after.kind {
            CurveKind::Line => after.p3,
            CurveKind::Quad { ctrl } => ctrl,
            CurveKind::Cubic { c1, .. } => c1,
        });
        let across = leg.x1.saturating_sub(leg.x0) >= leg.y1.saturating_sub(leg.y0);
        if across {
            let y = leg.y0.midpoint(leg.y1);
            (a.y != b.y).then(|| Point {
                x: stretched(y, (a.y, b.y), (a.x, b.x)),
                y,
            })
        } else {
            let x = leg.x0.midpoint(leg.x1);
            (a.x != b.x).then(|| Point {
                x,
                y: stretched(x, (a.x, b.x), (a.y, b.y)),
            })
        }
    }

    /// Where the contact `p` at `item` goes; `headed` if it is the tip of a head.
    fn contact(&self, item: usize, p: Point, headed: bool) -> Point {
        let near = self.scale.near_point(p);
        let Some(owner) = self.scene.items.get(item) else {
            return near;
        };
        match owner.role {
            Role::Box => {
                let target = self.scale.rect(owner.rect);
                let on_border = with_box(p, owner.rect, target);
                if self.shaped(item) {
                    let to = |p| with_box(p, owner.rect, target);
                    return self.level(item, p, to).unwrap_or(on_border);
                }
                if headed {
                    // The corners of a head that points along an axis are on the grid.
                    let along = |c: i32, side: (i32, i32), to: (i32, i32), or: i32| {
                        if c == side.0 || c == side.1 {
                            or
                        } else {
                            self.scale.edge(c).clamp(to.0, to.1)
                        }
                    };
                    let r = owner.rect;
                    return Point {
                        x: along(p.x, (r.x0, r.x1), (target.x0, target.x1), on_border.x),
                        y: along(p.y, (r.y0, r.y1), (target.y0, target.y1), on_border.y),
                    };
                }
                on_border
            }
            Role::Segment => {
                let Some(&leg) = self.legs.get(&item) else {
                    return near;
                };
                let across = owner.rect.x1.saturating_sub(owner.rect.x0)
                    >= owner.rect.y1.saturating_sub(owner.rect.y0);
                if across {
                    Point {
                        x: near.x.clamp(leg.x0, leg.x1),
                        y: leg.y0.midpoint(leg.y1),
                    }
                } else {
                    Point {
                        x: leg.x0.midpoint(leg.x1),
                        y: near.y.clamp(leg.y0, leg.y1),
                    }
                }
            }
            Role::Label | Role::Mark | Role::Curve => near,
        }
    }
}

/// The first and the last point of a curve, or the tips of its heads.
fn contacts(scene: &Scene, line: &Curve) -> Option<(Point, Point)> {
    painted_contacts(&scene.curved, line)
}

fn painted_contacts(curved: &Curved, line: &Curve) -> Option<(Point, Point)> {
    let end = line.first.saturating_add(line.count);
    let pieces = curved.pieces.get(line.first..end)?;
    let (first, last) = (pieces.first()?, pieces.last()?);
    Some((
        line.tail.map_or(first.p0, |h| h.tip),
        line.head.map_or(last.p3, |h| h.tip),
    ))
}

/// [`snapped`], with the curves of `scene` ending where what they join went.
///
/// # Errors
///
/// As [`snapped`].
pub fn snapped_figure(
    scene: &Scene,
    drawing: &Drawing,
    pixels: i32,
) -> Result<Drawing, ExportError> {
    let mut on_grid = snapped(drawing, drawing.width, pixels)?;
    if scene.curved.curves.is_empty() {
        return Ok(on_grid);
    }
    let scale = Scale::new(drawing.width, drawing.height, pixels)?;
    let plan = plan(drawing, &scale)?;
    let ends = Ends::new(scene, &scale, drawing, &plan);
    for line in &scene.curved.curves {
        let Some((start, end)) = contacts(scene, line) else {
            continue;
        };
        // An end on an outline has to stay where the outline went, and one on a leg beside it.
        let free = |item: usize, headed: bool| {
            let role = scene.items.get(item).map(|i| i.role);
            headed || matches!(role, Some(Role::Box | Role::Label)) && !ends.shaped(item)
        };
        let moved = Moved {
            scale: &scale,
            start: (start, ends.contact(line.from, start, line.tail.is_some())),
            end: (end, ends.contact(line.to, end, line.head.is_some())),
            rule: free(line.from, line.tail.is_some()) && free(line.to, line.head.is_some()),
        };
        let ops = on_grid.ops.iter_mut().zip(&drawing.ops);
        let mut heads = 0_usize;
        for (op, was) in ops.filter(|(op, _)| op.item == line.item) {
            if matches!(op.kind, OpKind::Curve { .. }) {
                moved.curve(op, was);
            } else {
                let at_end = line.head.is_some() && heads == 0;
                moved.head(op, was, at_end);
                heads = heads.saturating_add(1);
            }
        }
        reach_heads(&mut on_grid, line);
    }
    Ok(on_grid)
}

/// The contacts of the lines at box `item`, in the figure and as they are painted.
fn met(scene: &Scene, on_grid: &Curved, item: usize) -> Vec<(Point, Point)> {
    let mut found = Vec::new();
    for (was, now) in scene.curved.curves.iter().zip(&on_grid.curves) {
        let painted = painted_contacts(on_grid, now);
        let (Some(was_at), Some(now_at)) = (contacts(scene, was), painted) else {
            continue;
        };
        if was.from == item {
            found.push((was_at.0, now_at.0));
        }
        if was.to == item {
            found.push((was_at.1, now_at.1));
        }
    }
    found
}

/// Puts the vertex that the outline has at a contact, and the port there, where the line that
/// is painted ends.
fn move_contact(on_grid: &mut Curved, scene: &Scene, e: ShapeEnvelope, (was, now): (Point, Point)) {
    let old = scene.curved.boundaries.iter();
    let pieces = on_grid.boundaries.iter_mut().zip(old);
    for (piece, old) in pieces.skip(e.first_boundary).take(e.boundary_count) {
        if old.p0 == was {
            piece.p0 = now;
        }
        if old.p3 == was {
            piece.p3 = now;
        }
    }
    let ports = on_grid.ports.iter_mut().zip(&scene.curved.ports);
    for (port, old) in ports.skip(e.first_port).take(e.port_count) {
        if old.a == was {
            port.a = now;
        }
        if old.b == was {
            port.b = now;
        }
    }
}

/// The curves and outlines of the snapped drawing, and the rectangles of their items in `items`.
pub(super) fn curved(
    scene: &Scene,
    drawing_px: &Drawing,
    items: &mut [Item],
    scale: &Scale,
) -> Curved {
    let mut on_grid = Curved::default();
    for line in &scene.curved.curves {
        let ops = || drawing_px.ops.iter().filter(|op| op.item == line.item);
        let first = on_grid.pieces.len();
        for op in ops() {
            if let OpKind::Curve { pieces, .. } = &op.kind {
                on_grid.pieces.extend_from_slice(pieces);
            }
        }
        let mut heads = ops().filter_map(head_of);
        let head = line.head.and_then(|_| heads.next());
        let tail = line.tail.and_then(|_| heads.next());
        let pieces = on_grid.pieces.get(first..).unwrap_or_default();
        let ink = pieces
            .iter()
            .map(|piece| control_hull_ink(*piece))
            .chain([head, tail].into_iter().flatten().map(|h| h.ink))
            .reduce(union);
        if let (Some(ink), Some(item)) = (ink, items.get_mut(line.item)) {
            (item.rect, item.slot) = (ink, ink);
        }
        on_grid.curves.push(Curve {
            first,
            count: pieces.len(),
            head,
            tail,
            ..*line
        });
    }
    on_grid.shapes.clone_from(&scene.curved.shapes);
    on_grid.boundaries.clone_from(&scene.curved.boundaries);
    on_grid.ports.clone_from(&scene.curved.ports);
    for shape in &scene.curved.shapes {
        let Some(frame) = scene.items.get(shape.item) else {
            continue;
        };
        let target = scale.rect(frame.rect);
        let to = |p: Point| with_box(p, frame.rect, target);
        let e = shape.envelope;
        for piece in on_grid
            .boundaries
            .iter_mut()
            .skip(e.first_boundary)
            .take(e.boundary_count)
        {
            *piece = mapped(*piece, scale.stroke(piece.half), to);
        }
        for port in on_grid
            .ports
            .iter_mut()
            .skip(e.first_port)
            .take(e.port_count)
        {
            *port = PortSpan {
                a: to(port.a),
                b: to(port.b),
                ..*port
            };
        }
        for (was, now) in met(scene, &on_grid, shape.item) {
            move_contact(&mut on_grid, scene, e, (was, now));
        }
        if let Some(item) = items.get_mut(shape.item) {
            // Its contents may be a pixel past their room, each side rounded by itself; the
            // checker then keeps the outline off that too.
            item.slot = clipped(grown(scale.rect(frame.slot), PIXEL), item.rect);
        }
    }
    on_grid
}
