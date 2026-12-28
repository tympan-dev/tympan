//! Track sizing for one grid: the content of each track, what spanning boxes add, the gaps,
//! and the kernel's [`size_tracks`] ([source and kit RFC, "Overrides"]; decision D3).
//!
//! [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides

use std::collections::BTreeMap;

use tauten::brand::{BrandedVec, Id, with_brand};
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
#[tauten::ensures(result.len() == count.saturating_sub(1))]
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
        .collect::<Vec<_>>()
}

/// Which gaps of an axis may grow: those the figure does not fix.
#[tauten::ensures(result.len() == count.saturating_sub(1))]
pub(crate) fn open_gaps(count: usize, specs: Option<&[Located<TrackSpec>]>) -> Vec<bool> {
    (0..count.saturating_sub(1))
        .map(|i| {
            !matches!(
                specs.and_then(|list| list.get(i)).map(|spec| spec.value),
                Some(TrackSpec::Fixed(_))
            )
        })
        .collect::<Vec<_>>()
}

/// Per-track sizing state stored inside a [`BrandedVec`] so track indices cannot be mixed with
/// gap indices (`tauten::brand::Brand<'id>`).
#[derive(Clone, Copy)]
struct TrackSlot {
    content: i64,
    fixed: Option<i64>,
}

/// Per-gap sizing state stored inside a distinct [`BrandedVec`].
#[derive(Clone, Copy)]
struct GapSlot {
    size: i64,
    open: bool,
}

/// Sizes and places the tracks of one axis from 0. What a box that spans tracks lacks goes to
/// the gaps in its span that `open` marks, and to the tracks when it marks none.
#[tauten::requires(gaps.len() == count.saturating_sub(1) && open.len() <= count.saturating_sub(1))]
pub(crate) fn axis(
    count: usize,
    specs: Option<&[Located<TrackSpec>]>,
    boxes: &[Extent],
    gaps: &mut [i64],
    open: &[bool],
) -> Result<Vec<Placed>, AxisError> {
    let (mut tracks, final_gaps, mut misfits) = with_brand(|track_brand| {
        with_brand(|gap_brand| {
            let mut track_slots = BrandedVec::new(track_brand);
            let mut track_ids = Vec::with_capacity(count);
            for i in 0..count {
                let fixed = specs
                    .and_then(|list| list.get(i))
                    .and_then(|spec| match spec.value {
                        TrackSpec::Fixed(size) => Some(floor_whole(i64::from(size).max(0))),
                        TrackSpec::Fit => None,
                    });
                track_ids.push(track_slots.push(TrackSlot { content: 0, fixed }));
            }

            let mut gap_slots = BrandedVec::new(gap_brand);
            let mut gap_ids = Vec::with_capacity(gaps.len());
            for (i, &size) in gaps.iter().enumerate() {
                let is_open = open.get(i).copied().unwrap_or(false);
                gap_ids.push(gap_slots.push(GapSlot {
                    size,
                    open: is_open,
                }));
            }

            for extent in boxes.iter().filter(|e| e.span == 1) {
                if let Some(&tid) = track_ids.get(extent.first) {
                    let slot = track_slots.get_mut(tid);
                    slot.content = slot.content.max(extent.size);
                }
            }
            let mut spanning: Vec<&Extent> = boxes.iter().filter(|e| e.span > 1).collect();
            spanning.sort_by_key(|e| e.span);
            let mut misfits = Vec::new();
            for extent in spanning {
                widen(
                    extent,
                    &mut track_slots,
                    &track_ids,
                    &mut gap_slots,
                    &gap_ids,
                    &mut misfits,
                );
            }

            for (slot_out, &gid) in gaps.iter_mut().zip(&gap_ids) {
                *slot_out = gap_slots.get(gid).size;
            }
            let kernel_tracks: Vec<Track> = track_ids
                .iter()
                .map(|&tid| {
                    let slot = track_slots.get(tid);
                    Track {
                        content: to_i32(slot.content),
                        fixed: slot.fixed.map(to_i32),
                    }
                })
                .collect();
            let kernel_gaps: Vec<i32> = gap_ids
                .iter()
                .map(|&gid| to_i32(gap_slots.get(gid).size))
                .collect();
            (kernel_tracks, kernel_gaps, misfits)
        })
    });
    // The kernel names one misfit at a time: release that track and ask again.
    loop {
        match size_tracks(0, &tracks, &final_gaps) {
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
fn widen<'t, 'g>(
    extent: &Extent,
    tracks: &mut BrandedVec<'t, TrackSlot>,
    track_ids: &[Id<'t, usize>],
    gaps: &mut BrandedVec<'g, GapSlot>,
    gap_ids: &[Id<'g, usize>],
    misfits: &mut Vec<Misfit>,
) {
    let range = extent.first..extent.first.saturating_add(extent.span);
    let inner = extent.first..range.end.saturating_sub(1);
    let mut have = gap_ids.get(inner.clone()).map_or(0, |slice| {
        slice
            .iter()
            .fold(0, |sum, &gid| add(sum, gaps.get(gid).size))
    });
    let mut free_tracks = Vec::new();
    for i in range {
        if let Some(&tid) = track_ids.get(i) {
            let slot = tracks.get(tid);
            match slot.fixed {
                Some(size) => have = add(have, size),
                None => {
                    have = add(have, slot.content);
                    free_tracks.push(tid);
                }
            }
        }
    }
    let short = sub(extent.size, have);
    if short <= 0 {
        return;
    }
    let open_between: Vec<Id<'g, usize>> = inner
        .filter_map(|i| gap_ids.get(i).copied().filter(|&gid| gaps.get(gid).open))
        .collect();
    let count = if open_between.is_empty() {
        free_tracks.len()
    } else {
        open_between.len()
    };
    let Ok(slots) = i64::try_from(count) else {
        return;
    };
    if slots == 0 {
        misfits.push(Misfit {
            track: extent.first,
            content: extent.size,
            fixed: have,
        });
        return;
    }
    let step = even_up(1);
    let steps = quotient(even_up(short), step);
    let each = quotient(steps, slots);
    let mut rest = sub(steps, each.saturating_mul(slots));
    if !open_between.is_empty() {
        for gid in open_between {
            let extra = i64::from(rest > 0);
            rest = sub(rest, extra);
            let slot = gaps.get_mut(gid);
            slot.size = add(slot.size, add(each, extra).saturating_mul(step));
        }
    } else {
        for tid in free_tracks {
            let extra = i64::from(rest > 0);
            rest = sub(rest, extra);
            let slot = tracks.get_mut(tid);
            slot.content = add(slot.content, add(each, extra).saturating_mul(step));
        }
    }
}
