//! Room on the outer sides of paired reciprocals, so that each label stands by its own track.

use std::collections::BTreeMap;

use tympan_model::geom::Insets;
use tympan_model::id::Name;

use crate::block::{add, sub, to_i32, up_whole};
use crate::grid::Demand;
use crate::place::{Arrangement, Measured};
use crate::route::types::{Home, Plan};
use crate::route::ways::own_area;

use super::{widen_after, widen_before};

/// Ensures paired reciprocals have room on their outer sides (left/right for vertical pairs,
/// above/below for horizontal pairs) so their labels sit cleanly on opposite outer tracks.
pub(in crate::route) fn room_for_reciprocals(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    homes: &BTreeMap<usize, Home>,
    need: &mut Demand,
) {
    let mut room = Outer {
        measured,
        arrangement,
        need,
    };
    for (p, plan) in plans.iter().enumerate() {
        let Some(rec) = plan.reciprocal else {
            continue;
        };
        let (Some(text), Some(Some(mine)), Some(Some(other)), Some(&(leg, _))) = (
            measured.labels.get(&plan.number),
            points.get(p),
            points.get(rec.partner),
            homes.get(&p),
        ) else {
            continue;
        };
        let Some(&[a, b]) = mine.windows(2).nth(leg) else {
            continue;
        };
        let Some(delta) = track_delta((a, b), other) else {
            continue;
        };
        let pen = plan.pen;
        let pad = add(pen.label_gap, add(pen.label_gap, pen.width));
        if a.1 != b.1 {
            let need_w = up_whole(add(text.width, pad));
            let upright = Stretch {
                at: a.0,
                span: (a.1.min(b.1), a.1.max(b.1)),
                need: need_w,
            };
            // The label goes left of the left track, right of the right one.
            if delta < 0 {
                room.left(plan, upright);
            } else {
                room.right(upright);
            }
        } else {
            let need_h = up_whole(add(text.height(), pad));
            let level = Stretch {
                at: a.1,
                span: (a.0.min(b.0), a.0.max(b.0)),
                need: need_h,
            };
            // The label goes below the lower track, above the upper one.
            if delta > 0 {
                room.below(level);
            } else {
                room.above(level);
            }
        }
    }
}

/// How far the leg from `a` to `b` lies from the nearest parallel leg of the partner's route
/// that is not on the same line: its distance across, with its sign.
pub(in crate::route) fn track_delta(
    (a, b): ((i64, i64), (i64, i64)),
    other: &[(i64, i64)],
) -> Option<i64> {
    let level = a.1 == b.1;
    other
        .windows(2)
        .filter_map(|w| match w {
            [pa, pb] if (pa.1 == pb.1) == level => {
                let d = if level {
                    sub(a.1, pa.1)
                } else {
                    sub(a.0, pa.0)
                };
                (d != 0).then_some((d.saturating_abs(), d))
            }
            _ => None,
        })
        .min_by_key(|&(dist, _)| dist)
        .map(|(_, d)| d)
}

/// A leg that wants room beside it: the line it is on, from where to where along it, and how
/// much room its label needs.
#[derive(Clone, Copy)]
struct Stretch {
    at: i64,
    span: (i64, i64),
    need: i64,
}

/// What the room on the outer side of a track is found in.
struct Outer<'a, 'm> {
    measured: &'a Measured<'m>,
    arrangement: &'a Arrangement,
    need: &'a mut Demand,
}

impl<'a> Outer<'a, '_> {
    /// Room left of an upright leg: up to the nearest box there, or the canvas's margin.
    fn left(&mut self, plan: &Plan<'_>, leg: Stretch) {
        let (top, bottom) = leg.span;
        let x = leg.at;
        let arrangement = self.arrangement;
        let mut left_edge = arrangement.border.left;
        let mut blocker: Option<&'a Name> = None;
        for (name, f) in &arrangement.boxes {
            let r = f.rect;
            if bottom <= i64::from(r.y0) || top >= i64::from(r.y1) {
                continue;
            }
            let x1 = i64::from(r.x1);
            if x1 <= x && x1 > left_edge {
                left_edge = x1;
                blocker = Some(name);
            }
        }
        let short = sub(leg.need, sub(x, left_edge));
        if short <= 0 {
            return;
        }
        if let Some(name) = blocker
            && own_area(self.measured, name).is_some()
        {
            widen_after(self.measured, arrangement, name, true, short, self.need);
        } else {
            let grid_left = arrangement
                .grids
                .get(&plan.grid.cloned())
                .and_then(|t| t.columns.first())
                .map_or(arrangement.border.left, |t| i64::from(t.start));
            let reach = sub(grid_left, sub(x, leg.need)).max(short);
            self.need.require_lanes(
                plan.grid,
                Insets {
                    left: to_i32(up_whole(reach)),
                    ..Insets::default()
                },
            );
        }
    }

    /// Room right of an upright leg: the gap before the nearest box there grows.
    fn right(&mut self, leg: Stretch) {
        let (top, bottom) = leg.span;
        let x = leg.at;
        let mut right_edge: Option<(i64, &Name)> = None;
        for (name, f) in &self.arrangement.boxes {
            let r = f.rect;
            if bottom <= i64::from(r.y0) || top >= i64::from(r.y1) {
                continue;
            }
            let x0 = i64::from(r.x0);
            if x0 >= x && right_edge.is_none_or(|(best, _)| x0 < best) {
                right_edge = Some((x0, name));
            }
        }
        let Some((edge, name)) = right_edge else {
            return;
        };
        let short = sub(leg.need, sub(edge, x));
        if short > 0 {
            widen_before(
                self.measured,
                self.arrangement,
                name,
                true,
                short,
                self.need,
            );
        }
    }

    /// Room below a level leg: the gap above every box under it that is too near grows.
    fn below(&mut self, leg: Stretch) {
        let (left, right) = leg.span;
        let y = leg.at;
        for (name, f) in &self.arrangement.boxes {
            let r = f.rect;
            if right <= i64::from(r.x0) || left >= i64::from(r.x1) {
                continue;
            }
            let y0 = i64::from(r.y0);
            if y0 < y {
                continue;
            }
            let short = sub(leg.need, sub(y0, y));
            if short > 0 {
                widen_before(
                    self.measured,
                    self.arrangement,
                    name,
                    false,
                    short,
                    self.need,
                );
            }
        }
    }

    /// Room above a level leg: the gap below every box over it that is too near grows.
    fn above(&mut self, leg: Stretch) {
        let (left, right) = leg.span;
        let y = leg.at;
        for (name, f) in &self.arrangement.boxes {
            let r = f.rect;
            if right <= i64::from(r.x0) || left >= i64::from(r.x1) {
                continue;
            }
            let y1 = i64::from(r.y1);
            if y1 > y {
                continue;
            }
            let short = sub(leg.need, sub(y, y1));
            if short > 0 {
                widen_after(
                    self.measured,
                    self.arrangement,
                    name,
                    false,
                    short,
                    self.need,
                );
            }
        }
    }
}
