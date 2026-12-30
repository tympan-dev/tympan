//! The ports of one side of one box: how far apart, which ends share one, where each stands,
//! and what the box needs for them.

use std::collections::BTreeMap;

use tympan_kernel::Rect;
use tympan_model::figure::{PortAt, Side};
use tympan_model::head::HeadKind;
use tympan_model::id::Name;

use crate::block::{add, even_up, floor_whole, half, sub, to_i32, up_whole};
use crate::grid::Demand;
use crate::outline;
use crate::place::{Arrangement, Measured};
use crate::ports::{Port as Slot, SidePorts, extent, sideways};
use crate::route::types::{Plan, Shape, Trunk, UNIT, frame};

use super::heading::{heading_blocks, heading_width_demand};
use super::label_end;
use super::order::{order_side_ends, pairs_among};
use super::sides::End;

/// The least distance of a port from a corner of its box, however square the kit makes it: the
/// corner radius of the built-in kit's boxes. A line made straight keeps twice as far. A port
/// the figure places is held to the radius alone.
const CORNER: i64 = 8 * UNIT;

/// One side of one box while its ports are placed.
pub(super) struct BoxSide<'a, 'm, 'p> {
    pub(super) measured: &'a Measured<'m>,
    pub(super) arrangement: &'a Arrangement,
    pub(super) plans: &'a [Plan<'p>],
    pub(super) name: &'a Name,
    pub(super) side: Side,
}

/// The ports of a side, its ends in their order along it, and the port of each.
pub(super) struct Laid {
    pub(super) ports: SidePorts,
    pub(super) ends: Vec<End>,
    pub(super) at: Vec<usize>,
}

/// The ends that stand at ports of their own: all but those that share one of a trunk.
struct Ported {
    single: Vec<End>,
    /// For each end, its port among `single`.
    at: Vec<usize>,
}

