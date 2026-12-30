//! Port distribution along box sides and gap/margin/label room demands.
//!
//! - **Inputs:** [`Measured`] figure, current [`Arrangement`], active [`Plan`]s and (for label
//!   clearance demands) computed route polylines.
//! - **Outputs:** initialized [`Sides`] port tables, [`Demand`] additions for gaps, boxes and
//!   outer lanes, and label home stretches.
//! - **Preconditions:** every active plan has a chosen [`Way`] from [`super::plans`] and box
//!   frames are placed in [`Arrangement`].
//!
//! [`Plan`]: super::types::Plan
//! [`Sides`]: super::types::Sides
//! [`Way`]: super::types::Way

mod demand;
mod heading;
mod labels;
mod order;
mod reciprocal;
mod side;
mod sides;

use tympan_model::id::Name;

use crate::block::{add, sub, to_i32, up_whole};
use crate::grid::Demand;
use crate::place::{Arrangement, Measured};

use super::ways::{has_gap_after, own_area};

pub(super) use demand::{room_below_title, room_beside, room_between_rows, room_for_ends, upright};
pub(super) use labels::{air, align_homes, label_end, label_need, stretches};
pub(super) use reciprocal::{room_for_reciprocals, track_delta};
pub(super) use sides::sides;
/// The size of a gap of an arrangement.
pub(super) fn gap_size(
    arrangement: &Arrangement,
    grid: Option<&Name>,
    columns: bool,
    gap: usize,
) -> (i64, i64) {
    let list = arrangement
        .grids
        .get(&grid.cloned())
        .map(|t| if columns { &t.columns } else { &t.rows });
    let start = list
        .and_then(|l| l.get(gap))
        .map_or(0, |t| i64::from(t.end));
    let end = list
        .and_then(|l| l.get(gap.saturating_add(1)))
        .map_or(start, |t| i64::from(t.start));
    (start, end)
}

pub(super) fn require_gap(
    demand: &mut Demand,
    grid: Option<&Name>,
    columns: bool,
    gap: usize,
    size: i64,
) {
    if columns {
        demand.require_column_gap(grid, gap, to_i32(size));
    } else {
        demand.require_row_gap(grid, gap, to_i32(size));
    }
}

/// Grows a gap of the arrangement by `short`.
fn widen(
    arrangement: &Arrangement,
    grid: Option<&Name>,
    columns: bool,
    gap: usize,
    short: i64,
    need: &mut Demand,
) {
    let (start, end) = gap_size(arrangement, grid, columns, gap);
    require_gap(
        need,
        grid,
        columns,
        gap,
        up_whole(add(sub(end, start), short)),
    );
}

/// Grows the gap before the box `name`, left of it or above it, by `short`; nothing where the
/// box is the first of its grid.
fn widen_before(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    name: &Name,
    columns: bool,
    short: i64,
    need: &mut Demand,
) {
    let Some((grid, area)) = own_area(measured, name) else {
        return;
    };
    let first = if columns { area.column } else { area.row };
    if let Some(gap) = first.checked_sub(1) {
        widen(arrangement, grid, columns, gap, short, need);
    }
}

/// Grows the gap after the box `name`, right of it or below it, by `short`; nothing where the
/// box is the last of its grid.
fn widen_after(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    name: &Name,
    columns: bool,
    short: i64,
    need: &mut Demand,
) {
    let Some((grid, area)) = own_area(measured, name) else {
        return;
    };
    let (first, span) = if columns {
        (area.column, area.columns)
    } else {
        (area.row, area.rows)
    };
    if has_gap_after(measured, grid, columns, area) {
        let gap = first.saturating_add(span).saturating_sub(1);
        widen(arrangement, grid, columns, gap, short, need);
    }
}
