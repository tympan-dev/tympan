//! Track sizing for one grid: the content of each track, what spanning boxes add, the gaps,
//! and the kernel's [`size_tracks`] ([source and kit RFC, "Overrides"]; decision D3).
//!
//! [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides

use std::collections::BTreeMap;

use tympan_kernel::tracks::{Placed, Track, TrackError, size_tracks};
use tympan_model::figure::TrackSpec;
use tympan_model::geom::Insets;
use tympan_model::id::Name;
use tympan_model::span::Located;

use crate::block::{add, even_up, floor_whole, quotient, sub, to_i32, up_whole};

/// What one grid must have room for beyond its boxes, in sub-units. Every value is a least
/// size and is rounded up to a whole unit. A gap the figure fixes stays as fixed, and the
/// checker says whether what runs through it fits.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct GridDemand {
    /// The gap after column `n` (from 0), by `n`.
    pub column_gaps: BTreeMap<usize, i32>,
    /// The gap after row `n` (from 0), by `n`.
    pub row_gaps: BTreeMap<usize, i32>,
    /// The least height of row `n` (from 0), by `n`, for boxes that stand apart in it.
    pub rows: BTreeMap<usize, i32>,
    /// Room kept free on each side of the grid, inside the padding, for outer lanes.
    pub lanes: Insets,
}

/// The demands of every grid, by its container; `None` is the figure's grid.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Demand {
    /// One entry per grid that asks for anything.
    pub grids: BTreeMap<Option<Name>, GridDemand>,
    /// The least width and height of a box, for the ports on its sides. A width or height the
    /// figure fixes stays as fixed.
    pub boxes: BTreeMap<Name, (i32, i32)>,
}

impl Demand {
    /// Raises the gap after column `column` of a grid to at least `size`.
    pub fn require_column_gap(&mut self, grid: Option<&Name>, column: usize, size: i32) {
        let gaps = &mut self.grid(grid).column_gaps;
        let gap = gaps.entry(column).or_insert(0);
        *gap = (*gap).max(size);
    }

    /// Raises the gap after row `row` of a grid to at least `size`.
    pub fn require_row_gap(&mut self, grid: Option<&Name>, row: usize, size: i32) {
        let gaps = &mut self.grid(grid).row_gaps;
        let gap = gaps.entry(row).or_insert(0);
        *gap = (*gap).max(size);
    }

    /// Raises the least height of row `row` of a grid. A height the figure fixes stays as fixed.
    pub fn require_row(&mut self, grid: Option<&Name>, row: usize, size: i32) {
        let least = self.grid(grid).rows.entry(row).or_insert(0);
        *least = (*least).max(size);
    }

    /// Raises the least size of a box.
    pub fn require_box(&mut self, name: &Name, width: i32, height: i32) {
        let size = self.boxes.entry(name.clone()).or_insert((0, 0));
        *size = (size.0.max(width), size.1.max(height));
    }

    /// Raises the lane room of a grid to at least `room` on each side.
    pub fn require_lanes(&mut self, grid: Option<&Name>, room: Insets) {
        let lanes = &mut self.grid(grid).lanes;
        lanes.top = lanes.top.max(room.top);
        lanes.right = lanes.right.max(room.right);
        lanes.bottom = lanes.bottom.max(room.bottom);
        lanes.left = lanes.left.max(room.left);
    }

    /// Raises everything here to at least what `other` asks.
    pub(crate) fn cover(&mut self, other: &Demand) {
        for (key, of) in &other.grids {
            for (&column, &size) in &of.column_gaps {
                self.require_column_gap(key.as_ref(), column, size);
            }
            for (&row, &size) in &of.row_gaps {
                self.require_row_gap(key.as_ref(), row, size);
            }
            for (&row, &size) in &of.rows {
                self.require_row(key.as_ref(), row, size);
            }
            self.require_lanes(key.as_ref(), of.lanes);
        }
        for (name, &(width, height)) in &other.boxes {
            self.require_box(name, width, height);
        }
    }

    fn grid(&mut self, grid: Option<&Name>) -> &mut GridDemand {
        self.grids.entry(grid.cloned()).or_default()
    }
}

/// Where the columns and rows of one grid are, in canvas sub-units. The gap after column `n`
/// runs from `columns[n].end` to `columns[n + 1].start`.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Tracks {
    /// Left to right.
    pub columns: Vec<Placed>,
    /// Top to bottom.
    pub rows: Vec<Placed>,
}

/// One box along one axis.
#[derive(Clone, Copy)]
pub(crate) struct Extent {
    pub first: usize,
    pub span: usize,
    pub size: i64,
}

/// A fixed track, or run of tracks, smaller than what it must hold.
pub(crate) struct Misfit {
    pub track: usize,
    pub content: i64,
    pub fixed: i64,
}

pub(crate) enum AxisError {
    /// With the tracks as if the misfits were not fixed, so that sizing can go on and find
    /// the rest.
    Misfit(Vec<Misfit>, Vec<Placed>),
    TooLarge,
}

