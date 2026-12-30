//! How wide and tall a grid will be, from the sizes of its boxes.

use std::collections::BTreeMap;

use tympan_model::figure::Areas;
use tympan_model::id::Name;

use crate::BoxSize;

/// Default gap estimate in subunits (`32` scene units) for Stage-1 width estimation.
const EST_GAP: i64 = 32 * 1024;
/// Default leaf box width estimate in subunits (`144` scene units) if unmeasured.
const DEFAULT_BOX_W: i64 = 144 * 1024;

/// Estimates the grid's total width in subunits from pre-measured box widths.
#[must_use]
pub(crate) fn estimate_width_subunits(areas: &Areas, sizes: &BTreeMap<Name, BoxSize>) -> i64 {
    let cols = areas.columns();
    if cols == 0 {
        return 0;
    }
    let mut col_w = vec![0i64; cols];
    for area in areas.areas() {
        let w = sizes
            .get(&area.name)
            .map_or(DEFAULT_BOX_W, |s| i64::from(s.width).max(DEFAULT_BOX_W / 2));
        let span = i64::try_from(area.columns.max(1)).unwrap_or(1);
        let per_col = w
            .saturating_add(span.saturating_sub(1))
            .saturating_div(span);
        for c in area.column..area.column.saturating_add(area.columns) {
            if let Some(slot) = col_w.get_mut(c) {
                *slot = (*slot).max(per_col);
            }
        }
    }
    let sum: i64 = col_w.iter().copied().sum();
    let gaps = i64::try_from(cols.saturating_sub(1))
        .unwrap_or(0)
        .saturating_mul(EST_GAP);
    sum.saturating_add(gaps)
}

/// Estimates the grid's total height in subunits from pre-measured box heights.
#[must_use]
pub(crate) fn estimate_height_subunits(areas: &Areas, sizes: &BTreeMap<Name, BoxSize>) -> i64 {
    let rows = areas.rows();
    if rows == 0 {
        return 0;
    }
    let default_h = 64 * 1024_i64;
    let mut row_h = vec![0i64; rows];
    for area in areas.areas() {
        let h = sizes
            .get(&area.name)
            .map_or(default_h, |s| i64::from(s.height).max(32 * 1024));
        let span = i64::try_from(area.rows.max(1)).unwrap_or(1);
        let per_row = h
            .saturating_add(span.saturating_sub(1))
            .saturating_div(span);
        for r in area.row..area.row.saturating_add(area.rows) {
            if let Some(slot) = row_h.get_mut(r) {
                *slot = (*slot).max(per_row);
            }
        }
    }
    let sum: i64 = row_h.iter().copied().sum();
    let gaps = i64::try_from(rows.saturating_sub(1))
        .unwrap_or(0)
        .saturating_mul(EST_GAP);
    sum.saturating_add(gaps)
}
