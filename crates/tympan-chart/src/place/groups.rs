//! Which group of the drawing each part of a chart is in.

use tympan_model::chart::Chart;

/// The group of the gridlines and tick stubs; series `n` is group `n + 1`.
pub(crate) const GRID: usize = 0;

pub(crate) fn series_group(n: usize) -> usize {
    n.saturating_add(1)
}

/// Reference lines follow the series, and marks follow them.
pub(super) fn level_group(chart: &Chart, n: usize) -> usize {
    series_group(chart.series.len()).saturating_add(n)
}

pub(super) fn band_group(chart: &Chart, n: usize) -> usize {
    mark_group(chart, chart.overlays.marks.len()).saturating_add(n)
}

pub(super) fn mark_group(chart: &Chart, n: usize) -> usize {
    level_group(chart, chart.overlays.lines.len()).saturating_add(n)
}
