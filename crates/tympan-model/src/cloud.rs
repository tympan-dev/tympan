//! The outline of a cloud: circular arcs on a flat foot, each radius a fixed share of the
//! height. Two round ends stand on the foot, a large lobe stands on the middle with a smaller
//! one to its right, and a cloud wide for its height has one more lobe to the left.
//!
//! Lengths are sub-units of a figure, and `H` below is the height.

use crate::geom::{PathCommand, Point};

/// One, in the fixed point of this module.
const ONE: i64 = 1 << 16;
/// The greatest height a cloud grows to for long words before it grows wider instead.
const TALLEST: i64 = 96 * 1024;
/// The most a cloud grows above twice its content height for wide words.
const EXTRA_HEIGHT: i64 = 16 * 1024;

/// A share of the height, in 1024ths.
const fn share(tall: i64, parts: i64) -> i64 {
    tall.saturating_mul(parts) >> 10
}

/// The round of the two ends at the foot: half the height, so that they are level with the
/// middle at the sides.
const END: i64 = 512;
/// The upper round of the left and of the right end.
const LEFT: i64 = 307;
const RIGHT: i64 = 246;
/// The large lobe, whose top is the top of the cloud.
const LARGE: i64 = 471;
/// The smaller lobe: its round, how far its top is below the cloud's, and how far right of the
/// middle it stands.
const SMALL: i64 = 276;
const SMALL_TOP: i64 = 113;
const SMALL_ASIDE: i64 = 432;
/// The one more lobe of a wide cloud, and how much wider than usual a cloud is that has it.
const EXTRA: i64 = 430;
const EXTRA_MIDDLE: i64 = 532;
const EXTRA_FROM: i64 = 205;

/// The width of a cloud of a usual shape: about 1.7 times its height.
#[must_use]
pub fn usual(tall: i64) -> i64 {
    share(tall.saturating_add(1), 1741)
}

/// The greatest width of a cloud of a height: about 2.6 times it.
#[must_use]
pub fn widest(tall: i64) -> i64 {
    share(tall, 2662)
}

/// The height of the usual cloud `wide` across.
#[must_use]
pub fn tall_for_usual(wide: i64) -> i64 {
    scaled(wide, 1024, 1741)
}

/// The height below which a cloud `wide` across would be wider than [`widest`].
#[must_use]
pub fn tall_for_widest(wide: i64) -> i64 {
    scaled(wide, 1024, 2662)
}

/// The least width of a cloud `tall` high whose inside holds words `words` wide.
#[must_use]
pub fn width(tall: i64, words: i64) -> i64 {
    usual(tall).max(words.saturating_add(share(tall.saturating_add(1), 461)))
}

/// The size of a cloud whose inside, the middle half of its height, holds a `w` by `h`
/// rectangle. It grows higher with its words up to a point and then only wider; a width over
/// [`widest`] says that the words are too long for one line.
#[must_use]
pub fn size((w, h): (i64, i64)) -> (i64, i64) {
    let least = h.saturating_mul(2);
    // Four fifths of the words' width, rounded up: a usual cloud holds them, capped at
    // 2 * h + 16 units so wide labels do not balloon height.
    let for_words = w.saturating_mul(13108).saturating_add(16383) >> 14;
    let cap = least.saturating_add(EXTRA_HEIGHT).min(least.max(TALLEST));
    let tall = least.max(for_words).min(cap);
    (width(tall, w), tall)
}

/// Whether the inside of a `wide` by `tall` cloud holds a `w` by `h` rectangle.
#[must_use]
pub fn holds((wide, tall): (i64, i64), (w, h): (i64, i64)) -> bool {
    h.saturating_mul(2) <= tall && wide >= width(tall, w)
}

#[derive(Clone, Copy)]
struct Circle {
    x: i64,
    y: i64,
    r: i64,
}

fn root(a: i128) -> i64 {
    i64::try_from(a.max(0).isqrt()).unwrap_or(i64::MAX)
}

fn times(a: i64, b: i64) -> i128 {
    i128::from(a).saturating_mul(i128::from(b))
}

/// `a` times `b` over `by`.
fn scaled(a: i64, b: i64, by: i64) -> i64 {
    let value = times(a, b).checked_div(i128::from(by)).unwrap_or(0);
    i64::try_from(value).unwrap_or(0)
}

