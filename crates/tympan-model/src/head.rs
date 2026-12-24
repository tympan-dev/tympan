//! Arrowheads: their names and their outlines ([vocabulary RFC, "Arrowheads"]).
//!
//! Every head lies in one box, that of its edge style's triangle: from the tip `length` back
//! along the line and `width` across it, centred on the line. So layout reserves the same room
//! whatever the head, and the checker's mark is that box.
//!
//! [vocabulary RFC, "Arrowheads"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-vocabulary.md#arrowheads

use crate::geom::{PathCommand, Point};

/// What a line ends in; no head at all is the absence of a kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HeadKind {
    /// A filled triangle, the default at `to`.
    Triangle,
    /// Two strokes, a V.
    Open,
    /// An outlined triangle.
    HollowTriangle,
    /// A filled diamond.
    Diamond,
    /// An outlined diamond.
    HollowDiamond,
    /// A dot.
    Circle,
    /// A ring.
    HollowCircle,
    /// An X across the line.
    Cross,
    /// Crow's foot: one.
    One,
    /// Crow's foot: many.
    Many,
    /// Crow's foot: exactly one.
    OneRequired,
    /// Crow's foot: at least one.
    ManyRequired,
}

/// Every head by the name a figure writes; `none` is the other one.
const NAMES: [(&str, HeadKind); 12] = [
    ("triangle", HeadKind::Triangle),
    ("open", HeadKind::Open),
    ("hollow-triangle", HeadKind::HollowTriangle),
    ("diamond", HeadKind::Diamond),
    ("hollow-diamond", HeadKind::HollowDiamond),
    ("circle", HeadKind::Circle),
    ("hollow-circle", HeadKind::HollowCircle),
    ("cross", HeadKind::Cross),
    ("cf-one", HeadKind::One),
    ("cf-many", HeadKind::Many),
    ("cf-one-required", HeadKind::OneRequired),
    ("cf-many-required", HeadKind::ManyRequired),
];

/// The size of a head in the sub-units of its drawing: the box it lies in, and the width of the
/// strokes of a head that is drawn with strokes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HeadSize {
    /// From the tip back along the line.
    pub length: i32,
    /// Across the line.
    pub width: i32,
    /// The width of the line.
    pub stroke: i32,
}

/// A head's own frame: `x` back from the tip, `y` across the line.
type Local = (i64, i64);

/// One closed part of a head. Parts that overlap run the same way round, so that the nonzero
/// rule unites them; a hole runs the other way.
#[derive(Clone, Debug)]
enum Part {
    Polygon(Vec<Local>),
    /// Centre, radius, and whether it is a hole.
    Disc(Local, i64, bool),
}

