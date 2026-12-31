//! Sub-units, the whole-unit grid and the few things done to a rectangle or a colour.

use tympan_model::geom::{Point, Rect};
use tympan_model::kit::Rgb8;

/// An empty rectangle, before the chart's box is measured.
pub(super) const NOWHERE: Rect = Rect {
    x0: 0,
    y0: 0,
    x1: 0,
    y1: 0,
};

/// Sub-units to a scene unit.
pub(super) const U: i32 = 1024;

/// The nearest whole unit from below, and from above.
pub(super) fn down(v: i32) -> i32 {
    v.div_euclid(U).saturating_mul(U)
}

pub(super) fn up(v: i32) -> i32 {
    down(v.saturating_add(U - 1))
}

pub(super) fn grown(r: Rect, by: i32) -> Rect {
    Rect {
        x0: r.x0.saturating_sub(by),
        y0: r.y0.saturating_sub(by),
        x1: r.x1.saturating_add(by),
        y1: r.y1.saturating_add(by),
    }
}

pub(super) fn overlap(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

/// How far a mark's label should keep from a line, and its leader stop short of it, on a canvas
/// `width` wide. A mark is tied to its point, so its label is often as near a line as it may be, and an export narrower than the
/// canvas must not bring the two together: rounding takes up to a pixel of the line's place and
/// of the label's, 2.1 units each drawn 400 wide.
pub(super) fn mark_air(width: i32) -> i32 {
    up(width.div_euclid(400)).saturating_add(2 * U)
}

/// Between a label and any line, where there is a choice: more than the rule asks.
/// The upright rectangle around `points`.
pub(super) fn bounds(points: &[Point]) -> Rect {
    let mut all = Rect {
        x0: i32::MAX,
        y0: i32::MAX,
        x1: i32::MIN,
        y1: i32::MIN,
    };
    for p in points {
        all = Rect {
            x0: all.x0.min(p.x),
            y0: all.y0.min(p.y),
            x1: all.x1.max(p.x),
            y1: all.y1.max(p.y),
        };
    }
    all
}

pub(super) const EASE: i32 = 2 * U;

/// `percent` of the way from `from` to `to`, channel by channel.
pub(super) fn mix(from: Rgb8, to: Rgb8, percent: u32) -> Rgb8 {
    let channel = |a: u8, b: u8| {
        let near = u32::from(a).saturating_mul(100_u32.saturating_sub(percent));
        let sum = near.saturating_add(u32::from(b).saturating_mul(percent));
        u8::try_from(sum.saturating_add(50).div_euclid(100)).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: channel(from.r, to.r),
        g: channel(from.g, to.g),
        b: channel(from.b, to.b),
    }
}

/// The stretches of `from..to` that no label stands in, `taken` being their spans.
pub(super) fn stretches(from: i32, to: i32, mut taken: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    taken.sort_unstable();
    let mut open = Vec::new();
    let mut at = from;
    for (start, end) in taken.into_iter().chain([(to, to)]) {
        let stop = start.min(to);
        if stop.saturating_sub(at) >= 6 * U {
            open.push((at, stop));
        }
        at = at.max(end);
    }
    open
}
