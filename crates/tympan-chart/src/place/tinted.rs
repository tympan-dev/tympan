//! Gridlines over a tint: as far from the tint as they are from the paper elsewhere.
//!
//! A gridline is a faint step away from the paper, and so is the tint of a band or a span. Over
//! a tint the same colour may be no step at all (#450), so there the step is taken from the tint.

use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::{Kit, Rgb8};

use crate::place::geometry::mix;
use crate::place::groups::GRID;

/// Parts each gridline where a tint painted before it starts and ends, and gives the stretch over
/// the tint its own colour. The lines the data stands on are dark enough on any tint and stay.
pub(super) fn gridlines(ops: &mut Vec<Op>, kit: &Kit) {
    let paper = kit.palette.paper;
    let base = mix(paper, kit.palette.muted, 60);
    let mut tints: Vec<(Rect, Rgb8)> = Vec::new();
    let mut shown = Vec::with_capacity(ops.len());
    for op in ops.drain(..) {
        match &op.kind {
            OpKind::Polygon { points, fill } => tints.extend(upright(points).map(|r| (r, *fill))),
            OpKind::Rule {
                from,
                to,
                width,
                color,
                group: GRID,
                dash,
            } if *color != base => {
                for (from, to, color) in stretches((*from, *to, *color), *width, &tints, paper) {
                    shown.push(Op {
                        item: op.item,
                        parts: op.parts,
                        kind: OpKind::Rule {
                            from,
                            to,
                            width: *width,
                            color,
                            group: GRID,
                            dash: *dash,
                        },
                    });
                }
                continue;
            }
            OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Rect { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => {}
        }
        shown.push(op);
    }
    *ops = shown;
}

/// A stretch of a line and its colour.
type Stretch = (Point, Point, Rgb8);

/// `line` in stretches, each in the colour that suits the last of `tints` under it.
fn stretches(line: Stretch, width: i32, tints: &[(Rect, Rgb8)], paper: Rgb8) -> Vec<Stretch> {
    let (from, to, color) = line;
    let level = from.y == to.y;
    let along = |p: Point| if level { p.x } else { p.y };
    let at = |v: i32| {
        if level {
            Point { x: v, ..from }
        } else {
            Point { y: v, ..from }
        }
    };
    let half = width >> 1;
    let mut parts = vec![(along(from), along(to), color)];
    for &(tint, fill) in tints {
        let (across, near, far, start, end) = if level {
            (from.y, tint.y0, tint.y1, tint.x0, tint.x1)
        } else {
            (from.x, tint.x0, tint.x1, tint.y0, tint.y1)
        };
        // A line along the edge of a tint may be drawn on either side of it.
        if across.saturating_add(half) <= near || across.saturating_sub(half) >= far {
            continue;
        }
        let over = stepped(paper, color, fill);
        let mut next = Vec::with_capacity(parts.len().saturating_add(2));
        for (a, b, was) in parts {
            let (a1, b1) = (a.max(start), b.min(end));
            if a1 >= b1 {
                next.push((a, b, was));
                continue;
            }
            let pieces = [(a, a1, was), (a1, b1, over), (b1, b, was)];
            next.extend(pieces.into_iter().filter(|p| p.0 < p.1));
        }
        parts = next;
    }
    let placed = parts.into_iter().map(|(a, b, c)| (at(a), at(b), c));
    placed.collect()
}

/// As far from `tint` as `line` is from `paper`, channel by channel.
fn stepped(paper: Rgb8, line: Rgb8, tint: Rgb8) -> Rgb8 {
    let channel = |paper: u8, line: u8, tint: u8| {
        if line < paper {
            tint.saturating_sub(paper.saturating_sub(line))
        } else {
            tint.saturating_add(line.saturating_sub(paper))
        }
    };
    Rgb8 {
        r: channel(paper.r, line.r, tint.r),
        g: channel(paper.g, line.g, tint.g),
        b: channel(paper.b, line.b, tint.b),
    }
}

/// The rectangle these corners make, if they make an upright one: as every tint does.
fn upright(points: &[Point]) -> Option<Rect> {
    let &[a, b, c, d] = points else { return None };
    let square = (a.y == b.y && b.x == c.x && c.y == d.y && d.x == a.x)
        || (a.x == b.x && b.y == c.y && c.x == d.x && d.y == a.y);
    square.then(|| Rect {
        x0: a.x.min(c.x),
        y0: a.y.min(c.y),
        x1: a.x.max(c.x),
        y1: a.y.max(c.y),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAPER: Rgb8 = Rgb8 {
        r: 255,
        g: 255,
        b: 255,
    };
    const GRAY: Rgb8 = Rgb8 {
        r: 232,
        g: 234,
        b: 239,
    };
    const TINT: Rgb8 = Rgb8 {
        r: 231,
        g: 233,
        b: 237,
    };

    fn line(y: i32) -> Stretch {
        (Point { x: 0, y }, Point { x: 100, y }, GRAY)
    }

    fn tint(x0: i32, x1: i32) -> (Rect, Rgb8) {
        (
            Rect {
                x0,
                y0: 10,
                x1,
                y1: 20,
            },
            TINT,
        )
    }

    #[test]
    fn a_line_is_parted_at_the_ends_of_a_tint_and_no_part_is_lost() {
        let parts = stretches(line(15), 2, &[tint(30, 60)], PAPER);
        let ends: Vec<(i32, i32)> = parts.iter().map(|p| (p.0.x, p.1.x)).collect();
        assert_eq!(ends, [(0, 30), (30, 60), (60, 100)]);
        assert_eq!(parts.first().map(|p| p.2), Some(GRAY));
        let over = Rgb8 {
            r: 208,
            g: 212,
            b: 221,
        };
        assert_eq!(parts.get(1).map(|p| p.2), Some(over));
    }

    #[test]
    fn a_line_beside_a_tint_is_left_and_one_along_its_edge_is_not() {
        assert_eq!(stretches(line(5), 2, &[tint(0, 100)], PAPER), [line(5)]);
        let edge = stretches(line(10), 2, &[tint(0, 100)], PAPER);
        assert!(edge.len() == 1 && edge.iter().all(|p| p.2 != GRAY));
    }

    #[test]
    fn a_dark_paper_steps_to_the_light() {
        let (paper, gray) = (
            Rgb8 {
                r: 10,
                g: 10,
                b: 10,
            },
            Rgb8 {
                r: 30,
                g: 30,
                b: 30,
            },
        );
        let tint = Rgb8 {
            r: 32,
            g: 40,
            b: 250,
        };
        assert_eq!(
            stepped(paper, gray, tint),
            Rgb8 {
                r: 52,
                g: 60,
                b: 255
            }
        );
    }
}
