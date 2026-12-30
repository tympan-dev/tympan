//! Colour ramps whose neighbouring steps a reader can tell apart.

use tympan_model::contrast;
use tympan_model::kit::{ColorRole, Kit, Rgb8};

use crate::apart;
use crate::place::geometry::mix;

/// The least `OKLab` separation (in tenths of a hundredth) between neighbouring ramp steps.
pub const MIN_STEP_APART: u32 = 80;

/// Minimum APCA `|L^c|` (in tenths) for cell value text (`14px` semibold).
const TEXT_CONTRAST: u32 = contrast::APCA_BODY;

/// Samples per polyline segment when building a perceptually spaced colour ramp.
const SEGMENT_SAMPLES: u32 = 100;

/// Pure white and black for detecting light vs dark paper.
const WHITE: Rgb8 = Rgb8 {
    r: 255,
    g: 255,
    b: 255,
};
const BLACK: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };

/// Theme base colours needed to derive and verify a perceptual ramp.
#[derive(Clone, Copy)]
struct Palette {
    paper: Rgb8,
    ink: Rgb8,
    muted: Rgb8,
    text_least: u32,
}

impl Palette {
    fn of(kit: &Kit) -> Palette {
        Palette {
            paper: kit.paper,
            ink: kit.ink,
            muted: kit.muted,
            text_least: contrast::apca_threshold(kit.text.edge.size, 600).max(TEXT_CONTRAST),
        }
    }

    fn is_dark(self) -> bool {
        contrast::ratio(self.paper, WHITE) > contrast::ratio(self.paper, BLACK)
    }

    fn best_text_contrast(self, fill: Rgb8) -> u32 {
        contrast::apca_lc(self.ink, fill)
            .unsigned_abs()
            .max(contrast::apca_lc(self.paper, fill).unsigned_abs())
    }
}

/// Picks `kit.ink` or `kit.paper`, whichever has higher APCA contrast against `fill`.
#[must_use]
pub fn pick_text_color(kit: &Kit, fill: Rgb8) -> Rgb8 {
    if contrast::apca_lc(kit.ink, fill).unsigned_abs()
        >= contrast::apca_lc(kit.paper, fill).unsigned_abs()
    {
        kit.ink
    } else {
        kit.paper
    }
}

/// Linear channel interpolation in sRGB from `a` to `b` at fraction `num / den`.
fn lerp_rgb(a: Rgb8, b: Rgb8, num: u32, den: u32) -> Rgb8 {
    let den = den.max(1);
    let num = num.min(den);
    let inv = den.saturating_sub(num);
    let half = den >> 1;
    let ch = |x: u8, y: u8| {
        let sum = u32::from(x)
            .saturating_mul(inv)
            .saturating_add(u32::from(y).saturating_mul(num))
            .saturating_add(half);
        u8::try_from(sum.checked_div(den).unwrap_or(0)).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: ch(a.r, b.r),
        g: ch(a.g, b.g),
        b: ch(a.b, b.b),
    }
}

/// Samples a two-segment colour path `p0 -> p1 -> p2` into `2 * SEGMENT_SAMPLES + 1` points
/// with their cumulative `OKLab` arc length in millionths.
fn sample_path(p0: Rgb8, p1: Rgb8, p2: Rgb8) -> (Vec<Rgb8>, Vec<u64>) {
    let total = usize::try_from(SEGMENT_SAMPLES.saturating_mul(2)).unwrap_or(200);
    let mut colors = Vec::with_capacity(total.saturating_add(1));
    let mut arc = Vec::with_capacity(total.saturating_add(1));
    for i in 0..=SEGMENT_SAMPLES {
        colors.push(lerp_rgb(p0, p1, i, SEGMENT_SAMPLES));
    }
    for i in 1..=SEGMENT_SAMPLES {
        colors.push(lerp_rgb(p1, p2, i, SEGMENT_SAMPLES));
    }
    let mut dist = 0_u64;
    arc.push(0);
    for pair in colors.windows(2) {
        if let [a, b] = *pair {
            dist = dist.saturating_add(apart::millionths(a, b));
            arc.push(dist);
        }
    }
    (colors, arc)
}

