//! The outlines of boxes that are not rectangles ([vocabulary RFC, "Shapes"]).
//!
//! A shaped box still is its rectangle to layout and to the checker: nothing else enters it. The
//! outline lies inside that rectangle and meets it in known places, and only there may a line
//! end; its text stays in the padding box, which the kit must keep inside the outline.
//!
//! [vocabulary RFC, "Shapes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-vocabulary.md#shapes

use tympan_kernel::Rect;

use crate::border::{Broken, along};
use crate::cloud;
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
/// The width and height of a person's head, and the air between it and the body.
const HEAD: i64 = 28 * U;
const NECK: i64 = 4 * U;
/// How far a person's shoulders reach in from each side, and down.
const SHOULDER: (i64, i64) = (36 * U, 16 * U);
/// The round of the two lower corners of a person's body.
const HIP: i64 = 6 * U;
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
    /// Four points: a decision.
    Diamond,
    /// Flat above and below, round at both ends.
    Pill,
    /// An ellipse.
    Oval,
    /// A round box.
    Circle,
    /// A head over a body.
    Person,
    /// Lobes on a flat foot: somebody else's machines.
    Cloud,
    /// Only the words: nothing is drawn round them or under them.
    Text,
}

/// Every shape by the name a figure and a kit write.
const NAMES: [(&str, BoxShape); 12] = [
    ("rectangle", BoxShape::Rectangle),
    ("cylinder", BoxShape::Cylinder),
    ("document", BoxShape::Document),
    ("hexagon", BoxShape::Hexagon),
    ("queue", BoxShape::Queue),
    ("diamond", BoxShape::Diamond),
    ("pill", BoxShape::Pill),
    ("oval", BoxShape::Oval),
    ("circle", BoxShape::Circle),
    ("person", BoxShape::Person),
    ("cloud", BoxShape::Cloud),
    ("text", BoxShape::Text),
];

