//! Whether a leader, the hairline from a point to its name, runs over data it does not name.

use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{Point, Rect};

use crate::stroke::{self, INK_GAP, Stroke};

/// The width of a leader. No series or reference line is drawn this thin.
const LEADER: i32 = 1024;

/// The least length, along x, on which a leader and a line of data that share a place are taken
/// for one line and not for two that cross.
const ALONG: i32 = 12 * 1024;

/// Whether the leader from `a` to `b` lies on the ink of the piece of data line from `c` to `d`,
/// `half` its half width, for [`ALONG`] or more.
fn along((a, b): (Point, Point), (c, d): (Point, Point), half: i32) -> bool {
    let (from, to) = (
        a.x.min(b.x).max(c.x.min(d.x)),
        a.x.max(b.x).min(c.x.max(d.x)),
    );
    if to.saturating_sub(from) < ALONG {
        return false;
    }
    let at = |(p, q): (Point, Point), x: i32| {
        let of = |v: i32, w: i32| i64::from(v).saturating_sub(i64::from(w));
        let rise = of(q.y, p.y).saturating_mul(of(x, p.x));
        let by = rise.checked_div(of(q.x, p.x)).unwrap_or(0);
        i64::from(p.y).saturating_add(by)
    };
    let near = |x: i32| {
        let apart = at((a, b), x).saturating_sub(at((c, d), x)).saturating_abs();
        apart <= i64::from(half.saturating_add(LEADER >> 1))
    };
    near(from) && near(to)
}

/// The groups of each pair of a leader and what it runs over: a point of another group, a line
/// of data that it lies along, or another group's leader that it crosses. Leaders that start at one place diverge and do not
/// cross. The points of the groups from 1 to `crossed` are passed over.
pub(crate) fn over(ops: &[Op], crossed: usize) -> Vec<(usize, usize)> {
    let mut leaders = Vec::new();
    let mut dots = Vec::new();
    let mut data = Vec::new();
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
            } => {
                if !(1..=crossed).contains(group) {
                    dots.push((*centre, *radius, *group));
                }
            }
            OpKind::Line {
                points,
                width,
                group,
                ..
            } => {
                for pair in points.windows(2) {
                    if let [a, b] = pair {
                        data.push((*a, *b, *width >> 1, *group));
                    }
                }
            }
            OpKind::Rect { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => {}
        }
    }
    let mut found = Vec::new();
    for (n, &(a, b, group)) in leaders.iter().enumerate() {
        let own = dots.iter().find(|d| d.2 == group).map(|d| d.0);
        for &(centre, radius, other) in &dots {
            if other != group && own != Some(centre) && on_point((a, b), centre, radius) {
                found.push((group, other));
            }
        }
        for &(c, d, half, other) in &data {
            if other != group && along((a, b), (c, d), half) {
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
/// another group's leader, among `ops`. The points of the groups from 1 to `crossed` are passed
/// over.
pub(crate) fn hits(ops: &[Op], (a, b): (Point, Point), group: usize, crossed: usize) -> bool {
    let own = ops.iter().find_map(|op| {
        if let OpKind::Dot {
            centre, group: of, ..
        } = &op.kind
        {
            (*of == group).then_some(*centre)
        } else {
            None
        }
    });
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
        } => {
            *other != group
                && own != Some(*centre)
                && !(1..=crossed).contains(other)
                && on_point((a, b), *centre, *radius)
        }
        OpKind::Line { .. }
        | OpKind::Rect { .. }
        | OpKind::Outline { .. }
        | OpKind::Route { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Area { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Rule { .. }
        | OpKind::Curve { .. }
        | OpKind::Symbol { .. } => false,
    })
}

/// Whether the leader from `a` to `b` reaches the ink of a point. A leader starts five units
/// from its own point, further than any point's radius and half the leader's width, so a
/// point with the same centre is never reached.
pub(crate) fn on_point((a, b): (Point, Point), centre: Point, radius: i32) -> bool {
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
            parts: false,
            kind: OpKind::Line {
                points: vec![at(105, 50), at(200, 50)],
                width: LEADER,
                color,
                group,
            },
        };
        let dot = |x, group| Op {
            item: 0,
            parts: false,
            kind: OpKind::Dot {
                centre: at(x, 50),
                radius: 4608,
                color,
                group,
            },
        };
        assert_eq!(over(&[line(1), dot(104, 2)], 0), [(1, 2)]);
        // A point that is the leader's own, shared with another series, is not under it.
        assert_eq!(over(&[line(1), dot(100, 2)], 0), []);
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

    /// Two lines on one another are seen as one; two that cross are not.
    #[test]
    fn a_leader_that_lies_along_a_line_of_data_runs_over_it() {
        let color = Rgb8 { r: 0, g: 0, b: 0 };
        let at = |x: i32, y: i32| Point {
            x: x * 1024,
            y: y * 1024,
        };
        let line = |a: Point, b: Point, width: i32, group: usize| Op {
            item: 0,
            parts: false,
            kind: OpKind::Line {
                points: vec![a, b],
                width,
                color,
                group,
            },
        };
        let leader = line(at(50, 20), at(200, 20), LEADER, 2);
        let found = |a: Point, b: Point, group| over(&[line(a, b, 2560, group), leader.clone()], 0);
        assert_eq!(found(at(0, 20), at(100, 20), 1), [(2, 1)]);
        assert_eq!(found(at(0, 21), at(100, 21), 1), [(2, 1)]);
        assert_eq!(found(at(0, 20), at(100, 20), 2), []);
        assert_eq!(found(at(0, 24), at(100, 24), 1), []);
        assert_eq!(found(at(0, 0), at(100, 40), 1), []);
        assert_eq!(found(at(0, 20), at(55, 20), 1), []);
    }
}