impl BoxSide<'_, '_, '_> {
    pub(super) fn lay_out(
        &self,
        mut ends: Vec<End>,
        counts: &[[usize; 2]],
        demand: &mut Demand,
    ) -> Laid {
        let group_split =
            order_side_ends(self.measured, self.name, self.side, self.plans, &mut ends);
        let inset = self.inset();
        let apart = self.apart(&ends, counts);
        let box_frame = frame(self.arrangement, self.name);
        let Ported { single, mut at } = self.shared_ports(&ends, box_frame);
        // An end at a row stands at the row; the others share the side out among themselves.
        let rows: Vec<Option<i64>> = single.iter().map(|e| self.row(e, box_frame)).collect();
        let free: Vec<End> = single
            .iter()
            .zip(&rows)
            .filter(|(_, row)| row.is_none())
            .map(|(end, _)| *end)
            .collect();
        let wanted: Vec<_> = free.iter().map(|e| self.wanted(e, box_frame)).collect();
        let free_split = group_split.filter(|&s| {
            rows.iter().all(Option::is_none) && single.len() == ends.len() && s < free.len()
        });
        let side_of = extent(box_frame, self.side);
        let within = outline::within(self.measured, self.name, self.side, box_frame);
        if free.len() > 1 {
            // What the outline keeps from lines is room the box needs beside them.
            let kept = sub(sub(side_of.1, side_of.0), sub(within.1, within.0)).max(0);
            let gaps = i64::try_from(free.len().saturating_sub(1)).unwrap_or(0);
            let extra_split = if free_split.is_some() {
                half(add(apart, 1))
            } else {
                0
            };
            let room = add(
                add(inset, inset),
                add(apart.saturating_mul(gaps), extra_split),
            );
            self.require_length(to_i32(even_up(add(room, kept))), demand);
        }
        let (blocked, centered) = heading_blocks(
            self.measured,
            self.arrangement,
            self.name,
            self.side,
            &free,
            self.plans,
        );
        let mut ports = SidePorts::spread_with(
            (side_of, within),
            inset,
            apart,
            &wanted,
            &blocked,
            free_split,
        );
        let unfixed_count = wanted
            .iter()
            .filter(|w| matches!(w, None | Some(PortAt::Auto)))
            .count();
        if let Some(need_w) = heading_width_demand(
            ports.usable,
            &blocked,
            centered,
            sub(side_of.1, side_of.0),
            unfixed_count,
            apart,
        ) {
            demand.require_box(self.name, need_w, 0);
        }
        self.hold_fork_stem(&free, &mut ports);
        if sideways(self.side) {
            spare_straight(self.plans, &free, &wanted, &mut ports, inset);
        }
        if rows.iter().any(Option::is_some) {
            self.seat_rows(&ends, &rows, &mut ports, &mut at);
        }
        Laid { ports, ends, at }
    }

    /// How far a port keeps from the corners of the box.
    fn inset(&self) -> i64 {
        let b = self.measured.boxes.get(self.name);
        up_whole(b.map_or(0, |b| i64::from(b.style.radius.max(b.style.stroke)))).max(CORNER)
    }

    /// The length the box needs along this side.
    fn require_length(&self, length: i32, demand: &mut Demand) {
        let (w, h) = if sideways(self.side) {
            (0, length)
        } else {
            (length, 0)
        };
        demand.require_box(self.name, w, h);
    }

    /// How far apart the ports are to stand.
    fn apart(&self, ends: &[End], counts: &[[usize; 2]]) -> i64 {
        let pair_here = pairs_among(self.plans, ends);
        let paired_here = |plan: &Plan<'_>| {
            plan.reciprocal
                .is_some_and(|rec| pair_here.get(&rec.pair).copied().unwrap_or(0) >= 2)
        };
        let apart = ends
            .iter()
            .filter_map(|e| self.plans.get(e.plan))
            .map(|p| {
                if paired_here(p) {
                    p.pen.apart.max(p.pen.pitch)
                } else {
                    p.pen.apart
                }
            })
            .max()
            .unwrap_or(0);
        // Level lines that carry their labels here are far enough apart to take one between.
        // Paired reciprocals put their labels on opposite outer sides, so they do not inflate apart.
        let mut labelled: Vec<i64> = ends
            .iter()
            .filter_map(|end| {
                let plan = self.plans.get(end.plan)?;
                if paired_here(plan) {
                    return None;
                }
                let text = self.measured.labels.get(&plan.number)?;
                let count = counts.get(end.plan).copied().unwrap_or_default();
                label_end(plan.way()?, count)
                    .is_none_or(|target| target == end.target)
                    .then(|| self.label_room(plan, text))
            })
            .collect();
        labelled.extend(ends.iter().filter_map(|end| {
            let plan = self.plans.get(end.plan)?;
            if paired_here(plan) {
                return None;
            }
            let text = self.measured.ends.get(&(plan.number, end.target))?;
            Some(self.label_room(plan, text))
        }));
        // Upright lines side by side likewise, a label's width apart.
        if labelled.len() > 1 {
            apart.max(labelled.into_iter().max().unwrap_or(0))
        } else {
            apart
        }
    }

    /// What one label takes along this side.
    fn label_room(&self, plan: &Plan<'_>, text: &crate::labels::Text) -> i64 {
        let room = add(add(plan.pen.label_gap, plan.pen.label_gap), plan.pen.width);
        let size = if sideways(self.side) {
            text.height()
        } else {
            text.width
        };
        up_whole(add(size, add(room, 2 * UNIT)))
    }

    fn row(&self, end: &End, box_frame: Rect) -> Option<i64> {
        self.plans.get(end.plan)?.row_on(end.target, box_frame)
    }

    fn head(&self, end: &End) -> Option<HeadKind> {
        let pen = self.plans.get(end.plan)?.pen;
        if end.target { pen.head } else { pen.tail }
    }

    /// Edges of one trunk share a port, but for ends at different rows or with different
    /// heads: those that leave by it one, those that arrive another. A head on the port a line
    /// leaves by, or a second head of another kind over it, would read wrong.
    fn shared_ports(&self, ends: &[End], box_frame: Rect) -> Ported {
        type SharedPort<'a> = (&'a Trunk, bool, Option<i64>, Option<HeadKind>);
        let mut shared: BTreeMap<SharedPort<'_>, usize> = BTreeMap::new();
        let mut at = Vec::with_capacity(ends.len());
        let mut single = Vec::with_capacity(ends.len());
        for end in ends {
            let trunk = self.plans.get(end.plan).and_then(|p| p.trunk.as_ref());
            let key =
                trunk.map(|trunk| (trunk, end.target, self.row(end, box_frame), self.head(end)));
            let known = key.and_then(|key| shared.get(&key).copied());
            let i = known.unwrap_or(single.len());
            if known.is_none() {
                single.push(*end);
                if let Some(key) = key {
                    shared.insert(key, i);
                }
            }
            at.push(i);
        }
        Ported { single, at }
    }

    /// Where an end is asked to stand: where its waypoints meet the box, or at its port.
    fn wanted(&self, end: &End, box_frame: Rect) -> Option<PortAt> {
        let plan = self.plans.get(end.plan)?;
        if let Some((from, to)) = plan.met {
            let at = if end.target { to.at } else { from.at };
            let (start, finish) = extent(box_frame, self.side);
            let middle = floor_whole(add(start, half(sub(finish, start))));
            return Some(PortAt::Offset(to_i32(sub(at, middle))));
        }
        let port = if end.target {
            &plan.decl.to_end.port
        } else {
            &plan.decl.from_end.port
        };
        port.as_ref().map(|p| p.value.at)
    }

    /// Keep a solo fork's shared stem at the middle of its side so one child cannot pull it off.
    /// When other ports share the side, allow a straight child to align the stem to its middle.
    fn hold_fork_stem(&self, free: &[End], ports: &mut SidePorts) {
        if free.len() != 1 {
            return;
        }
        for (end, port) in free.iter().zip(&mut ports.ports) {
            if !end.target
                && self
                    .plans
                    .get(end.plan)
                    .is_some_and(|p| matches!(p.trunk, Some(Trunk::Fork(..))))
            {
                port.fixed = true;
            }
        }
    }

    /// Puts the ends that name rows at their rows, among the ports already spread.
    fn seat_rows(
        &self,
        ends: &[End],
        rows: &[Option<i64>],
        ports: &mut SidePorts,
        at: &mut [usize],
    ) {
        let pitch = ends
            .iter()
            .filter_map(|e| self.plans.get(e.plan))
            .map(|p| p.pen.pitch)
            .max()
            .unwrap_or(0);
        let places = ports.with_rows(rows, pitch);
        for i in at {
            *i = places.get(*i).copied().unwrap_or(*i);
        }
    }
}

