//! The tracks and boxes of one axis, read back from the solver or from the baseline.

use std::collections::BTreeMap;

use tympan_kernel::tracks::Placed as Track;
use tympan_model::figure::{Align, Area};
use tympan_model::id::Name;

use super::axis::Model;
use super::reach::{extent_on, span_on};
use super::{Axis, AxisResult};
use crate::block::{add, floor_whole, half, sub, to_i32};
use crate::overrides;
use crate::place::{Measured, MeasuredBox, Size, SizedGrid};
use crate::solve::Var;

/// Extracts the baseline 1D intervals directly when an axis has no cross-box coupling.
pub(super) fn baseline_axis<'a>(axis: Axis<'_, 'a>) -> AxisResult<'a> {
    let Axis { given, across } = axis;
    let (measured, baseline) = (given.measured, given.baseline);
    let mut grids = BTreeMap::new();
    for &(container, _) in &measured.grids {
        if let Some(tracks) = baseline.grids.get(&container.cloned()) {
            let list = if across {
                tracks.columns.clone()
            } else {
                tracks.rows.clone()
            };
            grids.insert(container, list);
        }
    }
    let mut boxes = BTreeMap::new();
    for decl in &measured.figure.boxes {
        if let Some(frame) = baseline.boxes.get(&decl.name.value) {
            boxes.insert(&decl.name.value, extent_on(frame.rect, across));
        }
    }
    AxisResult { grids, boxes }
}

/// Reconstructs all grid tracks and box bounds top-down from the solved variables plus direct
/// cell placement for uncoupled leaf boxes and uncoupled container subtrees.
pub(super) fn reconstruct<'a>(
    axis: Axis<'_, 'a>,
    model: &Model<'a>,
    solution: &[i64],
) -> AxisResult<'a> {
    let Axis { given, across } = axis;
    let measured = given.measured;
    let mut grids_out: BTreeMap<Option<&'a Name>, Vec<Track>> = BTreeMap::new();
    let mut boxes_out: BTreeMap<&'a Name, (i64, i64)> = BTreeMap::new();
    let mut uncoupled_origins: BTreeMap<Option<&'a Name>, i64> = BTreeMap::new();

    for &(container, grid) in &measured.grids {
        let origin = uncoupled_origins.get(&container).copied();
        let tracks = tracks_of(axis, model, solution, (container, origin));

        for area in grid.areas.value.areas() {
            let (Some(b), Some(&size)) =
                (measured.boxes.get(&area.name), given.sizes.get(&area.name))
            else {
                continue;
            };
            let (b0, b1) = if let Some(&rep) = model.box_reps.get(&area.name) {
                rep.bounds(solution)
            } else {
                place_in_cell(b, size, area, &tracks, across)
            };
            boxes_out.insert(&b.decl.name.value, (b0, b1));

            // If this box is a container whose own grid was not in `grid_vars`, record its inner
            // grid origin for the top-down walk.
            if !model.grid_vars.contains_key(&Some(&b.decl.name.value))
                && let Some(inner) = given.sized.get(&Some(&b.decl.name.value))
            {
                let origin = uncoupled_inner_origin(measured, b, inner, (b0, b1), across);
                uncoupled_origins.insert(Some(&b.decl.name.value), origin);
            }
        }

        grids_out.insert(container, tracks);
    }

    AxisResult {
        grids: grids_out,
        boxes: boxes_out,
    }
}

/// A grid's tracks: solved, or the sized ones moved to where its container ended up.
fn tracks_of<'a>(
    axis: Axis<'_, 'a>,
    model: &Model<'a>,
    solution: &[i64],
    (container, origin): (Option<&'a Name>, Option<i64>),
) -> Vec<Track> {
    let get = |v: Var| solution.get(v.0).copied().unwrap_or(0);
    if let Some(gv) = model.grid_vars.get(&container) {
        return gv
            .starts
            .iter()
            .zip(&gv.ends)
            .map(|(&s, &e)| Track {
                start: to_i32(get(s)),
                end: to_i32(get(e)),
            })
            .collect();
    }
    let (Some(sg), Some(origin)) = (axis.given.sized.get(&container), origin) else {
        return Vec::new();
    };
    let base = if axis.across { &sg.columns } else { &sg.rows };
    base.iter()
        .map(|t| Track {
            start: to_i32(add(i64::from(t.start), origin)),
            end: to_i32(add(i64::from(t.end), origin)),
        })
        .collect()
}

/// Places an uncoupled box directly inside its solved cell `[cell_start, cell_end]`.
fn place_in_cell(
    b: &MeasuredBox<'_>,
    size: Size,
    area: &Area,
    tracks: &[Track],
    across: bool,
) -> (i64, i64) {
    let (first, span) = span_on(area, across);
    let last = first.saturating_add(span).saturating_sub(1);
    let lo = tracks.get(first).map_or(0, |t| i64::from(t.start));
    let hi = tracks.get(last).map_or(lo, |t| i64::from(t.end));
    let is_container = b.decl.inside.container.is_some();
    let (ax, ay) = overrides::alignment(b.decl);
    let align = if across { ax } else { ay };
    let own = !b.style.shape.stretches();
    let fixed_dim = if across {
        b.decl.geometry.width.is_some()
    } else {
        b.decl.geometry.height.is_some()
    };
    let stretch = !own
        && !fixed_dim
        && match align {
            Some(Align::Stretch) => true,
            None => is_container,
            Some(Align::Start | Align::Center | Align::End) => false,
        };
    if stretch {
        return (lo, hi);
    }
    let dim = if across { size.width } else { size.height };
    let (hang_before, hang_after) = if across { b.hang() } else { (0, 0) };
    let start = match align {
        Some(Align::Start) => sub(lo, hang_before),
        Some(Align::End) => add(sub(hi, dim), hang_after),
        Some(Align::Center | Align::Stretch) | None => {
            if !across && span > 1 && span.checked_rem(2) == Some(1) {
                let mid = first.saturating_add(span >> 1);
                let m0 = tracks.get(mid).map_or(lo, |t| i64::from(t.start));
                let m1 = tracks.get(mid).map_or(hi, |t| i64::from(t.end));
                let y = add(m0, floor_whole(half(sub(sub(m1, m0), dim))));
                y.min(sub(hi, dim)).max(lo)
            } else {
                add(lo, floor_whole(half(sub(sub(hi, lo), dim))))
            }
        }
    };
    (start, add(start, dim))
}

fn uncoupled_inner_origin(
    measured: &Measured<'_>,
    b: &MeasuredBox<'_>,
    inner: &SizedGrid,
    (b0, b1): (i64, i64),
    across: bool,
) -> i64 {
    if across {
        let left = add(b0, inner.inset.left);
        let right = sub(b1, inner.inset.right);
        let spare = sub(sub(right, left), add(inner.width, inner.lanes.across()));
        add(left, add(floor_whole(half(spare)), inner.lanes.left))
    } else {
        let band = measured.band(b, b.head().1);
        let below = b.heading_below();
        let top = add(b0, inner.inset.top);
        let free_top = if below { top } else { add(top, band) };
        add(free_top, inner.lanes.top)
    }
}
