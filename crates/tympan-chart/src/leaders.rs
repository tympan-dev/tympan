//! Whether a leader, the hairline from a point to its name, runs over data it does not name.

use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{Point, Rect};

use crate::stroke::{self, INK_GAP, Stroke};

/// The width of a leader. No series or reference line is drawn this thin.
const LEADER: i32 = 1024;

/// The groups of each pair of a leader and what it runs over: a point of another group, or
/// another group's leader that it crosses. Leaders that start at one place diverge and do not
/// cross.
pub(crate) fn over(ops: &[Op]) -> Vec<(usize, usize)> {
    let mut leaders = Vec::new();
    let mut dots = Vec::new();
    for op in ops {
        match &op.kind {
            OpKind::Line {
                points,
                width: LEADER,
                group,
                ..
            } => {
                for pair in points.windows(2) {
                    if let [a, b] = pair {
                        leaders.push((*a, *b, *group));
                    }
                }
            }
            OpKind::Dot {
                centre,
                radius,
                group,
                ..
            } => dots.push((*centre, *radius, *group)),
            OpKind::Line { .. }
            | OpKind::Rect { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Outline { .. }
            | OpKind::Symbol { .. } => {}
        }
    }
    let mut found = Vec::new();
    for (n, &(a, b, group)) in leaders.iter().enumerate() {
        for &(centre, radius, other) in &dots {
            if other != group && on_point((a, b), centre, radius) {
                found.push((group, other));
            }
        }
        for &(c, d, other) in leaders.iter().skip(n.saturating_add(1)) {
            if other != group && cross((a, b), (c, d)) {
                found.push((group, other));
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

/// Whether a leader from `a` to `b` of `group` would run over a point of another group or cross
/// another group's leader, among `ops`.
pub(crate) fn hits(ops: &[Op], (a, b): (Point, Point), group: usize) -> bool {
    ops.iter().any(|op| match &op.kind {
        OpKind::Line {
            points,
            width: LEADER,
            group: other,
            ..
        } => {
            *other != group
                && points
                    .windows(2)
                    .any(|pair| matches!(pair, [c, d] if cross((a, b), (*c, *d))))
        }
        OpKind::Dot {
            centre,
            radius,
            group: other,
            ..
        } => *other != group && on_point((a, b), *centre, *radius),
        OpKind::Line { .. }
        | OpKind::Rect { .. }
        | OpKind::Outline { .. }
        | OpKind::Route { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Area { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Rule { .. }
        | OpKind::Symbol { .. } => false,
    })
}

/// Whether the leader from `a` to `b` reaches the ink of a point. A leader starts five units
/// from its own point, further than any point's radius and half the leader's width, so a
/// point with the same centre is never reached.
fn on_point((a, b): (Point, Point), centre: Point, radius: i32) -> bool {
    let line = Stroke {
        a,
        b,
        half: LEADER >> 1,
        parent: None,
        group: 0,
    };
    let reach = radius.saturating_sub(INK_GAP).max(1);
    let room = Rect {
        x0: centre.x.saturating_sub(reach),
        y0: centre.y.saturating_sub(reach),
        x1: centre.x.saturating_add(reach),
        y1: centre.y.saturating_add(reach),
    };
    stroke::meets(line, room)
}

/// Whether two segments cross at a point inside both.
pub(crate) fn cross((a, b): (Point, Point), (c, d): (Point, Point)) -> bool {
    let side = |o: Point, p: Point, q: Point| {
        let of = |v: i32, w: i32| i64::from(v).saturating_sub(i64::from(w));
        let one = of(p.x, o.x).saturating_mul(of(q.y, o.y));
        one.saturating_sub(of(p.y, o.y).saturating_mul(of(q.x, o.x)))
            .signum()
    };
    let apart = |x: i64, y: i64| x.saturating_mul(y) < 0;
    apart(side(a, b, c), side(a, b, d)) && apart(side(c, d, a), side(c, d, b))
}

#[cfg(test)]
mod tests {
    use tympan_model::drawing::{Op, OpKind};
    use tympan_model::geom::Point;
    use tympan_model::kit::Rgb8;

    use super::{LEADER, cross, over};

    /// A leader that starts a few units past the end of its line, and another series' point a
    /// row further on, at its height: the leader starts on that point.
    #[test]
    fn a_point_just_past_a_leaders_start_is_run_over() {
        let color = Rgb8 { r: 0, g: 0, b: 0 };
        let at = |x: i32, y: i32| Point {
            x: x * 1024,
            y: y * 1024,
        };
        let line = |group| Op {
            item: 0,
            kind: OpKind::Line {
                points: vec![at(105, 50), at(200, 50)],
                width: LEADER,
                color,
                group,
            },
        };
        let dot = |x, group| Op {
            item: 0,
            kind: OpKind::Dot {
                centre: at(x, 50),
                radius: 4608,
                color,
                group,
            },
        };
        assert_eq!(over(&[line(1), dot(104, 2)]), [(1, 2)]);
        // A point that is the leader's own, shared with another series, is not under it.
        assert_eq!(over(&[line(1), dot(100, 2)]), []);
    }

    #[test]
    fn crossing_is_inside_both_segments() {
        let at = |x, y| Point { x, y };
        let flat = (at(0, 0), at(10, 0));
        assert!(cross(flat, (at(5, -5), at(5, 5))));
        assert!(!cross(flat, (at(0, 0), at(10, 5))), "a shared start");
        assert!(!cross(flat, (at(5, 0), at(5, 5))), "a touch");
        assert!(!cross(flat, (at(0, 1), at(10, 1))), "parallel");
    }
}