/// The gaps of one axis: a fixed gap as written (down to a whole unit), else the largest of
/// the kit's gap, the clearance and the demand (up to a whole unit).
pub(crate) fn gaps(
    count: usize,
    specs: Option<&[Located<TrackSpec>]>,
    least: i64,
    demand: Option<&BTreeMap<usize, i32>>,
) -> Vec<i64> {
    (0..count.saturating_sub(1))
        .map(
            |i| match specs.and_then(|list| list.get(i)).map(|spec| spec.value) {
                Some(TrackSpec::Fixed(size)) => floor_whole(i64::from(size).max(0)),
                Some(TrackSpec::Fit) | None => {
                    let asked = demand.and_then(|d| d.get(&i)).copied().unwrap_or(0);
                    up_whole(least.max(i64::from(asked)))
                }
            },
        )
        .collect()
}

/// Which gaps of an axis may grow: those the figure does not fix.
pub(crate) fn open_gaps(count: usize, specs: Option<&[Located<TrackSpec>]>) -> Vec<bool> {
    (0..count.saturating_sub(1))
        .map(|i| {
            !matches!(
                specs.and_then(|list| list.get(i)).map(|spec| spec.value),
                Some(TrackSpec::Fixed(_))
            )
        })
        .collect()
}

/// Sizes and places the tracks of one axis from 0. What a box that spans tracks lacks goes to
/// the gaps in its span that `open` marks, and to the tracks when it marks none.
pub(crate) fn axis(
    count: usize,
    specs: Option<&[Located<TrackSpec>]>,
    boxes: &[Extent],
    gaps: &mut [i64],
    open: &[bool],
) -> Result<Vec<Placed>, AxisError> {
    let fixed: Vec<Option<i64>> = (0..count)
        .map(|i| match specs.and_then(|list| list.get(i))?.value {
            TrackSpec::Fixed(size) => Some(floor_whole(i64::from(size).max(0))),
            TrackSpec::Fit => None,
        })
        .collect();
    let mut content = vec![0_i64; count];
    for extent in boxes.iter().filter(|e| e.span == 1) {
        if let Some(c) = content.get_mut(extent.first) {
            *c = (*c).max(extent.size);
        }
    }
    let mut spanning: Vec<&Extent> = boxes.iter().filter(|e| e.span > 1).collect();
    spanning.sort_by_key(|e| e.span);
    let mut misfits = Vec::new();
    for extent in spanning {
        widen(extent, &mut content, &fixed, gaps, open, &mut misfits);
    }

    let mut tracks: Vec<Track> = content
        .iter()
        .zip(&fixed)
        .map(|(&c, f)| Track {
            content: to_i32(c),
            fixed: f.map(to_i32),
        })
        .collect();
    let gaps: Vec<i32> = gaps.iter().map(|&g| to_i32(g)).collect();
    // The kernel names one misfit at a time: release that track and ask again.
    loop {
        match size_tracks(0, &tracks, &gaps) {
            Ok(placed) if misfits.is_empty() => return Ok(placed),
            Ok(placed) => return Err(AxisError::Misfit(misfits, placed)),
            Err(TrackError::Misfit {
                track,
                content,
                fixed,
            }) => {
                misfits.push(Misfit {
                    track,
                    content: i64::from(content),
                    fixed: i64::from(fixed),
                });
                match tracks.get_mut(track) {
                    Some(t) => t.fixed = None,
                    None => return Err(AxisError::TooLarge),
                }
            }
            // The other errors cannot arise from non-negative sizes and one gap per pair.
            Err(_) => return Err(AxisError::TooLarge),
        }
    }
}

/// Gives a spanning box the room it lacks, evenly to the open gaps it spans, or else to the
/// fit tracks, in steps of two units so that boxes and tracks stay even.
fn widen(
    extent: &Extent,
    content: &mut [i64],
    fixed: &[Option<i64>],
    gaps: &mut [i64],
    open: &[bool],
    misfits: &mut Vec<Misfit>,
) {
    let range = extent.first..extent.first.saturating_add(extent.span);
    let inner = extent.first..range.end.saturating_sub(1);
    let mut have = gaps
        .get(inner.clone())
        .map_or(0, |g| g.iter().fold(0, |sum, &v| add(sum, v)));
    let mut free = Vec::new();
    for i in range {
        match fixed.get(i).copied().flatten() {
            Some(size) => have = add(have, size),
            None => {
                have = add(have, content.get(i).copied().unwrap_or(0));
                free.push(i);
            }
        }
    }
    let short = sub(extent.size, have);
    if short <= 0 {
        return;
    }
    let between: Vec<usize> = inner
        .filter(|&i| open.get(i).copied().unwrap_or(false))
        .collect();
    let (sizes, free) = if between.is_empty() {
        (content, free)
    } else {
        (gaps, between)
    };
    let Ok(tracks) = i64::try_from(free.len()) else {
        return;
    };
    if tracks == 0 {
        misfits.push(Misfit {
            track: extent.first,
            content: extent.size,
            fixed: have,
        });
        return;
    }
    let step = even_up(1);
    let steps = quotient(even_up(short), step);
    let each = quotient(steps, tracks);
    let mut rest = sub(steps, each.saturating_mul(tracks));
    for i in free {
        let extra = i64::from(rest > 0);
        rest = sub(rest, extra);
        if let Some(c) = sizes.get_mut(i) {
            *c = add(*c, add(each, extra).saturating_mul(step));
        }
    }
}
