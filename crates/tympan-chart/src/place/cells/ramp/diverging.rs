//! The diverging ramp: a pale neutral middle, and on each side a hue that deepens away from it.
//!
//! "Deeper" is further from the paper: darker on a light theme, brighter on a dark one.

use super::{Palette, check_separation, clear_dead_zone, index_at, sample_path};
use crate::apart;
use crate::place::geometry::mix;
use tympan_model::kit::{ColorRole, Rgb8};

/// How far the palest step of a side stands from the neutral middle in `OKLab`, in millionths:
/// enough that it shows its hue and is told apart from the middle.
const PALEST: u64 = 110_000;

/// Where a side of one step stands between its palest and its deepest colour, in percent.
const ALONE: u64 = 55;

/// One side, sampled from its palest colour to its deepest, each with its distance along the
/// way.
struct Arm {
    samples: Vec<Rgb8>,
    arc: Vec<u64>,
}

impl Arm {
    /// The side of `hue`, which ends `further` percent of the way past its own deep tone to
    /// its text tone.
    fn of(palette: Palette, neutral: Rgb8, hue: ColorRole, further: u32) -> Arm {
        let (through, deep) = if palette.is_dark() {
            (hue.solid, hue.line)
        } else {
            (hue.line, hue.solid)
        };
        let (colors, arc) = sample_path(neutral, through, mix(deep, hue.text, further));
        let start = colors
            .iter()
            .position(|&c| apart::millionths(neutral, c) >= PALEST)
            .unwrap_or(0);
        let from = arc.get(start).copied().unwrap_or(0);
        Arm {
            samples: colors.get(start..).unwrap_or_default().to_vec(),
            arc: arc
                .iter()
                .skip(start)
                .map(|d| d.saturating_sub(from))
                .collect(),
        }
    }

    /// `count` steps from the palest to the deepest, evenly spaced along the way.
    fn steps(&self, palette: Palette, count: usize, hue: ColorRole, avoid_dead: bool) -> Vec<Rgb8> {
        let total = self.arc.last().copied().unwrap_or(0);
        let intervals = u64::try_from(count.saturating_sub(1)).unwrap_or(1);
        let mut indices: Vec<usize> = (0..count)
            .map(|k| {
                let k = u64::try_from(k).unwrap_or(0);
                let target = total
                    .saturating_mul(k)
                    .checked_div(intervals)
                    .unwrap_or_else(|| total.saturating_mul(ALONE).div_euclid(100));
                index_at(&self.arc, target)
            })
            .collect();
        if avoid_dead {
            clear_dead_zone(palette, &self.samples, &mut indices);
        }
        indices
            .into_iter()
            .map(|i| self.samples.get(i).copied().unwrap_or(hue.line))
            .collect()
    }
}

/// Builds a diverging colour ramp of `steps` buckets (2..=6) from `low` through neutral to
/// `high`, without checking separation. An odd number has the neutral in its middle.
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
        mix(palette.paper, palette.muted, 10)
    };
    if steps == 1 {
        return vec![neutral];
    }
    let half = steps >> 1;
    let built = |further| {
        let side =
            |hue| Arm::of(palette, neutral, hue, further).steps(palette, half, hue, avoid_dead);
        let mut out = side(low);
        out.reverse();
        if steps.rem_euclid(2) == 1 {
            out.push(neutral);
        }
        out.extend(side(high));
        out
    };
    // The sides end at their hue's deep tone, and reach toward its text tone only as far as
    // the steps need to be told apart.
    let further = if palette.is_dark() {
        [20, 40, 60]
    } else {
        [40, 55, 70]
    };
    further
        .into_iter()
        .map(built)
        .find(|ramp| check_separation(ramp).is_ok())
        .unwrap_or_else(|| built(further[0]))
}
