//! The solved tracks and boxes written into the arrangement.

use std::collections::BTreeMap;

use tympan_kernel::tracks::Placed as Track;
use tympan_model::id::Name;

use super::AxisResult;
use crate::block::{add, rect, to_i32};
use crate::grid::Tracks;
use crate::overrides;
use crate::place::{Arrangement, Frame, Measured, SizedGrid, heading_strip, occupied};

/// Walk grids top-down so a container's explicit `offset` shifts its grid and descendants
/// together while leaving every other box and gap untouched.
pub(super) fn walk(
    measured: &Measured<'_>,
    sized: &BTreeMap<Option<&Name>, SizedGrid>,
    (x_sol, y_sol): (&AxisResult<'_>, &AxisResult<'_>),
    nudged: bool,
    arrangement: &mut Arrangement,
) {
    let mut grid_shifts: BTreeMap<Option<&Name>, (i64, i64)> = BTreeMap::new();
    grid_shifts.insert(None, (0, 0));

    for &(container, grid) in &measured.grids {
        let shift = grid_shifts.get(&container).copied().unwrap_or((0, 0));
        let cols = x_sol
            .grids
            .get(&container)
            .map_or_else(Vec::new, |list| shift_tracks(list, shift.0));
        let rows = y_sol
            .grids
            .get(&container)
            .map_or_else(Vec::new, |list| shift_tracks(list, shift.1));
        arrangement.grids.insert(
            container.cloned(),
            Tracks {
                columns: cols,
                rows,
            },
        );

        for area in grid.areas.value.areas() {
            let Some(b) = measured.boxes.get(&area.name) else {
                continue;
            };
            let Some(&(x0, x1)) = x_sol.boxes.get(&area.name) else {
                continue;
            };
            let Some(&(y0, y1)) = y_sol.boxes.get(&area.name) else {
                continue;
            };
            let own_off = if nudged {
                overrides::offset(b.decl)
            } else {
                (0, 0)
            };
            let total_shift = (add(shift.0, own_off.0), add(shift.1, own_off.1));
            let frame = rect(
                add(x0, total_shift.0),
                add(y0, total_shift.1),
                add(x1, total_shift.0),
                add(y1, total_shift.1),
            );
            let band = sized.get(&Some(&area.name)).and_then(|inner| {
                grid_shifts.insert(Some(&b.decl.name.value), total_shift);
                (measured.band(b, b.head().1) > 0).then(|| heading_strip(b, inner, frame))
            });
            let heading = band.map(|band| occupied(b, band));
            arrangement.boxes.insert(
                area.name.clone(),
                Frame {
                    rect: frame,
                    heading,
                    band,
                },
            );
        }
    }
}

fn shift_tracks(list: &[Track], by: i64) -> Vec<Track> {
    list.iter()
        .map(|t| Track {
            start: to_i32(add(i64::from(t.start), by)),
            end: to_i32(add(i64::from(t.end), by)),
        })
        .collect()
}
