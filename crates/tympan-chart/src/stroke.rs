//! Whether a label keeps its distance from a line: the predicate the charts RFC gives the
//! kernel, tested here until it is proved there ([charts RFC, "Proof obligations"]).
//!
//! A label needs [`INK_GAP`] from a stroke's ink, not merely no contact.
//!
//! [charts RFC, "Proof obligations"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#proof-obligations

use tympan_model::drawing::{Drawing, Op, OpKind, area_outline};
use tympan_model::geom::{Point, Rect};

pub use tympan_kernel::INK_GAP;

/// The most strokes of one scene.
pub const MAX_STROKES: usize = 65_536;

pub use tympan_kernel::Stroke;

/// Whether `room` is less than [`INK_GAP`] from the ink of `s`: segment `a b` meets the open
/// rectangle `room` grown by `half + INK_GAP`. The separating axes are x, y and the segment's
/// normal. A room without area meets nothing. Exact for admitted coordinates: the differences
/// are below 2^29 and each product below 2^58.
#[must_use]
pub fn meets(s: Stroke, room: Rect) -> bool {
    if room.x0 >= room.x1 || room.y0 >= room.y1 {
        return false;
    }
    let grow = i64::from(s.half).saturating_add(i64::from(INK_GAP));
    let x0 = i64::from(room.x0).saturating_sub(grow);
    let y0 = i64::from(room.y0).saturating_sub(grow);
    let x1 = i64::from(room.x1).saturating_add(grow);
    let y1 = i64::from(room.y1).saturating_add(grow);
    let (ax, ay) = (i64::from(s.a.x), i64::from(s.a.y));
    let (bx, by) = (i64::from(s.b.x), i64::from(s.b.y));
    if s.a == s.b {
        return ax > x0 && ax < x1 && ay > y0 && ay < y1;
    }
    if ax.max(bx) <= x0 || ax.min(bx) >= x1 || ay.max(by) <= y0 || ay.min(by) >= y1 {
        return false;
    }
    // Admitted coordinates keep each difference below 2^29 and each product below 2^58, so
    // nothing here saturates.
    let side = |cx: i64, cy: i64| {
        let along = bx.saturating_sub(ax).saturating_mul(cy.saturating_sub(ay));
        along.saturating_sub(by.saturating_sub(ay).saturating_mul(cx.saturating_sub(ax)))
    };
    let sides = [side(x0, y0), side(x1, y0), side(x1, y1), side(x0, y1)];
    !(sides.iter().all(|s| *s >= 0) || sides.iter().all(|s| *s <= 0))
}

/// Whether the ink of `s` stays inside `slot`.
#[must_use]
pub fn within(s: Stroke, slot: Rect) -> bool {
    let half = i64::from(s.half);
    let low = |a: i32, b: i32| i64::from(a.min(b)).saturating_sub(half);
    let high = |a: i32, b: i32| i64::from(a.max(b)).saturating_add(half);
    low(s.a.x, s.b.x) >= i64::from(slot.x0)
        && high(s.a.x, s.b.x) <= i64::from(slot.x1)
        && low(s.a.y, s.b.y) >= i64::from(slot.y0)
        && high(s.a.y, s.b.y) <= i64::from(slot.y1)
}

/// How far the label must move, along one axis, to have its gap from `s`: the least of the four
/// moves, in sub-units. For a message only.
#[must_use]
pub fn clearing(s: Stroke, room: Rect) -> (i32, i32) {
    let moved = |dx: i32, dy: i32| Rect {
        x0: room.x0.saturating_add(dx),
        y0: room.y0.saturating_add(dy),
        x1: room.x1.saturating_add(dx),
        y1: room.y1.saturating_add(dy),
    };
    let mut best: Option<(i32, i32)> = None;
    for (ux, uy) in [(0_i32, -1_i32), (0, 1), (-1, 0), (1, 0)] {
        // Contact is monotone along a direction once it ends, the grown room and the segment
        // being convex: bisect.
        let (mut near, mut far) = (0_i32, 1_i32 << 24);
        while near < far {
            let middle = near.midpoint(far);
            if meets(
                s,
                moved(ux.saturating_mul(middle), uy.saturating_mul(middle)),
            ) {
                near = middle.saturating_add(1);
            } else {
                far = middle;
            }
        }
        let length = |(x, y): (i32, i32)| x.abs().max(y.abs());
        let this = (ux.saturating_mul(near), uy.saturating_mul(near));
        if best.is_none_or(|b| length(this) < length(b)) {
            best = Some(this);
        }
    }
    best.unwrap_or((0, 0))
}

/// Every line and point of a drawing's charts, in drawing order.
#[must_use]
pub fn strokes(drawing: &Drawing) -> Vec<Stroke> {
    strokes_of(&drawing.ops)
}

/// The strokes of a drawing as a scene holds them: listed by group, each group in the order it
/// was drawn. None past [`MAX_STROKES`], which the kernel would refuse and
/// [`crate::findings`] reports.
#[must_use]
pub fn of_scene(drawing: &Drawing) -> Vec<Stroke> {
    of_ops(&drawing.ops)
}

