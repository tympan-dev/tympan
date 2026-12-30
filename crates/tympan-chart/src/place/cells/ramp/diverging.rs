//! The diverging ramp: two arms about a neutral middle.

use super::{Palette, clear_dead_zone, index_at, sample_path};
use crate::place::geometry::mix;
use tympan_model::kit::{ColorRole, Rgb8};

/// The two arms of a diverging ramp: each side's samples with their arc lengths.
struct Arms {
    low: ColorRole,
    high: ColorRole,
    neutral: Rgb8,
    low_side: (Vec<Rgb8>, Vec<u64>),
    high_side: (Vec<Rgb8>, Vec<u64>),
}

impl Arms {
    fn of(palette: Palette, low: ColorRole, high: ColorRole, neutral: Rgb8) -> Arms {
        let (low_end, low_mid, high_mid, high_end) = if palette.is_dark() {
            (
                mix(low.line, low.text, 70),
                low.solid,
                high.solid,
                mix(high.line, high.text, 70),
            )
        } else {
            (
                mix(low.solid, low.text, 80),
                low.line,
                high.line,
                mix(high.solid, high.text, 80),
            )
        };
        Arms {
            low,
            high,
            neutral,
            low_side: sample_path(low_end, low_mid, neutral),
            high_side: sample_path(neutral, high_mid, high_end),
        }
    }
}

/// Builds a diverging colour ramp of `steps` buckets (2..=6) from `low` through neutral to
/// `high`, without checking separation.
pub(super) fn build_diverging_raw(
    palette: Palette,
    low: ColorRole,
    high: ColorRole,
    steps: usize,
    avoid_dead: bool,
) -> Vec<Rgb8> {
    if steps == 0 {
        return Vec::new();
    }
    let neutral = if palette.is_dark() {
        mix(palette.paper, palette.muted, 18)
    } else {
        mix(palette.paper, palette.muted, 14)
    };
    if steps == 1 {
        return vec![neutral];
    }
    let arms = Arms::of(palette, low, high, neutral);
    if steps.rem_euclid(2) == 1 {
        odd_steps(palette, &arms, steps, avoid_dead)
    } else {
        even_steps(palette, &arms, steps, avoid_dead)
    }
}

/// Odd steps: `half` steps on the low arm, neutral in the centre, `half` on the high arm.
fn odd_steps(palette: Palette, arms: &Arms, steps: usize, avoid_dead: bool) -> Vec<Rgb8> {
    let &Arms {
        low, high, neutral, ..
    } = arms;
    let (low_samples, low_arc) = &arms.low_side;
    let (high_samples, high_arc) = &arms.high_side;
    let half = steps >> 1;
    let half_u64 = u64::try_from(half).unwrap_or(1).max(1);
    let along = |arc: &[u64]| -> Vec<usize> {
        let total = arc.last().copied().unwrap_or(0);
        (0..=half)
            .map(|k| {
                let target = total
                    .saturating_mul(u64::try_from(k).unwrap_or(0))
                    .checked_div(half_u64)
                    .unwrap_or(0);
                index_at(arc, target)
            })
            .collect()
    };
    let mut low_idx = along(low_arc);
    let mut high_idx = along(high_arc);
    if avoid_dead {
        clear_dead_zone(palette, low_samples, &mut low_idx);
        clear_dead_zone(palette, high_samples, &mut high_idx);
    }
    let mut out = Vec::with_capacity(steps);
    for i in low_idx.into_iter().take(half) {
        out.push(low_samples.get(i).copied().unwrap_or(low.line));
    }
    out.push(neutral);
    for i in high_idx.into_iter().skip(1) {
        out.push(high_samples.get(i).copied().unwrap_or(high.line));
    }
    out
}

/// Even steps: symmetric arms stopping short of neutral so inner steps keep distinct hues.
fn even_steps(palette: Palette, arms: &Arms, steps: usize, avoid_dead: bool) -> Vec<Rgb8> {
    let &Arms { low, high, .. } = arms;
    let (low_samples, low_arc) = &arms.low_side;
    let (high_samples, high_arc) = &arms.high_side;
    let low_total = low_arc.last().copied().unwrap_or(0);
    let high_total = high_arc.last().copied().unwrap_or(0);
    let half = steps >> 1;
    let span_pct = 74_u64;
    let denom = u64::try_from(half.saturating_sub(1)).unwrap_or(1).max(1);
    let mut low_idx: Vec<usize> = (0..half)
        .map(|k| {
            let k = u64::try_from(k).unwrap_or(0);
            let pct = if half <= 1 {
                0
            } else {
                span_pct.saturating_mul(k).checked_div(denom).unwrap_or(0)
            };
            let target = low_total.saturating_mul(pct).checked_div(100).unwrap_or(0);
            index_at(low_arc, target)
        })
        .collect();
    let mut high_idx: Vec<usize> = (0..half)
        .map(|k| {
            let k = u64::try_from(k).unwrap_or(0);
            let pct = if half <= 1 {
                100
            } else {
                100_u64.saturating_sub(
                    span_pct
                        .saturating_mul(
                            u64::try_from(half.saturating_sub(1))
                                .unwrap_or(0)
                                .saturating_sub(k),
                        )
                        .checked_div(denom)
                        .unwrap_or(0),
                )
            };
            let target = high_total.saturating_mul(pct).checked_div(100).unwrap_or(0);
            index_at(high_arc, target)
        })
        .collect();
    if avoid_dead {
        clear_even_arms(
            palette,
            (low_samples, low_arc, &mut low_idx),
            (high_samples, high_arc, &mut high_idx),
        );
    }
    let mut out = Vec::with_capacity(steps);
    for i in low_idx {
        out.push(low_samples.get(i).copied().unwrap_or(low.line));
    }
    for i in high_idx {
        out.push(high_samples.get(i).copied().unwrap_or(high.line));
    }
    out
}

/// Keeps the inner ends of both even arms out of the neutral middle and the luminance dead zone.
fn clear_even_arms(
    palette: Palette,
    (low_samples, low_arc, low_idx): (&[Rgb8], &[u64], &mut [usize]),
    (high_samples, high_arc, high_idx): (&[Rgb8], &[u64], &mut [usize]),
) {
    let low_total = low_arc.last().copied().unwrap_or(0);
    let high_total = high_arc.last().copied().unwrap_or(0);
    let low_limit = index_at(
        low_arc,
        low_total.saturating_mul(84).checked_div(100).unwrap_or(0),
    );
    let high_start = index_at(
        high_arc,
        high_total.saturating_mul(16).checked_div(100).unwrap_or(0),
    );
    if let Some(sub) = low_samples.get(..=low_limit) {
        for idx in &mut *low_idx {
            *idx = (*idx).min(low_limit);
        }
        clear_dead_zone(palette, sub, low_idx);
    }
    if let Some(sub) = high_samples.get(high_start..) {
        let mut shifted: Vec<usize> = high_idx
            .iter()
            .map(|&i| i.saturating_sub(high_start))
            .collect();
        clear_dead_zone(palette, sub, &mut shifted);
        for (slot, s) in high_idx.iter_mut().zip(shifted) {
            *slot = s.saturating_add(high_start);
        }
    }
}
