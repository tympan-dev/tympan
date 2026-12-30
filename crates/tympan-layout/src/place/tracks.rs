//! The size of a grid: its tracks from the boxes in them, and the gaps between.

use std::collections::BTreeMap;

use tympan_kernel::tracks::Placed as Track;
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::{Area, Figure, Grid, TrackSpec};
use tympan_model::id::{ItemRef, Name};
use tympan_model::span::Located;

use super::{Measured, Sides, Size, SizedGrid, needed, too_large, written};
use crate::block::{add, floor_whole, sub, to_i32};
use crate::grid::{AxisError, Extent, GridDemand, axis, gaps, open_gaps};
use crate::overrides;

impl Measured<'_> {
    pub(super) fn size_grid(
        &self,
        container: Option<&Name>,
        grid: &Grid,
        demand: &GridDemand,
        sizes: &BTreeMap<&Name, Size>,
        found: &mut Vec<Diagnostic>,
    ) -> Option<SizedGrid> {
        let areas = &grid.areas.value;
        let spacing = self.kit.spacing;
        let clearance = i64::from(spacing.clearance).max(0);
        let mut column_gaps = gaps(
            areas.columns(),
            grid.column_gaps.as_deref(),
            i64::from(spacing.column_gap).max(clearance),
            Some(&demand.column_gaps),
        );
        let mut row_gaps = gaps(
            areas.rows(),
            grid.row_gaps.as_deref(),
            i64::from(spacing.row_gap).max(clearance),
            Some(&demand.row_gaps),
        );
        let col_gaps_min = column_gaps.clone();
        let row_gaps_min = row_gaps.clone();
        let (columns, col_misfit) = tracks(
            self.figure,
            (container, "Column"),
            areas.columns(),
            grid.columns.as_deref(),
            &extents(self, grid, demand, sizes, true),
            &mut column_gaps,
            // Boxes fill their columns, so a span widens the columns themselves.
            &[],
            found,
        );
        let open_cols = open_gaps(areas.columns(), grid.column_gaps.as_deref());
        let open = open_gaps(areas.rows(), grid.row_gaps.as_deref());
        let (rows, row_misfit) = tracks(
            self.figure,
            (container, "Row"),
            areas.rows(),
            grid.rows.as_deref(),
            &extents(self, grid, demand, sizes, false),
            &mut row_gaps,
            &open,
            found,
        );
        let (columns, rows) = (columns?, rows?);
        let col_fixed = active_fixed(areas.columns(), grid.columns.as_deref(), col_misfit);
        let row_fixed = active_fixed(areas.rows(), grid.rows.as_deref(), row_misfit);

        let style = container
            .and_then(|name| self.boxes.get(name))
            .map(|b| &b.style);
        let padding = grid
            .padding
            .as_ref()
            .map(|p| p.value)
            .or(style.map(|s| s.padding));
        let end = |tracks: &[Track]| tracks.last().map_or(0, |t| i64::from(t.end));
        Some(SizedGrid {
            width: end(&columns),
            height: end(&rows),
            columns,
            rows,
            inset: Sides::new(padding.unwrap_or_default(), style.map_or(0, |s| s.stroke)),
            lanes: Sides::new(demand.lanes, 0),
            col_gaps_min,
            row_gaps_min,
            col_gap_fixed: open_cols.into_iter().map(|is_open| !is_open).collect(),
            row_gap_fixed: open.into_iter().map(|is_open| !is_open).collect(),
            col_fixed,
            row_fixed,
        })
    }
}

/// What each box of a grid asks of its columns (`across`) or of its rows.
fn extents(
    measured: &Measured<'_>,
    grid: &Grid,
    demand: &GridDemand,
    sizes: &BTreeMap<&Name, Size>,
    across: bool,
) -> Vec<Extent> {
    let areas = &grid.areas.value;
    let extent = |area: &Area| {
        let size = sizes.get(&area.name)?;
        Some(if across {
            Extent {
                first: area.column,
                span: area.columns,
                size: size.width,
            }
        } else {
            Extent {
                first: area.row,
                span: area.rows,
                size: add(size.height, measured.headroom(&area.name)),
            }
        })
    };
    let mut all: Vec<Extent> = areas.areas().iter().filter_map(extent).collect();
    if !across {
        all.extend(demand.rows.iter().map(|(&first, &size)| Extent {
            first,
            span: 1,
            size: size.into(),
        }));
    }
    all
}

