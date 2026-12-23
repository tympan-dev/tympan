//! Turning skrifa's path into the model's, and bounding it outward.

use skrifa::outline::OutlinePen;
use tympan_model::geom::{PathCommand, Point};
use tympan_model::text::Outline;

/// Far beyond any real coordinate in font units; a larger one means a broken font.
const LIMIT: f32 = 1_000_000.0;

/// An integral float as an integer, or `None` when it is not a plausible coordinate.
pub(crate) fn whole(value: f32) -> Option<i32> {
    // NaN fails the comparison.
    (value.abs() <= LIMIT).then(|| integral(value))
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "std has no checked float to integer conversion; the caller passes an integral value within LIMIT, which converts exactly"
)]
fn integral(value: f32) -> i32 {
    value as i32
}

/// A box in font units, y upwards.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Bounds {
    pub(crate) x_min: i64,
    pub(crate) y_min: i64,
    pub(crate) x_max: i64,
    pub(crate) y_max: i64,
}

impl Bounds {
    pub(crate) fn moved(self, x: i32, y: i32) -> Bounds {
        let (x, y) = (i64::from(x), i64::from(y));
        Bounds {
            x_min: self.x_min.saturating_add(x),
            y_min: self.y_min.saturating_add(y),
            x_max: self.x_max.saturating_add(x),
            y_max: self.y_max.saturating_add(y),
        }
    }

    pub(crate) fn grow(total: &mut Option<Bounds>, other: Bounds) {
        *total = Some(total.map_or(other, |t| Bounds {
            x_min: t.x_min.min(other.x_min),
            y_min: t.y_min.min(other.y_min),
            x_max: t.x_max.max(other.x_max),
            y_max: t.y_max.max(other.y_max),
        }));
    }
}

/// Records a path with its points rounded to the nearest font unit, and the box of the points
/// as they were before rounding, taken outward. The box therefore holds both paths.
#[derive(Default)]
pub(crate) struct Recorder {
    commands: Vec<PathCommand>,
    bounds: Option<Bounds>,
    broken: bool,
}

impl Recorder {
    /// `None` when a coordinate was not plausible.
    pub(crate) fn finish(self) -> Option<(Outline, Option<Bounds>)> {
        let outline = Outline {
            commands: self.commands,
        };
        (!self.broken).then_some((outline, self.bounds))
    }

    fn point(&mut self, x: f32, y: f32) -> Point {
        let low = whole(x.floor()).zip(whole(y.floor()));
        let high = whole(x.ceil()).zip(whole(y.ceil()));
        let near = whole(x.round()).zip(whole(y.round()));
        let (Some(low), Some(high), Some(near)) = (low, high, near) else {
            self.broken = true;
            return Point::default();
        };
        Bounds::grow(
            &mut self.bounds,
            Bounds {
                x_min: i64::from(low.0),
                y_min: i64::from(low.1),
                x_max: i64::from(high.0),
                y_max: i64::from(high.1),
            },
        );
        Point {
            x: near.0,
            y: near.1,
        }
    }
}

impl OutlinePen for Recorder {
    fn move_to(&mut self, x: f32, y: f32) {
        let end = self.point(x, y);
        self.commands.push(PathCommand::MoveTo(end));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let end = self.point(x, y);
        self.commands.push(PathCommand::LineTo(end));
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let control = self.point(cx, cy);
        let end = self.point(x, y);
        self.commands.push(PathCommand::QuadTo(control, end));
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let first = self.point(cx0, cy0);
        let second = self.point(cx1, cy1);
        let end = self.point(x, y);
        self.commands.push(PathCommand::CubicTo(first, second, end));
    }

    fn close(&mut self) {
        self.commands.push(PathCommand::Close);
    }
}
