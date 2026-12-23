//! The outlines of boxes that are not rectangles ([vocabulary RFC, "Shapes"]).
//!
//! A shaped box still is its rectangle to layout and to the checker: nothing else enters it. The
//! outline lies inside that rectangle and meets it in known places, and only there may a line
//! end; its text stays in the padding box, which the kit must keep inside the outline.
//!
//! [vocabulary RFC, "Shapes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-vocabulary.md#shapes

use tympan_kernel::Rect;

use crate::geom::{Insets, PathCommand, Point};
use crate::kit::{Paint, Rgb8, Shape, Stroke};

/// One unit, in the sub-units of a figure.
const U: i64 = 1024;
/// How far the curved end of a cylinder or a queue reaches.
const CAP: i64 = 8 * U;
/// The height of a document's wave on each side of its middle.
const WAVE: i64 = 6 * U;
/// How far a hexagon's points stand out from its flat sides.
const POINT: i64 = 14 * U;
/// How far off a single point a line may end and still be on the outline.
const NEAR: i64 = U;

/// The outline of a box.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BoxShape {
    /// The box itself, with the style's corners.
    #[default]
    Rectangle,
    /// An upright cylinder: a store.
    Cylinder,
    /// A sheet with a wavy foot.
    Document,
    /// Pointed left and right.
    Hexagon,
    /// A cylinder on its side.
    Queue,
}

/// Every shape by the name a figure and a kit write.
const NAMES: [(&str, BoxShape); 5] = [
    ("rectangle", BoxShape::Rectangle),
    ("cylinder", BoxShape::Cylinder),
    ("document", BoxShape::Document),
    ("hexagon", BoxShape::Hexagon),
    ("queue", BoxShape::Queue),
];

/// Words people write for a shape that are not its name. They are suggested, never read as it.
const MEANT: [(&str, BoxShape); 2] = [
    ("database", BoxShape::Cylinder),
    ("db", BoxShape::Cylinder),
];

/// A side of a box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    /// The top.
    Top,
    /// The right.
    Right,
    /// The bottom.
    Bottom,
    /// The left.
    Left,
}

/// Where lines may end on one side of a box, along the side: x on the top and bottom, y on the
/// left and right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Span {
    /// Anywhere from the first to the second.
    All(i32, i32),
    /// Only there, at the middle of the side: one line.
    Point(i32),
    /// Nowhere.
    Nothing,
}