fn active_fixed(
    count: usize,
    specs: Option<&[Located<TrackSpec>]>,
    misfit: bool,
) -> Vec<Option<i64>> {
    (0..count)
        .map(|i| {
            if misfit {
                return None;
            }
            match specs.and_then(|list| list.get(i))?.value {
                TrackSpec::Fixed(size) => Some(floor_whole(i64::from(size).max(0))),
                TrackSpec::Fit => None,
            }
        })
        .collect()
}

/// The tracks of an axis. Where a fixed size does not hold its content, that is reported
/// and the axis is sized as if all of it were `fit`: what the figure is then laid out to is
/// what it would be without those sizes, not a track that took the whole shortfall.
#[expect(
    clippy::too_many_arguments,
    reason = "one axis of a grid: its names, its count, specs, boxes and gaps"
)]
fn tracks(
    figure: &Figure,
    (container, axis_name): (Option<&Name>, &str),
    count: usize,
    specs: Option<&[Located<TrackSpec>]>,
    extents: &[Extent],
    gaps: &mut [i64],
    open: &[bool],
    found: &mut Vec<Diagnostic>,
) -> (Option<Vec<Track>>, bool) {
    let before = gaps.to_vec();
    let result = axis(count, specs, extents, gaps, open);
    let misfit = matches!(result, Err(AxisError::Misfit(..)));
    let tracks = fitted(figure, container, axis_name, specs, result, found);
    if !misfit {
        return (tracks, false);
    }
    gaps.copy_from_slice(&before);
    let result = axis(count, None, extents, gaps, open);
    (
        fitted(figure, container, axis_name, None, result, found),
        true,
    )
}

/// What [`axis`] made of an axis, or `None` when the figure is too large. A misfit is
/// reported and sizing goes on, to find the rest.
fn fitted(
    figure: &Figure,
    container: Option<&Name>,
    axis_name: &str,
    specs: Option<&[Located<TrackSpec>]>,
    result: Result<Vec<Track>, AxisError>,
    found: &mut Vec<Diagnostic>,
) -> Option<Vec<Track>> {
    match result {
        Ok(tracks) => Some(tracks),
        Err(AxisError::TooLarge) => {
            found.push(too_large(figure));
            None
        }
        Err(AxisError::Misfit(misfits, tracks)) => {
            for misfit in misfits {
                let number = misfit.track.saturating_add(1);
                let grid =
                    container.map_or_else(|| "the figure".to_owned(), |name| format!("'{name}'"));
                let short = sub(misfit.content, misfit.fixed);
                let mut diagnostic = Diagnostic::new(
                    Code::G010,
                    format!(
                        "{axis_name} {number} of {grid} is fixed {} units short of its \
                         content, which needs {}.",
                        needed(short),
                        needed(misfit.content),
                    ),
                );
                let spec = specs.and_then(|list| {
                    list.iter()
                        .skip(misfit.track)
                        .find(|s| matches!(s.value, TrackSpec::Fixed(_)))
                });
                if let Some(spec) = spec {
                    if let TrackSpec::Fixed(size) = spec.value {
                        let set = format!(" (set here: {} = {})", spec.path, written(size.into()));
                        diagnostic.message = overrides::set_here(&diagnostic.message, &set);
                    }
                    let item = container.map(|name| ItemRef::Box(name.clone()));
                    diagnostic
                        .subjects
                        .push(figure.subject(item.as_ref(), &spec.path, spec.span));
                }
                let measurements = &mut diagnostic.measurements;
                measurements.set("content", Units(to_i32(misfit.content)));
                measurements.set("fixed", Units(to_i32(misfit.fixed)));
                measurements.set("shortfall", Units(to_i32(short)));
                found.push(diagnostic);
            }
            Some(tracks)
        }
    }
}
