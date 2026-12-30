//! What draws an outline: its inside and border, and any line within it.

use tympan_kernel::Rect;

use crate::border::{Broken, along};
use crate::cloud;
use crate::geom::PathCommand;
use crate::kit::{Paint, Rgb8, Shape, Stroke};

use super::{BoxShape, CAP, EMBLEM, EMBLEM_TOP, POINT, WAVE, less, mid, plus, point, quarter};

impl BoxShape {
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