/// Words people write for a shape that are not its name. They are suggested, never read as it.
const MEANT: [(&str, BoxShape); 11] = [
    ("database", BoxShape::Cylinder),
    ("db", BoxShape::Cylinder),
    ("ellipse", BoxShape::Oval),
    ("rhombus", BoxShape::Diamond),
    ("decision", BoxShape::Diamond),
    ("actor", BoxShape::Person),
    ("user", BoxShape::Person),
    ("stadium", BoxShape::Pill),
    ("caption", BoxShape::Text),
    ("footnote", BoxShape::Text),
    ("none", BoxShape::Text),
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
    /// Only there, at one point on the side: one line.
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

fn twice(a: i64) -> i64 {
    plus(a, a)
}

/// Half of a length, rounded up.
fn half_up(a: i64) -> i64 {
    plus(a, 1) >> 1
}

/// The square of a length, which may need more than 64 bits.
fn square(a: i64) -> u128 {
    let a = u128::from(a.max(0).unsigned_abs());
    a.saturating_mul(a)
}

/// `a` times the square root of two, rounded up.
fn root_two(a: i64) -> i64 {
    plus(a.saturating_mul(46341), 32767) >> 15
}

/// The diameter of the least circle round a `w` by `h` rectangle, rounded up.
fn diagonal(w: i64, h: i64) -> i64 {
    let sum = square(w).saturating_add(square(h));
    let root = sum.isqrt();
    let up = u128::from(root.saturating_mul(root) < sum);
    i64::try_from(root.saturating_add(up)).unwrap_or(i64::MAX)
}

/// A quarter of an ellipse from `from` to `to` as one cubic curve, both its controls towards
/// `corner`.
pub(crate) fn quarter(from: (i64, i64), corner: (i64, i64), to: (i64, i64)) -> PathCommand {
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

    /// The least box whose outline holds a `content` wide and high rectangle at its middle,
    /// rounded up: what a box of this shape needs for words, symbol, padding and border of that
    /// size. In the sub-units of a figure.
    #[must_use]
    pub fn size(self, content: (i64, i64)) -> (i64, i64) {
        let (w, h) = content;
        match self {
            // Twice as wide as high for a short text, flatter for a long one.
            BoxShape::Diamond => (plus(w, twice(h)), plus(h, half_up(w))),
            BoxShape::Pill => (plus(w, h), h),
            BoxShape::Oval => (root_two(w), root_two(h)),
            BoxShape::Cloud => cloud::size(content),
            BoxShape::Circle => {
                let across = diagonal(w, h);
                (across, across)
            }
            BoxShape::Rectangle
            | BoxShape::Cylinder
            | BoxShape::Document
            | BoxShape::Hexagon
            | BoxShape::Queue
            | BoxShape::Person
            | BoxShape::Text => content,
        }
    }

    /// Whether the outline of a `size` box holds a `content` rectangle at its middle: for a box
    /// whose size something else decided. [`BoxShape::size`] always does.
    #[must_use]
    pub fn holds(self, size: (i64, i64), content: (i64, i64)) -> bool {
        let ((wide, tall), (w, h)) = (size, content);
        let product = |a: i64, b: i64| {
            u128::from(a.max(0).unsigned_abs()).saturating_mul(u128::from(b.max(0).unsigned_abs()))
        };
        match self {
            BoxShape::Diamond => {
                product(w, tall).saturating_add(product(h, wide)) <= product(wide, tall)
            }
            BoxShape::Oval | BoxShape::Circle => {
                let across = square(w).saturating_mul(square(tall));
                let down = square(h).saturating_mul(square(wide));
                across.saturating_add(down) <= square(wide).saturating_mul(square(tall))
            }
            BoxShape::Pill => less(wide, tall) >= w && tall >= h,
            BoxShape::Cloud => cloud::holds(size, content),
            BoxShape::Rectangle
            | BoxShape::Cylinder
            | BoxShape::Document
            | BoxShape::Hexagon
            | BoxShape::Queue
            | BoxShape::Person
            | BoxShape::Text => wide >= w && tall >= h,
        }
    }

    /// Whether a box of this shape may be made to fill more room than [`BoxShape::size`] gives
    /// it. A circle and a person keep their proportions, and a pill that grew taller would take
    /// more from its flat part. Words alone are as large as they are.
    #[must_use]
    pub fn stretches(self) -> bool {
        !matches!(
            self,
            BoxShape::Pill | BoxShape::Circle | BoxShape::Person | BoxShape::Cloud | BoxShape::Text
        )
    }

    /// How much of a box of this shape stands above its body: a person's head. The body is
    /// seated on the middle of the row, and the row takes as much again below it.
    #[must_use]
    pub fn headroom(self) -> i64 {
        match self {
            BoxShape::Person => plus(HEAD, NECK),
            BoxShape::Rectangle
            | BoxShape::Cylinder
            | BoxShape::Document
            | BoxShape::Hexagon
            | BoxShape::Queue
            | BoxShape::Diamond
            | BoxShape::Pill
            | BoxShape::Oval
            | BoxShape::Circle
            | BoxShape::Cloud
            | BoxShape::Text => 0,
        }
    }

    /// Whether a box of this shape stands much higher than its words, so that its neighbours
    /// in a row are not stretched to its height.
    #[must_use]
    pub fn swells(self) -> bool {
        matches!(
            self,
            BoxShape::Diamond
                | BoxShape::Oval
                | BoxShape::Circle
                | BoxShape::Person
                | BoxShape::Cloud
        )
    }

    /// The least padding with which no text of the box can touch the outline: a kit's style of
    /// this shape has at least this.
    #[must_use]
    pub fn room(self) -> Insets {
        let two = plus(CAP, CAP);
        let (top, right, bottom, left) = match self {
            BoxShape::Rectangle | BoxShape::Text => (0, 0, 0, 0),
            BoxShape::Cylinder => (two, 0, CAP, 0),
            BoxShape::Document => (0, 0, plus(WAVE, WAVE), 0),
            BoxShape::Hexagon => (0, POINT, 0, POINT),
            BoxShape::Queue => (0, two, 0, CAP),
            // The words may stand between the shoulders, which the padding at the sides clears.
            BoxShape::Person => (plus(plus(HEAD, NECK), SHOULDER.1 >> 1), 0, 0, 0),
            // Their room is in their size.
            BoxShape::Diamond
            | BoxShape::Pill
            | BoxShape::Oval
            | BoxShape::Circle
            | BoxShape::Cloud => (0, 0, 0, 0),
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
        let end = less(y1, y0) >> 1;
        match (self, side) {
            (BoxShape::Diamond | BoxShape::Oval | BoxShape::Circle | BoxShape::Cloud, _)
            | (BoxShape::Pill, Edge::Left | Edge::Right)
            | (BoxShape::Person, Edge::Top) => middle,
            (BoxShape::Pill, Edge::Top | Edge::Bottom) => {
                let centre = mid(x0, x1);
                all(plus(x0, end).min(centre), less(x1, end).max(centre))
            }
            (BoxShape::Person, Edge::Left | Edge::Right) => {
                let from = plus(y0, plus(plus(HEAD, NECK), SHOULDER.1)).min(y1);
                // As far above the middle of the body as below it, where a line meets it.
                all(from, less(y1, SHOULDER.1).max(from))
            }
            (BoxShape::Person, Edge::Bottom) => {
                let centre = mid(x0, x1);
                all(plus(x0, HIP).min(centre), less(x1, HIP).max(centre))
            }
            (BoxShape::Rectangle | BoxShape::Text, _) | (BoxShape::Document, Edge::Top) => {
                all(low, high)
            }
            (BoxShape::Cylinder, Edge::Top | Edge::Bottom)
            | (BoxShape::Hexagon | BoxShape::Queue, Edge::Left | Edge::Right) => middle,
            (BoxShape::Cylinder, Edge::Left | Edge::Right) => all(plus(y0, CAP), less(y1, CAP)),
            (BoxShape::Document, Edge::Left | Edge::Right) => all(y0, less(y1, WAVE)),
            (BoxShape::Document, Edge::Bottom) => Span::Point(narrow(mid(x0, mid(x0, x1)))),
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

    /// As [`BoxShape::paint`], with a border that may be dashed: the inside reaches to `rect`, so
    /// that a gap shows it, and the dashes are painted over it with butt ends and round joins.
    #[must_use]
    pub fn painted(
        self,
        rect: Rect,
        unit: i32,
        fill: Rgb8,
        stroke: Option<Stroke<Rgb8>>,
        dash: Option<&Broken>,
    ) -> Vec<Shape<Rgb8>> {
        let whole = self.paint(rect, unit, fill, stroke);
        let Some(broken) = dash.filter(|_| stroke.is_some()) else {
            return whole;
        };
        let mut shapes = self.paint(rect, unit, fill, None);
        shapes.extend(whole.into_iter().map(|shape| Shape {
            path: along(&shape.path, broken),
            fill: None,
            stroke: shape.stroke,
            round_caps: false,
            round_joins: false,
        }));
        shapes
    }

    /// The paths that draw the shape in `rect`: its inside and border, both inside `rect`, and
    /// any line within it. A rectangle has none, since it is drawn as a rectangle, and nor have
    /// words alone. `unit` is one unit of the figure in the sub-units of `rect`, which snapping
    /// changes.
    #[must_use]
    pub fn paint(
        self,
        rect: Rect,
        unit: i32,
        fill: Rgb8,
        stroke: Option<Stroke<Rgb8>>,
    ) -> Vec<Shape<Rgb8>> {
        let sized = |length: i64| length.saturating_mul(i64::from(unit)) >> 10;
        // The border is centred on a path half its width, rounded up, inside the box. Its joins
        // are round in both writers, so no corner, however sharp, inks further than that.
        let inset = stroke.map_or(0, |s| i64::from(s.width).saturating_add(1) >> 1);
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
            BoxShape::Rectangle | BoxShape::Text => return Vec::new(),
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
            BoxShape::Diamond => (
                vec![
                    from(x0, ym),
                    to(xm, y0),
                    to(x1, ym),
                    to(xm, y1),
                    PathCommand::Close,
                ],
                Vec::new(),
            ),
            BoxShape::Oval | BoxShape::Circle => (
                vec![
                    from(x0, ym),
                    quarter((x0, ym), (x0, y0), (xm, y0)),
                    quarter((xm, y0), (x1, y0), (x1, ym)),
                    quarter((x1, ym), (x1, y1), (xm, y1)),
                    quarter((xm, y1), (x0, y1), (x0, ym)),
                    PathCommand::Close,
                ],
                Vec::new(),
            ),
            BoxShape::Cloud => (cloud::outline(x0, y0, x1, y1), Vec::new()),
            BoxShape::Pill => {
                let end = (tall >> 1).min(wide >> 1);
                let (left, right) = (plus(x0, end), less(x1, end));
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
                    Vec::new(),
                )
            }
            BoxShape::Person => {
                let head = sized(HEAD).min(wide).min(tall >> 1);
                let radius = head >> 1;
                let (left, right) = (less(xm, radius), plus(xm, radius));
                let chin = plus(y0, head);
                let waist = mid(y0, chin);
                let neck = plus(chin, sized(NECK)).min(y1);
                let across = sized(SHOULDER.0).min(wide >> 1);
                let shoulder = plus(neck, sized(SHOULDER.1)).min(y1);
                let hip = sized(HIP).min(wide >> 2).min(tall >> 3);
                let base = less(y1, hip);
                // The head and the body, each begun and ended where they are nearest.
                (
                    vec![
                        from(xm, chin),
                        quarter((xm, chin), (left, chin), (left, waist)),
                        quarter((left, waist), (left, y0), (xm, y0)),
                        quarter((xm, y0), (right, y0), (right, waist)),
                        quarter((right, waist), (right, chin), (xm, chin)),
                        PathCommand::Close,
                        from(xm, neck),
                        to(less(x1, across), neck),
                        quarter((less(x1, across), neck), (x1, neck), (x1, shoulder)),
                        to(x1, base),
                        quarter((x1, base), (x1, y1), (less(x1, hip), y1)),
                        to(plus(x0, hip), y1),
                        quarter((plus(x0, hip), y1), (x0, y1), (x0, base)),
                        to(x0, shoulder),
                        quarter((x0, shoulder), (x0, neck), (plus(x0, across), neck)),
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
            round_caps: false,
            round_joins: false,
        }];
        if let Some(stroke) = stroke.filter(|_| !rim.is_empty()) {
            shapes.push(Shape {
                path: rim,
                fill: None,
                stroke: Some(stroke),
                round_caps: false,
                round_joins: false,
            });
        }
        shapes
    }
}
