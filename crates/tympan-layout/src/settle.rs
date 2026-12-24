//! Boxes that have room in their row move to stand level with what they are joined to, so that
//! a line between neighbours leaves and enters the middle of a side.
//!
//! Only a box without boxes of its own, that the author placed neither by `offset` nor by
//! `align`, moves, and only up and down within its cell. A box with no room there stays, and
//! others come to it.
//!
//! A line at a row of a table meets the box at the middle of the row and not of the box. Two
//! tables of one row of a grid that are joined row to row are placed together, those rows level,
//! and the row of the grid is made tall enough for that ([`room`]).

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::Rect;
use tympan_model::figure::{Area, Side, TrackSpec};
use tympan_model::id::Name;

use crate::block::{add, floor_whole, half, rect, sub, to_i32};
use crate::grid::Demand;
use crate::outline;
use crate::overrides;
use crate::place::{Arrangement, Measured};
use crate::route::own_area;

/// One box along the columns' cross axis.
struct Level<'a> {
    grid: Option<&'a Name>,
    area: &'a Area,
    frame: Rect,
    /// How far below the top of the frame a level line meets the box where it names no row: the
    /// middle, but for a shape whose sides are not the frame's.
    middle: i64,
    /// The top and bottom of its cell, when it may move there.
    cell: Option<(i64, i64)>,
}

impl Level<'_> {
    fn height(&self) -> i64 {
        sub(i64::from(self.frame.y1), i64::from(self.frame.y0))
    }

    /// Where a level line meets the box, at a row that far below its top or at none.
    fn meets(&self, row: Option<i64>) -> i64 {
        add(i64::from(self.frame.y0), row.unwrap_or(self.middle))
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
    let middle = sub(half(add(low, high)), i64::from(frame.y0));
    Some(Level {
        grid,
        area,
        frame,
        middle,
        cell,
    })
}

/// One end of a line that could run straight and level: the box, its side, and how far below the
/// top of the box the row is that the end names.
pub(crate) type End<'a> = (&'a Name, u8, Option<i64>);

/// The two ends of such a line.
pub(crate) type Joined<'a> = [End<'a>; 2];

/// A box and where on it a line ends.
type At<'a> = (&'a Name, Option<i64>);

/// Tables of one row of a grid that stand together, each with its top below that of the
/// first; and the height they take.
struct Group<'a> {
    grid: Option<&'a Name>,
    row: usize,
    tops: BTreeMap<&'a Name, i64>,
}

impl Group<'_> {
    /// The top and the bottom of them all, by the heights of the boxes.
    fn extent(&self, arrangement: &Arrangement) -> (i64, i64) {
        let height = |name: &Name| {
            let frame = arrangement.boxes.get(name).map(|b| b.rect);
            frame.map_or(0, |r| sub(i64::from(r.y1), i64::from(r.y0)))
        };
        let ends = |(name, &top): (&&Name, &i64)| (top, add(top, height(name)));
        let low = self.tops.iter().map(ends).map(|e| e.0).min().unwrap_or(0);
        let high = self.tops.iter().map(ends).map(|e| e.1).max().unwrap_or(0);
        (low, high)
    }
}

/// The groups that the lines from row to row make. Where two lines ask for different heights of
/// the same boxes, the first in order has them.
fn groups<'a>(
    measured: &Measured<'a>,
    arrangement: &Arrangement,
    lines: &[Joined<'a>],
) -> Vec<Group<'a>> {
    let mut found: Vec<Group<'a>> = Vec::new();
    let free = |name: &'a Name| {
        let level = level(measured, arrangement, name)?;
        (level.cell.is_some() && level.area.rows == 1).then_some((level.grid, level.area.row))
    };
    for &[(a, _, at_a), (b, _, at_b)] in lines {
        let (Some(at_a), Some(at_b)) = (at_a, at_b) else {
            continue;
        };
        let (Some(place), Some(other)) = (free(a), free(b)) else {
            continue;
        };
        if a == b || place != other {
            continue;
        }
        let mut take = |name: &'a Name| {
            let held = found.iter().position(|g| g.tops.contains_key(name));
            held.map_or_else(
                || Group {
                    grid: place.0,
                    row: place.1,
                    tops: BTreeMap::from([(name, 0)]),
                },
                |i| found.remove(i),
            )
        };
        let mut one = take(a);
        if !one.tops.contains_key(b) {
            let other = take(b);
            let top = |group: &Group<'_>, name| group.tops.get(name).copied().unwrap_or(0);
            let by = sub(add(top(&one, a), at_a), add(top(&other, b), at_b));
            one.tops
                .extend(other.tops.iter().map(|(&name, &top)| (name, add(top, by))));
        }
        found.push(one);
    }
    found
}

