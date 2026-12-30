//! How many cells a grid has, and which of them are filled.

use tympan_model::chart::{Chart, HeatmapLayout, HeatmapSpec, WaffleSpec, civil_from_days};
use tympan_model::diag::CellSummary;

/// The days of a calendar that are in its span, a weekday's row at a time: each with the index
/// of its cell.
pub(super) fn calendar_days(
    first_monday: i64,
    weeks: usize,
    (first_day, last_day): (i64, i64),
) -> impl Iterator<Item = (usize, usize, i64)> {
    (0..7_usize)
        .flat_map(move |wd| (0..weeks).map(move |w| (wd, w)))
        .filter_map(move |(wd, w)| {
            let day = first_monday
                .saturating_add(i64::try_from(w).unwrap_or(0).saturating_mul(7))
                .saturating_add(i64::try_from(wd).unwrap_or(0));
            (day >= first_day && day <= last_day).then_some((wd, w, day))
        })
}

fn counted(rows: usize, columns: usize, total: usize, filled: usize) -> CellSummary {
    CellSummary {
        rows,
        columns,
        total,
        filled,
        empty: total.saturating_sub(filled),
    }
}

/// Cell counts of a heat map or waffle chart, for `report.charts`.
#[must_use]
pub(crate) fn cell_summary(chart: &Chart) -> Option<CellSummary> {
    if let Some(spec) = &chart.heatmap {
        return Some(heatmap_summary(spec));
    }
    chart.waffle.as_ref().map(waffle_summary)
}

fn heatmap_summary(spec: &HeatmapSpec) -> CellSummary {
    match &spec.layout {
        HeatmapLayout::Matrix {
            x_categories,
            y_categories,
            cells,
        } => {
            let rows = y_categories.len();
            let columns = x_categories.len();
            let filled = cells.iter().flatten().count();
            counted(rows, columns, rows.saturating_mul(columns), filled)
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
            for (wd, w, _) in calendar_days(*first_monday, *weeks, (*first_day, *last_day)) {
                total = total.saturating_add(1);
                let idx = wd.saturating_mul(*weeks).saturating_add(w);
                if cells.get(idx).copied().flatten().is_some() {
                    filled = filled.saturating_add(1);
                }
            }
            counted(7, *weeks, total, filled)
        }
    }
}

fn waffle_summary(spec: &WaffleSpec) -> CellSummary {
    let rows = spec.rows.value;
    let columns = spec.columns.value;
    let filled = spec
        .parts
        .iter()
        .fold(0_usize, |acc, p| acc.saturating_add(p.count.value));
    counted(rows, columns, rows.saturating_mul(columns), filled)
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
            for (wd, w, day) in calendar_days(*first_monday, *weeks, (*first_day, *last_day)) {
                let idx = wd.saturating_mul(*weeks).saturating_add(w);
                if cells.get(idx).copied().flatten().is_some() {
                    let (y, m, d) = civil_from_days(day);
                    out.push((idx, format!("{y:04}-{m:02}-{d:02}")));
                }
            }
        }
    }
    out
}
