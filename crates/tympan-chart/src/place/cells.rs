//! Cell-grid charts: categorical matrix heat maps, ISO-week calendar heat maps, and waffle
//! charts ([cells-in-a-grid RFC]).
//!
//! Every cell and key swatch is emitted as a kernel `Role::Box` item, and every axis label,
//! centred cell value and key label as a kernel `Role::Label` item inside its checked slot.
//! The existing Lean-proved kernel checker verifies `G001`–`G005` on both 1x and pixel-snapped
//! scenes.
//!
//! [cells-in-a-grid RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-cells-in-a-grid.md

use tympan_kernel::{Item, Role, Scene};
use tympan_model::chart::{
    Chart, HeatmapLayout, HeatmapSpec, Kind, Number, WaffleSpec, civil_from_days,
};
use tympan_model::contrast;
use tympan_model::diag::{CellSummary, Code, Diagnostic};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef, ItemTable, Name};
use tympan_model::kit::{ColorRole, Kit, Rgb8, Stroke, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::span::{Located, Span};
use tympan_model::text::Measure;

use super::{
    At, HUES, NOWHERE, SIZE, Set, Sheet, Spot, U, baseline, box_rect, down, line_box, mix,
    no_colour, styled, tabular, titles, up,
};
use crate::apart;

/// The least `OKLab` separation (in tenths of a hundredth) between neighbouring ramp steps.
pub const MIN_STEP_APART: u32 = 80;

/// Minimum APCA `|L^c|` (in tenths) for cell value text (`14px` semibold).
const TEXT_CONTRAST: u32 = contrast::APCA_BODY;

/// Kernel box clearance for cell grids: 1 scene unit (cells are spaced by >= 2 units).
const CELL_CLEARANCE: i32 = U;

/// Samples per polyline segment when building a perceptually spaced colour ramp.
const SEGMENT_SAMPLES: u32 = 100;

/// Side length of a key colour swatch.
const SWATCH: i32 = 12 * U;

/// Default colour role for a sequential heat map.
const DEFAULT_HEATMAP_COLOR: &str = "blue";

/// Default low and high colour roles for a diverging heat map.
const DEFAULT_LOW_COLOR: &str = "blue";
const DEFAULT_HIGH_COLOR: &str = "orange";

/// Abbreviated month names for ISO-week calendar headers.
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Abbreviated weekday names shown on rows 0, 2 and 4 of a calendar.
const WEEKDAYS: [(usize, &str); 3] = [(0, "Mon"), (2, "Wed"), (4, "Fri")];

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
            paper: kit.palette.paper,
            ink: kit.palette.ink,
            muted: kit.palette.muted,
            text_least: contrast::apca_threshold(kit.typography.text.edge.size, 600)
                .max(TEXT_CONTRAST),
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
    if contrast::apca_lc(kit.palette.ink, fill).unsigned_abs()
        >= contrast::apca_lc(kit.palette.paper, fill).unsigned_abs()
    {
        kit.palette.ink
    } else {
        kit.palette.paper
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
    let (low_samples, low_arc) = sample_path(low_end, low_mid, neutral);
    let (high_samples, high_arc) = sample_path(neutral, high_mid, high_end);
    let low_total = low_arc.last().copied().unwrap_or(0);
    let high_total = high_arc.last().copied().unwrap_or(0);
    let half = steps >> 1;

    if steps.rem_euclid(2) == 1 {
        // Odd steps: `half` steps on the low arm, neutral in the centre, `half` on the high arm.
        let half_u64 = u64::try_from(half).unwrap_or(1).max(1);
        let mut low_idx: Vec<usize> = (0..=half)
            .map(|k| {
                let target = low_total
                    .saturating_mul(u64::try_from(k).unwrap_or(0))
                    .checked_div(half_u64)
                    .unwrap_or(0);
                index_at(&low_arc, target)
            })
            .collect();
        let mut high_idx: Vec<usize> = (0..=half)
            .map(|k| {
                let target = high_total
                    .saturating_mul(u64::try_from(k).unwrap_or(0))
                    .checked_div(half_u64)
                    .unwrap_or(0);
                index_at(&high_arc, target)
            })
            .collect();
        if avoid_dead {
            clear_dead_zone(palette, &low_samples, &mut low_idx);
            clear_dead_zone(palette, &high_samples, &mut high_idx);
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
    } else {
        // Even steps: symmetric arms stopping short of neutral so inner steps keep distinct hues.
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
                index_at(&low_arc, target)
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
                index_at(&high_arc, target)
            })
            .collect();
        if avoid_dead {
            let low_limit = index_at(
                &low_arc,
                low_total.saturating_mul(84).checked_div(100).unwrap_or(0),
            );
            let high_start = index_at(
                &high_arc,
                high_total.saturating_mul(16).checked_div(100).unwrap_or(0),
            );
            if let Some(sub) = low_samples.get(..=low_limit) {
                for idx in &mut low_idx {
                    *idx = (*idx).min(low_limit);
                }
                clear_dead_zone(palette, sub, &mut low_idx);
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
        let mut out = Vec::with_capacity(steps);
        for i in low_idx {
            out.push(low_samples.get(i).copied().unwrap_or(low.line));
        }
        for i in high_idx {
            out.push(high_samples.get(i).copied().unwrap_or(high.line));
        }
        out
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

/// Resolves a named kit colour role, returning `K003` when absent.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
fn lookup_role(
    figure: &Figure,
    kit: &Kit,
    stated: Option<&Located<Name>>,
    default: &str,
    fallback: (&str, Span),
) -> Result<(String, ColorRole), Diagnostic> {
    let (name, path, span) = match stated {
        Some(c) => (c.value.as_str(), c.path.as_str(), c.span),
        None => (default, fallback.0, fallback.1),
    };
    let found = kit.palette.colors.iter().find(|(n, _)| n.as_str() == name);
    found
        .map(|(_, role)| (name.to_owned(), *role))
        .ok_or_else(|| {
            let mut diagnostic = Diagnostic::new(Code::K003, no_colour(kit, path, name));
            diagnostic.subjects.push(figure.subject(None, path, span));
            diagnostic
        })
}

/// Resolves the colour role for each part of a waffle chart.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
pub(crate) fn waffle_colors(
    figure: &Figure,
    spec: &WaffleSpec,
    kit: &Kit,
) -> Result<Vec<ColorRole>, Diagnostic> {
    let role = |name: &str| {
        kit.palette
            .colors
            .iter()
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, role)| *role)
    };
    let named: Vec<&str> = spec
        .parts
        .iter()
        .filter_map(|p| p.color.as_ref().map(|c| c.value.as_str()))
        .collect();
    let mut free = HUES.iter().filter(|h| !named.contains(h));
    spec.parts
        .iter()
        .map(|part| {
            let (name, path, span) = match &part.color {
                Some(c) => (Some(c.value.as_str()), c.path.as_str(), c.span),
                None => (
                    free.next().copied(),
                    part.label.path.as_str(),
                    part.label.span,
                ),
            };
            name.and_then(role).ok_or_else(|| {
                let message = match name {
                    Some(name) => no_colour(kit, path, name),
                    None => format!(
                        "{path}: there are {} automatic colours, all taken; name a `color` for \
                         this part.",
                        HUES.len()
                    ),
                };
                let mut diagnostic = Diagnostic::new(Code::K003, message);
                diagnostic.subjects.push(figure.subject(None, path, span));
                diagnostic
            })
        })
        .collect()
}

/// The value domain `[min, max]` and `steps + 1` bucket boundaries (in `Number::parts()`) of a
/// heat map.
pub(crate) struct HeatmapScale {
    pub(crate) min: i128,
    pub(crate) max: i128,
    pub(crate) edges: Vec<i128>,
    pub(crate) places: u32,
}

impl HeatmapScale {
    /// Computes the exact integer scale for a heat map.
    pub(crate) fn of(spec: &HeatmapSpec) -> HeatmapScale {
        let cells = match &spec.layout {
            HeatmapLayout::Matrix { cells, .. } | HeatmapLayout::Calendar { cells, .. } => cells,
        };
        let mut data_min: Option<i128> = None;
        let mut data_max: Option<i128> = None;
        let mut data_places = 0_u32;
        for v in cells.iter().flatten() {
            let p = v.parts();
            data_min = Some(data_min.map_or(p, |m| m.min(p)));
            data_max = Some(data_max.map_or(p, |m| m.max(p)));
            data_places = data_places.max(v.places());
        }
        let (mut low, mut high) = match &spec.range {
            Some(r) => (r.value.0.parts(), r.value.1.parts()),
            None => (data_min.unwrap_or(0), data_max.unwrap_or(0)),
        };
        if let Some(mid) = &spec.mid
            && spec.range.is_none()
        {
            let m = mid.value.parts();
            let half = high
                .saturating_sub(m)
                .abs()
                .max(m.saturating_sub(low).abs());
            let half = if half == 0 { Number::ONE.parts() } else { half };
            low = m.saturating_sub(half);
            high = m.saturating_add(half);
        }
        let steps = spec.steps.value.max(1);
        let span = high.saturating_sub(low);
        let steps_i = i128::try_from(steps).unwrap_or(1).max(1);
        let mut edges = Vec::with_capacity(steps.saturating_add(1));
        for k in 0..=steps {
            let k_i = i128::try_from(k).unwrap_or(0);
            let edge = if span == 0 {
                low
            } else {
                low.saturating_add(span.saturating_mul(k_i).checked_div(steps_i).unwrap_or(0))
            };
            edges.push(edge);
        }
        // Choose readable decimal places for bucket edges.
        let step_size = span.checked_div(steps_i).unwrap_or(0);
        let places = if span == 0 {
            data_places
        } else if step_size >= Number::ONE.parts() && data_places == 0 {
            0
        } else {
            let step_places = Number::from_parts(step_size).map_or(1, Number::places);
            data_places.max(step_places).min(2)
        };
        HeatmapScale {
            min: low,
            max: high,
            edges,
            places,
        }
    }

    /// Bucket index `0..steps` for `value`.
    pub(crate) fn bucket(&self, value: Number, steps: usize) -> usize {
        if steps <= 1 {
            return 0;
        }
        let v = value.parts();
        if self.min >= self.max || v <= self.min {
            return 0;
        }
        if v >= self.max {
            return steps.saturating_sub(1);
        }
        let span = self.max.saturating_sub(self.min);
        let offset = v.saturating_sub(self.min);
        let steps_i = i128::try_from(steps).unwrap_or(1).max(1);
        let idx = offset
            .saturating_mul(steps_i)
            .checked_div(span)
            .unwrap_or(0);
        usize::try_from(idx)
            .unwrap_or(0)
            .min(steps.saturating_sub(1))
    }

    /// Formats a raw `Number::parts()` value with `places`.
    pub(crate) fn format_parts(&self, parts: i128) -> String {
        Number::from_parts(parts).map_or_else(String::new, |n| styled(n, self.places))
    }

    /// Formatted domain `[min, max]`.
    pub(crate) fn domain_strings(&self) -> [String; 2] {
        [self.format_parts(self.min), self.format_parts(self.max)]
    }

    /// Formatted step thresholds (the `steps + 1` bucket edges, or single value when constant).
    pub(crate) fn step_strings(&self) -> Vec<String> {
        self.edges.iter().map(|&e| self.format_parts(e)).collect()
    }
}

/// Formats `written` followed by an optional unit (`%` and `°` attach without a space).
fn with_optional_unit(unit: Option<&Located<String>>, written: String) -> String {
    match unit.map(|u| u.value.as_str()) {
        Some(u) if u.starts_with(['%', '\u{b0}']) => format!("{written}{u}"),
        Some(u) => format!("{written} {u}"),
        None => written,
    }
}

/// Cell counts of a heat map or waffle chart, for `report.charts`.
#[must_use]
pub(crate) fn cell_summary(chart: &Chart) -> Option<CellSummary> {
    if let Some(spec) = &chart.heatmap {
        return Some(match &spec.layout {
            HeatmapLayout::Matrix {
                x_categories,
                y_categories,
                cells,
            } => {
                let rows = y_categories.len();
                let columns = x_categories.len();
                let total = rows.saturating_mul(columns);
                let filled = cells.iter().flatten().count();
                CellSummary {
                    rows,
                    columns,
                    total,
                    filled,
                    empty: total.saturating_sub(filled),
                }
            }
            HeatmapLayout::Calendar {
                first_monday,
                weeks,
                first_day,
                last_day,
                cells,
            } => {
                let mut total = 0_usize;
                let mut filled = 0_usize;
                for wd in 0..7_usize {
                    for w in 0..*weeks {
                        let day = first_monday
                            .saturating_add(i64::try_from(w).unwrap_or(0).saturating_mul(7))
                            .saturating_add(i64::try_from(wd).unwrap_or(0));
                        if day < *first_day || day > *last_day {
                            continue;
                        }
                        total = total.saturating_add(1);
                        let idx = wd.saturating_mul(*weeks).saturating_add(w);
                        if cells.get(idx).copied().flatten().is_some() {
                            filled = filled.saturating_add(1);
                        }
                    }
                }
                CellSummary {
                    rows: 7,
                    columns: *weeks,
                    total,
                    filled,
                    empty: total.saturating_sub(filled),
                }
            }
        });
    }
    if let Some(spec) = &chart.waffle {
        let rows = spec.rows.value;
        let columns = spec.columns.value;
        let total = rows.saturating_mul(columns);
        let filled = spec
            .parts
            .iter()
            .fold(0_usize, |acc, p| acc.saturating_add(p.count.value));
        return Some(CellSummary {
            rows,
            columns,
            total,
            filled,
            empty: total.saturating_sub(filled),
        });
    }
    None
}

/// Indices and human-readable names of every filled cell in a heat map (for `W015` checking).
pub(crate) fn filled_cell_names(spec: &HeatmapSpec) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    match &spec.layout {
        HeatmapLayout::Matrix {
            x_categories,
            y_categories,
            cells,
        } => {
            let cols = x_categories.len();
            for (r, y_cat) in y_categories.iter().enumerate() {
                for (c, x_cat) in x_categories.iter().enumerate() {
                    let idx = r.saturating_mul(cols).saturating_add(c);
                    if cells.get(idx).copied().flatten().is_some() {
                        out.push((idx, format!("({x_cat}, {y_cat})")));
                    }
                }
            }
        }
        HeatmapLayout::Calendar {
            first_monday,
            weeks,
            first_day,
            last_day,
            cells,
        } => {
            for wd in 0..7_usize {
                for w in 0..*weeks {
                    let day = first_monday
                        .saturating_add(i64::try_from(w).unwrap_or(0).saturating_mul(7))
                        .saturating_add(i64::try_from(wd).unwrap_or(0));
                    if day < *first_day || day > *last_day {
                        continue;
                    }
                    let idx = wd.saturating_mul(*weeks).saturating_add(w);
                    if cells.get(idx).copied().flatten().is_some() {
                        let (y, m, d) = civil_from_days(day);
                        out.push((idx, format!("{y:04}-{m:02}-{d:02}")));
                    }
                }
            }
        }
    }
    out
}

/// Entry point for placing a `Kind::Heatmap` or `Kind::Waffle` chart.
pub(super) fn place(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    match chart.kind {
        Kind::Heatmap => {
            let Some(spec) = &chart.heatmap else {
                return Err(vec![Diagnostic::new(
                    Code::I001,
                    "Heatmap chart is missing its specification.",
                )]);
            };
            place_heatmap(figure, chart, spec, kit, measure)
        }
        Kind::Waffle => {
            let Some(spec) = &chart.waffle else {
                return Err(vec![Diagnostic::new(
                    Code::I001,
                    "Waffle chart is missing its specification.",
                )]);
            };
            place_waffle(figure, chart, spec, kit, measure)
        }
        Kind::Line | Kind::Bar | Kind::Area | Kind::Scatter => Err(vec![Diagnostic::new(
            Code::I001,
            "Unexpected chart kind routed to cell-grid placement.",
        )]),
    }
}

/// Builds the verified perceptual ramp for `spec`, returning `S012` if neighbouring steps fall
/// below [`MIN_STEP_APART`].
fn resolve_ramp(
    figure: &Figure,
    chart: &Chart,
    spec: &HeatmapSpec,
    kit: &Kit,
) -> Result<Vec<Rgb8>, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let steps = spec.steps.value;
    let fallback = (chart.name.path.as_str(), chart.span);
    let avoid_dead = spec.values;

    if spec.mid.is_some() {
        let (low_name, low_role) = lookup_role(
            figure,
            kit,
            spec.low_color.as_ref(),
            DEFAULT_LOW_COLOR,
            fallback,
        )
        .map_err(one)?;
        let (high_name, high_role) = lookup_role(
            figure,
            kit,
            spec.high_color.as_ref(),
            DEFAULT_HIGH_COLOR,
            fallback,
        )
        .map_err(one)?;
        diverging_ramp(kit, low_role, high_role, steps, avoid_dead).map_err(|(dist, max_steps)| {
            let mut diagnostic = Diagnostic::new(
                Code::S012,
                format!(
                    "{}: {steps} diverging ramp steps between `{low_name}` and `{high_name}` in \
                     the {} theme have neighbouring colours {}.{} apart in OKLab (under {}.0); \
                     the maximum separable step count for this pair is {max_steps}.",
                    spec.steps.path,
                    kit.identity.theme,
                    dist.div_euclid(10),
                    dist.rem_euclid(10),
                    MIN_STEP_APART.div_euclid(10),
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(None, &spec.steps.path, spec.steps.span));
            vec![diagnostic]
        })
    } else {
        let (role_name, hue) = lookup_role(
            figure,
            kit,
            spec.color.as_ref(),
            DEFAULT_HEATMAP_COLOR,
            fallback,
        )
        .map_err(one)?;
        sequential_ramp(kit, hue, steps, avoid_dead).map_err(|(dist, max_steps)| {
            let mut diagnostic = Diagnostic::new(
                Code::S012,
                format!(
                    "{}: {steps} ramp steps for colour `{role_name}` in the {} theme have \
                     neighbouring colours {}.{} apart in OKLab (under {}.0); the maximum \
                     separable step count for `{role_name}` is {max_steps}.",
                    spec.steps.path,
                    kit.identity.theme,
                    dist.div_euclid(10),
                    dist.rem_euclid(10),
                    MIN_STEP_APART.div_euclid(10),
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(None, &spec.steps.path, spec.steps.span));
            vec![diagnostic]
        })
    }
}

/// One entry in a stepped key or waffle swatch legend.
struct KeyEntry {
    fill: Option<Rgb8>,
    stroke: Option<Rgb8>,
    label: Set,
}

/// Adds a box item (`Role::Box`, `parent: Some(0)`) and its `OpKind::Rect` to `sheet`.
fn push_box(
    sheet: &mut Sheet<'_>,
    rect: Rect,
    radius: i32,
    fill: Option<Rgb8>,
    stroke: Option<Stroke<Rgb8>>,
    what: ItemRef,
) -> usize {
    let slot = match stroke {
        Some(s) if s.width > 0 => Rect {
            x0: rect.x0.saturating_add(s.width),
            y0: rect.y0.saturating_add(s.width),
            x1: rect.x1.saturating_sub(s.width),
            y1: rect.y1.saturating_sub(s.width),
        },
        _ => rect,
    };
    let item = sheet.table.push(what);
    sheet.items.push(Item {
        role: Role::Box,
        rect,
        slot,
        parent: Some(0),
        edge: None,
    });
    sheet.ops.push(Op {
        item,
        parts: false,
        kind: OpKind::Rect {
            rect,
            radius,
            fill,
            stroke,
            dash: None,
            gaps: Vec::new(),
        },
    });
    item
}

/// Places a horizontal wrapping swatch key below the grid; returns `(rightmost_x, bottom_y)`.
fn place_key(
    sheet: &mut Sheet<'_>,
    name: &Name,
    entries: Vec<KeyEntry>,
    start: (i32, i32),
    max_x: i32,
    style: &TextStyle,
    text_color: Rgb8,
) -> (i32, i32) {
    let (start_x, start_y) = start;
    let row_h = up(style.line_height.max(SWATCH));
    let row_pitch = row_h.saturating_add(8 * U);
    let label_gap = 6 * U;
    let entry_gap = 16 * U;

    let mut cx = start_x;
    let mut cy = start_y;
    let mut rightmost = start_x;
    let mut bottom = start_y;

    for (k, entry) in entries.into_iter().enumerate() {
        let entry_w = SWATCH
            .saturating_add(label_gap)
            .saturating_add(entry.label.width());
        if cx > start_x && cx.saturating_add(entry_w) > max_x {
            cx = start_x;
            cy = cy.saturating_add(row_pitch);
        }
        let swatch_y0 = down(cy.saturating_add(row_h.saturating_sub(SWATCH) >> 1));
        let swatch_rect = Rect {
            x0: cx,
            y0: swatch_y0,
            x1: cx.saturating_add(SWATCH),
            y1: swatch_y0.saturating_add(SWATCH),
        };
        let border = entry.stroke.map(|color| Stroke { width: U, color });
        push_box(
            sheet,
            swatch_rect,
            2 * U,
            entry.fill,
            border,
            ItemRef::Chart(name.clone(), ChartPart::KeySwatch(k)),
        );
        let label_x = cx.saturating_add(SWATCH).saturating_add(label_gap);
        let ink = entry.label.line.unfitted;
        let mid_y = swatch_y0.saturating_add(SWATCH >> 1);
        let label_y = mid_y.saturating_sub(ink.y0.saturating_add(ink.y1) >> 1);
        let label_right = label_x.saturating_add(entry.label.width());
        sheet.label(
            entry.label,
            At::Left,
            label_x,
            label_y,
            text_color,
            Some(0),
            ItemRef::Chart(name.clone(), ChartPart::KeyLabel(k)),
        );
        rightmost = rightmost.max(label_right);
        bottom = bottom.max(cy.saturating_add(row_h));
        cx = up(label_right.saturating_add(entry_gap));
    }

    (rightmost, bottom)
}

/// Places a cell's formatted value centred inside `cell_rect` when it fits cleanly with padding;
/// otherwise leaves it out (so `W015` is raised without overflowing).
fn try_cell_value(
    sheet: &mut Sheet<'_>,
    kit: &Kit,
    name: &Name,
    (cell_item, cell_idx): (usize, usize),
    cell_rect: Rect,
    fill: Rgb8,
    set: Set,
) {
    let pad_x = 4 * U;
    let pad_y = 3 * U;
    let ink = set.line.unfitted;
    let cell_mid_x = cell_rect.x0.saturating_add(cell_rect.x1) >> 1;
    let cell_mid_y = cell_rect.y0.saturating_add(cell_rect.y1) >> 1;
    let ink_mid_x = ink.x0.saturating_add(ink.x1) >> 1;
    let ink_mid_y = ink.y0.saturating_add(ink.y1) >> 1;
    let origin_x = down(cell_mid_x.saturating_sub(ink_mid_x).saturating_add(U >> 1));
    let origin_y = cell_mid_y.saturating_sub(ink_mid_y);
    let spot = Spot {
        set: &set,
        at: At::Left,
        x: origin_x,
        y: origin_y,
    };
    let placed = spot.ink();
    let fits = placed.x0 >= cell_rect.x0.saturating_add(pad_x)
        && placed.x1 <= cell_rect.x1.saturating_sub(pad_x)
        && placed.y0 >= cell_rect.y0.saturating_add(pad_y)
        && placed.y1 <= cell_rect.y1.saturating_sub(pad_y);
    if !fits {
        return;
    }
    let color = pick_text_color(kit, fill);
    sheet.label(
        set,
        At::Left,
        origin_x,
        origin_y,
        color,
        Some(cell_item),
        ItemRef::Chart(name.clone(), ChartPart::CellValue(cell_idx)),
    );
}

/// Builds the stepped key entries for a heat map.
fn heatmap_key_entries(
    sheet: &Sheet<'_>,
    chart: &Chart,
    spec: &HeatmapSpec,
    scale: &HeatmapScale,
    ramp: &[Rgb8],
    empty_border: Option<Rgb8>,
    note: &TextStyle,
) -> Result<Vec<KeyEntry>, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let steps = ramp.len();
    let mut entries = Vec::with_capacity(steps.saturating_add(usize::from(empty_border.is_some())));
    for (k, &fill) in ramp.iter().enumerate() {
        let low = scale.edges.get(k).copied().unwrap_or(scale.min);
        let high = scale
            .edges
            .get(k.saturating_add(1))
            .copied()
            .unwrap_or(scale.max);
        let raw = if low == high {
            scale.format_parts(low)
        } else {
            format!(
                "{}\u{2013}{}",
                scale.format_parts(low),
                scale.format_parts(high)
            )
        };
        let text = if k.saturating_add(1) == steps {
            with_optional_unit(spec.unit.as_ref(), raw)
        } else {
            raw
        };
        let set = sheet
            .set(&text, note, &chart.name.path, chart.span)
            .map_err(one)?;
        entries.push(KeyEntry {
            fill: Some(fill),
            stroke: None,
            label: set,
        });
    }
    if let Some(border) = empty_border {
        let set = sheet
            .set("No data", note, &chart.name.path, chart.span)
            .map_err(one)?;
        entries.push(KeyEntry {
            fill: None,
            stroke: Some(border),
            label: set,
        });
    }
    Ok(entries)
}

/// Neutral border colour for empty outline-only cells.
fn empty_cell_border(kit: &Kit) -> Rgb8 {
    let panel = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "panel");
    let line = panel.map_or(kit.palette.muted, |(_, role)| role.line);
    mix(kit.palette.paper, line, 85)
}

