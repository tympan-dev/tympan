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
/// The width of a person card's head-and-shoulders emblem, and how far it sits below the border.
const EMBLEM: i64 = 20 * U;
const EMBLEM_TOP: i64 = 10 * U;
/// The least top padding a person card needs so its caption clears the bust emblem.
const EMBLEM_ROOM: i64 = 32 * U;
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
    /// it. Only rectangular-body shapes (`Rectangle`, `Cylinder`, `Document`, `Queue`) stretch
    /// when asked; polygons, ovals, clouds, pills, circles, person cards and bare text keep
    /// their own proportions.
    #[must_use]
    pub fn stretches(self) -> bool {
        matches!(
            self,
            BoxShape::Rectangle | BoxShape::Cylinder | BoxShape::Document | BoxShape::Queue
        )
    }

    /// How much of a box of this shape stands above its body. Every shape now seats its whole
    /// frame on the row, so this is zero.
    #[must_use]
    pub fn headroom(self) -> i64 {
        let _ = self;
        0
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
            // Room in the upper band for the centred 20-unit bust emblem above the caption.
            BoxShape::Person => (EMBLEM_ROOM, 0, 0, 0),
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
            | (BoxShape::Pill, Edge::Left | Edge::Right) => middle,
            (BoxShape::Pill, Edge::Top | Edge::Bottom) => {
                let centre = mid(x0, x1);
                all(plus(x0, end).min(centre), less(x1, end).max(centre))
            }
            (BoxShape::Rectangle | BoxShape::Person | BoxShape::Text, _)
            | (BoxShape::Document, Edge::Top) => all(low, high),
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
        radius: i32,
        fill: Rgb8,
        stroke: Option<Stroke<Rgb8>>,
        dash: Option<&Broken>,
    ) -> Vec<Shape<Rgb8>> {
        let whole = self.paint(rect, unit, radius, fill, stroke);
        let Some(broken) = dash.filter(|_| stroke.is_some()) else {
            return whole;
        };
        let mut shapes = self.paint(rect, unit, radius, fill, None);
        for (i, shape) in whole.into_iter().enumerate() {
            // A person card's inner bust emblem stays solid even when its card border is dashed.
            if self == BoxShape::Person && i > 0 {
                shapes.push(shape);
            } else {
                shapes.push(Shape {
                    path: along(&shape.path, broken),
                    fill: None,
                    stroke: shape.stroke,
                    round_caps: false,
                    round_joins: false,
                });
            }
        }
        shapes
    }

    /// The paths that draw the shape in `rect`: its inside and border, both inside `rect`, and
    /// any line within it. A rectangle has none, since it is drawn as a rectangle, and nor have
    /// words alone. `unit` is one unit of the figure in the sub-units of `rect`, which snapping
    /// changes; `radius` is the style's corner radius in the sub-units of `rect`.
    #[must_use]
    pub fn paint(
        self,
        rect: Rect,
        unit: i32,
        radius: i32,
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
                let r = less(i64::from(radius.max(0)), inset)
                    .max(0)
                    .min(wide >> 2)
                    .min(tall >> 2);
                let outline = if r > 0 {
                    vec![
                        from(plus(x0, r), y0),
                        to(less(x1, r), y0),
                        quarter((less(x1, r), y0), (x1, y0), (x1, plus(y0, r))),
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
                        to(x0, plus(y0, r)),
                        quarter((x0, plus(y0, r)), (x0, y0), (plus(x0, r), y0)),
                        PathCommand::Close,
                    ]
                } else {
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
                    ]
                };
                (outline, Vec::new())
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
                let r = less(i64::from(radius.max(0)), inset)
                    .max(0)
                    .min(wide >> 1)
                    .min(tall >> 1);
                let card = if r > 0 {
                    vec![
                        from(plus(x0, r), y0),
                        to(less(x1, r), y0),
                        quarter((less(x1, r), y0), (x1, y0), (x1, plus(y0, r))),
                        to(x1, less(y1, r)),
                        quarter((x1, less(y1, r)), (x1, y1), (less(x1, r), y1)),
                        to(plus(x0, r), y1),
                        quarter((plus(x0, r), y1), (x0, y1), (x0, less(y1, r))),
                        to(x0, plus(y0, r)),
                        quarter((x0, plus(y0, r)), (x0, y0), (plus(x0, r), y0)),
                        PathCommand::Close,
                    ]
                } else {
                    vec![
                        from(x0, y0),
                        to(x1, y0),
                        to(x1, y1),
                        to(x0, y1),
                        PathCommand::Close,
                    ]
                };
                // Centred 20-unit head-and-shoulders outline emblem in the upper band.
                let emblem = sized(EMBLEM).min(wide >> 1).min(tall >> 1);
                let emblem_h = emblem.saturating_mul(9).checked_div(10).unwrap_or(0);
                let top_pad = sized(EMBLEM_TOP).min(less(tall, emblem_h) >> 1).max(0);
                let top = plus(y0, top_pad);
                let head = emblem.saturating_mul(2).checked_div(5).unwrap_or(0);
                let hr = head >> 1;
                let chin = plus(top, head);
                let head_mid = mid(top, chin);
                let hl = less(xm, hr);
                let hright = plus(xm, hr);
                let neck = emblem.checked_div(10).unwrap_or(0);
                let sh_top = plus(chin, neck);
                let sh_bottom = plus(top, emblem_h);
                let half_w = emblem >> 1;
                let (sl, sr) = (less(xm, half_w), plus(xm, half_w));
                let bust = if hr > 0 && half_w > 0 && sh_bottom > sh_top {
                    vec![
                        from(xm, chin),
                        quarter((xm, chin), (hl, chin), (hl, head_mid)),
                        quarter((hl, head_mid), (hl, top), (xm, top)),
                        quarter((xm, top), (hright, top), (hright, head_mid)),
                        quarter((hright, head_mid), (hright, chin), (xm, chin)),
                        PathCommand::Close,
                        from(sl, sh_bottom),
                        quarter((sl, sh_bottom), (sl, sh_top), (xm, sh_top)),
                        quarter((xm, sh_top), (sr, sh_top), (sr, sh_bottom)),
                    ]
                } else {
                    Vec::new()
                };
                (card, bust)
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
            let emblem_caps = self == BoxShape::Person;
            shapes.push(Shape {
                path: rim,
                fill: None,
                stroke: Some(stroke),
                round_caps: emblem_caps,
                round_joins: emblem_caps,
            });
        }
        shapes
    }
}