/// A self-loop must not push a straight line off the middle of a side. Where one ends on the
/// same side, the other ports stand as they would without the loop, and the loop's end takes
/// the place halfway between them and its corner, if that still keeps it apart from them.
fn spare_straight(
    plans: &[Plan<'_>],
    single: &[End],
    wanted: &[Option<PortAt>],
    ports: &mut SidePorts,
    inset: i64,
) {
    let shape = |end: &End| plans.get(end.plan).and_then(Plan::way).map(|w| w.shape);
    let looped = |end: &End| shape(end) == Some(Shape::Loop);
    if !single.iter().any(looped) || !single.iter().any(|e| shape(e) == Some(Shape::Straight)) {
        return;
    }
    let others: Vec<_> = single
        .iter()
        .zip(wanted)
        .filter(|(end, _)| !looped(end))
        .map(|(_, &want)| want)
        .collect();
    let apart = single
        .iter()
        .filter_map(|e| plans.get(e.plan))
        .map(|p| p.pen.apart)
        .max()
        .unwrap_or(0);
    let alone = SidePorts::spread((ports.side, ports.within), inset, apart, &others);
    let (first, last) = (
        alone.ports.first().map_or(ports.within.1, |p| p.at),
        alone.ports.last().map_or(ports.within.0, |p| p.at),
    );
    let mut placed = Vec::with_capacity(single.len());
    let mut rest = alone.ports.iter();
    for (n, (end, want)) in single.iter().zip(wanted).enumerate() {
        if looped(end) {
            // A loop's end is the first port of its side or the last.
            let (corner, next) = if n == 0 {
                (ports.within.0, first)
            } else {
                (ports.within.1, last)
            };
            let room = sub(next, corner);
            let step = half(room.saturating_abs()).max(apart);
            // Still clear of the rounded corner, and of the line beside it.
            if want.is_some() || add(step, inset) > room.saturating_abs() {
                return;
            }
            let at = floor_whole(sub(next, step.saturating_mul(room.signum())));
            placed.push(Slot { at, fixed: true });
        } else if let Some(&port) = rest.next() {
            placed.push(port);
        }
    }
    ports.ports = placed;
}