/// Neutral fill and border for empty remainder waffle cells.
fn waffle_empty_style(kit: &Kit) -> (Rgb8, Rgb8) {
    let panel = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "panel");
    match panel {
        Some((_, role)) => (role.fill, role.line),
        None => (
            mix(kit.palette.paper, kit.palette.muted, 12),
            mix(kit.palette.paper, kit.palette.muted, 40),
        ),
    }
}

/// Finishes a cell-grid chart into a `Placed` with `CELL_CLEARANCE`.
fn finish_cells(sheet: Sheet<'_>, canvas: Rect, kit: &Kit) -> Result<Placed, Vec<Diagnostic>> {
    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: kit.palette.paper,
        ops: sheet.ops,
    };
    let scene = Scene {
        canvas,
        clearance: CELL_CLEARANCE,
        items: sheet.items,
        edges: Vec::new(),
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
    };
    Placed::new(scene, sheet.table, drawing).map_err(|error| {
        vec![Diagnostic::new(
            Code::I001,
            format!("The scene and the drawing of the chart do not fit one another: {error:?}."),
        )]
    })
}

/// Places a categorical matrix or ISO-week calendar heat map.
fn place_heatmap(
    figure: &Figure,
    chart: &Chart,
    spec: &HeatmapSpec,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let ramp = resolve_ramp(figure, chart, spec, kit)?;
    let scale = HeatmapScale::of(spec);
    match &spec.layout {
        HeatmapLayout::Matrix {
            x_categories,
            y_categories,
            cells,
        } => place_matrix(
            figure,
            chart,
            spec,
            (x_categories, y_categories, cells),
            &scale,
            &ramp,
            kit,
            measure,
        ),
        HeatmapLayout::Calendar {
            first_monday,
            weeks,
            first_day,
            last_day,
            cells,
        } => place_calendar(
            figure,
            chart,
            spec,
            (*first_monday, *weeks, *first_day, *last_day, cells),
            &scale,
            &ramp,
            kit,
            measure,
        ),
    }
}

