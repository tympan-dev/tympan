//! W033 (`ragged-siblings`): "Ragged siblings" ([reading rules RFC]).
//!
//! Two sibling boxes sharing a grid row (or grid column) are neither edge-aligned nor
//! centre-aligned, with tops (or lefts) differing by less than a track.
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::{Figure, Grid};
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;

use crate::findings::number;

/// Rounds a non-negative sub-unit length up to whole scene units (rounding against the figure).
fn ceil_whole_units(subunits: i64) -> Units {
    let unit = i64::from(SUBUNITS_PER_UNIT);
    let rounded = subunits
        .max(0)
        .saturating_add(unit.saturating_sub(1))
        .checked_div(unit)
        .unwrap_or_default()
        .saturating_mul(unit);
    Units(i32::try_from(rounded).unwrap_or(i32::MAX))
}

/// Pure integer test for two sibling intervals `(a0, a1)` and `(b0, b1)` along their cross axis
/// (Y for a row, X for a column) within a track of `track_size` sub-units.
///
/// Returns `Some(|a0 - b0|)` when the two intervals are neither start-aligned, end-aligned, nor
/// centre-aligned (within 0.5 scene unit for odd-size parity), and `0 < |a0 - b0| < track_size`.
fn ragged_offset(a: (i32, i32), b: (i32, i32), track_size: i32) -> Option<i64> {
    let (a0, a1) = (i64::from(a.0), i64::from(a.1));
    let (b0, b1) = (i64::from(b.0), i64::from(b.1));
    let diff = a0.saturating_sub(b0).saturating_abs();
    if diff == 0 || diff >= i64::from(track_size) {
        return None;
    }
    if a1 == b1 {
        return None;
    }
    let mid2_a = a0.saturating_add(a1);
    let mid2_b = b0.saturating_add(b1);
    // Whole-unit centring of an odd-sized box beside an even-sized box can differ by 0.5 unit
    // (1024 in doubled coordinates).
    if mid2_a.saturating_sub(mid2_b).saturating_abs() <= i64::from(SUBUNITS_PER_UNIT) {
        return None;
    }
    Some(diff)
}

fn check_grid(
    figure: &Figure,
    grid: &Grid,
    container: Option<&Name>,
    placed: &Placed,
    box_rects: &BTreeMap<&Name, Rect>,
    found: &mut Vec<Diagnostic>,
) {
    let sizes = placed
        .grids()
        .iter()
        .find(|g| g.container.as_ref() == container);

    // 1. Siblings sharing a row (tops).
    let mut by_row: BTreeMap<usize, Vec<(usize, &Name, Rect)>> = BTreeMap::new();
    // 2. Siblings sharing a column (lefts).
    let mut by_col: BTreeMap<usize, Vec<(usize, &Name, Rect)>> = BTreeMap::new();

    for area in grid.areas.value.areas() {
        let Some(decl) = figure.box_named(&area.name) else {
            continue;
        };
        if decl.asks_words() {
            continue;
        }
        let Some(&rect) = box_rects.get(&area.name) else {
            continue;
        };
        if area.rows == 1 {
            by_row
                .entry(area.row)
                .or_default()
                .push((area.column, &area.name, rect));
        }
        if area.columns == 1 {
            by_col
                .entry(area.column)
                .or_default()
                .push((area.row, &area.name, rect));
        }
    }

    for (row, mut members) in by_row {
        if members.len() < 2 {
            continue;
        }
        members.sort_by_key(|&(col, name, _)| (col, name.as_str()));
        let row_track = sizes.and_then(|s| s.rows.get(row).copied());
        for pair in members.windows(2) {
            let [(_, name_a, rect_a), (_, name_b, rect_b)] = *pair else {
                continue;
            };
            let container_a = figure
                .box_named(name_a)
                .is_some_and(|d| d.container.is_some());
            let container_b = figure
                .box_named(name_b)
                .is_some_and(|d| d.container.is_some());
            if container_a != container_b {
                continue;
            }
            let track = row_track.unwrap_or_else(|| {
                rect_a
                    .y1
                    .saturating_sub(rect_a.y0)
                    .max(rect_b.y1.saturating_sub(rect_b.y0))
            });
            let Some(diff) = ragged_offset((rect_a.y0, rect_a.y1), (rect_b.y0, rect_b.y1), track)
            else {
                continue;
            };
            let diff_u = ceil_whole_units(diff);
            let mut diagnostic = Diagnostic::new(
                Code::W033,
                format!(
                    "Siblings '{}' and '{}' in the same row have tops {} units apart without \
                     sharing a middle or bottom (limit 0). No cure was found.",
                    name_a.as_str(),
                    name_b.as_str(),
                    number(diff_u.0),
                ),
            );
            for name in [name_a, name_b] {
                if let Some(decl) = figure.box_named(name) {
                    diagnostic.subjects.push(figure.subject(
                        Some(&ItemRef::Box(name.clone())),
                        &decl.name.path,
                        decl.name.span,
                    ));
                }
            }
            diagnostic.measurements.set("diff", diff_u);
            diagnostic.measurements.set("limit", Units(0));
            found.push(diagnostic);
        }
    }

    for (col, mut members) in by_col {
        if members.len() < 2 {
            continue;
        }
        members.sort_by_key(|&(row, name, _)| (row, name.as_str()));
        let col_track = sizes.and_then(|s| s.columns.get(col).copied());
        for pair in members.windows(2) {
            let [(_, name_a, rect_a), (_, name_b, rect_b)] = *pair else {
                continue;
            };
            let container_a = figure
                .box_named(name_a)
                .is_some_and(|d| d.container.is_some());
            let container_b = figure
                .box_named(name_b)
                .is_some_and(|d| d.container.is_some());
            if container_a != container_b {
                continue;
            }
            let track = col_track.unwrap_or_else(|| {
                rect_a
                    .x1
                    .saturating_sub(rect_a.x0)
                    .max(rect_b.x1.saturating_sub(rect_b.x0))
            });
            let Some(diff) = ragged_offset((rect_a.x0, rect_a.x1), (rect_b.x0, rect_b.x1), track)
            else {
                continue;
            };
            let diff_u = ceil_whole_units(diff);
            let mut diagnostic = Diagnostic::new(
                Code::W033,
                format!(
                    "Siblings '{}' and '{}' in the same column have lefts {} units apart without \
                     sharing a middle or right (limit 0). No cure was found.",
                    name_a.as_str(),
                    name_b.as_str(),
                    number(diff_u.0),
                ),
            );
            for name in [name_a, name_b] {
                if let Some(decl) = figure.box_named(name) {
                    diagnostic.subjects.push(figure.subject(
                        Some(&ItemRef::Box(name.clone())),
                        &decl.name.path,
                        decl.name.span,
                    ));
                }
            }
            diagnostic.measurements.set("diff", diff_u);
            diagnostic.measurements.set("limit", Units(0));
            found.push(diagnostic);
        }
    }
}

