//! W037 (`full-gap`): "Full gap" ([reading rules RFC]).
//!
//! A column gap or row gap in a grid is more than 85% filled along some slice by edge labels or
//! parallel route legs passing through that channel.
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock; measured only.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::{Figure, Grid};
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;

/// Maximum allowed percentage of a gap channel filled by labels/routes (85%).
const MAX_FILL_PERCENT: i64 = 85;

/// One occupant clipped to a gap channel: `(across_lo, across_hi, along_lo, along_hi)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Occupant {
    across_lo: i32,
    across_hi: i32,
    along_lo: i32,
    along_hi: i32,
}

/// Ceiling division `num / den` for non-negative `num` and positive `den` (rounds against the
/// figure).
fn ceil_div(num: i128, den: i128) -> i64 {
    if den <= 0 || num <= 0 {
        return 0;
    }
    let q = num
        .saturating_add(den.saturating_sub(1))
        .checked_div(den)
        .unwrap_or_default();
    i64::try_from(q).unwrap_or(i64::MAX)
}

/// Pure integer evaluation of one gap channel of width `gap_size` sub-units.
///
/// Sweeps every `along_lo` event coordinate and computes the bounding across-span of all items
/// active on that slice (`item.along_lo <= coord && coord < item.along_hi`). Returns
/// `Some((fill_percent, max_span))` when `fill_percent > 85` (`20 * max_span > 17 * gap_size`).
fn evaluate_channel(gap_size: i64, items: &[Occupant]) -> Option<(i64, i64)> {
    if gap_size <= 0 || items.is_empty() {
        return None;
    }
    let mut max_span = 0_i64;
    for probe in items {
        let at = probe.along_lo;
        let mut lo = i32::MAX;
        let mut hi = i32::MIN;
        for item in items {
            if item.along_lo <= at && at < item.along_hi && item.across_lo < item.across_hi {
                lo = lo.min(item.across_lo);
                hi = hi.max(item.across_hi);
            }
        }
        if lo < hi {
            let span = i64::from(hi).saturating_sub(i64::from(lo));
            max_span = max_span.max(span);
        }
    }
    let clamped = max_span.min(gap_size);
    if clamped.saturating_mul(100) <= gap_size.saturating_mul(MAX_FILL_PERCENT) {
        return None;
    }
    let fill_percent = ceil_div(
        i128::from(clamped).saturating_mul(100),
        i128::from(gap_size),
    );
    Some((fill_percent, clamped))
}

fn pct_units(pct: i64) -> Units {
    Units(
        i32::try_from(pct)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    )
}

/// Collects edge labels and parallel channel segments inside `(x0, y0, x1, y1)`.
/// When `vertical_channel` is true (a column gap), across is X and along is Y, and only vertical
/// route segments (`w < h`) count beside edge labels. When false (a row gap), across is Y and
/// along is X, and only horizontal route segments (`h < w`) count beside edge labels.
fn channel_occupants(placed: &Placed, channel: Rect, vertical_channel: bool) -> Vec<Occupant> {
    let mut out = Vec::new();
    for (item, what) in placed.scene().items.iter().zip(placed.items().iter()) {
        let r = item.rect;
        if r.x0 >= channel.x1 || channel.x0 >= r.x1 || r.y0 >= channel.y1 || channel.y0 >= r.y1 {
            continue;
        }
        let include = match (item.role, what) {
            (Role::Label, ItemRef::EdgeLabel(_) | ItemRef::EndLabel(..)) => true,
            (Role::Segment, ItemRef::Edge(_)) => {
                let w = i64::from(r.x1).saturating_sub(i64::from(r.x0));
                let h = i64::from(r.y1).saturating_sub(i64::from(r.y0));
                if vertical_channel { w < h } else { h < w }
            }
            _ => false,
        };
        if !include {
            continue;
        }
        let clipped_x0 = r.x0.max(channel.x0);
        let clipped_x1 = r.x1.min(channel.x1);
        let clipped_y0 = r.y0.max(channel.y0);
        let clipped_y1 = r.y1.min(channel.y1);
        if clipped_x0 >= clipped_x1 || clipped_y0 >= clipped_y1 {
            continue;
        }
        let occ = if vertical_channel {
            Occupant {
                across_lo: clipped_x0,
                across_hi: clipped_x1,
                along_lo: clipped_y0,
                along_hi: clipped_y1,
            }
        } else {
            Occupant {
                across_lo: clipped_y0,
                across_hi: clipped_y1,
                along_lo: clipped_x0,
                along_hi: clipped_x1,
            }
        };
        out.push(occ);
    }
    out
}