/// Index into `arc` whose cumulative distance is closest to `target`.
fn index_at(arc: &[u64], target: u64) -> usize {
    let pos = arc.partition_point(|&d| d < target);
    if pos == 0 {
        return 0;
    }
    let last = arc.len().saturating_sub(1);
    if pos > last {
        return last;
    }
    let prev = pos.saturating_sub(1);
    let d_prev = target.abs_diff(arc.get(prev).copied().unwrap_or(0));
    let d_pos = target.abs_diff(arc.get(pos).copied().unwrap_or(u64::MAX));
    if d_prev <= d_pos { prev } else { pos }
}

/// Nudges any sampled step out of the luminance dead zone where neither `ink` nor `paper` clears
/// `palette.text_least`, keeping step order and perceptual separation intact.
fn clear_dead_zone(palette: Palette, samples: &[Rgb8], indices: &mut [usize]) {
    let last = samples.len().saturating_sub(1);
    let count = indices.len();
    for k in 0..count {
        let cur = indices.get(k).copied().unwrap_or(0);
        let cur_rgb = samples.get(cur).copied().unwrap_or(palette.paper);
        if palette.best_text_contrast(cur_rgb) >= palette.text_least {
            continue;
        }
        let prev_rgb = k
            .checked_sub(1)
            .and_then(|p| indices.get(p).copied())
            .and_then(|i| samples.get(i).copied());
        let next_rgb = indices
            .get(k.saturating_add(1))
            .copied()
            .and_then(|i| samples.get(i).copied());
        let ok = |idx: usize| -> bool {
            let Some(&c) = samples.get(idx) else {
                return false;
            };
            if palette.best_text_contrast(c) < palette.text_least {
                return false;
            }
            let clear_prev = prev_rgb.is_none_or(|p| apart::tenths(p, c) >= MIN_STEP_APART);
            let clear_next = next_rgb.is_none_or(|n| apart::tenths(c, n) >= MIN_STEP_APART);
            clear_prev && clear_next
        };
        let mut best: Option<usize> = None;
        for delta in 1..=60_usize {
            let down_ok = cur.checked_sub(delta).filter(|&i| ok(i));
            let up_ok = cur.checked_add(delta).filter(|&i| i <= last && ok(i));
            if let Some(found) = down_ok.or(up_ok) {
                best = Some(found);
                break;
            }
        }
        if let (Some(found), Some(slot)) = (best, indices.get_mut(k)) {
            *slot = found;
        }
    }
    // If a wide dead zone blocked local nudging (e.g., two adjacent steps both inside it),
    // maximize the minimum pairwise OKLab separation across the legible subset of `samples`.
    let still_dead = indices.iter().any(|&i| {
        samples
            .get(i)
            .is_some_and(|&c| palette.best_text_contrast(c) < palette.text_least)
    });
    if !still_dead || count < 2 {
        return;
    }
    let legible: Vec<usize> = samples
        .iter()
        .enumerate()
        .filter_map(|(i, &c)| (palette.best_text_contrast(c) >= palette.text_least).then_some(i))
        .collect();
    if legible.len() < count {
        return;
    }
    let pick = |min_gap: u64| -> Option<Vec<usize>> {
        let first = *legible.first()?;
        let mut chosen = Vec::with_capacity(count);
        chosen.push(first);
        let mut prev = samples.get(first).copied()?;
        for &idx in legible.iter().skip(1) {
            if chosen.len() == count {
                break;
            }
            let cur = samples.get(idx).copied()?;
            if apart::millionths(prev, cur) >= min_gap {
                chosen.push(idx);
                prev = cur;
            }
        }
        (chosen.len() == count).then_some(chosen)
    };
    let (mut lo, mut hi) = (0_u64, 1_000_000_u64);
    let mut best = pick(0).unwrap_or_default();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo).saturating_add(1) >> 1);
        if let Some(found) = pick(mid) {
            best = found;
            lo = mid;
        } else {
            hi = mid.saturating_sub(1);
        }
    }
    for (slot, idx) in indices.iter_mut().zip(best) {
        *slot = idx;
    }
}