impl HeadKind {
    /// The head of a name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<HeadKind> {
        NAMES.iter().find(|(n, _)| *n == name).map(|&(_, k)| k)
    }

    /// Its name.
    #[must_use]
    pub fn name(self) -> &'static str {
        NAMES
            .iter()
            .find(|(_, k)| *k == self)
            .map_or("triangle", |&(n, _)| n)
    }

    /// Every name, for a message.
    pub fn names() -> impl Iterator<Item = &'static str> {
        NAMES.iter().map(|&(n, _)| n)
    }

    /// How far short of the tip the line stops, so that it does not show through or past the
    /// head.
    #[must_use]
    pub fn inset(self, size: HeadSize) -> i32 {
        let length = i64::from(size.length);
        let width = i64::from(size.width);
        let stroke = i64::from(size.stroke);
        let inset = match self {
            HeadKind::Triangle | HeadKind::HollowTriangle => length,
            // A diamond and a ring end in a point, which a square end would only touch: the
            // line runs a little way in.
            HeadKind::Diamond => part(length, 3, 4),
            HeadKind::HollowDiamond => length.saturating_sub(stroke).max(0),
            // Where the inner sides of the V meet.
            HeadKind::Open => part(part(length, 5, 4), stroke, part(width, 1, 2)).min(length),
            HeadKind::Circle => part(length.min(width), 1, 2),
            HeadKind::HollowCircle => length.min(width).saturating_sub(part(stroke, 1, 2)).max(0),
            HeadKind::Cross
            | HeadKind::One
            | HeadKind::Many
            | HeadKind::OneRequired
            | HeadKind::ManyRequired => 0,
        };
        narrow(inset)
    }

    /// The head's filled outline, for the nonzero rule: the tip at `tip`, the line arriving in
    /// the direction `(dx, dy)`, one of them zero and the other 1 or -1.
    #[must_use]
    pub fn path(self, tip: Point, (dx, dy): (i32, i32), size: HeadSize) -> Vec<PathCommand> {
        let at = |(x, y): Local| Point {
            x: narrow(
                i64::from(tip.x)
                    .saturating_sub(i64::from(dx).saturating_mul(x))
                    .saturating_sub(i64::from(dy).saturating_mul(y)),
            ),
            y: narrow(
                i64::from(tip.y)
                    .saturating_sub(i64::from(dy).saturating_mul(x))
                    .saturating_add(i64::from(dx).saturating_mul(y)),
            ),
        };
        let mut path = Vec::new();
        for shape in self.parts(size) {
            match shape {
                Part::Polygon(points) => {
                    for (n, &p) in points.iter().enumerate() {
                        path.push(if n == 0 {
                            PathCommand::MoveTo(at(p))
                        } else {
                            PathCommand::LineTo(at(p))
                        });
                    }
                }
                Part::Disc((x, y), r, hole) => {
                    // Four cubics; 0.5523 is the handle of a quarter circle.
                    let k = part(r, 5523, 10_000);
                    let side = if hole { -1_i64 } else { 1 };
                    let q = |a: i64, b: i64| {
                        at((
                            x.saturating_add(a),
                            y.saturating_add(b.saturating_mul(side)),
                        ))
                    };
                    let (m, n, j) = (r.saturating_neg(), k.saturating_neg(), k);
                    path.push(PathCommand::MoveTo(q(r, 0)));
                    path.push(PathCommand::CubicTo(q(r, j), q(j, r), q(0, r)));
                    path.push(PathCommand::CubicTo(q(n, r), q(m, j), q(m, 0)));
                    path.push(PathCommand::CubicTo(q(m, n), q(n, m), q(0, m)));
                    path.push(PathCommand::CubicTo(q(j, m), q(r, n), q(r, 0)));
                }
            }
            path.push(PathCommand::Close);
        }
        path
    }

    /// The parts in the head's own frame. Every one lies in `0..=length` by half the width on
    /// either side.
    fn parts(self, size: HeadSize) -> Vec<Part> {
        let l = i64::from(size.length);
        let h = part(i64::from(size.width), 1, 2);
        let s = i64::from(size.stroke);
        // Strokes of a head are a little finer than the line, and no thicker than the head.
        let t = part(s, 7, 8).min(l).min(i64::from(size.width));
        // Upright bar, its near side `x` from the tip, cut where the head ends.
        let bar = |x: i64| {
            Part::Polygon(vec![
                (x, h.saturating_neg()),
                (x.saturating_add(t).min(l), h.saturating_neg()),
                (x.saturating_add(t).min(l), h),
                (x, h),
            ])
        };
        // The toes of a crow's foot open towards the box from `apex`.
        let foot = |apex: i64| {
            let toe = h.saturating_sub(part(t, 1, 2));
            [
                diagonal((0, toe), (apex, 0), t),
                diagonal((0, toe.saturating_neg()), (apex, 0), t),
            ]
        };
        let half_length = part(l, 1, 2);
        let r = part(l.min(i64::from(size.width)), 1, 2);
        match self {
            HeadKind::Triangle => {
                vec![Part::Polygon(vec![(0, 0), (l, h), (l, h.saturating_neg())])]
            }
            HeadKind::HollowTriangle => {
                // The inner triangle, `t` inside each side.
                let slant = root(l.saturating_mul(l).saturating_add(h.saturating_mul(h)));
                let apex = part(t, slant, h);
                let base = l.saturating_sub(t);
                let half = part(base.saturating_sub(apex).max(0), h, l);
                let mut parts = vec![Part::Polygon(vec![(0, 0), (l, h), (l, h.saturating_neg())])];
                // Strokes this thick leave no room inside.
                if apex < base {
                    parts.push(Part::Polygon(vec![
                        (apex, 0),
                        (base, half.saturating_neg()),
                        (base, half),
                    ]));
                }
                parts
            }
            HeadKind::Open => {
                let inner = part(part(l, 5, 4), s, h).min(l);
                let back = l;
                let thick = part(h, inner, l);
                vec![Part::Polygon(vec![
                    (0, 0),
                    (back, h),
                    (back, h.saturating_sub(thick)),
                    (inner, 0),
                    (back, thick.saturating_sub(h)),
                    (back, h.saturating_neg()),
                ])]
            }
            HeadKind::Diamond | HeadKind::HollowDiamond => {
                let h = part(h, 4, 5);
                let around = |a: i64, b: i64| {
                    vec![
                        (half_length.saturating_sub(a), 0),
                        (half_length, b),
                        (half_length.saturating_add(a), 0),
                        (half_length, b.saturating_neg()),
                    ]
                };
                let mut parts = vec![Part::Polygon(around(half_length, h))];
                if self == HeadKind::HollowDiamond {
                    let slant = root(
                        half_length
                            .saturating_mul(half_length)
                            .saturating_add(h.saturating_mul(h)),
                    );
                    // The distance from the centre to a side, less the stroke, as a share.
                    let inradius = part(half_length, h, slant.max(1));
                    let left = inradius.saturating_sub(t).max(0);
                    let mut inner = around(
                        part(half_length, left, inradius.max(1)),
                        part(h, left, inradius.max(1)),
                    );
                    inner.reverse();
                    parts.push(Part::Polygon(inner));
                }
                parts
            }
            HeadKind::Circle => vec![Part::Disc((r, 0), r, false)],
            HeadKind::HollowCircle => vec![
                Part::Disc((r, 0), r, false),
                Part::Disc((r, 0), r.saturating_sub(t).max(0), true),
            ],
            HeadKind::Cross => {
                let near = part(l, 1, 6);
                let reach = h.saturating_sub(part(t, 1, 2));
                let far = near.saturating_add(reach.saturating_mul(2)).min(l);
                vec![
                    diagonal((near, reach.saturating_neg()), (far, reach), t),
                    diagonal((near, reach), (far, reach.saturating_neg()), t),
                ]
            }
            HeadKind::One => vec![bar(half_length)],
            HeadKind::OneRequired => vec![bar(part(l, 1, 3)), bar(part(l, 2, 3))],
            HeadKind::Many => foot(l).into(),
            HeadKind::ManyRequired => {
                let mut parts: Vec<Part> = foot(part(l, 2, 3)).into();
                parts.push(bar(l.saturating_sub(t)));
                parts
            }
        }
    }
}