/// What the rows of the grids must have for the tables joined row to row to stand level. A row
/// whose height the author fixes stays as it is.
pub(crate) fn room<'a>(
    measured: &Measured<'a>,
    arrangement: &Arrangement,
    lines: &[Joined<'a>],
) -> Demand {
    let mut need = Demand::default();
    for group in groups(measured, arrangement, lines) {
        let grid = measured.grids.iter().find(|(c, _)| *c == group.grid);
        let sizes = grid.and_then(|(_, grid)| grid.rows.as_ref());
        let fixed = sizes
            .and_then(|rows| rows.get(group.row))
            .is_some_and(|size| matches!(size.value, TrackSpec::Fixed(_)));
        if !fixed {
            let (low, high) = group.extent(arrangement);
            need.require_row(group.grid, group.row, to_i32(sub(high, low)));
        }
    }
    need
}

/// Places each group in the middle of its row, where the row has room for it. Returns the boxes
/// that stand so, and whether any of them moved.
fn together<'a>(
    measured: &Measured<'a>,
    arrangement: &mut Arrangement,
    lines: &[Joined<'a>],
) -> (BTreeSet<&'a Name>, bool) {
    let (mut standing, mut moved) = (BTreeSet::new(), false);
    for group in groups(measured, arrangement, lines) {
        let tracks = arrangement.grids.get(&group.grid.cloned());
        let Some(track) = tracks.and_then(|t| t.rows.get(group.row)) else {
            continue;
        };
        let (start, end) = (i64::from(track.start), i64::from(track.end));
        let (low, high) = group.extent(arrangement);
        let spare = sub(sub(end, start), sub(high, low));
        if spare < 0 {
            continue;
        }
        let first = sub(floor_whole(add(start, half(spare))), low);
        for (name, top) in group.tops {
            if let Some(frame) = arrangement.boxes.get_mut(name) {
                let r = frame.rect;
                let y = add(first, top);
                let height = sub(i64::from(r.y1), i64::from(r.y0));
                moved |= y != i64::from(r.y0);
                frame.rect = rect(i64::from(r.x0), y, i64::from(r.x1), add(y, height));
            }
            standing.insert(name);
        }
    }
    (standing, moved)
}

/// The pairs worth making level. A side with one line may be met. A box with several lines on a
/// side comes only to the one among them that cannot move, so that a fork or a hub stays as it
/// is, evenly between its partners.
fn pairs<'a>(lines: &[Joined<'a>], boxes: &BTreeMap<&'a Name, Level<'a>>) -> Vec<(At<'a>, At<'a>)> {
    let on = |end: End<'a>| {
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
    let comes = |end: End<'a>, other: End<'a>| {
        on(other).count() == 1
            && (on(end).count() == 1
                || (fixed(other.0) && on(end).filter(|p| fixed(p.0)).count() == 1))
    };
    lines
        .iter()
        .filter(|&&[a, b]| comes(a, b) || comes(b, a))
        .map(|&[a, b]| ((a.0, a.2), (b.0, b.2)))
        .collect()
}

/// Moves what can move to stand level across the lines given, in the order of the edges.
/// Returns whether anything moved.
pub(crate) fn settle<'a>(
    measured: &Measured<'a>,
    arrangement: &mut Arrangement,
    lines: &[Joined<'a>],
) -> bool {
    let (standing, mut moved) = together(measured, arrangement, lines);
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
        .filter(|(name, b)| b.slack() <= 0 || standing.contains(*name))
        .map(|(&name, _)| name)
        .collect();
    loop {
        // What had no room to move calls first: what came to it is followed only then.
        let next = pairs
            .iter()
            .filter_map(
                |&(a, b)| match (settled.contains(a.0), settled.contains(b.0)) {
                    (true, false) => Some((a, b)),
                    (false, true) => Some((b, a)),
                    (true, true) | (false, false) => None,
                },
            )
            .min_by_key(|(anchor, _)| boxes.get(anchor.0).map_or(0, Level::slack));
        if let Some((anchor, mover)) = next {
            settled.insert(mover.0);
            moved |= level_with(measured, arrangement, &mut boxes, anchor, mover);
            continue;
        }
        // Nothing is joined to what stands: the box with the least room stands next.
        let Some(first) = pairs
            .iter()
            .flat_map(|&(a, b)| [a.0, b.0])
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
    (anchor, there): At<'a>,
    (mover, here): At<'a>,
) -> bool {
    let to = boxes.get(anchor).map(|b| b.meets(there));
    let (Some(to), Some(from)) = (to, boxes.get(mover)) else {
        return false;
    };
    let Some((top, bottom)) = from.cell else {
        return false;
    };
    let y = floor_whole(sub(to, here.unwrap_or(from.middle)));
    let end = add(y, from.height());
    if y == i64::from(from.frame.y0) || y < top || end > bottom {
        return false;
    }
    // Boxes side by side in one row that stand level stay so, but for a table, which is read by
    // its rows.
    let abreast = here.is_none()
        && measured.boxes.keys().any(|&other| {
            other != mover
                && level(measured, arrangement, other).is_some_and(|b| {
                    b.grid == from.grid
                        && b.area.row == from.area.row
                        && b.area.rows == from.area.rows
                        && b.meets(None) == from.meets(None)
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