#[cfg(test)]
mod tests {
    use super::{BoxShape, Edge, Span, U};
    use crate::cloud;
    use crate::geom::{PathCommand, Point};
    use crate::kit::{Rgb8, Stroke};
    use tympan_kernel::Rect;

    const INK: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };

    fn sample(path: &[PathCommand]) -> Vec<Point> {
        let mut pts = Vec::new();
        let mut cur = Point { x: 0, y: 0 };
        for &cmd in path {
            match cmd {
                PathCommand::MoveTo(p) | PathCommand::LineTo(p) => {
                    pts.push(p);
                    cur = p;
                }
                PathCommand::CubicTo(a, b, c) => {
                    for k in 1..=16_i64 {
                        let l = 16 - k;
                        let eval = |p0: i32, p1: i32, p2: i32, p3: i32| -> i32 {
                            let v = l * l * l * i64::from(p0)
                                + 3 * l * l * k * i64::from(p1)
                                + 3 * l * k * k * i64::from(p2)
                                + k * k * k * i64::from(p3);
                            i32::try_from((v + 2048) >> 12).unwrap_or(0)
                        };
                        pts.push(Point {
                            x: eval(cur.x, a.x, b.x, c.x),
                            y: eval(cur.y, a.y, b.y, c.y),
                        });
                    }
                    cur = c;
                }
                PathCommand::QuadTo(a, b) => {
                    pts.push(a);
                    pts.push(b);
                    cur = b;
                }
                PathCommand::Close => {}
            }
        }
        pts
    }

    #[test]
    fn stretches_only_for_rectangular_body_shapes() {
        for name in BoxShape::names() {
            let shape = BoxShape::from_name(name).expect("a shape");
            let expected = matches!(
                shape,
                BoxShape::Rectangle | BoxShape::Cylinder | BoxShape::Document | BoxShape::Queue
            );
            assert_eq!(shape.stretches(), expected, "{name}");
            assert_eq!(shape.headroom(), 0, "{name}");
        }
    }

    #[test]
    fn document_and_person_containment_sweep() {
        let unit = i32::try_from(U).expect("u");
        let widths = [40, 64, 96, 128, 180, 272, 420];
        let heights = [48, 64, 76, 98, 140];
        let radii = [0, 4 * unit, 8 * unit, 24 * unit, 80 * unit];
        let strokes = [unit, 2 * unit, 2560];
        for &w in &widths {
            for &h in &heights {
                let rect = Rect {
                    x0: 10 * unit,
                    y0: 20 * unit,
                    x1: (10 + w) * unit,
                    y1: (20 + h) * unit,
                };
                for &radius in &radii {
                    for &sw in &strokes {
                        let half = (sw + 1) / 2;
                        let stroke = Some(Stroke {
                            color: INK,
                            width: sw,
                        });
                        for shape in [BoxShape::Document, BoxShape::Person] {
                            let painted = shape.paint(rect, unit, radius, INK, stroke);
                            assert!(!painted.is_empty(), "{shape:?}");
                            for piece in &painted {
                                for p in sample(&piece.path) {
                                    assert!(
                                        p.x - half >= rect.x0
                                            && p.x + half <= rect.x1
                                            && p.y - half >= rect.y0
                                            && p.y + half <= rect.y1,
                                        "{shape:?} {w}x{h} r={radius} sw={sw}: {p:?} outside {rect:?}"
                                    );
                                }
                            }
                            // Person emblem sits strictly above the room reserved for the caption.
                            if shape == BoxShape::Person && h >= 64 && w >= 64 {
                                assert_eq!(painted.len(), 2, "card + bust emblem");
                                let caption_top = rect.y0 + sw + shape.room().top;
                                for p in sample(&painted[1].path) {
                                    assert!(
                                        p.y + half < caption_top,
                                        "person emblem {p:?} crosses caption top {caption_top} at {w}x{h}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        // Person card allows edges on all four sides.
        let card = Rect {
            x0: 0,
            y0: 0,
            x1: 120 * unit,
            y1: 76 * unit,
        };
        for side in [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left] {
            assert!(matches!(BoxShape::Person.span(card, side), Span::All(..)));
        }
    }

    #[test]
    fn diamond_two_to_one_and_cloud_height_cap() {
        for h in [24_i64, 36, 48, 72] {
            for w in (30_i64..=360).step_by(15) {
                let content = (w * U, h * U);
                let (dw, dh) = BoxShape::Diamond.size(content);
                assert!(BoxShape::Diamond.holds((dw, dh), content));
                // Diamond stays at 2:1 (never exceeds 2.05:1).
                assert!(dw * 100 <= dh * 205, "{w}x{h} -> {dw}x{dh}");

                let (cw, ch) = cloud::size(content);
                assert!(cloud::holds((cw, ch), content));
                assert!(
                    ch <= 2 * content.1 + 16 * U,
                    "cloud height {ch} exceeded 2*h+16 for {w}x{h}"
                );
            }
        }
    }
}