/// Where two circles that cross, `left` the one to the left, meet above.
fn notch(left: Circle, right: Circle) -> (i64, i64) {
    let (dx, dy) = (
        right.x.saturating_sub(left.x),
        right.y.saturating_sub(left.y),
    );
    let apart = root(times(dx, dx).saturating_add(times(dy, dy))).max(1);
    let squares = times(left.r, left.r)
        .saturating_sub(times(right.r, right.r))
        .saturating_add(times(apart, apart));
    let along = squares
        .checked_div(i128::from(apart).saturating_mul(2))
        .and_then(|v| i64::try_from(v).ok())
        .unwrap_or(0);
    let off = root(times(left.r, left.r).saturating_sub(times(along, along)));
    (
        left.x
            .saturating_add(scaled(along, dx, apart))
            .saturating_add(scaled(off, dy, apart)),
        left.y
            .saturating_add(scaled(along, dy, apart))
            .saturating_sub(scaled(off, dx, apart)),
    )
}

fn point((x, y): (i64, i64)) -> Point {
    let narrow = |v: i64| i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX });
    Point {
        x: narrow(x),
        y: narrow(y),
    }
}

/// The arc of `circle` from `from` to `to`, under half a turn, going over the top towards the
/// left, as cubic curves of no more than a quarter turn each.
fn arc(path: &mut Vec<PathCommand>, circle: Circle, from: (i64, i64), to: (i64, i64)) {
    let ray = |p: (i64, i64)| (p.0.saturating_sub(circle.x), p.1.saturating_sub(circle.y));
    let (u, v) = (ray(from), ray(to));
    let dot = times(u.0, v.0).saturating_add(times(u.1, v.1));
    if dot < -4 {
        let sum = (u.0.saturating_add(v.0), u.1.saturating_add(v.1));
        let length = root(times(sum.0, sum.0).saturating_add(times(sum.1, sum.1))).max(1);
        let middle = (
            circle.x.saturating_add(scaled(sum.0, circle.r, length)),
            circle.y.saturating_add(scaled(sum.1, circle.r, length)),
        );
        arc(path, circle, from, middle);
        arc(path, circle, middle, to);
        return;
    }
    // The controls stand along the tangents, four thirds of the tangent of a quarter of the
    // angle times the radius away.
    let cosine = dot
        .saturating_mul(i128::from(ONE))
        .checked_div(times(circle.r, circle.r).max(1))
        .and_then(|v| i64::try_from(v).ok())
        .unwrap_or(ONE)
        .clamp(0, ONE);
    let half_cosine = root(i128::from(ONE.saturating_add(cosine)) << 15);
    let half_sine = root(i128::from(ONE.saturating_sub(cosine)) << 15);
    let quarter = scaled(half_sine, ONE, ONE.saturating_add(half_cosine));
    let reach = scaled(quarter, 4, 3);
    let tangent = |r: (i64, i64)| (scaled(r.1, reach, ONE), scaled(r.0, reach, ONE));
    let (first, last) = (tangent(u), tangent(v));
    path.push(PathCommand::CubicTo(
        point((
            from.0.saturating_add(first.0),
            from.1.saturating_sub(first.1),
        )),
        point((to.0.saturating_sub(last.0), to.1.saturating_add(last.1))),
        point(to),
    ));
}

/// The outline of the cloud in the rectangle from `(x0, y0)` to `(x1, y1)`.
#[must_use]
pub(crate) fn outline(x0: i64, y0: i64, x1: i64, y1: i64) -> Vec<PathCommand> {
    let tall = y1.saturating_sub(y0).max(0);
    let wide = x1.saturating_sub(x0).max(0);
    let xm = x0.saturating_add(x1) >> 1;
    let ym = y0.saturating_add(y1) >> 1;
    let more = wide.saturating_sub(usual(tall)).max(0);
    let at = |x: i64, down: i64, r: i64| Circle {
        x,
        y: y0.saturating_add(share(tall, down)),
        r: share(tall, r),
    };
    let end = share(tall, END);
    let foot = (x0.saturating_add(end), x1.saturating_sub(end));
    let wider = more > share(tall, EXTRA_FROM);
    // A cloud a little wider than usual swells its left end; a much wider one gets a lobe.
    let left_r = share(tall, LEFT).saturating_add(if wider { 0 } else { more >> 2 });
    let left = Circle {
        x: x0.saturating_add(left_r),
        y: ym,
        r: left_r,
    };
    // A wide cloud's right lobes swell, so that the notches between them stay high.
    let right_r = share(tall, RIGHT).saturating_add(more >> 4);
    let right = Circle {
        x: x1.saturating_sub(right_r),
        y: ym,
        r: right_r,
    };
    let large = at(xm, LARGE, LARGE);
    let small_r = share(tall, SMALL).saturating_add(more >> 3);
    let small = Circle {
        x: xm
            .saturating_add(share(tall, SMALL_ASIDE))
            .saturating_add(more >> 2),
        y: y0
            .saturating_add(share(tall, SMALL_TOP))
            .saturating_add(small_r),
        r: small_r,
    };
    let extra = wider.then(|| at(left.x.saturating_add(xm) >> 1, EXTRA_MIDDLE, EXTRA));

    let mut path = vec![
        PathCommand::MoveTo(point((foot.0, y1))),
        PathCommand::LineTo(point((foot.1, y1))),
    ];
    let under = |x: i64| Circle { x, y: ym, r: end };
    arc(&mut path, under(foot.1), (foot.1, y1), (x1, ym));
    let first = notch(small, right);
    arc(&mut path, right, (x1, ym), first);
    let second = notch(large, small);
    arc(&mut path, small, first, second);
    // The large lobe is drawn to its top and from it, so that a point of the path stands there.
    let top = (large.x, y0);
    arc(&mut path, large, second, top);
    match extra {
        Some(extra) => {
            let third = notch(extra, large);
            arc(&mut path, large, top, third);
            let fourth = notch(left, extra);
            arc(&mut path, extra, third, fourth);
            arc(&mut path, left, fourth, (x0, ym));
        }
        None => {
            let third = notch(left, large);
            arc(&mut path, large, top, third);
            arc(&mut path, left, third, (x0, ym));
        }
    }
    arc(&mut path, under(foot.0), (x0, ym), (foot.0, y1));
    path.push(PathCommand::Close);
    path
}