fn narrow(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

fn point(x: i64, y: i64) -> Point {
    Point {
        x: narrow(x),
        y: narrow(y),
    }
}

fn plus(a: i64, b: i64) -> i64 {
    a.saturating_add(b)
}

fn less(a: i64, b: i64) -> i64 {
    a.saturating_sub(b)
}

fn mid(a: i64, b: i64) -> i64 {
    plus(a, b) >> 1
}

/// A quarter of an ellipse from `from` to `to` as one cubic curve, both its controls towards
/// `corner`.
fn quarter(from: (i64, i64), corner: (i64, i64), to: (i64, i64)) -> PathCommand {
    // 0.5523 of the way, which is 9049 in 16384.
    let towards = |a: i64, c: i64| plus(a, less(c, a).saturating_mul(9049) >> 14);
    PathCommand::CubicTo(
        point(towards(from.0, corner.0), towards(from.1, corner.1)),
        point(towards(to.0, corner.0), towards(to.1, corner.1)),
        point(to.0, to.1),
    )
}

impl BoxShape {
    /// The shape of a name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<BoxShape> {
        NAMES.iter().find(|(n, _)| *n == name).map(|&(_, s)| s)
    }

    /// Its name.
    #[must_use]
    pub fn name(self) -> &'static str {
        NAMES
            .iter()
            .find(|(_, s)| *s == self)
            .map_or("rectangle", |&(n, _)| n)
    }

    /// The shape a word that is no name stands for.
    #[must_use]
    pub fn meant_by(word: &str) -> Option<BoxShape> {
        MEANT
            .iter()
            .find(|(w, _)| w.eq_ignore_ascii_case(word))
            .map(|&(_, s)| s)
    }

    /// Every name, for a message.
    pub fn names() -> impl Iterator<Item = &'static str> {
        NAMES.iter().map(|&(n, _)| n)
    }

    /// The least padding with which no text of the box can touch the outline: a kit's style of
    /// this shape has at least this.
    #[must_use]
    pub fn room(self) -> Insets {
        let two = plus(CAP, CAP);
        let (top, right, bottom, left) = match self {
            BoxShape::Rectangle => (0, 0, 0, 0),
            BoxShape::Cylinder => (two, 0, CAP, 0),
            BoxShape::Document => (0, 0, plus(WAVE, WAVE), 0),
            BoxShape::Hexagon => (0, POINT, 0, POINT),
            BoxShape::Queue => (0, two, 0, CAP),
        };
        Insets {
            top: narrow(top),
            right: narrow(right),
            bottom: narrow(bottom),
            left: narrow(left),
        }
    }

    /// Where the outline lies on that side of `rect`, so that a line may end there.
    #[must_use]
    pub fn span(self, rect: Rect, side: Edge) -> Span {
        let (x0, x1) = (i64::from(rect.x0), i64::from(rect.x1));
        let (y0, y1) = (i64::from(rect.y0), i64::from(rect.y1));
        let (low, high) = match side {
            Edge::Top | Edge::Bottom => (x0, x1),
            Edge::Left | Edge::Right => (y0, y1),
        };
        let all = |from: i64, to: i64| Span::All(narrow(from), narrow(to));
        let middle = Span::Point(narrow(mid(low, high)));
        match (self, side) {
            (BoxShape::Rectangle, _) | (BoxShape::Document, Edge::Top) => all(low, high),
            (BoxShape::Cylinder, Edge::Top | Edge::Bottom)
            | (BoxShape::Hexagon | BoxShape::Queue, Edge::Left | Edge::Right) => middle,
            (BoxShape::Cylinder, Edge::Left | Edge::Right) => all(plus(y0, CAP), less(y1, CAP)),
            (BoxShape::Document, Edge::Left | Edge::Right) => all(y0, less(y1, WAVE)),
            (BoxShape::Document, Edge::Bottom) => Span::Nothing,
            (BoxShape::Hexagon, Edge::Top | Edge::Bottom) => all(plus(x0, POINT), less(x1, POINT)),
            (BoxShape::Queue, Edge::Top | Edge::Bottom) => all(plus(x0, CAP), less(x1, CAP)),
        }
    }

    /// Whether a line may end at `at` on that side: within [`BoxShape::span`].
    #[must_use]
    pub fn attaches(self, rect: Rect, side: Edge, at: i32) -> bool {
        match self.span(rect, side) {
            Span::All(from, to) => at >= from && at <= to,
            Span::Point(point) => {
                i64::from(at)
                    .saturating_sub(i64::from(point))
                    .saturating_abs()
                    <= NEAR
            }
            Span::Nothing => false,
        }
    }

    /// The paths that draw the shape in `rect`: its inside and border, both inside `rect`, and
    /// any line within it. A rectangle has none: it is drawn as a rectangle. `unit` is one unit
    /// of the figure in the sub-units of `rect`, which snapping changes.
    #[must_use]
    pub fn paint(
        self,
        rect: Rect,
        unit: i32,
        fill: Rgb8,
        stroke: Option<Stroke<Rgb8>>,
    ) -> Vec<Shape<Rgb8>> {
        let sized = |length: i64| length.saturating_mul(i64::from(unit)) >> 10;
        // The border is centred on a path half its width inside the box.
        let inset = stroke.map_or(0, |s| i64::from(s.width) >> 1);
        let x0 = plus(i64::from(rect.x0), inset);
        let y0 = plus(i64::from(rect.y0), inset);
        let x1 = less(i64::from(rect.x1), inset);
        let y1 = less(i64::from(rect.y1), inset);
        let (xm, ym) = (mid(x0, x1), mid(y0, y1));
        let to = |x: i64, y: i64| PathCommand::LineTo(point(x, y));
        let from = |x: i64, y: i64| PathCommand::MoveTo(point(x, y));
        let (wide, tall) = (less(x1, x0), less(y1, y0));
        let cap = sized(CAP).min(wide >> 2).min(tall >> 2);
        let (outline, rim) = match self {
            BoxShape::Rectangle => return Vec::new(),
            BoxShape::Cylinder => {
                let (upper, lower) = (plus(y0, cap), less(y1, cap));
                let under = plus(upper, cap);
                (
                    vec![
                        from(x0, upper),
                        quarter((x0, upper), (x0, y0), (xm, y0)),
                        quarter((xm, y0), (x1, y0), (x1, upper)),
                        to(x1, lower),
                        quarter((x1, lower), (x1, y1), (xm, y1)),
                        quarter((xm, y1), (x0, y1), (x0, lower)),
                        PathCommand::Close,
                    ],
                    vec![
                        from(x0, upper),
                        quarter((x0, upper), (x0, under), (xm, under)),
                        quarter((xm, under), (x1, under), (x1, upper)),
                    ],
                )
            }
            BoxShape::Queue => {
                let (left, right) = (plus(x0, cap), less(x1, cap));
                let inner = less(right, cap);
                (
                    vec![
                        from(left, y0),
                        to(right, y0),
                        quarter((right, y0), (x1, y0), (x1, ym)),
                        quarter((x1, ym), (x1, y1), (right, y1)),
                        to(left, y1),
                        quarter((left, y1), (x0, y1), (x0, ym)),
                        quarter((x0, ym), (x0, y0), (left, y0)),
                        PathCommand::Close,
                    ],
                    vec![
                        from(right, y0),
                        quarter((right, y0), (inner, y0), (inner, ym)),
                        quarter((inner, ym), (inner, y1), (right, y1)),
                    ],
                )
            }
            BoxShape::Hexagon => {
                let tip = sized(POINT).min(wide >> 2);
                (
                    vec![
                        from(x0, ym),
                        to(plus(x0, tip), y0),
                        to(less(x1, tip), y0),
                        to(x1, ym),
                        to(less(x1, tip), y1),
                        to(plus(x0, tip), y1),
                        PathCommand::Close,
                    ],
                    Vec::new(),
                )
            }
            BoxShape::Document => {
                let wave = sized(WAVE).min(tall >> 2);
                let foot = less(y1, wave);
                // A third over the height of the wave: a cubic reaches three quarters of the way
                // to its controls.
                let swing = wave.saturating_mul(5461) >> 12;
                let eighth = wide >> 3;
                (
                    vec![
                        from(x0, y0),
                        to(x1, y0),
                        to(x1, foot),
                        PathCommand::CubicTo(
                            point(less(x1, eighth), less(foot, swing)),
                            point(plus(xm, eighth), less(foot, swing)),
                            point(xm, foot),
                        ),
                        PathCommand::CubicTo(
                            point(less(xm, eighth), plus(foot, swing)),
                            point(plus(x0, eighth), plus(foot, swing)),
                            point(x0, foot),
                        ),
                        PathCommand::Close,
                    ],
                    Vec::new(),
                )
            }
        };
        let mut shapes = vec![Shape {
            path: outline,
            fill: Some(Paint::Solid(fill)),
            stroke,
        }];
        if let Some(stroke) = stroke.filter(|_| !rim.is_empty()) {
            shapes.push(Shape {
                path: rim,
                fill: None,
                stroke: Some(stroke),
            });
        }
        shapes
    }
}
