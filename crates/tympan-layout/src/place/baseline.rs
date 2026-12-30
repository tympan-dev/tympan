//! The placement of every box in the cells of its grid, before anything is aligned across
//! containers.

use std::collections::BTreeMap;

use tympan_kernel::scene::CANVAS_LIMIT;
use tympan_kernel::tracks::Placed as Track;
use tympan_kernel::{Rect, SUBUNITS_PER_UNIT};
use tympan_model::diag::Diagnostic;
use tympan_model::figure::{Align, Area};
use tympan_model::id::Name;

use super::{
    Arrangement, Frame, Measured, MeasuredBox, Sides, Size, SizedGrid, heading_strip, occupied,
    too_large,
};
use crate::block::{add, floor_whole, half, rect, sub, to_i32, up_whole};
use crate::grid::Tracks;
use crate::overrides;

/// The room the title and subtitle take above the grid.
pub(crate) struct Header {
    pub(crate) width: i64,
    /// Down to the grid's own padding, the gap under the title included.
    pub(crate) band: i64,
    /// How far down the title reaches; zero without one.
    pub(crate) title: i64,
}

impl Measured<'_> {
    pub(super) fn place_baseline(
        &self,
        sizes: &BTreeMap<&Name, Size>,
        sized: &BTreeMap<Option<&Name>, SizedGrid>,
    ) -> Result<Arrangement, Vec<Diagnostic>> {
        let refuse = || vec![too_large(self.figure)];
        let limit = i64::from(CANVAS_LIMIT);
        let over = |w: i64, h: i64| w > limit || h > limit;
        if sizes.values().any(|s| over(s.width, s.height))
            || sized.values().any(|g| over(g.width, g.height))
            || self.boxes.values().any(|b| over(b.head().0, b.head().1))
        {
            return Err(refuse());
        }
        let Some(root) = sized.get(&None) else {
            return Err(refuse());
        };
        let margin = Sides::new(self.kit.spacing.margin, 0);
        let header = header(self, margin);
        let (pad, lanes) = (root.inset, root.lanes);
        let across = add(add(root.width, lanes.across()), pad.across());
        let down = add(add(root.height, lanes.down()), pad.down());
        let width = up_whole(add(across.max(header.width), margin.across()));
        let height = add(add(header.band, down), margin.down());
        if over(width, height) {
            return Err(refuse());
        }

        let mut arrangement = Arrangement {
            border: Sides {
                top: add(margin.top, pad.top),
                right: add(margin.right, pad.right),
                bottom: add(margin.bottom, pad.bottom),
                left: add(margin.left, pad.left),
            },
            canvas: rect(0, 0, width, height),
            boxes: BTreeMap::new(),
            grids: BTreeMap::new(),
            title: header.title,
        };
        // The top left corner of each grid.
        let mut origins: BTreeMap<Option<&Name>, (i64, i64)> = BTreeMap::new();
        origins.insert(
            None,
            (
                add(margin.left, add(pad.left, lanes.left)),
                add(add(margin.top, header.band), add(pad.top, lanes.top)),
            ),
        );
        for &(container, grid) in &self.grids {
            let (Some(tracks), Some(&(x, y))) = (sized.get(&container), origins.get(&container))
            else {
                continue;
            };
            let shift = |list: &[Track], by: i64| -> Vec<Track> {
                list.iter()
                    .map(|t| Track {
                        start: to_i32(add(i64::from(t.start), by)),
                        end: to_i32(add(i64::from(t.end), by)),
                    })
                    .collect()
            };
            let placed = Tracks {
                columns: shift(&tracks.columns, x),
                rows: shift(&tracks.rows, y),
            };
            for area in grid.areas.value.areas() {
                let (Some(b), Some(&size)) = (self.boxes.get(&area.name), sizes.get(&area.name))
                else {
                    continue;
                };
                let headroom = self.headroom(&area.name);
                let frame = in_cell(b, size, area, &placed, headroom);
                let band = sized.get(&Some(&area.name)).and_then(|inner| {
                    let (origin, band) = within(self, b, inner, frame);
                    origins.insert(Some(&b.decl.name.value), origin);
                    band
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
            arrangement.grids.insert(container.cloned(), placed);
        }
        Ok(arrangement)
    }
}

/// The one place where the header is measured: every placement takes it from here.
pub(crate) fn header(measured: &Measured<'_>, margin: Sides) -> Header {
    let spacing = measured.kit.spacing;
    let (title_width, title_height) = measured
        .title
        .as_ref()
        .filter(|t| !t.is_empty())
        .map_or((0, 0), |t| (t.width, up_whole(t.height)));
    let (sub_width, sub_height) = measured
        .subtitle
        .as_ref()
        .filter(|t| !t.is_empty())
        .map_or((0, 0), |t| (t.width, up_whole(t.height)));
    let header_width = title_width.max(sub_width);
    let header_height = if title_height > 0 && sub_height > 0 {
        add(
            add(title_height, 4 * i64::from(SUBUNITS_PER_UNIT)),
            sub_height,
        )
    } else {
        add(title_height, sub_height)
    };
    let title_band = if header_height == 0 {
        0
    } else {
        add(
            sub(header_height, measured.title_lift),
            up_whole(i64::from(spacing.title_gap).max(0)),
        )
    };
    Header {
        width: header_width,
        band: title_band,
        title: if header_height == 0 {
            0
        } else {
            add(margin.top, sub(header_height, measured.title_lift))
        },
    }
}

/// The frame of a box in its cell of the tracks `placed`.
fn in_cell(b: &MeasuredBox<'_>, size: Size, area: &Area, placed: &Tracks, headroom: i64) -> Rect {
    let (left, right) = cell(&placed.columns, area.column, area.columns);
    let (top, bottom) = cell(&placed.rows, area.row, area.rows);
    let container = b.decl.inside.container.is_some();
    let (across, down) = overrides::alignment(b.decl);
    // Leaf boxes keep their own width (centring in their cell) unless `align =
    // "stretch"` asks; containers stretch across their column and row span by default.
    let own = !b.style.shape.stretches();
    let stretch_x = !own
        && b.decl.geometry.width.is_none()
        && match across {
            Some(Align::Stretch) => true,
            None => container,
            Some(Align::Start | Align::Center | Align::End) => false,
        };
    let stretch_y = !own
        && b.decl.geometry.height.is_none()
        && match down {
            Some(Align::Stretch) => true,
            None => container,
            Some(Align::Start | Align::Center | Align::End) => false,
        };
    let w = if stretch_x {
        sub(right, left)
    } else {
        size.width
    };
    let h = if stretch_y {
        sub(bottom, top)
    } else {
        size.height
    };
    let (before, after) = b.hang();
    let x = match across {
        Some(Align::Start) => sub(left, before),
        Some(Align::End) => add(sub(right, w), after),
        Some(Align::Center | Align::Stretch) | None => {
            add(left, floor_whole(half(sub(sub(right, left), w))))
        }
    };
    let y = if stretch_y {
        top
    } else {
        match down {
            Some(Align::Start | Align::Stretch) => top,
            Some(Align::End) => sub(bottom, h),
            // A person's body, not its whole box, stands on the middle of the row.
            Some(Align::Center) | None => {
                let above = floor_whole(half(headroom));
                sub(centred(&placed.rows, area, h), above).max(top)
            }
        }
    };
    rect(x, y, add(x, w), add(y, h))
}

/// Inside a container's border: where its grid starts, and the band of its heading.
fn within(
    measured: &Measured<'_>,
    b: &MeasuredBox<'_>,
    grid: &SizedGrid,
    frame: Rect,
) -> ((i64, i64), Option<Rect>) {
    let band = measured.band(b, b.head().1);
    let below = b.heading_below();
    let left = add(i64::from(frame.x0), grid.inset.left);
    let right = sub(i64::from(frame.x1), grid.inset.right);
    let top = add(i64::from(frame.y0), grid.inset.top);
    // What is left for the grid once the heading has its band. Spare height goes below the
    // inner grid so its first row stays directly under the heading.
    let free_top = if below { top } else { add(top, band) };
    let spare_x = sub(sub(right, left), add(grid.width, grid.lanes.across()));
    let origin = (
        add(left, add(floor_whole(half(spare_x)), grid.lanes.left)),
        add(free_top, grid.lanes.top),
    );
    let strip = (band > 0).then(|| heading_strip(b, grid, frame));
    (origin, strip)
}

/// Where the top of a box `height` tall goes: the middle of its cell, or of the middle row
/// when it covers an odd number of rows, so that lines from that row meet it in the middle. It
/// never leaves its cell.
fn centred(rows: &[Track], area: &Area, height: i64) -> i64 {
    let (top, bottom) = cell(rows, area.row, area.rows);
    let (from, to) = if area.rows.checked_rem(2) == Some(1) {
        let half_way = area.rows.checked_div(2).unwrap_or(0);
        cell(rows, area.row.saturating_add(half_way), 1)
    } else {
        (top, bottom)
    };
    let y = add(from, floor_whole(half(sub(sub(to, from), height))));
    y.min(sub(bottom, height)).max(top)
}

/// From the start of the first track of a cell to the end of its last.
fn cell(tracks: &[Track], first: usize, span: usize) -> (i64, i64) {
    let last = first.saturating_add(span).saturating_sub(1);
    let start = tracks.get(first).map_or(0, |t| i64::from(t.start));
    let end = tracks.get(last).map_or(start, |t| i64::from(t.end));
    (start, end)
}