/// A stroke from `a` to `b`, `t` across measured along y, inside the ends' x range.
fn diagonal(a: Local, b: Local, t: i64) -> Part {
    let half = part(t, 1, 2);
    let mut points = vec![
        (a.0, a.1.saturating_sub(half)),
        (b.0, b.1.saturating_sub(half)),
        (b.0, b.1.saturating_add(half)),
        (a.0, a.1.saturating_add(half)),
    ];
    if a.0 > b.0 {
        points.reverse();
    }
    Part::Polygon(points)
}

/// `value * num / den`, rounded down; zero for a zero `den`.
fn part(value: i64, num: i64, den: i64) -> i64 {
    value.saturating_mul(num).checked_div(den).unwrap_or(0)
}

/// The integer square root, rounded down.
fn root(value: i64) -> i64 {
    value.max(0).isqrt()
}

fn narrow(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

#[cfg(test)]
mod tests {
    use super::{HeadKind, HeadSize};
    use crate::geom::{PathCommand, Point};

    #[test]
    fn every_head_lies_in_its_box_at_every_size_and_direction() {
        let tip = Point { x: 0, y: 0 };
        for name in HeadKind::names() {
            let kind = HeadKind::from_name(name).expect(name);
            for (length, width, stroke) in [
                (12288, 10240, 2048),
                (13824, 12288, 3072),
                (4096, 4096, 1024),
                // Lines as thick as a kit may make them against a head.
                (11776, 141_312, 11776),
                (11776, 4096, 11776),
                (2048, 2048, 12288),
                (12288, 10240, 6144),
            ] {
                let size = HeadSize {
                    length,
                    width,
                    stroke,
                };
                assert!((0..=length).contains(&kind.inset(size)), "{name}");
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for command in kind.path(tip, (dx, dy), size) {
                        let points = match command {
                            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => vec![p],
                            PathCommand::QuadTo(a, p) => vec![a, p],
                            PathCommand::CubicTo(a, b, p) => vec![a, b, p],
                            PathCommand::Close => vec![],
                        };
                        for p in points {
                            let back = -(p.x * dx + p.y * dy);
                            let across = p.x * dy - p.y * dx;
                            assert!(
                                (0..=length).contains(&back) && across.abs() <= width / 2,
                                "{name} {size:?}: {p:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
