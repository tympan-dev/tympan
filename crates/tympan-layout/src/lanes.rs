//! Lanes and the other routes no simple shape gives: where the tracks of each lane run and the
//! room they need, the corners of a self-loop, and the search that takes a route round what is
//! in its way.
//!
//! A lane is a channel outside the grid that holds both ends of its edges, or in one of that
//! grid's inner gaps. The edges of one lane take a track each in edge order, the first nearest
//! the boxes.

mod around;

use tympan_model::figure::{Lane, Side};
use tympan_model::geom::Insets;
use tympan_model::id::Name;

use crate::block::{add, floor_whole, half, sub, to_i32, up_whole};
use crate::grid::Demand;
use crate::place::Arrangement;
use crate::search::Point;

pub(crate) use around::Around;

/// Whether a lane's tracks run level.
pub(crate) fn level(lane: Lane) -> bool {
    matches!(lane, Lane::Above | Lane::Below | Lane::Row(_))
}

/// A lane as something to group by.
pub(crate) fn key(lane: Lane) -> (u8, usize) {
    match lane {
        Lane::Above => (0, 0),
        Lane::Below => (1, 0),
        Lane::Left => (2, 0),
        Lane::Right => (3, 0),
        Lane::Row(n) => (4, n.get()),
        Lane::Column(n) => (5, n.get()),
    }
}

/// One edge of a lane: how much room its label takes across the lane, and the distances of its
/// style.
#[derive(Clone, Copy)]
pub(crate) struct Member {
    pub plan: usize,
    /// The label's height in a level lane, its width in an upright one; zero without one.
    pub label: i64,
    pub lead: i64,
    pub pitch: i64,
    pub stroke: i64,
    pub gap: i64,
}

impl Member {
    /// The room the label takes beside its line.
    fn beside(self) -> i64 {
        if self.label > 0 {
            add(self.label, add(self.gap, self.gap))
        } else {
            0
        }
    }
}

/// The coordinate of each member's track, with the room the lane needs added to `need`. A lane
/// in an inner gap that the grid does not have has no tracks.
pub(crate) fn tracks(
    arrangement: &Arrangement,
    need: &mut Demand,
    grid: Option<&Name>,
    lane: Lane,
    (members, loops): (&[Member], i64),
) -> Vec<(usize, i64)> {
    let Some(tracks) = arrangement.grids.get(&grid.cloned()) else {
        return Vec::new();
    };
    // A label goes above a level line and right of an upright one: beyond the line in the
    // lanes above and to the right, between it and the boxes in those below and to the left.
    let beyond = matches!(lane, Lane::Above | Lane::Right);
    let mut offsets = Vec::with_capacity(members.len());
    // A lane starts beyond the self-loops on the same side of the grid.
    let mut offset = loops;
    let mut last = 0;
    for (i, m) in members.iter().enumerate() {
        let step = if i == 0 {
            if beyond {
                m.lead
            } else {
                m.lead.max(m.beside())
            }
        } else {
            let label = if beyond { last } else { m.beside() };
            m.pitch.max(add(label, m.stroke))
        };
        offset = up_whole(add(offset, step));
        last = m.beside();
        offsets.push((m.plan, offset));
    }
    let room = up_whole(add(offset, if beyond { last } else { 0 }));
    match lane {
        Lane::Above | Lane::Below | Lane::Left | Lane::Right => {
            let list = if level(lane) {
                &tracks.rows
            } else {
                &tracks.columns
            };
            let (first, end) = (
                list.first().map_or(0, |t| i64::from(t.start)),
                list.last().map_or(0, |t| i64::from(t.end)),
            );
            let room = to_i32(room);
            let mut insets = Insets::default();
            let (side, from, outward) = match lane {
                Lane::Above => (&mut insets.top, first, -1),
                Lane::Left => (&mut insets.left, first, -1),
                Lane::Below => (&mut insets.bottom, end, 1),
                Lane::Right | Lane::Row(_) | Lane::Column(_) => (&mut insets.right, end, 1),
            };
            *side = room;
            need.require_lanes(grid, insets);
            offsets
                .into_iter()
                .map(|(p, o)| (p, add(from, o.saturating_mul(outward))))
                .collect()
        }
        Lane::Row(n) | Lane::Column(n) => {
            let list = if level(lane) {
                &tracks.rows
            } else {
                &tracks.columns
            };
            let gap = n.get().saturating_sub(1);
            let (Some(before), Some(after)) = (list.get(gap), list.get(n.get())) else {
                return Vec::new();
            };
            let lead = members.iter().map(|m| m.lead).max().unwrap_or(0);
            let first = offsets.first().map_or(0, |o| o.1);
            let span = sub(offset, first);
            let beside = members.iter().map(|m| m.beside()).max().unwrap_or(0);
            let size = to_i32(add(add(lead.max(beside), lead), span));
            if level(lane) {
                need.require_row_gap(grid, gap, size);
            } else {
                need.require_column_gap(grid, gap, size);
            }
            let (start, end) = (i64::from(before.end), i64::from(after.start));
            // Centred, the labels' side the roomier.
            let spare = sub(sub(end, start), span);
            let shift = if level(lane) {
                half(beside).min(half(spare))
            } else {
                sub(0, half(beside).min(half(spare)))
            };
            let base = add(add(start, half(spare)), shift.max(sub(0, half(spare))));
            offsets
                .into_iter()
                .map(|(p, o)| (p, floor_whole(add(base, sub(o, first)))))
                .collect()
        }
    }
}

/// The corners of a self-loop: out of `leave` at `from`, and back into `enter` at `to`,
/// `reach` clear of the box. Handles both corner loops (`leave != enter`) and same-side U-loops
/// (`leave == enter`).
pub(crate) fn looped(from: Point, to: Point, leave: Side, enter: Side, reach: i64) -> Vec<Point> {
    if leave == enter {
        return match leave {
            Side::N => {
                let y = sub(from.1, reach);
                vec![from, (from.0, y), (to.0, y), to]
            }
            Side::S => {
                let y = add(from.1, reach);
                vec![from, (from.0, y), (to.0, y), to]
            }
            Side::E => {
                let x = add(from.0, reach);
                vec![from, (x, from.1), (x, to.1), to]
            }
            Side::W => {
                let x = sub(from.0, reach);
                vec![from, (x, from.1), (x, to.1), to]
            }
        };
    }
    let y = if leave == Side::N {
        sub(from.1, reach)
    } else {
        add(from.1, reach)
    };
    let x = if enter == Side::W {
        sub(to.0, reach)
    } else {
        add(to.0, reach)
    };
    vec![from, (from.0, y), (x, y), (x, to.1), to]
}
