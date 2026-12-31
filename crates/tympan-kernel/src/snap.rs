//! Pixel snapping: where the coordinates of one export size land on whole device pixels (the
//! export RFC, "Snapping"; the theorems are T5 of the kernel RFC).
//!
//! An export shows a canvas `W` sub-units wide on `P` device pixels. A coordinate `c` lands on
//! pixel `round(c * P / W)`, ties upward, computed with integers. The rounding is one
//! non-decreasing function applied to every coordinate, so order and equality survive it.
//!
//! Results that do not fit `i32` saturate. For an admitted coordinate that takes a canvas
//! narrower than 32 pixels' worth of sub-units (`W` under `P / 16`), which no figure has.

use alloc::vec::Vec;

use crate::SCALE_LIMIT;
use crate::check::is_ancestor;
use crate::geom::{self, Rect};
use crate::scene::{Admitted, Allow, Item, Role, Scene, same_index};

/// `P` device pixels across a canvas `W` sub-units wide, both positive.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ratio {
    pixels: i64,
    width: i64,
}

/// The ratio of an export `pixels` device pixels wide of a canvas `canvas_width` sub-units wide,
/// or `None` unless both are positive and `pixels` is at most [`SCALE_LIMIT`].
#[must_use]
pub fn ratio(pixels: i32, canvas_width: i32) -> Option<Ratio> {
    let across = i64::from(pixels);
    let width = i64::from(canvas_width);
    if across > 0 && width > 0 && across <= SCALE_LIMIT {
        Some(Ratio {
            pixels: across,
            width,
        })
    } else {
        None
    }
}

/// The pixel a coordinate lands on: `round(c * P / W)`, ties upward.
#[must_use]
pub fn snap(c: i32, r: &Ratio) -> i32 {
    // floor((2 c P + W) / (2 W))
    let scaled = times(times(i64::from(c), r.pixels), 2);
    narrow(floor_div(scaled.saturating_add(r.width), times(r.width, 2)))
}

/// The whole-pixel width of a stroke `w` sub-units wide: `round(w * P / W)`, but at least one
/// pixel. A width of zero or less is no stroke, and stays zero.
#[must_use]
pub fn snap_width(w: i32, r: &Ratio) -> i32 {
    if w <= 0 {
        0
    } else {
        let pixels = snap(w, r);
        if pixels < 1 { 1 } else { pixels }
    }
}

/// A rectangle with each edge snapped. The result is never inverted; a rectangle narrower than
/// a pixel may come out without area.
#[must_use]
pub fn snap_rect(rect: &Rect, r: &Ratio) -> Rect {
    let x0 = snap(rect.x0, r);
    let y0 = snap(rect.y0, r);
    let x1 = snap(rect.x1, r);
    let y1 = snap(rect.y1, r);
    Rect {
        x0,
        y0,
        x1: if x1 < x0 { x0 } else { x1 },
        y1: if y1 < y0 { y0 } else { y1 },
    }
}

/// The pixels a stroke covers across its line, as `[low, high)`: [`snap_width`] of them, placed
/// nearest to where the stroke of that many pixels centred on `centre` would lie, ties upward.
#[must_use]
pub fn snap_span(centre: i32, width: i32, r: &Ratio) -> (i32, i32) {
    let pixels = snap_width(width, r);
    // floor((2 c P - n W + W) / (2 W)), which is round(c P / W - n / 2)
    let scaled = times(times(i64::from(centre), r.pixels), 2);
    let shift = times(i64::from(pixels), r.width);
    let low = narrow(floor_div(
        scaled.saturating_sub(shift).saturating_add(r.width),
        times(r.width, 2),
    ));
    // `pixels` is not negative, so the difference cannot overflow.
    let last = i32::MAX.saturating_sub(pixels);
    let low = if low > last { last } else { low };
    (low, low.saturating_add(pixels))
}