/// Like [`of_scene`], over a chosen slice of drawing ops (for excluding non-chart rules such as
/// diagram key swatches).
#[must_use]
pub fn of_ops(ops: &[Op]) -> Vec<Stroke> {
    let mut all = strokes_of(ops);
    if all.len() > MAX_STROKES {
        return Vec::new();
    }
    all.sort_by_key(|s| s.group);
    all
}

/// The strokes of entries of a drawing.
pub(crate) fn strokes_of(ops: &[Op]) -> Vec<Stroke> {
    let up = |width: i32| (width >> 1).saturating_add(width & 1);
    let mut all = Vec::new();
    for op in ops {
        let parent = Some(op.item);
        let mut add = |a: Point, b: Point, half: i32, group: usize| {
            all.push(Stroke {
                a,
                b,
                half,
                parent,
                group,
            });
        };
        match &op.kind {
            OpKind::Rule {
                from,
                to,
                width,
                group,
                ..
            } => add(*from, *to, up(*width), *group),
            OpKind::Line {
                points,
                width,
                group,
                ..
            } => {
                for pair in points.windows(2) {
                    if let [a, b] = pair {
                        add(*a, *b, up(*width), *group);
                    }
                }
            }
            OpKind::Dot {
                centre,
                radius,
                group,
                ..
            } => add(*centre, *centre, *radius, *group),
            // The whole edge of a fill, so that no label crosses it: it has no width.
            OpKind::Area {
                upper,
                lower,
                group,
                ..
            } => {
                let outline = area_outline(upper, lower);
                let next = outline.iter().cycle().skip(1);
                for (a, b) in outline.iter().zip(next) {
                    add(*a, *b, 0, *group);
                }
            }
            OpKind::Rect { .. }
            | OpKind::Outline { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => {}
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use tympan_model::geom::{Point, Rect};

    use super::{INK_GAP, Stroke, clearing, meets};

    /// An oracle that shares nothing with the predicate: clip the segment's parameter range by
    /// each side of the grown rectangle in exact fractions, then ask whether what is left
    /// reaches the inside.
    fn clipped(s: Stroke, r: Rect) -> bool {
        if r.x0 >= r.x1 || r.y0 >= r.y1 {
            return false;
        }
        let grow = i64::from(s.half) + i64::from(INK_GAP);
        let (x0, y0) = (i64::from(r.x0) - grow, i64::from(r.y0) - grow);
        let (x1, y1) = (i64::from(r.x1) + grow, i64::from(r.y1) + grow);
        let (ax, ay) = (i64::from(s.a.x), i64::from(s.a.y));
        let (dx, dy) = (i64::from(s.b.x) - ax, i64::from(s.b.y) - ay);
        // The open range of t in (low.0 / low.1, high.0 / high.1), denominators above zero,
        // within [0, 1].
        let (mut low, mut high) = ((-1_i64, 1_i64), (2_i64, 1_i64));
        for (p, q) in [(-dx, ax - x0), (dx, x1 - ax), (-dy, ay - y0), (dy, y1 - ay)] {
            // p * t < q
            if p == 0 {
                if q <= 0 {
                    return false;
                }
            } else if p > 0 {
                if q * high.1 < high.0 * p {
                    high = (q, p);
                }
            } else if -q * low.1 > low.0 * -p {
                low = (-q, -p);
            }
        }
        // (low, high) is not empty and meets [0, 1].
        low.0 * high.1 < high.0 * low.1 && low.0 < low.1 && high.0 > 0
    }

    #[test]
    fn agrees_with_clipping_on_a_small_grid() {
        let grid = 0..5;
        let at = |v: i32| v * INK_GAP;
        let mut rects = Vec::new();
        for x0 in grid.clone() {
            for x1 in x0..5 {
                for y0 in grid.clone() {
                    for y1 in y0..5 {
                        rects.push(Rect {
                            x0: at(x0),
                            y0: at(y0),
                            x1: at(x1),
                            y1: at(y1),
                        });
                    }
                }
            }
        }
        let mut hits = 0_u32;
        for ax in grid.clone() {
            for ay in grid.clone() {
                for bx in grid.clone() {
                    for by in grid.clone() {
                        for half in 0..2 {
                            let s = Stroke {
                                a: Point {
                                    x: at(ax),
                                    y: at(ay),
                                },
                                b: Point {
                                    x: at(bx),
                                    y: at(by),
                                },
                                half: at(half),
                                parent: None,
                                group: 0,
                            };
                            for &r in &rects {
                                assert_eq!(meets(s, r), clipped(s, r), "{s:?} {r:?}");
                                hits += u32::from(meets(s, r));
                            }
                        }
                    }
                }
            }
        }
        assert!(hits > 100_000);
    }

    #[test]
    fn a_gap_of_one_unit_passes_and_less_does_not() {
        let line = |y: i32| Stroke {
            a: Point { x: 0, y },
            b: Point { x: 8 * INK_GAP, y },
            half: 512,
            parent: None,
            group: 0,
        };
        let room = Rect {
            x0: 0,
            y0: 0,
            x1: INK_GAP,
            y1: INK_GAP,
        };
        assert!(!meets(line(2 * INK_GAP + 512), room));
        assert!(meets(line(2 * INK_GAP + 511), room));
        assert_eq!(clearing(line(2 * INK_GAP + 511), room), (0, -1));
    }
}