fn check_grid(
    figure: &Figure,
    grid: &Grid,
    container: Option<&Name>,
    placed: &Placed,
    box_rects: &BTreeMap<&Name, Rect>,
    found: &mut Vec<Diagnostic>,
) {
    let areas = grid.areas.value.areas();
    if areas.is_empty() {
        return;
    }
    let mut grid_x0 = i32::MAX;
    let mut grid_y0 = i32::MAX;
    let mut grid_x1 = i32::MIN;
    let mut grid_y1 = i32::MIN;
    for area in areas {
        let Some(&r) = box_rects.get(&area.name) else {
            continue;
        };
        grid_x0 = grid_x0.min(r.x0);
        grid_y0 = grid_y0.min(r.y0);
        grid_x1 = grid_x1.max(r.x1);
        grid_y1 = grid_y1.max(r.y1);
    }
    if grid_x0 >= grid_x1 || grid_y0 >= grid_y1 {
        return;
    }

    let prefix = container.map_or_else(String::new, |c| format!("{}.", c.as_str()));
    let ncols = grid.areas.value.columns();
    for col in 0..ncols.saturating_sub(1) {
        let left_max = areas
            .iter()
            .filter(|a| a.column.saturating_add(a.columns) == col.saturating_add(1))
            .filter_map(|a| box_rects.get(&a.name).map(|r| r.x1))
            .max();
        let right_min = areas
            .iter()
            .filter(|a| a.column == col.saturating_add(1))
            .filter_map(|a| box_rects.get(&a.name).map(|r| r.x0))
            .min();
        let (Some(gx0), Some(gx1)) = (left_max, right_min) else {
            continue;
        };
        if gx1 <= gx0 {
            continue;
        }
        let channel = Rect {
            x0: gx0,
            y0: grid_y0,
            x1: gx1,
            y1: grid_y1,
        };
        let gap_size = i64::from(gx1).saturating_sub(i64::from(gx0));
        let occupants = channel_occupants(placed, channel, true);
        let Some((fill_percent, occupied)) = evaluate_channel(gap_size, &occupants) else {
            continue;
        };
        let gap_id = format!("{prefix}column_gap[{col}]");
        let (path, span) = grid
            .column_gaps
            .as_ref()
            .and_then(|g| g.get(col))
            .map_or((grid.areas.path.as_str(), grid.areas.span), |loc| {
                (loc.path.as_str(), loc.span)
            });
        let mut diagnostic = Diagnostic::new(
            Code::W037,
            format!(
                "Gap '{gap_id}' is {fill_percent}% filled by labels or routes (limit \
                 {MAX_FILL_PERCENT}%). No cure was found."
            ),
        );
        let mut subject = figure.subject(None, path, span);
        subject.id = Some(gap_id);
        diagnostic.subjects.push(subject);
        diagnostic
            .measurements
            .set("fill_percent", pct_units(fill_percent));
        diagnostic
            .measurements
            .set("limit", pct_units(MAX_FILL_PERCENT));
        diagnostic.measurements.set(
            "occupied",
            Units(i32::try_from(occupied).unwrap_or(i32::MAX)),
        );
        diagnostic
            .measurements
            .set("gap", Units(i32::try_from(gap_size).unwrap_or(i32::MAX)));
        found.push(diagnostic);
    }

    let nrows = grid.areas.value.rows();
    for row in 0..nrows.saturating_sub(1) {
        let top_max = areas
            .iter()
            .filter(|a| a.row.saturating_add(a.rows) == row.saturating_add(1))
            .filter_map(|a| box_rects.get(&a.name).map(|r| r.y1))
            .max();
        let bottom_min = areas
            .iter()
            .filter(|a| a.row == row.saturating_add(1))
            .filter_map(|a| box_rects.get(&a.name).map(|r| r.y0))
            .min();
        let (Some(gy0), Some(gy1)) = (top_max, bottom_min) else {
            continue;
        };
        if gy1 <= gy0 {
            continue;
        }
        let channel = Rect {
            x0: grid_x0,
            y0: gy0,
            x1: grid_x1,
            y1: gy1,
        };
        let gap_size = i64::from(gy1).saturating_sub(i64::from(gy0));
        let occupants = channel_occupants(placed, channel, false);
        let Some((fill_percent, occupied)) = evaluate_channel(gap_size, &occupants) else {
            continue;
        };
        let gap_id = format!("{prefix}row_gap[{row}]");
        let (path, span) = grid
            .row_gaps
            .as_ref()
            .and_then(|g| g.get(row))
            .map_or((grid.areas.path.as_str(), grid.areas.span), |loc| {
                (loc.path.as_str(), loc.span)
            });
        let mut diagnostic = Diagnostic::new(
            Code::W037,
            format!(
                "Gap '{gap_id}' is {fill_percent}% filled by labels or routes (limit \
                 {MAX_FILL_PERCENT}%). No cure was found."
            ),
        );
        let mut subject = figure.subject(None, path, span);
        subject.id = Some(gap_id);
        diagnostic.subjects.push(subject);
        diagnostic
            .measurements
            .set("fill_percent", pct_units(fill_percent));
        diagnostic
            .measurements
            .set("limit", pct_units(MAX_FILL_PERCENT));
        diagnostic.measurements.set(
            "occupied",
            Units(i32::try_from(occupied).unwrap_or(i32::MAX)),
        );
        diagnostic
            .measurements
            .set("gap", Units(i32::try_from(gap_size).unwrap_or(i32::MAX)));
        found.push(diagnostic);
    }
}