/// `n / d` rounded down, for a positive `d`; zero for a zero `d`, which no [`Ratio`] gives.
pub(crate) fn floor_div(n: i64, d: i64) -> i64 {
    match n.checked_div(d) {
        Some(quotient) => match n.checked_rem(d) {
            Some(rest) => {
                if rest < 0 {
                    quotient.saturating_sub(1)
                } else {
                    quotient
                }
            }
            None => 0,
        },
        None => 0,
    }
}

/// The nearest `i32`. The translation models no signed `try_from` and the kernel casts nothing,
/// so a value in range is read from its low four bytes, which hold it exactly.
pub(crate) fn narrow(v: i64) -> i32 {
    if v > i64::from(i32::MAX) {
        i32::MAX
    } else if v < i64::from(i32::MIN) {
        i32::MIN
    } else {
        let [a, b, c, d, _, _, _, _] = v.to_le_bytes();
        i32::from_le_bytes([a, b, c, d])
    }
}

/// `a * b`. Both factors are magnitudes below `2^32` wherever it is called, so the product fits;
/// the other arm is never reached.
pub(crate) fn times(a: i64, b: i64) -> i64 {
    if let Some(product) = a.checked_mul(b) {
        return product;
    }
    0
}

/// Pairs of foreign boxes or labels that were parted (or both labels) in `before` and touch or
/// overlap in `on_grid`, unless an exception of `before` names the pair. Empty when the two
/// scenes differ in item count.
#[must_use]
pub fn check_merged(before: &Admitted, on_grid: &Admitted) -> Vec<(usize, usize)> {
    let was = before.scene();
    let now = on_grid.scene();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    if was.items.len() != now.items.len() {
        return pairs;
    }
    let mut i: usize = 0;
    while i < was.items.len() {
        if let Some(a) = was.items.get(i)
            && let Some(sa) = now.items.get(i)
        {
            merged_after(was, now, i, *a, *sa, &mut pairs);
        }
        i = i.saturating_add(1);
    }
    pairs
}

fn merged_after(
    was: &Scene,
    now: &Scene,
    i: usize,
    a: Item,
    sa: Item,
    out: &mut Vec<(usize, usize)>,
) {
    let mut j = i.saturating_add(1);
    while j < was.items.len() {
        if let Some(b) = was.items.get(j)
            && let Some(sb) = now.items.get(j)
            && was_apart(a, *b)
            && now_merged(sa, *sb)
            && must_part(was, i, a, j, *b)
            && !pair_excused(was, i, j)
        {
            out.push((i, j));
        }
        j = j.saturating_add(1);
    }
}

fn was_apart(a: Item, b: Item) -> bool {
    if geom::gap_x(a.rect, b.rect) > 0 || geom::gap_y(a.rect, b.rect) > 0 {
        true
    } else {
        a.role == Role::Label && b.role == Role::Label
    }
}

fn now_merged(a: Item, b: Item) -> bool {
    geom::gap_x(a.rect, b.rect) <= 0 && geom::gap_y(a.rect, b.rect) <= 0
}

fn must_part(whole: &Scene, i: usize, a: Item, j: usize, b: Item) -> bool {
    match (a.role, b.role) {
        (Role::Box, Role::Box) | (Role::Box, Role::Label) => !is_ancestor(whole, i, j),
        (Role::Label, Role::Box) => !is_ancestor(whole, j, i),
        (Role::Label, Role::Label) => true,
        (Role::Segment | Role::Mark | Role::Curve, _)
        | (_, Role::Segment | Role::Mark | Role::Curve) => false,
    }
}

fn pair_excused(whole: &Scene, i: usize, j: usize) -> bool {
    let mut k: usize = 0;
    while k < whole.allows.len() {
        if let Some(allow) = whole.allows.get(k)
            && names_pair(*allow, i, j)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

fn names_pair(allow: Allow, i: usize, j: usize) -> bool {
    if allow.a == i && same_index(allow.b, Some(j)) {
        true
    } else {
        allow.a == j && same_index(allow.b, Some(i))
    }
}
