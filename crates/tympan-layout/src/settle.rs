//! Boxes that have room in their row move to stand level with what they are joined to, so that
//! a line between neighbours leaves and enters the middle of a side.
//!
//! Only a box without boxes of its own, that the author placed neither by `offset` nor by
//! `align`, moves, and only up and down within its cell. A box with no room there stays, and
//! others come to it.

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::Rect;
use tympan_model::figure::{Area, Side};
use tympan_model::id::Name;

use crate::block::{add, floor_whole, half, rect, sub};
use crate::outline;
use crate::overrides;
use crate::place::{Arrangement, Measured};
use crate::route::own_area;

/// One box along the columns' cross axis.
struct Level<'a> {
    grid: Option<&'a Name>,
    area: &'a Area,
    frame: Rect,
    /// How far below the middle of the frame a level line meets the box, for a shape whose
    /// sides are not the frame's.
    drop: i64,
    /// The top and bottom of its cell, when it may move there.
    cell: Option<(i64, i64)>,
}

impl Level<'_> {
    fn height(&self) -> i64 {
        sub(i64::from(self.frame.y1), i64::from(self.frame.y0))
    }

    /// Where a level line meets the box.
    fn middle(&self) -> i64 {
        add(
            half(add(i64::from(self.frame.y0), i64::from(self.frame.y1))),
            self.drop,
        )
    }

    fn slack(&self) -> i64 {
        self.cell
            .map_or(0, |(top, bottom)| sub(sub(bottom, top), self.height()))
    }
}

fn level<'a>(
    measured: &Measured<'a>,
    arrangement: &Arrangement,
    name: &'a Name,
) -> Option<Level<'a>> {
    let grid = measured.figure.parent_of(name);
    let (_, area) = own_area(measured, name)?;
    let frame = arrangement.boxes.get(name)?.rect;
    let decl = measured.boxes.get(name)?.decl;
    let free = decl.container.is_none()
        && decl.offset.is_none()
        && !overrides::placed(overrides::alignment(decl).1);
    let cell = arrangement
        .grids
        .get(&grid.cloned())
        .filter(|_| free)
        .and_then(|tracks| {
            let first = tracks.rows.get(area.row)?;
            let last = tracks
                .rows
                .get(area.row.checked_add(area.rows)?.checked_sub(1)?)?;
            Some((i64::from(first.start), i64::from(last.end)))
        });
    let (low, high) = outline::within(measured, name, Side::E, frame);
    let drop = sub(
        half(add(low, high)),
        half(add(i64::from(frame.y0), i64::from(frame.y1))),
    );
    Some(Level {
        grid,
        area,
        frame,
        drop,
        cell,
    })
}

/// The two ends of a line that could run straight and level: each box and its side.
pub(crate) type Joined<'a> = [(&'a Name, u8); 2];

/// The pairs worth making level. A side with one line may be met. A box with several lines on a
/// side comes only to the one among them that cannot move, so that a fork or a hub stays as it
/// is, evenly between its partners.
fn pairs<'a>(
    lines: &[Joined<'a>],
    boxes: &BTreeMap<&'a Name, Level<'a>>,
) -> Vec<(&'a Name, &'a Name)> {
    let on = |end: (&'a Name, u8)| {
        lines.iter().filter_map(move |&[a, b]| {
            if a == end {
                Some(b)
            } else if b == end {
                Some(a)
            } else {
                None
            }
        })
    };
    let fixed = |name: &'a Name| boxes.get(name).is_none_or(|b| b.slack() <= 0);
    // Whether `end` may come to `other`.
    let comes = |end: (&'a Name, u8), other: (&'a Name, u8)| {
        on(other).count() == 1
            && (on(end).count() == 1
                || (fixed(other.0) && on(end).filter(|p| fixed(p.0)).count() == 1))
    };
    lines
        .iter()
        .filter(|&&[a, b]| comes(a, b) || comes(b, a))
        .map(|&[a, b]| (a.0, b.0))
        .collect()
}

/// Moves what can move to stand level across the lines given, in the order of the edges.
/// Returns whether anything moved.
pub(crate) fn settle<'a>(
    measured: &Measured<'a>,
    arrangement: &mut Arrangement,
    lines: &[Joined<'a>],
) -> bool {
    let mut boxes: BTreeMap<&Name, Level<'a>> = BTreeMap::new();
    for &[a, b] in lines {
        for name in [a.0, b.0] {
            if let Some(found) = level(measured, arrangement, name) {
                boxes.insert(name, found);
            }
        }
    }
    let pairs = pairs(lines, &boxes);
    let mut settled: BTreeSet<&Name> = boxes
        .iter()
        .filter(|(_, b)| b.slack() <= 0)
        .map(|(&name, _)| name)
        .collect();
    let mut moved = false;
    loop {
        // What had no room to move calls first: what came to it is followed only then.
        let next = pairs
            .iter()
            .filter_map(|&(a, b)| match (settled.contains(a), settled.contains(b)) {
                (true, false) => Some((a, b)),
                (false, true) => Some((b, a)),
                (true, true) | (false, false) => None,
            })
            .min_by_key(|(anchor, _)| boxes.get(anchor).map_or(0, Level::slack));
        if let Some((anchor, mover)) = next {
            settled.insert(mover);
            moved |= level_with(measured, arrangement, &mut boxes, anchor, mover);
            continue;
        }
        // Nothing is joined to what stands: the box with the least room stands next.
        let Some(first) = pairs
            .iter()
            .flat_map(|&(a, b)| [a, b])
            .filter(|name| !settled.contains(name))
            .min_by_key(|name| boxes.get(name).map_or(0, Level::slack))
        else {
            return moved;
        };
        settled.insert(first);
    }
}

fn level_with<'a>(
    measured: &Measured<'a>,
    arrangement: &mut Arrangement,
    boxes: &mut BTreeMap<&'a Name, Level<'a>>,
    anchor: &'a Name,
    mover: &'a Name,
) -> bool {
    let (Some(to), Some(from)) = (boxes.get(anchor).map(Level::middle), boxes.get(mover)) else {
        return false;
    };
    let Some((top, bottom)) = from.cell else {
        return false;
    };
    let y = floor_whole(sub(sub(to, from.drop), half(from.height())));
    let end = add(y, from.height());
    if y == i64::from(from.frame.y0) || y < top || end > bottom {
        return false;
    }
    // Boxes side by side in one row that stand level stay so.
    let abreast = measured.boxes.keys().any(|&other| {
        other != mover
            && level(measured, arrangement, other).is_some_and(|b| {
                b.grid == from.grid
                    && b.area.row == from.area.row
                    && b.area.rows == from.area.rows
                    && b.middle() == from.middle()
                    && b.height() == from.height()
                    && b.cell.is_some()
            })
    });
    if abreast {
        return false;
    }
    let moved = rect(i64::from(from.frame.x0), y, i64::from(from.frame.x1), end);
    if let Some(frame) = arrangement.boxes.get_mut(mover) {
        frame.rect = moved;
    }
    if let Some(b) = boxes.get_mut(mover) {
        b.frame = moved;
    }
    true
}
