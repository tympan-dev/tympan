//! The buckets the values of a heat map fall into.

use tympan_model::chart::{HeatmapLayout, HeatmapSpec, Number};

use crate::place::words::styled;

/// The value domain `[min, max]` and `steps + 1` bucket boundaries (in `Number::parts()`) of a
/// heat map.
pub(crate) struct HeatmapScale {
    pub(crate) min: i128,
    pub(crate) max: i128,
    pub(crate) edges: Vec<i128>,
    pub(crate) places: u32,
    /// The most decimals of any value, which every value in a cell is written with.
    pub(crate) value_places: u32,
}

impl HeatmapScale {
    /// Computes the exact integer scale for a heat map.
    pub(crate) fn of(spec: &HeatmapSpec) -> HeatmapScale {
        let cells = match &spec.layout {
            HeatmapLayout::Matrix { cells, .. } | HeatmapLayout::Calendar { cells, .. } => cells,
        };
        let (mut data_min, mut data_max, mut data_places) = (None::<i128>, None::<i128>, 0_u32);
        for v in cells.iter().flatten() {
            let p = v.parts();
            data_min = Some(data_min.map_or(p, |m| m.min(p)));
            data_max = Some(data_max.map_or(p, |m| m.max(p)));
            data_places = data_places.max(v.places());
        }
        let (low, high) = domain(spec, (data_min, data_max));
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
            value_places: data_places,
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

/// The ends of the scale: the stated range, or the data's, evened about a stated middle.
fn domain(spec: &HeatmapSpec, (data_min, data_max): (Option<i128>, Option<i128>)) -> (i128, i128) {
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
    (low, high)
}