/// Places a categorical matrix heat map.
#[expect(
    clippy::too_many_arguments,
    reason = "matrix layout takes figure, chart, spec, categories/cells, scale, ramp, kit and measure"
)]
fn place_matrix(
    figure: &Figure,
    chart: &Chart,
    spec: &HeatmapSpec,
    (x_categories, y_categories, cells): (&[String], &[String], &[Option<Number>]),
    scale: &HeatmapScale,
    ramp: &[Rgb8],
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let margin = kit.spacing.margin;
    let note = tabular(&kit.typography.text.note);
    let mut val_style = tabular(&kit.typography.text.edge);
    val_style.weight = 600;
    let name = chart.name.value.clone();

    // Item 0: chart container box.
    sheet.table.push(ItemRef::Box(name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });

    let left = margin.left;
    let (top, title_width) = titles(
        &mut sheet,
        figure,
        (&chart.name.value, chart.subtitle.as_ref()),
        kit,
        &note,
    )?;

    let cols = x_categories.len();
    let rows = y_categories.len();
    let cols_i = i32::try_from(cols).unwrap_or(1).max(1);
    let rows_i = i32::try_from(rows).unwrap_or(1).max(1);

    let mut x_sets = Vec::with_capacity(cols);
    let mut x_max_w = 0_i32;
    let mut x_header_h = 0_i32;
    for cat in x_categories {
        let set = sheet
            .set(cat, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        x_max_w = x_max_w.max(set.width());
        x_header_h = x_header_h.max(up(line_box(&set, &note)));
        x_sets.push(set);
    }

    let mut y_sets = Vec::with_capacity(rows);
    let mut y_max_w = 0_i32;
    let mut y_label_h = 0_i32;
    for cat in y_categories {
        let set = sheet
            .set(cat, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        y_max_w = y_max_w.max(set.width());
        y_label_h = y_label_h.max(up(line_box(&set, &note)));
        y_sets.push(set);
    }

    let mut val_max_w = 0_i32;
    let mut val_sets: Vec<Option<Set>> = Vec::with_capacity(cells.len());
    for cell in cells {
        if spec.values
            && let Some(v) = cell
        {
            let text = styled(*v, v.places());
            let set = sheet
                .set(&text, &val_style, &chart.name.path, chart.span)
                .map_err(one)?;
            val_max_w = val_max_w.max(set.width());
            val_sets.push(Some(set));
        } else {
            val_sets.push(None);
        }
    }

    let y_gap = 10 * U;
    let x_gap = 8 * U;
    let cell_gap = if cols > 16 || rows > 16 { 2 * U } else { 3 * U };
    let grid_x0 = up(left.saturating_add(y_max_w).saturating_add(y_gap));
    let grid_y0 = up(top.saturating_add(x_header_h).saturating_add(x_gap));

    let (cell_w, cell_h, max_key_x) = match &chart.size {
        Some(stated) => {
            let (w, h) = (up(stated.value.0), up(stated.value.1));
            let avail_w = w
                .saturating_sub(grid_x0.saturating_sub(left))
                .max(cols_i.saturating_mul(10 * U));
            let total_gaps_x = cols_i.saturating_sub(1).saturating_mul(cell_gap);
            let cw = down(
                avail_w
                    .saturating_sub(total_gaps_x)
                    .checked_div(cols_i)
                    .unwrap_or(10 * U),
            )
            .max(8 * U);
            let key_reserve = up(note.line_height).saturating_add(24 * U);
            let avail_h = h
                .saturating_sub(x_header_h.saturating_add(x_gap))
                .saturating_sub(key_reserve)
                .max(rows_i.saturating_mul(10 * U));
            let total_gaps_y = rows_i.saturating_sub(1).saturating_mul(cell_gap);
            let ch = down(
                avail_h
                    .saturating_sub(total_gaps_y)
                    .checked_div(rows_i)
                    .unwrap_or(10 * U),
            )
            .max(8 * U);
            (cw, ch, left.saturating_add(w))
        }
        None => {
            let target_w = SIZE.0.saturating_sub(grid_x0.saturating_sub(left));
            let total_gaps_x = cols_i.saturating_sub(1).saturating_mul(cell_gap);
            let fit_w = down(
                target_w
                    .saturating_sub(total_gaps_x)
                    .checked_div(cols_i)
                    .unwrap_or(40 * U),
            );
            let min_for_labels = up(x_max_w.saturating_add(8 * U).saturating_sub(cell_gap));
            let ideal_w = x_max_w
                .saturating_add(16 * U)
                .max(val_max_w.saturating_add(16 * U))
                .clamp(48 * U, 84 * U);
            let cw = down(ideal_w.min(fit_w).max(min_for_labels)).max(16 * U);
            let ch = down(
                cw.clamp(30 * U, 44 * U)
                    .max(y_label_h.saturating_add(12 * U)),
            );
            let grid_w = cols_i.saturating_mul(cw).saturating_add(total_gaps_x);
            let key_right = grid_x0
                .saturating_add(grid_w)
                .max(left.saturating_add(SIZE.0));
            (cw, ch, key_right)
        }
    };

    let step_x = cell_w.saturating_add(cell_gap);
    let step_y = cell_h.saturating_add(cell_gap);
    let grid_x1 = grid_x0
        .saturating_add(cols_i.saturating_mul(step_x))
        .saturating_sub(cell_gap);
    let grid_y1 = grid_y0
        .saturating_add(rows_i.saturating_mul(step_y))
        .saturating_sub(cell_gap);

    // Column headers centred above each column.
    let mut header_right = grid_x1;
    let x_baseline = top.saturating_add(x_sets.first().map_or(0, |s| baseline(s, &note)));
    for (c, set) in x_sets.into_iter().enumerate() {
        let c_i = i32::try_from(c).unwrap_or(0);
        let cx = grid_x0
            .saturating_add(c_i.saturating_mul(step_x))
            .saturating_add(cell_w >> 1);
        header_right = header_right.max(cx.saturating_add(set.width() >> 1));
        sheet.label(
            set,
            At::Centre,
            cx,
            x_baseline,
            kit.palette.muted,
            Some(0),
            ItemRef::Chart(name.clone(), ChartPart::XTick(c)),
        );
    }

    // Row headers right-aligned to the left of each row.
    let y_right = grid_x0.saturating_sub(y_gap);
    for (r, set) in y_sets.into_iter().enumerate() {
        let r_i = i32::try_from(r).unwrap_or(0);
        let ry0 = grid_y0.saturating_add(r_i.saturating_mul(step_y));
        let mid_y = ry0.saturating_add(cell_h >> 1);
        let ink = set.line.unfitted;
        let by = mid_y.saturating_sub(ink.y0.saturating_add(ink.y1) >> 1);
        sheet.label(
            set,
            At::Right,
            y_right,
            by,
            kit.palette.muted,
            Some(0),
            ItemRef::Chart(name.clone(), ChartPart::YTick(r)),
        );
    }

    // Cells + optional centred values.
    let empty_border = empty_cell_border(kit);
    let mut has_empty = false;
    let radius = if cell_w <= 16 * U { 2 * U } else { 3 * U };
    for r in 0..rows {
        let r_i = i32::try_from(r).unwrap_or(0);
        let cy0 = grid_y0.saturating_add(r_i.saturating_mul(step_y));
        for c in 0..cols {
            let c_i = i32::try_from(c).unwrap_or(0);
            let cx0 = grid_x0.saturating_add(c_i.saturating_mul(step_x));
            let cell_rect = Rect {
                x0: cx0,
                y0: cy0,
                x1: cx0.saturating_add(cell_w),
                y1: cy0.saturating_add(cell_h),
            };
            let idx = r.saturating_mul(cols).saturating_add(c);
            let val = cells.get(idx).copied().flatten();
            match val {
                Some(v) => {
                    let b = scale.bucket(v, ramp.len());
                    let fill = ramp.get(b).copied().unwrap_or(kit.palette.muted);
                    let item = push_box(
                        &mut sheet,
                        cell_rect,
                        radius,
                        Some(fill),
                        None,
                        ItemRef::Chart(name.clone(), ChartPart::Cell(idx)),
                    );
                    if let Some(set) = val_sets.get_mut(idx).and_then(Option::take) {
                        try_cell_value(&mut sheet, kit, &name, (item, idx), cell_rect, fill, set);
                    }
                }
                None => {
                    has_empty = true;
                    push_box(
                        &mut sheet,
                        cell_rect,
                        radius,
                        None,
                        Some(Stroke {
                            width: U,
                            color: empty_border,
                        }),
                        ItemRef::Chart(name.clone(), ChartPart::Cell(idx)),
                    );
                }
            }
        }
    }

    // Stepped horizontal key below the grid.
    let key_entries = heatmap_key_entries(
        &sheet,
        chart,
        spec,
        scale,
        ramp,
        has_empty.then_some(empty_border),
        &note,
    )?;
    let key_y0 = up(grid_y1.saturating_add(16 * U));
    let (key_right, key_bottom) = place_key(
        &mut sheet,
        &name,
        key_entries,
        (grid_x0, key_y0),
        max_key_x,
        &note,
        kit.palette.muted,
    );

    let frame = Rect {
        x0: left,
        y0: top,
        x1: up(header_right.max(key_right)),
        y1: up(grid_y1.max(key_bottom)),
    };
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up(frame
            .x1
            .max(left.saturating_add(title_width))
            .saturating_add(margin.right)),
        y1: up(frame.y1.saturating_add(margin.bottom)),
    };
    if let Some(item) = sheet.items.first_mut() {
        item.rect = box_rect(figure, frame, canvas, margin, title_width);
        item.slot = item.rect;
    }

    finish_cells(sheet, canvas, kit)
}

/// Places an ISO-week daily calendar heat map.
#[expect(
    clippy::too_many_arguments,
    reason = "calendar layout takes figure, chart, spec, calendar span/cells, scale, ramp, kit and measure"
)]
fn place_calendar(
    figure: &Figure,
    chart: &Chart,
    spec: &HeatmapSpec,
    (first_monday, weeks, first_day, last_day, cells): (i64, usize, i64, i64, &[Option<Number>]),
    scale: &HeatmapScale,
    ramp: &[Rgb8],
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let margin = kit.spacing.margin;
    let note = tabular(&kit.typography.text.note);
    let mut val_style = tabular(&kit.typography.text.edge);
    val_style.weight = 600;
    let name = chart.name.value.clone();

    sheet.table.push(ItemRef::Box(name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });

    let left = margin.left;
    let (top, title_width) = titles(
        &mut sheet,
        figure,
        (&chart.name.value, chart.subtitle.as_ref()),
        kit,
        &note,
    )?;

    // Measure weekday labels (`Mon`, `Wed`, `Fri`).
    let mut wd_sets = Vec::with_capacity(WEEKDAYS.len());
    let mut wd_max_w = 0_i32;
    for &(row, label) in &WEEKDAYS {
        let set = sheet
            .set(label, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        wd_max_w = wd_max_w.max(set.width());
        wd_sets.push((row, set));
    }

    // Measure sample month header height.
    let sample_month = sheet
        .set("Sep", &note, &chart.name.path, chart.span)
        .map_err(one)?;
    let month_h = up(line_box(&sample_month, &note));
    let month_base = baseline(&sample_month, &note);

    let weeks_i = i32::try_from(weeks).unwrap_or(1).max(1);
    let wd_gap = 8 * U;
    let month_gap = 6 * U;
    let grid_x0 = up(left.saturating_add(wd_max_w).saturating_add(wd_gap));
    let grid_y0 = up(top.saturating_add(month_h).saturating_add(month_gap));

    let cell_gap = if weeks > 26 { 2 * U } else { 3 * U };
    let target_w = chart
        .size
        .as_ref()
        .map_or(SIZE.0, |s| up(s.value.0))
        .saturating_sub(grid_x0.saturating_sub(left));
    let total_gaps_x = weeks_i.saturating_sub(1).saturating_mul(cell_gap);
    let fit_cell = down(
        target_w
            .saturating_sub(total_gaps_x)
            .checked_div(weeks_i)
            .unwrap_or(11 * U),
    );
    let cell = if let Some(stated) = &chart.size {
        let key_reserve = up(note.line_height).saturating_add(24 * U);
        let avail_h = up(stated.value.1)
            .saturating_sub(month_h.saturating_add(month_gap))
            .saturating_sub(key_reserve);
        let fit_h = down(
            avail_h
                .saturating_sub(6_i32.saturating_mul(cell_gap))
                .checked_div(7)
                .unwrap_or(11 * U),
        );
        fit_cell.min(fit_h).max(8 * U)
    } else {
        fit_cell.clamp(11 * U, 24 * U)
    };

    let pitch = cell.saturating_add(cell_gap);
    let grid_x1 = grid_x0
        .saturating_add(weeks_i.saturating_mul(pitch))
        .saturating_sub(cell_gap);
    let grid_y1 = grid_y0
        .saturating_add(7_i32.saturating_mul(pitch))
        .saturating_sub(cell_gap);

    // Month labels above the first full week of each month.
    let mut last_month_x1 = grid_x0.saturating_sub(8 * U);
    let mut header_right = grid_x1;
    let mut tick_idx = 0_usize;
    for w in 0..weeks {
        let w_i64 = i64::try_from(w).unwrap_or(0);
        let mon = first_monday.saturating_add(w_i64.saturating_mul(7));
        let sun = mon.saturating_add(6);
        if sun < first_day || mon > last_day {
            continue;
        }
        let (_, month, day) = civil_from_days(mon);
        if !(1..=7).contains(&day) {
            continue;
        }
        let m_idx = usize::try_from(month.saturating_sub(1)).unwrap_or(0);
        let Some(&m_name) = MONTHS.get(m_idx) else {
            continue;
        };
        let col_x = grid_x0.saturating_add(i32::try_from(w).unwrap_or(0).saturating_mul(pitch));
        if col_x < last_month_x1.saturating_add(6 * U) {
            continue;
        }
        let set = sheet
            .set(m_name, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        let end_x = col_x.saturating_add(set.width());
        sheet.label(
            set,
            At::Left,
            col_x,
            top.saturating_add(month_base),
            kit.palette.muted,
            Some(0),
            ItemRef::Chart(name.clone(), ChartPart::XTick(tick_idx)),
        );
        last_month_x1 = end_x;
        header_right = header_right.max(end_x);
        tick_idx = tick_idx.saturating_add(1);
    }

    // Weekday labels (`Mon`, `Wed`, `Fri`) on the left.
    let wd_right = grid_x0.saturating_sub(wd_gap);
    for (n, (row, set)) in wd_sets.into_iter().enumerate() {
        let ry0 = grid_y0.saturating_add(i32::try_from(row).unwrap_or(0).saturating_mul(pitch));
        let mid_y = ry0.saturating_add(cell >> 1);
        let ink = set.line.unfitted;
        let by = mid_y.saturating_sub(ink.y0.saturating_add(ink.y1) >> 1);
        sheet.label(
            set,
            At::Right,
            wd_right,
            by,
            kit.palette.muted,
            Some(0),
            ItemRef::Chart(name.clone(), ChartPart::YTick(n)),
        );
    }

    // Calendar cells (only for days within first_day..=last_day).
    let empty_border = empty_cell_border(kit);
    let mut has_empty = false;
    let radius = 2 * U;
    for wd in 0..7_usize {
        let wd_i = i32::try_from(wd).unwrap_or(0);
        let cy0 = grid_y0.saturating_add(wd_i.saturating_mul(pitch));
        for w in 0..weeks {
            let day = first_monday
                .saturating_add(i64::try_from(w).unwrap_or(0).saturating_mul(7))
                .saturating_add(i64::try_from(wd).unwrap_or(0));
            if day < first_day || day > last_day {
                continue;
            }
            let w_i = i32::try_from(w).unwrap_or(0);
            let cx0 = grid_x0.saturating_add(w_i.saturating_mul(pitch));
            let cell_rect = Rect {
                x0: cx0,
                y0: cy0,
                x1: cx0.saturating_add(cell),
                y1: cy0.saturating_add(cell),
            };
            let idx = wd.saturating_mul(weeks).saturating_add(w);
            match cells.get(idx).copied().flatten() {
                Some(v) => {
                    let b = scale.bucket(v, ramp.len());
                    let fill = ramp.get(b).copied().unwrap_or(kit.palette.muted);
                    let item = push_box(
                        &mut sheet,
                        cell_rect,
                        radius,
                        Some(fill),
                        None,
                        ItemRef::Chart(name.clone(), ChartPart::Cell(idx)),
                    );
                    if spec.values {
                        let text = styled(v, v.places());
                        let set = sheet
                            .set(&text, &val_style, &chart.name.path, chart.span)
                            .map_err(one)?;
                        try_cell_value(&mut sheet, kit, &name, (item, idx), cell_rect, fill, set);
                    }
                }
                None => {
                    has_empty = true;
                    push_box(
                        &mut sheet,
                        cell_rect,
                        radius,
                        None,
                        Some(Stroke {
                            width: U,
                            color: empty_border,
                        }),
                        ItemRef::Chart(name.clone(), ChartPart::Cell(idx)),
                    );
                }
            }
        }
    }

    // Stepped horizontal key below the calendar grid.
    let key_entries = heatmap_key_entries(
        &sheet,
        chart,
        spec,
        scale,
        ramp,
        has_empty.then_some(empty_border),
        &note,
    )?;
    let key_y0 = up(grid_y1.saturating_add(16 * U));
    let max_key_x = header_right.max(left.saturating_add(SIZE.0));
    let (key_right, key_bottom) = place_key(
        &mut sheet,
        &name,
        key_entries,
        (grid_x0, key_y0),
        max_key_x,
        &note,
        kit.palette.muted,
    );

    let frame = Rect {
        x0: left,
        y0: top,
        x1: up(header_right.max(key_right)),
        y1: up(grid_y1.max(key_bottom)),
    };
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up(frame
            .x1
            .max(left.saturating_add(title_width))
            .saturating_add(margin.right)),
        y1: up(frame.y1.saturating_add(margin.bottom)),
    };
    if let Some(item) = sheet.items.first_mut() {
        item.rect = box_rect(figure, frame, canvas, margin, title_width);
        item.slot = item.rect;
    }

    finish_cells(sheet, canvas, kit)
}

/// Places a waffle chart: unit squares filled column-major bottom-to-top left-to-right, with a
/// checked swatch legend below the grid.
fn place_waffle(
    figure: &Figure,
    chart: &Chart,
    spec: &WaffleSpec,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let hues = waffle_colors(figure, spec, kit).map_err(one)?;

    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let margin = kit.spacing.margin;
    let note = tabular(&kit.typography.text.note);
    let name = chart.name.value.clone();

    sheet.table.push(ItemRef::Box(name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });

    let left = margin.left;
    let (top, title_width) = titles(
        &mut sheet,
        figure,
        (&chart.name.value, chart.subtitle.as_ref()),
        kit,
        &note,
    )?;

    let rows = spec.rows.value;
    let cols = spec.columns.value;
    let total = rows.saturating_mul(cols);
    let rows_i = i32::try_from(rows).unwrap_or(1).max(1);
    let cols_i = i32::try_from(cols).unwrap_or(1).max(1);
    let gap = if rows > 20 || cols > 20 { 2 * U } else { 3 * U };

    let cell = match &chart.size {
        Some(stated) => {
            let (w, h) = (up(stated.value.0), up(stated.value.1));
            let key_reserve = up(note.line_height).saturating_add(24 * U);
            let avail_h = h
                .saturating_sub(key_reserve)
                .max(rows_i.saturating_mul(8 * U));
            let cw = down(
                w.saturating_sub(cols_i.saturating_sub(1).saturating_mul(gap))
                    .checked_div(cols_i)
                    .unwrap_or(10 * U),
            );
            let ch = down(
                avail_h
                    .saturating_sub(rows_i.saturating_sub(1).saturating_mul(gap))
                    .checked_div(rows_i)
                    .unwrap_or(10 * U),
            );
            cw.min(ch).max(8 * U)
        }
        None => {
            let max_w = down(
                (700 * U)
                    .saturating_sub(cols_i.saturating_sub(1).saturating_mul(gap))
                    .checked_div(cols_i)
                    .unwrap_or(24 * U),
            );
            let max_h = down(
                (300 * U)
                    .saturating_sub(rows_i.saturating_sub(1).saturating_mul(gap))
                    .checked_div(rows_i)
                    .unwrap_or(24 * U),
            );
            max_w.min(max_h).clamp(10 * U, 26 * U)
        }
    };

    let pitch = cell.saturating_add(gap);
    let grid_x0 = left;
    let grid_y0 = top;
    let grid_x1 = grid_x0
        .saturating_add(cols_i.saturating_mul(pitch))
        .saturating_sub(gap);
    let grid_y1 = grid_y0
        .saturating_add(rows_i.saturating_mul(pitch))
        .saturating_sub(gap);

    // Assign each cell `(row, col)` to its part (column-major, bottom-to-top, left-to-right).
    let mut owner: Vec<Option<usize>> = vec![None; total];
    let mut cursor = 0_usize;
    for (p, part) in spec.parts.iter().enumerate() {
        for _ in 0..part.count.value {
            if cursor >= total {
                break;
            }
            let col = cursor.checked_div(rows).unwrap_or(0);
            let from_bottom = cursor.checked_rem(rows).unwrap_or(0);
            let row = rows.saturating_sub(1).saturating_sub(from_bottom);
            let idx = row.saturating_mul(cols).saturating_add(col);
            if let Some(slot) = owner.get_mut(idx) {
                *slot = Some(p);
            }
            cursor = cursor.saturating_add(1);
        }
    }

    let (empty_fill, empty_border) = waffle_empty_style(kit);
    let radius = if cell <= 14 * U { 2 * U } else { 3 * U };
    for r in 0..rows {
        let r_i = i32::try_from(r).unwrap_or(0);
        let cy0 = grid_y0.saturating_add(r_i.saturating_mul(pitch));
        for c in 0..cols {
            let c_i = i32::try_from(c).unwrap_or(0);
            let cx0 = grid_x0.saturating_add(c_i.saturating_mul(pitch));
            let cell_rect = Rect {
                x0: cx0,
                y0: cy0,
                x1: cx0.saturating_add(cell),
                y1: cy0.saturating_add(cell),
            };
            let idx = r.saturating_mul(cols).saturating_add(c);
            match owner.get(idx).copied().flatten() {
                Some(p) => {
                    let fill = hues.get(p).map_or(kit.palette.muted, |role| role.line);
                    push_box(
                        &mut sheet,
                        cell_rect,
                        radius,
                        Some(fill),
                        None,
                        ItemRef::Chart(name.clone(), ChartPart::Cell(idx)),
                    );
                }
                None => {
                    push_box(
                        &mut sheet,
                        cell_rect,
                        radius,
                        Some(empty_fill),
                        Some(Stroke {
                            width: U,
                            color: empty_border,
                        }),
                        ItemRef::Chart(name.clone(), ChartPart::Cell(idx)),
                    );
                }
            }
        }
    }

    // Checked swatch legend below the waffle grid.
    let filled = cursor;
    let empty = total.saturating_sub(filled);
    let mut entries = Vec::with_capacity(spec.parts.len().saturating_add(usize::from(empty > 0)));
    for (p, part) in spec.parts.iter().enumerate() {
        let fill = hues.get(p).map_or(kit.palette.muted, |role| role.line);
        let text = if total == 100 {
            format!("{} ({}%)", part.label.value, part.count.value)
        } else {
            let pct = part
                .count
                .value
                .saturating_mul(100)
                .saturating_add(total >> 1)
                .checked_div(total)
                .unwrap_or(0);
            format!("{} ({}, {}%)", part.label.value, part.count.value, pct)
        };
        let set = sheet
            .set(&text, &note, &part.label.path, part.label.span)
            .map_err(one)?;
        entries.push(KeyEntry {
            fill: Some(fill),
            stroke: None,
            label: set,
        });
    }
    if empty > 0 {
        let text = if total == 100 {
            format!("Remaining ({empty}%)")
        } else {
            format!("Remaining ({empty})")
        };
        let set = sheet
            .set(&text, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        entries.push(KeyEntry {
            fill: Some(empty_fill),
            stroke: Some(empty_border),
            label: set,
        });
    }

    let key_y0 = up(grid_y1.saturating_add(16 * U));
    let max_key_x = match &chart.size {
        Some(s) => left.saturating_add(up(s.value.0)),
        None => grid_x1.max(left.saturating_add(560 * U)),
    };
    let (key_right, key_bottom) = place_key(
        &mut sheet,
        &name,
        entries,
        (grid_x0, key_y0),
        max_key_x,
        &note,
        kit.palette.ink,
    );

    let frame = Rect {
        x0: left,
        y0: top,
        x1: up(grid_x1.max(key_right)),
        y1: up(grid_y1.max(key_bottom)),
    };
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up(frame
            .x1
            .max(left.saturating_add(title_width))
            .saturating_add(margin.right)),
        y1: up(frame.y1.saturating_add(margin.bottom)),
    };
    if let Some(item) = sheet.items.first_mut() {
        item.rect = box_rect(figure, frame, canvas, margin, title_width);
        item.slot = item.rect;
    }

    finish_cells(sheet, canvas, kit)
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