/// W033: ragged sibling pairs across the figure grid and all container grids.
pub(crate) fn findings(figure: &Figure, placed: &Placed) -> Vec<Diagnostic> {
    if figure.chart().is_some() || figure.sequence().is_some() || figure.timeline().is_some() {
        return Vec::new();
    }

    let mut box_rects: BTreeMap<&Name, Rect> = BTreeMap::new();
    for (item, what) in placed.scene().items.iter().zip(placed.items().iter()) {
        if item.role == Role::Box
            && let ItemRef::Box(name) = what
        {
            box_rects.insert(name, item.rect);
        }
    }

    let mut found = Vec::new();
    check_grid(figure, &figure.grid, None, placed, &box_rects, &mut found);
    for decl in &figure.boxes {
        if let Some(container) = &decl.container {
            check_grid(
                figure,
                &container.grid,
                Some(&decl.name.value),
                placed,
                &box_rects,
                &mut found,
            );
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent oracle checking start/end/centre alignment with exact i128 arithmetic.
    fn oracle(a: (i32, i32), b: (i32, i32), track_size: i32) -> Option<i64> {
        let (a0, a1) = (i128::from(a.0), i128::from(a.1));
        let (b0, b1) = (i128::from(b.0), i128::from(b.1));
        let d = (a0 - b0).abs();
        let start_aligned = a0 == b0;
        let end_aligned = a1 == b1;
        let centre_aligned = ((a0 + a1) - (b0 + b1)).abs() <= 1024;
        if !start_aligned && !end_aligned && !centre_aligned && d > 0 && d < i128::from(track_size)
        {
            Some(i64::try_from(d).unwrap_or(i64::MAX))
        } else {
            None
        }
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_siblings() {
        let mut seed: u64 = 0x3a66_0033_9876_5432;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            i32::try_from((seed >> 33) % 60).unwrap_or(0)
        };
        for _ in 0..2000 {
            let track = (20 + (next() % 40)) * 1024;
            let a0 = (next() % 25) * 1024;
            let a1 = a0 + (10 + (next() % 30)) * 1024;
            let b0 = (next() % 25) * 1024;
            let b1 = b0 + (10 + (next() % 30)) * 1024;
            assert_eq!(
                ragged_offset((a0, a1), (b0, b1), track),
                oracle((a0, a1), (b0, b1), track),
                "a=({a0},{a1}), b=({b0},{b1}), track={track}"
            );
        }
    }
}
