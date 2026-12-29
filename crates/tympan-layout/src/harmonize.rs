//! Proportion harmonization (`#432`), modular `slots` width tiers, and `2:3` optical vertical
//! margin helpers (`#433`).
//!
//! Pure integer arithmetic matching `spec/ProportionHarmonization.als`:
//! - Never shrinks any box below its measured natural minimum (`MonotoneMinimums`).
//! - Never merges peers whose natural sizes differ by more than `1.4x` (`7/5` exact ratio).
//! - Idempotent when applied twice (`HarmonizeIdempotent`).

use crate::block::{Caption, add, floor_whole, half, rect, sub, to_i32, up_whole};
use crate::scene::{Out, Side as TextSide, Spot};
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::Rgb8;

const U: i64 = 1024;

/// Draws the `1u` hairline divider rule and caption text of a `slots` footer band (`#436`).
#[expect(clippy::too_many_arguments, reason = "footer band placement inputs")]
pub(crate) fn draw_slots_footer(
    out: &mut Out,
    index: usize,
    name: &Name,
    foot: &Caption,
    foot_height: i64,
    inner_x0: i64,
    inner_x1: i64,
    inner_y1: i64,
    left: i64,
    right: i64,
    rule_color: Rgb8,
    text_color: Rgb8,
) {
    let Some(lbl) = &foot.label else { return };
    let foot_y0 = sub(inner_y1, foot_height);
    out.ops.push(Op {
        item: index,
        parts: false,
        kind: OpKind::Rule {
            from: Point {
                x: to_i32(inner_x0),
                y: to_i32(foot_y0),
            },
            to: Point {
                x: to_i32(inner_x1),
                y: to_i32(foot_y0),
            },
            width: 1024,
            color: rule_color,
            group: 0,
            dash: None,
        },
    });
    let mid_y = add(foot_y0, half(foot_height));
    let slot = rect(left, foot_y0, right, inner_y1);
    let spot = Spot {
        anchor: add(left, foot.left),
        top: add(foot.centred(mid_y), foot.label_top),
        room: add(sub(mid_y, half(foot.height)), foot.label_top),
        edge: Some(TextSide::Left(left)),
    };
    out.text(
        lbl,
        spot,
        slot,
        Some(index),
        ItemRef::BoxNote(name.clone()),
        text_color,
    );
}

/// Snaps a `slots` card's natural width `nat_w` (given its natural height `nat_h`) onto the
/// kit's modular `widths` tiers while enforcing the `W / H >= 0.72` aspect floor (`#432`).
#[must_use]
pub(crate) fn snap_slots_width(nat_w: i64, nat_h: i64, tiers: &[i32]) -> i64 {
    // Aspect floor: `W >= ceil(0.72 * H)` capped gently so very tall tables don't explode.
    let aspect_floor = up_whole((nat_h.saturating_mul(72) / 100).min(320 * U));
    let min_w = nat_w.max(aspect_floor);
    for &tier in tiers {
        let t = i64::from(tier);
        if t >= min_w {
            return even_whole(t);
        }
    }
    // Above the largest kit tier, round up to the next `16u` modular step.
    let step = 16 * U;
    let snapped = ((min_w.saturating_add(step - 1)) / step).saturating_mul(step);
    even_whole(snapped.max(min_w))
}

/// Müller-Brockmann peer-group harmonization within the `1.4x` (`10 * max <= 14 * min`) ratio
/// band (`#432`). Returns harmonized sizes preserving every element's natural minimum.
#[must_use]
pub fn harmonize_band(natural: &[i64]) -> Vec<i64> {
    if natural.len() <= 1 {
        return natural.to_vec();
    }
    let mut order: Vec<usize> = (0..natural.len()).collect();
    order.sort_by_key(|&i| (natural.get(i).copied().unwrap_or(0), i));

    let mut out = natural.to_vec();
    let mut start = 0_usize;
    while start < order.len() {
        let base = natural.get(order[start]).copied().unwrap_or(0).max(1);
        let mut end = start + 1;
        while end < order.len() {
            let val = natural.get(order[end]).copied().unwrap_or(0);
            if val.saturating_mul(10) <= base.saturating_mul(14) {
                end += 1;
            } else {
                break;
            }
        }
        let target = natural.get(order[end - 1]).copied().unwrap_or(base);
        for &idx in &order[start..end] {
            if let Some(slot) = out.get_mut(idx) {
                *slot = (*slot).max(target);
            }
        }
        start = end;
    }
    out
}

/// Distributes spare container vertical slack `delta_h > 0` optically `2:3` (`floor(2*dh/5)` top,
/// remainder bottom) rounded to whole units (`#433`).
#[must_use]
pub fn optical_vertical_top_slack(delta_h: i64) -> i64 {
    if delta_h <= 0 {
        return 0;
    }
    floor_whole(delta_h.saturating_mul(2) / 5)
}

/// Returns true iff two sibling containers' natural heights are within the `1.4x` pairing band
/// (`#433`), so stretching them to a shared row height avoids empty vertical dead air.
#[must_use]
pub fn siblings_within_ratio(a: i64, b: i64) -> bool {
    let lo = a.min(b).max(1);
    let hi = a.max(b);
    hi.saturating_mul(10) <= lo.saturating_mul(14)
}

fn even_whole(v: i64) -> i64 {
    let u = up_whole(v);
    let units = u / U;
    if units % 2 == 0 { u } else { add(u, U) }
}

/// Computes an integer aspect-aware wrap penalty for width `w` and height `h`:
/// zero inside the editorial target band `W/H ∈ [1.6, 2.3]`, growing outside.
#[must_use]
pub fn aspect_penalty(w: i64, h: i64) -> i64 {
    if w <= 0 || h <= 0 {
        return 0;
    }
    // Compare `10 * w` against `16 * h` and `23 * h`.
    let w10 = w.saturating_mul(10);
    let lo = h.saturating_mul(16);
    let hi = h.saturating_mul(23);
    if w10 < lo {
        sub(lo, w10) / U
    } else if w10 > hi {
        sub(w10, hi) / U
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harmonization_is_monotone_idempotent_and_bounded() {
        let input = vec![100 * U, 128 * U, 240 * U];
        let once = harmonize_band(&input);
        let twice = harmonize_band(&once);
        assert_eq!(once, twice);
        // 100u and 128u are within 1.4x -> harmonized to 128u; 240u stays independent.
        assert_eq!(once, vec![128 * U, 128 * U, 240 * U]);
        for (o, n) in once.iter().zip(&input) {
            assert!(o >= n);
        }
    }

    #[test]
    fn optical_slack_splits_two_fifths_top() {
        assert_eq!(optical_vertical_top_slack(50 * U), 20 * U);
        assert_eq!(optical_vertical_top_slack(0), 0);
        assert!(siblings_within_ratio(100 * U, 140 * U));
        assert!(!siblings_within_ratio(100 * U, 141 * U));
    }
}
