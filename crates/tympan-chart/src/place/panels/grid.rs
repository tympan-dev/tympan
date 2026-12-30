//! How many rows and columns the plots stand in, and the size that asks for.

use tympan_model::chart::Chart;

use super::ROW;
use crate::place::look::SIZE;

/// The columns and rows of `count` panels in a box of `size`: the fewest rows whose panels are
/// still about three wide to two high.
pub(super) fn grid(chart: &Chart) -> (usize, usize) {
    let count = chart.series.len().max(1);
    if let Some(columns) = &chart.layout.columns {
        let columns = columns.value.clamp(1, count);
        return (columns, count.div_ceil(columns));
    }
    for rows in 1..=count {
        let columns = count.div_ceil(rows);
        let (width, height) = chart
            .layout
            .size
            .as_ref()
            .map_or((SIZE.0, tall_for(rows)), |s| s.value);
        let wide = i64::from(width).checked_div(i64::try_from(columns).unwrap_or(1));
        let high = i64::from(height).checked_div(i64::try_from(rows).unwrap_or(1));
        // Five wide to four high, at the least.
        if wide.unwrap_or(0).saturating_mul(4) >= high.unwrap_or(0).saturating_mul(5) {
            return (columns, rows);
        }
    }
    (1, count)
}

pub(super) fn tall_for(rows: usize) -> i32 {
    let rows = i32::try_from(rows).unwrap_or(i32::MAX);
    ROW.saturating_mul(rows).max(SIZE.1)
}

/// The size, in sub-units, of a chart box that states none.
#[must_use]
pub fn default_size(chart: &Chart) -> (i32, i32) {
    if chart.layout.panels {
        (SIZE.0, tall_for(grid(chart).1))
    } else {
        SIZE
    }
}