/// Checks whether every neighbouring pair in `colors` clears `MIN_STEP_APART`.
/// Returns `Ok(())` or `Err((index, distance_tenths))` for the closest neighbouring pair.
fn check_separation(colors: &[Rgb8]) -> Result<(), (usize, u32)> {
    let mut worst: Option<(usize, u32)> = None;
    for (i, pair) in colors.windows(2).enumerate() {
        if let [a, b] = *pair {
            let d = apart::tenths(a, b);
            if d < MIN_STEP_APART && worst.is_none_or(|(_, w)| d < w) {
                worst = Some((i, d));
            }
        }
    }
    match worst {
        Some(pair) => Err(pair),
        None => Ok(()),
    }
}

/// Builds a sequential colour ramp of `steps` buckets (2..=6) from one kit colour role, without
/// checking separation.
fn build_sequential_raw(
    palette: Palette,
    hue: ColorRole,
    steps: usize,
    avoid_dead: bool,
) -> Vec<Rgb8> {
    if steps == 0 {
        return Vec::new();
    }
    if steps == 1 {
        return vec![hue.line];
    }
    let (p0, p1, p2) = if palette.is_dark() {
        (hue.fill, hue.solid, mix(hue.line, hue.text, 70))
    } else {
        (
            mix(hue.fill, hue.line, 12),
            hue.line,
            mix(hue.solid, hue.text, 80),
        )
    };
    let (samples, arc) = sample_path(p0, p1, p2);
    let total = arc.last().copied().unwrap_or(0);
    let intervals = u64::try_from(steps.saturating_sub(1)).unwrap_or(1).max(1);
    let mut indices: Vec<usize> = (0..steps)
        .map(|k| {
            let k = u64::try_from(k).unwrap_or(0);
            let target = total.saturating_mul(k).checked_div(intervals).unwrap_or(0);
            index_at(&arc, target)
        })
        .collect();
    if avoid_dead {
        clear_dead_zone(palette, &samples, &mut indices);
    }
    indices
        .into_iter()
        .map(|i| samples.get(i).copied().unwrap_or(hue.line))
        .collect()
}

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
fn build_diverging_raw(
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

fn sequential_ramp_palette(
    palette: Palette,
    hue: ColorRole,
    steps: usize,
    avoid_dead: bool,
) -> Result<Vec<Rgb8>, (u32, usize)> {
    let ramp = build_sequential_raw(palette, hue, steps, avoid_dead);
    match check_separation(&ramp) {
        Ok(()) => Ok(ramp),
        Err((_, distance)) => {
            let max_steps = (2..steps)
                .rev()
                .find(|&s| {
                    check_separation(&build_sequential_raw(palette, hue, s, avoid_dead)).is_ok()
                })
                .unwrap_or(1);
            Err((distance, max_steps))
        }
    }
}

fn diverging_ramp_palette(
    palette: Palette,
    low: ColorRole,
    high: ColorRole,
    steps: usize,
    avoid_dead: bool,
) -> Result<Vec<Rgb8>, (u32, usize)> {
    let ramp = build_diverging_raw(palette, low, high, steps, avoid_dead);
    match check_separation(&ramp) {
        Ok(()) => Ok(ramp),
        Err((_, distance)) => {
            let max_steps = (2..steps)
                .rev()
                .find(|&s| {
                    check_separation(&build_diverging_raw(palette, low, high, s, avoid_dead))
                        .is_ok()
                })
                .unwrap_or(1);
            Err((distance, max_steps))
        }
    }
}

/// Generates and verifies a perceptual sequential ramp from one kit colour role.
///
/// # Errors
///
/// Returns the `(failing_distance, max_separable_steps)` when neighbouring steps fall below
/// [`MIN_STEP_APART`].
pub fn sequential_ramp(
    kit: &Kit,
    hue: ColorRole,
    steps: usize,
    avoid_dead: bool,
) -> Result<Vec<Rgb8>, (u32, usize)> {
    sequential_ramp_palette(Palette::of(kit), hue, steps, avoid_dead)
}

/// Generates and verifies a perceptual diverging ramp from `low` through neutral to `high`.
///
/// # Errors
///
/// Returns `(failing_distance, max_separable_steps)` when neighbouring steps fall below
/// [`MIN_STEP_APART`].
pub fn diverging_ramp(
    kit: &Kit,
    low: ColorRole,
    high: ColorRole,
    steps: usize,
    avoid_dead: bool,
) -> Result<Vec<Rgb8>, (u32, usize)> {
    diverging_ramp_palette(Palette::of(kit), low, high, steps, avoid_dead)
}

#[cfg(test)]
mod tests {
    use super::{
        MIN_STEP_APART, Palette, TEXT_CONTRAST, diverging_ramp_palette, sequential_ramp_palette,
    };
    use crate::apart;
    use tympan_model::kit::{ColorRole, Rgb8};

    fn rgb(r: u8, g: u8, b: u8) -> Rgb8 {
        Rgb8 { r, g, b }
    }

    fn palette(dark: bool) -> Palette {
        if dark {
            Palette {
                paper: rgb(18, 20, 32),
                ink: rgb(236, 237, 245),
                muted: rgb(163, 169, 191),
                text_least: TEXT_CONTRAST,
            }
        } else {
            Palette {
                paper: rgb(255, 255, 255),
                ink: rgb(27, 30, 50),
                muted: rgb(95, 102, 125),
                text_least: TEXT_CONTRAST,
            }
        }
    }

    #[test]
    fn narrow_role_refuses_too_many_steps_and_reports_max() {
        let light = palette(false);
        let flat = ColorRole {
            fill: rgb(120, 120, 120),
            line: rgb(125, 125, 125),
            border: rgb(125, 125, 125),
            solid: rgb(125, 125, 125),
            text: rgb(130, 130, 130),
        };
        let err = sequential_ramp_palette(light, flat, 5, false).expect_err("flat role must fail");
        assert!(err.0 < MIN_STEP_APART);
        assert_eq!(err.1, 1);

        let blue_light = ColorRole {
            fill: rgb(234, 243, 255),
            line: rgb(30, 121, 255),
            border: rgb(30, 121, 255),
            solid: rgb(18, 100, 224),
            text: rgb(24, 62, 136),
        };
        let ramp = sequential_ramp_palette(light, blue_light, 5, true).expect("5 steps pass");
        assert_eq!(ramp.len(), 5);
        for pair in ramp.windows(2) {
            assert!(apart::tenths(pair[0], pair[1]) >= MIN_STEP_APART);
        }
        for &c in &ramp {
            assert!(light.best_text_contrast(c) >= TEXT_CONTRAST);
        }

        let orange_light = ColorRole {
            fill: rgb(254, 241, 232),
            line: rgb(237, 111, 20),
            border: rgb(237, 111, 20),
            solid: rgb(186, 80, 5),
            text: rgb(122, 54, 8),
        };
        let div = diverging_ramp_palette(light, blue_light, orange_light, 5, true)
            .expect("diverging passes");
        assert_eq!(div.len(), 5);
        for pair in div.windows(2) {
            assert!(apart::tenths(pair[0], pair[1]) >= MIN_STEP_APART);
        }
        for &c in &div {
            assert!(light.best_text_contrast(c) >= TEXT_CONTRAST);
        }
    }
}