/// W037: column and row gaps crowded past 85% across any slice.
pub(crate) fn findings(figure: &Figure, placed: &Placed) -> Vec<Diagnostic> {
    if figure.charts().standalone().is_some()
        || figure.sequence().is_some()
        || figure.timeline().is_some()
    {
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
        if let Some(container) = &decl.inside.container {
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

    /// Independent integer grid-sampling oracle on unit coordinates along the channel.
    fn oracle(gap_size: i64, items: &[Occupant]) -> Option<(i64, i64)> {
        if gap_size <= 0 || items.is_empty() {
            return None;
        }
        let min_along = items.iter().map(|i| i.along_lo).min().unwrap();
        let max_along = items.iter().map(|i| i.along_hi).max().unwrap();
        let mut best = 0_i64;
        for y in min_along..max_along {
            let mut lo = i32::MAX;
            let mut hi = i32::MIN;
            for item in items {
                if item.along_lo <= y && y < item.along_hi && item.across_lo < item.across_hi {
                    lo = lo.min(item.across_lo);
                    hi = hi.max(item.across_hi);
                }
            }
            if lo < hi {
                best = best.max(i64::from(hi) - i64::from(lo));
            }
        }
        let clamped = best.min(gap_size);
        if i128::from(clamped) * 100 > i128::from(gap_size) * 85 {
            let pct = (i128::from(clamped) * 100 + i128::from(gap_size) - 1) / i128::from(gap_size);
            Some((i64::try_from(pct).unwrap_or(i64::MAX), clamped))
        } else {
            None
        }
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_channels() {
        let mut seed: u64 = 0xf011_0037_99aa_bbcc;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            i32::try_from((seed >> 33) % 40).unwrap_or(0)
        };
        for _ in 0..2000 {
            let gap = 10 + (next() % 30);
            let count = usize::try_from(next() % 6).unwrap_or(0);
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                let a0 = next() % gap;
                let a1 = (a0 + 1 + (next() % gap)).min(gap);
                let l0 = next() % 20;
                let l1 = l0 + 1 + (next() % 10);
                items.push(Occupant {
                    across_lo: a0,
                    across_hi: a1,
                    along_lo: l0,
                    along_hi: l1,
                });
            }
            assert_eq!(
                evaluate_channel(i64::from(gap), &items),
                oracle(i64::from(gap), &items),
                "gap={gap}, items={items:?}"
            );
        }
    }
}
