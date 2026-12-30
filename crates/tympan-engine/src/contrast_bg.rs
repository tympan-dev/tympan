//! Background sampling behind text and strokes for W002 and W026 (`contrast.rs`, `#442`, `#443`).
//!
//! Supports `OpKind::Rect`, `OpKind::Outline`, `OpKind::Polygon`, `OpKind::Area`, and closed
//! filled `OpKind::Symbol` shapes (such as custom pack shapes like `parallelogram` and
//! `folded-note`, plus clipped rounded `accent_bar` strips).

use tympan_model::drawing::{Op, OpKind, area_outline};
use tympan_model::geom::{PathCommand, Point};
use tympan_model::kit::{Paint, Rgb8, Shape};

/// Whether a point is inside a closed outline: a level ray from it crosses the outline an odd
/// number of times.
fn inside(outline: &[Point], (x, y): (i32, i32)) -> bool {
    let (x, y) = (i64::from(x), i64::from(y));
    let next = outline.iter().cycle().skip(1);
    let crossings = outline.iter().zip(next).filter(|(a, b)| {
        let (ax, ay) = (i64::from(a.x), i64::from(a.y));
        let (bx, by) = (i64::from(b.x), i64::from(b.y));
        if (ay > y) == (by > y) {
            return false;
        }
        let along = (bx.saturating_sub(ax)).saturating_mul(y.saturating_sub(ay));
        let across = (x.saturating_sub(ax)).saturating_mul(by.saturating_sub(ay));
        (across < along) == (by > ay)
    });
    crossings.count() & 1 == 1
}

/// Samples a closed filled [`Shape`] as a polygon (stepping curves in 4 segments) and checks
/// whether local point `(lx, ly)` falls inside its fill.
fn shape_contains(shape: &Shape<Rgb8>, (lx, ly): (i32, i32)) -> bool {
    let mut ring: Vec<Point> = Vec::new();
    let mut cur = Point { x: 0, y: 0 };
    for cmd in &shape.path {
        match *cmd {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => {
                ring.push(p);
                cur = p;
            }
            PathCommand::CubicTo(a, b, to) => {
                for step in 1..=4_i64 {
                    let t = step;
                    let u = 4 - t;
                    let interp = |p0: i32, p1: i32, p2: i32, p3: i32| {
                        let v = u * u * u * i64::from(p0)
                            + 3 * u * u * t * i64::from(p1)
                            + 3 * u * t * t * i64::from(p2)
                            + t * t * t * i64::from(p3);
                        i32::try_from(v / 64).unwrap_or(p3)
                    };
                    ring.push(Point {
                        x: interp(cur.x, a.x, b.x, to.x),
                        y: interp(cur.y, a.y, b.y, to.y),
                    });
                }
                cur = to;
            }
            PathCommand::QuadTo(ctrl, to) => {
                for step in 1..=4_i64 {
                    let t = step;
                    let u = 4 - t;
                    let interp = |p0: i32, p1: i32, p2: i32| {
                        let v = u * u * i64::from(p0)
                            + 2 * u * t * i64::from(p1)
                            + t * t * i64::from(p2);
                        i32::try_from(v / 16).unwrap_or(p2)
                    };
                    ring.push(Point {
                        x: interp(cur.x, ctrl.x, to.x),
                        y: interp(cur.y, ctrl.y, to.y),
                    });
                }
                cur = to;
            }
            PathCommand::Close => {
                if ring.len() >= 3 && inside(&ring, (lx, ly)) {
                    return true;
                }
                ring.clear();
            }
        }
    }
    ring.len() >= 3 && inside(&ring, (lx, ly))
}

fn symbol_fill_at(origin: Point, shapes: &[Shape<Rgb8>], (x, y): (i32, i32)) -> Option<Rgb8> {
    let local = (x.saturating_sub(origin.x), y.saturating_sub(origin.y));
    shapes.iter().rev().find_map(|s| match s.fill {
        Some(Paint::Solid(c)) if shape_contains(s, local) => Some(c),
        _ => None,
    })
}

/// What is painted behind a point before the op at `at`, optionally skipping ops belonging to
/// `skip_item` (so a double-painted border such as a table's sees the outside ground).
pub(crate) fn behind_excluding(
    ops: &[Op],
    at: usize,
    skip_item: Option<usize>,
    (x, y): (i32, i32),
    paper: Rgb8,
) -> Rgb8 {
    let holds = |r: &tympan_kernel::Rect| r.x0 <= x && x <= r.x1 && r.y0 <= y && y <= r.y1;
    let painted = ops.iter().take(at).rev().find_map(|op| {
        if skip_item == Some(op.item) {
            return None;
        }
        if let OpKind::Polygon { points, fill } = &op.kind
            && let [a, _, c, _] = points.as_slice()
        {
            let rect = tympan_kernel::Rect {
                x0: a.x.min(c.x),
                y0: a.y.min(c.y),
                x1: a.x.max(c.x),
                y1: a.y.max(c.y),
            };
            return holds(&rect).then_some(*fill);
        }
        if let OpKind::Area {
            upper, lower, fill, ..
        } = &op.kind
        {
            return inside(&area_outline(upper, lower), (x, y)).then_some(*fill);
        }
        if let OpKind::Symbol { origin, shapes } = &op.kind {
            return symbol_fill_at(*origin, shapes, (x, y));
        }
        let (rect, fill) = match &op.kind {
            OpKind::Rect { rect, fill, .. } => (rect, *fill),
            OpKind::Outline { rect, fill, .. } => (rect, Some(*fill)),
            OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => return None,
        };
        fill.filter(|_| holds(rect))
    });
    painted.unwrap_or(paper)
}

/// What is painted behind a point before the op at `at`.
pub(crate) fn behind(ops: &[Op], at: usize, point: (i32, i32), paper: Rgb8) -> Rgb8 {
    behind_excluding(ops, at, None, point, paper)
}