#[cfg(test)]
mod tests {
    use super::{holds, outline, size};
    use crate::geom::PathCommand;

    /// The outline as a polygon, its curves followed in sixteenths.
    fn polygon(path: &[PathCommand]) -> Vec<(f64, f64)> {
        let mut points: Vec<(f64, f64)> = Vec::new();
        for command in path {
            match *command {
                PathCommand::MoveTo(p) | PathCommand::LineTo(p) => {
                    points.push((f64::from(p.x), f64::from(p.y)));
                }
                PathCommand::CubicTo(a, b, c) => {
                    let from = points.last().copied().unwrap_or_default();
                    for k in 1..=16 {
                        let t = f64::from(k) / 16.0;
                        let l = 1.0 - t;
                        let on = |p: f64, q: i32, r: i32, s: i32| {
                            l * l * l * p
                                + 3.0 * l * l * t * f64::from(q)
                                + 3.0 * l * t * t * f64::from(r)
                                + t * t * t * f64::from(s)
                        };
                        points.push((on(from.0, a.x, b.x, c.x), on(from.1, a.y, b.y, c.y)));
                    }
                }
                PathCommand::QuadTo(..) | PathCommand::Close => {}
            }
        }
        points
    }

    fn inside(polygon: &[(f64, f64)], (x, y): (f64, f64)) -> bool {
        let mut crossings = 0;
        for (i, &(ax, ay)) in polygon.iter().enumerate() {
            let (bx, by) = polygon[(i + 1) % polygon.len()];
            if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
                crossings += 1;
            }
        }
        crossings % 2 == 1
    }

    /// For words short and long, one line and several: the words are inside the outline, and
    /// the outline reaches the middle of each side of its rectangle and nowhere beyond it.
    #[test]
    fn the_words_are_inside_and_the_sides_are_reached() {
        for h in [20, 32, 48, 70] {
            for w in (10..400).step_by(7) {
                let words = (w * 1024, h * 1024);
                let (wide, tall) = size(words);
                if wide > super::widest(tall) {
                    continue;
                }
                assert!(holds((wide, tall), words), "{w} by {h}");
                let shape = polygon(&outline(0, 0, wide, tall));
                let (wide, tall) = (wide as f64, tall as f64);
                let (w, h) = (words.0 as f64, words.1 as f64);
                for k in 0..=20 {
                    let t = f64::from(k) / 20.0 - 0.5;
                    for at in [
                        (wide / 2.0 + t * w, (tall - h) / 2.0),
                        (wide / 2.0 + t * w, (tall + h) / 2.0),
                        ((wide - w) / 2.0, tall / 2.0 + t * h),
                        ((wide + w) / 2.0, tall / 2.0 + t * h),
                    ] {
                        assert!(inside(&shape, at), "{words:?} {at:?} in {wide} by {tall}");
                    }
                }
                // A unit inside the middle of each side, and on the line there.
                for at in [
                    (wide / 2.0, 1024.0),
                    (wide / 2.0, tall - 1024.0),
                    (1024.0, tall / 2.0),
                    (wide - 1024.0, tall / 2.0),
                ] {
                    assert!(inside(&shape, at), "{words:?} {at:?} in {wide} by {tall}");
                }
                for &(x, y) in &shape {
                    assert!(x > -512.0 && x < wide + 512.0, "{words:?}: x {x} of {wide}");
                    assert!(y > -512.0 && y < tall + 512.0, "{words:?}: y {y} of {tall}");
                }
            }
        }
    }
}
