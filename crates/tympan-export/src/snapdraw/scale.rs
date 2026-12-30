//! How one export size maps the drawing's lengths.

use tympan_kernel::snap::{Ratio, ratio, snap, snap_rect, snap_width};
use tympan_model::drawing::Dash;
use tympan_model::geom::{Point, Rect};

use super::{ExportError, PIXEL, size};

/// How one export size maps the drawing's lengths.
#[derive(Clone, Copy)]
pub(super) struct Scale {
    pub(super) ratio: Ratio,
    pixels: i32,
    canvas: i32,
}

impl Scale {
    pub(super) fn new(canvas: i32, height: i32, pixels: i32) -> Result<Scale, ExportError> {
        size(canvas, height, u64::try_from(pixels).unwrap_or(0))?;
        let ratio = ratio(pixels, canvas).ok_or(ExportError::TooSmall)?;
        Ok(Scale {
            ratio,
            pixels,
            canvas,
        })
    }

    /// The pixel edge a coordinate lands on, in units of the snapped drawing.
    pub(super) fn edge(&self, c: i32) -> i32 {
        snap(c, &self.ratio).saturating_mul(PIXEL)
    }

    pub(super) fn corner(&self, p: Point) -> Point {
        Point {
            x: self.edge(p.x),
            y: self.edge(p.y),
        }
    }

    pub(super) fn rect(&self, r: Rect) -> Rect {
        let pixels = snap_rect(&r, &self.ratio);
        Rect {
            x0: pixels.x0.saturating_mul(PIXEL),
            y0: pixels.y0.saturating_mul(PIXEL),
            x1: pixels.x1.saturating_mul(PIXEL),
            y1: pixels.y1.saturating_mul(PIXEL),
        }
    }

    /// A stroke's width: whole pixels, at least one.
    pub(super) fn stroke(&self, width: i32) -> i32 {
        snap_width(width, &self.ratio).saturating_mul(PIXEL)
    }

    /// A dash and its gap: whole pixels each, at least one, with ends on pixel edges.
    pub(super) fn dash(&self, dash: Dash) -> Dash {
        Dash {
            on: self.stroke(dash.on),
            off: self.stroke(dash.off),
            grid: PIXEL,
        }
    }

    /// A radius: whole pixels, at least one if there was one.
    pub(super) fn radius(&self, radius: i32) -> i32 {
        self.stroke(radius)
    }

    /// `v * num / den` rounded down, saturating, for a positive `den`.
    pub(super) fn scaled(v: i32, num: i128, den: i128) -> i32 {
        let product = i128::from(v).saturating_mul(num);
        let quotient = product.checked_div_euclid(den).unwrap_or(0);
        i32::try_from(quotient).unwrap_or(if quotient < 0 { i32::MIN } else { i32::MAX })
    }

    /// The units of a snapped drawing in `canvas` sub-units: `pixels * 1024`.
    pub(super) fn units(&self) -> i128 {
        i128::from(self.pixels).saturating_mul(i128::from(PIXEL))
    }

    /// A length scaled exactly, to the nearest unit, ties upward.
    pub(super) fn near(&self, v: i32) -> i32 {
        let twice = self.units().saturating_mul(2);
        let canvas = i128::from(self.canvas);
        let product = i128::from(v).saturating_mul(twice).saturating_add(canvas);
        let quotient = product
            .checked_div_euclid(canvas.saturating_mul(2))
            .unwrap_or(0);
        i32::try_from(quotient).unwrap_or(if quotient < 0 { i32::MIN } else { i32::MAX })
    }

    pub(super) fn near_point(&self, p: Point) -> Point {
        Point {
            x: self.near(p.x),
            y: self.near(p.y),
        }
    }
}
